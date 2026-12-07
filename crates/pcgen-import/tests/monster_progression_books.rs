//! Integration tests for compile-time parametric monster expansion (`[[true_dragons]]`,
//! `[[tiered_species]]`, `[[parametric_species]]`) in `pcgen-import`, including validation
//! error guards and exact 1:1 field-by-field parity against real compiled Monster Manual entries.

use pcgen_core::{
    EntityCategory, EntityId, MonsterChassisKind, MonsterProgressionRef, RaceBranchAxis,
    RaceDefinition,
};
use pcgen_import::books::{compile_toml_source, read_book_manifest_with_modules};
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
