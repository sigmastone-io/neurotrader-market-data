#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2025-2026 Sigmastone OÜ
# SPDX-License-Identifier: MPL-2.0

"""One-off: rewrite the v2 catalog in the v3 schema, in place under ``data/v3/``.

v2 keyed a ticker by a provider-specific market name; v3 keys it by a venue code
(``data/venues.py``) and adds ``venues.json`` and ``coverage.json``. Ids, assets
and the xref files are untouched.

Run it from the ``data/`` directory after ``git mv data/v2 data/v3``.
"""

from __future__ import annotations

import json
from pathlib import Path

from venues import venue_of, venue_rows

DATA = Path("v3")

# Provider defaults. Interval codes are the SDK's (``1mo``, not Binance's ``1M``).
# ``from`` is the earliest date the provider serves for a feed, when it is the
# same for every feed; null means "ask the provider". ``live`` says whether the
# provider streams the feed as well as serving its history.
COVERAGE = {
    "providers": {
        "binance": {
            "intervals": [
                "1s", "1m", "3m", "5m", "15m", "30m", "1h", "2h", "4h", "6h", "8h",
                "12h", "1d", "3d", "1w", "1mo",
            ],
            "from": None,
            "live": True,
        },
        "eodhd": {"intervals": ["1d"], "from": None, "live": False},
        "ngnmarket": {"intervals": ["1d"], "from": None, "live": False},
    },
    # provider -> venue -> override of the provider default.
    "venues": {
        "ngnmarket": {"us": {"from": "2021-08-03"}},
    },
    # ticker id -> override of whatever the two levels above resolve to.
    "feeds": {},
}


def dump(path: Path, data) -> None:
    path.write_text(json.dumps(data, indent=4, ensure_ascii=False) + "\n", encoding="utf-8")


def main() -> None:
    tickers = json.loads((DATA / "tickers.json").read_text(encoding="utf-8"))
    seen: dict[tuple[str, str, str], str] = {}
    for ticker in tickers:
        ticker["market"] = venue_of(ticker["provider"], ticker["market"])
        key = (ticker["provider"], ticker["market"], ticker["symbol"])
        if key in seen:
            raise SystemExit(f"{key} is claimed by {seen[key]} and {ticker['id']}")
        seen[key] = ticker["id"]
    dump(DATA / "tickers.json", tickers)
    dump(DATA / "venues.json", venue_rows())
    dump(DATA / "coverage.json", COVERAGE)
    print(f"{len(tickers)} tickers rewritten")


if __name__ == "__main__":
    main()
