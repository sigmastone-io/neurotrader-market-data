#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2025-2026 Sigmastone OÜ
# SPDX-License-Identifier: MPL-2.0

"""Merge the EODHD catalog into ``data/v3/assets.json`` and ``data/v3/tickers.json``.

The merge is additive and idempotent. Entries that are already in the catalog keep
their UUIDs; only genuinely new assets and tickers get freshly minted ones. Nothing
is ever removed — EODHD's symbol list only reports instruments that traded in the
last month, so an instrument's absence from a response says nothing about whether
it still exists.

Run it from the ``data/`` directory:

    python integrate_eodhd.py                       # writes to data/v3-preview/
    python integrate_eodhd.py --in-place            # overwrites data/v3/

Raw downloads are cached under ``data/v3/eodhd/`` and reused on later runs, matching
what ``assets.ipynb`` does for the CoinMarketCap and Binance sources. This matters:
the free EODHD plan allows 20 requests per day and one exchange costs one request.
Pass ``--refresh`` to re-download.

Identity across runs is held by ``data/v3/xref/eodhd.json``, which maps each
instrument's natural key (ISIN, or exchange plus code) to the UUID it was assigned.
That file is part of the catalog: losing it means the next run mints new UUIDs and
every downstream reference breaks.
"""

from __future__ import annotations

import argparse
import json
import os
import sys
import urllib.error
import urllib.parse
import urllib.request
import uuid
from collections import Counter
from pathlib import Path
from typing import Any, Iterable

from venues import venue_of

# Fill this in, or set the EODHD_API_KEY environment variable (which wins).
API_KEY = "PUT-YOUR-EODHD-API-KEY-HERE"

API_ROOT = "https://eodhd.com/api"

PROVIDER = "eodhd"

DEFAULT_EXCHANGES = ["US", "LSE", "XETRA", "TO"]

# EODHD's ``type`` filter values, passed straight through to the API. The response
# then reports its own, differently cased ``Type`` per row, which is what
# ASSET_TYPE_BY_INSTRUMENT_TYPE below matches on.
DEFAULT_TYPES = ["common_stock", "etf"]

# EODHD instrument type (lowercased) to the catalog's asset ``type`` discriminator.
# Anything absent here is skipped and reported rather than guessed at — INDEX, BOND
# and Currency rows have no asset variant to land in.
ASSET_TYPE_BY_INSTRUMENT_TYPE = {
    "common stock": "stock",
    "preferred stock": "stock",
    "etf": "etf",
    "fund": "fund",
    "mutual fund": "fund",
}

# Quote currencies that EODHD reports but the catalog may not carry yet. A ticker
# whose currency is neither already an asset nor listed here is skipped and reported,
# rather than guessed at.
CURRENCIES = {
    "AUD": ("Australian Dollar", "$"),
    "CAD": ("Canadian Dollar", "$"),
    "CHF": ("Swiss Franc", "Fr"),
    "CNY": ("Chinese Yuan", "¥"),
    "DKK": ("Danish Krone", "kr"),
    "HKD": ("Hong Kong Dollar", "$"),
    "ILS": ("Israeli New Shekel", "₪"),
    "INR": ("Indian Rupee", "₹"),
    "KRW": ("South Korean Won", "₩"),
    "NOK": ("Norwegian Krone", "kr"),
    "NZD": ("New Zealand Dollar", "$"),
    "SEK": ("Swedish Krona", "kr"),
    "SGD": ("Singapore Dollar", "$"),
    "THB": ("Thai Baht", "฿"),
    "TWD": ("New Taiwan Dollar", "NT$"),
    # Minor units that exchanges quote in. These are NOT ISO 4217 currencies and are
    # worth 1/100 of their major unit — GBX on the LSE, ZAc on the JSE, ILA on the
    # TASE. Prices in them are off by 100x if treated as the major unit.
    "GBX": ("Penny Sterling", "p"),
    "ZAC": ("South African Cent", "c"),
    "ILA": ("Israeli Agora", "₪"),
}

MINOR_UNIT_CURRENCIES = {"GBX", "ZAC", "ILA"}


class ApiError(RuntimeError):
    pass


def api_key() -> str:
    key = os.environ.get("EODHD_API_KEY") or API_KEY
    if not key or key.startswith("PUT-YOUR"):
        raise SystemExit(
            "No EODHD API key. Set EODHD_API_KEY in the environment, or edit API_KEY "
            "at the top of this script."
        )
    return key


def get(path: str, **params: Any) -> Any:
    """Issue one EODHD request. Each call counts against the daily quota."""
    query = {"api_token": api_key(), "fmt": "json", **params}
    url = f"{API_ROOT}/{path}?{urllib.parse.urlencode(query)}"
    try:
        with urllib.request.urlopen(url, timeout=120) as response:
            return json.load(response)
    except urllib.error.HTTPError as e:
        detail = e.read().decode("utf-8", "replace")[:500]
        raise ApiError(f"{path}: HTTP {e.code}: {detail}") from e
    except urllib.error.URLError as e:
        raise ApiError(f"{path}: {e.reason}") from e


def fetch_exchange(exchange: str, types: list[str], cache_dir: Path, refresh: bool) -> list[dict]:
    """Return every symbol EODHD lists for one exchange, caching the raw response.

    One request per (exchange, type) pair — EODHD's ``type`` filter takes a single
    value, so asking for common stocks and ETFs costs two requests.
    """
    rows: list[dict] = []
    for instrument_type in types:
        cache = cache_dir / f"{exchange}.{instrument_type}.json"
        if cache.exists() and not refresh:
            print(f"  {exchange}/{instrument_type}: cached")
            rows.extend(json.loads(cache.read_text(encoding="utf-8")))
            continue
        print(f"  {exchange}/{instrument_type}: downloading")
        payload = get(f"exchange-symbol-list/{exchange}", type=instrument_type)
        if not isinstance(payload, list):
            raise ApiError(f"{exchange}/{instrument_type}: expected a JSON array, got {payload!r:.200}")
        cache.parent.mkdir(parents=True, exist_ok=True)
        cache.write_text(json.dumps(payload, indent=4), encoding="utf-8")
        rows.extend(payload)
    return rows


def load_json(path: Path) -> list[dict]:
    return json.loads(path.read_text(encoding="utf-8"))


def dump_json(path: Path, data: Any) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, indent=4) + "\n", encoding="utf-8")


def asset_key(row: dict) -> str:
    """The natural key an EODHD instrument keeps across runs and across exchanges.

    ISIN when EODHD supplies one, so the same company listed on several exchanges
    resolves to a single asset. Roughly half the rows have no ISIN; those fall back
    to exchange plus code, which means such a company can appear as more than one
    asset until an ISIN shows up for it.
    """
    isin = (row.get("Isin") or "").strip()
    if isin:
        return f"isin:{isin}"
    return f"code:{row['Exchange']}:{row['Code']}"


def ticker_key(market: str, symbol: str) -> str:
    """Tickers are per venue: the same instrument on two markets is two tickers.

    ``market`` is EODHD's own name for the venue, lowercased: the xref is keyed by
    what the provider says, and the venue code written into the catalog is derived
    from it through ``venues.venue_of`` when the ticker is written.
    """
    return f"{PROVIDER}:{market}:{symbol}"


class Catalog:
    """The existing catalog plus whatever this run adds to it."""

    def __init__(self, assets: list[dict], tickers: list[dict], xref: dict) -> None:
        self.assets = assets
        self.tickers = tickers
        self.asset_ids: dict[str, str] = dict(xref.get("assets", {}))
        self.ticker_ids: dict[str, str] = dict(xref.get("tickers", {}))

        self.known_asset_ids = {a["id"] for a in assets}
        self.known_ticker_ids = {t["id"] for t in tickers}

        # Fiat and crypto are keyed on the bare symbol, which is how the existing
        # catalog is built and how quote currencies are resolved below.
        self.by_type_symbol = {(a["type"], a["symbol"]): a for a in assets}
        self.by_id = {a["id"]: a for a in assets}

        self.new_assets: list[dict] = []
        self.new_tickers: list[dict] = []

    def _mint(self, taken: set[str]) -> str:
        while True:
            candidate = str(uuid.uuid4())
            if candidate not in taken:
                taken.add(candidate)
                return candidate

    def existing_listings(self) -> set[tuple[str, str]]:
        """``(venue code, symbol)`` of this provider's tickers already in the catalog.

        Deliberately not taken from the xref: the xref records which id a key was
        given, not whether the catalog contains it. A preview run leaves the catalog
        untouched, so re-running it has to re-add the same tickers — with the same
        ids, which is what the xref is for.
        """
        return {(t["market"], t["symbol"]) for t in self.tickers if t.get("provider") == PROVIDER}

    def currency_asset(self, code: str) -> dict | None:
        """Resolve a quote currency to a fiat asset, minting it if it is known."""
        symbol = code.strip().upper()
        existing = self.by_type_symbol.get(("fiat", symbol))
        if existing is not None:
            return existing
        if symbol not in CURRENCIES:
            return None
        name, sign = CURRENCIES[symbol]
        # Minted currencies go through the xref too, so a preview run that does not
        # write back to the catalog still reuses the same id next time.
        key = f"currency:{symbol}"
        asset = {
            "id": self.asset_ids.get(key) or self._mint(self.known_asset_ids),
            "type": "fiat",
            "symbol": symbol,
            "name": name,
            "sign": sign,
        }
        self.assets.append(asset)
        self.new_assets.append(asset)
        self.by_type_symbol[("fiat", symbol)] = asset
        self.by_id[asset["id"]] = asset
        self.asset_ids[key] = asset["id"]
        return asset

    def instrument_asset(self, row: dict, asset_type: str, name: str) -> dict:
        """Resolve (or create) the asset an EODHD instrument row stands for."""
        key = asset_key(row)
        existing_id = self.asset_ids.get(key)
        if existing_id is not None:
            existing = self.by_id.get(existing_id)
            if existing is not None:
                return existing
            # The xref names an id the catalog no longer has. Re-add it under the
            # same id rather than minting a new one, so references stay valid.
        asset_id = existing_id or self._mint(self.known_asset_ids)
        asset = {
            "id": asset_id,
            "type": asset_type,
            "symbol": row["Code"],
            "name": name,
        }
        isin = (row.get("Isin") or "").strip()
        if isin:
            # Not read by build.rs yet — `StockAsset::isin` is still commented out —
            # but it is the merge key, so it belongs in the data.
            asset["isin"] = isin
        self.assets.append(asset)
        self.new_assets.append(asset)
        self.by_id[asset_id] = asset
        self.asset_ids[key] = asset_id
        return asset

    def add_ticker(self, key: str, symbol: str, base: str, quote: str, market: str) -> dict:
        ticker_id = self.ticker_ids.get(key) or self._mint(self.known_ticker_ids)
        ticker = {
            "id": ticker_id,
            "symbol": symbol,
            "base": base,
            "quote": quote,
            "market": venue_of(PROVIDER, market),
            # EODHD is a data provider, not a venue you trade through.
            "broker": None,
            "provider": PROVIDER,
        }
        self.tickers.append(ticker)
        self.new_tickers.append(ticker)
        self.ticker_ids[key] = ticker_id
        return ticker

    def xref(self) -> dict:
        return {
            "assets": dict(sorted(self.asset_ids.items())),
            "tickers": dict(sorted(self.ticker_ids.items())),
        }


def integrate(catalog: Catalog, rows: Iterable[dict], report: "Report") -> None:
    seen = catalog.existing_listings()
    for row in rows:
        instrument_type = (row.get("Type") or "").strip().lower()
        asset_type = ASSET_TYPE_BY_INSTRUMENT_TYPE.get(instrument_type)
        if asset_type is None:
            report.skipped[f"unsupported instrument type {row.get('Type')!r}"] += 1
            continue

        code = (row.get("Code") or "").strip()
        exchange = (row.get("Exchange") or "").strip()
        if not code or not exchange:
            report.skipped["missing Code or Exchange"] += 1
            continue

        # EODHD occasionally reports a null Name. Every string field in the catalog
        # is non-optional — `build.rs` panics with "entry is missing a string field"
        # on a null — so fall back to the code rather than emitting one.
        name = (row.get("Name") or "").strip()
        if not name:
            name = code
            report.unnamed += 1

        # The requested exchange code is a grouping ("US"); the per-row Exchange is
        # the actual venue ("NASDAQ", "NYSE"). An exchange name with no venue in
        # data/venues.py stops the run here, before anything is minted.
        market = exchange.lower()
        venue = venue_of(PROVIDER, market)
        report.markets[venue] += 1

        # Resolve the ticker before anything is minted, so a re-run of an unchanged
        # exchange adds nothing at all.
        key = ticker_key(market, code)
        if (venue, code) in seen:
            report.unchanged += 1
            continue

        quote = catalog.currency_asset(row.get("Currency") or "")
        if quote is None:
            report.skipped[f"unknown currency {row.get('Currency')!r}"] += 1
            continue
        if quote["symbol"] in MINOR_UNIT_CURRENCIES:
            report.minor_unit[quote["symbol"]] += 1

        seen.add((venue, code))
        base = catalog.instrument_asset(row, asset_type, name)
        catalog.add_ticker(key, code, base["id"], quote["id"], market)
        report.added[instrument_type] += 1


class Report:
    def __init__(self) -> None:
        self.added: Counter[str] = Counter()
        self.skipped: Counter[str] = Counter()
        self.markets: Counter[str] = Counter()
        self.minor_unit: Counter[str] = Counter()
        self.unchanged = 0
        self.unnamed = 0

    def print(self, catalog: Catalog) -> None:
        print("\nAdded tickers by EODHD instrument type:")
        for name, count in sorted(self.added.items()):
            print(f"  {name}: {count}")
        if not self.added:
            print("  (none)")
        print(f"Tickers already in the catalog, left untouched: {self.unchanged}")
        print(f"New assets: {len(catalog.new_assets)}  New tickers: {len(catalog.new_tickers)}")

        if self.skipped:
            print("\nSkipped rows:")
            for reason, count in sorted(self.skipped.items(), key=lambda kv: -kv[1]):
                print(f"  {count:>6}  {reason}")

        if self.unnamed:
            print(f"\n{self.unnamed} row(s) had no Name; their code was used instead.")

        if self.minor_unit:
            print("\nWARNING: quoted in minor units, prices are 1/100 of the major unit:")
            for symbol, count in sorted(self.minor_unit.items()):
                print(f"  {symbol}: {count} tickers")

        if self.markets:
            print("\nTickers seen per venue:")
            for venue, count in sorted(self.markets.items(), key=lambda kv: -kv[1]):
                print(f"  {venue}: {count}")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument(
        "--exchanges",
        default=",".join(DEFAULT_EXCHANGES),
        help=f"comma-separated EODHD exchange codes (default: {','.join(DEFAULT_EXCHANGES)})",
    )
    parser.add_argument(
        "--types",
        default=",".join(DEFAULT_TYPES),
        help=f"comma-separated EODHD instrument types (default: {','.join(DEFAULT_TYPES)})",
    )
    parser.add_argument("--data-dir", type=Path, default=Path("v3"), help="catalog to read (default: v3)")
    parser.add_argument(
        "--output-dir",
        type=Path,
        default=Path("v3-preview"),
        help="where to write the merged catalog (default: v3-preview)",
    )
    parser.add_argument(
        "--in-place",
        action="store_true",
        help="write back into --data-dir, overwriting the catalog",
    )
    parser.add_argument("--refresh", action="store_true", help="re-download instead of using the cache")
    args = parser.parse_args()

    data_dir: Path = args.data_dir
    output_dir: Path = data_dir if args.in_place else args.output_dir
    cache_dir = data_dir / "eodhd"
    xref_path = data_dir / "xref" / "eodhd.json"

    assets_path = data_dir / "assets.json"
    tickers_path = data_dir / "tickers.json"
    if not assets_path.exists() or not tickers_path.exists():
        print(f"No catalog in {data_dir}/ — run this from the data/ directory.", file=sys.stderr)
        return 1

    assets = load_json(assets_path)
    tickers = load_json(tickers_path)
    xref = json.loads(xref_path.read_text(encoding="utf-8")) if xref_path.exists() else {}

    print(f"Catalog: {len(assets)} assets, {len(tickers)} tickers")
    catalog = Catalog(assets, tickers, xref)

    exchanges = [e.strip() for e in args.exchanges.split(",") if e.strip()]
    types = [t.strip() for t in args.types.split(",") if t.strip()]
    report = Report()

    print(f"Fetching {len(exchanges)} exchange(s) x {len(types)} type(s):")
    for exchange in exchanges:
        rows = fetch_exchange(exchange, types, cache_dir, args.refresh)
        print(f"  {exchange}: {len(rows)} rows")
        integrate(catalog, rows, report)

    report.print(catalog)

    dump_json(output_dir / "assets.json", catalog.assets)
    dump_json(output_dir / "tickers.json", catalog.tickers)
    dump_json(xref_path, catalog.xref())
    print(f"\nWrote {output_dir}/assets.json ({len(catalog.assets)} assets)")
    print(f"Wrote {output_dir}/tickers.json ({len(catalog.tickers)} tickers)")
    print(f"Wrote {xref_path} — commit it, it holds the id assignments")
    if not args.in_place:
        print("Preview only. Re-run with --in-place to overwrite the catalog.")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except ApiError as e:
        print(f"EODHD request failed: {e}", file=sys.stderr)
        sys.exit(1)
