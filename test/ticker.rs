#[cfg(test)]
mod tests {
    use neurotrader_market_data::Catalog;
    use neurotrader_market_data::Ticker;
    use neurotrader_market_data::broker::Broker;
    use neurotrader_market_data::historical_data_provider::HistoricalDataProvider;
    use neurotrader_market_data::market::Market;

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
            .get_ticker_by_market_and_symbol(Market::Binance, "ETHBTC")
            .unwrap();
        assert_eq!(ticker.market(), &Market::Binance);
        assert_eq!(ticker.broker(), Some(&Broker::Binance));
        assert_eq!(ticker.provider(), &HistoricalDataProvider::Binance);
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
                    assert_eq!(ticker.market(), &Market::Binance, "{}", ticker.symbol());
                    assert_eq!(
                        ticker.broker(),
                        Some(&Broker::Binance),
                        "{}",
                        ticker.symbol()
                    );
                }
                HistoricalDataProvider::Eodhd => {
                    assert_eq!(ticker.broker(), None, "{}", ticker.symbol());
                }
            }
        }
    }

    #[test]
    fn test_deserialize_ticker() {
        let ticker: Ticker = serde_json::from_str(WIRE).unwrap();
        assert_eq!(ticker.symbol(), "ETHBTC");
        assert_eq!(ticker.market(), &Market::Binance);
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

    /// A venue the enum does not know about is rejected when it comes off the
    /// wire. In the compiled catalog the same value is rejected by `build.rs`,
    /// which fails the build instead.
    #[test]
    fn test_deserialize_rejects_unknown_venue() {
        let wire = WIRE.replace("\"market\": \"binance\"", "\"market\": \"coinbase\"");
        let err = serde_json::from_str::<Ticker>(&wire)
            .unwrap_err()
            .to_string();
        assert!(err.contains("unknown variant `coinbase`"), "{err}");
    }

    /// A deserialized ticker has no pre-resolved assets, so the catalog has to
    /// fall back to a lookup by ID — and must still find them.
    #[test]
    fn test_deserialized_ticker_resolves_through_catalog() {
        let c = Catalog::new();
        let ticker: Ticker = serde_json::from_str(WIRE).unwrap();
        assert_eq!(c.base_of(&ticker).unwrap().symbol(), "ETH");
        assert_eq!(c.quote_of(&ticker).unwrap().symbol(), "BTC");
    }
}
