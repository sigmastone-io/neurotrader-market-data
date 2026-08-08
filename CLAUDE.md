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

To read the catalog the build script actually emitted:

```bash
cat "$(find target -name catalog_data.rs | head -1)"
```

## Build prerequisites

The `id-type` dependency is a private crate fetched over SSH (`ssh://git@github.com/soroush/id-type.git`, branch `dev`). `.cargo/config.toml` sets `net.git-fetch-with-cli = true` so Cargo uses the system `git` (and therefore the developer's SSH agent/keys) instead of its built-in transport. Without a working SSH key for that repository, nothing builds.

## Architecture

This is a library crate (`neurotrader_market_data`) that exposes a static, compile-time reference catalog of tradable assets and tickers. There is no runtime I/O and no network access anywhere in `src/`.

**The catalog is generated at build time.** `build.rs` reads `data/v2/assets.json` and `data/v2/tickers.json` and emits `$OUT_DIR/catalog_data.rs`: `static ASSETS: [Asset; N]`, `static TICKERS: [Ticker; N]`, and `phf::Map` lookup tables whose values are `&'static Asset` / `&'static Ticker` pointing into those arrays. `src/generated.rs` is a thin module that `include!`s the result. There is no runtime parsing and no allocation — the catalog lives in `.rodata`. Malformed data is a **build** failure with a message naming the offending entry, not a runtime error.

**`Catalog` is a zero-sized handle.** It holds nothing; `Catalog::new()` is `const` and free, and every lookup returns `&'static`. Callers can store what they get without keeping the `Catalog` — or any owner — alive. Adding a lookup dimension means another `phf::Map` in `build.rs` plus an accessor.

**Const-constructibility drives the field types.** String fields are `Cow<'static, str>` so generated entries can be `Cow::Borrowed("BTC")` while wire data still deserializes into owned values; IDs are built as `AssetId(Uuid::from_bytes([..]))` because `Uuid::parse_str` is not `const`. Struct fields are `pub(crate)` so the generated module can name them. Keep any new field const-constructible or the build script cannot emit it.

**Ticker cross-references are pre-resolved.** `Ticker` carries `#[serde(skip)] base_asset/quote_asset: Option<&'static Asset>`, filled in by the build script. `Catalog::base_of` / `quote_of` return those directly for catalog tickers and fall back to an ID lookup for deserialized ones, so both kinds of `Ticker` work and the common path costs a pointer load.

**Identity is the ID, nothing else.** `Asset`, its three variants, and `Ticker` all hand-implement `PartialEq` and `Hash` over the `id` field only — the derived structural equality is deliberately not used. Two assets with the same ID but different names are equal. Preserve this when adding fields.

**Assets are an internally tagged enum.** `Asset` is `#[serde(tag = "type", rename_all = "snake_case")]` over `FiatAsset` / `CryptoAsset` / `StockAsset`, so JSON entries carry a `"type"` discriminator. The accessors on `Asset` (`symbol()`, `name()`, `sign()`, …) exist to flatten that variance for callers; `sign()` returns `Option` because stocks have none and crypto signs are optional. Adding a new asset class means a new struct, a new enum variant, and an arm in every match in `src/asset.rs`.

**Fields commented out in the structs are intentional TODOs** — `iso_4217` on fiat, `isin` on stock. They are not yet present in the generated JSON.

**IDs are newtypes.** `AssetId` and `TickerId` come from the `id_type!` macro (private `id-type` crate), each declared inside a private `mod id` block and re-exported. They are UUID-backed and constructed in tests via `AssetId::from("<uuid string>")`.

## Data generation pipeline

`data/*.ipynb` are the source of the JSON that `src/` compiles in. They run from the `data/` directory (paths inside are relative to it) and write into `data/v2/`.

- `assets.ipynb` — downloads the CoinMarketCap cryptocurrency and fiat maps (needs `COIN_MARKET_CAP_API_KEY` in the environment) and the Binance `exchangeInfo.json`, caching each to `data/v2/<source>/`; downloads are skipped if the file already exists. Emits `data/v2/assets.json` with freshly minted UUIDs.
- `tickers.ipynb` — joins Binance `exchangeInfo.json` symbols against `assets.json`, keeping only pairs whose base *and* quote assets exist in the catalog. Emits `data/v2/tickers.json`.
- `fix-provider.ipynb` — one-off migration that backfilled the `provider` field on every ticker.

Regenerating `assets.json` mints new UUIDs and therefore invalidates the hard-coded UUIDs asserted in `test/catalog.rs` and any downstream consumer. Prefer targeted migration notebooks (the `fix-provider.ipynb` pattern) over re-running `assets.ipynb` wholesale.

Schema changes must be made in four places at once: the notebook that emits the field, the JSON files themselves, the Rust struct, and `build.rs`. The build script reads the JSON as untyped `serde_json::Value` — it cannot depend on the crate it builds — so its field names are a second, unchecked copy of the schema. A field added to a struct but not to `build.rs` is a compile error in the generated code; a field added to the JSON but not to `build.rs` is silently dropped.

**A ticker's venue fields are closed enums**, each `#[serde(rename_all = "lowercase")]` with a single `Binance` variant today: `Market` (`src/market.rs`), `Broker` (`src/broker.rs`), `HistoricalDataProvider` (`src/historical_data_provider.rs`). `Market` and `Broker` are deliberately separate types despite holding the same value for every current ticker — a trading venue and the broker used to reach it are different things.

Adding a venue means a variant in the enum, an arm in the matching `build.rs` match, and the value in the ticker generation notebook. Unknown values cannot reach the compiled catalog: `build.rs` panics naming the ticker (`unknown market "coinbase" for EOSETH`), and even without that arm the generated code would name a variant that does not exist. Off the wire the same value is a `Deserialize` error (``unknown variant `coinbase` ``) — runtime, since the compiler never sees that data.

**Symbol lookups assume symbols are globally unique.** `ASSET_BY_SYMBOL` and `TICKER_BY_SYMBOL` are keyed on the bare symbol. All 2992 tickers are currently `Market::Binance`, so this holds; the day a second market lands, `phf_codegen` will panic at build time on the duplicate key rather than silently keeping one. Keying on `(market, symbol)` is the fix when that happens.

## Communication style

The repo carries always-on agent rule files (`AGENTS.md`, `.cursor/rules/caveman.mdc`, `.windsurf/rules/caveman.md`, `.clinerules/caveman.md`, `.github/copilot-instructions.md`) asking for terse, compressed chat responses with full technical accuracy. That applies to conversational replies only — code, comments, commit messages, and PR descriptions are written in normal prose.
