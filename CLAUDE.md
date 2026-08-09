# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Commands

```bash
cargo build
cargo test
cargo test --test mod catalog::tests::test_tickers   # single test
cargo clippy --all-targets
cargo fmt
```

`cargo test` runs the integration suite in `test/mod.rs`. Note the directory is `test/`, not the Cargo default `tests/` — it is wired up explicitly by the `[[test]] name = "mod"` section in `Cargo.toml`, so a new test module must be declared in `test/mod.rs` to be compiled at all.

## Build prerequisites

The `id-type` dependency is a private crate fetched over SSH (`ssh://git@github.com/soroush/id-type.git`, branch `dev`). `.cargo/config.toml` sets `net.git-fetch-with-cli = true` so Cargo uses the system `git` (and therefore the developer's SSH agent/keys) instead of its built-in transport. Without a working SSH key for that repository, nothing builds.

## Architecture

This is a library crate (`neurotrader_market_data`) that exposes a static reference catalog of tradable assets and tickers. There is no file I/O and no network access anywhere in `src/`.

**The catalog is parsed once per process, from JSON embedded in the binary.** `src/data.rs` pulls `data/v2/assets.json` and `data/v2/tickers.json` in with `include_str!`, parses them on first use behind a `OnceLock`, and deliberately leaks the result with `Vec::leak`. The catalog is process-lifetime data that is never modified and never dropped, and leaking it is what lets every lookup return `&'static` with no lock, guard or reference count. Lookup tables are plain `HashMap`s over the leaked slices. Malformed data is a `CatalogError` — the lookups panic on it, and `Catalog::init()` is the checked form.

**This used to be a build script**, which emitted the same catalog as `static` Rust with `phf` maps in `.rodata`. It was replaced because 18 MB of JSON became 39 MB of generated source: `cargo build --timings` put the build script at 3.6 s and `rustc` at **250.9 s** (179 s frontend, 71 s codegen). Runtime parsing takes 76 ms in release and brings a rebuild down to ~1.6 s. Do not reintroduce compile-time codegen — the cost scales linearly with the catalog, and EODHD alone lists ~70 exchanges. What the old build script checked at build time is checked at load time now, and `test/data.rs` asserts the shipped data passes.

**`Catalog` is a zero-sized handle.** It holds nothing; `Catalog::new()` is `const` and free, and every lookup returns `&'static`. Callers can store what they get without keeping the `Catalog` — or any owner — alive. Adding a lookup dimension means another map in `Data` (`src/data.rs`), populated in `parse`, plus an accessor.

**Loading is lazy but explicit if you want it.** Every lookup calls `data::get()`, which loads on first use; once loaded the fast path is an atomic load. `Catalog::init()` moves that ~76 ms somewhere of the caller's choosing and returns `Result<(), CatalogError>` instead of panicking. It is idempotent and safe to race — `OnceLock` guarantees exactly one parse, so a race cannot leak a second copy of the catalog.

**Field types are ordinary.** String fields are `Cow<'static, str>` so a hand-built value can borrow from literals while catalog and wire data own theirs. Struct fields are `pub(crate)` so `src/data.rs` can fill in the cross-references. Nothing has to be `const`-constructible any more — that constraint came from the build script and is gone, so a new field can be a `String`, a date, or anything else `Deserialize` handles.

**Ticker cross-references are pre-resolved.** `Ticker` carries `#[serde(skip)] base_asset/quote_asset: Option<&'static Asset>`, filled in while the catalog loads — before the tickers are leaked, so nothing ever mutates data that is already `&'static`. `Catalog::base_of` / `quote_of` return those directly for catalog tickers and fall back to an ID lookup for deserialized ones, so both kinds of `Ticker` work and the common path costs a pointer load.

**Identity is the ID, nothing else.** `Asset`, its three variants, and `Ticker` all hand-implement `PartialEq` and `Hash` over the `id` field only — the derived structural equality is deliberately not used. Two assets with the same ID but different names are equal. Preserve this when adding fields.

**Assets are an internally tagged enum.** `Asset` is `#[serde(tag = "type", rename_all = "snake_case")]` over `FiatAsset` / `CryptoAsset` / `StockAsset` / `EtfAsset` / `FundAsset`, so JSON entries carry a `"type"` discriminator. The accessors on `Asset` (`symbol()`, `name()`, `sign()`, …) exist to flatten that variance for callers; `sign()` returns `Option` because stocks, ETFs and funds have none and crypto signs are optional. Adding a new asset class means a new struct, a new enum variant, and an arm in every match in `src/asset.rs`. `EtfAsset` and `FundAsset` are structurally identical to `StockAsset` today and exist to keep the distinction the source data makes; an ETF trades on a venue like a share, a fund is subscribed to at its net asset value. Nothing in the compiled catalog is an ETF or a fund yet.

**Fields commented out in the structs are intentional TODOs** — `iso_4217` on fiat, `isin` on stock, ETF and fund. `isin` *is* emitted into `assets.json` by `data/integrate_eodhd.py`, and serde ignores it until the field is uncommented.

**IDs are newtypes.** `AssetId` and `TickerId` come from the `id_type!` macro (private `id-type` crate), each declared inside a private `mod id` block and re-exported. They are UUID-backed and constructed in tests via `AssetId::from("<uuid string>")`.

## Data generation pipeline

`data/*.ipynb` are the source of the JSON that `src/` compiles in. They run from the `data/` directory (paths inside are relative to it) and write into `data/v2/`.

- `assets.ipynb` — downloads the CoinMarketCap cryptocurrency and fiat maps (needs `COIN_MARKET_CAP_API_KEY` in the environment) and the Binance `exchangeInfo.json`, caching each to `data/v2/<source>/`; downloads are skipped if the file already exists. Emits `data/v2/assets.json` with freshly minted UUIDs.
- `tickers.ipynb` — joins Binance `exchangeInfo.json` symbols against `assets.json`, keeping only pairs whose base *and* quote assets exist in the catalog. Emits `data/v2/tickers.json`.
- `fix-provider.ipynb` — one-off migration that backfilled the `provider` field on every ticker.

`data/integrate_eodhd.py` is not a notebook and works differently from the ones above: it *merges* the EODHD catalog into an existing `assets.json` / `tickers.json` rather than regenerating them. It is additive and idempotent — existing entries keep their UUIDs, nothing is ever deleted, and re-running it changes nothing. `data/v2/xref/eodhd.json` maps each instrument's natural key (ISIN, else exchange plus code) to the UUID it was assigned; it is committed, and losing it makes the next run mint new UUIDs for everything. Default is a preview write into `data/v2-preview/`; `--in-place` overwrites the catalog. Raw responses cache to `data/v2/eodhd/` (gitignored), which matters because the free EODHD plan allows 20 requests a day and each (exchange, type) pair costs one.

An EODHD ticker has `"broker": null` — EODHD is a data provider, not a venue you trade through — and its `market` is the per-row `Exchange` (`nasdaq`, `lse`), not the exchange code the request was grouped under (`US`). Merging EODHD data in-place therefore requires, in `src/`: `Ticker::broker` as `Option<Broker>`, a `Market` variant per venue, `HistoricalDataProvider::Eodhd`, and symbol lookups that can be disambiguated by `(market, symbol)` / `(type, symbol)` — `AAPL` lists on several venues and crypto `SOL` collides with stock `SOL`. The hard-coded counts and UUIDs in `test/catalog.rs` also had to move.

Regenerating `assets.json` mints new UUIDs and therefore invalidates the hard-coded UUIDs asserted in `test/catalog.rs` and any downstream consumer. Prefer targeted migration notebooks (the `fix-provider.ipynb` pattern) over re-running `assets.ipynb` wholesale.

Schema changes must be made in three places at once: the notebook or script that emits the field, the JSON files themselves, and the Rust struct. It used to be four — the build script held a second, unchecked copy of the schema, and a field added to the JSON but not to it was silently dropped. `src/data.rs` deserializes through the crate's own types, so there is only one copy now. A field present in the JSON but not on the struct is still ignored, since nothing sets `deny_unknown_fields`; a non-optional field on the struct but missing from the JSON is a load error naming it.

**A ticker's venue fields are closed enums**, each `#[serde(rename_all = "lowercase")]`: `Market` (`src/market.rs`), `Broker` (`src/broker.rs`), `HistoricalDataProvider` (`src/historical_data_provider.rs`). `Market` and `Broker` are deliberately separate types — a trading venue and the broker used to reach it are different things, and `Ticker::broker` is `Option<Broker>` precisely because most venues in the catalog arrive through EODHD, which is a data provider you cannot trade through. Variants whose serialized form contains a space (`nyse arca`, `nyse mkt`) or does not match the name (`to` for Toronto) carry an explicit `#[serde(rename)]`.

Adding a venue means a variant in the enum plus the value in the script or notebook that emits the ticker — there is no longer a `build.rs` match to keep in step. An unknown value is the same `Deserialize` error (``unknown variant `coinbase` ``) whether it arrives off the wire or out of the embedded catalog; in the latter case it surfaces as `CatalogError::Parse` when the catalog loads. This used to be caught at build time, so the test suite has to carry that weight now.

**Symbols are not unique, and the symbol maps say so.** `assets_by_symbol` and `tickers_by_symbol` in `Data` are keyed on the bare symbol but hold every entry carrying it, and the accessors hand out `&'static [&'static Asset]` / `&'static [&'static Ticker]`. A single-valued map is simply wrong once a second venue lands — 1543 asset symbols and 2071 ticker symbols are duplicated in the merged catalog. Keying on the bare symbol also keeps lookups allocation-free, which a composite `market:symbol` key would not, since building one means formatting a string on every call.

`get_asset_by_symbol` and `get_ticker_by_symbol` return `Some` only when the symbol names exactly one entry, and `None` when it is ambiguous — never a silently chosen candidate. The disambiguating lookups are `get_asset_by_type_and_symbol` (`USD` is both a currency and an NYSE Arca ETF) and `get_ticker_by_market_and_symbol`; `assets_by_symbol` / `tickers_by_symbol` hand back every candidate. A market and a symbol together do identify at most one ticker.

## Communication style

The repo carries always-on agent rule files (`AGENTS.md`, `.cursor/rules/caveman.mdc`, `.windsurf/rules/caveman.md`, `.clinerules/caveman.md`, `.github/copilot-instructions.md`) asking for terse, compressed chat responses with full technical accuracy. That applies to conversational replies only — code, comments, commit messages, and PR descriptions are written in normal prose.
