use crate::data::{self, CatalogError};
use crate::market::Market;
use crate::{Asset, AssetId, AssetType, Ticker, TickerId};

/// A handle onto the catalog.
///
/// The catalog is parsed once per process and then lives for the rest of it, so
/// `Catalog` carries no data and constructing one is free. Every lookup hands
/// back a `&'static` reference: callers can store what they get without
/// borrowing the `Catalog` that produced it, and without keeping any owner
/// alive.
///
/// The first lookup in a process pays for the parse. [`Catalog::init`] moves
/// that cost somewhere of the caller's choosing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Catalog;

impl Catalog {
    pub const fn new() -> Self {
        Catalog
    }

    /// Load the catalog now, rather than on the first lookup.
    ///
    /// Optional: every lookup loads the catalog if it has not been loaded yet.
    /// Calling this is worth it to keep the cost out of a latency-sensitive
    /// path, and to see a malformed catalog as an error instead of a panic.
    ///
    /// Idempotent, and safe to race — the catalog is loaded exactly once, and
    /// later calls return the same result as the first.
    pub fn init() -> Result<(), CatalogError> {
        data::load().map(|_| ())
    }

    /// Every asset in the catalog, in the order `data/v2/assets.json` lists them.
    pub fn assets(&self) -> &'static [Asset] {
        data::get().assets
    }

    /// Get asset by its unique identifier
    pub fn get_asset_by_id(&self, id: &AssetId) -> Option<&'static Asset> {
        data::get().asset_by_id.get(&id.as_u128()).copied()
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
        data::get()
            .assets_by_symbol
            .get(symbol)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Every ticker in the catalog, in the order `data/v2/tickers.json` lists them.
    pub fn tickers(&self) -> &'static [Ticker] {
        data::get().tickers
    }

    /// Get ticker by its unique identifier
    pub fn get_ticker_by_id(&self, id: &TickerId) -> Option<&'static Ticker> {
        data::get().ticker_by_id.get(&id.as_u128()).copied()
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
        data::get()
            .tickers_by_symbol
            .get(symbol)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// The asset a ticker is priced in terms of.
    ///
    /// Free for a ticker that came from this catalog — loading already resolved
    /// it. For a deserialized ticker this falls back to a lookup by ID, and
    /// returns `None` if that asset is not in the catalog.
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
