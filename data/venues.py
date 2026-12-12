# SPDX-FileCopyrightText: 2025-2026 Sigmastone OÜ
# SPDX-License-Identifier: MPL-2.0

"""The venue table and the provider-to-venue mapping shared by the merge scripts.

Venues are coded by ISO 10383 MIC where one exists. Venues with no MIC, or where
the source does not say which MIC segment it means, carry a lowercase code of our
own: ``binance``, ``okx``, ``us`` (EODHD's catch-all for an unattributed US listing),
``otcbb`` (the defunct FINRA bulletin board) and ``nmfqs`` (Nasdaq's mutual fund
quotation service, which is not an exchange).

``VENUE_BY_PROVIDER_MARKET`` maps what each provider calls a market to a venue
code. The xref files keep the provider's own names in their keys, so this table
is applied only when a ticker is written, and an id never depends on it.
"""

from __future__ import annotations

# code -> (name, mic, country). ``mic`` is None for a code of our own.
VENUES: dict[str, tuple[str, str | None, str | None]] = {
    "binance": ("Binance", None, None),
    "okx": ("OKX", None, None),
    "XNYS": ("New York Stock Exchange", "XNYS", "US"),
    "ARCX": ("NYSE Arca", "ARCX", "US"),
    "XASE": ("NYSE American", "XASE", "US"),
    "XNAS": ("Nasdaq", "XNAS", "US"),
    "BATS": ("Cboe BZX Exchange", "BATS", "US"),
    "us": ("United States, venue not attributed", None, "US"),
    "PINX": ("OTC Pink", "PINX", "US"),
    "OTCB": ("OTCQB", "OTCB", "US"),
    "OTCQ": ("OTCQX", "OTCQ", "US"),
    "CAVE": ("OTC Caveat Emptor", "CAVE", "US"),
    "PSGM": ("OTC Grey Market", "PSGM", "US"),
    "OTCM": ("OTC Markets", "OTCM", "US"),
    "otcbb": ("OTC Bulletin Board", None, "US"),
    "nmfqs": ("Nasdaq Mutual Fund Quotation Service", None, "US"),
    "XLON": ("London Stock Exchange", "XLON", "GB"),
    "XETR": ("Xetra", "XETR", "DE"),
    "XTSE": ("Toronto Stock Exchange", "XTSE", "CA"),
    "XNSA": ("Nigerian Exchange", "XNSA", "NG"),
}

# (provider, the provider's market name, lowercased) -> venue code.
VENUE_BY_PROVIDER_MARKET: dict[tuple[str, str], str] = {
    ("binance", "binance"): "binance",
    ("okx", "okx"): "okx",
    ("eodhd", "nyse"): "XNYS",
    ("eodhd", "nyse arca"): "ARCX",
    # EODHD reports NYSE American under two names; they do not overlap.
    ("eodhd", "nyse mkt"): "XASE",
    ("eodhd", "amex"): "XASE",
    ("eodhd", "nasdaq"): "XNAS",
    ("eodhd", "bats"): "BATS",
    ("eodhd", "us"): "us",
    ("eodhd", "pink"): "PINX",
    ("eodhd", "otcqb"): "OTCB",
    ("eodhd", "otcqx"): "OTCQ",
    ("eodhd", "otcce"): "CAVE",
    ("eodhd", "otcgrey"): "PSGM",
    ("eodhd", "otcmkts"): "OTCM",
    ("eodhd", "otcbb"): "otcbb",
    ("eodhd", "nmfqs"): "nmfqs",
    ("eodhd", "lse"): "XLON",
    ("eodhd", "xetra"): "XETR",
    ("eodhd", "to"): "XTSE",
    ("ngnmarket", "us"): "us",
    ("ngnmarket", "ngx"): "XNSA",
    # The symbol list carries no exchange; the route that does is one paid call per symbol.
    ("financialdata", "us"): "us",
}


def venue_rows() -> list[dict]:
    return [
        {"code": code, "name": name, "mic": mic, "country": country}
        for code, (name, mic, country) in VENUES.items()
    ]


def venue_of(provider: str, market: str) -> str:
    try:
        return VENUE_BY_PROVIDER_MARKET[(provider, market.lower())]
    except KeyError:
        raise SystemExit(
            f"no venue for provider {provider!r} market {market!r}: add it to data/venues.py"
        ) from None
