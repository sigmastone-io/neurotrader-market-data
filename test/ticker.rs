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
        for ticker in c.tickers() {
            assert_eq!(ticker.market(), &Market::Binance);
            assert_eq!(ticker.broker(), &Broker::Binance);
            assert_eq!(ticker.provider(), &HistoricalDataProvider::Binance);
        }
    }

    #[test]
    fn test_deserialize_ticker() {
        let ticker: Ticker = serde_json::from_str(WIRE).unwrap();
        assert_eq!(ticker.symbol(), "ETHBTC");
        assert_eq!(ticker.market(), &Market::Binance);
        assert_eq!(ticker.broker(), &Broker::Binance);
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
