#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2025-2026 Sigmastone OÜ
# SPDX-License-Identifier: MPL-2.0

"""Merge OKX's spot pairs into ``data/v3/assets.json`` and ``data/v3/tickers.json``.

OKX lists its instruments on a public route that needs no key:

    GET /api/v5/public/instruments?instType=SPOT

OKX is a live provider and a broker, and not a source of history: its API agreement
licenses market data for the user's own trading and forbids passing it on, so there is
no OKX corpus and ``coverage.json`` gives the provider no interval
(``doc/architecture.md``, "Coverage").

Which pairs are taken. ``instCategory`` 1 is crypto and 4 is the tokens backed by a
commodity (PAXG, XAUT), and both are crypto assets here. Category 3 is tokenised shares
(``XAAPL-USDT``), which the catalog has no asset class for, so they are left out, and
so is every pair that is not ``live``.

Which asset a symbol means. A symbol names one coin on one exchange and may name
another elsewhere, so an existing crypto asset is reused only where a pair trading at
Binance has OKX's price for that symbol. Where Binance trades no such pair the names
decide, the catalog's against CoinGecko's, which lists OKX's pairs with the coin behind
each one. Anything else gets a new asset, named by CoinGecko, and is reported.

The merge is additive and idempotent, like the other ``integrate_*`` scripts: entries
already in the catalog keep their UUIDs, only new ones are minted, and nothing is
removed. No key is read.

Run it from the ``data/`` directory:

    python integrate_okx.py               # writes to data/v3-preview/
    python integrate_okx.py --in-place    # overwrites data/v3/

Downloads are cached under ``data/v3/okx/`` and reused on later runs; pass ``--refresh``
to download them again. CoinGecko's free route allows a few requests a minute, so the
first run takes some minutes. Identity across runs is held by ``data/v3/xref/okx.json``,
which is part of the catalog and must be committed.
"""

from __future__ import annotations

import argparse
import json
import sys
import time
import urllib.error
import urllib.request
import uuid
from collections import Counter
from pathlib import Path
from typing import Any

from venues import venue_of

PROVIDER = "okx"
MARKET = "okx"

OKX_INSTRUMENTS = "https://openapi.okx.com/api/v5/public/instruments?instType=SPOT"
OKX_PRICES = "https://openapi.okx.com/api/v5/market/tickers?instType=SPOT"
BINANCE_PRICES = "https://api.binance.com/api/v3/ticker/price"
BINANCE_PAIRS = "https://api.binance.com/api/v3/exchangeInfo?permissions=SPOT"
COINGECKO_PAIRS = "https://api.coingecko.com/api/v3/exchanges/okex/tickers?page={page}"
COINGECKO_COINS = "https://api.coingecko.com/api/v3/coins/list"

# instCategory: crypto, and commodity-backed tokens.
CATEGORIES = {"1", "4"}

# How far two exchanges' prices of one coin may be apart. Coins that share a symbol
# differ by orders of magnitude; one coin on two liquid books differs by well under 1%.
PRICE_TOLERANCE = 0.10

# Currencies OKX quotes in that no earlier provider brought.
FIAT_NAMES = {
    "AED": ("United Arab Emirates Dirham", "د.إ"),
    "SGD": ("Singapore Dollar", "S$"),
}

# The quotes a price is compared in, best first.
COMMON_QUOTES = ("USDT", "USDC", "EUR", "TRY", "BTC")


class ApiError(RuntimeError):
    pass


def get(url: str) -> Any:
    """One public request, tried again where the server asks for patience."""
    request = urllib.request.Request(url, headers={"Accept": "application/json", "User-Agent": "Mozilla/5.0"})
    for attempt in range(6):
        try:
            with urllib.request.urlopen(request, timeout=60) as response:
                return json.load(response)
        except urllib.error.HTTPError as e:
            if e.code == 429 and attempt < 5:
                time.sleep(30)
                continue
            raise ApiError(f"{url}: HTTP {e.code}") from None
        except urllib.error.URLError as e:
            raise ApiError(f"{url}: {e.reason}") from None
    raise ApiError(f"{url}: still refused after waiting")


def okx(url: str) -> list[dict]:
    body = get(url)
    if body.get("code") != "0":
        raise ApiError(f"{url}: code {body.get('code')}: {body.get('msg')}")
    return body["data"]


def binance_prices() -> list[dict]:
    """The price of every pair that trades. Binance goes on answering the last price of a
    pair it has delisted, which says nothing about the coin today."""
    trading = {row["symbol"] for row in get(BINANCE_PAIRS)["symbols"] if row["status"] == "TRADING"}
    return [row for row in get(BINANCE_PRICES) if row["symbol"] in trading]


def coingecko_pairs() -> list[dict]:
    """``base``, ``target`` and the coin ids of every OKX pair CoinGecko lists."""
    rows: list[dict] = []
    for page in range(1, 100):
        batch = get(COINGECKO_PAIRS.format(page=page))["tickers"]
        if not batch:
            return rows
        rows.extend(
            {key: row.get(key) for key in ("base", "target", "coin_id", "target_coin_id")} for row in batch
        )
        print(f"    {len(rows)} pairs")
        time.sleep(6)
    return rows


def cached(cache_dir: Path, name: str, refresh: bool, fetch) -> Any:
    cache = cache_dir / f"{name}.json"
    if cache.exists() and not refresh:
        print(f"  {name}: cached")
        return json.loads(cache.read_text(encoding="utf-8"))
    print(f"  {name}: downloading")
    payload = fetch()
    cache.parent.mkdir(parents=True, exist_ok=True)
    cache.write_text(json.dumps(payload) + "\n", encoding="utf-8")
    return payload


def load_json(path: Path) -> Any:
    return json.loads(path.read_text(encoding="utf-8"))


def dump_json(path: Path, data: Any) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, indent=4) + "\n", encoding="utf-8")


def plain(name: str) -> str:
    return "".join(c for c in name.lower() if c.isalnum())


class Names:
    """What CoinGecko calls the coin behind a symbol on OKX."""

    def __init__(self, pairs: list[dict], coins: list[dict]) -> None:
        name_of = {coin["id"]: coin["name"] for coin in coins}
        votes: dict[str, Counter[str]] = {}
        for pair in pairs:
            for symbol, coin in ((pair["base"], pair["coin_id"]), (pair["target"], pair["target_coin_id"])):
                if symbol and coin in name_of:
                    votes.setdefault(symbol.upper(), Counter())[coin] += 1
        self.by_symbol = {symbol: name_of[count.most_common(1)[0][0]] for symbol, count in votes.items()}

    def of(self, symbol: str) -> str | None:
        return self.by_symbol.get(symbol.upper())

    def agree(self, asset: dict) -> bool:
        """Whether the catalog's name for the asset is the name of OKX's coin."""
        name = self.of(asset["symbol"])
        return name is not None and plain(name) == plain(asset["name"])


class Prices:
    """Whether OKX and Binance mean one coin by a symbol, judged by its price."""

    def __init__(self, okx_rows: list[dict], binance_rows: list[dict]) -> None:
        self.okx = {row["instId"]: float(row["last"] or 0) for row in okx_rows}
        self.binance = {row["symbol"]: float(row["price"]) for row in binance_rows}

    def agree(self, symbol: str) -> bool | None:
        """``None`` where the two have no common pair to compare."""
        for quote in COMMON_QUOTES:
            here = self.okx.get(f"{symbol}-{quote}")
            there = self.binance.get(f"{symbol}{quote}")
            if here and there:
                return abs(here - there) / there <= PRICE_TOLERANCE
        # A quote asset is never a base of itself: USDT is known by what it prices.
        return True if symbol in COMMON_QUOTES else None


class Catalog:
    """The existing catalog plus whatever this run adds to it."""

    def __init__(self, assets: list[dict], tickers: list[dict], xref: dict, names: Names, prices: Prices) -> None:
        self.assets = assets
        self.tickers = tickers
        self.names = names
        self.prices = prices
        self.asset_ids: dict[str, str] = dict(xref.get("assets", {}))
        self.ticker_ids: dict[str, str] = dict(xref.get("tickers", {}))
        self.taken = {a["id"] for a in assets} | {t["id"] for t in tickers}
        self.by_id = {a["id"]: a for a in assets}
        self.fiat = {a["symbol"]: a for a in assets if a["type"] == "fiat"}
        self.crypto: dict[str, list[dict]] = {}
        for a in assets:
            if a["type"] == "crypto":
                self.crypto.setdefault(a["symbol"], []).append(a)
        self.new_assets: list[dict] = []
        self.new_tickers: list[dict] = []
        self.differing: set[str] = set()
        self.unnamed: set[str] = set()

    def mint(self) -> str:
        while (candidate := str(uuid.uuid4())) in self.taken:
            pass
        self.taken.add(candidate)
        return candidate

    def add_asset(self, key: str, asset: dict) -> dict:
        self.assets.append(asset)
        self.new_assets.append(asset)
        self.by_id[asset["id"]] = asset
        self.asset_ids[key] = asset["id"]
        return asset

    def asset(self, symbol: str) -> dict:
        key = f"crypto:{symbol}"
        known = self.asset_ids.get(key)
        if known is not None and known in self.by_id:
            return self.by_id[known]
        if symbol in self.fiat:
            return self.fiat[symbol]
        if symbol in FIAT_NAMES:
            name, sign = FIAT_NAMES[symbol]
            fiat = {"id": self.mint(), "type": "fiat", "symbol": symbol, "name": name, "sign": sign}
            self.fiat[symbol] = fiat
            return self.add_asset(f"fiat:{symbol}", fiat)

        candidates = self.crypto.get(symbol, [])
        if len(candidates) == 1:
            agree = self.prices.agree(symbol)
            if agree is None:
                agree = self.names.agree(candidates[0])
            if agree:
                self.asset_ids[key] = candidates[0]["id"]
                return candidates[0]
            self.differing.add(symbol)
        name = self.names.of(symbol)
        if name is None:
            self.unnamed.add(symbol)
        minted = {"id": known or self.mint(), "type": "crypto", "symbol": symbol, "name": name or symbol, "sign": None}
        return self.add_asset(key, minted)

    def add_ticker(self, symbol: str, base: str, quote: str) -> None:
        key = f"{MARKET}:{symbol}"
        ticker = {
            "id": self.ticker_ids.get(key) or self.mint(),
            "symbol": symbol,
            "base": base,
            "quote": quote,
            "market": venue_of(PROVIDER, MARKET),
            "broker": "okx",
            "provider": PROVIDER,
        }
        self.tickers.append(ticker)
        self.new_tickers.append(ticker)
        self.ticker_ids[key] = ticker["id"]

    def xref(self) -> dict:
        return {
            "assets": dict(sorted(self.asset_ids.items())),
            "tickers": dict(sorted(self.ticker_ids.items())),
        }


def integrate(catalog: Catalog, rows: list[dict]) -> Counter[str]:
    skipped: Counter[str] = Counter()
    seen = {t["symbol"] for t in catalog.tickers if t["provider"] == PROVIDER}
    # By name, so the order of a later refresh does not depend on OKX's.
    for row in sorted(rows, key=lambda r: r["instId"]):
        symbol, base, quote = row["instId"], row["baseCcy"], row["quoteCcy"]
        if row.get("instCategory") not in CATEGORIES:
            skipped[f"category {row.get('instCategory')} (tokenised shares)"] += 1
        elif row["state"] != "live":
            skipped[f"state {row['state']}"] += 1
        elif symbol != f"{base}-{quote}":
            skipped["a symbol that is not BASE-QUOTE"] += 1
        elif symbol in seen:
            skipped["already in the catalog"] += 1
        else:
            catalog.add_ticker(symbol, catalog.asset(base)["id"], catalog.asset(quote)["id"])
    return skipped


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--data-dir", type=Path, default=Path("v3"), help="catalog to read (default: v3)")
    parser.add_argument("--output-dir", type=Path, default=Path("v3-preview"), help="where to write (default: v3-preview)")
    parser.add_argument("--in-place", action="store_true", help="write back into --data-dir, overwriting the catalog")
    parser.add_argument("--refresh", action="store_true", help="re-download instead of using the cache")
    args = parser.parse_args()

    data_dir: Path = args.data_dir
    output_dir: Path = data_dir if args.in_place else args.output_dir
    cache_dir = data_dir / "okx"
    xref_path = data_dir / "xref" / "okx.json"
    if not (data_dir / "assets.json").exists():
        print(f"No catalog in {data_dir}/ - run this from the data/ directory.", file=sys.stderr)
        return 1

    print("Fetching:")
    rows = cached(cache_dir, "instruments", args.refresh, lambda: okx(OKX_INSTRUMENTS))
    prices = Prices(
        cached(cache_dir, "prices", args.refresh, lambda: okx(OKX_PRICES)),
        cached(cache_dir, "binance-prices", args.refresh, binance_prices),
    )
    names = Names(
        cached(cache_dir, "coingecko-pairs", args.refresh, coingecko_pairs),
        cached(cache_dir, "coingecko-coins", args.refresh, lambda: get(COINGECKO_COINS)),
    )

    catalog = Catalog(
        load_json(data_dir / "assets.json"),
        load_json(data_dir / "tickers.json"),
        load_json(xref_path) if xref_path.exists() else {},
        names,
        prices,
    )
    print(f"Catalog: {len(catalog.assets)} assets, {len(catalog.tickers)} tickers")
    skipped = integrate(catalog, rows)

    print(f"\nNew assets: {len(catalog.new_assets)}  New tickers: {len(catalog.new_tickers)}")
    for title, symbols in (
        ("The symbol of another coin in the catalog, so a new asset", catalog.differing),
        ("No name found, named after the symbol", catalog.unnamed),
    ):
        if symbols:
            print(f"{title}: {', '.join(sorted(symbols))}")
    for reason, count in skipped.most_common():
        print(f"  {count:>6}  skipped: {reason}")

    dump_json(output_dir / "assets.json", catalog.assets)
    dump_json(output_dir / "tickers.json", catalog.tickers)
    # Beside the catalog even for a preview, as the other scripts do: the in-place run
    # that follows then gives every ticker the id the preview showed.
    dump_json(xref_path, catalog.xref())
    print(f"\nWrote {output_dir}/ and {xref_path} - commit the xref, it holds the id assignments")
    if not args.in_place:
        print("Preview only. Re-run with --in-place to overwrite the catalog.")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except ApiError as e:
        print(f"A request failed: {e}", file=sys.stderr)
        sys.exit(1)
