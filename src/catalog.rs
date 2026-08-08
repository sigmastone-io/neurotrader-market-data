use crate::generated;
use crate::market::Market;
use crate::{Asset, AssetId, AssetType, Ticker, TickerId};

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

    /// Get asset by its symbol, when the symbol names exactly one.
    ///
    /// Symbols are not unique across venues and asset classes: `A` is a company
    /// on the NYSE and something else elsewhere. This returns `None` for an
    /// ambiguous symbol rather than picking one of the candidates — use
    /// [`Catalog::assets_by_symbol`] to see them all.
    pub fn get_asset_by_symbol(&self, symbol: &str) -> Option<&'static Asset> {
        match self.assets_by_symbol(symbol) {
            [asset] => Some(asset),
            _ => None,
        }
    }

    /// Get the asset of one class carrying this symbol.
    ///
    /// The class is what disambiguates a symbol that several asset classes
    /// claim: `USD` is both a currency and, on NYSE Arca, an ETF.
    pub fn get_asset_by_type_and_symbol(
        &self,
        asset_type: AssetType,
        symbol: &str,
    ) -> Option<&'static Asset> {
        self.assets_by_symbol(symbol)
            .iter()
            .copied()
            .find(|asset| *asset.asset_type() == asset_type)
    }

    /// Every asset carrying this symbol, in catalog order. Empty if none do.
    pub fn assets_by_symbol(&self, symbol: &str) -> &'static [&'static Asset] {
        generated::ASSET_BY_SYMBOL
            .get(symbol)
            .copied()
            .unwrap_or(&[])
    }

    /// Every ticker in the catalog, in the order `data/v2/tickers.json` lists them.
    pub fn tickers(&self) -> &'static [Ticker] {
        &generated::TICKERS
    }

    /// Get ticker by its unique identifier
    pub fn get_ticker_by_id(&self, id: &TickerId) -> Option<&'static Ticker> {
        generated::TICKER_BY_ID.get(&id.as_u128()).copied()
    }

    /// Get ticker by its symbol, when the symbol names exactly one.
    ///
    /// The same symbol trades on several markets, so this returns `None` for an
    /// ambiguous symbol rather than picking one. Reach for
    /// [`Catalog::get_ticker_by_market_and_symbol`] when the venue is known, or
    /// [`Catalog::tickers_by_symbol`] to see every candidate.
    pub fn get_ticker_by_symbol(&self, symbol: &str) -> Option<&'static Ticker> {
        match self.tickers_by_symbol(symbol) {
            [ticker] => Some(ticker),
            _ => None,
        }
    }

    /// Get the ticker for this symbol on one specific market.
    ///
    /// This is the unambiguous lookup: a market and a symbol together identify
    /// at most one ticker.
    pub fn get_ticker_by_market_and_symbol(
        &self,
        market: Market,
        symbol: &str,
    ) -> Option<&'static Ticker> {
        self.tickers_by_symbol(symbol)
            .iter()
            .copied()
            .find(|ticker| *ticker.market() == market)
    }

    /// Every ticker carrying this symbol, in catalog order. Empty if none do.
    pub fn tickers_by_symbol(&self, symbol: &str) -> &'static [&'static Ticker] {
        generated::TICKER_BY_SYMBOL
            .get(symbol)
            .copied()
            .unwrap_or(&[])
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
