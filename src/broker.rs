use serde::{Deserialize, Serialize};

/// The broker a ticker is traded through. See [`crate::market::Market`] for why
/// this is a separate type.
#[derive(Serialize, Deserialize, Clone, Eq, PartialEq, Hash, Debug, Copy)]
#[serde(rename_all = "lowercase")]
pub enum Broker {
    Binance,
}
