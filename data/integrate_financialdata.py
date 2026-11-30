#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2025-2026 Sigmastone OÜ
# SPDX-License-Identifier: MPL-2.0

"""Merge FinancialData.Net's US stock list into ``data/v3/assets.json`` and ``data/v3/tickers.json``.

FinancialData.Net (``financialdata.net``) lists its US stocks on one route, on the free
plan, 500 rows a request:

    GET /api/v1/stock-symbols?offset=N     trading_symbol, registrant_name

A row is a symbol and a name. It carries no exchange, no security type and no
identifier, so every ticker lands on the catch-all venue ``us`` as a stock. The route
that knows the exchange and the ISIN (``company-information``) is one paid call per
symbol and is not read here.

The merge is additive and idempotent, like the other ``integrate_*`` scripts: entries
already in the catalog keep their UUIDs, only new ones are minted, and nothing is
removed.

The key is read from ``data/secrets.json``, which is gitignored:

    {"financialdata": {"api_key": "<key>"}}

Run it from the ``data/`` directory:

    python integrate_financialdata.py               # writes to data/v3-preview/
    python integrate_financialdata.py --in-place    # overwrites data/v3/

The list costs about 35 requests of the free plan's 300 a day. It is cached under
``data/v3/financialdata/`` and reused on later runs; pass ``--refresh`` to download it
again. Identity across runs is held by ``data/v3/xref/financialdata.json``, which is
part of the catalog and must be committed.

A ticker reuses an existing stock asset when exactly one stock of its symbol is already
the base of a US-listed ticker in the catalog; otherwise a new asset is minted and the
ambiguity is reported. Symbols are kept exactly as the vendor spells them.
"""

from __future__ import annotations

import argparse
import json
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
import uuid
from collections import Counter
from pathlib import Path
from typing import Any

from venues import VENUES, venue_of

API_ROOT = "https://financialdata.net/api/v1"

PROVIDER = "financialdata"

# The vendor's market, as the xref keys it; the venue code comes from ``venues.venue_of``.
US_MARKET = "us"

# The venue codes that mean "listed in the US" in the existing catalog.
US_VENUES = {code for code, (_, _, country) in VENUES.items() if country == "US"}

# Rows per request on a symbol list. Fixed by the vendor; there is no parameter for it.
PAGE_ROWS = 500

# Far more than the list holds; a stop for a route that never returns a short page.
MAX_PAGES = 200

# Beside this script, wherever it is run from.
SECRETS_FILE = Path(__file__).resolve().parent / "secrets.json"


class ApiError(RuntimeError):
    pass


def api_key() -> str:
    """The key from ``data/secrets.json``. It is never taken from the environment."""
    try:
        secrets = json.loads(SECRETS_FILE.read_text(encoding="utf-8"))
        key = str(secrets[PROVIDER]["api_key"]).strip()
    except FileNotFoundError:
        raise SystemExit(
            f"No {SECRETS_FILE}. Create it with "
            '{"financialdata": {"api_key": "<key>"}}; it is gitignored.'
        ) from None
    except (KeyError, TypeError, json.JSONDecodeError):
        raise SystemExit(f'{SECRETS_FILE} has no "financialdata": {{"api_key": ...}} entry.') from None
    if not key or key.startswith("<"):
        raise SystemExit(f"{SECRETS_FILE} holds a placeholder, not a FinancialData.Net key.")
    return key


def get(route: str, **params: Any) -> Any:
    """Issue one request. Each call counts against the plan's daily limit.

    The vendor takes the key in the query string, so the URL is a credential: it is never
    printed, cached or put in an error, and a response body is scrubbed of it before any
    of it is shown.
    """
    key = api_key()
    query = urllib.parse.urlencode({**params, "key": key})
    described = f"{route}?{urllib.parse.urlencode(params)}" if params else route
    request = urllib.request.Request(
        f"{API_ROOT}/{route}?{query}",
        headers={"Accept": "application/json", "User-Agent": "integrate-financialdata/1 (python-urllib)"},
    )
    try:
        with urllib.request.urlopen(request, timeout=120) as response:
            return json.load(response)
    except urllib.error.HTTPError as e:
        detail = e.read().decode("utf-8", "replace")[:300].replace(key, "<key>")
        raise ApiError(f"{described}: HTTP {e.code}: {detail}") from None
    except urllib.error.URLError as e:
        raise ApiError(f"{described}: {str(e.reason).replace(key, '<key>')}") from None
    except json.JSONDecodeError as e:
        raise ApiError(f"{described}: the response is not JSON: {e}") from None


def fetch_stock_symbols() -> list[dict]:
    """Every page of ``stock-symbols``, in the order served."""
    rows: list[dict] = []
    for page in range(MAX_PAGES):
        batch = get("stock-symbols", offset=page * PAGE_ROWS)
        if not isinstance(batch, list):
            raise ApiError(f"stock-symbols: expected a list of rows, got {batch!r:.200}")
        rows.extend(batch)
        print(f"    {len(rows)} symbols")
        if len(batch) < PAGE_ROWS:
            return rows
        # Well under any plan's rate; the free plan's limit is per day.
        time.sleep(0.2)
    raise ApiError(f"stock-symbols: no short page after {MAX_PAGES} requests")


def cached(cache_dir: Path, name: str, refresh: bool, fetch) -> Any:
    """The raw route response, from the cache unless asked to refresh."""
    cache = cache_dir / f"{name}.json"
    if cache.exists() and not refresh:
        print(f"  {name}: cached")
        return json.loads(cache.read_text(encoding="utf-8"))
    print(f"  {name}: downloading")
    payload = fetch()
    cache.parent.mkdir(parents=True, exist_ok=True)
    cache.write_text(json.dumps(payload, indent=4) + "\n", encoding="utf-8")
    return payload


def load_json(path: Path) -> Any:
    return json.loads(path.read_text(encoding="utf-8"))


def dump_json(path: Path, data: Any) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, indent=4) + "\n", encoding="utf-8")


def ticker_key(market: str, symbol: str) -> str:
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
        self.by_id = {a["id"]: a for a in assets}
        self.fiat_by_symbol = {a["symbol"]: a for a in assets if a["type"] == "fiat"}

        # symbol -> stock asset ids that are already the base of a US-listed ticker.
        self.us_stocks: dict[str, set[str]] = {}
        for t in tickers:
            if t.get("market") in US_VENUES:
                base = self.by_id.get(t["base"])
                if base is not None and base["type"] == "stock":
                    self.us_stocks.setdefault(base["symbol"], set()).add(base["id"])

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
        given, not whether the catalog contains it.
        """
        return {(t["market"], t["symbol"]) for t in self.tickers if t.get("provider") == PROVIDER}

    def fiat(self, symbol: str) -> dict:
        asset = self.fiat_by_symbol.get(symbol)
        if asset is None:
            raise SystemExit(f"The catalog has no fiat asset {symbol}; add it before running this.")
        return asset

    def asset_for(self, key: str, symbol: str, name: str) -> dict:
        existing_id = self.asset_ids.get(key)
        if existing_id is not None and existing_id in self.by_id:
            return self.by_id[existing_id]
        asset_id = existing_id or self._mint(self.known_asset_ids)
        asset = {"id": asset_id, "type": "stock", "symbol": symbol, "name": name}
        self.assets.append(asset)
        self.new_assets.append(asset)
        self.by_id[asset_id] = asset
        self.asset_ids[key] = asset_id
        return asset

    def reuse(self, key: str, asset_id: str) -> dict:
        self.asset_ids.setdefault(key, asset_id)
        return self.by_id[asset_id]

    def add_ticker(self, key: str, symbol: str, base: str, quote: str, market: str) -> None:
        ticker_id = self.ticker_ids.get(key) or self._mint(self.known_ticker_ids)
        ticker = {
            "id": ticker_id,
            "symbol": symbol,
            "base": base,
            "quote": quote,
            "market": venue_of(PROVIDER, market),
            # A data provider, not a venue you trade through.
            "broker": None,
            "provider": PROVIDER,
        }
        self.tickers.append(ticker)
        self.new_tickers.append(ticker)
        self.ticker_ids[key] = ticker_id

    def xref(self) -> dict:
        return {
            "assets": dict(sorted(self.asset_ids.items())),
            "tickers": dict(sorted(self.ticker_ids.items())),
        }


class Report:
    def __init__(self) -> None:
        self.added = 0
        self.unchanged = 0
        self.reused = 0
        self.ambiguous = 0
        self.unnamed = 0
        self.skipped: Counter[str] = Counter()
        self.unusual: list[str] = []

    def print(self, catalog: Catalog) -> None:
        print(f"\nAdded tickers: {self.added}")
        print(f"Tickers already in the catalog, left untouched: {self.unchanged}")
        print(f"New assets: {len(catalog.new_assets)}  New tickers: {len(catalog.new_tickers)}")
        print(f"Tickers reusing an existing asset: {self.reused}")
        if self.ambiguous:
            print(f"Tickers with more than one candidate asset, given a new one: {self.ambiguous}")
        if self.unnamed:
            print(f"Rows without a name, named after their symbol: {self.unnamed}")
        if self.unusual:
            # Share classes, preferreds and foreign listings are spelled in ways nobody has
            # documented. Read these before writing in place.
            shown = ", ".join(self.unusual[:40])
            print(f"Symbols that are not plain upper-case letters: {len(self.unusual)} (first: {shown})")
        if self.skipped:
            print("\nSkipped rows:")
            for reason, count in sorted(self.skipped.items(), key=lambda kv: -kv[1]):
                print(f"  {count:>6}  {reason}")


def integrate(catalog: Catalog, rows: list[dict], report: Report) -> None:
    seen = catalog.existing_listings()
    venue = venue_of(PROVIDER, US_MARKET)
    quote = catalog.fiat("USD")
    for row in rows:
        if not isinstance(row, dict):
            report.skipped["a row that is not an object"] += 1
            continue
        # Kept exactly as given: nothing says whether the vendor's symbols fold case.
        symbol = str(row.get("trading_symbol") or "").strip()
        if not symbol:
            report.skipped["a row without a symbol"] += 1
            continue
        if any(c.isspace() or c == "/" for c in symbol):
            # A corpus key and a store path are built from the symbol.
            report.skipped["a symbol with a space or a slash"] += 1
            continue
        if (venue, symbol) in seen:
            report.unchanged += 1
            continue
        if not (symbol.isascii() and symbol.isalpha() and symbol.isupper()):
            report.unusual.append(symbol)

        name = str(row.get("registrant_name") or "").strip()
        if not name:
            report.unnamed += 1
            name = symbol

        asset_key = f"us:stock:{symbol}"
        candidates = catalog.us_stocks.get(symbol, set())
        if asset_key not in catalog.asset_ids and len(candidates) == 1:
            base = catalog.reuse(asset_key, next(iter(candidates)))
            report.reused += 1
        else:
            if asset_key not in catalog.asset_ids and len(candidates) > 1:
                report.ambiguous += 1
            base = catalog.asset_for(asset_key, symbol, name)
        catalog.add_ticker(ticker_key(US_MARKET, symbol), symbol, base["id"], quote["id"], US_MARKET)
        seen.add((venue, symbol))
        report.added += 1


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--data-dir", type=Path, default=Path("v3"), help="catalog to read (default: v3)")
    parser.add_argument("--output-dir", type=Path, default=Path("v3-preview"), help="where to write (default: v3-preview)")
    parser.add_argument("--in-place", action="store_true", help="write back into --data-dir, overwriting the catalog")
    parser.add_argument("--refresh", action="store_true", help="re-download instead of using the cache")
    args = parser.parse_args()

    data_dir: Path = args.data_dir
    output_dir: Path = data_dir if args.in_place else args.output_dir
    cache_dir = data_dir / "financialdata"
    xref_path = data_dir / "xref" / "financialdata.json"
    assets_path = data_dir / "assets.json"
    tickers_path = data_dir / "tickers.json"
    if not assets_path.exists() or not tickers_path.exists():
        print(f"No catalog in {data_dir}/ - run this from the data/ directory.", file=sys.stderr)
        return 1

    assets = load_json(assets_path)
    tickers = load_json(tickers_path)
    xref = load_json(xref_path) if xref_path.exists() else {}
    print(f"Catalog: {len(assets)} assets, {len(tickers)} tickers")
    catalog = Catalog(assets, tickers, xref)
    report = Report()

    print("Fetching:")
    rows = cached(cache_dir, "stock-symbols", args.refresh, fetch_stock_symbols)
    print(f"  US stocks: {len(rows)} symbols")
    integrate(catalog, rows, report)

    report.print(catalog)

    dump_json(output_dir / "assets.json", catalog.assets)
    dump_json(output_dir / "tickers.json", catalog.tickers)
    # Beside the catalog even for a preview, as the other scripts do: the in-place run
    # that follows then gives every ticker the id the preview showed.
    dump_json(xref_path, catalog.xref())
    print(f"\nWrote {output_dir}/assets.json ({len(catalog.assets)} assets)")
    print(f"Wrote {output_dir}/tickers.json ({len(catalog.tickers)} tickers)")
    print(f"Wrote {xref_path} - commit it, it holds the id assignments")
    if not args.in_place:
        print("Preview only. Re-run with --in-place to overwrite the catalog.")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except ApiError as e:
        print(f"FinancialData.Net request failed: {e}", file=sys.stderr)
        sys.exit(1)
