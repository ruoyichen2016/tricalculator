//! Computes a deterministic 128-bit build fingerprint over all rule-schema and
//! compiler crates (`pcgen-core`, `pcgen-formula`, `pcgen-ir`, `pcgen-import`).
//!
//! Any edit to data structures, formula parsing, `.lst` lowering, or native rule
//! merging automatically invalidates persisted `.gladpack` binary snapshots,
//! eliminating both deserialization errors and silent stale-lowering bugs.

use std::fs;
use std::path::{Path, PathBuf};

fn collect_files(root: &Path, prefix: &str, out: &mut Vec<(String, PathBuf)>) {
    println!("cargo:rerun-if-changed={}", root.display());
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    let mut children: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    children.sort();
    for path in children {
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let rel = format!("{prefix}/{name}");
        if path.is_dir() {
            collect_files(&path, &rel, out);
        } else if name.ends_with(".rs") || name == "Cargo.toml" {
            println!("cargo:rerun-if-changed={}", path.display());
            out.push((rel, path));
        }
    }
}

fn fnv1a_update(mut hash: u64, bytes: &[u8], prime: u64) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(prime);
    }
    hash
}

fn main() {
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("manifest dir"));
    let watched_crates = [
        ("pcgen-core", manifest_dir.join("../pcgen-core")),
        ("pcgen-formula", manifest_dir.join("../pcgen-formula")),
        ("pcgen-ir", manifest_dir.join("../pcgen-ir")),
        ("pcgen-import", manifest_dir.clone()),
    ];

    let mut files = Vec::new();
    for (label, crate_dir) in &watched_crates {
        let cargo_toml = crate_dir.join("Cargo.toml");
        if cargo_toml.exists() {
            println!("cargo:rerun-if-changed={}", cargo_toml.display());
            files.push((format!("{label}/Cargo.toml"), cargo_toml));
        }
        let build_rs = crate_dir.join("build.rs");
        if build_rs.exists() {
            println!("cargo:rerun-if-changed={}", build_rs.display());
            files.push((format!("{label}/build.rs"), build_rs));
        }
        let src_dir = crate_dir.join("src");
        if src_dir.exists() {
            collect_files(&src_dir, &format!("{label}/src"), &mut files);
        }
    }
    let cargo_lock = manifest_dir.join("../../Cargo.lock");
    if cargo_lock.exists() {
        println!("cargo:rerun-if-changed={}", cargo_lock.display());
        files.push(("Cargo.lock".to_string(), cargo_lock));
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));

    let mut h1: u64 = 0xcbf2_9ce4_8422_2325;
    let mut h2: u64 = 0x8422_2325_cbf2_9ce4;
    const PRIME_1: u64 = 0x0000_0100_0000_01b3;
    const PRIME_2: u64 = 0x0000_0100_0000_01d9;

    let pkg_version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    h1 = fnv1a_update(h1, pkg_version.as_bytes(), PRIME_1);
    h2 = fnv1a_update(h2, pkg_version.as_bytes(), PRIME_2);

    for (rel, path) in files {
        h1 = fnv1a_update(h1, rel.as_bytes(), PRIME_1);
        h1 = fnv1a_update(h1, &[0xff], PRIME_1);
        h2 = fnv1a_update(h2, rel.as_bytes(), PRIME_2);
        h2 = fnv1a_update(h2, &[0xfe], PRIME_2);
        if let Ok(bytes) = fs::read(&path) {
            h1 = fnv1a_update(h1, &bytes, PRIME_1);
            h2 = fnv1a_update(h2, &bytes, PRIME_2);
        }
    }

    println!("cargo:rustc-env=GLADIUS_COMPILER_FINGERPRINT={h1:016x}{h2:016x}");
}
