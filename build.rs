//! Turns the JSON catalog in `data/v2/` into `static` Rust data.
//!
//! The output is written to `$OUT_DIR/catalog_data.rs` and pulled in by
//! `src/generated.rs`. Everything it emits is a `const`-constructible
//! expression, so the catalog ends up in `.rodata` with no runtime parsing and
//! no heap allocation.
//!
//! The JSON is read as untyped `serde_json::Value` rather than through the
//! crate's own structs: a build script cannot depend on the crate it builds.
//! That means the field names below are a second copy of the schema — when a
//! field is added to `Asset` or `Ticker`, it has to be added here too.

use std::collections::{BTreeMap, HashMap};
use std::env;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use serde_json::Value;

const ASSETS_JSON: &str = "data/v2/assets.json";
const TICKERS_JSON: &str = "data/v2/tickers.json";

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={ASSETS_JSON}");
    println!("cargo:rerun-if-changed={TICKERS_JSON}");

    let assets = read_array(ASSETS_JSON);
    let tickers = read_array(TICKERS_JSON);

    let mut out = String::new();
    let asset_index = emit_assets(&mut out, &assets);
    emit_tickers(&mut out, &tickers, &asset_index);

    let dest =
        Path::new(&env::var("OUT_DIR").expect("OUT_DIR is set by cargo")).join("catalog_data.rs");
    fs::write(&dest, out).unwrap_or_else(|e| panic!("failed to write {}: {e}", dest.display()));
}

fn read_array(path: &str) -> Vec<Value> {
    let text = fs::read_to_string(path).unwrap_or_else(|e| panic!("failed to read {path}: {e}"));
    match serde_json::from_str(&text) {
        Ok(Value::Array(items)) => items,
        Ok(_) => panic!("{path}: expected a top-level JSON array"),
        Err(e) => panic!("{path}: invalid JSON: {e}"),
    }
}

/// Emits `ASSETS` plus its symbol and ID lookup maps.
///
/// Returns the position of every asset in `ASSETS`, keyed by ID string, so the
/// ticker pass can resolve `base`/`quote` to a `&'static Asset` at build time.
fn emit_assets(out: &mut String, assets: &[Value]) -> HashMap<String, usize> {
    let mut index = HashMap::with_capacity(assets.len());
    let mut by_symbol: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    let mut by_id = phf_codegen::Map::new();

    writeln!(out, "pub static ASSETS: [Asset; {}] = [", assets.len()).unwrap();
    for (i, asset) in assets.iter().enumerate() {
        let id = string_field(asset, "id", ASSETS_JSON);
        let symbol = string_field(asset, "symbol", ASSETS_JSON);
        let name = string_field(asset, "name", ASSETS_JSON);
        let sign = asset.get("sign").and_then(Value::as_str);
        let id_expr = uuid_expr("AssetId", id);

        let variant = match string_field(asset, "type", ASSETS_JSON) {
            "fiat" => {
                let sign =
                    sign.unwrap_or_else(|| panic!("{ASSETS_JSON}: fiat {symbol} has no sign"));
                format!(
                    "Asset::Fiat(FiatAsset {{ id: {id_expr}, symbol: {}, name: {}, sign: {} }})",
                    cow(symbol),
                    cow(name),
                    cow(sign),
                )
            }
            "crypto" => {
                let sign = match sign {
                    Some(s) => format!("Some({})", cow(s)),
                    None => "None".to_owned(),
                };
                format!(
                    "Asset::Crypto(CryptoAsset {{ id: {id_expr}, symbol: {}, name: {}, sign: {sign} }})",
                    cow(symbol),
                    cow(name),
                )
            }
            "stock" => format!(
                "Asset::Stock(StockAsset {{ id: {id_expr}, symbol: {}, name: {} }})",
                cow(symbol),
                cow(name),
            ),
            "etf" => format!(
                "Asset::Etf(EtfAsset {{ id: {id_expr}, symbol: {}, name: {} }})",
                cow(symbol),
                cow(name),
            ),
            "fund" => format!(
                "Asset::Fund(FundAsset {{ id: {id_expr}, symbol: {}, name: {} }})",
                cow(symbol),
                cow(name),
            ),
            other => panic!("{ASSETS_JSON}: unknown asset type {other:?} for {symbol}"),
        };
        writeln!(out, "    {variant},").unwrap();

        if index.insert(id.to_owned(), i).is_some() {
            panic!("{ASSETS_JSON}: duplicate asset id {id}");
        }
        by_symbol.entry(symbol.to_owned()).or_default().push(i);
        by_id.entry(uuid_key(id), &format!("&ASSETS[{i}]"));
    }
    writeln!(out, "];\n").unwrap();

    writeln!(
        out,
        "pub static ASSET_BY_SYMBOL: phf::Map<&'static str, &'static [&'static Asset]> = {};\n",
        symbol_groups(by_symbol, "ASSETS").build()
    )
    .unwrap();
    writeln!(
        out,
        "pub static ASSET_BY_ID: phf::Map<u128, &'static Asset> = {};\n",
        by_id.build()
    )
    .unwrap();

    index
}

/// Builds a symbol map whose values are `&'static [&'static T]`.
///
/// A symbol identifies at most one entry only while the catalog holds a single
/// venue. Across venues it does not: `A` is a company on the NYSE and something
/// else elsewhere, and the same ticker symbol trades on several markets. Keying
/// on the bare symbol and storing every match keeps the lookup allocation-free
/// and lets `phf_codegen` build the map at all — a duplicate key panics it.
fn symbol_groups(groups: BTreeMap<String, Vec<usize>>, array: &str) -> phf_codegen::Map<String> {
    let mut map = phf_codegen::Map::new();
    for (symbol, slots) in groups {
        let mut value = String::from("&[");
        for (n, slot) in slots.iter().enumerate() {
            if n > 0 {
                value.push_str(", ");
            }
            write!(value, "&{array}[{slot}]").unwrap();
        }
        value.push(']');
        map.entry(symbol, &value);
    }
    map
}

fn emit_tickers(out: &mut String, tickers: &[Value], asset_index: &HashMap<String, usize>) {
    let mut seen_ids = HashMap::with_capacity(tickers.len());
    let mut by_symbol: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    let mut by_id = phf_codegen::Map::new();

    writeln!(out, "pub static TICKERS: [Ticker; {}] = [", tickers.len()).unwrap();
    for (i, ticker) in tickers.iter().enumerate() {
        let id = string_field(ticker, "id", TICKERS_JSON);
        let symbol = string_field(ticker, "symbol", TICKERS_JSON);
        let base = string_field(ticker, "base", TICKERS_JSON);
        let quote = string_field(ticker, "quote", TICKERS_JSON);
        let market = match string_field(ticker, "market", TICKERS_JSON) {
            "binance" => "Market::Binance",
            "nyse" => "Market::Nyse",
            "nyse arca" => "Market::NyseArca",
            "nyse mkt" => "Market::NyseMkt",
            "nasdaq" => "Market::Nasdaq",
            "amex" => "Market::Amex",
            "bats" => "Market::Bats",
            "us" => "Market::Us",
            "pink" => "Market::Pink",
            "otcqb" => "Market::OtcQb",
            "otcqx" => "Market::OtcQx",
            "otcce" => "Market::OtcCe",
            "otcbb" => "Market::OtcBb",
            "otcgrey" => "Market::OtcGrey",
            "otcmkts" => "Market::OtcMkts",
            "nmfqs" => "Market::Nmfqs",
            "lse" => "Market::Lse",
            "xetra" => "Market::Xetra",
            "to" => "Market::Toronto",
            other => panic!("{TICKERS_JSON}: unknown market {other:?} for {symbol}"),
        };
        // A ticker that came from a data provider has no broker.
        let broker = match ticker.get("broker") {
            None | Some(Value::Null) => "None".to_owned(),
            Some(Value::String(name)) => match name.as_str() {
                "binance" => "Some(Broker::Binance)".to_owned(),
                other => panic!("{TICKERS_JSON}: unknown broker {other:?} for {symbol}"),
            },
            Some(other) => panic!("{TICKERS_JSON}: broker for {symbol} is not a string: {other}"),
        };
        let provider = match string_field(ticker, "provider", TICKERS_JSON) {
            "binance" => "HistoricalDataProvider::Binance",
            "eodhd" => "HistoricalDataProvider::Eodhd",
            other => panic!("{TICKERS_JSON}: unknown provider {other:?} for {symbol}"),
        };

        let base_slot = asset_index.get(base).unwrap_or_else(|| {
            panic!("{TICKERS_JSON}: {symbol} base {base} is not in the catalog")
        });
        let quote_slot = asset_index.get(quote).unwrap_or_else(|| {
            panic!("{TICKERS_JSON}: {symbol} quote {quote} is not in the catalog")
        });

        writeln!(
            out,
            "    Ticker {{ id: {}, symbol: {}, base: {}, quote: {}, market: {market}, \
             broker: {broker}, provider: {provider}, base_asset: Some(&ASSETS[{base_slot}]), \
             quote_asset: Some(&ASSETS[{quote_slot}]) }},",
            uuid_expr("TickerId", id),
            cow(symbol),
            uuid_expr("AssetId", base),
            uuid_expr("AssetId", quote),
        )
        .unwrap();

        if seen_ids.insert(id.to_owned(), i).is_some() {
            panic!("{TICKERS_JSON}: duplicate ticker id {id}");
        }
        by_symbol.entry(symbol.to_owned()).or_default().push(i);
        by_id.entry(uuid_key(id), &format!("&TICKERS[{i}]"));
    }
    writeln!(out, "];\n").unwrap();

    writeln!(
        out,
        "pub static TICKER_BY_SYMBOL: phf::Map<&'static str, &'static [&'static Ticker]> = {};\n",
        symbol_groups(by_symbol, "TICKERS").build()
    )
    .unwrap();
    writeln!(
        out,
        "pub static TICKER_BY_ID: phf::Map<u128, &'static Ticker> = {};\n",
        by_id.build()
    )
    .unwrap();
}

fn string_field<'a>(value: &'a Value, field: &str, path: &str) -> &'a str {
    value
        .get(field)
        .and_then(Value::as_str)
        .unwrap_or_else(|| panic!("{path}: entry is missing a string field {field:?}: {value}"))
}

/// A Rust string literal. `Debug` for `str` escapes exactly what Rust needs.
fn cow(s: &str) -> String {
    format!("Cow::Borrowed({s:?})")
}

/// `AssetId(Uuid::from_bytes([..]))` — a `const` expression, unlike parsing.
fn uuid_expr(newtype: &str, uuid: &str) -> String {
    let bytes = uuid_bytes(uuid);
    let mut list = String::new();
    for (i, b) in bytes.iter().enumerate() {
        if i > 0 {
            list.push_str(", ");
        }
        write!(list, "0x{b:02x}").unwrap();
    }
    format!("{newtype}(Uuid::from_bytes([{list}]))")
}

/// The phf key for a UUID. Matches `Uuid::as_u128`, which is big-endian.
fn uuid_key(uuid: &str) -> u128 {
    u128::from_be_bytes(uuid_bytes(uuid))
}

fn uuid_bytes(uuid: &str) -> [u8; 16] {
    let hex: Vec<u8> = uuid
        .bytes()
        .filter(|&b| b != b'-')
        .map(|b| match b {
            b'0'..=b'9' => b - b'0',
            b'a'..=b'f' => b - b'a' + 10,
            b'A'..=b'F' => b - b'A' + 10,
            _ => panic!("{uuid:?} is not a UUID"),
        })
        .collect();
    assert_eq!(hex.len(), 32, "{uuid:?} is not a UUID");

    let mut bytes = [0u8; 16];
    for (byte, pair) in bytes.iter_mut().zip(hex.chunks_exact(2)) {
        *byte = (pair[0] << 4) | pair[1];
    }
    bytes
}
