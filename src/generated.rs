//! The compiled catalog: `static` assets and tickers plus perfect-hash lookup
//! maps over them, all generated from `data/v2/*.json` by `build.rs`.
//!
//! Nothing here is written by hand. The names below are the ones the generated
//! code refers to unqualified.

use std::borrow::Cow;

use uuid::Uuid;

// `StockAsset` is unused while the generated data holds no stocks.
#[allow(unused_imports)]
use crate::asset::{Asset, AssetId, CryptoAsset, FiatAsset, StockAsset};
use crate::broker::Broker;
use crate::historical_data_provider::HistoricalDataProvider;
use crate::market::Market;
use crate::ticker::{Ticker, TickerId};

include!(concat!(env!("OUT_DIR"), "/catalog_data.rs"));
