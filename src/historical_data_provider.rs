use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Eq, PartialEq, Hash, Debug, Copy)]
#[serde(rename_all = "lowercase")]
pub enum HistoricalDataProvider {
    Binance,
    Eodhd,
    /// NGN Market (`api.ngnmarket.com`): NGX listings, and a US dataset from
    /// 2021-08-03. Serialized `ngnmarket`.
    NgnMarket,
}
