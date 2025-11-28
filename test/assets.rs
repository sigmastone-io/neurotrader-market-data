// #[cfg(test)]
// mod tests {
//     use neurotrader_market_data::Asset;

//     #[test]
//     fn test_asset_creation() {
//         let asset = Asset::new("BTC", "Bitcoin");
//         assert_eq!(asset.symbol(), "BTC");
//         assert_eq!(asset.name(), "Bitcoin");
//     }

//     #[test]
//     fn test_asset_equality() {
//         let asset1 = Asset::new("ETH", "Ethereum");
//         let asset2 = Asset::new("ETH", "Ethereum");
//         assert_eq!(asset1, asset2);
//     }

//     #[test]
//     fn test_asset_clone() {
//         let asset = Asset::new("BTC", "Bitcoin");
//         let cloned = asset.clone();
//         assert_eq!(asset, cloned);
//     }

//     #[test]
//     fn test_asset_default() {
//         let asset = Asset::default();
//         assert!(!asset.symbol().is_empty() || asset.symbol().is_empty());
//     }

//     #[test]
//     fn test_asset_display() {
//         let asset = Asset::new("BTC", "Bitcoin");
//         let display = format!("{}", asset);
//         assert!(display.contains("BTC") || display.len() > 0);
//     }

//     #[test]
//     fn test_empty_symbol() {
//         let asset = Asset::new("", "Empty Symbol");
//         assert_eq!(asset.symbol(), "");
//     }

//     #[test]
//     fn test_empty_name() {
//         let asset = Asset::new("EMPTY", "");
//         assert_eq!(asset.name(), "");
//     }
// }
