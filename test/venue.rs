// SPDX-FileCopyrightText: 2025-2026 Sigmastone OÜ
// SPDX-License-Identifier: MPL-2.0

#[cfg(test)]
mod tests {
    use neurotrader_market_data::Catalog;

    #[test]
    fn test_venues() {
        let c = Catalog::new();
        assert!(!c.venues().is_empty());
        let nasdaq = c.get_venue("XNAS").unwrap();
        assert_eq!(nasdaq.code(), "XNAS");
        assert_eq!(nasdaq.mic(), Some("XNAS"));
        assert_eq!(nasdaq.name(), "Nasdaq");
        assert_eq!(nasdaq.country(), Some("US"));
        // A code of the catalog's own has no MIC.
        let us = c.get_venue("us").unwrap();
        assert_eq!(us.mic(), None);
        assert_eq!(us.country(), Some("US"));
        assert!(c.get_venue("XXXX").is_none());
        // Codes are exact.
        assert!(c.get_venue("xnas").is_none());
    }

    /// Every venue a ticker names is in the table. The table may lead the
    /// data: a venue is added with the provider that serves it, before its
    /// tickers are merged.
    #[test]
    fn test_venues_agree_with_tickers() {
        let c = Catalog::new();
        for venue in c.venues() {
            assert!(std::ptr::eq(c.get_venue(venue.code()).unwrap(), venue));
        }
        for ticker in c.tickers() {
            let venue = c.venue_of(ticker).unwrap();
            assert_eq!(venue.code(), ticker.market());
            assert!(std::ptr::eq(venue, c.get_venue(ticker.market()).unwrap()));
        }
    }

    /// A MIC is four upper-case ASCII characters; anything else is a code of
    /// the catalog's own and must be lowercase, so the two never collide.
    #[test]
    fn test_venue_codes_are_well_formed() {
        for venue in Catalog::new().venues() {
            match venue.mic() {
                Some(mic) => {
                    assert_eq!(mic, venue.code());
                    assert_eq!(mic.len(), 4, "{mic}");
                    assert!(
                        mic.bytes()
                            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit()),
                        "{mic}"
                    );
                }
                None => assert!(
                    venue
                        .code()
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()),
                    "{}",
                    venue.code()
                ),
            }
        }
    }
}
