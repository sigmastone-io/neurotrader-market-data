// SPDX-FileCopyrightText: 2026 Sigmastone OÜ
// SPDX-License-Identifier: MPL-2.0

#[cfg(test)]
mod tests {
    use neurotrader_market_data::broker::Broker;
    use neurotrader_market_data::{Catalog, Session, SessionState};

    // 2026-12-24 is an early close (13:00 New York, 18:00 UTC), 2026-12-25 a
    // holiday, 2026-12-28 an ordinary Monday (09:30 to 16:00 New York, 14:30 to
    // 21:00 UTC). Winter, so New York is UTC-5.
    const EARLY_OPEN: i64 = 1_798_122_600; // 2026-12-24T14:30:00Z
    const EARLY_CLOSE: i64 = 1_798_135_200; // 2026-12-24T18:00:00Z
    const MONDAY_OPEN: i64 = 1_798_468_200; // 2026-12-28T14:30:00Z
    const MONDAY_CLOSE: i64 = 1_798_491_600; // 2026-12-28T21:00:00Z

    #[test]
    fn test_us_venues_share_one_calendar_and_crypto_has_none() {
        let c = Catalog::new();
        let nyse = c
            .calendar_of_venue("XNYS")
            .expect("the NYSE has a calendar");
        assert_eq!(nyse.code(), "us-equity");
        for venue in ["XNAS", "ARCX", "XASE", "BATS", "us"] {
            assert!(
                std::ptr::eq(c.calendar_of_venue(venue).unwrap(), nyse),
                "{venue}"
            );
        }
        assert!(c.calendar_of_venue("binance").is_none());
        assert_eq!(c.calendars().len(), 1);
    }

    #[test]
    fn test_an_early_close_a_holiday_and_an_ordinary_day() {
        let calendar = Catalog::new().calendar_of_venue("XNAS").unwrap();
        let early = Session {
            open: EARLY_OPEN,
            close: EARLY_CLOSE,
        };
        let monday = Session {
            open: MONDAY_OPEN,
            close: MONDAY_CLOSE,
        };

        assert_eq!(calendar.state_at(EARLY_OPEN), SessionState::Open(early));
        assert_eq!(
            calendar.state_at(EARLY_CLOSE - 1),
            SessionState::Open(early)
        );
        // The close itself is closed, and the holiday and the weekend are
        // skipped to the Monday.
        assert_eq!(
            calendar.state_at(EARLY_CLOSE),
            SessionState::Closed { next: Some(monday) }
        );
        assert_eq!(
            calendar.state_at(EARLY_CLOSE + 86_400),
            SessionState::Closed { next: Some(monday) }
        );
        assert_eq!(
            calendar.state_at(EARLY_OPEN - 1),
            SessionState::Closed { next: Some(early) }
        );
        assert_eq!(
            calendar.sessions_between(EARLY_OPEN, MONDAY_CLOSE),
            &[early, monday]
        );
        assert_eq!(
            calendar.sessions_between(EARLY_CLOSE, MONDAY_OPEN),
            &[] as &[Session]
        );
    }

    /// Summer time moves the open to 13:30 UTC; the sessions are instants, so
    /// the change is in the data and not in any arithmetic here.
    #[test]
    fn test_summer_sessions_open_an_hour_earlier_in_utc() {
        let calendar = Catalog::new().calendar_of_venue("XNYS").unwrap();
        let june_15_2026_open = 1_781_530_200; // 2026-06-15T13:30:00Z
        match calendar.state_at(june_15_2026_open) {
            SessionState::Open(session) => {
                assert_eq!(session.close - session.open, 6 * 3_600 + 1_800)
            }
            other => panic!("expected open, got {other:?}"),
        }
    }

    #[test]
    fn test_outside_the_span_is_not_covered() {
        let calendar = Catalog::new().calendar_of_venue("XNYS").unwrap();
        assert_eq!(
            calendar.state_at(calendar.from() - 1),
            SessionState::NotCovered
        );
        assert_eq!(
            calendar.state_at(calendar.until()),
            SessionState::NotCovered
        );
        assert_eq!(calendar.first_day(), "2018-01-01");
        assert_eq!(calendar.last_day(), "2028-12-31");
        // The last covered session leaves the market closed with nothing
        // known after it.
        let last = *calendar.sessions().last().unwrap();
        assert_eq!(
            calendar.state_at(last.close),
            SessionState::Closed { next: None }
        );
    }

    #[test]
    fn test_broker_exchange_codes_resolve_to_venues() {
        let c = Catalog::new();
        for (code, venue) in [
            ("NSQ", "XNAS"),
            ("NYSE", "XNYS"),
            ("ASE", "XASE"),
            ("PSE", "ARCX"),
            ("BAT", "BATS"),
        ] {
            let named = c.venue_of_broker_exchange(Broker::Webull, code);
            assert_eq!(named.map(|v| v.code()), Some(venue), "{code}");
        }
        // Several OTC venues share this one, so it names none of them.
        assert!(c.venue_of_broker_exchange(Broker::Webull, "OTC").is_none());
        let nasdaq = c.venue_of_broker_exchange(Broker::Webull, "NSQ").unwrap();
        assert_eq!(nasdaq.code(), "XNAS");
        assert!(
            c.venue_of_broker_exchange(Broker::Webull, "XNAS").is_none(),
            "only the broker's own codes"
        );
        assert!(c.venue_of_broker_exchange(Broker::Binance, "NSQ").is_none());
    }
}
