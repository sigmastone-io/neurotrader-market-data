// SPDX-FileCopyrightText: 2025-2026 Sigmastone OÜ
// SPDX-License-Identifier: MPL-2.0

#[cfg(test)]
mod tests {
    use neurotrader_market_data::Catalog;
    use neurotrader_market_data::Ticker;
    use neurotrader_market_data::broker::Broker;
    use neurotrader_market_data::historical_data_provider::HistoricalDataProvider;

    const WIRE: &str = r#"{
        "id": "86cc9e66-5537-4f0d-89fd-ba5ba2283b84",
        "symbol": "ETHBTC",
        "base": "31f0ea20-3712-4bfd-a105-9c269646c3d6",
        "quote": "870c13af-d5ed-46c7-a0b1-341efa5d8135",
        "market": "binance",
        "broker": "binance",
        "provider": "binance"
    }"#;

    #[test]
    fn test_venue_fields() {
        let c = Catalog::new();
        let ticker = c
            .get_ticker(HistoricalDataProvider::Binance, "binance", "ETHBTC")
            .unwrap();
        assert_eq!(ticker.market(), "binance");
        assert_eq!(ticker.broker(), Some(&Broker::Binance));
        assert_eq!(ticker.provider(), &HistoricalDataProvider::Binance);
        let venue = c.venue_of(ticker).unwrap();
        assert_eq!(venue.code(), "binance");
        assert_eq!(venue.mic(), None);
    }

    /// The venue fields are not independent: a ticker sourced from a venue is
    /// traded through it, and one sourced from a data provider has no broker at
    /// all.
    #[test]
    fn test_venue_fields_are_consistent() {
        let c = Catalog::new();
        for ticker in c.tickers() {
            match ticker.provider() {
                HistoricalDataProvider::Binance => {
                    assert_eq!(ticker.market(), "binance", "{}", ticker.symbol());
                    assert_eq!(
                        ticker.broker(),
                        Some(&Broker::Binance),
                        "{}",
                        ticker.symbol()
                    );
                }
                HistoricalDataProvider::Okx => {
                    assert_eq!(ticker.market(), "okx", "{}", ticker.symbol());
                    assert_eq!(ticker.broker(), Some(&Broker::Okx), "{}", ticker.symbol());
                }
                HistoricalDataProvider::Eodhd
                | HistoricalDataProvider::NgnMarket
                | HistoricalDataProvider::FinancialData => {
                    assert_eq!(ticker.broker(), None, "{}", ticker.symbol());
                }
            }
        }
    }

    #[test]
    fn test_deserialize_ticker() {
        let ticker: Ticker = serde_json::from_str(WIRE).unwrap();
        assert_eq!(ticker.symbol(), "ETHBTC");
        assert_eq!(ticker.market(), "binance");
        assert_eq!(ticker.broker(), Some(&Broker::Binance));
    }

    /// A provider-only ticker carries no broker, and `broker` may be absent from
    /// the wire entirely rather than explicitly null.
    #[test]
    fn test_deserialize_ticker_without_broker() {
        let wire = WIRE.replace("\"broker\": \"binance\"", "\"broker\": null");
        let ticker: Ticker = serde_json::from_str(&wire).unwrap();
        assert_eq!(ticker.broker(), None);
    }

    /// The venue is data, not an enum: a code the catalog does not list comes
    /// off the wire, and only resolving it through the catalog fails.
    #[test]
    fn test_deserialize_accepts_unknown_venue() {
        let wire = WIRE.replace("\"market\": \"binance\"", "\"market\": \"coinbase\"");
        let ticker: Ticker = serde_json::from_str(&wire).unwrap();
        assert_eq!(ticker.market(), "coinbase");
        assert!(Catalog::new().venue_of(&ticker).is_none());
    }

    /// The wire form round-trips without the fields resolved at load time.
    #[test]
    fn test_serialize_ticker() {
        let c = Catalog::new();
        let ticker = c
            .get_ticker(HistoricalDataProvider::Binance, "binance", "ETHBTC")
            .unwrap();
        let json: serde_json::Value = serde_json::to_value(ticker).unwrap();
        let expected: serde_json::Value = serde_json::from_str(WIRE).unwrap();
        assert_eq!(json, expected);
    }

    /// A deserialized ticker has no pre-resolved assets, venue or coverage, so
    /// the catalog has to fall back to a lookup — and must still find them.
    #[test]
    fn test_deserialized_ticker_resolves_through_catalog() {
        let c = Catalog::new();
        let ticker: Ticker = serde_json::from_str(WIRE).unwrap();
        assert_eq!(c.base_of(&ticker).unwrap().symbol(), "ETH");
        assert_eq!(c.quote_of(&ticker).unwrap().symbol(), "BTC");
        assert_eq!(c.venue_of(&ticker).unwrap().code(), "binance");
        assert!(c.coverage_of(&ticker).unwrap().serves("1m"));
    }
}
