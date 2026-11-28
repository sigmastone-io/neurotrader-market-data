#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2025-2026 Sigmastone OÜ
# SPDX-License-Identifier: MPL-2.0

"""Merge the NGN Market catalog into ``data/v3/assets.json`` and ``data/v3/tickers.json``.

NGN Market (``api.ngnmarket.com``) lists the Nigerian Exchange (NGX) and a separate US
dataset. Three routes describe the whole universe, all on the free plan and each one
request:

    GET /v1/companies/identifiers     every NGX company, with its ISIN
    GET /v1/etfs                      every NGX ETF and ETP (paginated; one page today)
    GET /v1/us/tickers/identifiers    every active US ticker, with its security type

The merge is additive and idempotent, like ``integrate_eodhd.py``: entries already in
the catalog keep their UUIDs, only new ones are minted, and nothing is removed.

Run it from the ``data/`` directory with a key in ``NGNMARKET_API_KEY``:

    python integrate_ngnmarket.py               # writes to data/v3-preview/
    python integrate_ngnmarket.py --in-place    # overwrites data/v3/
    python integrate_ngnmarket.py --no-us       # NGX only

Raw downloads are cached under ``data/v3/ngnmarket/`` and reused on later runs; pass
``--refresh`` to re-download. Identity across runs is held by
``data/v3/xref/ngnmarket.json``, which is part of the catalog and must be committed.

What lands where:

- NGX companies and ETFs are tickers on market ``ngx``, quoted in NGN. Their assets are
  keyed by ISIN, or by ``code:ngx:<SYMBOL>`` where NGN Market has none.
- US tickers are on market ``us``: the free routes carry no venue (only the per-ticker
  detail route has the exchange MIC, one paid call per ticker). They are quoted in USD.
  Their symbols are case-sensitive at NGN Market and are kept exactly as given. A US
  ticker reuses an existing stock or ETF asset when exactly one asset of that type and
  symbol is already the base of a US-listed ticker in the catalog; otherwise a new asset
  is minted and the ambiguity is reported.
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
from typing import Any

from venues import VENUES, venue_of

API_ROOT = "https://api.ngnmarket.com/v1"

PROVIDER = "ngnmarket"

# NGN Market's own names for its two markets. They key the xref; the venue codes
# written into the catalog come from ``venues.venue_of``.
NGX_MARKET = "ngx"
US_MARKET = "us"

# The venue codes that mean "listed in the US" in the existing catalog, so a US ticker
# from NGN Market can find the asset another provider already created for it.
US_VENUES = {code for code, (_, _, country) in VENUES.items() if country == "US"}

# NGN Market's US ``security_type`` to the catalog's asset type. Warrants, units, rights
# and "other" have no asset variant to land in, so they are skipped and reported. ADRs
# and preferred shares are stocks, as in the EODHD integration.
US_ASSET_TYPE = {
    "stock": "stock",
    "adr": "stock",
    "preferred": "stock",
    "etf": "etf",
}

PAGE_LIMIT = 100


class ApiError(RuntimeError):
    pass


def api_key() -> str:
    key = os.environ.get("NGNMARKET_API_KEY", "").strip()
    if not key.startswith("ngm_"):
        raise SystemExit("No NGN Market API key. Set NGNMARKET_API_KEY in the environment.")
    return key


def get(path: str, **params: Any) -> Any:
    """Issue one request. Each call counts against the account's monthly quota.

    The key goes in the Authorization header and nowhere else, so it never appears in a
    URL, a cache file or an error message.
    """
    query = urllib.parse.urlencode(params)
    url = f"{API_ROOT}/{path}" + (f"?{query}" if query else "")
    request = urllib.request.Request(
        url,
        headers={
            "Authorization": f"Bearer {api_key()}",
            "Accept": "application/json",
            "User-Agent": "neurotrader-market-data/integrate_ngnmarket",
        },
    )
    try:
        with urllib.request.urlopen(request, timeout=120) as response:
            body = json.load(response)
    except urllib.error.HTTPError as e:
        detail = e.read().decode("utf-8", "replace")[:500]
        raise ApiError(f"{path}: HTTP {e.code}: {detail}") from e
    except urllib.error.URLError as e:
        raise ApiError(f"{path}: {e.reason}") from e
    if not isinstance(body, dict) or body.get("success") is not True:
        raise ApiError(f"{path}: not a success envelope: {body!r:.300}")
    meta = body.get("meta") or {}
    if "calls_remaining" in meta:
        print(f"    quota: {meta.get('calls_remaining')} calls left on plan {meta.get('plan')}")
    return body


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


def rows_of(body: Any, name: str) -> list[dict]:
    """The row list of an identifier or list response.

    ``/companies/identifiers`` and ``/us/tickers/identifiers`` nest it as ``data.data``;
    ``/etfs`` is documented with ``data`` as the list itself. Accept both rather than
    trusting one example.
    """
    data = body.get("data")
    if isinstance(data, list):
        return data
    if isinstance(data, dict) and isinstance(data.get("data"), list):
        return data["data"]
    raise ApiError(f"{name}: no row list in the response: {body!r:.300}")


def fetch_etfs() -> dict:
    """Every page of ``/etfs``, combined into one envelope-shaped document."""
    rows: list[dict] = []
    page = 1
    while True:
        body = get("etfs", page=page, limit=PAGE_LIMIT)
        batch = rows_of(body, "etfs")
        rows.extend(batch)
        pagination = body.get("pagination") or (body.get("data") or {}).get("pagination") or {}
        pages = pagination.get("pages") or pagination.get("total_pages") or 1
        if not batch or page >= pages:
            break
        page += 1
    return {"success": True, "data": rows}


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
        self.by_type_symbol = {(a["type"], a["symbol"]): a for a in assets if a["type"] == "fiat"}

        # (type, symbol) -> asset ids that are already the base of a US-listed ticker.
        self.us_candidates: dict[tuple[str, str], set[str]] = {}
        for t in tickers:
            if t.get("market") in US_VENUES:
                base = self.by_id.get(t["base"])
                if base is not None and base["type"] in ("stock", "etf"):
                    self.us_candidates.setdefault((base["type"], base["symbol"]), set()).add(base["id"])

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
        asset = self.by_type_symbol.get(("fiat", symbol))
        if asset is None:
            raise SystemExit(f"The catalog has no fiat asset {symbol}; add it before running this.")
        return asset

    def asset_for(self, key: str, asset_type: str, symbol: str, name: str, isin: str | None) -> dict:
        existing_id = self.asset_ids.get(key)
        if existing_id is not None and existing_id in self.by_id:
            return self.by_id[existing_id]
        asset_id = existing_id or self._mint(self.known_asset_ids)
        asset = {"id": asset_id, "type": asset_type, "symbol": symbol, "name": name}
        if isin:
            # Not read by the crate; kept because it is the merge key.
            asset["isin"] = isin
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
        self.added: Counter[str] = Counter()
        self.skipped: Counter[str] = Counter()
        self.unchanged = 0
        self.unnamed = 0
        self.reused = 0
        self.ambiguous = 0

    def print(self, catalog: Catalog) -> None:
        print("\nAdded tickers:")
        for name, count in sorted(self.added.items()):
            print(f"  {name}: {count}")
        if not self.added:
            print("  (none)")
        print(f"Tickers already in the catalog, left untouched: {self.unchanged}")
        print(f"New assets: {len(catalog.new_assets)}  New tickers: {len(catalog.new_tickers)}")
        print(f"US tickers reusing an existing asset: {self.reused}")
        if self.ambiguous:
            print(f"US tickers with more than one candidate asset, given a new one: {self.ambiguous}")
        if self.unnamed:
            print(f"Rows without a name, named after their symbol: {self.unnamed}")
        if self.skipped:
            print("\nSkipped rows:")
            for reason, count in sorted(self.skipped.items(), key=lambda kv: -kv[1]):
                print(f"  {count:>6}  {reason}")


def name_of(row: dict, symbol: str, report: Report) -> str:
    name = (row.get("name") or "").strip()
    if not name:
        report.unnamed += 1
        return symbol
    return name


def integrate_ngx(catalog: Catalog, rows: list[dict], asset_type: str, isin_field: str, report: Report) -> None:
    seen = catalog.existing_listings()
    venue = venue_of(PROVIDER, NGX_MARKET)
    quote = catalog.fiat("NGN")
    for row in rows:
        symbol = (row.get("symbol") or "").strip().upper()
        if not symbol:
            report.skipped[f"NGX {asset_type} without a symbol"] += 1
            continue
        key = ticker_key(NGX_MARKET, symbol)
        if (venue, symbol) in seen:
            report.unchanged += 1
            continue
        isin = (row.get(isin_field) or "").strip() or None
        asset_key = f"isin:{isin}" if isin else f"code:{NGX_MARKET}:{symbol}"
        base = catalog.asset_for(asset_key, asset_type, symbol, name_of(row, symbol, report), isin)
        catalog.add_ticker(key, symbol, base["id"], quote["id"], NGX_MARKET)
        seen.add((venue, symbol))
        report.added[f"ngx {asset_type}"] += 1


def integrate_us(catalog: Catalog, rows: list[dict], report: Report) -> None:
    seen = catalog.existing_listings()
    venue = venue_of(PROVIDER, US_MARKET)
    quote = catalog.fiat("USD")
    for row in rows:
        # Case-sensitive at NGN Market: `TpC` and `TPC` can be different tickers.
        symbol = (row.get("symbol") or "").strip()
        security_type = (row.get("security_type") or "").strip().lower()
        asset_type = US_ASSET_TYPE.get(security_type)
        if asset_type is None:
            report.skipped[f"US security type {security_type or 'missing'!r}"] += 1
            continue
        if not symbol:
            report.skipped["US row without a symbol"] += 1
            continue
        key = ticker_key(US_MARKET, symbol)
        if (venue, symbol) in seen:
            report.unchanged += 1
            continue
        asset_key = f"us:{asset_type}:{symbol}"
        candidates = catalog.us_candidates.get((asset_type, symbol), set())
        if asset_key not in catalog.asset_ids and len(candidates) == 1:
            base = catalog.reuse(asset_key, next(iter(candidates)))
            report.reused += 1
        else:
            if asset_key not in catalog.asset_ids and len(candidates) > 1:
                report.ambiguous += 1
            base = catalog.asset_for(asset_key, asset_type, symbol, name_of(row, symbol, report), None)
        catalog.add_ticker(key, symbol, base["id"], quote["id"], US_MARKET)
        seen.add((venue, symbol))
        report.added[f"us {security_type}"] += 1


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--data-dir", type=Path, default=Path("v3"), help="catalog to read (default: v3)")
    parser.add_argument("--output-dir", type=Path, default=Path("v3-preview"), help="where to write (default: v3-preview)")
    parser.add_argument("--in-place", action="store_true", help="write back into --data-dir, overwriting the catalog")
    parser.add_argument("--refresh", action="store_true", help="re-download instead of using the cache")
    parser.add_argument("--no-us", action="store_true", help="leave the US tickers out")
    args = parser.parse_args()

    data_dir: Path = args.data_dir
    output_dir: Path = data_dir if args.in_place else args.output_dir
    cache_dir = data_dir / "ngnmarket"
    xref_path = data_dir / "xref" / "ngnmarket.json"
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
    companies = rows_of(cached(cache_dir, "companies.identifiers", args.refresh, lambda: get("companies/identifiers")), "companies/identifiers")
    etfs = rows_of(cached(cache_dir, "etfs", args.refresh, fetch_etfs), "etfs")
    print(f"  NGX: {len(companies)} companies, {len(etfs)} ETFs")
    integrate_ngx(catalog, companies, "stock", "international_sec_id", report)
    integrate_ngx(catalog, etfs, "etf", "isin", report)

    if not args.no_us:
        us = rows_of(cached(cache_dir, "us.tickers.identifiers", args.refresh, lambda: get("us/tickers/identifiers")), "us/tickers/identifiers")
        print(f"  US: {len(us)} tickers")
        integrate_us(catalog, us, report)

    report.print(catalog)

    dump_json(output_dir / "assets.json", catalog.assets)
    dump_json(output_dir / "tickers.json", catalog.tickers)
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
        print(f"NGN Market request failed: {e}", file=sys.stderr)
        sys.exit(1)
