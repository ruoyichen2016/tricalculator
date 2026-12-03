//! Detects the out-of-repo PCGen `.pcc`/`.lst` snapshot used by legacy PCGen
//! compatibility tests.
//!
//! All native rules, MinMax builds, extreme cases, and Web tests compile
//! directly from in-repo `data/books/` + `data/profiles/wotc_official.toml`
//! and run without any external snapshot. Only legacy `.pcc`/`.lst` importer
//! equivalence tests require `<workspace>/../raw/pcgen-master` and are marked
//! `#[cfg_attr(not(pcgen_testdata), ignore = "...")]`.
//!
//! `PCGEN_REQUIRE_DATA=1` forces the cfg on, so a full-data job fails loudly
//! when the external PCGen snapshot is missing instead of skipping.
use std::path::PathBuf;

fn main() {
    println!("cargo::rustc-check-cfg=cfg(pcgen_testdata)");
    println!("cargo:rerun-if-env-changed=PCGEN_REQUIRE_DATA");
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("manifest dir"));
    let base = manifest.join(
        "../../../raw/pcgen-master/data/35e/wizards_of_the_coast/rsrd/basics/_rsrd_basics.pcc",
    );
    println!("cargo:rerun-if-changed={}", base.display());
    if base.exists() || std::env::var_os("PCGEN_REQUIRE_DATA").is_some() {
        println!("cargo:rustc-cfg=pcgen_testdata");
    }
}
