use serde::{Deserialize, Serialize};

/// The trading venue a ticker is listed on.
///
/// Kept separate from [`crate::broker::Broker`]: a venue and the broker used to
/// reach it are different things, and merging them is hard to undo. Most of the
/// venues below have no broker at all in the catalog — they arrive through
/// EODHD, which is a data provider.
///
/// The serialized form is whatever the source data calls the venue: for EODHD
/// that is the per-symbol `Exchange` field, which is the real venue (`nasdaq`)
/// rather than the exchange code a request was grouped under (`us`).
#[derive(Serialize, Deserialize, Clone, Eq, PartialEq, Hash, Debug, Copy)]
#[serde(rename_all = "lowercase")]
pub enum Market {
    Binance,
    Nyse,
    #[serde(rename = "nyse arca")]
    NyseArca,
    #[serde(rename = "nyse mkt")]
    NyseMkt,
    Nasdaq,
    Amex,
    Bats,
    /// EODHD's catch-all for a US listing it did not attribute to a venue.
    Us,
    Pink,
    OtcQb,
    OtcQx,
    OtcCe,
    OtcBb,
    OtcGrey,
    OtcMkts,
    Nmfqs,
    Lse,
    Xetra,
    /// Toronto, which EODHD codes as `TO`.
    #[serde(rename = "to")]
    Toronto,
}
