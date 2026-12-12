// SPDX-FileCopyrightText: 2025-2026 Sigmastone OÜ
// SPDX-License-Identifier: MPL-2.0

#[cfg(test)]
mod tests {
    use neurotrader_market_data::Catalog;
    use neurotrader_market_data::broker::Broker;
    use neurotrader_market_data::historical_data_provider::HistoricalDataProvider;

    #[test]
    fn test_provider_defaults() {
        let c = Catalog::new();
        let binance = c
            .get_ticker(HistoricalDataProvider::Binance, "binance", "BTCEUR")
            .unwrap();
        let coverage = c.coverage_of(binance).unwrap();
        assert!(coverage.serves("1s"));
        assert!(coverage.serves("1m"));
        assert!(coverage.serves("1d"));
        assert!(coverage.serves("1mo"));
        assert!(!coverage.serves("1M"), "Binance's own code, not the SDK's");
        assert!(!coverage.serves("2d"));
        assert_eq!(coverage.intervals().count(), 16);
        assert_eq!(coverage.from(), None);
        assert!(coverage.live());

        let eodhd = c
            .get_ticker(HistoricalDataProvider::Eodhd, "XNAS", "AAPL")
            .unwrap();
        let coverage = c.coverage_of(eodhd).unwrap();
        assert_eq!(coverage.intervals().collect::<Vec<_>>(), ["1d"]);
        assert!(!coverage.serves("1m"));
        assert_eq!(coverage.from(), None);
        assert!(!coverage.live());
    }

    #[test]
    fn test_every_ticker_has_coverage() {
        let c = Catalog::new();
        for ticker in c.tickers() {
            let coverage = c.coverage_of(ticker).unwrap();
            assert!(
                coverage.intervals().count() > 0 || coverage.live(),
                "{} is served neither as history nor live",
                ticker.symbol()
            );
        }
    }

    /// OKX's terms forbid holding its candles for others, so its feeds are live
    /// and have no history.
    #[test]
    fn test_okx_is_live_only() {
        let c = Catalog::new();
        let okx = c
            .get_ticker(HistoricalDataProvider::Okx, "okx", "BTC-USDT")
            .unwrap();
        let coverage = c.coverage_of(okx).unwrap();
        assert_eq!(coverage.intervals().count(), 0);
        assert!(coverage.live());
        assert_eq!(okx.broker(), Some(&Broker::Okx));
    }

    /// Tickers with the same coverage share one object: it is resolved per
    /// ticker but stored once per distinct value.
    #[test]
    fn test_coverage_is_shared() {
        let c = Catalog::new();
        let a = c
            .get_ticker(HistoricalDataProvider::Binance, "binance", "BTCEUR")
            .unwrap();
        let b = c
            .get_ticker(HistoricalDataProvider::Binance, "binance", "ETHBTC")
            .unwrap();
        assert!(std::ptr::eq(
            c.coverage_of(a).unwrap(),
            c.coverage_of(b).unwrap()
        ));
    }
}
