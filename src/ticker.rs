use serde::{Deserialize, Serialize};

use crate::AssetId;

mod id {
    use id_type::id_type;
    id_type!(TickerId);
}
pub use id::TickerId;
use crate::historical_data_provider::HistoricalDataProvider;

#[derive(Serialize, Deserialize, Clone, Eq)]
pub struct Ticker {
    id: TickerId,
    symbol: String,
    base: AssetId,
    quote: AssetId,
    market: String,
    broker: String,
    provider: HistoricalDataProvider,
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

    pub fn market(&self) -> &str {
        &self.market
    }

    pub fn broker(&self) -> &str {
        &self.broker
    }
    
    pub fn provider(&self) -> &HistoricalDataProvider {&self.provider}
}

impl PartialEq for Ticker {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}
