// SPDX-FileCopyrightText: 2025-2026 Sigmastone OÜ
// SPDX-License-Identifier: MPL-2.0

use serde::{Deserialize, Serialize};

/// The broker a ticker is traded through. See [`crate::market::Market`] for why
/// this is a separate type.
#[derive(Serialize, Deserialize, Clone, Eq, PartialEq, Hash, Debug, Copy)]
#[serde(rename_all = "lowercase")]
pub enum Broker {
    Binance,
}
