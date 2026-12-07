//! Integration tests for compile-time parametric monster expansion (`[[true_dragons]]`,
//! `[[tiered_species]]`, `[[parametric_species]]`) in `pcgen-import`, including validation
//! error guards and exact 1:1 field-by-field parity against real compiled Monster Manual entries.

use pcgen_core::{
    CompiledEntity, CompiledRulePack, EffectAction, EntityCategory, EntityId, MonsterChassisKind,
    MonsterProgressionRef, RaceBranchAxis, RaceDefinition, RacePlayability,
};
use pcgen_import::books::{
    compile_toml_source, discover_book_manifests, read_book_manifest_with_modules,
};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

fn make_temp_book_dir(label: &str) -> PathBuf {
    let n = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "gladius_monster_prog_{label}_{}_{}",
        std::process::id(),
        n
    ));
    let _ = fs::remove_dir_all(&dir);
    let Ok(()) = fs::create_dir_all(&dir) else {
        panic!("failed to create temp test dir {}", dir.display());
    };
    dir
}

fn write_text(path: &Path, text: &str) {
    let Ok(()) = fs::write(path, text) else {
        panic!("failed to write {}", path.display());
    };
}

const MM_BOOK_TOML: &str = r#"format = "gladius.book"
id = "mm"
title = "Monster Manual - Core Rulebook III v.3.5"
publisher = "Wizards of the Coast"
edition = "3.5e"
tier = "wotc_core"
stage = "rewritten"
errata = "2004-03"
ruleset = "dnd35"
includes = ["parametric_monsters.toml"]
"#;

const PARAMETRIC_MM_MODULE_TOML: &str = r#"format = "gladius.module"

[[true_dragons]]
species_id = "dragon_black"
species_name = "Black Dragon"
id_prefix = "Dragon (Black "
subtypes = ["Water"]
speed_feet = 60
base_hd = 4
page = 71
source_book = "Monster Manual"
base_effects = [
  { phase = "race", action = { action = "grant_special_ability", name = "Immunity to Acid" }, source = { source = "{source}", reason = "Dragon immunity" } },
  { phase = "race", action = { action = "grant_special_ability", name = "Immunity to Paralysis" }, source = { source = "{source}", reason = "Dragon immunity" } },
  { phase = "race", action = { action = "grant_special_ability", name = "Immunity to Sleep" }, source = { source = "{source}", reason = "Dragon immunity" } },
  { phase = "race", action = { action = "grant_special_ability", name = "Water Breathing" }, source = { source = "{source}", reason = "Dragon ability" } },
]
tiers = [
  { size = "T", playability = "playable", level_adjustment = 3, ability_adjustments = { CON = 2, INT = -2, CHA = -2 }, summary = "CR 3. Always CE. Walk 60 ft., Fly 100 ft. (average), Swim 60 ft. Natural armor +3. Natural attacks: Bite 1d4, 2 Claws 1d3. Breath weapon: Line of acid 30 ft. (2d4 acid) (DC 13; 10 + HD/2 + Con). Special: Water Breathing (Ex). Immunity to Acid; Immunity to Paralysis; Immunity to Sleep. Keen Senses (4x low-light); Class skills: Hide, Move Silently, Swim." },
  { size = "S", playability = "playable", level_adjustment = 3, ability_adjustments = { STR = 2, CON = 2, INT = -2, CHA = -2 }, summary = "CR 4. Always CE. Walk 60 ft., Fly 100 ft. (average), Swim 60 ft. Natural armor +6. Natural attacks: Bite 1d6, 2 Claws 1d4. Breath weapon: Line of acid 40 ft. (4d4 acid) (DC 14; 10 + HD/2 + Con). Special: Water Breathing (Ex). Immunity to Acid; Immunity to Paralysis; Immunity to Sleep. Keen Senses (4x low-light); Class skills: Hide, Move Silently, Swim." },
  { size = "M", playability = "playable", level_adjustment = 3, ability_adjustments = { STR = 4, CON = 4 }, summary = "CR 5. Always CE. Walk 60 ft., Fly 150 ft. (poor), Swim 60 ft. Natural armor +9. Natural attacks: Bite 1d8, 2 Claws 1d6, 2 Wings 1d4. Breath weapon: Line of acid 60 ft. (6d4 acid) (DC 17; 10 + HD/2 + Con). Special: Water Breathing (Ex). Immunity to Acid; Immunity to Paralysis; Immunity to Sleep. Keen Senses (4x low-light); Class skills: Hide, Move Silently, Swim." },
  { size = "M", playability = "playable", level_adjustment = 4, ability_adjustments = { STR = 6, CON = 4 }, summary = "CR 7. Always CE. Walk 60 ft., Fly 150 ft. (poor), Swim 60 ft. Natural armor +12. Natural attacks: Bite 1d8, 2 Claws 1d6, 2 Wings 1d4. Breath weapon: Line of acid 60 ft. (8d4 acid) (DC 18; 10 + HD/2 + Con). Special: Water Breathing (Ex), Darkness 3/day (Sp, 10 ft./age). Immunity to Acid; Immunity to Paralysis; Immunity to Sleep. Keen Senses (4x low-light); Class skills: Hide, Move Silently, Swim." },
  { size = "L", damage_reduction = ["5/magic"], ability_adjustments = { STR = 8, CON = 6, INT = 2, WIS = 2, CHA = 2 }, summary = "CR 9. Always CE." },
  { size = "L", damage_reduction = ["5/magic"], ability_adjustments = { STR = 12, CON = 8, INT = 2, WIS = 2, CHA = 2 }, summary = "CR 11. Always CE." },
  { size = "H", damage_reduction = ["10/magic"], ability_adjustments = { STR = 16, CON = 10, INT = 4, WIS = 4, CHA = 4 }, summary = "CR 14. Always CE." },
  { size = "H", damage_reduction = ["10/magic"], ability_adjustments = { STR = 18, CON = 10, INT = 4, WIS = 4, CHA = 4 }, summary = "CR 16. Always CE." },
  { size = "H", damage_reduction = ["15/magic"], ability_adjustments = { STR = 20, CON = 12, INT = 6, WIS = 6, CHA = 6 }, summary = "CR 18. Always CE." },
  { size = "H", damage_reduction = ["15/magic"], ability_adjustments = { STR = 22, CON = 12, INT = 6, WIS = 6, CHA = 6 }, summary = "CR 19. Always CE." },
  { size = "G", damage_reduction = ["20/magic"], ability_adjustments = { STR = 24, CON = 14, INT = 8, WIS = 8, CHA = 8 }, summary = "CR 20. Always CE." },
  { size = "G", damage_reduction = ["20/magic"], ability_adjustments = { STR = 26, CON = 16, INT = 10, WIS = 10, CHA = 10 }, summary = "CR 22. Always CE." },
]

[[tiered_species]]
species_id = "elemental_air"
species_family = "Elemental"
chassis = "elemental_tier"
creature_type = "Elemental"
subtypes = ["Air", "Extraplanar"]
counts_as = ["Elemental"]
speed_feet = 0
racial_hit_die = 8
vision = ["Darkvision (60 ft.)"]
page = 95
source_book = "Monster Manual"
base_effects = [
  { phase = "race", action = { action = "grant", entity = { ruleset = "dnd35", source = "phb", entity_type = "feat", key = "improved_initiative" }, ignore_prerequisites = true }, source = { source = "{source}", reason = "Bonus feat" } },
  { phase = "race", action = { action = "grant", entity = { ruleset = "dnd35", source = "phb", entity_type = "feat", key = "weapon_finesse" }, ignore_prerequisites = true }, source = { source = "{source}", reason = "Bonus feat" } },
  { phase = "race", action = { action = "grant_tag", tag = "LANG|Auran" }, source = { source = "{source}", reason = "Automatic languages" } },
  { phase = "race", action = { action = "grant_special_ability", name = "Air Mastery (Ex)" }, source = { source = "{source}", reason = "Racial trait" } },
  { phase = "race", action = { action = "grant_special_ability", name = "Elemental Traits" }, source = { source = "{source}", reason = "Racial trait" } },
  { phase = "race", action = { action = "grant_special_ability", name = "Whirlwind (Su)" }, source = { source = "{source}", reason = "Racial trait" } },
]
tiers = [
  { id = "Elemental (Air Small)", name = "Air Elemental, Small", tier_label = "Small", size = "S", racial_hd = 2, natural_armor = 3, ability_adjustments = { DEX = 6, INT = -6 } },
  { id = "Elemental (Air Medium)", name = "Air Elemental, Medium", tier_label = "Medium", size = "M", racial_hd = 4, natural_armor = 3, ability_adjustments = { STR = 2, DEX = 10, CON = 4, INT = -6 } },
  { id = "Elemental (Air Large)", name = "Air Elemental, Large", tier_label = "Large", size = "L", racial_hd = 8, natural_armor = 4, damage_reduction = ["5/-"], ability_adjustments = { STR = 4, DEX = 14, CON = 6, INT = -4 } },
  { id = "Elemental (Air Huge)", name = "Air Elemental, Huge", tier_label = "Huge", size = "H", racial_hd = 16, natural_armor = 4, damage_reduction = ["5/-"], ability_adjustments = { STR = 8, DEX = 18, CON = 8, INT = -4 } },
  { id = "Elemental (Air Greater)", name = "Air Elemental, Greater", tier_label = "Greater", size = "H", racial_hd = 21, natural_armor = 8, damage_reduction = ["10/-"], ability_adjustments = { STR = 10, DEX = 20, CON = 8, INT = -2 } },
  { id = "Elemental (Air Elder)", name = "Air Elemental, Elder", tier_label = "Elder", size = "H", racial_hd = 24, natural_armor = 8, damage_reduction = ["10/-"], ability_adjustments = { STR = 12, DEX = 22, CON = 8 } },
]

[[parametric_species]]
kind = "hydra"
species_id = "hydra"
min_heads = 5
max_heads = 12
page = 155
source_book = "Monster Manual"
page_by_heads = { "8" = 156, "9" = 156, "10" = 156, "11" = 156, "12" = 156 }
base_effects = [
  { phase = "race", action = { action = "modify", modifier = { target = "SKILL.Listen", operation = "add", value = { numerator = 2, denominator = 1 }, bonus_type = "Racial", source = { source = "{source}", reason = "Multiple heads racial bonus" } } }, source = { source = "{source}", reason = "Multiple heads racial bonus" } },
  { phase = "race", action = { action = "modify", modifier = { target = "SKILL.Spot", operation = "add", value = { numerator = 2, denominator = 1 }, bonus_type = "Racial", source = { source = "{source}", reason = "Multiple heads racial bonus" } } }, source = { source = "{source}", reason = "Multiple heads racial bonus" } },
  { phase = "race", action = { action = "grant", entity = { ruleset = "dnd35", source = "phb", entity_type = "feat", key = "combat_reflexes" }, ignore_prerequisites = true }, source = { source = "{source}", reason = "Hydra racial bonus feat" } },
]
post_effects = [
  { phase = "race", action = { action = "grant_special_ability", name = "Scent" }, source = { source = "{source}", reason = "Hydra special quality" } },
]
"#;

fn strip_progression_ref(race: &RaceDefinition) -> RaceDefinition {
    let mut clone = race.clone();
    clone.progression_ref = None;
    clone
}

#[test]
fn parametric_expansion_achieves_exact_1_to_1_parity_with_real_mm_entries() {
    let mm_book_path = repo_root().join("data/books/mm/book.toml");
    let Ok(real_mm_pack) = compile_toml_source(&mm_book_path) else {
        panic!("failed to compile real data/books/mm/book.toml");
    };

    let tmp_dir = make_temp_book_dir("mm_parity");
    let book_path = tmp_dir.join("book.toml");
    write_text(&book_path, MM_BOOK_TOML);
    write_text(
        &tmp_dir.join("parametric_monsters.toml"),
        PARAMETRIC_MM_MODULE_TOML,
    );

    let Ok(param_pack) = compile_toml_source(&book_path) else {
        let _ = fs::remove_dir_all(&tmp_dir);
        panic!("failed to compile parametric monster test book");
    };

    // 12 Black Dragons + 6 Air Elementals + 8 Hydras = 26 expanded races.
    assert_eq!(param_pack.races.len(), 26);

    for (race_id, param_race) in &param_pack.races {
        let Some(real_race) = real_mm_pack.races.get(race_id) else {
            let _ = fs::remove_dir_all(&tmp_dir);
            panic!("real MM pack missing race '{race_id}'");
        };
        assert_eq!(param_race.branch_axis, RaceBranchAxis::MonsterAgeTier);
        assert!(
            param_race.progression_ref.is_some(),
            "expanded race '{race_id}' missing progression_ref"
        );
        // Exact 1:1 parity on EVERY RaceDefinition field (modulo progression_ref).
        assert_eq!(
            strip_progression_ref(param_race),
            strip_progression_ref(real_race),
            "RaceDefinition mismatch for '{race_id}'"
        );

        // Exact 1:1 parity on CompiledEntity (effects, order, provenance source/reason, traits, type_tags).
        let expected_entity_id = EntityId::new("dnd35", "mm", "race", race_id);
        let Some(param_entity) = param_pack
            .entities
            .iter()
            .find(|e| e.category == EntityCategory::Race && e.id == expected_entity_id)
        else {
            let _ = fs::remove_dir_all(&tmp_dir);
            panic!("parametric pack missing Race entity '{race_id}' ({expected_entity_id})");
        };
        let Some(real_entity) = real_mm_pack
            .entities
            .iter()
            .find(|e| e.category == EntityCategory::Race && e.id == expected_entity_id)
        else {
            let _ = fs::remove_dir_all(&tmp_dir);
            panic!("real MM pack missing Race entity '{race_id}' ({expected_entity_id})");
        };
        assert_eq!(
            param_entity, real_entity,
            "CompiledEntity mismatch for '{race_id}'"
        );

        // Exact parity on lifted DR and provenance citation.
        assert_eq!(
            param_pack.lifted_race_dr.get(race_id),
            real_mm_pack.lifted_race_dr.get(race_id),
            "lifted_race_dr mismatch for '{race_id}'"
        );
        let cit_key = format!("race:{race_id}");
        assert_eq!(
            param_pack.entity_citations.get(&cit_key),
            real_mm_pack.entity_citations.get(&cit_key),
            "entity_citations mismatch for '{race_id}'"
        );
    }

    // Spot-check MonsterProgressionRef metadata across all 3 chassis types.
    assert_eq!(
        param_pack
            .races
            .get("Dragon (Black Great Wyrm)")
            .and_then(|r| r.progression_ref.as_ref()),
        Some(&MonsterProgressionRef {
            chassis: MonsterChassisKind::TrueDragon,
            species_id: "dragon_black".to_string(),
            tier_index: 11,
            tier_label: "Great Wyrm".to_string(),
        })
    );
    assert_eq!(
        param_pack
            .races
            .get("Elemental (Air Elder)")
            .and_then(|r| r.progression_ref.as_ref()),
        Some(&MonsterProgressionRef {
            chassis: MonsterChassisKind::ElementalTier,
            species_id: "elemental_air".to_string(),
            tier_index: 5,
            tier_label: "Elder".to_string(),
        })
    );
    assert_eq!(
        param_pack
            .races
            .get("Hydra (12-Headed)")
            .and_then(|r| r.progression_ref.as_ref()),
        Some(&MonsterProgressionRef {
            chassis: MonsterChassisKind::HydraHeads,
            species_id: "hydra".to_string(),
            tier_index: 12,
            tier_label: "12-Headed".to_string(),
        })
    );

    let _ = fs::remove_dir_all(&tmp_dir);
}

#[test]
fn validation_rejects_duplicate_ids_incomplete_dragons_and_mismatched_chassis() {
    // 1. Duplicate race ID between [[races]] and [[parametric_species]].
    let dup_dir = make_temp_book_dir("dup_id");
    write_text(&dup_dir.join("book.toml"), MM_BOOK_TOML);
    write_text(
        &dup_dir.join("parametric_monsters.toml"),
        r#"format = "gladius.module"

[[races]]
id = "Hydra (5-Headed)"
name = "Five-Headed Hydra"
species_family = "Hydra"
branch_axis = "monster_age_tier"
size = "H"
speed_feet = 20
creature_type = "Magical Beast"
playability = "non_playable"
racial_hd = 5
racial_hit_die = 10

[[parametric_species]]
kind = "hydra"
species_id = "hydra"
min_heads = 5
max_heads = 6
"#,
    );
    let dup_err = read_book_manifest_with_modules(&dup_dir.join("book.toml"));
    assert!(
        dup_err.is_err(),
        "expected duplicate race ID across [[races]] and [[parametric_species]] to fail"
    );
    let _ = fs::remove_dir_all(&dup_dir);

    // 2. Incomplete True Dragon (< 12 ages) must fail validation.
    let short_dragon_dir = make_temp_book_dir("short_dragon");
    write_text(&short_dragon_dir.join("book.toml"), MM_BOOK_TOML);
    write_text(
        &short_dragon_dir.join("parametric_monsters.toml"),
        r#"format = "gladius.module"

[[true_dragons]]
species_id = "dragon_short"
species_name = "Short Dragon"
id_prefix = "Dragon (Short "
speed_feet = 40
base_hd = 4
tiers = [
  { size = "T" },
  { size = "S" },
]
"#,
    );
    let short_err = read_book_manifest_with_modules(&short_dragon_dir.join("book.toml"));
    assert!(
        short_err.is_err(),
        "expected True Dragon with fewer than 12 canonical ages to fail validation"
    );
    let _ = fs::remove_dir_all(&short_dragon_dir);

    // 3. Tiered species declaring TrueDragon chassis must fail validation.
    let bad_chassis_dir = make_temp_book_dir("bad_chassis");
    write_text(&bad_chassis_dir.join("book.toml"), MM_BOOK_TOML);
    write_text(
        &bad_chassis_dir.join("parametric_monsters.toml"),
        r#"format = "gladius.module"

[[tiered_species]]
species_id = "bad_dragon"
species_family = "Dragon"
chassis = "true_dragon"
creature_type = "Dragon"
speed_feet = 40
racial_hit_die = 12
tiers = [
  { id = "Bad (1)", name = "Bad 1", tier_label = "1", size = "M", racial_hd = 4 },
]
"#,
    );
    let chassis_err = read_book_manifest_with_modules(&bad_chassis_dir.join("book.toml"));
    assert!(
        chassis_err.is_err(),
        "expected tiered_species with true_dragon chassis to fail validation"
    );
    let _ = fs::remove_dir_all(&bad_chassis_dir);
}

const ADVANCED_VARIANT_SINGLETONS: [&str; 7] = [
    "Barghest (Greater)",
    "Hell Hound (Nessian Warhound)",
    "Nightmare (Cauchemar)",
    "Ooze (Elder Black Pudding)",
    "Shadow (Greater)",
    "Umber Hulk (Truly Horrid)",
    "Wraith (Dread)",
];

fn compile_book_pack(book_id: &str) -> CompiledRulePack {
    let path = repo_root()
        .join("data/books")
        .join(book_id)
        .join("book.toml");
    let Ok(pack) = compile_toml_source(&path) else {
        panic!("failed to compile book '{book_id}' at {}", path.display());
    };
    pack
}

fn race_by_id<'a>(pack: &'a CompiledRulePack, race_id: &str) -> &'a RaceDefinition {
    let Some(race) = pack.races.get(race_id) else {
        panic!("pack missing expected race '{race_id}'");
    };
    race
}

fn race_entity_by_id<'a>(
    pack: &'a CompiledRulePack,
    book_id: &str,
    race_id: &str,
) -> &'a CompiledEntity {
    let expected = EntityId::new("dnd35", book_id, "race", race_id);
    let Some(entity) = pack
        .entities
        .iter()
        .find(|e| e.category == EntityCategory::Race && e.id == expected)
    else {
        panic!("pack '{book_id}' missing Race CompiledEntity for '{race_id}'");
    };
    entity
}

fn has_special_ability(entity: &CompiledEntity, name: &str) -> bool {
    entity.effects.iter().any(|eff| {
        matches!(
            &eff.action,
            EffectAction::GrantSpecialAbility { name: sa } if sa == name
        )
    })
}

fn natural_armor_value(entity: &CompiledEntity) -> Option<i64> {
    entity.effects.iter().find_map(|eff| match &eff.action {
        EffectAction::Modify { modifier }
            if modifier.target == "COMBAT.AC"
                && modifier.bonus_type.as_deref() == Some("NaturalArmor")
                && modifier.value.denominator() == 1 =>
        {
            Some(modifier.value.numerator())
        }
        _ => None,
    })
}

fn has_granted_feat(entity: &CompiledEntity, feat_key: &str) -> bool {
    entity.effects.iter().any(|eff| {
        matches!(
            &eff.action,
            EffectAction::Grant { entity: granted, .. } if granted.key == feat_key
        )
    })
}

fn effect_index_by_feat(entity: &CompiledEntity, feat_key: &str) -> Option<usize> {
    entity.effects.iter().position(|eff| {
        matches!(
            &eff.action,
            EffectAction::Grant { entity: granted, .. } if granted.key == feat_key
        )
    })
}

fn effect_index_by_tag(entity: &CompiledEntity, tag: &str) -> Option<usize> {
    entity
        .effects
        .iter()
        .position(|eff| matches!(&eff.action, EffectAction::GrantTag { tag: t } if t == tag))
}

fn effect_index_by_special_ability(entity: &CompiledEntity, name: &str) -> Option<usize> {
    entity.effects.iter().position(|eff| {
        matches!(
            &eff.action,
            EffectAction::GrantSpecialAbility { name: sa } if sa == name
        )
    })
}

fn collect_races_toml_files(books_dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(books_dir) else {
        panic!("failed to read {}", books_dir.display());
    };
    let mut files = Vec::new();
    for entry in entries.flatten() {
        let book_dir = entry.path();
        if !book_dir.is_dir() {
            continue;
        }
        let Ok(mod_entries) = fs::read_dir(&book_dir) else {
            continue;
        };
        for mod_entry in mod_entries.flatten() {
            let path = mod_entry.path();
            if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
                if name.starts_with("races") && name.ends_with(".toml") {
                    files.push(path);
                }
            }
        }
    }
    files.sort();
    files
}

#[test]
fn all_compressed_books_have_224_parametric_tiers_7_advanced_variants_and_zero_flat_age_tiers() {
    let books_dir = repo_root().join("data/books");
    let races_files = collect_races_toml_files(&books_dir);
    assert_eq!(
        races_files.len(),
        47,
        "expected all 47 races*.toml files across data/books"
    );
    for path in &races_files {
        let Ok(raw) = fs::read_to_string(path) else {
            panic!("failed to read {}", path.display());
        };
        assert!(
            !raw.contains("branch_axis = \"monster_age_tier\""),
            "hand-written flat monster_age_tier row still present in {}",
            path.display()
        );
    }

    let Ok(manifests) = discover_book_manifests(&books_dir) else {
        panic!(
            "failed to discover book manifests in {}",
            books_dir.display()
        );
    };
    assert_eq!(manifests.len(), 115);
    for manifest_path in &manifests {
        let Ok((book, _)) = read_book_manifest_with_modules(manifest_path) else {
            panic!("failed to read book manifest {}", manifest_path.display());
        };
        for race in &book.races {
            assert_ne!(
                race.branch_axis,
                RaceBranchAxis::MonsterAgeTier,
                "book '{}' [[races]] still contains flat MonsterAgeTier '{}'",
                book.id,
                race.id
            );
        }
    }

    let expected_books: [(&str, usize, usize, usize, usize, usize, usize); 4] = [
        // (book_id, total_races, expanded_tiers, adv_variants, true_dragons, tiered_species, parametric_species)
        ("mm", 570, 192, 7, 10, 12, 1),
        ("magic_of_incarnum", 28, 17, 0, 1, 2, 0),
        ("expanded_psionics_handbook", 43, 9, 0, 0, 1, 0),
        ("the_minds_eye", 13, 6, 0, 0, 1, 0),
    ];

    let mut total_expanded = 0usize;
    let mut total_advanced_variants = 0usize;
    let mut found_singletons = BTreeSet::new();

    for (book_id, total_races, exp_tiers, exp_adv, exp_dragons, exp_tiered, exp_param) in
        expected_books
    {
        let book_path = books_dir.join(book_id).join("book.toml");
        let Ok((manifest, _)) = read_book_manifest_with_modules(&book_path) else {
            panic!("failed to read manifest for '{book_id}'");
        };
        assert_eq!(manifest.true_dragons.len(), exp_dragons);
        assert_eq!(manifest.tiered_species.len(), exp_tiered);
        assert_eq!(manifest.parametric_species.len(), exp_param);

        let pack = compile_book_pack(book_id);
        assert_eq!(pack.races.len(), total_races);

        let mut book_expanded = 0usize;
        let mut book_adv = 0usize;
        for race in pack.races.values() {
            match race.branch_axis {
                RaceBranchAxis::MonsterAgeTier => {
                    assert!(
                        race.progression_ref.is_some(),
                        "expanded MonsterAgeTier '{}' in '{book_id}' missing progression_ref",
                        race.id
                    );
                    book_expanded += 1;
                }
                RaceBranchAxis::AdvancedVariant => {
                    assert!(
                        race.progression_ref.is_none(),
                        "AdvancedVariant singleton '{}' should not carry progression_ref",
                        race.id
                    );
                    assert!(!race.branch_axis.is_playable_tree_branch());
                    assert!(!race.branch_axis.is_character_lineage());
                    found_singletons.insert(race.id.clone());
                    book_adv += 1;
                }
                _ => {
                    assert!(
                        race.progression_ref.is_none(),
                        "non-tier race '{}' should not carry progression_ref",
                        race.id
                    );
                }
            }
        }
        assert_eq!(book_expanded, exp_tiers);
        assert_eq!(book_adv, exp_adv);
        total_expanded += book_expanded;
        total_advanced_variants += book_adv;
    }

    assert_eq!(total_expanded, 224);
    assert_eq!(total_advanced_variants, 7);
    let expected_singletons: BTreeSet<String> = ADVANCED_VARIANT_SINGLETONS
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    assert_eq!(found_singletons, expected_singletons);
}

#[test]
fn compressed_monster_books_spot_check_dragons_elementals_and_hydras() {
    let mm = compile_book_pack("mm");
    let moi = compile_book_pack("magic_of_incarnum");

    // MM True Dragons: playable wyrmling + high-age traits & age-gated abilities.
    let black_w = race_by_id(&mm, "Dragon (Black Wyrmling)");
    assert_eq!(black_w.playability, RacePlayability::Playable);
    assert_eq!(black_w.level_adjustment, Some(3));
    assert_eq!(black_w.racial_hd, 4);
    assert_eq!(
        black_w.progression_ref,
        Some(MonsterProgressionRef {
            chassis: MonsterChassisKind::TrueDragon,
            species_id: "dragon_black".to_string(),
            tier_index: 0,
            tier_label: "Wyrmling".to_string(),
        })
    );
    let black_w_ent = race_entity_by_id(&mm, "mm", "Dragon (Black Wyrmling)");
    assert_eq!(natural_armor_value(black_w_ent), Some(3));
    assert!(has_special_ability(black_w_ent, "Water Breathing"));
    assert!(!has_special_ability(black_w_ent, "Frightful Presence"));

    let gold_gw = race_by_id(&mm, "Dragon (Gold Great Wyrm)");
    assert_eq!(gold_gw.playability, RacePlayability::NonPlayable);
    assert_eq!(gold_gw.racial_hd, 41);
    assert_eq!(gold_gw.traits.damage_reduction.len(), 1);
    let gold_gw_ent = race_entity_by_id(&mm, "mm", "Dragon (Gold Great Wyrm)");
    assert_eq!(natural_armor_value(gold_gw_ent), Some(40));
    for sa in [
        "Luck Bonus",
        "Detect Gems",
        "Frightful Presence",
        "Crush",
        "Tail Sweep",
    ] {
        assert!(has_special_ability(gold_gw_ent, sa), "missing {sa}");
    }

    let blue_juv_ent = race_entity_by_id(&mm, "mm", "Dragon (Blue Juvenile)");
    assert!(has_special_ability(blue_juv_ent, "Sound Imitation"));
    assert!(!has_special_ability(blue_juv_ent, "Frightful Presence"));

    let white_old_ent = race_entity_by_id(&mm, "mm", "Dragon (White Old)");
    assert!(has_special_ability(white_old_ent, "Freezing Fog"));
    assert!(has_special_ability(white_old_ent, "Crush"));

    let brass_gw_ent = race_entity_by_id(&mm, "mm", "Dragon (Brass Great Wyrm)");
    assert!(has_special_ability(brass_gw_ent, "Summon Djinni"));
    assert!(has_special_ability(brass_gw_ent, "Tail Sweep"));

    // Magic of Incarnum True Dragon: custom NA curve & emit_standard_dragon_traits = false.
    let inc_w = race_by_id(&moi, "Dragon (Incarnum Wyrmling)");
    assert_eq!(inc_w.playability, RacePlayability::Playable);
    assert_eq!(inc_w.level_adjustment, Some(2));
    assert_eq!(inc_w.racial_hd, 4);
    let inc_w_ent = race_entity_by_id(&moi, "magic_of_incarnum", "Dragon (Incarnum Wyrmling)");
    assert_eq!(natural_armor_value(inc_w_ent), Some(2));
    assert!(has_special_ability(
        inc_w_ent,
        "Resonating Breath (Su, 15-ft. cone, 1d8 + essentia drain)"
    ));

    let inc_gw = race_by_id(&moi, "Dragon (Incarnum Great Wyrm)");
    assert_eq!(inc_gw.racial_hd, 37);
    assert_eq!(
        inc_gw.progression_ref,
        Some(MonsterProgressionRef {
            chassis: MonsterChassisKind::TrueDragon,
            species_id: "dragon_incarnum".to_string(),
            tier_index: 11,
            tier_label: "Great Wyrm".to_string(),
        })
    );
    let inc_gw_ent = race_entity_by_id(&moi, "magic_of_incarnum", "Dragon (Incarnum Great Wyrm)");
    assert_eq!(natural_armor_value(inc_gw_ent), Some(28));
    assert!(!has_special_ability(inc_gw_ent, "Frightful Presence"));
    assert!(!has_special_ability(inc_gw_ent, "Crush"));
    assert!(!has_special_ability(inc_gw_ent, "Tail Sweep"));

    // Elementals (4 species x 6 tiers).
    let fire_huge = race_by_id(&mm, "Elemental (Fire Huge)");
    assert_eq!(fire_huge.racial_hd, 16);
    assert_eq!(fire_huge.speed_feet, 60);
    assert_eq!(
        fire_huge.progression_ref,
        Some(MonsterProgressionRef {
            chassis: MonsterChassisKind::ElementalTier,
            species_id: "elemental_fire".to_string(),
            tier_index: 3,
            tier_label: "Huge".to_string(),
        })
    );
    let water_greater_ent = race_entity_by_id(&mm, "mm", "Elemental (Water Greater)");
    assert_eq!(natural_armor_value(water_greater_ent), Some(9));
    assert!(has_special_ability(water_greater_ent, "Vortex (Su)"));

    // All 8 Hydras (5..=12 heads): closed-form HD, NA, Fast Healing, and page citations.
    for heads in 5u32..=12 {
        let id = format!("Hydra ({heads}-Headed)");
        let hydra = race_by_id(&mm, &id);
        assert_eq!(hydra.racial_hd, heads);
        assert_eq!(
            hydra.progression_ref,
            Some(MonsterProgressionRef {
                chassis: MonsterChassisKind::HydraHeads,
                species_id: "hydra".to_string(),
                tier_index: heads,
                tier_label: format!("{heads}-Headed"),
            })
        );
        let ent = race_entity_by_id(&mm, "mm", &id);
        assert_eq!(natural_armor_value(ent), Some(i64::from(heads + 1)));
        assert!(has_special_ability(
            ent,
            &format!("Fast Healing ({})", 10 + heads)
        ));
        let expected_page = if heads <= 7 { "p.155" } else { "p.156" };
        assert!(
            ent.source.contains(expected_page),
            "{id} citation '{}' missing {expected_page}",
            ent.source
        );
    }
}

#[test]
fn compressed_monster_books_spot_check_size_age_summon_tiers_and_advanced_variants() {
    let mm = compile_book_pack("mm");
    let moi = compile_book_pack("magic_of_incarnum");
    let xph = compile_book_pack("expanded_psionics_handbook");
    let tme = compile_book_pack("the_minds_eye");

    // Size-tiered: Animated Object, Centipede, Scorpion, Spider, Shark.
    let anim_tiny_ent = race_entity_by_id(&mm, "mm", "Animated Object (Tiny)");
    assert_eq!(natural_armor_value(anim_tiny_ent), None);
    assert!(!has_special_ability(anim_tiny_ent, "Trample (Ex)"));
    assert!(anim_tiny_ent.source.contains("p.13"));

    let anim_col_ent = race_entity_by_id(&mm, "mm", "Animated Object (Colossal)");
    assert_eq!(natural_armor_value(anim_col_ent), Some(12));
    assert!(has_special_ability(anim_col_ent, "Trample (Ex)"));
    assert!(anim_col_ent.source.contains("p.14"));

    assert!(has_granted_feat(
        race_entity_by_id(&mm, "mm", "Monstrous Centipede (Large)"),
        "weapon_finesse"
    ));
    assert!(!has_granted_feat(
        race_entity_by_id(&mm, "mm", "Monstrous Centipede (Huge)"),
        "weapon_finesse"
    ));
    assert!(has_granted_feat(
        race_entity_by_id(&mm, "mm", "Monstrous Scorpion (Small)"),
        "weapon_finesse"
    ));
    assert!(!has_granted_feat(
        race_entity_by_id(&mm, "mm", "Monstrous Scorpion (Medium)"),
        "weapon_finesse"
    ));
    assert!(has_granted_feat(
        race_entity_by_id(&mm, "mm", "Monstrous Spider (Medium)"),
        "weapon_finesse"
    ));
    assert!(!has_granted_feat(
        race_entity_by_id(&mm, "mm", "Monstrous Spider (Large)"),
        "weapon_finesse"
    ));
    let shark_huge = race_by_id(&mm, "Shark (Huge)");
    assert_eq!(shark_huge.racial_hd, 10);
    assert_eq!(
        shark_huge.progression_ref.as_ref().map(|p| p.chassis),
        Some(MonsterChassisKind::SizeTier)
    );

    // Age-tiered: Arrowhawk, Tojanida, Xorn (including exact scoped/extra effect ordering).
    let ah_elder_ent = race_entity_by_id(&mm, "mm", "Arrowhawk (Elder)");
    assert!(
        matches!(
            (
                effect_index_by_feat(ah_elder_ent, "weapon_focus_(bite)"),
                effect_index_by_tag(ah_elder_ent, "LANG|Auran"),
            ),
            (Some(feat_idx), Some(lang_idx)) if feat_idx < lang_idx
        ),
        "Arrowhawk (Elder) Weapon Focus (Bite) must be present and precede LANG|Auran"
    );
    let toj_adult = race_by_id(&mm, "Tojanida (Adult)");
    assert_eq!(toj_adult.racial_hd, 7);
    assert_eq!(
        toj_adult.progression_ref.as_ref().map(|p| p.chassis),
        Some(MonsterChassisKind::AgeTier)
    );
    let xorn_minor_ent = race_entity_by_id(&mm, "mm", "Xorn (Minor)");
    assert!(!has_granted_feat(xorn_minor_ent, "cleave"));
    let xorn_elder_ent = race_entity_by_id(&mm, "mm", "Xorn (Elder)");
    assert!(
        matches!(
            (
                effect_index_by_feat(xorn_elder_ent, "cleave"),
                effect_index_by_special_ability(xorn_elder_ent, "Burrow 20 ft."),
            ),
            (Some(feat_idx), Some(burrow_idx)) if feat_idx < burrow_idx
        ),
        "Xorn (Elder) Cleave must be present and precede Burrow 20 ft."
    );

    // Summon-tiered: Astral Construct, Ecto Fragment, Soulspark, Midnight Construct.
    let ac9 = race_by_id(&xph, "Astral Construct (9th Level)");
    assert_eq!(ac9.racial_hd, 19);
    assert_eq!(ac9.speed_feet, 50);
    assert_eq!(
        ac9.progression_ref,
        Some(MonsterProgressionRef {
            chassis: MonsterChassisKind::SummonTier,
            species_id: "astral_construct".to_string(),
            tier_index: 8,
            tier_label: "9th Level".to_string(),
        })
    );
    let ef_mote = race_by_id(&tme, "Ecto Fragment (Mote)");
    assert_eq!(ef_mote.racial_hd, 4);
    assert_eq!(ef_mote.traits.damage_reduction.len(), 1);
    assert_eq!(
        ef_mote.progression_ref.as_ref().map(|p| p.chassis),
        Some(MonsterChassisKind::SummonTier)
    );
    let ss_greater = race_by_id(&moi, "Soulspark (Greater)");
    assert_eq!(ss_greater.racial_hd, 8);
    assert_eq!(
        natural_armor_value(race_entity_by_id(
            &moi,
            "magic_of_incarnum",
            "Soulspark (Greater)"
        )),
        Some(4)
    );
    let mc_greater = race_by_id(&moi, "Midnight Construct (Greater)");
    assert_eq!(mc_greater.racial_hd, 16);
    assert_eq!(mc_greater.speed_feet, 50);
    assert_eq!(
        natural_armor_value(race_entity_by_id(
            &moi,
            "magic_of_incarnum",
            "Midnight Construct (Greater)"
        )),
        Some(18)
    );

    // All 7 promoted AdvancedVariant singletons in MM.
    for singleton_id in ADVANCED_VARIANT_SINGLETONS {
        let race = race_by_id(&mm, singleton_id);
        assert_eq!(race.branch_axis, RaceBranchAxis::AdvancedVariant);
        assert!(race.progression_ref.is_none());
        assert!(
            race.species_family.is_some(),
            "AdvancedVariant '{singleton_id}' must keep species_family"
        );
    }
}
