// SPDX-FileCopyrightText: 2025-2026 Sigmastone OÜ
// SPDX-License-Identifier: MPL-2.0

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Eq, PartialEq, Hash, Debug, Copy)]
#[serde(rename_all = "lowercase")]
pub enum HistoricalDataProvider {
    Binance,
    /// OKX (`okx.com`): live candles of its own spot pairs. It serves no history
    /// here: its terms allow its market data for the user's own trading and forbid
    /// passing it on, so its feeds have no interval in `coverage.json`. Serialized
    /// `okx`.
    Okx,
    Eodhd,
    /// NGN Market (`api.ngnmarket.com`): NGX listings, and a US dataset from
    /// 2021-08-03. Serialized `ngnmarket`.
    NgnMarket,
    /// FinancialData.Net (`financialdata.net`): daily bars for US stocks.
    /// Serialized `financialdata`.
    FinancialData,
}

impl HistoricalDataProvider {
    /// Every provider the catalog knows, in declaration order.
    ///
    /// Integrated is not offered: which of these a deployment serves is its
    /// own configuration, held by the Data Plane (`doc/architecture.md`,
    /// "Integrated and offered").
    pub const ALL: [HistoricalDataProvider; 5] = [
        HistoricalDataProvider::Binance,
        HistoricalDataProvider::Okx,
        HistoricalDataProvider::Eodhd,
        HistoricalDataProvider::NgnMarket,
        HistoricalDataProvider::FinancialData,
    ];

    /// The serialized name: `binance`, `okx`, `eodhd`, `ngnmarket`, `financialdata`.
    /// The key the engine's store, the Data Plane's corpus and both services'
    /// configuration use for the provider.
    pub const fn as_str(&self) -> &'static str {
        match self {
            HistoricalDataProvider::Binance => "binance",
            HistoricalDataProvider::Okx => "okx",
            HistoricalDataProvider::Eodhd => "eodhd",
            HistoricalDataProvider::NgnMarket => "ngnmarket",
            HistoricalDataProvider::FinancialData => "financialdata",
        }
    }
}

impl std::fmt::Display for HistoricalDataProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A name that is not one of [`HistoricalDataProvider::as_str`]'s.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownProvider(pub String);

impl std::fmt::Display for UnknownProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "unknown provider `{}`", self.0)
    }
}

impl std::error::Error for UnknownProvider {}

impl std::str::FromStr for HistoricalDataProvider {
    type Err = UnknownProvider;

    /// The serialized name, exactly; the inverse of
    /// [`HistoricalDataProvider::as_str`].
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        HistoricalDataProvider::ALL
            .into_iter()
            .find(|p| p.as_str() == s)
            .ok_or_else(|| UnknownProvider(s.to_owned()))
    }
}
