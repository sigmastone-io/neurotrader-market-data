// SPDX-FileCopyrightText: 2025-2026 Sigmastone OÜ
// SPDX-License-Identifier: MPL-2.0

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Eq, PartialEq, Hash, Debug, Copy)]
#[serde(rename_all = "lowercase")]
pub enum HistoricalDataProvider {
    Binance,
    Eodhd,
    /// NGN Market (`api.ngnmarket.com`): NGX listings, and a US dataset from
    /// 2021-08-03. Serialized `ngnmarket`.
    NgnMarket,
    /// FinancialData.Net (`financialdata.net`): daily bars for US stocks.
    /// Serialized `financialdata`.
    FinancialData,
}
