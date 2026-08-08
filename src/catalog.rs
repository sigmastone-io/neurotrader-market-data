use crate::generated;
use crate::{Asset, AssetId, Ticker, TickerId};

/// A handle onto the compile-time catalog.
///
/// The catalog itself lives in `static` storage, so `Catalog` carries no data
/// and constructing one is free. Every lookup hands back a `&'static`
/// reference: callers can store what they get without borrowing the `Catalog`
/// that produced it, and without keeping any owner alive.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Catalog;

impl Catalog {
    pub const fn new() -> Self {
        Catalog
    }

    /// Every asset in the catalog, in the order `data/v2/assets.json` lists them.
    pub fn assets(&self) -> &'static [Asset] {
        &generated::ASSETS
    }

    /// Get asset by its unique identifier
    pub fn get_asset_by_id(&self, id: &AssetId) -> Option<&'static Asset> {
        generated::ASSET_BY_ID.get(&id.as_u128()).copied()
    }

    /// Get asset by its symbol
    pub fn get_asset_by_symbol(&self, symbol: &str) -> Option<&'static Asset> {
        generated::ASSET_BY_SYMBOL.get(symbol).copied()
    }

    /// Every ticker in the catalog, in the order `data/v2/tickers.json` lists them.
    pub fn tickers(&self) -> &'static [Ticker] {
        &generated::TICKERS
    }

    /// Get ticker by its unique identifier
    pub fn get_ticker_by_id(&self, id: &TickerId) -> Option<&'static Ticker> {
        generated::TICKER_BY_ID.get(&id.as_u128()).copied()
    }

    /// Get ticker by its symbol
    pub fn get_ticker_by_symbol(&self, symbol: &str) -> Option<&'static Ticker> {
        generated::TICKER_BY_SYMBOL.get(symbol).copied()
    }

    /// The asset a ticker is priced in terms of.
    ///
    /// Free for a ticker that came from this catalog — the build script already
    /// resolved it. For a deserialized ticker this falls back to a lookup by
    /// ID, and returns `None` if that asset is not in the catalog.
    pub fn base_of(&self, ticker: &Ticker) -> Option<&'static Asset> {
        ticker
            .base_asset
            .or_else(|| self.get_asset_by_id(&ticker.base))
    }

    /// The asset a ticker is priced in. See [`Catalog::base_of`].
    pub fn quote_of(&self, ticker: &Ticker) -> Option<&'static Asset> {
        ticker
            .quote_asset
            .or_else(|| self.get_asset_by_id(&ticker.quote))
    }
}
