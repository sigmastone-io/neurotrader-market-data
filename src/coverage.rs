// SPDX-FileCopyrightText: 2025-2026 Sigmastone OÜ
// SPDX-License-Identifier: MPL-2.0

//! What a provider serves for a feed: which intervals, from when, and whether
//! it streams the feed live as well.
//!
//! `data/v3/coverage.json` holds one default per provider, optional overrides
//! per provider and venue, and optional overrides per feed. Loading resolves
//! the three levels into one [`Coverage`] per ticker, so a lookup never
//! merges anything.

use std::borrow::Cow;
use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::historical_data_provider::HistoricalDataProvider;
use crate::ticker::TickerId;

/// Interval codes are the SDK's canonical short strings: `1s`, `1m`, `1h`,
/// `1d`, `1w`, `1mo`. The catalog does not interpret them.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Coverage {
    pub(crate) intervals: Vec<Cow<'static, str>>,
    /// Earliest date served, as `YYYY-MM-DD`, when the provider states one.
    /// `None` means the provider has to be asked.
    pub(crate) from: Option<Cow<'static, str>>,
    pub(crate) live: bool,
}

impl Coverage {
    /// The intervals history is served at. Empty for a feed that is only live.
    pub fn intervals(&self) -> impl Iterator<Item = &str> {
        self.intervals.iter().map(Cow::as_ref)
    }

    pub fn serves(&self, interval: &str) -> bool {
        self.intervals.iter().any(|i| i == interval)
    }

    pub fn from(&self) -> Option<&str> {
        self.from.as_deref()
    }

    pub fn live(&self) -> bool {
        self.live
    }
}

/// An override of some of a [`Coverage`]'s fields. A field left out keeps the
/// value of the level below.
#[derive(Deserialize, Clone, Debug, Default)]
pub(crate) struct Patch {
    intervals: Option<Vec<Cow<'static, str>>>,
    from: Option<Cow<'static, str>>,
    live: Option<bool>,
}

impl Patch {
    fn apply(&self, base: &Coverage) -> Coverage {
        Coverage {
            intervals: self
                .intervals
                .clone()
                .unwrap_or_else(|| base.intervals.clone()),
            from: self.from.clone().or_else(|| base.from.clone()),
            live: self.live.unwrap_or(base.live),
        }
    }
}

/// `data/v3/coverage.json`.
#[derive(Deserialize, Debug)]
pub(crate) struct File {
    pub(crate) providers: HashMap<HistoricalDataProvider, Coverage>,
    #[serde(default)]
    pub(crate) venues: HashMap<HistoricalDataProvider, HashMap<String, Patch>>,
    #[serde(default)]
    pub(crate) feeds: HashMap<TickerId, Patch>,
}

impl File {
    /// The coverage of one feed, or `None` when its provider has no default.
    pub(crate) fn resolve(
        &self,
        provider: HistoricalDataProvider,
        market: &str,
        id: &TickerId,
    ) -> Option<Coverage> {
        let mut coverage = self.providers.get(&provider)?.clone();
        if let Some(patch) = self.venues.get(&provider).and_then(|v| v.get(market)) {
            coverage = patch.apply(&coverage);
        }
        if let Some(patch) = self.feeds.get(id) {
            coverage = patch.apply(&coverage);
        }
        Some(coverage)
    }
}
