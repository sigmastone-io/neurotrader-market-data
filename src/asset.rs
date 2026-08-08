use std::borrow::Cow;
use std::hash::Hash;

use serde::{Deserialize, Serialize};

mod id {
    use id_type::id_type;
    id_type!(AssetId);
}
pub use id::AssetId;

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Hash, Debug)]
#[serde(rename_all = "snake_case")]
pub enum AssetType {
    Fiat,
    Crypto,
    Stock,
}

/// String fields are `Cow<'static, str>` so the catalog in `src/generated.rs`
/// can be built as a `const` expression from string literals, while values
/// coming off the wire still deserialize into owned data.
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

#[derive(Serialize, Deserialize, Clone, Eq, Debug)]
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
    pub fn id(&self) -> &AssetId {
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

    pub fn sign(&self) -> Option<&str> {
        match self {
            Asset::Fiat(a) => Some(&a.sign),
            Asset::Crypto(a) => a.sign.as_deref(),
            Asset::Stock(_) => None,
        }
    }
}
