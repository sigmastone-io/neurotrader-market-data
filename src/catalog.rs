// SPDX-FileCopyrightText: 2025-2026 Sigmastone OÜ
// SPDX-License-Identifier: MPL-2.0

use std::collections::HashSet;

use crate::broker::Broker;
use crate::calendar::Calendar;
use crate::coverage::Coverage;
use crate::data::{self, CatalogError};
use crate::historical_data_provider::HistoricalDataProvider;
use crate::venue::Venue;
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
///
/// # Lookups
///
/// A ticker is a feed: one provider serving one listing, and a listing is an
/// instrument on one venue. Lookups follow that shape:
///
/// - by id: [`Catalog::get_ticker_by_id`], the hot path;
/// - by natural key: [`Catalog::get_ticker`] takes the provider, the venue and
///   the provider's exact symbol, and names at most one ticker;
/// - anything less specific returns every candidate
///   ([`Catalog::tickers_by_market_and_symbol`], [`Catalog::tickers_by_listing`],
///   [`Catalog::tickers_by_instrument`], [`Catalog::tickers_by_symbol`]) and the
///   `get_` form of each resolves only when there is exactly one, rather than
///   picking one;
/// - by text: [`Catalog::search`] is case-insensitive and ranked, for a search
///   box.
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

    // Venues

    /// Every venue, in the order `data/v3/venues.json` lists them.
    pub fn venues(&self) -> &'static [Venue] {
        data::get().venues
    }

    /// The venue carrying this code, exactly (`XNAS`, `binance`).
    pub fn get_venue(&self, code: &str) -> Option<&'static Venue> {
        data::get().venue_by_code.get(code).copied()
    }

    /// Every trading calendar, in the order `data/v3/calendars.json` lists
    /// them.
    pub fn calendars(&self) -> &'static [Calendar] {
        data::get().calendars
    }

    /// The calendar this venue trades on, or `None` for a venue that never
    /// closes (a crypto exchange) or one no calendar has been written for yet.
    /// The two are told apart by the caller, which knows what kind of market
    /// it is asking about.
    pub fn calendar_of_venue(&self, code: &str) -> Option<&'static Calendar> {
        data::get().calendar_by_venue.get(code).copied()
    }

    /// The venue a broker means by its own exchange code (Webull's `NSQ` is
    /// `XNAS`), or `None` for a code the table does not hold. A broker's
    /// instrument is matched to a catalog listing by this venue and the symbol,
    /// never by the symbol alone.
    pub fn venue_of_broker_exchange(
        &self,
        broker: Broker,
        exchange_code: &str,
    ) -> Option<&'static Venue> {
        data::get()
            .broker_venues
            .get(&broker)?
            .get(exchange_code)
            .copied()
    }

    /// Every feed on this venue, from any provider, in catalog order. Empty
    /// for a venue no ticker names, or a code the table does not hold.
    pub fn tickers_by_venue(&self, code: &str) -> &'static [&'static Ticker] {
        data::get()
            .tickers_by_venue
            .get(code)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// How many feeds this venue has, from every provider.
    pub fn feed_count(&self, code: &str) -> usize {
        self.tickers_by_venue(code).len()
    }

    /// Each provider serving this venue, with its number of feeds there, in
    /// the order the providers first appear in the catalog.
    ///
    /// This is what a consumer narrowing the catalog to what is offered needs:
    /// a venue whose providers are all switched off has nothing to show.
    pub fn feeds_by_provider(&self, code: &str) -> &'static [(HistoricalDataProvider, usize)] {
        data::get()
            .feeds_by_provider
            .get(code)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// The venue a ticker trades on.
    ///
    /// Free for a ticker that came from this catalog. For a deserialized ticker
    /// this falls back to a lookup by code.
    pub fn venue_of(&self, ticker: &Ticker) -> Option<&'static Venue> {
        ticker.venue.or_else(|| self.get_venue(ticker.market()))
    }

    // Providers

    /// Every provider serving at least one feed, in the order each first
    /// appears in `data/v3/tickers.json`.
    ///
    /// This is what is integrated. What a deployment offers is a subset of it
    /// and is not the catalog's to know.
    pub fn providers(&self) -> &'static [HistoricalDataProvider] {
        data::get().providers.as_slice()
    }

    // Assets

    /// Every asset in the catalog, in the order `data/v3/assets.json` lists them.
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

    // Tickers

    /// Every ticker in the catalog, in the order `data/v3/tickers.json` lists them.
    pub fn tickers(&self) -> &'static [Ticker] {
        data::get().tickers
    }

    /// Get ticker by its unique identifier
    pub fn get_ticker_by_id(&self, id: &TickerId) -> Option<&'static Ticker> {
        data::get().ticker_by_id.get(&id.as_u128()).copied()
    }

    /// The ticker this provider serves under this symbol on this venue.
    ///
    /// This is the natural key of a feed, so it names at most one ticker. The
    /// symbol is matched exactly, case included.
    pub fn get_ticker(
        &self,
        provider: HistoricalDataProvider,
        market: &str,
        symbol: &str,
    ) -> Option<&'static Ticker> {
        data::get()
            .ticker_by_key
            .get(&provider)?
            .get(market)?
            .get(symbol)
            .copied()
    }

    /// Get ticker by its symbol, when the symbol names exactly one.
    ///
    /// The same symbol trades on several markets and is served by several
    /// providers, so this returns `None` for an ambiguous symbol rather than
    /// picking one. Reach for [`Catalog::get_ticker`] when the provider and the
    /// venue are known, or [`Catalog::tickers_by_symbol`] to see every
    /// candidate.
    pub fn get_ticker_by_symbol(&self, symbol: &str) -> Option<&'static Ticker> {
        match self.tickers_by_symbol(symbol) {
            [ticker] => Some(ticker),
            _ => None,
        }
    }

    /// Every ticker carrying this symbol, exactly, in catalog order. Empty if
    /// none do.
    pub fn tickers_by_symbol(&self, symbol: &str) -> &'static [&'static Ticker] {
        data::get()
            .tickers_by_symbol
            .get(symbol)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// The ticker for this symbol on this venue, when exactly one provider
    /// serves it.
    ///
    /// Two providers serving the same venue under the same symbol are two
    /// tickers, and this refuses to choose between them: see
    /// [`Catalog::tickers_by_market_and_symbol`] for every candidate, or
    /// [`Catalog::get_ticker`] to name the provider.
    pub fn get_ticker_by_market_and_symbol(
        &self,
        market: &str,
        symbol: &str,
    ) -> Option<&'static Ticker> {
        match self.tickers_by_market_and_symbol(market, symbol) {
            [ticker] => Some(ticker),
            _ => None,
        }
    }

    /// Every ticker carrying this symbol on this venue, one per provider, in
    /// catalog order.
    pub fn tickers_by_market_and_symbol(
        &self,
        market: &str,
        symbol: &str,
    ) -> &'static [&'static Ticker] {
        data::get()
            .tickers_by_market_and_symbol
            .get(market)
            .and_then(|by_symbol| by_symbol.get(symbol))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Every feed of one listing: the tickers serving `base` priced in `quote`
    /// on `market`, one per provider, in catalog order.
    ///
    /// This is how the same listing is found across providers, whatever each
    /// one calls it: `BRK-B` at EODHD and `BRK.B` at another provider are one
    /// listing on `XNYS`.
    pub fn tickers_by_listing(
        &self,
        market: &str,
        base: &AssetId,
        quote: &AssetId,
    ) -> &'static [&'static Ticker] {
        data::get()
            .tickers_by_listing
            .get(market)
            .and_then(|by_pair| by_pair.get(&(base.as_u128(), quote.as_u128())))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Every feed of one instrument on any venue: the tickers serving `base`
    /// priced in `quote`, in catalog order.
    ///
    /// `BTC` in `EUR` on Binance from Binance and on Coinbase from OKX are both
    /// here; `AAPL` on Nasdaq and the same ISIN on the LSE are not, because the
    /// LSE line is priced in `GBX`.
    pub fn tickers_by_instrument(
        &self,
        base: &AssetId,
        quote: &AssetId,
    ) -> &'static [&'static Ticker] {
        data::get()
            .tickers_by_instrument
            .get(&(base.as_u128(), quote.as_u128()))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Every ticker pricing this asset, in any quote, on any venue, from any
    /// provider, in catalog order.
    pub fn tickers_by_base(&self, base: &AssetId) -> &'static [&'static Ticker] {
        data::get()
            .tickers_by_base
            .get(&base.as_u128())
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

    /// What the ticker's provider serves for it: intervals, earliest date, and
    /// whether it streams live.
    ///
    /// Free for a ticker that came from this catalog. For a deserialized ticker
    /// this falls back to a lookup by id, and returns `None` if the catalog
    /// does not hold it.
    pub fn coverage_of(&self, ticker: &Ticker) -> Option<&'static Coverage> {
        ticker
            .coverage
            .or_else(|| self.get_ticker_by_id(ticker.id()).and_then(|t| t.coverage))
    }

    /// Text search over symbols and asset names, for a search box.
    ///
    /// Case-insensitive. Results are ranked, and within a rank in catalog
    /// order:
    ///
    /// 1. the ticker's symbol equals the query (`aapl` finds `AAPL`);
    /// 2. the ticker's symbol starts with the query (`btc` finds `BTCEUR`);
    /// 3. the base asset's symbol equals the query (`aapl` also finds Apple's
    ///    Xetra line, `APC`);
    /// 4. the base asset's name contains the query (`apple` finds them all).
    ///
    /// At most `limit` tickers come back; a limit of zero returns none. A
    /// blank query returns none rather than everything.
    pub fn search(&self, query: &str, limit: usize) -> Vec<&'static Ticker> {
        let needle = query.trim().to_lowercase();
        if needle.is_empty() || limit == 0 {
            return Vec::new();
        }
        let d = data::get();
        let mut found: Vec<&'static Ticker> = Vec::new();
        let mut seen: HashSet<u128> = HashSet::new();
        let mut take = |ticker: &'static Ticker, found: &mut Vec<&'static Ticker>| -> bool {
            if seen.insert(ticker.id().as_u128()) {
                found.push(ticker);
            }
            found.len() >= limit
        };

        // Ranks 1 and 2 share one binary search: everything starting with the
        // needle is one contiguous run, and the exact matches lead it.
        let start = d
            .symbol_index
            .partition_point(|(symbol, _)| symbol.as_str() < needle.as_str());
        let run = d.symbol_index[start..]
            .iter()
            .take_while(|(symbol, _)| symbol.starts_with(&needle));
        let mut prefixed = Vec::new();
        for (symbol, ticker) in run {
            if *symbol == needle {
                if take(ticker, &mut found) {
                    return found;
                }
            } else {
                prefixed.push(*ticker);
            }
        }
        for ticker in prefixed {
            if take(ticker, &mut found) {
                return found;
            }
        }

        if let Some(assets) = d.assets_by_symbol_ci.get(&needle) {
            for asset in assets {
                for ticker in self.tickers_by_base(asset.id()) {
                    if take(ticker, &mut found) {
                        return found;
                    }
                }
            }
        }

        for (name, asset) in &d.name_index {
            if !name.contains(&needle) {
                continue;
            }
            for ticker in self.tickers_by_base(asset.id()) {
                if take(ticker, &mut found) {
                    return found;
                }
            }
        }
        found
    }
}
