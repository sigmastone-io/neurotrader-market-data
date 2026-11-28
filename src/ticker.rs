// SPDX-FileCopyrightText: 2025-2026 Sigmastone OÜ
// SPDX-License-Identifier: MPL-2.0

use std::borrow::Cow;

use serde::{Deserialize, Serialize};

use crate::AssetId;
use crate::asset::Asset;
use crate::broker::Broker;
use crate::coverage::Coverage;
use crate::historical_data_provider::HistoricalDataProvider;
use crate::venue::Venue;

mod id {
    use id_type::id_type;
    id_type!(TickerId);
}
pub use id::TickerId;

/// A feed: one provider serving one listing.
///
/// A listing is an instrument (`base` priced in `quote`) on one venue
/// (`market`). Two providers serving the same listing are two tickers with two
/// ids, and the same provider serving the same instrument on two venues is two
/// tickers as well. `symbol` is what the provider calls the listing, exactly,
/// case included: `BRK-B` at EODHD and `BRK.B` elsewhere name one listing, and
/// NGN Market's `ABRpD` is not `ABRPD`.
#[derive(Serialize, Deserialize, Clone, Debug, Eq)]
pub struct Ticker {
    pub(crate) id: TickerId,
    pub(crate) symbol: Cow<'static, str>,
    pub(crate) base: AssetId,
    pub(crate) quote: AssetId,
    /// A venue code from `data/v3/venues.json`.
    pub(crate) market: Cow<'static, str>,
    /// `None` for a ticker that reached the catalog through a data provider
    /// rather than a venue you can trade through — every EODHD ticker.
    pub(crate) broker: Option<Broker>,
    pub(crate) provider: HistoricalDataProvider,
    /// Filled in while the catalog loads, so resolving `base` costs a pointer
    /// load instead of a hash lookup. A ticker deserialized by a caller has
    /// `None` here and falls back to a lookup through `Catalog`.
    #[serde(skip)]
    pub(crate) base_asset: Option<&'static Asset>,
    #[serde(skip)]
    pub(crate) quote_asset: Option<&'static Asset>,
    #[serde(skip)]
    pub(crate) venue: Option<&'static Venue>,
    #[serde(skip)]
    pub(crate) coverage: Option<&'static Coverage>,
}

impl Ticker {
    pub fn id(&self) -> &TickerId {
        &self.id
    }

    pub fn symbol(&self) -> &str {
        &self.symbol
    }

    pub fn base(&self) -> &AssetId {
        &self.base
    }

    pub fn quote(&self) -> &AssetId {
        &self.quote
    }

    /// The venue code. See [`crate::Catalog::venue_of`] for the venue itself.
    pub fn market(&self) -> &str {
        &self.market
    }

    pub fn broker(&self) -> Option<&Broker> {
        self.broker.as_ref()
    }

    pub fn provider(&self) -> &HistoricalDataProvider {
        &self.provider
    }
}

impl PartialEq for Ticker {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}
