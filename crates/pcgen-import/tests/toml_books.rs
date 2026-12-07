use pcgen_core::{EffectAction, LegacyPolicy, Predicate, RewriteStage, SourceTier};
use pcgen_import::books::{
    validate_book_integrity, validate_catalog_parity, BookManifestFile, CatalogBookEntry,
};
use pcgen_import::{compile_toml_source, load_or_compile_rule_source};
use pcgen_test_support::{
    bahamut_pack, canonical_35e_profile_path, official_pack, official_profile_path, workspace_root,
};
use std::path::PathBuf;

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
    let profile = official_profile_path();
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
        127,
        "all 127 Bahamut + WotC/Dragon + PF1 CRB/Advanced manifests must be catalogued"
    );
    for complete_id in [
        "phb",
        "dmg",
        "mm",
        "spell_compendium",
        "magic_item_compendium",
        "complete_adventurer",
        "complete_arcane",
        "complete_champion",
        "complete_divine",
        "complete_mage",
        "complete_psionic",
        "complete_scoundrel",
        "complete_warrior",
        "players_handbook_2",
        "tome_of_battle",
        "unearthed_arcana",
        "expanded_psionics_handbook",
        "magic_of_incarnum",
        "tome_of_magic",
        "dragon_magic",
        "heroes_of_horror",
        "book_of_exalted_deeds",
        "dungeonscape",
        "races_of_stone",
        "races_of_destiny",
        "races_of_the_wild",
        "races_of_the_dragon",
        "frostburn",
        "sandstorm",
        "stormwrack",
        "cityscape",
        "drow_of_the_underdark",
        "libris_mortis",
        "lords_of_madness",
        "draconomicon",
        "fiendish_codex_ii",
        "miniatures",
        "weapons_of_legacy",
        "dungeon_masters_guide_2",
        "epic_level_handbook",
        "fiend_folio",
        "monster_manual_2",
        "monster_manual_3",
        "monster_manual_4",
        "eberron_campaign_setting",
        "races_of_eberron",
        "secrets_of_sarlona",
        "oriental_adventures",
        "dragonlance",
        "ghostwalk",
        "towers_of_high_sorcery",
        "frcs",
        "players_guide_to_faerun",
        "races_of_faerun",
        "unapproachable_east",
        "underdark",
        "shining_south",
        "lost_empires_of_faerun",
        "champions_of_ruin",
        "champions_of_valor",
        "city_of_splendors_waterdeep",
        "we_city_of_wyrmshadows",
        "fey_feature",
        "spellbook_archive",
        "the_minds_eye",
        "dragon_compendium_1",
        "dm311",
        "dm313",
        "dm336",
        "dm358",
        "phb_30e",
        "dmg_30e",
        "mm_30e",
        "book_of_vile_darkness",
        "savage_species",
        "sword_fist",
        "manual_of_the_planes_30e",
        "arms_and_equipment",
        "deites_and_demigods",
        "faiths_and_pantheons",
        "magic_of_faerun",
        "monsters_of_faerun",
        "city_of_the_spider_queen",
        "into_the_dragons_lair",
        "pool_of_radiance",
    ] {
        assert!(
            pack.books.iter().any(|b| {
                b.id == complete_id
                    && b.stage == RewriteStage::Rewritten
                    && b.authored_entities > 0
            }),
            "expected Core/Compendium book {complete_id} to be RewriteStage::Rewritten with authored entities"
        );
    }
    assert_eq!(
        pack.entity_books
            .get("equipment:Mithral Breastplate")
            .map(String::as_str),
        Some("dmg"),
        "Mithral Breastplate provenance must belong to dmg, not phb"
    );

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
    assert!(!ranger_30e
        .class_skills
        .iter()
        .any(|s| s == "Wilderness Lore"));
    assert!(!ranger_30e
        .class_skills
        .iter()
        .any(|s| s == "Animal Empathy"));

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
    let official = official_pack();
    let strict_path = canonical_35e_profile_path();
    let strict = load_or_compile_rule_source(&strict_path, None)
        .expect("compile strict")
        .pack;
    assert!(strict.classes.contains_key("Ranger"));
    assert!(
        !strict.classes.contains_key("Ranger (3.0e)"),
        "strict canonical 3.5e must hide superseded 3.0e printings"
    );
    assert!(!strict.spells.contains_key("Haste (3.0e)"));
    assert!(!strict.classes.contains_key("Psychic"));

    let inclusive = bahamut_pack();
    assert!(
        inclusive.classes.contains_key("Psychic"),
        "inclusive profile must opt in Green Ronin 3rd-party Psychic"
    );

    let rewritten_count = inclusive
        .books
        .iter()
        .filter(|b| b.stage == RewriteStage::Rewritten && b.authored_entities > 0)
        .count();
    assert_eq!(
        rewritten_count, 115,
        "all 115 distinct sourcebooks across all 8 SourceTiers (113 3.x + pf1_crb + pf1_advanced) must be RewriteStage::Rewritten"
    );

    for pf1_id in ["pf1_crb", "pf1_advanced"] {
        assert!(
            official
                .books
                .iter()
                .any(|b| b.id == pf1_id && !b.active_in_profile),
            "{pf1_id} must stay isolated (inactive) in wotc_official"
        );
        assert!(
            strict
                .books
                .iter()
                .any(|b| b.id == pf1_id && !b.active_in_profile),
            "{pf1_id} must stay isolated (inactive) in wotc_canonical_35e"
        );
    }
    assert!(
        official
            .entity_books
            .values()
            .all(|book_id| book_id != "pf1_crb" && book_id != "pf1_advanced"),
        "zero entities from pf1_crb or pf1_advanced may leak into wotc_official"
    );
    assert!(
        strict
            .entity_books
            .values()
            .all(|book_id| book_id != "pf1_crb" && book_id != "pf1_advanced"),
        "zero entities from pf1_crb or pf1_advanced may leak into wotc_canonical_35e"
    );
    for pf1_exclusive_class in [
        "Arcanist",
        "Magus",
        "Skald",
        "Alchemist",
        "Oracle",
        "Hunter",
        "Bloodrager",
        "Brawler",
        "Summoner",
    ] {
        assert!(
            !official.classes.contains_key(pf1_exclusive_class),
            "PF1 class {pf1_exclusive_class} must not leak into wotc_official"
        );
        assert!(
            !strict.classes.contains_key(pf1_exclusive_class),
            "PF1 class {pf1_exclusive_class} must not leak into wotc_canonical_35e"
        );
    }

    for opt_in_id in [
        "raveonloft_players_handbook",
        "the_psychics_handbook",
        "advanced_players_manual",
        "complete_book_of_eldritch_might",
        "book_of_days",
        "the_book_of_fiends",
        "armies_of_the_abyss_30e",
        "chaositech",
        "return_to_the_temple_of_elemental_evil",
        "more_mighty_than_steel",
        "fantasy_firearms",
        "big_eyes_small_mouth",
        "book_of_erotic_fantasy",
        "world_of_warcraft",
        "lightbringer_cleric",
        "andy_collins",
        "dln",
        "homebrew_requests",
        "krull",
        "rich_burlew_homebrew",
    ] {
        assert!(
            inclusive.books.iter().any(|b| {
                b.id == opt_in_id
                    && b.stage == RewriteStage::Rewritten
                    && b.authored_entities > 0
                    && b.active_in_profile
            }),
            "expected Licensed/OGL/Homebrew book {opt_in_id} to be rewritten and active in bahamut_inclusive"
        );
        assert!(
            official
                .books
                .iter()
                .any(|b| b.id == opt_in_id && !b.active_in_profile),
            "expected {opt_in_id} to be isolated (inactive) in wotc_official"
        );
        assert!(
            strict
                .books
                .iter()
                .any(|b| b.id == opt_in_id && !b.active_in_profile),
            "expected {opt_in_id} to be isolated (inactive) in wotc_canonical_35e"
        );
    }
}

#[test]
fn m0_variant_overrides_race_playability_and_30e_migrations() {
    let official = official_pack();

    let cloistered = official
        .variants
        .get("ua:variant:cloistered_cleric")
        .expect("Cloistered Cleric variant");
    assert_eq!(cloistered.override_hit_die, Some(6));
    assert_eq!(
        cloistered.override_attack,
        Some(pcgen_core::AttackProgression::Half)
    );
    assert_eq!(cloistered.override_skill_points, Some(6));
    assert_eq!(cloistered.kind.as_deref(), Some("class_variant"));
    assert!(!cloistered.summary.is_empty());

    let thug = official
        .variants
        .get("ua:variant:thug")
        .expect("Thug variant");
    assert_eq!(thug.override_skill_points, Some(4));
    assert_eq!(thug.override_hit_die, None);

    // Synthetic profile testing 3.0e -> 3.5e predicate/effect/DR migration, race name & playability.
    let dir = temp_cache_dir("m0-migrations");
    let books_dir = dir.join("books");
    std::fs::create_dir_all(books_dir.join("core_35")).unwrap();
    std::fs::create_dir_all(books_dir.join("legacy_30")).unwrap();

    std::fs::copy(
        workspace_root().join("data/conversions/edition_30_to_35.toml"),
        dir.join("conversion.toml"),
    )
    .unwrap();

    std::fs::write(
        dir.join("profile.toml"),
        r#"
format = "gladius.profile"
id = "test_m0_migration"
title = "Test M0 Migration"
legacy_policy = "supersede_to_variant"
include_tiers = ["wotc_core", "wotc_legacy"]
conversion = "conversion.toml"
books_dir = "books"
"#,
    )
    .unwrap();

    std::fs::write(
        books_dir.join("core_35/book.toml"),
        r#"
format = "gladius.book"
id = "core_35"
title = "Core 3.5e"
publisher = "Wizards of the Coast"
edition = "3.5e"
tier = "wotc_core"

[[races]]
id = "TestElf"
name = "Test Elf"
size = "M"
speed_feet = 30
creature_type = "Humanoid"
playable = true
level_adjustment = 0
supersedes = ["legacy_30:race:TestElf"]

[[races]]
id = "AdultRedDragon"
name = "Adult Red Dragon"
size = "H"
speed_feet = 40
creature_type = "Dragon"
playability = "non_playable"
racial_hd = 22
racial_hit_die = 12
"#,
    )
    .unwrap();

    std::fs::write(
        books_dir.join("legacy_30/book.toml"),
        r#"
format = "gladius.book"
id = "legacy_30"
title = "Legacy 3.0e"
publisher = "Wizards of the Coast"
edition = "3.0e"
tier = "wotc_legacy"

[[races]]
id = "TestElf"
name = "Test Elf"
size = "M"
speed_feet = 30
creature_type = "Humanoid"

[[feats]]
id = "TrackBeast"
name = "Track Beast"
requirements = [
  { skill_ranks = { specs = [{ name = "Wilderness Lore", min_ranks = 4 }], min_count = 1 } },
  { skill_ranks = { specs = [{ name = "Animal Empathy", min_ranks = 2 }], min_count = 1 } },
  { skill_ranks = { specs = [{ name = "Scry", min_ranks = 2 }], min_count = 1 } },
  { skill_total = { specs = [{ name = "Pick Pocket" }], total = 5 } },
  { skill_total = { specs = [{ name = "Animal Empathy" }], total = 4 } },
  { skill_total = { specs = [{ name = "Animal Empathy" }, { name = "Handle Animal" }], total = 6 } },
  { class_skill = { specs = [{ name = "Read Lips" }], min_count = 1 } },
  { class_skill = { specs = [{ name = "Animal Empathy" }, { name = "Climb" }], min_count = 2 } },
  { damage_reduction = { specs = [{ kind = "+1", min = 5 }], min_count = 1 } },
]
effects = [
  { phase = "feat", action = { action = "modify", modifier = { target = "SKILL.Wilderness Lore", operation = "add", value = { numerator = 2, denominator = 1 }, bonus_type = "Competence", source = { source = "Legacy", reason = "test" } } }, source = { source = "Legacy", reason = "test" } },
  { phase = "feat", action = { action = "modify", modifier = { target = "SKILL.Scry", operation = "add", value = { numerator = 2, denominator = 1 }, bonus_type = "Competence", source = { source = "Legacy", reason = "test" } } }, source = { source = "Legacy", reason = "test" } },
  { phase = "feat", action = { action = "choose", spec = "SKILL|Wilderness Lore|Intuit Direction" }, source = { source = "Legacy", reason = "test" } },
]

[[feats]]
id = "DupSkillRanksFeat"
name = "Dup Skill Ranks Feat"
requirements = [
  { skill_ranks = { specs = [{ name = "Wilderness Lore", min_ranks = 4 }, { name = "Intuit Direction", min_ranks = 4 }, { name = "Climb", min_ranks = 4 }], min_count = 2 } },
  { skill_ranks = { specs = [{ name = "Wilderness Lore", min_ranks = 2 }, { name = "Intuit Direction", min_ranks = 5 }], min_count = 2 } },
]

[[templates]]
id = "LegacyFiend"
name = "Legacy Fiend"
kind = "inherited"
type_override = "Outsider"
damage_reduction = ["10/+1", "15/+5"]
effects = []

[[classes]]
id = "LegacyScout"
name = "Legacy Scout"
hit_die = 8
max_level = 10
attack = "three_quarter"
fortitude = "good"
reflex = "good"
will = "poor"
skill_points = 6
class_skills = ["Wilderness Lore", "Pick Pocket", "Scry"]
[classes.magic]
choices = [{ key = "focus", label = "Focus", at_level = 1, options = [{ value = "Social", alignments = [], class_skills = ["Innuendo"] }] }]
"#,
    )
    .unwrap();

    let pack = compile_toml_source(&dir.join("profile.toml")).expect("compile migration profile");
    let legacy_elf = pack
        .races
        .get("TestElf (3.0e)")
        .expect("superseded TestElf");
    assert_eq!(legacy_elf.name, "Test Elf (3.0e)");
    assert_eq!(
        legacy_elf.playability,
        pcgen_core::RacePlayability::Playable
    );
    assert_eq!(legacy_elf.level_adjustment, Some(0));

    let dragon = pack.races.get("AdultRedDragon").expect("dragon race");
    assert_eq!(dragon.playability, pcgen_core::RacePlayability::NonPlayable);
    assert_eq!(dragon.level_adjustment, None);
    assert_eq!(dragon.racial_hd, 22);
    assert_eq!(dragon.racial_hit_die, Some(12));

    let feat = pack
        .entities
        .iter()
        .find(|e| e.name == "Track Beast")
        .expect("Track Beast entity");
    let req_debug = format!("{:?}", feat.requirements);
    assert!(
        req_debug.contains("Survival"),
        "Wilderness Lore -> Survival: {req_debug}"
    );
    assert!(
        req_debug.contains("Wild Empathy"),
        "Animal Empathy -> Wild Empathy: {req_debug}"
    );
    assert!(
        !req_debug.contains("Scry"),
        "Scry should be retired: {req_debug}"
    );
    assert!(
        req_debug.contains("Sleight of Hand"),
        "Pick Pocket -> Sleight of Hand: {req_debug}"
    );
    assert!(req_debug.contains("Spot"), "Read Lips -> Spot: {req_debug}");
    assert!(req_debug.contains("magic"), "+1 DR -> magic: {req_debug}");

    assert_eq!(feat.effects.len(), 2, "SKILL.Scry effect should be dropped");
    let eff_debug = format!("{:?}", feat.effects[0]);
    assert!(eff_debug.contains("SKILL.Survival"));
    assert!(
        matches!(
            &feat.effects[1].action,
            EffectAction::Choose { spec } if spec == "SKILL|Survival"
        ),
        "Choose SKILL|Wilderness Lore|Intuit Direction must deduplicate to SKILL|Survival, got {:?}",
        feat.effects[1].action
    );
    assert!(
        feat.requirements.iter().any(|p| matches!(
            p,
            Predicate::SpecialAbility { prefixes, min_count: 1 } if prefixes == &vec!["Wild Empathy".to_string()]
        )),
        "sole SkillTotal(Animal Empathy) must convert to Wild Empathy: {:?}",
        feat.requirements
    );
    assert!(
        feat.requirements.iter().any(|p| matches!(
            p,
            Predicate::Any(items)
                if items.iter().any(|i| matches!(i, Predicate::SkillTotal { specs, total: 6 } if specs.len() == 1 && specs[0].name == "Handle Animal"))
                && items.iter().any(|i| matches!(i, Predicate::SpecialAbility { prefixes, .. } if prefixes == &vec!["Wild Empathy".to_string()]))
        )),
        "combined SkillTotal(Animal Empathy, Handle Animal) must preserve Handle Animal or Wild Empathy: {:?}",
        feat.requirements
    );
    assert!(
        feat.requirements.iter().any(|p| matches!(
            p,
            Predicate::AtLeast { n: 2, items }
                if items.iter().any(|i| matches!(i, Predicate::ClassSkill { specs, min_count: 1 } if specs.len() == 1 && specs[0].name == "Climb"))
                && items.iter().any(|i| matches!(i, Predicate::SpecialAbility { prefixes, .. } if prefixes == &vec!["Wild Empathy".to_string()]))
        )),
        "ClassSkill([Animal Empathy, Climb], min_count: 2) must preserve min_count=2 via AtLeast: {:?}",
        feat.requirements
    );

    let dup_feat = pack
        .entities
        .iter()
        .find(|e| e.name == "Dup Skill Ranks Feat")
        .expect("Dup Skill Ranks Feat entity");
    assert_eq!(dup_feat.requirements.len(), 2);
    assert!(
        matches!(
            &dup_feat.requirements[0],
            Predicate::SkillRanks { specs, min_count: 2 }
                if specs.len() == 2
                    && specs[0].name == "Survival" && specs[0].min_ranks == 4
                    && specs[1].name == "Climb" && specs[1].min_ranks == 4
        ),
        "SkillRanks([Wilderness Lore:4, Intuit Direction:4, Climb:4], min_count:2) must deduplicate to [Survival:4, Climb:4] with min_count=2, got {:?}",
        dup_feat.requirements[0]
    );
    assert!(
        matches!(
            &dup_feat.requirements[1],
            Predicate::SkillRanks { specs, min_count: 1 }
                if specs.len() == 1 && specs[0].name == "Survival" && specs[0].min_ranks == 5
        ),
        "SkillRanks([Wilderness Lore:2, Intuit Direction:5], min_count:2) must deduplicate to [Survival:5] taking max(min_ranks)=5 and clamping min_count=1, got {:?}",
        dup_feat.requirements[1]
    );

    let tmpl = pack
        .templates
        .get("LegacyFiend")
        .expect("LegacyFiend template");
    assert_eq!(tmpl.traits.damage_reduction[0].value, "10/magic");
    assert_eq!(tmpl.traits.damage_reduction[1].value, "15/epic");

    let cls_entity = pack
        .entities
        .iter()
        .find(|e| e.name == "Legacy Scout")
        .expect("Legacy Scout entity");
    let choice_skills =
        &cls_entity.metadata.class_magic.as_ref().unwrap().choices[0].options[0].class_skills;
    assert_eq!(choice_skills, &vec!["Bluff".to_string()]);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn m0_r3_toml_subsystems_and_spell_list_extensions() {
    let dir = temp_cache_dir("m0-r3-subsystems");
    let books_dir = dir.join("books");
    let cache_dir = dir.join("cache");
    std::fs::create_dir_all(books_dir.join("alpha_ext")).unwrap();
    std::fs::create_dir_all(books_dir.join("beta_core")).unwrap();
    std::fs::create_dir_all(&cache_dir).unwrap();

    std::fs::write(
        dir.join("profile.toml"),
        r#"
format = "gladius.profile"
id = "test_r3"
title = "Test R3"
include_tiers = ["wotc_core", "wotc_supplement"]
books_dir = "books"
"#,
    )
    .unwrap();

    // Intentionally name the extending book alphabetically BEFORE beta_core to test second-pass!
    std::fs::write(
        books_dir.join("alpha_ext/book.toml"),
        r#"
format = "gladius.book"
id = "alpha_ext"
title = "Alpha Supplement"
publisher = "Wizards of the Coast"
edition = "3.5e"
tier = "wotc_supplement"

[[spell_list_extensions]]
spell = "Shield"
class_levels = { Beguiler = 1 }
domains = ["Force"]
page = 12

[[spell_list_extensions]]
spell = "Missing Spell In Partial Profile"
class_levels = { Wizard = 3 }
page = 99

[[templates]]
id = "Celestial"
name = "Celestial"
kind = "inherited"
level_adjustment = 2
type_override = "Magical Beast"
subtypes = ["Extraplanar"]
ability_adjustments = { INT = 2 }
vision = ["Darkvision (60 ft.)"]
damage_reduction = ["5/magic"]

[[equipment_modifiers]]
id = "MithralArmor"
name = "Mithral"
max_dex_bonus_delta = 2
armor_check_penalty_delta = 3
arcane_failure_delta = -10
summary = "Lightens armor by one category."

[[companion_mods]]
id = "Psicrystal_1"
companion_type = "Psicrystal"
master_variable = "PsicrystalLVL"
master_level = 1
abilities = ["Alertness", "Improved Evasion"]
races = ["Nimble"]
bonuses = [{ target = "COMBAT.AC", formula = "2" }]

[[powers]]
id = "Mind Thrust"
name = "Mind Thrust"
discipline = "Telepathy"
classes = { Psion = 1, Wilder = 1 }
power_points = 1
summary = "1d10 damage, Will negates."

[[soulmelds]]
id = "Crystal Helm"
name = "Crystal Helm"
classes = ["Incarnate"]
chakras = ["Crown"]
essentia_effect = "+1 deflection bonus to AC per essentia."

[[invocations]]
id = "Beguiling Influence"
name = "Beguiling Influence"
classes = ["Warlock"]
grade = "least"
equivalent_level = 2

[[vestiges]]
id = "Aym"
name = "Aym, Queen Avarice"
level = 1
binding_dc = 15
granted_abilities = ["Dwarven Step", "Halo of Fire"]

[[mysteries]]
id = "Umbral Touch"
name = "Umbral Touch"
path = "Touch of Twilight"
grade = "apprentice"
level = 3
classes = ["Shadowcaster"]

[[utterances]]
id = "Universal Aptitude"
name = "Universal Aptitude"
lexicon = "evolving_mind"
level = 1
classes = ["Truenamer"]
normal_effect = "+5 competence bonus on skill checks."

[[classes]]
id = "Psion"
name = "Psion"
hit_die = 4
max_level = 20
attack = "half"
fortitude = "poor"
reflex = "poor"
will = "good"
skill_points = 2
[classes.magic.psionic]
ability = "INT"
power_points_by_level = { "1" = 2, "2" = 6 }
max_power_level_by_level = { "1" = 1, "2" = 1 }
repertoire_mode = "discipline"
"#,
    )
    .unwrap();

    std::fs::write(
        books_dir.join("beta_core/book.toml"),
        r#"
format = "gladius.book"
id = "beta_core"
title = "Beta Core"
publisher = "Wizards of the Coast"
edition = "3.5e"
tier = "wotc_core"

[[spells]]
id = "Shield"
name = "Shield"
school = "Abjuration"
descriptors = ["Force"]
class_levels = { Wizard = 1, Sorcerer = 1 }
"#,
    )
    .unwrap();

    let cold = load_or_compile_rule_source(&dir.join("profile.toml"), Some(&cache_dir))
        .expect("compile r3 profile");
    assert!(!cold.cache_hit);
    let warm = load_or_compile_rule_source(&dir.join("profile.toml"), Some(&cache_dir))
        .expect("warm cache r3 profile");
    assert!(warm.cache_hit);
    assert_eq!(cold.pack, warm.pack);

    let pack = &cold.pack;
    let shield = pack.spells.get("Shield").expect("Shield spell");
    assert_eq!(shield.class_levels.get("Beguiler"), Some(&1));
    assert!(shield.domains.iter().any(|d| d == "Force"));
    assert!(pack.templates.contains_key("Celestial"));
    assert!(pack.equipment_modifiers.contains_key("MithralArmor"));
    assert!(pack.companion_mods.contains_key("Psicrystal_1"));
    assert!(pack.powers.contains_key("Mind Thrust"));
    assert!(pack.soulmelds.contains_key("Crystal Helm"));
    assert!(pack.invocations.contains_key("Beguiling Influence"));
    assert!(pack.vestiges.contains_key("Aym"));
    assert!(pack.mysteries.contains_key("Umbral Touch"));
    assert!(pack.utterances.contains_key("Universal Aptitude"));

    let alpha_summary = pack.books.iter().find(|b| b.id == "alpha_ext").unwrap();
    assert_eq!(alpha_summary.authored_entities, 11);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn m0_lst_trap_guards_reject_all_seven_categories() {
    let base_manifest = r#"
format = "gladius.book"
id = "trap_test"
title = "Trap Test"
publisher = "Wizards of the Coast"
edition = "3.5e"
tier = "wotc_core"
"#;

    let parse_and_validate = |extra: &str, path: &str| -> Result<(), String> {
        let raw = format!("{base_manifest}\n{extra}");
        let book: BookManifestFile = toml::from_str(&raw).map_err(|e| e.to_string())?;
        validate_book_integrity(&book, &[PathBuf::from(path)]).map_err(|e| e.to_string())
    };

    // 1. SOURCELONG / A Dummy Entry
    assert!(parse_and_validate(
        r#"[[spells]]
id = "SOURCELONG:Foo"
name = "SOURCELONG:Foo"
school = "Evocation""#,
        "trap_test/book.toml"
    )
    .is_err());
    assert!(parse_and_validate(
        r#"[[feats]]
id = "A Dummy Entry"
name = "A Dummy Entry""#,
        "trap_test/book.toml"
    )
    .is_err());

    // 2. [NAME] placeholder
    assert!(parse_and_validate(
        r#"[[feats]]
id = "Weapon Focus ([NAME])"
name = "Weapon Focus ([NAME])""#,
        "trap_test/book.toml"
    )
    .is_err());

    // 3. Monster HD pseudo-classes in base/npc/prestige
    assert!(parse_and_validate(
        r#"[[classes]]
id = "Dragon"
name = "Dragon"
kind = "base"
hit_die = 12
max_level = 20
attack = "full"
fortitude = "good"
reflex = "good"
will = "good"
skill_points = 6"#,
        "trap_test/book.toml"
    )
    .is_err());

    // 4. Hidden VISIBLE:NO spell-list carriers
    for carrier in ["Precocious Spells", "Ex-Cleric", "Ardent Mantle", "<none>"] {
        let extra = format!(
            r#"[[classes]]
id = "{carrier}"
name = "{carrier}"
kind = "base"
hit_die = 4
max_level = 10
attack = "half"
fortitude = "poor"
reflex = "poor"
will = "good"
skill_points = 2"#
        );
        assert!(
            parse_and_validate(&extra, "trap_test/book.toml").is_err(),
            "expected carrier {carrier} to be rejected"
        );
    }

    // 5. Non-Vancian subsystems in [[spells]]
    assert!(parse_and_validate(
        r#"[[spells]]
id = "Mind Thrust"
name = "Mind Thrust"
school = "Telepathy"
is_psionic = true"#,
        "trap_test/book.toml"
    )
    .is_err());
    assert!(parse_and_validate(
        r#"[[spells]]
id = "Iron Heart Surge"
name = "Iron Heart Surge"
school = "Iron Heart"
class_levels = { Warblade = 3 }"#,
        "trap_test/book.toml"
    )
    .is_err());

    // 6. Race playability & LA traps
    assert!(parse_and_validate(
        r#"[[races]]
id = "Ogre"
name = "Ogre"
playable = false
level_adjustment = 0"#,
        "trap_test/book.toml"
    )
    .is_err());
    assert!(parse_and_validate(
        r#"[[races]]
id = "BadMonster"
name = "BadMonster"
playable = true
level_adjustment = 0
summary = "LA: — monster""#,
        "trap_test/book.toml"
    )
    .is_err());
    for marker in ["LA: -", "LA:-", "LA:—", "Non-Playable", "nonplayable"] {
        assert!(
            parse_and_validate(
                &format!(
                    r#"[[races]]
id = "BadRaceMarker"
name = "BadRaceMarker"
playable = true
level_adjustment = 0
summary = "{marker} race""#
                ),
                "trap_test/book.toml"
            )
            .is_err(),
            "expected race marker {marker} with playable=true LA=0 to be rejected"
        );
        assert!(
            parse_and_validate(
                &format!(
                    r#"[[races]]
id = "BadRaceOmittedLa"
name = "BadRaceOmittedLa"
playable = true
summary = "{marker} race""#
                ),
                "trap_test/book.toml"
            )
            .is_err(),
            "expected race marker {marker} with playable=true omitted LA to be rejected"
        );
        assert!(
            parse_and_validate(
                &format!(
                    r#"[[templates]]
id = "BadTmplMarker"
name = "BadTmplMarker"
playable = true
level_adjustment = 0
summary = "{marker} template""#
                ),
                "trap_test/book.toml"
            )
            .is_err(),
            "expected template marker {marker} with playable=true LA=0 to be rejected"
        );
    }
    assert!(parse_and_validate(
        r#"[[templates]]
id = "NonPlayableTmplWithLa"
name = "NonPlayableTmplWithLa"
playability = "non_playable"
level_adjustment = 2"#,
        "trap_test/book.toml"
    )
    .is_err());
    assert!(parse_and_validate(
        r#"[[races]]
id = "RhdNoDie"
name = "RhdNoDie"
racial_hd = 4"#,
        "trap_test/book.toml"
    )
    .is_err());

    // 7. Version suffixes & catalog parity
    assert!(parse_and_validate(
        r#"[[feats]]
id = "PowerAttack_v2"
name = "Power Attack""#,
        "trap_test/book.toml"
    )
    .is_err());
    assert!(parse_and_validate("", "trap_test/module_v1.toml").is_err());

    let cat = vec![CatalogBookEntry {
        id: "trap_test".into(),
        title: "Trap Test".into(),
        zh_title: None,
        publisher: "Wizards of the Coast".into(),
        edition: "3.5e".into(),
        tier: SourceTier::WotcCore,
        setting: None,
        umbrella: false,
        bahamut_pcc: None,
        lst_files: 0,
        stage: RewriteStage::Indexed,
    }];
    let book: BookManifestFile = toml::from_str(&format!(
        "{base_manifest}\n[[feats]]\nid = \"Alertness\"\nname = \"Alertness\"\n"
    ))
    .unwrap();
    assert!(
        validate_catalog_parity(&cat, &[(PathBuf::from("trap_test/book.toml"), book)]).is_err(),
        "book with authored entities cannot remain stage = indexed in catalog"
    );
}

fn assert_pf1_core_classes_races_and_archetypes(pf1_core: &pcgen_core::CompiledRulePack) {
    assert_eq!(
        pf1_core.default_lens_id.as_ref().map(|id| id.as_str()),
        Some("pf1_core")
    );
    assert!(pf1_core
        .rule_lenses
        .contains_key(&pcgen_core::coords::LensId::new("pf1_core")));
    assert!(pf1_core
        .rule_lenses
        .contains_key(&pcgen_core::coords::LensId::new("pf1_unchained")));
    assert!(
        !pf1_core.classes.contains_key("Warblade"),
        "pure PF1 Core profile must not leak 3.5e Tome of Battle classes"
    );
    for expected_class in [
        // 11 PF1 CRB core classes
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
        // 3 PF1 Unchained core classes
        "Barbarian (Unchained)",
        "Monk (Unchained)",
        "Rogue (Unchained)",
        // 8 PF1 CRB prestige classes
        "Arcane Archer",
        "Dragon Disciple",
        "Duelist",
        "Eldritch Knight",
        "Loremaster",
        "Mystic Theurge",
        "Pathfinder Chronicler",
        "Shadowdancer",
        // 15 PF1 APG/ACG/UM/UC classes + Evangelist PrC
        "Alchemist",
        "Arcanist",
        "Bloodrager",
        "Brawler",
        "Cavalier",
        "Hunter",
        "Inquisitor",
        "Magus",
        "Oracle",
        "Shaman",
        "Skald",
        "Summoner",
        "Swashbuckler",
        "Warpriest",
        "Witch",
        "Evangelist",
    ] {
        assert!(
            pf1_core.classes.contains_key(expected_class),
            "pf1_core profile missing class {expected_class}"
        );
        assert!(
            pf1_core.slot_trees.contains_key(expected_class),
            "pf1_core profile missing lifted SlotTree for {expected_class}"
        );
    }
    assert_eq!(
        pf1_core.classes.len(),
        38,
        "pf1_core should compile all 38 pure PF1 CRB + Advanced classes"
    );
    let arcanist_hybrid_tables = pf1_core.classes.get("Arcanist").is_some_and(|cls| {
        cls.requires_spellbook && cls.spell_slots.len() == 20 && cls.spells_known.len() == 20
    }) && pf1_core.slot_trees.get("Arcanist").is_some_and(|tree| {
        tree.magic_tracks()
            .iter()
            .any(|(_, spec)| spec.casting_ability == "INT" && spec.max_spell_level == 9)
    });
    assert!(
        arcanist_hybrid_tables,
        "Arcanist must carry full 20-level cast-slot + distinct-prepared tables and a lifted INT 9-level MagicTrack"
    );
    for expected_race in [
        "Human", "Elf", "Dwarf", "Gnome", "Half-Elf", "Half-Orc", "Halfling",
    ] {
        assert!(
            pf1_core.races.contains_key(expected_race),
            "pf1_core profile missing core race {expected_race}"
        );
    }
    for expected_archetype in [
        "pf1_crb:archetype:scaled_fist",
        "pf1_crb:archetype:eldritch_scion",
        "pf1_crb:archetype:two_handed_fighter",
        "pf1_crb:archetype:tower_shield_specialist",
        "pf1_crb:archetype:sacred_huntsmaster",
        "pf1_crb:archetype:ravener_hunter",
        "pf1_advanced:archetype:flying_blade",
        "pf1_advanced:archetype:eldritch_scoundrel",
        "pf1_advanced:archetype:primalist",
        "pf1_advanced:archetype:bladebound",
        "pf1_advanced:archetype:crossblooded",
        "pf1_advanced:archetype:zen_archer",
    ] {
        assert!(
            pf1_core.variants.contains_key(expected_archetype),
            "pf1_core profile missing archetype {expected_archetype}"
        );
    }
}

fn assert_pf1_core_feats_gear_and_spells(pf1_core: &pcgen_core::CompiledRulePack) {
    for expected_feat in [
        "Two-Weapon Fighting",
        "Improved Two-Weapon Fighting",
        "Rapid Shot",
        "Quick Draw",
        "Point-Blank Shot",
        "Precise Shot",
        "Improved Precise Shot",
        "Deadly Aim",
        "Weapon Finesse",
        "Power Attack",
        "Cleave",
        "Great Cleave",
        "Improved Shield Bash",
        "Blind-Fight",
        "Empower Spell",
        "Maximize Spell",
        "Quicken Spell",
        "Boon Companion",
        "Extra Lay on Hands",
        "Selective Channeling",
        "Quick Channel",
        "Lingering Performance",
        "Outflank",
        "Precise Strike",
        "Quick Study",
        "Metamixing",
        "Spell Kenning",
        "Magical Knack",
        "Fate's Favored",
        "Reactionary",
        "Slashing Grace",
        "Fencing Grace",
        "Dervish Dance",
        "Unhindering Shield",
        "Evil Eye",
        "Cackle",
        "Misfortune",
    ] {
        assert!(
            pf1_core
                .abilities
                .values()
                .any(|ab| ab.name == expected_feat),
            "pf1_core profile missing feat/exploit/hex/trait {expected_feat}"
        );
    }
    for expected_gear in [
        "Dagger",
        "Starknife",
        "Spear",
        "Longsword",
        "Rapier",
        "Quarterstaff",
        "Buckler",
        "Heavy Spiked Shield",
        "Ring of Protection +2",
        "Amulet of Natural Armor +2",
        "Gloves of Dueling",
        "Blinkback Belt",
    ] {
        assert!(
            pf1_core.equipment.contains_key(expected_gear),
            "pf1_core profile missing multi-modal weapon/gear {expected_gear}"
        );
    }
    assert!(pf1_core.skills.contains_key("Perception"));
    assert!(pf1_core.skills.contains_key("Acrobatics"));
    assert!(pf1_core.skills.contains_key("Stealth"));
    for expected_spell in [
        "Detect Magic",
        "Guidance",
        "Magic Missile",
        "Shield",
        "Mirror Image",
        "Fireball",
        "Haste",
        "Dimension Door",
        "Wall of Force",
        "Heal",
        "Greater Teleport",
        "Mind Blank",
        "Wish",
        "Miracle",
        "Paragon Surge",
        "Lead Blades",
        "Blessing of Fervor",
        "Bladed Dash",
        "Ill Omen",
    ] {
        assert!(
            pf1_core.spells.contains_key(expected_spell),
            "pf1_core profile missing spell {expected_spell}"
        );
    }
    let fireball_has_advanced_lists = pf1_core.spells.get("Fireball").is_some_and(|sp| {
        sp.class_levels.get("Arcanist") == Some(&3)
            && sp.class_levels.get("Magus") == Some(&3)
            && sp.class_levels.get("Bloodrager") == Some(&3)
    });
    assert!(
        fireball_has_advanced_lists,
        "pf1_advanced spell_list_extensions must extend CRB Fireball onto Arcanist, Magus, and Bloodrager"
    );
}

fn assert_pf1_unchained_and_hybrid_profiles(profiles_dir: &std::path::Path) {
    // 2. Pure tabletop PF1 Unchained profile (`pf1_unchained.toml`)
    let pf1_unchained = match compile_toml_source(&profiles_dir.join("pf1_unchained.toml")) {
        Ok(p) => p,
        Err(err) => panic!("compile pf1_unchained.toml failed: {err}"),
    };
    assert_eq!(
        pf1_unchained.default_lens_id.as_ref().map(|id| id.as_str()),
        Some("pf1_unchained")
    );
    assert_eq!(pf1_unchained.classes.len(), 38);
    assert!(pf1_unchained.classes.contains_key("Monk (Unchained)"));
    assert!(pf1_unchained.classes.contains_key("Rogue (Unchained)"));
    assert!(pf1_unchained.classes.contains_key("Barbarian (Unchained)"));
    assert!(pf1_unchained.classes.contains_key("Arcanist"));
    assert!(pf1_unchained.classes.contains_key("Evangelist"));

    // 3. Mixed-edition 3.5e / PF1 Hybrid profile (`pf35_hybrid.toml`)
    let hybrid = match compile_toml_source(&profiles_dir.join("pf35_hybrid.toml")) {
        Ok(p) => p,
        Err(err) => panic!("compile pf35_hybrid.toml failed: {err}"),
    };
    assert_eq!(
        hybrid.default_lens_id.as_ref().map(|id| id.as_str()),
        Some("pf1_core")
    );
    assert!(
        hybrid.classes.contains_key("Warblade"),
        "pf35_hybrid must include 3.5e Tome of Battle Warblade"
    );
    for hybrid_pf1_class in [
        "Arcanist",
        "Magus",
        "Inquisitor",
        "Warpriest",
        "Swashbuckler",
        "Skald",
        "Witch",
        "Evangelist",
    ] {
        assert!(
            hybrid.classes.contains_key(hybrid_pf1_class),
            "pf35_hybrid must include PF1 class {hybrid_pf1_class}"
        );
    }
    assert!(
        hybrid
            .variants
            .contains_key("pf1_crb:archetype:eldritch_scion"),
        "pf35_hybrid must include PF1 Eldritch Scion archetype"
    );
    assert!(
        hybrid
            .variants
            .contains_key("pf1_advanced:archetype:flying_blade"),
        "pf35_hybrid must include PF1 Flying Blade archetype"
    );
}

#[test]
fn pf1_core_unchained_and_hybrid_profiles_compile_and_lift_cleanly() {
    let root = workspace_root();
    let profiles_dir = root.join("data/profiles");

    // 1. Pure tabletop PF1 Core profile (`pf1_core.toml`)
    let pf1_core = match compile_toml_source(&profiles_dir.join("pf1_core.toml")) {
        Ok(p) => p,
        Err(err) => panic!("compile pf1_core.toml failed: {err}"),
    };
    assert_pf1_core_classes_races_and_archetypes(&pf1_core);
    assert_pf1_core_feats_gear_and_spells(&pf1_core);
    assert_pf1_unchained_and_hybrid_profiles(&profiles_dir);
}

fn assert_pf1_featured_races_heritages_and_arts(pf1_core: &pcgen_core::CompiledRulePack) {
    use pcgen_core::creature_body::{
        build_race_slot_tree, compose_racial_patches_strict, resolve_race_art_patches,
    };
    use pcgen_core::RaceBranchAxis;

    let featured = [
        "Aasimar",
        "Tiefling",
        "Dhampir",
        "Fetchling",
        "Catfolk",
        "Ratfolk",
        "Sylph",
        "Ifrit",
        "Oread",
        "Undine",
    ];
    let mut total_arts = 0usize;
    for race_id in featured {
        let Some(race) = pf1_core.races.get(race_id) else {
            panic!("pf1_core missing featured race {race_id}");
        };
        assert_eq!(race.branch_axis, RaceBranchAxis::Base);
        assert!(race.species_family.is_none());
        assert!(
            race.counts_as.iter().any(|c| c == race_id),
            "{race_id} must declare counts_as"
        );
        assert!(
            !race.racial_traits.is_empty(),
            "{race_id} must declare traits.* slots"
        );
        total_arts += race.alternate_racial_traits.len();
    }
    assert!(
        total_arts >= 20,
        "expected >= 20 canonical ARTs across PF1 Featured Races, got {total_arts}"
    );

    for (heritage_id, parent_family) in [
        ("Angel-Blooded Aasimar", "Aasimar"),
        ("Peri-Blooded Aasimar", "Aasimar"),
        ("Musetouched Aasimar", "Aasimar"),
        ("Oni-Spawn Tiefling", "Tiefling"),
        ("Demon-Spawn Tiefling", "Tiefling"),
        ("Daemon-Spawn Tiefling", "Tiefling"),
        ("Svetocher Dhampir", "Dhampir"),
        ("Jiang-Shi-Born Dhampir", "Dhampir"),
    ] {
        let Some(heritage) = pf1_core.races.get(heritage_id) else {
            panic!("pf1_core missing variant heritage {heritage_id}");
        };
        assert_eq!(heritage.branch_axis, RaceBranchAxis::Heritage);
        assert_eq!(heritage.species_family.as_deref(), Some(parent_family));
        assert!(
            heritage.counts_as.iter().any(|c| c == parent_family),
            "{heritage_id} must inherit counts_as parent `{parent_family}`"
        );
    }

    // SlotTree ⊗ compatibility & conflict verification on Aasimar, Dhampir, and Sylph ARTs.
    if let Some(aasimar) = pf1_core.races.get("Aasimar") {
        let tree = build_race_slot_tree(aasimar);
        let compatible = resolve_race_art_patches(
            aasimar,
            &["halo".to_string(), "exalted_resistance".to_string()],
        );
        assert!(
            compatible
                .as_ref()
                .is_ok_and(|p| compose_racial_patches_strict(&tree, p).is_ok()),
            "non-overlapping Aasimar ARTs (halo + exalted_resistance) must compose cleanly"
        );
        let conflicting = resolve_race_art_patches(
            aasimar,
            &["truespeaker".to_string(), "immortal_spark".to_string()],
        );
        assert!(
            conflicting
                .as_ref()
                .is_ok_and(|p| compose_racial_patches_strict(&tree, p).is_err()),
            "conflicting Aasimar ARTs on traits.skilled (truespeaker ⊗ immortal_spark) must error"
        );
    }
    if let Some(dhampir) = pf1_core.races.get("Dhampir") {
        let tree = build_race_slot_tree(dhampir);
        let conflicting = resolve_race_art_patches(
            dhampir,
            &["dayborn".to_string(), "vampiric_empathy".to_string()],
        );
        assert!(
            conflicting
                .as_ref()
                .is_ok_and(|p| compose_racial_patches_strict(&tree, p).is_err()),
            "conflicting Dhampir ARTs on traits.spell_like_ability must error"
        );
    }
}

fn assert_pf1_traits_subsystems_and_ue_items(pf1_core: &pcgen_core::CompiledRulePack) {
    let traits = [
        "Reactionary",
        "Magical Lineage",
        "Wayang Spellhunter",
        "Fate's Favored",
        "Indomitable Faith",
        "Armor Expert",
        "Rich Parents",
        "Defender of the Society",
        "Pragmatic Activator",
        "Clever Wordplay",
        "Bruising Intellect",
        "Seeker",
        "Heirloom Weapon",
        "Birthmark",
        "Student of Philosophy",
        "Savant",
        "Dangerously Curious",
        "Sacred Conduit",
        "Observant",
        "Resilient",
        "Deft Dodger",
        "Focused Mind",
        "Desperate Focus",
        "Blade of Mercy",
    ];
    for trait_name in traits {
        assert!(
            pf1_core
                .abilities
                .values()
                .any(|ab| ab.name == trait_name && ab.type_tags.iter().any(|t| t == "Trait")),
            "pf1_core missing PF1 background trait `{trait_name}`"
        );
    }

    let subsystem_entries = [
        "Bloodline: Arcane",
        "Bloodline: Draconic",
        "Bloodline: Fey",
        "Bloodline: Abyssal",
        "Bloodline: Celestial",
        "Bloodline: Infernal",
        "Bloodline: Destined",
        "Domain: Liberation",
        "Domain: Travel",
        "Domain: Luck",
        "Domain: Trickery",
        "Domain: War",
        "Domain: Sun",
        "Domain: Healing",
        "Domain: Magic",
        "Domain: Destruction",
        "Oracle Mystery: Life",
        "Oracle Mystery: Battle",
        "Oracle Mystery: Lore",
        "Oracle Mystery: Heavens",
        "Oracle Mystery: Nature",
        "Oracle Curse: Lame",
        "Oracle Curse: Blackened",
        "Oracle Curse: Tongues",
        "Oracle Curse: Legalistic",
        "Slumber",
        "Evil Eye",
        "Cackle",
        "Misfortune",
        "Fortune",
        "Flight",
        "Ice Tomb",
        "Agony",
        "Infusion",
        "Frost Bomb",
        "Precise Bombs",
        "Feral Mutagen",
        "Preserve Organs",
        "Fast Bombs",
        "Quick Study",
        "Dimensional Slide",
        "Potent Magic",
        "Metamixing",
        "Counterspell",
        "Arcane Barrier",
        "Arcane Accuracy",
        "Spell Blending",
        "Empowered Magic",
        "Hasted Assault",
        "Broad Study",
        "Bane Blade",
        "Shaman Spirit: Life",
        "Shaman Spirit: Battle",
        "Shaman Spirit: Lore",
        "Shaman Spirit: Wind",
        "Shaman Spirit: Heavens",
        "Shaman Spirit: Stone",
        "Order of the Lion",
        "Order of the Dragon",
        "Order of the Sword",
        "Order of the Cockatrice",
    ];
    for entry in subsystem_entries {
        assert!(
            pf1_core.abilities.values().any(|ab| ab.name == entry),
            "pf1_core missing class subsystem entry `{entry}`"
        );
    }

    let ue_items = [
        "Belt of Giant Strength +2",
        "Belt of Giant Strength +4",
        "Belt of Incredible Dexterity +2",
        "Belt of Incredible Dexterity +4",
        "Belt of Physical Might +2",
        "Headband of Vast Intelligence +2",
        "Headband of Vast Intelligence +4",
        "Headband of Inspired Wisdom +2",
        "Headband of Inspired Wisdom +4",
        "Headband of Alluring Charisma +2",
        "Headband of Alluring Charisma +4",
        "Cloak of Resistance +3",
        "Cloak of Resistance +4",
        "Cloak of Resistance +5",
        "Ring of Protection +1",
        "Ring of Protection +3",
        "Amulet of Natural Armor +1",
        "Amulet of Natural Armor +3",
        "Handy Haversack",
        "Bag of Holding (Type I)",
        "Boots of Speed",
        "Jingasa of the Fortunate Soldier",
        "Lesser Metamagic Rod (Extend)",
        "Lesser Metamagic Rod (Quicken)",
        "Lesser Metamagic Rod (Empower)",
        "Pearl of Power (1st)",
        "Pearl of Power (2nd)",
        "Pearl of Power (3rd)",
        "Wand of Cure Light Wounds",
        "Mithral Chain Shirt +1",
        "Mithral Buckler +1",
        "Keen Rapier +1",
        "Furious Greataxe +1",
        "Adaptive Composite Longbow +1",
        "Wayfinder",
    ];
    for item_id in ue_items {
        assert!(
            pf1_core.equipment.contains_key(item_id),
            "pf1_core missing Ultimate Equipment item `{item_id}`"
        );
    }
}

#[test]
fn pf1_featured_races_subsystems_ue_items_eitr_extension_and_wotc_isolation() {
    use pcgen_core::coords::{ExtensionPackId, LensId};
    use pcgen_import::books::extension_loader::{
        discover_extension_packs, load_extension_pack, mount_extension_pack,
        verify_extension_pack_pins,
    };
    use pcgen_import::books::BookModuleFile;

    let root = workspace_root();
    let profiles_dir = root.join("data/profiles");

    // 1. Verify expanded PF1 corpus on pure tabletop `pf1_core.toml`.
    let mut pf1_core = match compile_toml_source(&profiles_dir.join("pf1_core.toml")) {
        Ok(p) => p,
        Err(err) => panic!("compile pf1_core.toml failed: {err}"),
    };
    assert_pf1_featured_races_heritages_and_arts(&pf1_core);
    assert_pf1_traits_subsystems_and_ue_items(&pf1_core);
    assert!(
        pf1_core.races.len() >= 25,
        "expected >= 25 PF1 races (7 core + 10 featured + 8 heritages), got {}",
        pf1_core.races.len()
    );
    assert!(
        pf1_core.equipment.len() >= 60,
        "expected >= 60 PF1 equipment entries, got {}",
        pf1_core.equipment.len()
    );

    // 2. Verify external `extensions/pf1_eitr/` pack loads, pins, mounts, and validates rules module.
    let eitr_dir = root.join("extensions/pf1_eitr");
    let eitr_pack = match load_extension_pack(&eitr_dir) {
        Ok(p) => p,
        Err(err) => panic!("load_extension_pack(extensions/pf1_eitr) failed: {err}"),
    };
    assert_eq!(eitr_pack.manifest.pack_id, ExtensionPackId::new("pf1_eitr"));
    assert_eq!(eitr_pack.manifest.content_sha256.len(), 64);
    for symbol in [
        "ext:pf1_eitr:feat_tax",
        "ext:pf1_eitr:power_attack",
        "ext:pf1_eitr:deadly_aim",
        "ext:pf1_eitr:weapon_finesse",
        "ext:pf1_eitr:agile_maneuvers",
        "ext:pf1_eitr:deft_maneuvers",
        "ext:pf1_eitr:powerful_maneuvers",
    ] {
        assert!(
            eitr_pack.exports.iter().any(|s| s == symbol),
            "extensions/pf1_eitr missing export `{symbol}`"
        );
    }
    let pin = eitr_pack.manifest.to_pin();
    assert!(verify_extension_pack_pins(&[pin], std::slice::from_ref(&eitr_pack)).is_empty());

    let discovered = match discover_extension_packs(&root.join("extensions")) {
        Ok(list) => list,
        Err(err) => panic!("discover_extension_packs failed: {err}"),
    };
    assert!(discovered
        .iter()
        .any(|p| p.manifest.pack_id == ExtensionPackId::new("pf1_eitr")));
    assert!(discovered
        .iter()
        .any(|p| p.manifest.pack_id == ExtensionPackId::new("pf1_crpg")));

    if let Err(err) = mount_extension_pack(&mut pf1_core, &eitr_pack) {
        panic!("mount_extension_pack(pf1_eitr) failed: {err}");
    }
    assert!(pf1_core
        .rule_lenses
        .contains_key(&LensId::new("ext:pf1_eitr:feat_tax")));

    let eitr_rules_text = match std::fs::read_to_string(eitr_dir.join("rules/eitr_feat_tax.toml")) {
        Ok(t) => t,
        Err(err) => panic!("read rules/eitr_feat_tax.toml failed: {err}"),
    };
    let eitr_rules: BookModuleFile = match toml::from_str(&eitr_rules_text) {
        Ok(m) => m,
        Err(err) => panic!("parse rules/eitr_feat_tax.toml failed: {err}"),
    };
    assert_eq!(eitr_rules.feats.len(), 6);
    assert!(eitr_rules
        .feats
        .iter()
        .all(|f| f.id.starts_with("ext:pf1_eitr:")));

    // 3. Verify strict WotC 3.5e isolation: exact baseline counts unchanged!
    let official = official_pack();
    assert_eq!(official.classes.len(), 796);
    assert_eq!(official.abilities.len(), 2943);
    assert_eq!(official.spells.len(), 3644);
    assert_eq!(official.races.len(), 2722);
    for leaked in [
        "Angel-Blooded Aasimar",
        "Oni-Spawn Tiefling",
        "Svetocher Dhampir",
        "Fetchling",
        "Ratfolk",
        "Undine",
    ] {
        assert!(
            !official.races.contains_key(leaked),
            "PF1 race `{leaked}` must not leak into wotc_official"
        );
    }
    assert!(
        official
            .entity_books
            .values()
            .all(|book_id| book_id != "pf1_crb" && book_id != "pf1_advanced"),
        "zero entities from pf1_crb or pf1_advanced may appear in wotc_official"
    );

    let canonical = match compile_toml_source(&canonical_35e_profile_path()) {
        Ok(p) => p,
        Err(err) => panic!("compile wotc_canonical_35e.toml failed: {err}"),
    };
    assert_eq!(canonical.classes.len(), 649);
    assert_eq!(canonical.abilities.len(), 2559);
    assert_eq!(canonical.spells.len(), 3117);
    assert_eq!(canonical.races.len(), 2386);
}
