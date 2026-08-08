use serde::{Deserialize, Serialize};

/// The trading venue a ticker is listed on.
///
/// Kept separate from [`crate::broker::Broker`]: the two carry the same value
/// for every ticker in the catalog today, but a venue and the broker used to
/// reach it are different things, and merging them is hard to undo.
#[derive(Serialize, Deserialize, Clone, Eq, PartialEq, Hash, Debug, Copy)]
#[serde(rename_all = "lowercase")]
pub enum Market {
    Binance,
}
