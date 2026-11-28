// SPDX-FileCopyrightText: 2025-2026 Sigmastone OÜ
// SPDX-License-Identifier: MPL-2.0

use std::borrow::Cow;

use serde::{Deserialize, Serialize};

/// A trading venue: where a listing trades.
///
/// Coded by ISO 10383 MIC where one exists (`XNAS`, `XLON`), and by a lowercase
/// code of the catalog's own where none does or the source does not say which
/// segment it means (`binance`, `us` for a US listing EODHD did not attribute).
/// The code is the key a ticker's `market` field carries; the table lives in
/// `data/v3/venues.json`.
///
/// Kept separate from [`crate::broker::Broker`]: a venue and the broker used to
/// reach it are different things, and most venues here have no broker at all.
#[derive(Serialize, Deserialize, Clone, Debug, Eq)]
pub struct Venue {
    pub(crate) code: Cow<'static, str>,
    pub(crate) name: Cow<'static, str>,
    /// `None` for a code of the catalog's own.
    pub(crate) mic: Option<Cow<'static, str>>,
    /// ISO 3166-1 alpha-2, when the venue belongs to one country.
    pub(crate) country: Option<Cow<'static, str>>,
}

impl Venue {
    pub fn code(&self) -> &str {
        &self.code
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn mic(&self) -> Option<&str> {
        self.mic.as_deref()
    }

    pub fn country(&self) -> Option<&str> {
        self.country.as_deref()
    }
}

impl PartialEq for Venue {
    fn eq(&self, other: &Self) -> bool {
        self.code == other.code
    }
}
