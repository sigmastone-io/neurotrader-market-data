// SPDX-FileCopyrightText: 2025-2026 Sigmastone OÜ
// SPDX-License-Identifier: MPL-2.0

//! The catalog data, parsed once per process.
//!
//! The JSON lives in the binary via `include_str!`, so loading it needs no file
//! access and the crate still does no I/O. What it does need is one parse, on
//! first use.
//!
//! The parsed data is then leaked on purpose. The catalog is process-lifetime
//! data that is never modified and never dropped, and leaking it is what lets
//! every lookup hand back a `&'static` reference — no lock, no guard, no
//! reference count, and callers can keep what they get without holding on to
//! anything.
//!
//! Every index a lookup needs is built here, once, from the leaked slices. The
//! hot path (`get_ticker_by_id`) is one hash lookup; the search path is a
//! binary search over a sorted, lowercased symbol list plus a linear scan of
//! asset names, which at 35,000 names is a few milliseconds and not worth an
//! external store.
//!
//! This replaces a build script that emitted the same catalog as `static` Rust.
//! That version put the data in `.rodata` and made malformed input a build
//! failure, but 18 MB of JSON became 39 MB of generated source and cost four
//! minutes of `rustc` per build. The checks it performed at build time are the
//! [`CatalogError`] variants below, now reported on first use.

use std::collections::HashMap;
use std::fmt;
use std::sync::OnceLock;

use crate::asset::{Asset, AssetId};
use crate::broker::Broker;
use crate::calendar::Calendar;
use crate::coverage::{self, Coverage};
use crate::historical_data_provider::HistoricalDataProvider;
use crate::ticker::{Ticker, TickerId};
use crate::venue::Venue;

const ASSETS_JSON: &str = include_str!("../data/v3/assets.json");
const TICKERS_JSON: &str = include_str!("../data/v3/tickers.json");
const VENUES_JSON: &str = include_str!("../data/v3/venues.json");
const COVERAGE_JSON: &str = include_str!("../data/v3/coverage.json");
const CALENDARS_JSON: &str = include_str!("../data/v3/calendars.json");
const BROKER_VENUES_JSON: &str = include_str!("../data/v3/broker_venues.json");

/// Only ever used to name a file in an error message.
const ASSETS_PATH: &str = "data/v3/assets.json";
const TICKERS_PATH: &str = "data/v3/tickers.json";
const VENUES_PATH: &str = "data/v3/venues.json";
const COVERAGE_PATH: &str = "data/v3/coverage.json";
const CALENDARS_PATH: &str = "data/v3/calendars.json";
const BROKER_VENUES_PATH: &str = "data/v3/broker_venues.json";

/// Which side of a ticker an asset reference sits on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    Base,
    Quote,
}

impl fmt::Display for Side {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Side::Base => "base",
            Side::Quote => "quote",
        })
    }
}

/// Why the embedded catalog could not be loaded.
///
/// Every variant is a defect in `data/v3/*.json` rather than anything a caller
/// did, which is why the lookups panic on it and only [`crate::Catalog::init`]
/// hands it back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CatalogError {
    /// The file is not valid JSON, or does not match the catalog schema. This
    /// covers an unknown broker or provider too: deserialization rejects those
    /// as unknown enum variants.
    Parse { file: &'static str, message: String },
    /// Two assets claim the same id.
    DuplicateAssetId(AssetId),
    /// Two tickers claim the same id.
    DuplicateTickerId(TickerId),
    /// Two venues claim the same code.
    DuplicateVenue(String),
    /// Two tickers claim the same provider, venue and symbol. The triple is the
    /// natural key of a feed, and every provider-qualified lookup relies on it.
    DuplicateFeed {
        provider: HistoricalDataProvider,
        market: String,
        symbol: String,
        first: TickerId,
        second: TickerId,
    },
    /// A ticker names a base or quote asset the catalog does not hold.
    DanglingAsset {
        ticker: TickerId,
        symbol: String,
        side: Side,
        asset: AssetId,
    },
    /// A ticker names a venue code `venues.json` does not list.
    UnknownVenue {
        ticker: TickerId,
        symbol: String,
        market: String,
    },
    /// A ticker's provider has no default in `coverage.json`.
    MissingCoverage {
        ticker: TickerId,
        symbol: String,
        provider: HistoricalDataProvider,
    },
    /// A calendar names a venue code `venues.json` does not list, or a venue
    /// is on two calendars.
    CalendarVenue { calendar: String, venue: String },
    /// A calendar's sessions are not ordered, disjoint, non-empty and inside
    /// the span it covers. `index` is the first session that is not.
    CalendarSessions { calendar: String, index: usize },
    /// A broker's exchange code maps to a venue code `venues.json` does not
    /// list.
    BrokerVenue {
        broker: Broker,
        exchange_code: String,
        venue: String,
    },
}

impl fmt::Display for CatalogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CatalogError::Parse { file, message } => write!(f, "{file}: {message}"),
            CatalogError::DuplicateAssetId(id) => {
                write!(f, "{ASSETS_PATH}: duplicate asset id {id}")
            }
            CatalogError::DuplicateTickerId(id) => {
                write!(f, "{TICKERS_PATH}: duplicate ticker id {id}")
            }
            CatalogError::DuplicateVenue(code) => {
                write!(f, "{VENUES_PATH}: duplicate venue code {code}")
            }
            CatalogError::DuplicateFeed {
                provider,
                market,
                symbol,
                first,
                second,
            } => write!(
                f,
                "{TICKERS_PATH}: {provider:?} serves {symbol} on {market} twice ({first}, {second})"
            ),
            CatalogError::DanglingAsset {
                ticker,
                symbol,
                side,
                asset,
            } => write!(
                f,
                "{TICKERS_PATH}: {symbol} ({ticker}) {side} {asset} is not in the catalog"
            ),
            CatalogError::UnknownVenue {
                ticker,
                symbol,
                market,
            } => write!(
                f,
                "{TICKERS_PATH}: {symbol} ({ticker}) trades on {market}, which {VENUES_PATH} does not list"
            ),
            CatalogError::MissingCoverage {
                ticker,
                symbol,
                provider,
            } => write!(
                f,
                "{COVERAGE_PATH}: no default for {provider:?}, the provider of {symbol} ({ticker})"
            ),
            CatalogError::CalendarVenue { calendar, venue } => write!(
                f,
                "{CALENDARS_PATH}: {calendar} names {venue}, which is unknown or on another calendar"
            ),
            CatalogError::CalendarSessions { calendar, index } => write!(
                f,
                "{CALENDARS_PATH}: {calendar} session {index} is out of order, empty or outside the span"
            ),
            CatalogError::BrokerVenue {
                broker,
                exchange_code,
                venue,
            } => write!(
                f,
                "{BROKER_VENUES_PATH}: {broker:?} {exchange_code} maps to {venue}, which {VENUES_PATH} does not list"
            ),
        }
    }
}

impl std::error::Error for CatalogError {}

/// Lookups keyed by borrowed strings nest one map per key part rather than
/// keying on a tuple: a `HashMap<(&'static str, &'static str), _>` cannot be
/// probed with a pair of shorter-lived `&str`s, and a nested map can.
pub(crate) type BySymbol<T> = HashMap<&'static str, T>;

/// The catalog and its lookup tables. Reached only through [`get`] or [`load`].
pub(crate) struct Data {
    pub(crate) assets: &'static [Asset],
    pub(crate) tickers: &'static [Ticker],
    pub(crate) venues: &'static [Venue],

    pub(crate) asset_by_id: HashMap<u128, &'static Asset>,
    pub(crate) assets_by_symbol: HashMap<&'static str, Vec<&'static Asset>>,
    pub(crate) venue_by_code: HashMap<&'static str, &'static Venue>,

    pub(crate) ticker_by_id: HashMap<u128, &'static Ticker>,
    /// provider, then venue code, then the provider's symbol.
    pub(crate) ticker_by_key: HashMap<HistoricalDataProvider, BySymbol<BySymbol<&'static Ticker>>>,
    pub(crate) tickers_by_symbol: BySymbol<Vec<&'static Ticker>>,
    /// venue code, then symbol.
    pub(crate) tickers_by_market_and_symbol: BySymbol<BySymbol<Vec<&'static Ticker>>>,
    /// venue code, then `(base, quote)`: every provider's feed of one listing.
    pub(crate) tickers_by_listing: BySymbol<HashMap<(u128, u128), Vec<&'static Ticker>>>,
    /// `(base, quote)`: every listing of one instrument, at every provider.
    pub(crate) tickers_by_instrument: HashMap<(u128, u128), Vec<&'static Ticker>>,
    pub(crate) tickers_by_base: HashMap<u128, Vec<&'static Ticker>>,
    /// venue code: every feed on the venue, in catalog order.
    pub(crate) tickers_by_venue: BySymbol<Vec<&'static Ticker>>,
    /// venue code: each provider serving the venue and its number of feeds
    /// there, in the order the providers first appear in the catalog.
    pub(crate) feeds_by_provider: BySymbol<Vec<(HistoricalDataProvider, usize)>>,
    /// Every provider serving at least one feed, in the order each first
    /// appears in the catalog.
    pub(crate) providers: Vec<HistoricalDataProvider>,

    /// Lowercased symbols, sorted, for prefix search.
    pub(crate) symbol_index: Vec<(String, &'static Ticker)>,
    /// Lowercased asset symbols, exact, for the third search rank.
    pub(crate) assets_by_symbol_ci: HashMap<String, Vec<&'static Asset>>,
    /// Lowercased asset names, in catalog order, for substring search.
    pub(crate) name_index: Vec<(String, &'static Asset)>,

    pub(crate) calendars: &'static [Calendar],
    /// venue code: the calendar the venue trades on.
    pub(crate) calendar_by_venue: BySymbol<&'static Calendar>,
    /// broker, then the broker's exchange code: the venue it means.
    pub(crate) broker_venues: HashMap<Broker, BySymbol<&'static Venue>>,
}

static CATALOG: OnceLock<Result<Data, CatalogError>> = OnceLock::new();

/// The catalog, parsing it if this is the first call.
///
/// The fast path once loaded is an atomic load, so callers do not need to
/// arrange for [`load`] to have run first.
///
/// # Panics
///
/// If the embedded data is malformed. That is a defect in this crate's own
/// files, not a condition a caller can handle, so the lookups do not force
/// every call site to unwrap. Use [`load`] to see the error instead.
pub(crate) fn get() -> &'static Data {
    load().unwrap_or_else(|e| panic!("neurotrader-market-data: {e}"))
}

/// The catalog, parsing it if this is the first call, reporting a malformed
/// catalog rather than panicking on it.
pub(crate) fn load() -> Result<&'static Data, CatalogError> {
    CATALOG.get_or_init(parse).as_ref().map_err(Clone::clone)
}

fn parse_file<T: serde::de::DeserializeOwned>(
    json: &'static str,
    file: &'static str,
) -> Result<T, CatalogError> {
    serde_json::from_str(json).map_err(|e| CatalogError::Parse {
        file,
        message: e.to_string(),
    })
}

fn parse() -> Result<Data, CatalogError> {
    let venues: Vec<Venue> = parse_file(VENUES_JSON, VENUES_PATH)?;
    let venues: &'static [Venue] = Vec::leak(venues);
    let mut venue_by_code = HashMap::with_capacity(venues.len());
    for venue in venues {
        if venue_by_code.insert(venue.code(), venue).is_some() {
            return Err(CatalogError::DuplicateVenue(venue.code().to_owned()));
        }
    }

    let (calendars, calendar_by_venue) = calendars(&venue_by_code)?;
    let broker_venues = broker_venues(&venue_by_code)?;

    let assets: Vec<Asset> = parse_file(ASSETS_JSON, ASSETS_PATH)?;
    let assets: &'static [Asset] = Vec::leak(assets);

    let mut asset_by_id = HashMap::with_capacity(assets.len());
    let mut assets_by_symbol: HashMap<&'static str, Vec<&'static Asset>> = HashMap::new();
    let mut assets_by_symbol_ci: HashMap<String, Vec<&'static Asset>> = HashMap::new();
    let mut name_index = Vec::with_capacity(assets.len());
    for asset in assets {
        if asset_by_id.insert(asset.id().as_u128(), asset).is_some() {
            return Err(CatalogError::DuplicateAssetId(*asset.id()));
        }
        assets_by_symbol
            .entry(asset.symbol())
            .or_default()
            .push(asset);
        assets_by_symbol_ci
            .entry(asset.symbol().to_lowercase())
            .or_default()
            .push(asset);
        name_index.push((asset.name().to_lowercase(), asset));
    }

    let coverage: coverage::File = parse_file(COVERAGE_JSON, COVERAGE_PATH)?;
    // One leaked `Coverage` per distinct value, not per ticker: nearly every
    // ticker shares its provider's default.
    let mut coverages: HashMap<Coverage, &'static Coverage> = HashMap::new();

    let mut tickers: Vec<Ticker> = parse_file(TICKERS_JSON, TICKERS_PATH)?;
    // Resolved before leaking, so nothing ever mutates data that is already
    // `&'static`.
    for ticker in &mut tickers {
        let base = resolve(&asset_by_id, ticker, Side::Base)?;
        let quote = resolve(&asset_by_id, ticker, Side::Quote)?;
        ticker.base_asset = Some(base);
        ticker.quote_asset = Some(quote);

        let venue = venue_by_code.get(ticker.market()).copied().ok_or_else(|| {
            CatalogError::UnknownVenue {
                ticker: *ticker.id(),
                symbol: ticker.symbol().to_owned(),
                market: ticker.market().to_owned(),
            }
        })?;
        ticker.venue = Some(venue);

        let resolved = coverage
            .resolve(*ticker.provider(), ticker.market(), ticker.id())
            .ok_or_else(|| CatalogError::MissingCoverage {
                ticker: *ticker.id(),
                symbol: ticker.symbol().to_owned(),
                provider: *ticker.provider(),
            })?;
        let shared = *coverages
            .entry(resolved.clone())
            .or_insert_with(|| Box::leak(Box::new(resolved)));
        ticker.coverage = Some(shared);
    }
    let tickers: &'static [Ticker] = Vec::leak(tickers);

    let mut ticker_by_id = HashMap::with_capacity(tickers.len());
    let mut ticker_by_key: HashMap<HistoricalDataProvider, BySymbol<BySymbol<_>>> = HashMap::new();
    let mut tickers_by_symbol: BySymbol<Vec<&'static Ticker>> = HashMap::new();
    let mut tickers_by_market_and_symbol: BySymbol<BySymbol<Vec<_>>> = HashMap::new();
    let mut tickers_by_listing: BySymbol<HashMap<(u128, u128), Vec<_>>> = HashMap::new();
    let mut tickers_by_instrument: HashMap<(u128, u128), Vec<_>> = HashMap::new();
    let mut tickers_by_base: HashMap<u128, Vec<_>> = HashMap::new();
    let mut tickers_by_venue: BySymbol<Vec<_>> = HashMap::new();
    let mut feeds_by_provider: BySymbol<Vec<(HistoricalDataProvider, usize)>> = HashMap::new();
    let mut providers: Vec<HistoricalDataProvider> = Vec::new();
    let mut symbol_index = Vec::with_capacity(tickers.len());
    for ticker in tickers {
        if ticker_by_id.insert(ticker.id().as_u128(), ticker).is_some() {
            return Err(CatalogError::DuplicateTickerId(*ticker.id()));
        }
        let by_symbol = ticker_by_key
            .entry(*ticker.provider())
            .or_default()
            .entry(ticker.market())
            .or_default();
        if let Some(first) = by_symbol.insert(ticker.symbol(), ticker) {
            return Err(CatalogError::DuplicateFeed {
                provider: *ticker.provider(),
                market: ticker.market().to_owned(),
                symbol: ticker.symbol().to_owned(),
                first: *first.id(),
                second: *ticker.id(),
            });
        }
        let base = ticker.base().as_u128();
        let quote = ticker.quote().as_u128();
        tickers_by_symbol
            .entry(ticker.symbol())
            .or_default()
            .push(ticker);
        tickers_by_market_and_symbol
            .entry(ticker.market())
            .or_default()
            .entry(ticker.symbol())
            .or_default()
            .push(ticker);
        tickers_by_listing
            .entry(ticker.market())
            .or_default()
            .entry((base, quote))
            .or_default()
            .push(ticker);
        tickers_by_instrument
            .entry((base, quote))
            .or_default()
            .push(ticker);
        tickers_by_base.entry(base).or_default().push(ticker);
        tickers_by_venue
            .entry(ticker.market())
            .or_default()
            .push(ticker);
        let counts = feeds_by_provider.entry(ticker.market()).or_default();
        match counts.iter_mut().find(|(p, _)| p == ticker.provider()) {
            Some((_, count)) => *count += 1,
            None => counts.push((*ticker.provider(), 1)),
        }
        if !providers.contains(ticker.provider()) {
            providers.push(*ticker.provider());
        }
        symbol_index.push((ticker.symbol().to_lowercase(), ticker));
    }
    // Stable, so tickers sharing a lowercased symbol keep catalog order.
    symbol_index.sort_by(|a, b| a.0.cmp(&b.0));

    Ok(Data {
        assets,
        tickers,
        venues,
        asset_by_id,
        assets_by_symbol,
        venue_by_code,
        ticker_by_id,
        ticker_by_key,
        tickers_by_symbol,
        tickers_by_market_and_symbol,
        tickers_by_listing,
        tickers_by_instrument,
        tickers_by_base,
        tickers_by_venue,
        feeds_by_provider,
        providers,
        symbol_index,
        assets_by_symbol_ci,
        name_index,
        calendars,
        calendar_by_venue,
        broker_venues,
    })
}

type CalendarIndex = (&'static [Calendar], BySymbol<&'static Calendar>);

fn calendars(
    venue_by_code: &HashMap<&'static str, &'static Venue>,
) -> Result<CalendarIndex, CatalogError> {
    let calendars: Vec<Calendar> = parse_file(CALENDARS_JSON, CALENDARS_PATH)?;
    let calendars: &'static [Calendar] = Vec::leak(calendars);
    let mut by_venue = HashMap::new();
    for calendar in calendars {
        for venue in calendar.venues() {
            let known = venue_by_code.get_key_value(venue).map(|(code, _)| *code);
            match known {
                Some(code) if by_venue.insert(code, calendar).is_none() => {}
                _ => {
                    return Err(CatalogError::CalendarVenue {
                        calendar: calendar.code().to_owned(),
                        venue: venue.to_owned(),
                    });
                }
            }
        }
        let mut previous_close = calendar.from();
        for (index, session) in calendar.sessions().iter().enumerate() {
            if session.open < previous_close
                || session.close <= session.open
                || session.close > calendar.until()
            {
                return Err(CatalogError::CalendarSessions {
                    calendar: calendar.code().to_owned(),
                    index,
                });
            }
            previous_close = session.close;
        }
    }
    Ok((calendars, by_venue))
}

fn broker_venues(
    venue_by_code: &HashMap<&'static str, &'static Venue>,
) -> Result<HashMap<Broker, BySymbol<&'static Venue>>, CatalogError> {
    let file: HashMap<Broker, HashMap<String, String>> =
        parse_file(BROKER_VENUES_JSON, BROKER_VENUES_PATH)?;
    let mut table = HashMap::with_capacity(file.len());
    for (broker, codes) in file {
        let mut venues = HashMap::with_capacity(codes.len());
        for (exchange_code, venue) in codes {
            let Some(found) = venue_by_code.get(venue.as_str()).copied() else {
                return Err(CatalogError::BrokerVenue {
                    broker,
                    exchange_code,
                    venue,
                });
            };
            // Leaked once per process, as the rest of the catalog is.
            venues.insert(&*exchange_code.leak(), found);
        }
        table.insert(broker, venues);
    }
    Ok(table)
}

fn resolve(
    asset_by_id: &HashMap<u128, &'static Asset>,
    ticker: &Ticker,
    side: Side,
) -> Result<&'static Asset, CatalogError> {
    let id = match side {
        Side::Base => *ticker.base(),
        Side::Quote => *ticker.quote(),
    };
    asset_by_id
        .get(&id.as_u128())
        .copied()
        .ok_or_else(|| CatalogError::DanglingAsset {
            ticker: *ticker.id(),
            symbol: ticker.symbol().to_owned(),
            side,
            asset: id,
        })
}
