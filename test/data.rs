// SPDX-FileCopyrightText: 2025-2026 Sigmastone OÜ
// SPDX-License-Identifier: MPL-2.0

//! Checks that the build script used to perform.
//!
//! Loading the catalog validates it — unknown enum variants, missing fields,
//! duplicate ids and dangling asset references are all `CatalogError`s. That
//! used to fail the build; now it fails here.

#[cfg(test)]
mod tests {
    use neurotrader_market_data::Catalog;

    /// The catalog shipped in `data/v3/` loads without error.
    #[test]
    fn test_embedded_catalog_loads() {
        Catalog::init().expect("the embedded catalog is malformed");
    }

    /// Loading happens once and is not observable from the outside: calling
    /// `init` again, or reaching a lookup first, gives the same answer.
    #[test]
    fn test_init_is_idempotent() {
        assert!(Catalog::init().is_ok());
        assert!(Catalog::init().is_ok());
        let first = Catalog::new().assets();
        assert!(std::ptr::eq(first, Catalog::new().assets()));
    }
}
