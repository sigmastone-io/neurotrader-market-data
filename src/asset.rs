// SPDX-FileCopyrightText: 2025-2026 Sigmastone OÜ
// SPDX-License-Identifier: MPL-2.0

use std::borrow::Cow;
use std::hash::Hash;

use serde::{Deserialize, Serialize};

mod id {
    use id_type::id_type;
    id_type!(AssetId);
}
pub use id::AssetId;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[serde(rename_all = "snake_case")]
pub enum AssetType {
    Fiat,
    Crypto,
    Stock,
    Etf,
    Fund,
}

/// String fields are `Cow<'static, str>`: a value built by hand out of string
/// literals borrows and allocates nothing, while one coming off the wire or out
/// of the catalog owns its data.
#[derive(Serialize, Deserialize, Clone, Debug, Eq)]
pub struct FiatAsset {
    pub(crate) id: AssetId,
    pub(crate) symbol: Cow<'static, str>,
    pub(crate) name: Cow<'static, str>,
    pub(crate) sign: Cow<'static, str>,
    // iso_4217: String,
    // iso_4217_numeric: u16,
}

impl FiatAsset {
    pub fn new(
        id: AssetId,
        symbol: impl Into<Cow<'static, str>>,
        name: impl Into<Cow<'static, str>>,
        sign: impl Into<Cow<'static, str>>,
    ) -> Self {
        Self {
            id,
            symbol: symbol.into(),
            name: name.into(),
            sign: sign.into(),
        }
    }
}

impl PartialEq for FiatAsset {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Eq)]
pub struct CryptoAsset {
    pub(crate) id: AssetId,
    pub(crate) symbol: Cow<'static, str>,
    pub(crate) name: Cow<'static, str>,
    pub(crate) sign: Option<Cow<'static, str>>,
}

impl CryptoAsset {
    pub fn new(
        id: AssetId,
        symbol: impl Into<Cow<'static, str>>,
        name: impl Into<Cow<'static, str>>,
        sign: Option<Cow<'static, str>>,
    ) -> Self {
        Self {
            id,
            symbol: symbol.into(),
            name: name.into(),
            sign,
        }
    }
}

impl PartialEq for CryptoAsset {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Eq)]
pub struct StockAsset {
    pub(crate) id: AssetId,
    pub(crate) symbol: Cow<'static, str>,
    pub(crate) name: Cow<'static, str>,
    // isin: String,
}

impl StockAsset {
    pub fn new(
        id: AssetId,
        symbol: impl Into<Cow<'static, str>>,
        name: impl Into<Cow<'static, str>>,
    ) -> Self {
        Self {
            id,
            symbol: symbol.into(),
            name: name.into(),
        }
    }
}

impl PartialEq for StockAsset {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

/// An exchange-traded fund. Separate from [`FundAsset`] because an ETF trades on
/// a venue like a share, while a fund is subscribed to at its net asset value.
#[derive(Serialize, Deserialize, Clone, Debug, Eq)]
pub struct EtfAsset {
    pub(crate) id: AssetId,
    pub(crate) symbol: Cow<'static, str>,
    pub(crate) name: Cow<'static, str>,
    // isin: String,
}

impl EtfAsset {
    pub fn new(
        id: AssetId,
        symbol: impl Into<Cow<'static, str>>,
        name: impl Into<Cow<'static, str>>,
    ) -> Self {
        Self {
            id,
            symbol: symbol.into(),
            name: name.into(),
        }
    }
}

impl PartialEq for EtfAsset {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

/// A mutual or investment fund. See [`EtfAsset`] for the distinction.
#[derive(Serialize, Deserialize, Clone, Debug, Eq)]
pub struct FundAsset {
    pub(crate) id: AssetId,
    pub(crate) symbol: Cow<'static, str>,
    pub(crate) name: Cow<'static, str>,
    // isin: String,
}

impl FundAsset {
    pub fn new(
        id: AssetId,
        symbol: impl Into<Cow<'static, str>>,
        name: impl Into<Cow<'static, str>>,
    ) -> Self {
        Self {
            id,
            symbol: symbol.into(),
            name: name.into(),
        }
    }
}

impl PartialEq for FundAsset {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

#[derive(Serialize, Deserialize, Clone, Eq, Debug)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Asset {
    #[serde(rename = "fiat")]
    Fiat(FiatAsset),
    #[serde(rename = "crypto")]
    Crypto(CryptoAsset),
    #[serde(rename = "stock")]
    Stock(StockAsset),
    #[serde(rename = "etf")]
    Etf(EtfAsset),
    #[serde(rename = "fund")]
    Fund(FundAsset),
}

impl Hash for Asset {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        match self {
            Asset::Fiat(a) => a.id.hash(state),
            Asset::Crypto(a) => a.id.hash(state),
            Asset::Stock(a) => a.id.hash(state),
            Asset::Etf(a) => a.id.hash(state),
            Asset::Fund(a) => a.id.hash(state),
        }
    }
}

impl PartialEq for Asset {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Asset::Fiat(a), Asset::Fiat(b)) => a.id == b.id,
            (Asset::Crypto(a), Asset::Crypto(b)) => a.id == b.id,
            (Asset::Stock(a), Asset::Stock(b)) => a.id == b.id,
            (Asset::Etf(a), Asset::Etf(b)) => a.id == b.id,
            (Asset::Fund(a), Asset::Fund(b)) => a.id == b.id,
            _ => false,
        }
    }
}

impl Asset {
    pub fn id(&self) -> &AssetId {
        match self {
            Asset::Fiat(a) => &a.id,
            Asset::Crypto(a) => &a.id,
            Asset::Stock(a) => &a.id,
            Asset::Etf(a) => &a.id,
            Asset::Fund(a) => &a.id,
        }
    }

    pub fn symbol(&self) -> &str {
        match self {
            Asset::Fiat(a) => &a.symbol,
            Asset::Crypto(a) => &a.symbol,
            Asset::Stock(a) => &a.symbol,
            Asset::Etf(a) => &a.symbol,
            Asset::Fund(a) => &a.symbol,
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Asset::Fiat(a) => &a.name,
            Asset::Crypto(a) => &a.name,
            Asset::Stock(a) => &a.name,
            Asset::Etf(a) => &a.name,
            Asset::Fund(a) => &a.name,
        }
    }

    pub fn asset_type(&self) -> &AssetType {
        match self {
            Asset::Fiat(_) => &AssetType::Fiat,
            Asset::Crypto(_) => &AssetType::Crypto,
            Asset::Stock(_) => &AssetType::Stock,
            Asset::Etf(_) => &AssetType::Etf,
            Asset::Fund(_) => &AssetType::Fund,
        }
    }

    pub fn sign(&self) -> Option<&str> {
        match self {
            Asset::Fiat(a) => Some(&a.sign),
            Asset::Crypto(a) => a.sign.as_deref(),
            Asset::Stock(_) | Asset::Etf(_) | Asset::Fund(_) => None,
        }
    }
}
