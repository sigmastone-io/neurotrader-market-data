use std::borrow::Cow;

use serde::{Deserialize, Serialize};

use crate::AssetId;
use crate::asset::Asset;
use crate::broker::Broker;
use crate::historical_data_provider::HistoricalDataProvider;
use crate::market::Market;

mod id {
    use id_type::id_type;
    id_type!(TickerId);
}
pub use id::TickerId;

#[derive(Serialize, Deserialize, Clone, Debug, Eq)]
pub struct Ticker {
    pub(crate) id: TickerId,
    pub(crate) symbol: Cow<'static, str>,
    pub(crate) base: AssetId,
    pub(crate) quote: AssetId,
    pub(crate) market: Market,
    /// `None` for a ticker that reached the catalog through a data provider
    /// rather than a venue you can trade through — every EODHD ticker.
    pub(crate) broker: Option<Broker>,
    pub(crate) provider: HistoricalDataProvider,
    /// Filled in by the build script for tickers in the compiled catalog, so
    /// resolving `base` costs a pointer load instead of a hash lookup. A ticker
    /// that was deserialized has `None` here and falls back to `Catalog`.
    #[serde(skip)]
    pub(crate) base_asset: Option<&'static Asset>,
    #[serde(skip)]
    pub(crate) quote_asset: Option<&'static Asset>,
}

impl Ticker {
    pub fn id(&self) -> &TickerId {
        &self.id
    }

    pub fn symbol(&self) -> &str {
        &self.symbol
    }

    pub fn base(&self) -> &AssetId {
        &self.base
    }

    pub fn quote(&self) -> &AssetId {
        &self.quote
    }

    pub fn market(&self) -> &Market {
        &self.market
    }

    pub fn broker(&self) -> Option<&Broker> {
        self.broker.as_ref()
    }

    pub fn provider(&self) -> &HistoricalDataProvider {
        &self.provider
    }
}

impl PartialEq for Ticker {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}
