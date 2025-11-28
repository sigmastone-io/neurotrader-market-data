use serde::Deserialize;

use crate::Id;

#[derive(Deserialize, Clone, PartialEq, Eq, Hash, Debug)]
#[serde(rename_all = "snake_case")]
pub enum AssetType {
    Fiat,
    Crypto,
    Stock,
}

#[derive(Deserialize, Clone, PartialEq, Eq, Hash, Debug)]
pub struct Asset {
    id: Id,
    symbol: String,
    name: String,
    #[serde(rename = "type")]
    asset_type: AssetType,
    sign: Option<String>,
}

impl Asset {
    pub fn new(
        id: Id,
        symbol: String,
        name: String,
        asset_type: AssetType,
        sign: Option<String>,
    ) -> Self {
        Asset {
            id,
            symbol,
            name,
            asset_type,
            sign,
        }
    }

    pub fn id(&self) -> &Id {
        &self.id
    }

    pub fn symbol(&self) -> &str {
        &self.symbol
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn asset_type(&self) -> &AssetType {
        &self.asset_type
    }

    pub fn sign(&self) -> Option<&String> {
        self.sign.as_ref()
    }
}
