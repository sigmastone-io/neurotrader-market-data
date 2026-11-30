// SPDX-FileCopyrightText: 2025-2026 Sigmastone OÜ
// SPDX-License-Identifier: MPL-2.0

//! Two providers on one venue: the case the old schema could not express.

#[cfg(test)]
mod tests {
    use neurotrader_market_data::Catalog;
    use neurotrader_market_data::historical_data_provider::HistoricalDataProvider;

    /// `ADIG` on the US catch-all venue is served by EODHD, NGN Market and
    /// FinancialData.Net, as three tickers of one listing.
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
        assert_eq!(candidates.len(), 3);
        assert!(
            candidates
                .iter()
                .any(|t| *t.provider() == HistoricalDataProvider::FinancialData)
        );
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
            HistoricalDataProvider::FinancialData,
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

    /// FinancialData.Net's list carries no exchange, so its US stocks are on the
    /// catch-all venue, daily only, and share the asset another provider brought.
    #[test]
    fn test_financialdata_serves_us_stocks_daily() {
        let c = Catalog::new();
        let apple = c
            .get_ticker(HistoricalDataProvider::FinancialData, "us", "AAPL")
            .unwrap();
        let eodhd = c
            .get_ticker(HistoricalDataProvider::Eodhd, "XNAS", "AAPL")
            .unwrap();
        assert_ne!(apple.id(), eodhd.id(), "two feeds");
        assert_eq!(apple.base(), eodhd.base(), "one company");
        assert_eq!(apple.broker(), None);

        let coverage = c.coverage_of(apple).unwrap();
        assert_eq!(coverage.intervals().collect::<Vec<_>>(), ["1d"]);
        assert_eq!(coverage.from(), None);
        assert!(!coverage.live());

        // A share class is spelled with a hyphen, as the vendor spells it.
        assert!(
            c.get_ticker(HistoricalDataProvider::FinancialData, "us", "BRK-B")
                .is_some()
        );
        assert!(
            c.get_ticker(HistoricalDataProvider::FinancialData, "us", "BRK.B")
                .is_none()
        );
    }
}
