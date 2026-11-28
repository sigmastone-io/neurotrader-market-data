// SPDX-FileCopyrightText: 2025-2026 Sigmastone OÜ
// SPDX-License-Identifier: MPL-2.0

//! Two providers on one venue: the case the old schema could not express.

#[cfg(test)]
mod tests {
    use neurotrader_market_data::Catalog;
    use neurotrader_market_data::historical_data_provider::HistoricalDataProvider;

    /// `ADIG` on the US catch-all venue is served by both EODHD and NGN Market,
    /// as two tickers of one listing.
    #[test]
    fn test_two_providers_one_listing() {
        let c = Catalog::new();
        let eodhd = c
            .get_ticker(HistoricalDataProvider::Eodhd, "us", "ADIG")
            .unwrap();
        let ngn = c
            .get_ticker(HistoricalDataProvider::NgnMarket, "us", "ADIG")
            .unwrap();
        assert_ne!(eodhd.id(), ngn.id());
        assert_eq!(eodhd.base(), ngn.base(), "one instrument");
        assert_eq!(eodhd.quote(), ngn.quote());

        // Short of the provider, the lookup refuses to choose.
        assert!(c.get_ticker_by_market_and_symbol("us", "ADIG").is_none());
        let candidates = c.tickers_by_market_and_symbol("us", "ADIG");
        assert_eq!(candidates.len(), 2);
        assert!(candidates.iter().any(|t| std::ptr::eq(*t, eodhd)));
        assert!(candidates.iter().any(|t| std::ptr::eq(*t, ngn)));

        let feeds = c.tickers_by_listing("us", eodhd.base(), eodhd.quote());
        assert!(feeds.iter().any(|t| std::ptr::eq(*t, eodhd)));
        assert!(feeds.iter().any(|t| std::ptr::eq(*t, ngn)));

        // Each provider serves it on its own terms.
        assert!(c.coverage_of(eodhd).unwrap().from().is_none());
        assert_eq!(c.coverage_of(ngn).unwrap().from(), Some("2021-08-03"));
    }

    /// NGN Market's US symbols are case-sensitive: `ABRpD` is a preferred share
    /// of `ABR`, and is not `ABRPD`.
    #[test]
    fn test_symbols_keep_their_case() {
        let c = Catalog::new();
        let preferred = c
            .get_ticker(HistoricalDataProvider::NgnMarket, "us", "ABRpD")
            .unwrap();
        assert_eq!(preferred.symbol(), "ABRpD");
        let upper = c.get_ticker(HistoricalDataProvider::NgnMarket, "us", "ABRPD");
        assert!(upper.is_none_or(|t| !std::ptr::eq(t, preferred)));
        // Search, by contrast, folds case.
        let found = c.search("abrpd", 10);
        assert!(found.iter().any(|t| std::ptr::eq(*t, preferred)));
    }

    /// Every provider in the catalog has tickers, on venues the table lists.
    #[test]
    fn test_every_provider_serves_something() {
        let c = Catalog::new();
        for provider in [
            HistoricalDataProvider::Binance,
            HistoricalDataProvider::Eodhd,
            HistoricalDataProvider::NgnMarket,
        ] {
            assert!(
                c.tickers().iter().any(|t| *t.provider() == provider),
                "{provider:?}"
            );
        }
        assert!(
            c.get_ticker(HistoricalDataProvider::NgnMarket, "XNSA", "GTCO")
                .is_some()
        );
    }
}
