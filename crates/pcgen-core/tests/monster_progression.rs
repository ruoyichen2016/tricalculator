//! Integration tests for parametric monster progression chassis algebra,
//! True Dragon 12-age projection (3.5e & PF1e), tiered species & Hydra expanders,
//! `MonsterAdvancement` with strict `Nonability` preservation, `RaceBranchAxis::AdvancedVariant`,
//! and exhaustive `CanonicalHash` sensitivity.

use pcgen_core::creature_body::{
    resolve_creature_body, AbilityRule, RaceBranchAxis, TemplateCostModel,
};
use pcgen_core::domain::{RaceDefinition, RacePlayability};
use pcgen_core::fingerprint::{
    compiled_pack_kernel_fingerprint, creature_body_fingerprint,
    monster_progression_ref_fingerprint, race_ancestry_fingerprint,
};
use pcgen_core::monster_progression::{
    apply_monster_advancement, dragon_hd, dragon_natural_armor, dragon_natural_attacks_for_size,
    dragon_projection_for_lens, expand_parametric_hydra, expand_parametric_species,
    expand_tiered_species, expand_true_dragon_species, hydra_head_word,
    size_advancement_step_deltas, step_natural_attack_damage, DragonAgeEffect, DragonAgeTierSpec,
    MonsterAdvancement, MonsterChassisKind, MonsterProgressionRef, MonsterTierEntry,
    ParametricHydraSpec, ParametricSpeciesSpec, TierScopedEffect, TieredSpeciesSpec,
    TrueDragonChassis, TrueDragonSpeciesSpec, DRAGON_AGE_CATEGORIES,
};
use pcgen_core::rule_lens::RuleLens;
use pcgen_core::rules::{
    DamageReduction, Effect, EffectAction, EffectPhase, Modifier, ModifierOperation, NaturalAttack,
    Provenance,
};
use pcgen_core::{CompiledRulePack, Rational};
use std::collections::BTreeMap;

fn sa_effect(name: &str, source: &str, reason: &str) -> Effect {
    Effect {
        phase: EffectPhase::Race,
        condition: None,
        action: EffectAction::GrantSpecialAbility {
            name: name.to_string(),
        },
        source: Provenance::new(source, reason),
    }
}

fn skill_effect(skill: &str, bonus: i64, source: &str, reason: &str) -> Effect {
    let prov = Provenance::new(source, reason);
    Effect {
        phase: EffectPhase::Race,
        condition: None,
        action: EffectAction::Modify {
            modifier: Modifier {
                target: format!("SKILL.{skill}"),
                operation: ModifierOperation::Add,
                value: Rational::from_integer(bonus),
                bonus_type: Some("Racial".to_string()),
                stack_key: None,
                condition: None,
                source: prov.clone(),
            },
        },
        source: prov,
    }
}

fn sample_black_dragon_spec() -> TrueDragonSpeciesSpec {
    let sizes = ["T", "S", "M", "M", "L", "L", "H", "H", "H", "H", "G", "G"];
    let tiers: Vec<DragonAgeTierSpec> = sizes
        .iter()
        .enumerate()
        .map(|(idx, &sz)| {
            let (playability, level_adjustment) = match idx {
                0..=2 => (RacePlayability::Playable, Some(3)),
                3 => (RacePlayability::Playable, Some(4)),
                _ => (RacePlayability::NonPlayable, None),
            };
            let damage_reduction = match idx {
                4 | 5 => vec![DamageReduction {
                    value: "5/magic".to_string(),
                    condition: None,
                }],
                6 | 7 => vec![DamageReduction {
                    value: "10/magic".to_string(),
                    condition: None,
                }],
                8 | 9 => vec![DamageReduction {
                    value: "15/magic".to_string(),
                    condition: None,
                }],
                10 | 11 => vec![DamageReduction {
                    value: "20/magic".to_string(),
                    condition: None,
                }],
                _ => Vec::new(),
            };
            DragonAgeTierSpec {
                id: None,
                name: None,
                size: sz.to_string(),
                racial_hd: None,
                natural_armor: None,
                speed_feet: None,
                playability,
                level_adjustment,
                page: None,
                summary: format!("Black dragon age {idx}"),
                ability_adjustments: BTreeMap::from([("CON".to_string(), 2 + (idx as i32))]),
                damage_reduction,
                extra_effects: Vec::new(),
                requirements: Vec::new(),
            }
        })
        .collect();

    TrueDragonSpeciesSpec {
        species_id: "dragon_black".to_string(),
        species_name: "Black Dragon".to_string(),
        id_prefix: "Dragon (Black ".to_string(),
        species_family: "Dragon".to_string(),
        counts_as: vec!["Dragon".to_string()],
        creature_type: "Dragon".to_string(),
        subtypes: vec!["Water".to_string()],
        speed_feet: 60,
        vision: vec![
            "Blindsense (60 ft.)".to_string(),
            "Darkvision (120 ft.)".to_string(),
            "Low-Light".to_string(),
        ],
        base_hd: 4,
        racial_hit_die: 12,
        emit_standard_dragon_traits: true,
        natural_armor_reason: None,
        page: Some(71),
        source_book: Some("Monster Manual".to_string()),
        base_effects: vec![
            sa_effect("Immunity to Acid", "{source}", "Dragon immunity"),
            sa_effect("Immunity to Paralysis", "{source}", "Dragon immunity"),
            sa_effect("Immunity to Sleep", "{source}", "Dragon immunity"),
            sa_effect("Water Breathing", "{source}", "Dragon ability"),
        ],
        age_effects: vec![DragonAgeEffect {
            min_age_index: 5,
            max_age_index: None,
            effect: sa_effect("Corrupt Water", "{source}", "Dragon ability"),
        }],
        tiers,
    }
}

#[test]
fn true_dragon_chassis_formulas_attacks_and_lens_projections() {
    assert_eq!(DRAGON_AGE_CATEGORIES.len(), 12);
    assert_eq!(TrueDragonChassis::age_categories()[0], "Wyrmling");
    assert_eq!(TrueDragonChassis::age_categories()[11], "Great Wyrm");

    for age_idx in 0..12u32 {
        let hd = dragon_hd(4, age_idx);
        assert_eq!(hd, 4 + 3 * age_idx);
        assert_eq!(TrueDragonChassis::hd(4, age_idx), hd);
        assert_eq!(dragon_natural_armor(hd), (hd - 1) as i32);
        assert_eq!(TrueDragonChassis::natural_armor(hd), (hd - 1) as i32);
    }

    // Natural attack suite scaling across all canonical dragon sizes.
    let tiny = dragon_natural_attacks_for_size("T");
    assert_eq!(tiny.len(), 2);
    assert_eq!(
        (tiny[0].name.as_str(), tiny[0].damage.as_str()),
        ("Bite", "1d4")
    );
    assert_eq!(
        (
            tiny[1].name.as_str(),
            tiny[1].count,
            tiny[1].damage.as_str()
        ),
        ("Claw", 2, "1d3")
    );

    let small = dragon_natural_attacks_for_size("S");
    assert_eq!(small.len(), 2);
    assert_eq!(small[0].damage, "1d6");
    assert_eq!(small[1].damage, "1d4");

    let medium = dragon_natural_attacks_for_size("M");
    assert_eq!(medium.len(), 3);
    assert_eq!(
        (
            medium[2].name.as_str(),
            medium[2].count,
            medium[2].damage.as_str()
        ),
        ("Wing", 2, "1d4")
    );

    let large = dragon_natural_attacks_for_size("L");
    assert_eq!(large.len(), 4);
    assert_eq!(
        (large[3].name.as_str(), large[3].damage.as_str()),
        ("Tail Slap", "1d8")
    );

    let huge = dragon_natural_attacks_for_size("H");
    assert_eq!(huge.len(), 5);
    assert_eq!(
        (huge[4].name.as_str(), huge[4].damage.as_str()),
        ("Crush", "2d8")
    );

    let garg = dragon_natural_attacks_for_size("G");
    assert_eq!(garg.len(), 6);
    assert_eq!(
        (garg[5].name.as_str(), garg[5].damage.as_str()),
        ("Tail Sweep", "2d6")
    );

    let col = dragon_natural_attacks_for_size("C");
    assert_eq!(col.len(), 6);
    assert_eq!(col[0].damage, "4d8");
    assert_eq!(col[5].damage, "2d8");

    // 3.5e vs PF1e lens projection comparison.
    let spec = sample_black_dragon_spec();
    let Ok(wyrmling_35) = dragon_projection_for_lens(&spec, 0, &RuleLens::dnd35()) else {
        panic!("expected 3.5e Wyrmling projection");
    };
    let Ok(wyrmling_pf1) = dragon_projection_for_lens(&spec, 0, &RuleLens::pf1_core()) else {
        panic!("expected PF1e Wyrmling projection");
    };
    assert_eq!(wyrmling_35.racial_hd, 4);
    assert_eq!(wyrmling_35.cost_model, TemplateCostModel::LevelAdjustment);
    assert_eq!(wyrmling_35.level_adjustment, Some(3));
    assert_eq!(wyrmling_35.contest_size_modifier, -8);
    assert!(!wyrmling_35.has_frightful_presence);
    assert!(!wyrmling_35.is_pf1);

    assert_eq!(wyrmling_pf1.racial_hd, 4);
    assert_eq!(wyrmling_pf1.cost_model, TemplateCostModel::CrAdjustment);
    assert_eq!(wyrmling_pf1.level_adjustment, None);
    assert_eq!(wyrmling_pf1.contest_size_modifier, -2);
    assert!(wyrmling_pf1.is_pf1);

    // Great Wyrm (age_index = 11): +3 HD/age in 3.5e (37 HD) vs +2 HD/age in PF1e (26 HD).
    let Ok(gw_35) = TrueDragonChassis::project_for_lens(&spec, 11, &RuleLens::dnd35()) else {
        panic!("expected 3.5e Great Wyrm projection");
    };
    let Ok(gw_pf1) = TrueDragonChassis::project_for_lens(&spec, 11, &RuleLens::pf1_core()) else {
        panic!("expected PF1e Great Wyrm projection");
    };
    assert_eq!(gw_35.racial_hd, 37);
    assert_eq!(gw_pf1.racial_hd, 26);
    assert_eq!(gw_35.natural_armor, 36);
    assert_eq!(gw_pf1.natural_armor, 36);
    assert!(gw_35.has_frightful_presence && gw_35.has_crush && gw_35.has_tail_sweep);
    assert_eq!(gw_35.contest_size_modifier, 12);
    assert_eq!(gw_pf1.contest_size_modifier, 4);
    assert!(dragon_projection_for_lens(&spec, 12, &RuleLens::dnd35()).is_err());
}

#[test]
fn expand_true_dragon_species_produces_12_canonical_rows_and_rejects_short_specs() {
    let spec = sample_black_dragon_spec();
    let Ok(rows) = expand_true_dragon_species(&spec) else {
        panic!("expected 12 expanded dragon rows");
    };
    assert_eq!(rows.len(), 12);

    assert_eq!(rows[0].race.id, "Dragon (Black Wyrmling)");
    assert_eq!(rows[0].race.name, "Black Dragon, Wyrmling");
    assert_eq!(rows[0].race.racial_hd, 4);
    assert_eq!(rows[0].race.racial_hit_die, Some(12));
    assert_eq!(rows[0].race.branch_axis, RaceBranchAxis::MonsterAgeTier);
    assert_eq!(rows[0].race.playability, RacePlayability::Playable);
    assert_eq!(rows[0].race.level_adjustment, Some(3));
    assert_eq!(
        rows[0].progression_ref,
        MonsterProgressionRef {
            chassis: MonsterChassisKind::TrueDragon,
            species_id: "dragon_black".to_string(),
            tier_index: 0,
            tier_label: "Wyrmling".to_string(),
        }
    );
    assert_eq!(
        rows[0].race.progression_ref,
        Some(rows[0].progression_ref.clone())
    );

    // Great Wyrm carries NA +36, base effects, Corrupt Water (age >= 5), FP, Crush, Tail Sweep.
    let gw = &rows[11];
    assert_eq!(gw.race.id, "Dragon (Black Great Wyrm)");
    assert_eq!(gw.race.racial_hd, 37);
    assert_eq!(gw.progression_ref.tier_index, 11);
    assert_eq!(gw.progression_ref.tier_label, "Great Wyrm");
    let ability_names: Vec<&str> = gw
        .effects
        .iter()
        .filter_map(|e| match &e.action {
            EffectAction::GrantSpecialAbility { name } => Some(name.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        ability_names,
        vec![
            "Immunity to Acid",
            "Immunity to Paralysis",
            "Immunity to Sleep",
            "Water Breathing",
            "Corrupt Water",
            "Frightful Presence",
            "Crush",
            "Tail Sweep",
        ]
    );

    // Reject a dragon spec missing age categories.
    let mut short_spec = spec;
    short_spec.tiers.pop();
    assert!(expand_true_dragon_species(&short_spec).is_err());
}

#[test]
fn tiered_species_expander_produces_exact_rows() {
    let vermin = TieredSpeciesSpec {
        species_id: "monstrous_centipede".to_string(),
        species_family: "Monstrous Centipede".to_string(),
        chassis: MonsterChassisKind::SizeTier,
        creature_type: "Vermin".to_string(),
        subtypes: Vec::new(),
        counts_as: vec!["Monstrous Centipede".to_string()],
        speed_feet: 40,
        racial_hit_die: 8,
        vision: vec!["Darkvision (60 ft.)".to_string()],
        natural_armor_reason: Some("{name} natural armor".to_string()),
        page: Some(287),
        source_book: Some("Monster Manual".to_string()),
        base_effects: vec![skill_effect(
            "Climb",
            8,
            "{source}",
            "{name} racial skill bonus",
        )],
        scoped_effects: vec![TierScopedEffect {
            min_tier: 0,
            max_tier: Some(0),
            effect: sa_effect("Weapon Finesse (B)", "{source}", "{name} bonus feat"),
        }],
        post_effects: vec![sa_effect("Poison", "{source}", "{name} special ability")],
        tiers: vec![
            MonsterTierEntry {
                id: "Monstrous Centipede (Tiny)".to_string(),
                name: "Monstrous Centipede, Tiny".to_string(),
                tier_label: "Tiny".to_string(),
                size: "T".to_string(),
                racial_hd: 1,
                racial_hit_die: None,
                speed_feet: Some(20),
                vision: None,
                subtypes: None,
                natural_armor: None,
                playability: RacePlayability::NonPlayable,
                level_adjustment: None,
                page: None,
                summary: "Tiny vermin".to_string(),
                ability_adjustments: BTreeMap::from([
                    ("STR".to_string(), -9),
                    ("DEX".to_string(), 4),
                ]),
                damage_reduction: Vec::new(),
                extra_effects: Vec::new(),
                requirements: Vec::new(),
            },
            MonsterTierEntry {
                id: "Monstrous Centipede (Huge)".to_string(),
                name: "Monstrous Centipede, Huge".to_string(),
                tier_label: "Huge".to_string(),
                size: "H".to_string(),
                racial_hd: 6,
                racial_hit_die: None,
                speed_feet: None,
                vision: None,
                subtypes: None,
                natural_armor: Some(6),
                playability: RacePlayability::NonPlayable,
                level_adjustment: None,
                page: None,
                summary: "Huge vermin".to_string(),
                ability_adjustments: BTreeMap::from([
                    ("STR".to_string(), 6),
                    ("DEX".to_string(), 4),
                ]),
                damage_reduction: Vec::new(),
                extra_effects: Vec::new(),
                requirements: Vec::new(),
            },
        ],
    };

    let Ok(vermin_rows) = expand_tiered_species(&vermin) else {
        panic!("expected expanded tiered species");
    };
    assert_eq!(vermin_rows.len(), 2);
    assert_eq!(vermin_rows[0].race.speed_feet, 20);
    assert_eq!(vermin_rows[0].effects.len(), 3);
    assert_eq!(
        vermin_rows[0].effects[0].source.source,
        "Monster Manual, p.287"
    );
    assert_eq!(
        vermin_rows[0].effects[0].source.reason,
        "Monstrous Centipede, Tiny racial skill bonus"
    );
    assert_eq!(vermin_rows[1].race.speed_feet, 40);
    assert_eq!(vermin_rows[1].effects.len(), 3);
    assert_eq!(
        vermin_rows[1].effects[0].source.reason,
        "Monstrous Centipede, Huge natural armor"
    );
}

#[test]
fn parametric_hydra_expander_produces_8_exact_rows() {
    assert_eq!(hydra_head_word(5), "Five");
    assert_eq!(hydra_head_word(12), "Twelve");
    let hydra = ParametricHydraSpec {
        species_id: "hydra".to_string(),
        species_family: "Hydra".to_string(),
        counts_as: vec!["Hydra".to_string()],
        creature_type: "Magical Beast".to_string(),
        subtypes: Vec::new(),
        size: "H".to_string(),
        speed_feet: 20,
        racial_hit_die: 10,
        vision: vec![
            "Darkvision (60 ft.)".to_string(),
            "Low-Light".to_string(),
            "Scent".to_string(),
        ],
        min_heads: 5,
        max_heads: 12,
        base_str_delta: 6,
        natural_armor_offset: 1,
        fast_healing_base: 10,
        playability: RacePlayability::NonPlayable,
        level_adjustment: None,
        natural_armor_reason: None,
        fast_healing_reason: None,
        page: Some(155),
        source_book: Some("Monster Manual".to_string()),
        base_ability_adjustments: BTreeMap::from([
            ("DEX".to_string(), 2),
            ("CON".to_string(), 10),
            ("INT".to_string(), -8),
            ("CHA".to_string(), -2),
        ]),
        page_by_heads: BTreeMap::from([(8, 156), (9, 156), (10, 156), (11, 156), (12, 156)]),
        summary_overrides: BTreeMap::new(),
        base_effects: vec![
            skill_effect("Listen", 2, "{source}", "Multiple heads racial bonus"),
            skill_effect("Spot", 2, "{source}", "Multiple heads racial bonus"),
        ],
        post_effects: vec![sa_effect("Scent", "{source}", "Hydra special quality")],
    };
    let Ok(hydras) = expand_parametric_species(&ParametricSpeciesSpec::Hydra(hydra.clone())) else {
        panic!("expected 8 hydra rows");
    };
    assert_eq!(hydras.len(), 8);
    assert_eq!(hydras[0].race.id, "Hydra (5-Headed)");
    assert_eq!(hydras[0].race.name, "Five-Headed Hydra");
    assert_eq!(hydras[0].race.racial_hd, 5);
    assert_eq!(hydras[0].race.ability_adjustments.get("STR"), Some(&6));
    assert_eq!(hydras[0].page, Some(155));
    assert_eq!(
        hydras[0].effects[0].source.reason,
        "Five-headed hydra natural armor"
    );
    assert_eq!(
        hydras[0].effects[3].action,
        EffectAction::GrantSpecialAbility {
            name: "Fast Healing (15)".to_string()
        }
    );

    assert_eq!(hydras[7].race.id, "Hydra (12-Headed)");
    assert_eq!(hydras[7].race.name, "Twelve-Headed Hydra");
    assert_eq!(hydras[7].race.racial_hd, 12);
    assert_eq!(hydras[7].race.ability_adjustments.get("STR"), Some(&12));
    assert_eq!(hydras[7].page, Some(156));
    assert_eq!(hydras[7].effects[0].source.source, "Monster Manual, p.156");
    assert_eq!(
        hydras[7].effects[3].action,
        EffectAction::GrantSpecialAbility {
            name: "Fast Healing (22)".to_string()
        }
    );
    assert_eq!(
        hydras[7].progression_ref.chassis,
        MonsterChassisKind::HydraHeads
    );
    assert_eq!(hydras[7].progression_ref.tier_index, 12);

    let mut bad_hydra = hydra;
    bad_hydra.min_heads = 10;
    bad_hydra.max_heads = 5;
    assert!(expand_parametric_hydra(&bad_hydra).is_err());
}

#[test]
fn monster_advancement_scales_stats_preserves_nonabilities_and_rejects_shrink() {
    // Living Medium beast with 4 RHD and 1d8 Bite -> advance to 12 RHD + 2 size steps (Huge).
    let mut beast = RaceDefinition::new("Dire Wolf", "Dire Wolf");
    beast.size = "M".to_string();
    beast.racial_hd = 4;
    beast.racial_hit_die = Some(8);
    beast.traits.race_type = Some("Animal".to_string());
    beast.ability_adjustments = BTreeMap::from([
        ("STR".to_string(), 4),
        ("DEX".to_string(), 2),
        ("CON".to_string(), 2),
    ]);
    beast.traits.natural_attacks.push(NaturalAttack {
        name: "Bite".to_string(),
        count: 1,
        damage: "1d8".to_string(),
        types: vec!["Natural".to_string(), "Melee".to_string()],
        special_property: None,
    });

    let lens35 = RuleLens::dnd35();
    let Ok(base_body) = resolve_creature_body(&beast, &[], &[], &[], &lens35) else {
        panic!("expected base creature body");
    };
    let adv = MonsterAdvancement {
        target_racial_hd: 12,
        size_steps: 2,
    };
    let Ok(huge_body) = apply_monster_advancement(&base_body, &adv, &lens35) else {
        panic!("expected valid monster advancement");
    };
    // Medium->Large (+8 STR, -2 DEX, +4 CON, +2 NA) + Large->Huge (+8 STR, -2 DEX, +4 CON, +3 NA)
    let m_to_l = size_advancement_step_deltas(4);
    let l_to_h = size_advancement_step_deltas(5);
    assert_eq!(
        (
            m_to_l.str_delta,
            m_to_l.dex_delta,
            m_to_l.con_delta,
            m_to_l.natural_armor_delta
        ),
        (8, -2, 4, 2)
    );
    assert_eq!(
        (
            l_to_h.str_delta,
            l_to_h.dex_delta,
            l_to_h.con_delta,
            l_to_h.natural_armor_delta
        ),
        (8, -2, 4, 3)
    );

    assert_eq!(huge_body.racial_hd, 12);
    assert_eq!(huge_body.size, "Huge");
    assert_eq!(huge_body.size_rank, 6);
    assert_eq!(huge_body.ability_deltas.get("STR"), Some(&20)); // 4 + 16
    assert_eq!(huge_body.ability_deltas.get("DEX"), Some(&-2)); // 2 - 4
    assert_eq!(huge_body.ability_deltas.get("CON"), Some(&10)); // 2 + 8
    assert_eq!(huge_body.natural_armor_bonus, 5); // 2 + 3
    assert_eq!(huge_body.space_feet.as_deref(), Some("15 ft."));
    assert_eq!(huge_body.reach_feet, Some(15));
    assert_eq!(huge_body.natural_attacks[0].damage, "3d6"); // 1d8 -> 2d6 -> 3d6
    assert_eq!(step_natural_attack_damage("1d6", 2), "2d6");

    // Reject HD shrinking and negative size steps.
    let shrink_hd = MonsterAdvancement {
        target_racial_hd: 3,
        size_steps: 0,
    };
    assert!(apply_monster_advancement(&base_body, &shrink_hd, &lens35).is_err());
    let shrink_size = MonsterAdvancement {
        target_racial_hd: 6,
        size_steps: -1,
    };
    assert!(apply_monster_advancement(&base_body, &shrink_size, &lens35).is_err());

    // Undead / Mindless Construct Nonability preservation!
    let mut mindless_undead = RaceDefinition::new("Skeleton", "Skeleton");
    mindless_undead.size = "M".to_string();
    mindless_undead.racial_hd = 2;
    mindless_undead.racial_hit_die = Some(12);
    mindless_undead.traits.race_type = Some("Undead".to_string());
    mindless_undead
        .ability_rules
        .insert("INT".to_string(), AbilityRule::Nonability);
    mindless_undead.ability_adjustments = BTreeMap::from([("STR".to_string(), 2)]);

    let pf1 = RuleLens::pf1_core();
    let Ok(undead_body) = resolve_creature_body(&mindless_undead, &[], &[], &[], &pf1) else {
        panic!("expected undead creature body");
    };
    assert!(undead_body.nonabilities.contains("CON"));
    assert!(undead_body.nonabilities.contains("INT"));

    let Ok(advanced_undead) = undead_body.with_monster_advancement(
        &MonsterAdvancement {
            target_racial_hd: 8,
            size_steps: 1,
        },
        &pf1,
    ) else {
        panic!("expected valid undead advancement");
    };
    assert_eq!(advanced_undead.size, "Large");
    assert_eq!(advanced_undead.ability_deltas.get("STR"), Some(&10));
    assert_eq!(advanced_undead.ability_deltas.get("DEX"), Some(&-2));
    // CON and INT MUST remain strict Nonabilities and NEVER gain deltas!
    assert!(advanced_undead.nonabilities.contains("CON"));
    assert!(advanced_undead.nonabilities.contains("INT"));
    assert!(!advanced_undead.ability_deltas.contains_key("CON"));
    assert!(!advanced_undead.ability_deltas.contains_key("INT"));
    assert_eq!(advanced_undead.hp_ability_override.as_deref(), Some("CHA"));
    assert_eq!(
        advanced_undead.fort_ability_override.as_deref(),
        Some("CHA")
    );
}

#[test]
fn advanced_variant_axis_and_canonical_hash_sensitivity() {
    assert_eq!(RaceBranchAxis::AdvancedVariant.as_str(), "advanced_variant");
    assert!(!RaceBranchAxis::AdvancedVariant.is_character_lineage());
    assert!(!RaceBranchAxis::AdvancedVariant.is_playable_tree_branch());
    assert!(RaceBranchAxis::AdvancedVariant.is_monster_or_prebaked());
    assert!(!RaceBranchAxis::MonsterAgeTier.is_playable_tree_branch());
    assert!(!RaceBranchAxis::PrebakedTemplate.is_playable_tree_branch());
    assert!(RaceBranchAxis::Base.is_playable_tree_branch());
    assert!(RaceBranchAxis::Subrace.is_playable_tree_branch());
    assert!(RaceBranchAxis::Dragonblood.is_playable_tree_branch());

    let Ok(serialized) = serde_json::to_string(&RaceBranchAxis::AdvancedVariant) else {
        panic!("expected JSON serialization of AdvancedVariant");
    };
    assert_eq!(serialized, "\"advanced_variant\"");
    let Ok(roundtrip) = serde_json::from_str::<RaceBranchAxis>(&serialized) else {
        panic!("expected JSON deserialization of AdvancedVariant");
    };
    assert_eq!(roundtrip, RaceBranchAxis::AdvancedVariant);

    // CanonicalHash sensitivity to AdvancedVariant and every MonsterProgressionRef field.
    let mut race = RaceDefinition::new("Barghest (Greater)", "Greater Barghest");
    race.species_family = Some("Barghest".to_string());
    race.branch_axis = RaceBranchAxis::MonsterAgeTier;
    let fp_age_tier = race_ancestry_fingerprint(&race);

    race.branch_axis = RaceBranchAxis::AdvancedVariant;
    let fp_advanced = race_ancestry_fingerprint(&race);
    assert_ne!(fp_age_tier, fp_advanced);

    let prog_a = MonsterProgressionRef {
        chassis: MonsterChassisKind::TrueDragon,
        species_id: "dragon_black".to_string(),
        tier_index: 0,
        tier_label: "Wyrmling".to_string(),
    };
    let mut prog_b = prog_a.clone();
    prog_b.chassis = MonsterChassisKind::AgeTier;
    let mut prog_c = prog_a.clone();
    prog_c.species_id = "dragon_red".to_string();
    let mut prog_d = prog_a.clone();
    prog_d.tier_index = 1;
    let mut prog_e = prog_a.clone();
    prog_e.tier_label = "Very Young".to_string();

    let h_a = monster_progression_ref_fingerprint(&prog_a);
    assert_ne!(h_a, monster_progression_ref_fingerprint(&prog_b));
    assert_ne!(h_a, monster_progression_ref_fingerprint(&prog_c));
    assert_ne!(h_a, monster_progression_ref_fingerprint(&prog_d));
    assert_ne!(h_a, monster_progression_ref_fingerprint(&prog_e));

    race.progression_ref = Some(prog_a.clone());
    let fp_with_prog = race_ancestry_fingerprint(&race);
    assert_ne!(fp_advanced, fp_with_prog);

    // CompiledRulePack kernel fingerprint sensitivity.
    let mut pack_a = CompiledRulePack::default();
    pack_a.races.insert(race.id.clone(), race.clone());
    let mut pack_b = pack_a.clone();
    if let Some(r) = pack_b.races.get_mut(&race.id) {
        r.progression_ref = Some(prog_d);
    }
    assert_ne!(
        compiled_pack_kernel_fingerprint(&pack_a),
        compiled_pack_kernel_fingerprint(&pack_b)
    );

    // CreatureBody fingerprint sensitivity to advancement & progression_ref.
    let lens = RuleLens::dnd35();
    let Ok(body_a) = resolve_creature_body(&race, &[], &[], &[], &lens) else {
        panic!("expected creature body");
    };
    let mut body_b = body_a.clone();
    body_b.natural_armor_bonus += 2;
    assert_ne!(
        creature_body_fingerprint(&body_a),
        creature_body_fingerprint(&body_b)
    );
}
