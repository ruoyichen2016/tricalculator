//! Integration tests for structured 2-level ancestry grouping, PF1 Alternate Racial
//! Trait `SlotTree ⊗` stacking & conflict rejection, chronological `Inherited -> Acquired`
//! template validation, and `SAVE_SCHEMA = 3` persistence round-trips.

use pcgen_builder::{
    create_draft, group_progression_tiers, group_races_by_family, level_up_draft,
    load_current_and_verify_bytes, parse_acquired_template_spec, preview_creature_body,
    preview_racial_art_stack, CharacterRepository, CreateRequest, LevelUpRequest,
    NativeSaveEnvelope, SAVE_SCHEMA,
};
use pcgen_core::coords::LensId;
use pcgen_core::creature_body::{
    AbilityRule, AcquiredTemplateStep, HitDieTransform, RaceBranchAxis, TemplateCostModel,
};
use pcgen_core::domain::{
    ClassDefinition, RaceDefinition, RacePlayability, TemplateDefinition, TemplateKind,
};
use pcgen_core::monster_progression::{MonsterChassisKind, MonsterProgressionRef};
use pcgen_core::rule_lens::RuleLens;
use pcgen_core::CompiledRulePack;
use pcgen_import::compile_toml_source;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

fn workspace_root() -> PathBuf {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    match manifest.parent().and_then(|p| p.parent()) {
        Some(root) => root.to_path_buf(),
        None => panic!("expected pcgen-builder under crates/"),
    }
}

fn temp_repo_dir(label: &str) -> PathBuf {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "pcgen-builder-ancestry-{label}-{}-{n}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    if let Err(err) = std::fs::create_dir_all(&dir) {
        panic!("failed to create temp repo dir: {err}");
    }
    dir
}

fn compile_profile(rel: &str) -> CompiledRulePack {
    let path = workspace_root().join(rel);
    match compile_toml_source(&path) {
        Ok(pack) => pack,
        Err(err) => panic!("failed to compile profile {rel}: {err}"),
    }
}

fn add_template_fixtures(pack: &mut CompiledRulePack) {
    let mut half_dragon = TemplateDefinition::new("Half-Dragon (Red)", "Half-Dragon (Red)");
    half_dragon.kind = TemplateKind::Inherited;
    half_dragon.level_adjustment = Some(3);
    half_dragon.cr_adjustment = Some(2);
    half_dragon.type_rewrite = Some("Dragon".to_string());
    half_dragon.requires_living = true;
    half_dragon
        .ability_rules
        .insert("STR".to_string(), AbilityRule::Delta(8));
    pack.templates.insert(half_dragon.id.clone(), half_dragon);

    let mut lich = TemplateDefinition::new("Lich", "Lich");
    lich.kind = TemplateKind::Acquired;
    lich.level_adjustment = Some(4);
    lich.cr_adjustment = Some(2);
    lich.type_rewrite = Some("Undead".to_string());
    lich.requires_living = true;
    lich.ability_rules
        .insert("CON".to_string(), AbilityRule::Nonability);
    lich.ability_rules
        .insert("INT".to_string(), AbilityRule::Delta(2));
    lich.hit_die_transform = HitDieTransform::OverrideAll(12);
    pack.templates.insert(lich.id.clone(), lich);

    let mut ghost = TemplateDefinition::new("Ghost", "Ghost");
    ghost.kind = TemplateKind::Acquired;
    ghost.level_adjustment = Some(5);
    ghost.cr_adjustment = Some(2);
    ghost.type_rewrite = Some("Undead".to_string());
    ghost.requires_living = true;
    ghost
        .ability_rules
        .insert("CON".to_string(), AbilityRule::Nonability);
    ghost
        .ability_rules
        .insert("CHA".to_string(), AbilityRule::Delta(4));
    ghost.hit_die_transform = HitDieTransform::OverrideAll(12);
    pack.templates.insert(ghost.id.clone(), ghost);
}

#[test]
fn group_races_by_family_isolates_dragon_age_tiers_and_prebaked_undead() {
    let pack = compile_profile("data/profiles/wotc_canonical_35e.toml");
    let playable_only = group_races_by_family(&pack, false);

    assert!(playable_only.playable_race_count > 0);
    assert!(
        playable_only.monster_age_tier_count >= 100,
        "expected >= 100 true dragon MonsterAgeTier rows, found {}",
        playable_only.monster_age_tier_count
    );
    assert!(
        playable_only.prebaked_template_count >= 10,
        "expected prebaked undead/template rows isolated, found {}",
        playable_only.prebaked_template_count
    );
    assert!(
        playable_only.non_playable_families.is_empty(),
        "default playable tree must leave non_playable_families empty"
    );

    // Zero MonsterAgeTier or PrebakedTemplate rows may leak into playable_families.
    for family in &playable_only.playable_families {
        for entry in family.all_entries() {
            assert!(
                entry.branch_axis.is_character_lineage(),
                "non-lineage race '{}' ({:?}) leaked into playable family '{}'",
                entry.race_id,
                entry.branch_axis,
                family.family
            );
            assert_eq!(entry.playability, RacePlayability::Playable);
        }
    }

    // Playable families like Elf and Dwarf group their base + subraces cleanly.
    let elf_family = match playable_only
        .playable_families
        .iter()
        .find(|group| group.family.eq_ignore_ascii_case("Elf"))
    {
        Some(group) => group,
        None => panic!("expected Elf species family in playable tree"),
    };
    assert!(elf_family.base.is_some());
    assert!(
        !elf_family.branches.is_empty(),
        "expected Elf family to contain subrace/environmental branches"
    );

    // Opt-in monster view surfaces the isolated Dragon age tiers & PrebakedTemplate rows.
    let with_monsters = group_races_by_family(&pack, true);
    assert!(!with_monsters.non_playable_families.is_empty());
    let has_dragon_tiers = with_monsters.non_playable_families.iter().any(|group| {
        group
            .all_entries()
            .into_iter()
            .any(|entry| entry.branch_axis == RaceBranchAxis::MonsterAgeTier)
    });
    let has_prebaked = with_monsters.non_playable_families.iter().any(|group| {
        group
            .all_entries()
            .into_iter()
            .any(|entry| entry.branch_axis == RaceBranchAxis::PrebakedTemplate)
    });
    assert!(has_dragon_tiers);
    assert!(has_prebaked);
    assert_eq!(with_monsters.advanced_variant_count, 7);
    let prog_groups = with_monsters.progression_groups();
    assert!(
        prog_groups
            .iter()
            .any(|g| g.format_summary()
                == "Black Dragon [true_dragon: 12 tiers, Wyrmling..Great Wyrm]"),
        "expected live Black Dragon parametric progression group in wotc_canonical_35e"
    );
    assert!(
        prog_groups
            .iter()
            .any(|g| g.format_summary() == "Hydra [hydra_heads: 8 tiers, 5-Headed..12-Headed]"),
        "expected live Hydra parametric progression group in wotc_canonical_35e"
    );
}

#[test]
fn pf1_art_stack_preview_and_conflict_rejection_with_schema3_round_trip() {
    let mut pack = compile_profile("data/profiles/pf1_core.toml");
    pack.classes
        .entry("Fighter".to_string())
        .or_insert_with(|| {
            let mut cls = ClassDefinition::new("Fighter", "Fighter");
            cls.hit_die = "d10".to_string();
            cls.max_level = 20;
            cls
        });

    // Disjoint PF1 Human ARTs compose cleanly via SlotTree ⊗.
    let ok_preview = match preview_racial_art_stack(
        &pack,
        "Human",
        &["focused_study".into(), "heart_of_the_fields".into()],
    ) {
        Ok(p) => p,
        Err(err) => panic!("expected compatible Human ART preview: {err}"),
    };
    assert!(ok_preview.compatible);
    assert!(ok_preview.conflicts.is_empty());
    assert_eq!(ok_preview.replaced_slots.len(), 2);
    assert!(ok_preview
        .replaced_slots
        .iter()
        .any(|s| s.as_str() == "traits.bonus_feat"));
    assert!(ok_preview
        .replaced_slots
        .iter()
        .any(|s| s.as_str() == "traits.skilled"));
    assert!(ok_preview
        .final_traits
        .iter()
        .any(|t| t.id == "focused_study" && t.from_art));
    assert!(ok_preview
        .final_traits
        .iter()
        .any(|t| t.id == "heart_of_the_fields" && t.from_art));

    // Overlapping PF1 Human ARTs collide on traits.skilled with exact SlotConflictError.
    let conflict_preview = match preview_racial_art_stack(
        &pack,
        "Human",
        &["heart_of_the_fields".into(), "silver_tongued".into()],
    ) {
        Ok(p) => p,
        Err(err) => panic!("expected structured conflict preview rather than fatal error: {err}"),
    };
    assert!(!conflict_preview.compatible);
    assert!(conflict_preview.conflict_error.is_some());
    assert!(conflict_preview
        .conflicts
        .iter()
        .any(|c| c.path.as_str() == "traits.skilled"));

    // create_draft rejects colliding ARTs before producing a draft.
    let rejected = create_draft(
        &pack,
        &CreateRequest {
            id: "bad-arts".to_string(),
            name: "Bad Arts".to_string(),
            race: "Human".to_string(),
            class_id: "Fighter".to_string(),
            level: 1,
            active_lens_id: Some(LensId::new("pf1_core")),
            racial_trait_patches: vec!["heart_of_the_fields".into(), "silver_tongued".into()],
            ..CreateRequest::default()
        },
    );
    assert!(
        rejected.is_err(),
        "colliding PF1 ARTs must be rejected by create_draft"
    );

    // Compatible ARTs succeed and persist losslessly in SAVE_SCHEMA = 3.
    let draft = match create_draft(
        &pack,
        &CreateRequest {
            id: "valeros-art".to_string(),
            name: "Valeros".to_string(),
            race: "Human".to_string(),
            class_id: "Fighter".to_string(),
            level: 1,
            active_lens_id: Some(LensId::new("pf1_core")),
            racial_trait_patches: vec!["focused_study".into(), "silver_tongued".into()],
            ..CreateRequest::default()
        },
    ) {
        Ok(d) => d,
        Err(err) => panic!("expected compatible ART create_draft to succeed: {err}"),
    };
    assert_eq!(
        draft.racial_trait_patches,
        vec!["focused_study".to_string(), "silver_tongued".to_string()]
    );

    let dir = temp_repo_dir("art-schema3");
    let repo = CharacterRepository::new(dir.clone());
    let env = NativeSaveEnvelope::new(draft.clone(), "fp-pf1", Some("pf1_core".to_string()));
    assert_eq!(env.schema, SAVE_SCHEMA);
    if let Err(err) = repo.save(&env) {
        panic!("save failed: {err}");
    }
    let bytes = match std::fs::read(dir.join("valeros-art.json")) {
        Ok(b) => b,
        Err(err) => panic!("read saved json failed: {err}"),
    };
    let loaded = match load_current_and_verify_bytes(&bytes, &[]) {
        Ok(outcome) => outcome,
        Err(err) => panic!("load_current_and_verify_bytes failed: {err}"),
    };
    assert_eq!(loaded.envelope.schema, SAVE_SCHEMA);
    assert_eq!(
        loaded.envelope.character.racial_trait_patches,
        draft.racial_trait_patches
    );
    let _ = std::fs::remove_dir_all(dir);
}

fn pf1_wizard_template_pack() -> CompiledRulePack {
    let mut pack = compile_profile("data/profiles/pf1_core.toml");
    pack.rule_lenses
        .insert(LensId::new("dnd35"), RuleLens::dnd35());
    pack.classes.entry("Wizard".to_string()).or_insert_with(|| {
        let mut cls = ClassDefinition::new("Wizard", "Wizard");
        cls.hit_die = "d6".to_string();
        cls.max_level = 20;
        cls
    });
    add_template_fixtures(&mut pack);
    pack
}

#[test]
fn chronological_inherited_to_acquired_preview_and_lens_projection() {
    let pack = pf1_wizard_template_pack();

    // Valid chronological order: Half-Dragon (Inherited) -> Lich@11 (Acquired).
    let lich_step = match parse_acquired_template_spec("Lich@11") {
        Ok(step) => step,
        Err(err) => panic!("expected valid acquired template spec: {err}"),
    };
    let pf1_body = match preview_creature_body(
        &pack,
        "Half-Elf",
        &["dual_minded".into()],
        &["Half-Dragon (Red)".into()],
        std::slice::from_ref(&lich_step),
        &RuleLens::pf1_core(),
    ) {
        Ok(preview) => preview,
        Err(err) => panic!("expected valid Inherited -> Acquired preview under PF1: {err}"),
    };
    assert_eq!(pf1_body.creature_type, "Undead");
    assert!(pf1_body
        .augmented_subtypes
        .iter()
        .any(|s| s == "Augmented Humanoid"));
    assert!(pf1_body
        .augmented_subtypes
        .iter()
        .any(|s| s == "Augmented Dragon"));
    assert!(pf1_body.counts_as.iter().any(|c| c == "Elf"));
    assert!(pf1_body.counts_as.iter().any(|c| c == "Human"));
    assert!(pf1_body.nonabilities.iter().any(|s| s == "CON"));
    assert_eq!(pf1_body.hp_ability_override.as_deref(), Some("CHA"));
    assert_eq!(pf1_body.fort_ability_override.as_deref(), Some("CHA"));
    assert_eq!(pf1_body.cost_model, TemplateCostModel::CrAdjustment);
    assert_eq!(pf1_body.cr_adjustment, Some(4));
    assert_eq!(pf1_body.level_adjustment, None);

    // Under D&D 3.5e lens, Undead gets 0-CON-HP (no CHA override) and LA cost model.
    let d35_body = match preview_creature_body(
        &pack,
        "Half-Elf",
        &["dual_minded".into()],
        &["Half-Dragon (Red)".into()],
        std::slice::from_ref(&lich_step),
        &RuleLens::dnd35(),
    ) {
        Ok(preview) => preview,
        Err(err) => panic!("expected valid Inherited -> Acquired preview under 3.5e: {err}"),
    };
    assert_eq!(d35_body.hp_ability_override, None);
    assert_eq!(d35_body.fort_ability_override, None);
    assert_eq!(d35_body.cost_model, TemplateCostModel::LevelAdjustment);
    assert_eq!(d35_body.level_adjustment, Some(7));

    // Reject Inherited template scheduled as Acquired.
    let bad_inherited = preview_creature_body(
        &pack,
        "Human",
        &[],
        &[],
        &[AcquiredTemplateStep {
            template_id: "Half-Dragon (Red)".to_string(),
            acquired_at_level: 5,
        }],
        &RuleLens::dnd35(),
    );
    assert!(
        bad_inherited.is_err(),
        "Inherited template cannot be applied in acquired_templates"
    );

    // Reject Acquired template placed in inherited_templates.
    let bad_acquired = preview_creature_body(
        &pack,
        "Human",
        &[],
        &["Lich".to_string()],
        &[],
        &RuleLens::dnd35(),
    );
    assert!(
        bad_acquired.is_err(),
        "Acquired template cannot be placed in inherited_templates"
    );

    // Reject requires_living violation when stacking Ghost@12 after Lich@11.
    let nonliving_violation = preview_creature_body(
        &pack,
        "Human",
        &[],
        &[],
        &[
            AcquiredTemplateStep {
                template_id: "Lich".to_string(),
                acquired_at_level: 11,
            },
            AcquiredTemplateStep {
                template_id: "Ghost".to_string(),
                acquired_at_level: 12,
            },
        ],
        &RuleLens::dnd35(),
    );
    assert!(
        nonliving_violation.is_err(),
        "Ghost@12 after Lich@11 must fail requires_living check"
    );
}

#[test]
fn level_up_acquired_template_bounds_and_schema3_round_trip() {
    let pack = pf1_wizard_template_pack();

    // Create level-10 Wizard and acquire Lich at level 11 via level_up_draft + SAVE_SCHEMA = 3 round-trip.
    let mut draft = match create_draft(
        &pack,
        &CreateRequest {
            id: "szass-tam".to_string(),
            name: "Szass Tam".to_string(),
            race: "Human".to_string(),
            class_id: "Wizard".to_string(),
            level: 10,
            active_lens_id: Some(LensId::new("pf1_core")),
            templates: vec!["Half-Dragon (Red)".to_string()],
            ..CreateRequest::default()
        },
    ) {
        Ok(d) => d,
        Err(err) => panic!("expected level 10 Wizard creation to succeed: {err}"),
    };

    // Trying to acquire Lich@12 while leveling to 11 fails level-bounds check.
    let future_err = level_up_draft(
        &pack,
        &mut draft,
        &LevelUpRequest {
            class_id: "Wizard".to_string(),
            acquired_templates: vec![AcquiredTemplateStep {
                template_id: "Lich".to_string(),
                acquired_at_level: 12,
            }],
            ..LevelUpRequest::default()
        },
    );
    assert!(future_err.is_err());
    assert_eq!(draft.total_level(), 10);

    // Acquiring Lich@11 at level 11 succeeds and round-trips through SAVE_SCHEMA = 3.
    if let Err(err) = level_up_draft(
        &pack,
        &mut draft,
        &LevelUpRequest {
            class_id: "Wizard".to_string(),
            acquired_templates: vec![AcquiredTemplateStep {
                template_id: "Lich".to_string(),
                acquired_at_level: 11,
            }],
            ..LevelUpRequest::default()
        },
    ) {
        panic!("expected Lich@11 level-up to succeed: {err}");
    }
    assert_eq!(draft.total_level(), 11);
    assert_eq!(draft.acquired_templates.len(), 1);
    assert_eq!(draft.acquired_templates[0].template_id, "Lich");
    assert_eq!(draft.acquired_templates[0].acquired_at_level, 11);

    let dir = temp_repo_dir("acquired-schema3");
    let repo = CharacterRepository::new(dir.clone());
    let env = NativeSaveEnvelope::new(draft.clone(), "fp-pf1", Some("pf1_core".to_string()));
    if let Err(err) = repo.save(&env) {
        panic!("save failed: {err}");
    }
    let bytes = match std::fs::read(dir.join("szass-tam.json")) {
        Ok(b) => b,
        Err(err) => panic!("read failed: {err}"),
    };
    let outcome = match load_current_and_verify_bytes(&bytes, &[]) {
        Ok(o) => o,
        Err(err) => panic!("load failed: {err}"),
    };
    assert_eq!(outcome.envelope.schema, SAVE_SCHEMA);
    assert_eq!(
        outcome.envelope.character.acquired_templates,
        draft.acquired_templates
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn group_races_by_family_synthetic_separates_non_playable_axes() {
    let mut pack = CompiledRulePack::default();

    let elf = RaceDefinition::new("Elf", "Elf");
    pack.races.insert("Elf".to_string(), elf);

    let mut sun_elf = RaceDefinition::new("Sun Elf", "Sun Elf");
    sun_elf.species_family = Some("Elf".to_string());
    sun_elf.branch_axis = RaceBranchAxis::Subrace;
    pack.races.insert("Sun Elf".to_string(), sun_elf);

    let mut arctic_elf = RaceDefinition::new("Arctic Elf", "Arctic Elf");
    arctic_elf.species_family = Some("Elf".to_string());
    arctic_elf.branch_axis = RaceBranchAxis::Environmental;
    pack.races.insert("Arctic Elf".to_string(), arctic_elf);

    let mut dragon = RaceDefinition::new("Black Dragon (Wyrmling)", "Black Dragon (Wyrmling)");
    dragon.species_family = Some("Dragon".to_string());
    dragon.branch_axis = RaceBranchAxis::MonsterAgeTier;
    dragon.playability = RacePlayability::Playable;
    pack.races.insert(dragon.id.clone(), dragon);

    let mut skel = RaceDefinition::new("Human Warrior Skeleton", "Human Warrior Skeleton");
    skel.species_family = Some("Human".to_string());
    skel.branch_axis = RaceBranchAxis::PrebakedTemplate;
    skel.playability = RacePlayability::NonPlayable;
    pack.races.insert(skel.id.clone(), skel);

    let playable = group_races_by_family(&pack, false);
    assert_eq!(playable.playable_race_count, 3);
    assert_eq!(playable.non_playable_race_count, 2);
    assert_eq!(playable.monster_age_tier_count, 1);
    assert_eq!(playable.prebaked_template_count, 1);
    assert_eq!(playable.playable_families.len(), 1);
    assert_eq!(playable.playable_families[0].family, "Elf");
    assert_eq!(playable.playable_families[0].branches.len(), 2);
}

#[test]
fn group_races_by_family_propagates_progression_ref_and_isolates_advanced_variant() {
    let mut pack = CompiledRulePack::default();

    let elf = RaceDefinition::new("Elf", "Elf");
    pack.races.insert(elf.id.clone(), elf);

    for (idx, label, hd, playability) in [
        (0u32, "Wyrmling", 4u32, RacePlayability::Playable),
        (5u32, "Adult", 19u32, RacePlayability::NonPlayable),
        (11u32, "Great Wyrm", 37u32, RacePlayability::NonPlayable),
    ] {
        let mut dragon = RaceDefinition::new(
            format!("Dragon (Black {label})"),
            format!("Black Dragon, {label}"),
        );
        dragon.species_family = Some("Dragon".to_string());
        dragon.branch_axis = RaceBranchAxis::MonsterAgeTier;
        dragon.playability = playability;
        dragon.racial_hd = hd;
        dragon.progression_ref = Some(MonsterProgressionRef {
            chassis: MonsterChassisKind::TrueDragon,
            species_id: "dragon_black".to_string(),
            tier_index: idx,
            tier_label: label.to_string(),
        });
        pack.races.insert(dragon.id.clone(), dragon);
    }

    for (heads, word) in [(5u32, "Five"), (12u32, "Twelve")] {
        let mut hydra = RaceDefinition::new(
            format!("Hydra ({heads}-Headed)"),
            format!("{word}-Headed Hydra"),
        );
        hydra.species_family = Some("Hydra".to_string());
        hydra.branch_axis = RaceBranchAxis::MonsterAgeTier;
        hydra.playability = RacePlayability::NonPlayable;
        hydra.racial_hd = heads;
        hydra.progression_ref = Some(MonsterProgressionRef {
            chassis: MonsterChassisKind::HydraHeads,
            species_id: "hydra".to_string(),
            tier_index: heads,
            tier_label: format!("{heads}-Headed"),
        });
        pack.races.insert(hydra.id.clone(), hydra);
    }

    let mut barghest = RaceDefinition::new("Greater Barghest", "Greater Barghest");
    barghest.species_family = Some("Barghest".to_string());
    barghest.branch_axis = RaceBranchAxis::AdvancedVariant;
    barghest.playability = RacePlayability::Playable;
    barghest.racial_hd = 9;
    pack.races.insert(barghest.id.clone(), barghest);

    let mut wraith = RaceDefinition::new("Dread Wraith", "Dread Wraith");
    wraith.species_family = Some("Wraith".to_string());
    wraith.branch_axis = RaceBranchAxis::AdvancedVariant;
    wraith.playability = RacePlayability::NonPlayable;
    wraith.racial_hd = 16;
    pack.races.insert(wraith.id.clone(), wraith);

    // Default playable tree isolates both MonsterAgeTier and AdvancedVariant.
    let playable = group_races_by_family(&pack, false);
    assert_eq!(playable.playable_race_count, 1);
    assert_eq!(playable.non_playable_race_count, 7);
    assert_eq!(playable.monster_age_tier_count, 5);
    assert_eq!(playable.advanced_variant_count, 2);
    assert!(playable.non_playable_families.is_empty());
    assert!(playable.progression_groups().is_empty());
    assert_eq!(playable.playable_families.len(), 1);
    assert_eq!(playable.playable_families[0].family, "Elf");

    // Opt-in monster view propagates progression_ref, orders tiers canonically, and surfaces AdvancedVariant.
    let with_monsters = group_races_by_family(&pack, true);
    assert_eq!(with_monsters.advanced_variant_count, 2);
    let dragon_family = match with_monsters
        .non_playable_families
        .iter()
        .find(|g| g.family == "Dragon")
    {
        Some(g) => g,
        None => panic!("expected Dragon family in non_playable_families"),
    };
    let tier_labels: Vec<&str> = dragon_family
        .branches
        .iter()
        .filter_map(|e| e.progression_ref.as_ref().map(|p| p.tier_label.as_str()))
        .collect();
    assert_eq!(tier_labels, vec!["Wyrmling", "Adult", "Great Wyrm"]);

    let prog_groups = with_monsters.progression_groups();
    assert_eq!(prog_groups.len(), 2);
    assert_eq!(
        prog_groups[0].format_summary(),
        "Black Dragon [true_dragon: 3 tiers, Wyrmling..Great Wyrm]"
    );
    assert_eq!(prog_groups[0].min_racial_hd, 4);
    assert_eq!(prog_groups[0].max_racial_hd, 37);
    assert_eq!(
        prog_groups[1].format_summary(),
        "Hydra [hydra_heads: 2 tiers, 5-Headed..12-Headed]"
    );
    assert_eq!(
        group_progression_tiers(dragon_family.all_entries()).len(),
        1
    );

    let advanced_ids: Vec<&str> = with_monsters
        .non_playable_families
        .iter()
        .flat_map(|g| g.all_entries())
        .filter(|e| e.branch_axis == RaceBranchAxis::AdvancedVariant)
        .map(|e| e.race_id.as_str())
        .collect();
    assert!(advanced_ids.contains(&"Greater Barghest"));
    assert!(advanced_ids.contains(&"Dread Wraith"));
}
