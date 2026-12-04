//! Consolidated integration test binary for `pcgen-import` `.pcc`/`.lst`/`.pcg`
//! loading, lowering, histogram coverage, and legacy dataset compatibility
//! (grouping 12 standalone test files to minimize test-binary link overhead and
//! share `pcgen_test_support::rsrd_pack()` across tests while preserving every
//! test verbatim; the larger RAW TOML rulebook suite stays in `toml_books`).

mod domain_parsing;
mod equipment_base_item;
mod equipment_metadata;
mod golden_pcg;
mod histograms;
mod import_smoke;
mod monster_class_formula;
mod pcc_graph;
mod pcg_gender;
mod portable_gladpack;
mod real_import;
mod rsrd_tables;
mod tag_split;
