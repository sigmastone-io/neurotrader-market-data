// SPDX-FileCopyrightText: 2025-2026 Sigmastone OÜ
// SPDX-License-Identifier: MPL-2.0

#[cfg(test)]
mod tests {
    use neurotrader_market_data::Catalog;
    use neurotrader_market_data::historical_data_provider::HistoricalDataProvider;

    #[test]
    fn test_exact_symbol_ranks_first() {
        let c = Catalog::new();
        let found = c.search("btceur", 50);
        assert!(!found.is_empty());
        assert_eq!(found[0].symbol(), "BTCEUR");
        // Every hit is either the symbol itself, a longer symbol starting with
        // it, or a line of an asset called that.
        for ticker in &found {
            let symbol = ticker.symbol().to_lowercase();
            let base = c.base_of(ticker).unwrap();
            assert!(
                symbol.starts_with("btceur")
                    || base.symbol().eq_ignore_ascii_case("btceur")
                    || base.name().to_lowercase().contains("btceur"),
                "{}",
                ticker.symbol()
            );
        }
    }

    #[test]
    fn test_prefix_follows_exact() {
        let c = Catalog::new();
        let found = c.search("BTC", 1000);
        let exact: Vec<_> = found
            .iter()
            .take_while(|t| t.symbol().eq_ignore_ascii_case("btc"))
            .collect();
        let rest = &found[exact.len()..];
        assert!(
            rest.iter().any(|t| t.symbol() == "BTCEUR"),
            "prefix matches follow the exact ones"
        );
        // Prefix matches come before matches on the asset alone.
        let last_prefix = rest
            .iter()
            .rposition(|t| t.symbol().to_lowercase().starts_with("btc"))
            .unwrap();
        let first_other = rest
            .iter()
            .position(|t| !t.symbol().to_lowercase().starts_with("btc"));
        if let Some(first_other) = first_other {
            assert!(last_prefix < first_other);
        }
    }

    /// `aapl` finds Apple's Nasdaq line by symbol and its London and Xetra
    /// lines by the asset they price.
    #[test]
    fn test_asset_symbol_finds_other_listings() {
        let c = Catalog::new();
        let found = c.search("aapl", 100);
        assert_eq!(found[0].symbol(), "AAPL");
        assert_eq!(found[0].market(), "XNAS");
        let apple = c
            .get_ticker(HistoricalDataProvider::Eodhd, "XNAS", "AAPL")
            .unwrap();
        let other_lines = c.tickers_by_base(apple.base());
        assert!(other_lines.len() > 1);
        for line in other_lines {
            assert!(
                found.iter().any(|t| std::ptr::eq(*t, *line)),
                "{} on {} not found",
                line.symbol(),
                line.market()
            );
        }
    }

    #[test]
    fn test_name_substring() {
        let c = Catalog::new();
        let found = c.search("apple inc", 100);
        assert!(!found.is_empty());
        assert!(found.iter().any(|t| t.symbol() == "AAPL"));
        for ticker in &found {
            let base = c.base_of(ticker).unwrap();
            assert!(
                base.name().to_lowercase().contains("apple inc"),
                "{} ({})",
                ticker.symbol(),
                base.name()
            );
        }
    }

    #[test]
    fn test_case_and_whitespace_are_ignored() {
        let c = Catalog::new();
        let lower = c.search("ethbtc", 10);
        let upper = c.search("  ETHBTC ", 10);
        assert!(!lower.is_empty());
        assert_eq!(lower.len(), upper.len());
        for (a, b) in lower.iter().zip(&upper) {
            assert!(std::ptr::eq(*a, *b));
        }
    }

    #[test]
    fn test_limit_and_empty_query() {
        let c = Catalog::new();
        assert_eq!(c.search("btc", 3).len(), 3);
        assert_eq!(c.search("btc", 1)[0].symbol(), "BTC");
        assert!(c.search("btc", 0).is_empty());
        assert!(c.search("", 10).is_empty());
        assert!(c.search("   ", 10).is_empty());
        assert!(c.search("no such thing anywhere", 10).is_empty());
    }

    #[test]
    fn test_no_duplicates() {
        let c = Catalog::new();
        let found = c.search("a", 100_000);
        let mut ids: Vec<_> = found.iter().map(|t| t.id().as_u128()).collect();
        let before = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), before);
    }
}
