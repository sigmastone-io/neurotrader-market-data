use core::str;
use std::hash::Hash;

use serde::Deserialize;

use crate::Id;

#[derive(Deserialize, Clone, PartialEq, Eq, Hash, Debug)]
#[serde(rename_all = "snake_case")]
pub enum AssetType {
    Fiat,
    Crypto,
    Stock,
}

#[derive(Deserialize, Clone, Debug, Eq)]
pub struct FiatAsset {
    id: Id,
    symbol: String,
    name: String,
    sign: String,
    // iso_4217: String,
    // iso_4217_numeric: u16,
}

impl PartialEq for FiatAsset {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

#[derive(Deserialize, Clone, Debug, Eq)]
pub struct CryptoAsset {
    id: Id,
    symbol: String,
    name: String,
    sign: Option<String>,
}

impl PartialEq for CryptoAsset {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

#[derive(Deserialize, Clone, Debug, Eq)]
pub struct StockAsset {
    id: Id,
    symbol: String,
    name: String,
    // isin: String,
}

impl PartialEq for StockAsset {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

#[derive(Deserialize, Clone, Eq, Debug)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Asset {
    #[serde(rename = "fiat")]
    Fiat(FiatAsset),
    #[serde(rename = "crypto")]
    Crypto(CryptoAsset),
    #[serde(rename = "stock")]
    Stock(StockAsset),
}

impl Hash for Asset {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        match self {
            Asset::Fiat(a) => a.id.hash(state),
            Asset::Crypto(a) => a.id.hash(state),
            Asset::Stock(a) => a.id.hash(state),
        }
    }
}

impl PartialEq for Asset {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Asset::Fiat(a), Asset::Fiat(b)) => a.id == b.id,
            (Asset::Crypto(a), Asset::Crypto(b)) => a.id == b.id,
            (Asset::Stock(a), Asset::Stock(b)) => a.id == b.id,
            _ => false,
        }
    }
}

impl Asset {
    pub fn id(&self) -> &Id {
        match self {
            Asset::Fiat(a) => &a.id,
            Asset::Crypto(a) => &a.id,
            Asset::Stock(a) => &a.id,
        }
    }

    pub fn symbol(&self) -> &str {
        match self {
            Asset::Fiat(a) => &a.symbol,
            Asset::Crypto(a) => &a.symbol,
            Asset::Stock(a) => &a.symbol,
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Asset::Fiat(a) => &a.name,
            Asset::Crypto(a) => &a.name,
            Asset::Stock(a) => &a.name,
        }
    }

    pub fn asset_type(&self) -> &AssetType {
        match self {
            Asset::Fiat(_) => &AssetType::Fiat,
            Asset::Crypto(_) => &AssetType::Crypto,
            Asset::Stock(_) => &AssetType::Stock,
        }
    }

    pub fn sign(&self) -> Option<&String> {
        match self {
            Asset::Fiat(a) => Some(&a.sign),
            Asset::Crypto(a) => a.sign.as_ref(),
            Asset::Stock(_) => None,
        }
    }
}
