// SPDX-FileCopyrightText: 2025-2026 Sigmastone OÜ
// SPDX-License-Identifier: MPL-2.0

use serde::{Deserialize, Serialize};

/// The broker a ticker is traded through. See [`crate::market::Market`] for why
/// this is a separate type.
#[derive(Serialize, Deserialize, Clone, Eq, PartialEq, Hash, Debug, Copy)]
#[serde(rename_all = "lowercase")]
pub enum Broker {
    Binance,
    /// OKX, spot. Its feeds are its own, like Binance's.
    Okx,
    /// Webull's US portal: US stocks and ETFs. A broker without market data:
    /// its instruments are reached through the venue table of
    /// `data/v3/broker_venues.json`, by the exchange code Webull gives each one.
    Webull,
}
