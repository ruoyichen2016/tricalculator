use pcgen_import::{
    compile_toml_source, dependencies_current, load_or_compile_rule_source,
    precompile_portable_snapshot, sibling_portable_snapshot_path, CompiledRulePack,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

static DIR_SEQ: AtomicU64 = AtomicU64::new(1);

fn unique_temp_dir(label: &str) -> PathBuf {
    let seq = DIR_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "gladius-portable-gladpack-{label}-{}-{seq}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp test dir");
    dir
}

fn copy_dir_recursive(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).expect("create destination dir");
    for entry in fs::read_dir(src).expect("read source dir") {
        let entry = entry.expect("dir entry");
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());
        if src_path.is_dir() {
            copy_dir_recursive(&src_path, &dst_path);
        } else {
            fs::copy(&src_path, &dst_path).expect("copy file");
        }
    }
}

fn write_synthetic_profile_workspace(root: &Path, feat_name: &str) -> PathBuf {
    let profiles_dir = root.join("data/profiles");
    let book1_dir = root.join("data/books/alpha_core");
    fs::create_dir_all(&profiles_dir).expect("create profiles dir");
    fs::create_dir_all(&book1_dir).expect("create book1 dir");

    let profile_path = profiles_dir.join("campaign.toml");
    fs::write(
        &profile_path,
        r#"format = "gladius.profile"
id = "synthetic_campaign"
title = "Synthetic Portable Campaign"
ruleset = "dnd35"
legacy_policy = "supersede_to_variant"
include_tiers = ["wotc_core"]
books_dir = "../books"
"#,
    )
    .expect("write campaign.toml");

    fs::write(
        book1_dir.join("book.toml"),
        r#"format = "gladius.book"
id = "alpha_core"
title = "Alpha Core"
edition = "3.5e"
tier = "wotc_core"
publisher = "Test"
includes = ["feats.toml"]
"#,
    )
    .expect("write book.toml");

    fs::write(
        book1_dir.join("feats.toml"),
        format!(
            r#"format = "gladius.module"

[[feats]]
id = "{feat_name}"
name = "{feat_name}"
feat_types = ["General"]
summary = "Synthetic feat for portable gladpack verification."
"#
        ),
    )
    .expect("write feats.toml");

    profile_path
}

fn contains_subslice(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty() && haystack.windows(needle.len()).any(|w| w == needle)
}

fn has_feat(pack: &CompiledRulePack, name: &str) -> bool {
    pack.abilities.values().any(|a| a.name == name)
}

#[test]
fn portable_gladpack_has_no_host_paths_and_hits_after_relocation() {
    let host_a = unique_temp_dir("host-alpha-origin");
    let host_b = unique_temp_dir("host-beta-relocated");

    let profile_a = write_synthetic_profile_workspace(&host_a, "Alpha Strike");
    let gladpack_a = sibling_portable_snapshot_path(&profile_a).expect("sibling gladpack path");

    let compiled_a =
        precompile_portable_snapshot(&profile_a, &gladpack_a).expect("precompile portable");
    assert!(!compiled_a.cache_hit);
    assert!(has_feat(&compiled_a.pack, "Alpha Strike"));

    // Inspect raw GLADPK03 container (both header and decompressed payload) for host path leaks.
    let raw_bytes = fs::read(&gladpack_a).expect("read .gladpack");
    assert_eq!(&raw_bytes[0..8], b"GLADPK03");
    let header_len =
        u32::from_le_bytes([raw_bytes[8], raw_bytes[9], raw_bytes[10], raw_bytes[11]]) as usize;
    let header_slice = &raw_bytes[12..12 + header_len];
    let compressed_payload = &raw_bytes[12 + header_len..];
    let decompressed_payload =
        lz4_flex::decompress_size_prepended(compressed_payload).expect("decompress payload");

    let host_a_marker = host_a
        .file_name()
        .and_then(|n| n.to_str())
        .expect("host_a dir name");
    assert!(
        !contains_subslice(header_slice, host_a_marker.as_bytes()),
        "portable snapshot header must not contain build host directory name"
    );
    assert!(
        !contains_subslice(&decompressed_payload, host_a_marker.as_bytes()),
        "portable snapshot payload must not contain build host directory name"
    );

    // Relocate entire data tree (including sibling .gladpack) to a different temp directory
    // and remove the original host_a tree completely.
    copy_dir_recursive(&host_a.join("data"), &host_b.join("data"));
    fs::remove_dir_all(&host_a).expect("remove original host_a tree");

    let profile_b = host_b.join("data/profiles/campaign.toml");
    // Load with ZERO local cache dir: must hit the relocated sibling portable .gladpack.
    let loaded_b =
        load_or_compile_rule_source(&profile_b, None).expect("load relocated portable snapshot");
    assert!(
        loaded_b.cache_hit,
        "relocated sibling .gladpack must hit with no local cache dir"
    );
    assert!(has_feat(&loaded_b.pack, "Alpha Strike"));

    // Returned dependencies must be real local DepStamps pointing inside host_b so RuleStore
    // hot-reload checks keep working seamlessly.
    assert!(
        dependencies_current(&loaded_b.dependencies),
        "returned local DepStamps must be current on relocated host"
    );
    let canonical_b = fs::canonicalize(&host_b).expect("canonicalize host_b");
    let canonical_b_str = canonical_b.to_string_lossy().into_owned();
    assert!(
        loaded_b
            .dependencies
            .iter()
            .all(|dep| dep.path.starts_with(&canonical_b_str)),
        "all returned DepStamps must point inside relocated host_b"
    );

    // Compare against a fresh authoritative compile at the relocated path: must match 100%.
    let canonical_profile_b = fs::canonicalize(&profile_b).expect("canonicalize profile_b");
    let fresh_b = compile_toml_source(&canonical_profile_b).expect("fresh compile at host_b");
    assert_eq!(loaded_b.pack, fresh_b);

    let _ = fs::remove_dir_all(&host_b);
}

#[test]
fn portable_gladpack_invalidates_on_toml_edit_and_new_book() {
    let host_a = unique_temp_dir("inval-origin");
    let host_b = unique_temp_dir("inval-relocated");

    let profile_a = write_synthetic_profile_workspace(&host_a, "Alpha Strike");
    let gladpack_a = sibling_portable_snapshot_path(&profile_a).expect("sibling gladpack path");
    precompile_portable_snapshot(&profile_a, &gladpack_a).expect("precompile portable");

    copy_dir_recursive(&host_a.join("data"), &host_b.join("data"));
    let _ = fs::remove_dir_all(&host_a);

    let profile_b = host_b.join("data/profiles/campaign.toml");
    let warm = load_or_compile_rule_source(&profile_b, None).expect("warm hit");
    assert!(warm.cache_hit);

    // 1. Equal-length content edit in feats.toml: file size stays identical, but FNV-1a content
    //    hash changes so the portable .gladpack MUST invalidate and reflect the edit.
    let feats_path = host_b.join("data/books/alpha_core/feats.toml");
    let before_text = fs::read_to_string(&feats_path).expect("read feats.toml");
    let edited_text = before_text.replace("Alpha Strike", "Omega Strike");
    assert_eq!(
        before_text.len(),
        edited_text.len(),
        "test must exercise equal-length content edit"
    );
    fs::write(&feats_path, &edited_text).expect("write edited feats.toml");

    let after_edit =
        load_or_compile_rule_source(&profile_b, None).expect("recompile after TOML edit");
    assert!(
        !after_edit.cache_hit,
        "editing a TOML file must invalidate the portable .gladpack"
    );
    assert!(has_feat(&after_edit.pack, "Omega Strike"));
    assert!(!has_feat(&after_edit.pack, "Alpha Strike"));

    // 2. Re-precompile at host_b, verify portable hit, then add a brand-new book directory.
    let gladpack_b = sibling_portable_snapshot_path(&profile_b).expect("sibling gladpack path");
    precompile_portable_snapshot(&profile_b, &gladpack_b).expect("re-precompile after edit");
    let warm_again = load_or_compile_rule_source(&profile_b, None).expect("warm after recompile");
    assert!(warm_again.cache_hit);

    let book2_dir = host_b.join("data/books/beta_supplement");
    fs::create_dir_all(&book2_dir).expect("create book2 dir");
    fs::write(
        book2_dir.join("book.toml"),
        r#"format = "gladius.book"
id = "beta_supplement"
title = "Beta Supplement"
edition = "3.5e"
tier = "wotc_core"
publisher = "Test"

[[feats]]
id = "Beta Mastery"
name = "Beta Mastery"
feat_types = ["General"]
summary = "Added book feat."
"#,
    )
    .expect("write book2.toml");

    let after_new_book =
        load_or_compile_rule_source(&profile_b, None).expect("recompile after adding new book");
    assert!(
        !after_new_book.cache_hit,
        "adding a new book directory must invalidate the portable .gladpack"
    );
    assert!(has_feat(&after_new_book.pack, "Beta Mastery"));
    assert!(
        !dependencies_current(&warm_again.dependencies),
        "returned local DepStamps must also detect the newly added book for RuleStore hot-reload"
    );

    let _ = fs::remove_dir_all(&host_b);
}

#[test]
fn portable_gladpack_corrupt_falls_back_and_local_cache_seeds_from_portable() {
    let work = unique_temp_dir("corrupt-and-seed");
    let local_cache = work.join("local-cache");
    let profile = write_synthetic_profile_workspace(&work, "Seeded Strike");
    let gladpack = sibling_portable_snapshot_path(&profile).expect("sibling gladpack path");
    precompile_portable_snapshot(&profile, &gladpack).expect("precompile portable");

    // Load with local_cache enabled: hits sibling portable snapshot AND seeds local GLADPK02 cache.
    let seeded = load_or_compile_rule_source(&profile, Some(&local_cache))
        .expect("load via portable and seed local cache");
    assert!(seeded.cache_hit);

    // Corrupt sibling .gladpack: local GLADPK02 cache still hits first!
    let mut bytes = fs::read(&gladpack).expect("read .gladpack");
    let last = bytes.len() - 1;
    bytes[last] ^= 0xff;
    fs::write(&gladpack, &bytes).expect("write corrupt .gladpack");

    let local_hit = load_or_compile_rule_source(&profile, Some(&local_cache))
        .expect("local cache takes precedence over corrupt sibling");
    assert!(local_hit.cache_hit);

    // With no local cache dir, corrupt sibling .gladpack transparently falls back to compile.
    let fallback = load_or_compile_rule_source(&profile, None)
        .expect("corrupt sibling .gladpack must fall back cleanly");
    assert!(!fallback.cache_hit);
    assert!(has_feat(&fallback.pack, "Seeded Strike"));

    let _ = fs::remove_dir_all(&work);
}

#[test]
fn pcgen_validate_precompile_cli_flags_work_end_to_end() {
    let bin = env!("CARGO_BIN_EXE_pcgen-validate");

    // --help exits cleanly.
    let help = Command::new(bin)
        .arg("--help")
        .output()
        .expect("run pcgen-validate --help");
    assert!(
        help.status.success(),
        "pcgen-validate --help failed: {}",
        String::from_utf8_lossy(&help.stderr)
    );

    let staging = unique_temp_dir("cli-staging");
    let relocated = unique_temp_dir("cli-relocated");
    let profile = write_synthetic_profile_workspace(&staging, "Cli Precompile Feat");

    // 1. Test `--precompile <profile> --out <custom.gladpack>`.
    let custom_out = staging.join("custom/out.gladpack");
    let one = Command::new(bin)
        .args(["--precompile"])
        .arg(&profile)
        .arg("--out")
        .arg(&custom_out)
        .output()
        .expect("run pcgen-validate --precompile");
    assert!(
        one.status.success(),
        "pcgen-validate --precompile failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&one.stdout),
        String::from_utf8_lossy(&one.stderr)
    );
    assert!(custom_out.is_file(), "expected custom .gladpack output");

    // 2. Test `--precompile-dir <staging>` (auto-discovers <staging>/data/profiles/*.toml).
    let dir_run = Command::new(bin)
        .args(["--precompile-dir"])
        .arg(&staging)
        .output()
        .expect("run pcgen-validate --precompile-dir");
    assert!(
        dir_run.status.success(),
        "pcgen-validate --precompile-dir failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&dir_run.stdout),
        String::from_utf8_lossy(&dir_run.stderr)
    );
    let sibling = staging.join("data/profiles/campaign.gladpack");
    assert!(sibling.is_file(), "expected sibling .gladpack in staging");

    // 3. Relocate staging/data -> relocated/data, remove staging, confirm portable cache hit.
    copy_dir_recursive(&staging.join("data"), &relocated.join("data"));
    let _ = fs::remove_dir_all(&staging);

    let relocated_profile = relocated.join("data/profiles/campaign.toml");
    let hit = load_or_compile_rule_source(&relocated_profile, None)
        .expect("load CLI-precompiled portable snapshot");
    assert!(hit.cache_hit);
    assert!(has_feat(&hit.pack, "Cli Precompile Feat"));

    // 4. Backward-compatible single-target validation against relocated profile succeeds.
    let validate = Command::new(bin)
        .arg(&relocated_profile)
        .output()
        .expect("run pcgen-validate <profile>");
    assert!(
        validate.status.success(),
        "single-target pcgen-validate failed: {}",
        String::from_utf8_lossy(&validate.stderr)
    );

    let _ = fs::remove_dir_all(&relocated);
}
