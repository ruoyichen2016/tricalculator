//! Detects the out-of-repo PCGen data snapshot used by data-dependent tests.
//!
//! `data/rules/rainbow-warweaver.rules.json` compiles on top of the RSRD basics
//! campaign at `<workspace>/../raw/pcgen-master`.  That snapshot is not in the
//! repository (CI runners do not have it), so tests that need it are marked
//! `#[cfg_attr(not(pcgen_testdata), ignore = "...")]`: they show up as
//! *ignored* rather than failing or silently passing.
//!
//! `PCGEN_REQUIRE_DATA=1` forces the cfg on, so a data job fails loudly when
//! the snapshot is missing instead of skipping.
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
