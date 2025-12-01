#[cfg(test)]
mod tests {
    use neurotrader_market_data::AssetId;
    use neurotrader_market_data::AssetType;
    use neurotrader_market_data::Catalog;
    use neurotrader_market_data::TickerId;

    #[test]
    fn test_currency() {
        let c = Catalog::new().unwrap();
        let asset = c.get_asset_by_symbol("USD").unwrap();
        assert_eq!(asset.symbol(), "USD");
        assert_eq!(asset.name(), "United States Dollar");
        assert_eq!(asset.asset_type(), &AssetType::Fiat);
        assert_eq!(asset.sign().unwrap(), "$");
        let asset = c.get_asset_by_symbol("EUR").unwrap();
        assert_eq!(asset.symbol(), "EUR");
        assert_eq!(asset.name(), "Euro");
        assert_eq!(asset.asset_type(), &AssetType::Fiat);
        assert_eq!(asset.sign().unwrap(), "€");
    }

    #[test]
    fn test_assets() {
        let c = Catalog::new().unwrap();
        assert!(c.assets().len() > 0);
        // BTC asset
        let asset = c.get_asset_by_symbol("BTC").unwrap();
        assert_eq!(asset.symbol(), "BTC");
        assert_eq!(
            asset.id(),
            &AssetId::from("870c13af-d5ed-46c7-a0b1-341efa5d8135")
        );
        assert_eq!(asset.asset_type(), &AssetType::Crypto);
        // USD asset
        let asset = c.get_asset_by_symbol("USD").unwrap();
        assert_eq!(asset.symbol(), "USD");
        assert_eq!(
            asset.id(),
            &AssetId::from("a8c9b9b8-6dc6-4eb8-b786-74591da9e83f")
        );
        assert_eq!(asset.name(), "United States Dollar");
        assert_eq!(asset.asset_type(), &AssetType::Fiat);
        // ETH asset
        let asset = c
            .get_asset_by_id(&AssetId::from("31f0ea20-3712-4bfd-a105-9c269646c3d6"))
            .unwrap();
        assert_eq!(asset.symbol(), "ETH");
        assert_eq!(
            asset.id(),
            &AssetId::from("31f0ea20-3712-4bfd-a105-9c269646c3d6")
        );
        assert_eq!(asset.asset_type(), &AssetType::Crypto);
    }

    #[test]
    fn test_tickers() {
        let c = Catalog::new().unwrap();
        assert!(c.tickers().len() > 0);
        // BTC/USD ticker
        let ticker = c.get_ticker_by_symbol("ETHBTC").unwrap();
        assert_eq!(ticker.symbol(), "ETHBTC");
        assert_eq!(
            ticker.id(),
            &TickerId::from("86cc9e66-5537-4f0d-89fd-ba5ba2283b84")
        );
        assert_eq!(
            ticker.base(),
            &AssetId::from("31f0ea20-3712-4bfd-a105-9c269646c3d6")
        );
        assert_eq!(
            ticker.quote(),
            &AssetId::from("870c13af-d5ed-46c7-a0b1-341efa5d8135")
        );
        assert_eq!(c.get_asset_by_id(ticker.base()).unwrap().symbol(), "ETH");
        assert_eq!(c.get_asset_by_id(ticker.quote()).unwrap().symbol(), "BTC");

        // BTC/EUR ticker
        let ticker = c.get_ticker_by_symbol("BTCEUR").unwrap();
        assert_eq!(ticker.symbol(), "BTCEUR");
        assert_eq!(
            ticker.id(),
            &TickerId::from("c9c28886-2584-4f99-9686-8e9dbacb3902")
        );
        assert_eq!(
            ticker.base(),
            &AssetId::from("870c13af-d5ed-46c7-a0b1-341efa5d8135")
        );
        assert_eq!(
            ticker.quote(),
            &AssetId::from("e5708689-0d8c-4b08-a81b-c8aa38678b29")
        );
        assert_eq!(c.get_asset_by_id(ticker.base()).unwrap().symbol(), "BTC");
        assert_eq!(c.get_asset_by_id(ticker.quote()).unwrap().symbol(), "EUR");
    }
}
