use serde::Deserialize;

use crate::Id;

#[derive(Deserialize, Clone, Eq)]
pub struct Ticker {
    id: Id,
    symbol: String,
    base: Id,
    quote: Id,
    market: String,
    broker: String,
}

impl Ticker {
    pub fn id(&self) -> &Id {
        &self.id
    }

    pub fn symbol(&self) -> &str {
        &self.symbol
    }

    pub fn base(&self) -> &Id {
        &self.base
    }

    pub fn quote(&self) -> &Id {
        &self.quote
    }

    pub fn market(&self) -> &str {
        &self.market
    }

    pub fn broker(&self) -> &str {
        &self.broker
    }
}

impl PartialEq for Ticker {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}
