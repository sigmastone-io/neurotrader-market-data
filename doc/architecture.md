# neurotrader-market-data: architecture

The crate is a read-only reference catalog of what the Neurotrader services
can price: assets, venues, and the feeds providers serve for them. It does no
I/O. The JSON under `data/v3/` is compiled into the library with `include_str!`,
parsed once per process on first use, and leaked, so every lookup hands back a
`&'static` reference that callers may keep without holding anything else.

## Data model

Four levels, from universal to provider-specific:

| Level | What it is | Where it lives |
|---|---|---|
| Instrument | `(base asset, quote asset)`: what is priced, in what | implied by a ticker's `base` and `quote` |
| Listing | an instrument on one venue | implied by a ticker's `market`, `base`, `quote` |
| Feed (`Ticker`) | one provider serving one listing under the provider's own symbol | `tickers.json`, one row per feed, with a `TickerId` |
| Coverage | which intervals a feed is served at, from when, and whether it streams live | `coverage.json`, resolved per feed at load |

`TickerId` sits at the feed level. The engine's store keys data by
`<provider>/<venue>/<symbol>/<interval>` and the Data Plane's corpus by
`provider#venue#symbol#interval`, both of which are feed-level keys, so this is
the level where identity has to be stable.

The natural key of a feed is `(provider, venue code, symbol)`. Loading refuses
a catalog in which two tickers claim the same one (`CatalogError::DuplicateFeed`).
The same symbol on the same venue from two providers is two tickers; the same
provider serving one instrument on two venues is two tickers; `BTCEUR` from
Binance on Binance and `BTC-EUR` from OKX on OKX are two tickers of two
listings of one instrument.

### Instrument identity

An instrument is universal only where a registry makes it so. The merge scripts
key assets in the xref files as follows:

- **Fiat**: ISO 4217, keyed `currency:<code>`. Minor units (`GBX`, `ZAc`, `ILA`)
  are not ISO codes and are their own assets, worth 1/100 of the major unit;
  prices in them are off by 100x if treated as the major unit.
- **Crypto**: no registry exists. The catalog is seeded from CoinMarketCap, whose
  id is the canonical key; providers' symbols are aliases. A symbol two exchanges
  share may be two coins (`LIT` is Litentry at Binance and Lighter at OKX), so
  `integrate_okx.py` reuses an asset only where a trading Binance pair has the
  same price, or, without one, where the coin's name is the same. Wrapped and bridged
  tokens (`WBTC`, `BTCB`) are different assets from the one they track.
- **Stocks, ETFs, funds**: the symbol is never universal. `AAPL` on Toronto is a
  different company from `AAPL` on Nasdaq; `BRK-B`, `BRK.B` and `BRK/B` are one
  listing at three providers; Apple is `AAPL` on Nasdaq, `0R2V` on the LSE and
  `APC` on Xetra. The ISIN identifies the security (issuer plus share class), not
  the listing, so it is the asset key (`isin:<ISIN>`) and venue plus symbol is
  the listing key. Where the provider gives no ISIN the asset is keyed
  `code:<venue>:<symbol>` and may later turn out to be the same security as an
  ISIN-keyed one; the xref keeps both keys pointing at one id when that is
  discovered. For US listings without an ISIN (NGN Market, FinancialData.Net,
  Tiingo) the merge
  reuses an existing asset when exactly one asset of that type carries the
  symbol on a US venue, and otherwise mints a new one. FIGI is not used; a
  column for it can be added without touching the ids.

### Venues

`venues.json` is the venue table and `Venue` the Rust type; a ticker's `market`
field is a venue code. Codes are ISO 10383 MIC where one exists (`XNAS`,
`XNYS`, `ARCX`, `XASE`, `XLON`, `XETR`, `XTSE`, `XNSA`, the OTC Markets
segments) and a lowercase code of the catalog's own otherwise: `binance`, `okx`, `us`
(EODHD's catch-all for a US listing it did not attribute to a venue), `otcbb`
(defunct, no current MIC), `nmfqs` (a quotation service, not an exchange). A MIC
is four upper-case characters and an own code is lowercase, so the two never
collide. Venues are data, not a Rust enum: adding a venue is a row in
`data/venues.py` and a rebuild of `venues.json`, not a code change.

Providers remain a Rust enum (`HistoricalDataProvider`), because every consumer
has provider-specific code anyway.
`HistoricalDataProvider::as_str` gives the serialized name (`binance`, `okx`, `eodhd`,
`ngnmarket`, `financialdata`), which is also the key both services use for a
provider in their configuration, and `FromStr` reads it back.

### Integrated and offered

The catalog is the record of what is **integrated**: every provider, venue and
feed some code knows how to name. Whether a deployment **offers** one of them
to customers is deployment state, and is not held here. The Data Plane holds it
in its configuration (which providers it fetches from, on which plan, for which
venues, symbols and intervals) and publishes it to the engine, which narrows
what it lists to that offer and may narrow it further by its own
configuration, never widen it.

The split exists because the catalog is compiled into every installed engine.
An engine installed months ago carries a catalog in which a provider we no
longer pay for is still present; switching that provider off must not need a
new engine, and an old engine asking for it must still be refused. So the
refusal is the Data Plane's, the narrowing of lists is the engine's, and this
crate stays the same for every deployment. `Catalog::providers`,
`Catalog::feeds_by_provider` and `Catalog::feed_count` exist for that
narrowing: a venue whose providers are all off has nothing to list.

### Calendars and broker venues

A crypto venue trades around the clock. A stock venue opens and closes, and the
engine needs to know when: a live run sleeps through the night rather than
report lag, and a Day order expires at the close. No broker or data provider
publishes a calendar every one of them can read, so `calendars.json` holds the
sessions as data: per calendar, the venue codes that trade on it, the span it
covers, and one `[open, close]` pair of Unix seconds per trading day.
`data/calendars.py` writes it from the exchange's rules (NYSE Rule 7.2
observance, Good Friday from Easter, Juneteenth from 2022, the early closes)
plus a list of special closures, and checks the rules against the holidays and
early closes the exchange publishes before it writes anything. One calendar
exists, `us-equity`, for the listed US venues, 2018 to 2028. Outside its span a
lookup answers `NotCovered`, never a guess; extending it is a new year in the
script's published lists and a rerun.

`broker_venues.json` maps a broker's own exchange code to a venue code
(Webull's `NSQ` is `XNAS`). A broker that serves no market data has no feeds
here; its instruments are matched to catalog listings by this venue and the
symbol, at run start, by the engine. Webull publishes one code (`NSQ`); the
other four were read from its sandbox on 2026-12-12, one known listing per
exchange. Its `OTC` is left out, since it stands for several OTC venues.

### Coverage

`coverage.json` has a default per provider, optional overrides per provider and
venue, and optional overrides per feed (keyed by ticker id). Loading resolves the
three levels into one `Coverage` per ticker and stores one object per distinct
value, so a ticker costs a pointer and the file stays small. Interval codes are
the SDK's (`1s` to `1mo`; Binance's `1M` is written `1mo`). `from` is the earliest
date the provider states for the feed, or null when the provider has to be
asked. `live` says whether the provider streams the feed. A provider with no
interval and `live` set is one whose feeds exist only while they run: OKX's API
agreement licenses its market data for the user's own trading and forbids making
it available to others, so no service of ours holds OKX candles, and an engine
reads them from OKX itself.

## Files

```
data/
  venues.py              venue table + (provider, provider's market name) -> venue code
  migrate_v3.py          the one-off that rewrote v2 into v3; kept as the record of it
  integrate_eodhd.py     merge EODHD's exchange symbol lists
  integrate_ngnmarket.py merge NGN Market's NGX and US universes
  integrate_financialdata.py merge FinancialData.Net's US stock list
  integrate_okx.py       merge OKX's spot pairs, crypto only
  calendars.py           writes v3/calendars.json and checks it against the published holidays
  secrets.json           vendor API keys for the scripts that read one, gitignored
  v3/
    assets.json          every asset; stocks, ETFs and funds carry `isin` when known
    tickers.json         every feed
    venues.json          generated from venues.py
    coverage.json        provider defaults and overrides
    calendars.json       generated by calendars.py: trading sessions per calendar
    broker_venues.json   broker, then the broker's exchange code -> venue code
    xref/<provider>.json natural key -> id, per provider; part of the catalog
    eodhd/, ngnmarket/, financialdata/, okx/, binance/, coin_market_cap/   cached downloads, gitignored
  v3-preview/            output of a non-in-place merge run, gitignored
```

The xref files are what keep ids stable across merge runs: a run looks the
natural key up there before minting. Losing one means the next run mints new
ids and every stored run and corpus key that named the old ones stops
resolving. Their keys carry the provider's own market names (`eodhd:nasdaq:AAPL`),
not venue codes, so recoding venues never changes an id.

## Query API

All indexes are built in process at load, from the leaked slices; none is
persisted. Measured on the catalog as of 2026-10-12 (53,517 tickers, 36,751
assets, 22.6 MB of JSON; 63,204 tickers and 38,451 assets since
FinancialData.Net's list was merged on 2026-11-30, 64,219 and 38,550 since OKX's
was on 2026-12-12, not measured again): a release build loads and indexes in 0.20 s, a debug
build in 1.3 s.

| Lookup | Index | Cost |
|---|---|---|
| `get_ticker_by_id`, `get_asset_by_id`, `get_venue` | hash map | O(1); the hot path |
| `get_ticker(provider, market, symbol)` | nested hash maps | O(1); the natural key, exact and case-sensitive |
| `tickers_by_symbol`, `tickers_by_market_and_symbol`, `tickers_by_listing`, `tickers_by_instrument`, `tickers_by_base`, `assets_by_symbol` | hash map to a slice of candidates | O(1) to the slice |
| `get_ticker_by_symbol`, `get_ticker_by_market_and_symbol`, `get_asset_by_symbol` | the slice above | `Some` only when it holds exactly one |
| `providers` | built at load | the providers serving at least one feed, in first-appearance order |
| `tickers_by_venue`, `feed_count`, `feeds_by_provider` | hash map by venue code | O(1); the feeds of a venue, and each provider's count there |
| `base_of`, `quote_of`, `venue_of`, `coverage_of` | pointers filled at load | free; a deserialized ticker falls back to a lookup by id |
| `calendar_of_venue`, `venue_of_broker_exchange` | hash map | O(1) |
| `Calendar::state_at`, `Calendar::sessions_between` | binary search over the sessions | O(log n) |
| `search(query, limit)` | sorted lowercased symbols + lowercased names | binary search for the symbol ranks; one linear scan of asset names for the last rank |

`search` is for a search box. It is case-insensitive and ranked: exact symbol,
then symbol prefix, then the base asset's symbol, then a substring of the base
asset's name; within a rank, catalog order. It returns at most `limit` tickers
and nothing for a blank query.

Lookups keyed by borrowed strings nest one map per key part rather than keying
on a tuple of `&'static str`, because a tuple map cannot be probed with
shorter-lived `&str`s.

### Why no embedded database

Every query a consumer makes is one of the above. A hash map answers each in
constant time, the text search in a few milliseconds, and the whole catalog
loads in a fifth of a second. An embedded database (SQLite via `rusqlite`) would
add a bundled C build on three targets, a decision on where the file lives for
the engine, the Data Plane, CI and the installer, and would answer no query
faster. If the load ever matters, the fallback is a compact binary generated
from the JSON by the merge scripts and embedded with `include_bytes!`; the JSON
stays the source of truth either way, because it diffs.

## Symbol rules

- A ticker's `symbol` is what the provider calls the listing, exactly, case
  included. NGN Market's `ABRpD` is a preferred share of `ABR` and is not
  `ABRPD`. Every lookup but `search` matches it byte for byte.
- Consumers must not fold case or key file system paths by the raw symbol:
  `ABRpD` and `ABRPD` are one directory on NTFS and on default APFS.
- A symbol alone names a ticker only when exactly one ticker carries it. The
  catalog never picks among candidates; a consumer that has only a symbol
  either narrows by venue and provider or shows the candidates.
- An asset's symbol is unique only within an asset type, and not always then:
  `USD` is a currency and an ETF; `A` is one company on the NYSE and another
  elsewhere. `get_asset_by_type_and_symbol` is the usual asset lookup.

## Load-time validation

Loading returns a `CatalogError` (from `Catalog::init`) or panics (from any
lookup) on: unparseable JSON or an unknown broker or provider; a duplicate
asset, ticker or venue id; two tickers with one natural key; a ticker whose
base or quote is not an asset; a ticker on a venue the table does not list; a
ticker whose provider has no coverage default; a calendar that names an
unknown venue or a venue another calendar already names, or whose sessions are
out of order, empty or outside its span; a broker exchange code that maps to an
unknown venue. The test suite loads the
embedded catalog, so a defective merge fails CI rather than a process at start.

## Build prerequisites

- Rust, edition 2024. `cargo test` builds and validates the embedded catalog.
- Python 3.12 or later for the merge scripts; standard library only.
  `calendars.py` needs the IANA time zone database, which Windows lacks
  without the `tzdata` package.
- API keys for a merge: `EODHD_API_KEY` and `NGNMARKET_API_KEY` in the
  environment (or edited into the script). The free EODHD plan allows 20
  requests a day and one exchange and type costs one, which is why downloads
  are cached and reused. `integrate_financialdata.py` reads its key from
  `data/secrets.json` (`{"financialdata": {"api_key": "..."}}`, gitignored) and
  never from the environment; its list is about 35 of the free plan's 300
  requests a day.

## Data pipeline

Run from `data/`:

```bash
python integrate_eodhd.py                 # preview into v3-preview/
python integrate_eodhd.py --in-place      # rewrite v3/
python integrate_ngnmarket.py --in-place
python integrate_financialdata.py --in-place
python integrate_okx.py --in-place        # no key; some minutes, for CoinGecko's rate limit
```

A merge is additive and idempotent. A ticker the catalog already holds is
detected by `(venue, symbol)` among the provider's tickers and left alone;
everything new gets an id from the xref or a freshly minted one. Nothing is
removed: a provider's list reports what traded recently, not what exists.

Commit `v3/assets.json`, `v3/tickers.json` and `v3/xref/<provider>.json`
together. Never commit the cache directories or `v3-preview/`.

## Schema-change checklist

1. Change the JSON writers first (`data/venues.py`, the merge scripts), and run
   them, or write a one-off like `migrate_v3.py` for data that cannot be
   regenerated from a source.
2. Change the Rust types and the loader (`src/data.rs`), adding a
   `CatalogError` variant for each new invariant.
3. Add or change a test under `test/` for each new lookup, and keep
   `test_lookups_agree_with_slices` covering every index.
4. Update this file.
5. Open the paired tickets: the engine (store paths, `/v1/ticker`, `Repository`),
   the Data Plane (corpus keys, `Symbol`), and the GUI (`lib/types/ticker.ts`,
   dataset search). Id-preserving changes need no data migration there; a venue
   recoding does.

## Consumers

- The engine resolves tickers by id on every run, builds its store index from
  `tickers()` and `(provider, market, symbol)`, and serves `/v1/asset` and
  `/v1/ticker` to the GUI, where `q=` is backed by `search`.
- The Data Plane resolves tickers by id and keys its corpus by provider, venue
  and symbol.
- The GUI reaches the catalog only through the engine's API.
