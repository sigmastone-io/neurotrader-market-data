# neurotrader-market-data

The market catalogue NeuroTrader prices against: assets, venues, and the feeds each provider serves
for them, compiled into the library and looked up without I/O.

```rust
use neurotrader_market_data::Catalog;

Catalog::init()?; // optional: load now and see a malformed catalogue as an error
let catalog = Catalog::new();
for ticker in catalog.search("btc", 10) {
    println!("{} on {}", ticker.symbol(), ticker.market());
}
```

[`doc/architecture.md`](doc/architecture.md) describes the data model, how lookups resolve, how the
catalogue under `data/` is assembled from the providers' public symbol listings, and what to change
together when the schema moves.

## Building

```bash
cargo build
cargo test
```

The test suite loads the embedded catalogue and checks every invariant the loader enforces.

## Licence

This crate, including the catalogue data under `data/`, is licensed under the
[Mozilla Public License 2.0](LICENSE).
