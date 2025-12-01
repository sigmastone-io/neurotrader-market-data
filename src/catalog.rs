use std::collections::HashMap;

use crate::{Asset, AssetId, TickerId, ticker::Ticker};

pub struct Catalog {
    assets: Vec<Asset>,
    asset_id: HashMap<AssetId, usize>,
    asset_symbol: HashMap<String, usize>,
    tickers: Vec<Ticker>,
    ticker_id: HashMap<TickerId, usize>,
    ticker_symbol: HashMap<String, usize>,
}

#[derive(Debug, thiserror::Error)]
#[error("Failed to load catalog data")]
pub enum CatalogError {
    #[error("Serializer error: {0}")]
    SerializerError(String),
    #[error("Invalid asset data: {0}")]
    InvalidAssetData(#[from] serde_json::Error),
    #[error("Invalid ticker data")]
    InvalidTickerData,
    #[error("Asset not found")]
    AssetNotFound,
    #[error("Ticker not found")]
    TickerNotFound,
}

impl Catalog {
    pub fn new() -> Result<Self, CatalogError> {
        // Initialize from symbol info data
        let assets = serde_json::from_str::<Vec<Asset>>(include_str!("../data/v2/assets.json"))
            .map_err(|e| CatalogError::SerializerError(e.to_string()))?;

        let mut asset_ids = HashMap::new();
        let mut asset_symbols = HashMap::new();

        for (i, asset) in assets.iter().enumerate() {
            asset_ids.insert(asset.id().clone(), i);
            asset_symbols.insert(asset.symbol().to_owned(), i);
        }

        // Initialize from ticker data
        let tickers = serde_json::from_str::<Vec<Ticker>>(include_str!("../data/v2/tickers.json"))
            .map_err(|e| CatalogError::SerializerError(e.to_string()))?;

        let mut ticker_ids = HashMap::new();
        let mut ticker_symbols = HashMap::new();

        for (i, ticker) in tickers.iter().enumerate() {
            ticker_ids.insert(ticker.id().clone(), i);
            ticker_symbols.insert(ticker.symbol().to_owned(), i);
        }

        Ok(Catalog {
            assets,
            asset_id: asset_ids,
            asset_symbol: asset_symbols,
            tickers,
            ticker_id: ticker_ids,
            ticker_symbol: ticker_symbols,
        })
    }

    /// Get all assets in the catalog
    pub fn assets(&self) -> &Vec<Asset> {
        &self.assets
    }

    /// Get asset by its unique identifier
    pub fn get_asset_by_id(&self, id: &AssetId) -> Option<&Asset> {
        self.asset_id
            .get(id)
            .and_then(|&index| self.assets.get(index))
    }

    /// Get asset by its symbol
    pub fn get_asset_by_symbol(&self, name: &str) -> Option<&Asset> {
        self.asset_symbol
            .get(name)
            .and_then(|&index| self.assets.get(index))
    }

    /// Get all tickers in the catalog
    pub fn tickers(&self) -> &Vec<Ticker> {
        &self.tickers
    }

    /// Get ticker by its unique identifier
    pub fn get_ticker_by_id(&self, id: &TickerId) -> Option<&Ticker> {
        self.ticker_id
            .get(id)
            .and_then(|&index| self.tickers.get(index))
    }

    /// Get ticker by its symbol
    pub fn get_ticker_by_symbol(&self, name: &str) -> Option<&Ticker> {
        self.ticker_symbol
            .get(name)
            .and_then(|&index| self.tickers.get(index))
    }
}
