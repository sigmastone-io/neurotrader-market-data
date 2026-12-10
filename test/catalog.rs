// SPDX-FileCopyrightText: 2025-2026 Sigmastone OÜ
// SPDX-License-Identifier: MPL-2.0

#[cfg(test)]
mod tests {
    use neurotrader_market_data::AssetId;
    use neurotrader_market_data::AssetType;
    use neurotrader_market_data::Catalog;
    use neurotrader_market_data::TickerId;
    use neurotrader_market_data::historical_data_provider::HistoricalDataProvider;

    #[test]
    fn test_currency() {
        let c = Catalog::new();
        // By type, not by bare symbol: `USD` is also the symbol of an ETF.
        let asset = c
            .get_asset_by_type_and_symbol(AssetType::Fiat, "USD")
            .unwrap();
        assert_eq!(asset.symbol(), "USD");
        assert_eq!(asset.name(), "United States Dollar");
        assert_eq!(asset.asset_type(), &AssetType::Fiat);
        assert_eq!(asset.sign().unwrap(), "$");
        let asset = c
            .get_asset_by_type_and_symbol(AssetType::Fiat, "EUR")
            .unwrap();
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
        let asset = c
            .get_asset_by_type_and_symbol(AssetType::Crypto, "BTC")
            .unwrap();
        assert_eq!(asset.symbol(), "BTC");
        assert_eq!(
            asset.id(),
            &AssetId::from("870c13af-d5ed-46c7-a0b1-341efa5d8135")
        );
        assert_eq!(asset.asset_type(), &AssetType::Crypto);
        // USD asset
        let asset = c
            .get_asset_by_type_and_symbol(AssetType::Fiat, "USD")
            .unwrap();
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
        // ETH/BTC ticker
        let ticker = c
            .get_ticker(HistoricalDataProvider::Binance, "binance", "ETHBTC")
            .unwrap();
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

        // BTC/EUR ticker, through the venue-only lookup: one provider serves it.
        let ticker = c
            .get_ticker_by_market_and_symbol("binance", "BTCEUR")
            .unwrap();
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

    /// Ids minted under the old schema survive the venue recoding.
    #[test]
    fn test_ids_are_preserved() {
        let c = Catalog::new();
        let apple = c
            .get_ticker_by_id(&TickerId::from("ad9967a6-8a41-4f86-883e-8f5c26cc60c7"))
            .unwrap();
        assert_eq!(apple.symbol(), "A");
        assert_eq!(apple.market(), "XNYS");
        assert_eq!(apple.provider(), &HistoricalDataProvider::Eodhd);
    }

    #[test]
    fn test_resolved_ticker_assets() {
        let c = Catalog::new();
        let ticker = c
            .get_ticker(HistoricalDataProvider::Binance, "binance", "ETHBTC")
            .unwrap();
        // Loading pre-resolved these, but they must agree with what a lookup by
        // ID returns.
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

    /// Every lookup has to agree with the slice it indexes, for every entry —
    /// same object, not just an equal one.
    #[test]
    fn test_lookups_agree_with_slices() {
        let c = Catalog::new();
        assert!(!c.assets().is_empty());
        assert!(!c.tickers().is_empty());

        for asset in c.assets() {
            assert!(std::ptr::eq(c.get_asset_by_id(asset.id()).unwrap(), asset));
            let candidates = c.assets_by_symbol(asset.symbol());
            assert!(
                candidates.iter().any(|found| std::ptr::eq(*found, asset)),
                "{} is missing from its own symbol group",
                asset.symbol()
            );
            // Not an identity check: several exchanges list the same symbol as
            // the same asset class, so this returns one of the candidates.
            let by_type = c
                .get_asset_by_type_and_symbol(*asset.asset_type(), asset.symbol())
                .unwrap();
            assert_eq!(by_type.asset_type(), asset.asset_type());
            assert_eq!(by_type.symbol(), asset.symbol());
        }

        for ticker in c.tickers() {
            assert!(std::ptr::eq(
                c.get_ticker_by_id(ticker.id()).unwrap(),
                ticker
            ));
            // The natural key names exactly this ticker.
            assert!(std::ptr::eq(
                c.get_ticker(*ticker.provider(), ticker.market(), ticker.symbol())
                    .unwrap(),
                ticker
            ));
            for (group, candidates) in [
                ("symbol", c.tickers_by_symbol(ticker.symbol())),
                (
                    "market and symbol",
                    c.tickers_by_market_and_symbol(ticker.market(), ticker.symbol()),
                ),
                (
                    "listing",
                    c.tickers_by_listing(ticker.market(), ticker.base(), ticker.quote()),
                ),
                (
                    "instrument",
                    c.tickers_by_instrument(ticker.base(), ticker.quote()),
                ),
                ("base", c.tickers_by_base(ticker.base())),
                ("venue", c.tickers_by_venue(ticker.market())),
            ] {
                assert!(
                    candidates.iter().any(|found| std::ptr::eq(*found, ticker)),
                    "{} is missing from its own {group} group",
                    ticker.symbol()
                );
            }
            assert!(c.providers().contains(ticker.provider()));
        }

        // The per-venue counts add up to the venue's feeds, and the venues'
        // feeds to the whole catalog.
        let mut total = 0;
        for venue in c.venues() {
            let feeds = c.tickers_by_venue(venue.code());
            assert_eq!(c.feed_count(venue.code()), feeds.len());
            let counted: usize = c
                .feeds_by_provider(venue.code())
                .iter()
                .map(|(_, n)| n)
                .sum();
            assert_eq!(counted, feeds.len(), "{}", venue.code());
            for (provider, n) in c.feeds_by_provider(venue.code()) {
                assert_eq!(
                    feeds.iter().filter(|t| t.provider() == provider).count(),
                    *n
                );
            }
            total += feeds.len();
        }
        assert_eq!(total, c.tickers().len());
    }

    /// A lookup short of the natural key resolves only when it names exactly
    /// one entry. An ambiguous one yields `None` rather than an arbitrary
    /// candidate.
    #[test]
    fn test_partial_lookups_are_unique_or_none() {
        let c = Catalog::new();
        for asset in c.assets() {
            let unique = c.assets_by_symbol(asset.symbol()).len() == 1;
            assert_eq!(
                c.get_asset_by_symbol(asset.symbol()).is_some(),
                unique,
                "{}",
                asset.symbol()
            );
        }
        for ticker in c.tickers() {
            let unique = c.tickers_by_symbol(ticker.symbol()).len() == 1;
            assert_eq!(
                c.get_ticker_by_symbol(ticker.symbol()).is_some(),
                unique,
                "{}",
                ticker.symbol()
            );
            let unique = c
                .tickers_by_market_and_symbol(ticker.market(), ticker.symbol())
                .len()
                == 1;
            assert_eq!(
                c.get_ticker_by_market_and_symbol(ticker.market(), ticker.symbol())
                    .is_some(),
                unique,
                "{} on {}",
                ticker.symbol(),
                ticker.market()
            );
        }
    }

    /// One company, several venues, one asset: the Nasdaq, London and Xetra
    /// lines of Apple share a base and differ in venue, symbol and quote.
    #[test]
    fn test_one_instrument_many_listings() {
        let c = Catalog::new();
        let apple = c
            .get_ticker(HistoricalDataProvider::Eodhd, "XNAS", "AAPL")
            .unwrap();
        let lines = c.tickers_by_base(apple.base());
        let venues: Vec<(&str, &str)> = lines.iter().map(|t| (t.market(), t.symbol())).collect();
        assert!(venues.contains(&("XNAS", "AAPL")), "{venues:?}");
        assert!(venues.contains(&("XLON", "0R2V")), "{venues:?}");
        assert!(venues.contains(&("XETR", "APC")), "{venues:?}");
        // Priced in USD on Nasdaq only, so the instrument has one listing there.
        let usd = c.quote_of(apple).unwrap();
        assert_eq!(usd.symbol(), "USD");
        let in_usd = c.tickers_by_instrument(apple.base(), usd.id());
        assert!(in_usd.iter().any(|t| std::ptr::eq(*t, apple)));
        assert!(
            in_usd
                .iter()
                .all(|t| c.quote_of(t).unwrap().symbol() == "USD")
        );
    }

    #[test]
    fn test_symbol_lookups_are_case_sensitive() {
        let c = Catalog::new();
        assert!(
            c.get_ticker(HistoricalDataProvider::Binance, "binance", "ETHBTC")
                .is_some()
        );
        assert!(
            c.get_ticker(HistoricalDataProvider::Binance, "binance", "ethbtc")
                .is_none()
        );
        assert!(c.tickers_by_symbol("ethbtc").is_empty());
        assert!(
            c.tickers_by_market_and_symbol("binance", "ethbtc")
                .is_empty()
        );
    }

    #[test]
    fn test_unknown_symbols_resolve_to_nothing() {
        let c = Catalog::new();
        assert!(c.get_asset_by_symbol("NOT-AN-ASSET").is_none());
        assert!(c.assets_by_symbol("NOT-AN-ASSET").is_empty());
        assert!(
            c.get_asset_by_type_and_symbol(AssetType::Fiat, "NOT-AN-ASSET")
                .is_none()
        );
        assert!(c.get_ticker_by_symbol("NOT-A-TICKER").is_none());
        assert!(c.tickers_by_symbol("NOT-A-TICKER").is_empty());
        assert!(
            c.get_ticker(HistoricalDataProvider::Binance, "binance", "NOT-A-TICKER")
                .is_none()
        );
        assert!(
            c.get_ticker_by_market_and_symbol("binance", "NOT-A-TICKER")
                .is_none()
        );
        // A real symbol on a market that does not list it.
        assert!(
            c.get_ticker_by_market_and_symbol("XNAS", "ETHBTC")
                .is_none()
        );
        // A real symbol at a provider that does not serve it.
        assert!(
            c.get_ticker(HistoricalDataProvider::Eodhd, "binance", "ETHBTC")
                .is_none()
        );
        // A venue nobody lists anything on.
        assert!(c.tickers_by_market_and_symbol("XXXX", "ETHBTC").is_empty());
        let nothing = AssetId::from("00000000-0000-0000-0000-000000000000");
        assert!(
            c.tickers_by_listing("binance", &nothing, &nothing)
                .is_empty()
        );
        assert!(c.tickers_by_instrument(&nothing, &nothing).is_empty());
        assert!(c.tickers_by_base(&nothing).is_empty());
    }

    /// Lookups hand back `&'static` data, so a caller can keep what it got
    /// without holding on to the `Catalog` it came from.
    #[test]
    fn test_results_outlive_the_catalog() {
        let asset: &'static _ = Catalog::new()
            .get_asset_by_type_and_symbol(AssetType::Crypto, "BTC")
            .unwrap();
        assert_eq!(asset.symbol(), "BTC");
    }
}
