#[cfg(test)]
mod tests {
    use neurotrader_market_data::AssetId;
    use neurotrader_market_data::AssetType;
    use neurotrader_market_data::Catalog;
    use neurotrader_market_data::TickerId;

    #[test]
    fn test_currency() {
        let c = Catalog::new();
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
        let c = Catalog::new();
        assert!(!c.assets().is_empty());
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
        let c = Catalog::new();
        assert!(!c.tickers().is_empty());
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

    #[test]
    fn test_resolved_ticker_assets() {
        let c = Catalog::new();
        let ticker = c.get_ticker_by_symbol("ETHBTC").unwrap();
        // The build script pre-resolved these, but they must agree with what a
        // lookup by ID returns.
        assert_eq!(c.base_of(ticker).unwrap().symbol(), "ETH");
        assert_eq!(c.quote_of(ticker).unwrap().symbol(), "BTC");
        assert!(std::ptr::eq(
            c.base_of(ticker).unwrap(),
            c.get_asset_by_id(ticker.base()).unwrap()
        ));
        assert!(std::ptr::eq(
            c.quote_of(ticker).unwrap(),
            c.get_asset_by_id(ticker.quote()).unwrap()
        ));

        for ticker in c.tickers() {
            assert!(c.base_of(ticker).is_some(), "{} base", ticker.symbol());
            assert!(c.quote_of(ticker).is_some(), "{} quote", ticker.symbol());
        }
    }

    #[test]
    fn test_lookups_agree_with_slices() {
        let c = Catalog::new();
        assert_eq!(c.assets().len(), 601);
        assert_eq!(c.tickers().len(), 2992);
        for asset in c.assets() {
            assert!(std::ptr::eq(c.get_asset_by_id(asset.id()).unwrap(), asset));
            assert!(std::ptr::eq(
                c.get_asset_by_symbol(asset.symbol()).unwrap(),
                asset
            ));
        }
        for ticker in c.tickers() {
            assert!(std::ptr::eq(
                c.get_ticker_by_id(ticker.id()).unwrap(),
                ticker
            ));
            assert!(std::ptr::eq(
                c.get_ticker_by_symbol(ticker.symbol()).unwrap(),
                ticker
            ));
        }
        assert!(c.get_asset_by_symbol("NOT-AN-ASSET").is_none());
        assert!(c.get_ticker_by_symbol("NOT-A-TICKER").is_none());
    }

    /// Lookups hand back `&'static` data, so a caller can keep what it got
    /// without holding on to the `Catalog` it came from.
    #[test]
    fn test_results_outlive_the_catalog() {
        let asset: &'static _ = Catalog::new().get_asset_by_symbol("BTC").unwrap();
        assert_eq!(asset.symbol(), "BTC");
    }
}
