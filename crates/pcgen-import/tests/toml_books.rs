use pcgen_core::{LegacyPolicy, RewriteStage, SourceTier};
use pcgen_import::load_or_compile_rule_source;
use std::path::{Path, PathBuf};

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn temp_cache_dir(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "gladius-toml-books-test-{label}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn wotc_official_profile_prioritizes_official_tiers_migrates_30e_and_preserves_variants() {
    let profile = workspace_root().join("data/profiles/wotc_official.toml");
    let cache = temp_cache_dir("official");

    let cold = load_or_compile_rule_source(&profile, Some(&cache)).expect("compile wotc_official");
    assert!(!cold.cache_hit);
    let warm = load_or_compile_rule_source(&profile, Some(&cache)).expect("warm wotc_official");
    assert!(warm.cache_hit);
    assert_eq!(cold.pack, warm.pack);

    let pack = &cold.pack;
    assert_eq!(pack.header.legacy_policy, LegacyPolicy::SupersedeToVariant);
    assert_eq!(
        pack.books.len(),
        117,
        "all 117 Bahamut manifests must be catalogued"
    );
    assert!(pack.books.iter().any(|b| b.id == "phb" && b.stage == RewriteStage::Rewritten));

    // Third-party OGL & homebrew classes must be excluded from WotC Official profile.
    assert!(
        !pack.classes.contains_key("Psychic"),
        "Green Ronin 3rd-party Psychic must be isolated out of WotC Official profile"
    );

    // Core 3.5e, DMG prestige, and Tome of Battle classes must be loaded cleanly.
    for expected in [
        "Barbarian",
        "Bard",
        "Cleric",
        "Druid",
        "Fighter",
        "Monk",
        "Paladin",
        "Ranger",
        "Rogue",
        "Sorcerer",
        "Wizard",
        "Archmage",
        "Arcane Trickster",
        "Eldritch Knight",
        "Loremaster",
        "Mystic Theurge",
        "Thaumaturgist",
        "Swordsage",
        "Warblade",
        "Ruby Knight Vindicator",
        "Ranger (3.0e)",
    ] {
        assert!(
            pack.classes.contains_key(expected),
            "expected class {expected} in wotc_official profile"
        );
    }

    // Tome of Battle maneuvers stay in `pack.maneuvers`, never polluting `pack.spells`!
    assert!(pack.maneuvers.contains_key("White Raven Tactics"));
    assert!(!pack.spells.contains_key("White Raven Tactics"));

    // Retired 3.0e skills do NOT pollute `pack.skills`, and 3.0e Ranger's class_skills
    // are migrated to 3.5e `Survival` with `Animal Empathy` retired.
    assert!(pack.skills.contains_key("Survival"));
    assert!(pack.skills.contains_key("Sleight of Hand"));
    assert!(!pack.skills.contains_key("Wilderness Lore"));
    assert!(!pack.skills.contains_key("Pick Pocket"));
    assert!(!pack.skills.contains_key("Scry"));

    let ranger_30e = pack.classes.get("Ranger (3.0e)").unwrap();
    assert_eq!(ranger_30e.hit_die, "d10");
    assert_eq!(ranger_30e.serves_as.as_deref(), Some("Ranger"));
    assert!(ranger_30e.class_skills.iter().any(|s| s == "Survival"));
    assert!(!ranger_30e.class_skills.iter().any(|s| s == "Wilderness Lore"));
    assert!(!ranger_30e.class_skills.iter().any(|s| s == "Animal Empathy"));

    // Anchor-based UA variants & 3.0e edition variants are attached to their canonical classes.
    assert!(pack
        .variants
        .values()
        .any(|v| v.name == "Cloistered Cleric" && v.applies_to.as_deref() == Some("Cleric")));
    assert!(pack
        .variants
        .values()
        .any(|v| v.applies_to.as_deref() == Some("Ranger") && v.name.contains("3.0e")));
    assert!(pack.spells.contains_key("Haste"));
    assert!(pack.spells.contains_key("Haste (3.0e)"));
    assert!(!pack.edition_variants.is_empty());

    let _ = std::fs::remove_dir_all(&cache);
}

#[test]
fn strict_canonical_and_inclusive_profiles_enforce_edition_and_third_party_boundaries() {
    let strict_path = workspace_root().join("data/profiles/wotc_canonical_35e.toml");
    let inclusive_path = workspace_root().join("data/profiles/bahamut_inclusive.toml");

    let strict = load_or_compile_rule_source(&strict_path, None).expect("compile strict").pack;
    assert!(strict.classes.contains_key("Ranger"));
    assert!(
        !strict.classes.contains_key("Ranger (3.0e)"),
        "strict canonical 3.5e must hide superseded 3.0e printings"
    );
    assert!(!strict.spells.contains_key("Haste (3.0e)"));
    assert!(!strict.classes.contains_key("Psychic"));

    let inclusive = load_or_compile_rule_source(&inclusive_path, None)
        .expect("compile inclusive")
        .pack;
    assert!(
        inclusive.classes.contains_key("Psychic"),
        "inclusive profile must opt in Green Ronin 3rd-party Psychic"
    );
    assert!(inclusive.books.iter().any(|b| {
        b.id == "the_psychics_handbook"
            && b.tier == SourceTier::ThirdParty
            && b.active_in_profile
    }));
}
