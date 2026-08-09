//! The catalog data, parsed once per process.
//!
//! The JSON lives in the binary via `include_str!`, so loading it needs no file
//! access and the crate still does no I/O. What it does need is one parse, on
//! first use.
//!
//! The parsed data is then leaked on purpose. The catalog is process-lifetime
//! data that is never modified and never dropped, and leaking it is what lets
//! every lookup hand back a `&'static` reference — no lock, no guard, no
//! reference count, and callers can keep what they get without holding on to
//! anything.
//!
//! This replaces a build script that emitted the same catalog as `static` Rust.
//! That version put the data in `.rodata` and made malformed input a build
//! failure, but 18 MB of JSON became 39 MB of generated source and cost four
//! minutes of `rustc` per build. The checks it performed at build time are the
//! [`CatalogError`] variants below, now reported on first use.

use std::collections::HashMap;
use std::fmt;
use std::sync::OnceLock;

use crate::asset::{Asset, AssetId};
use crate::ticker::{Ticker, TickerId};

const ASSETS_JSON: &str = include_str!("../data/v2/assets.json");
const TICKERS_JSON: &str = include_str!("../data/v2/tickers.json");

/// Only ever used to name a file in an error message.
const ASSETS_PATH: &str = "data/v2/assets.json";
const TICKERS_PATH: &str = "data/v2/tickers.json";

/// Which side of a ticker an asset reference sits on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    Base,
    Quote,
}

impl fmt::Display for Side {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Side::Base => "base",
            Side::Quote => "quote",
        })
    }
}

/// Why the embedded catalog could not be loaded.
///
/// Every variant is a defect in `data/v2/*.json` rather than anything a caller
/// did, which is why the lookups panic on it and only [`crate::Catalog::init`]
/// hands it back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CatalogError {
    /// The file is not valid JSON, or does not match the catalog schema. This
    /// covers an unknown market, broker or provider too: deserialization
    /// rejects those as unknown enum variants.
    Parse { file: &'static str, message: String },
    /// Two assets claim the same id.
    DuplicateAssetId(AssetId),
    /// Two tickers claim the same id.
    DuplicateTickerId(TickerId),
    /// A ticker names a base or quote asset the catalog does not hold.
    DanglingAsset {
        ticker: TickerId,
        symbol: String,
        side: Side,
        asset: AssetId,
    },
}

impl fmt::Display for CatalogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CatalogError::Parse { file, message } => write!(f, "{file}: {message}"),
            CatalogError::DuplicateAssetId(id) => {
                write!(f, "{ASSETS_PATH}: duplicate asset id {id}")
            }
            CatalogError::DuplicateTickerId(id) => {
                write!(f, "{TICKERS_PATH}: duplicate ticker id {id}")
            }
            CatalogError::DanglingAsset {
                ticker,
                symbol,
                side,
                asset,
            } => write!(
                f,
                "{TICKERS_PATH}: {symbol} ({ticker}) {side} {asset} is not in the catalog"
            ),
        }
    }
}

impl std::error::Error for CatalogError {}

/// The catalog and its lookup tables. Reached only through [`get`] or [`load`].
pub(crate) struct Data {
    pub(crate) assets: &'static [Asset],
    pub(crate) tickers: &'static [Ticker],
    pub(crate) asset_by_id: HashMap<u128, &'static Asset>,
    pub(crate) assets_by_symbol: HashMap<&'static str, Vec<&'static Asset>>,
    pub(crate) ticker_by_id: HashMap<u128, &'static Ticker>,
    pub(crate) tickers_by_symbol: HashMap<&'static str, Vec<&'static Ticker>>,
}

static CATALOG: OnceLock<Result<Data, CatalogError>> = OnceLock::new();

/// The catalog, parsing it if this is the first call.
///
/// The fast path once loaded is an atomic load, so callers do not need to
/// arrange for [`load`] to have run first.
///
/// # Panics
///
/// If the embedded data is malformed. That is a defect in this crate's own
/// files, not a condition a caller can handle, so the lookups do not force
/// every call site to unwrap. Use [`load`] to see the error instead.
pub(crate) fn get() -> &'static Data {
    load().unwrap_or_else(|e| panic!("neurotrader-market-data: {e}"))
}

/// The catalog, parsing it if this is the first call, reporting a malformed
/// catalog rather than panicking on it.
pub(crate) fn load() -> Result<&'static Data, CatalogError> {
    CATALOG.get_or_init(parse).as_ref().map_err(Clone::clone)
}

fn parse() -> Result<Data, CatalogError> {
    let assets: Vec<Asset> =
        serde_json::from_str(ASSETS_JSON).map_err(|e| CatalogError::Parse {
            file: ASSETS_PATH,
            message: e.to_string(),
        })?;
    let assets: &'static [Asset] = Vec::leak(assets);

    let mut asset_by_id = HashMap::with_capacity(assets.len());
    let mut assets_by_symbol: HashMap<&'static str, Vec<&'static Asset>> = HashMap::new();
    for asset in assets {
        if asset_by_id.insert(asset.id().as_u128(), asset).is_some() {
            return Err(CatalogError::DuplicateAssetId(*asset.id()));
        }
        assets_by_symbol
            .entry(asset.symbol())
            .or_default()
            .push(asset);
    }

    let mut tickers: Vec<Ticker> =
        serde_json::from_str(TICKERS_JSON).map_err(|e| CatalogError::Parse {
            file: TICKERS_PATH,
            message: e.to_string(),
        })?;
    // Resolved before leaking, so nothing ever mutates data that is already
    // `&'static`.
    for ticker in &mut tickers {
        let base = resolve(&asset_by_id, ticker, Side::Base)?;
        let quote = resolve(&asset_by_id, ticker, Side::Quote)?;
        ticker.base_asset = Some(base);
        ticker.quote_asset = Some(quote);
    }
    let tickers: &'static [Ticker] = Vec::leak(tickers);

    let mut ticker_by_id = HashMap::with_capacity(tickers.len());
    let mut tickers_by_symbol: HashMap<&'static str, Vec<&'static Ticker>> = HashMap::new();
    for ticker in tickers {
        if ticker_by_id.insert(ticker.id().as_u128(), ticker).is_some() {
            return Err(CatalogError::DuplicateTickerId(*ticker.id()));
        }
        tickers_by_symbol
            .entry(ticker.symbol())
            .or_default()
            .push(ticker);
    }

    Ok(Data {
        assets,
        tickers,
        asset_by_id,
        assets_by_symbol,
        ticker_by_id,
        tickers_by_symbol,
    })
}

fn resolve(
    asset_by_id: &HashMap<u128, &'static Asset>,
    ticker: &Ticker,
    side: Side,
) -> Result<&'static Asset, CatalogError> {
    let id = match side {
        Side::Base => *ticker.base(),
        Side::Quote => *ticker.quote(),
    };
    asset_by_id
        .get(&id.as_u128())
        .copied()
        .ok_or_else(|| CatalogError::DanglingAsset {
            ticker: *ticker.id(),
            symbol: ticker.symbol().to_owned(),
            side,
            asset: id,
        })
}
