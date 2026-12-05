//! Full-stack v8 golden regression suite verifying Owlcat Kingmaker/WotR and
//! 3PP-Mod anti-pattern immunity across `pcgen-core` and `pcgen-engine-core`:
//!
//! 1. *Scaled Fist* L12 Ki Power retention under container-level `ki_pool.key_ability = CHA`;
//! 2. Multi-Paladin Smite Evil `(Source, Kind, Target)` coexistence & non-stacking Deflection
//!    vs *Ring of Protection +2*;
//! 3. *Eldritch Scion* entering *Dragon Disciple* & *Mystic Theurge* via
//!    `DomainQuery::ActiveMagicTracks` + `distinct_from` anti-double-dip;
//! 4. STR damage `< 13` reactively suspending *Power Attack -> Cleave* and Heavy Armor
//!    transitively suspending Ranger *Combat Style* feats;
//! 5. Multi-modal Flying Blade Dagger Thrown (no Rogue *Finesse Training* leak, *Returning* vs
//!    *Blinkback Belt*) + immediate off-turn *Opportune Parry* via `MeleeOneHanded` + Rapier
//!    two-handed power denial;
//! 6. 4-step Size + *Sacred Weapon* + *Impact* order (`1d4 -> 1d6 -> 1d8 -> 2d6`) + `[Polymorph]`
//!    suppression of non-polymorph size buffs;
//! 7. Stacked *Sacred Huntsmaster + Ravener Hunter* `1xLvl` pet cap + *Magical Knack* HD clamp
//!    + innate `raw > HD` *Ur-Priest* preservation;
//! 8. `ArcanistHybrid` (*Quick Study* + *Metamixing*), `LeaseId` *Martial Flexibility* sequential
//!    chain & independent Swift leases, and orthogonal `Empower + Maximize` on `2d8 + 10`;
//! 9. Mixed-edition hybrid build switching across `Cut35e`, `CutPf1Core35`, `CutPf1Unchained12`,
//!    and external `extensions/pf1_crpg` (`ext:pf1_crpg:11skill`) + fail-closed
//!    `ExtensionDiagnostic::MissingExtension` / `SnapshotDomain` quarantine.

use pcgen_core::abstract_values::{
    BabGrade, ContainerKind, CritProfile, D20Mult, DiceTerm, SaveGrade,
};
use pcgen_core::advancement::{AdvancementFrame, AdvancementLane};
use pcgen_core::coords::{ChannelId, CutId, ExtensionPackId, LensId, ScalingTrackId, SlotPath};
use pcgen_core::decisions::{
    resolve_active_magic_tracks_query, validate_decision_records, ActiveMagicTrackCandidate,
    DecisionRecord, DecisionSlotSpec, DecisionValidationError, DomainQuery, FcbChoice,
    FcbChoiceTarget, MagicPowerSource, RebindCadence, UnboundPolicy,
};
use pcgen_core::encounter_ledger::{
    AcquireLeaseRequest, ApplyMarkRequest, EncounterLedger, RelationalMarkKey,
};
use pcgen_core::extensions::{ExtensionDiagnostic, ExtensionPackManifest};
use pcgen_core::facet_mask::{CutSkillEntry, CutSpec, FacetMask};
use pcgen_core::magic_track::check_metamixing_legality;
use pcgen_core::mechanisms::{
    ActionEconomyCost, ActorId, ConcurrencyGroupId, ConcurrencySlot, MechanismId, ReplacePolicy,
};
use pcgen_core::rational::Rational;
use pcgen_core::rule_lens::{HorizonLens, RuleLens, SkillCutLens, SkillRankModel};
use pcgen_core::slot_algebra::{
    apply_patch, AlterDelta, AttrDelta, AttrValue, ChassisAlter, ChassisSpec, FeatureGrant,
    SaveGrades, SlotNode, SlotPatch, SlotPayload, SlotTree, CHASSIS_CLASS_SKILLS,
};
use pcgen_core::stat_dag::{
    evaluate_guard_nodes, AbilityBlock, AbilityKind, ArmorBranchSpec, ArmorCategory, BonusType,
    ChannelModifier, ConditionBits, EquipmentTopology, GuardEvalContext, GuardNode, NodeStatus,
    ScalingTrackSpec, StandingGuard, StatDag, SuspensionReason, TrackBoost, CHANNEL_AC,
};
use pcgen_core::subordinates::{SubordinateEntity, SubordinateHpRule, SubordinateKind};
use pcgen_core::weapon_modes::{
    AttackDelivery, BaseDieSpec, CreatureSize, DieSizeChart, DrawAction, PostThrowState, RealSize,
    VirtualSize, WeaponSpec, WeaponUsageMode, WieldTopology,
};
use pcgen_core::{ClassDefinition, ClassProgression, CompiledRulePack, RaceDefinition};
use pcgen_engine_core::lens_eval::{lift_rank_for_model, LeafSkillState, LensEvaluator};
use pcgen_engine_core::mechanism_eval::{validate_flex_chain, FlexChoiceOption};
use pcgen_engine_core::wield_eval::{
    evaluate_base_die, evaluate_weapon_modes, query_off_turn_melee_reaction, BaseDieSource,
    FeatureDeliveryScope, OffTurnReactionQuery, StatReplacementRule, WeaponEvalContext,
};
use pcgen_engine_core::{CharacterDraft, DomainValidity, Engine, SnapshotDomain};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

fn rat(num: i64, den: i64) -> Rational {
    match Rational::new(num, den) {
        Ok(r) => r,
        Err(err) => panic!("invalid rational {num}/{den}: {err}"),
    }
}

fn build_monk_slot_tree() -> SlotTree {
    let mut tree = SlotTree::new(
        "monk",
        ChassisSpec::new(
            ContainerKind::BaseClass,
            8,
            BabGrade::Medium,
            SaveGrades::new(SaveGrade::Good, SaveGrade::Good, SaveGrade::Good),
            4,
            FacetMask::ACROBATICS | FacetMask::PERCEPTION,
        ),
    );
    let nodes = [
        SlotNode::new(
            "features.ki_pool",
            4,
            SlotPayload::Container {
                attrs: BTreeMap::from([
                    ("key_ability".to_string(), AttrValue::text("WIS")),
                    ("pool_scale".to_string(), AttrValue::Rational(rat(1, 2))),
                ]),
            },
        ),
        SlotNode::new(
            "features.ki_pool.ki_power_4",
            4,
            SlotPayload::FeatureGrant(FeatureGrant::new("ki_power_4", "Ki Power (4th)")),
        ),
        SlotNode::new(
            "features.ki_pool.ki_power_12",
            12,
            SlotPayload::FeatureGrant(FeatureGrant::new("ki_power_12", "Ki Power (12th)")),
        ),
    ];
    for node in nodes {
        if let Err(err) = tree.insert_node(node) {
            panic!("insert monk node failed: {err}");
        }
    }
    tree
}

#[test]
fn golden_1_scaled_fist_retains_l12_ki_power_under_container_key_ability_cha() {
    let base_monk = build_monk_slot_tree();
    let ki_pool = SlotPath::new("features.ki_pool");
    let ki_power_12 = SlotPath::new("features.ki_pool.ki_power_12");
    let expected_l12 = match base_monk.get(&ki_power_12).cloned() {
        Some(node) => node,
        None => panic!("expected base monk L12 ki power"),
    };

    let scaled_fist = SlotPatch::new("scaled_fist")
        .with_alter(
            ki_pool.clone(),
            AlterDelta::container(AttrDelta::set("key_ability", AttrValue::text("CHA"))),
        )
        .with_alter(
            CHASSIS_CLASS_SKILLS,
            AlterDelta::chassis(ChassisAlter {
                add_class_skills: FacetMask::INTIMIDATE,
                ..ChassisAlter::default()
            }),
        );

    let patched = match apply_patch(&base_monk, &scaled_fist) {
        Ok(t) => t,
        Err(err) => panic!("apply_patch(scaled_fist) failed: {err}"),
    };

    match patched.get(&ki_pool).map(|n| &n.payload) {
        Some(SlotPayload::Container { attrs }) => {
            assert_eq!(attrs.get("key_ability"), Some(&AttrValue::text("CHA")));
            assert_eq!(
                attrs.get("pool_scale"),
                Some(&AttrValue::Rational(rat(1, 2)))
            );
        }
        other => panic!("expected Container payload for ki_pool, got {other:?}"),
    }
    assert_eq!(
        patched.get(&ki_power_12),
        Some(&expected_l12),
        "Scaled Fist container Alter must preserve L12 Ki Power selection untouched"
    );
    let chassis = match patched.extract_chassis() {
        Ok(c) => c,
        Err(err) => panic!("extract_chassis failed: {err}"),
    };
    assert!(chassis.class_skills.contains(FacetMask::INTIMIDATE));
    assert!(chassis.class_skills.contains(FacetMask::ACROBATICS));
}

#[test]
fn golden_2_multi_paladin_smite_evil_coexistence_and_deflection_non_stacking() {
    let mut ledger = EncounterLedger::new();
    let paladin_a = ActorId::new("paladin_a");
    let paladin_b = ActorId::new("paladin_b");
    let dragon = ActorId::new("red_dragon");

    for paladin in [&paladin_a, &paladin_b] {
        let req = ApplyMarkRequest {
            source: paladin.clone(),
            kind: "smite_evil".to_string(),
            target: dragon.clone(),
            mechanism_id: MechanismId::new("paladin:smite_evil"),
            duration_rounds: None,
            max_targets_per_source: 1,
            replace_oldest_on_exceed: true,
            bypass_dr: true,
            channel_deltas: Vec::new(),
            target_cooldown_hours: None,
        };
        if let Err(err) = ledger.apply_relational_mark(req) {
            panic!("apply_relational_mark failed for {paladin}: {err}");
        }
    }

    // Both Paladins' marks coexist on the exact same dragon keyed by (Source, Kind, Target).
    assert_eq!(ledger.relational_marks.len(), 2);
    assert!(ledger
        .relational_marks
        .contains_key(&RelationalMarkKey::new(
            paladin_a,
            "smite_evil",
            dragon.clone(),
        )));
    assert!(ledger
        .relational_marks
        .contains_key(&RelationalMarkKey::new(paladin_b, "smite_evil", dragon,)));

    // Smite Evil +4 Deflection competes via max (non-stacking) against Ring of Protection +2.
    let mut dag = StatDag {
        character_hd: 5,
        abilities: AbilityBlock::from_scores(16, 12, 14, 10, 10, 18),
        ..StatDag::default()
    };
    let ac = ChannelId::new(CHANNEL_AC);
    dag.add_modifier(
        ac.clone(),
        ChannelModifier::new(
            "item:ring_of_protection_2",
            "Ring of Protection +2",
            BonusType::Deflection,
            2,
        ),
    );
    let ring_only = match dag.evaluate_base() {
        Ok(s) => s,
        Err(err) => panic!("StatDag evaluate_base (ring only) failed: {err}"),
    };
    // Base 10 + DEX (+1) + Ring of Protection (+2 Deflection) = 13.
    assert_eq!(ring_only.channel_total(&ac), 13);

    dag.add_modifier(
        ac.clone(),
        ChannelModifier::new(
            "mark:smite_evil_deflection",
            "Smite Evil CHA Deflection",
            BonusType::Deflection,
            4,
        ),
    );

    let snap = match dag.evaluate_base() {
        Ok(s) => s,
        Err(err) => panic!("StatDag evaluate_base failed: {err}"),
    };
    // Base 10 + DEX (+1) + Deflection max(2, 4) = 15 (NOT 17!).
    assert_eq!(snap.channel_total(&ac), 15);
}

#[test]
fn golden_3_eldritch_scion_dragon_disciple_and_mystic_theurge_distinct_from() {
    let tracks = vec![
        ActiveMagicTrackCandidate::new("eldritch_scion", MagicPowerSource::Arcane, 2),
        ActiveMagicTrackCandidate::new("cleric", MagicPowerSource::Divine, 2),
    ];

    // Eldritch Scion satisfies Dragon Disciple arcane casting query cleanly.
    let arcane_eligible =
        resolve_active_magic_tracks_query(Some(MagicPowerSource::Arcane), Some(1), &tracks);
    assert!(arcane_eligible.contains("eldritch_scion"));
    assert!(!arcane_eligible.contains("cleric"));

    // Mystic Theurge: arcane_track + divine_track with mutual distinct_from.
    let dd_slot = SlotPath::new("features.dragon_disciple.spellcasting_advance");
    let mt_arcane = SlotPath::new("features.mystic_theurge.arcane_track");
    let mt_divine = SlotPath::new("features.mystic_theurge.divine_track");

    let mut slots = BTreeMap::new();
    slots.insert(
        dd_slot.clone(),
        DecisionSlotSpec {
            rebind: RebindCadence::BuildPermanent,
            domain_query: DomainQuery::ActiveMagicTracks {
                power_filter: Some(MagicPowerSource::Arcane),
                min_spell_level: Some(1),
            },
            distinct_from: BTreeSet::new(),
            allow_unbound_noop: true,
            daily_choice_lock: false,
            concurrency_group: None,
        },
    );
    slots.insert(
        mt_arcane.clone(),
        DecisionSlotSpec {
            rebind: RebindCadence::BuildPermanent,
            domain_query: DomainQuery::ActiveMagicTracks {
                power_filter: Some(MagicPowerSource::Arcane),
                min_spell_level: Some(2),
            },
            distinct_from: BTreeSet::from([mt_divine.clone()]),
            allow_unbound_noop: false,
            daily_choice_lock: false,
            concurrency_group: None,
        },
    );
    slots.insert(
        mt_divine.clone(),
        DecisionSlotSpec {
            rebind: RebindCadence::BuildPermanent,
            domain_query: DomainQuery::ActiveMagicTracks {
                power_filter: Some(MagicPowerSource::Divine),
                min_spell_level: Some(2),
            },
            distinct_from: BTreeSet::from([mt_arcane.clone()]),
            allow_unbound_noop: false,
            daily_choice_lock: false,
            concurrency_group: None,
        },
    );

    let valid_records = vec![
        DecisionRecord::permanent(dd_slot.clone(), 6, "eldritch_scion"),
        DecisionRecord::permanent(mt_arcane.clone(), 7, "eldritch_scion")
            .with_distinct_from(mt_divine.clone()),
        DecisionRecord::permanent(mt_divine.clone(), 7, "cleric")
            .with_distinct_from(mt_arcane.clone()),
    ];
    assert!(validate_decision_records(&slots, &valid_records, &tracks).is_ok());

    // Anti-double-dip: binding BOTH Mystic Theurge tracks to the same hybrid track fails!
    let hybrid_tracks = vec![
        ActiveMagicTrackCandidate::new("dual_track", MagicPowerSource::Arcane, 2),
        ActiveMagicTrackCandidate::new("dual_track", MagicPowerSource::Divine, 2),
    ];
    let double_dip = vec![
        DecisionRecord::unbound_noop(dd_slot, 6)
            .with_unbound_policy(UnboundPolicy::AllowUnboundNoOp),
        DecisionRecord::permanent(mt_arcane.clone(), 7, "dual_track")
            .with_distinct_from(mt_divine.clone()),
        DecisionRecord::permanent(mt_divine.clone(), 7, "dual_track").with_distinct_from(mt_arcane),
    ];
    let err = match validate_decision_records(&slots, &double_dip, &hybrid_tracks) {
        Ok(()) => panic!("expected distinct_from double-dip rejection"),
        Err(errs) => errs,
    };
    assert!(err
        .iter()
        .any(|e| matches!(e, DecisionValidationError::DuplicateDistinctBinding { .. })));
}

#[test]
fn golden_4_reactive_str_damage_and_heavy_armor_transitive_suspension() {
    let nodes = vec![
        GuardNode::new("feat.power_attack", "Power Attack").with_prereq(
            StandingGuard::AbilityAtLeast {
                ability: AbilityKind::Str,
                min_score: 13,
            },
        ),
        GuardNode::new("feat.cleave", "Cleave").with_prereq(StandingGuard::NodeActive {
            node_id: "feat.power_attack".to_string(),
        }),
        GuardNode::new("ranger.combat_style", "Ranger Combat Style").with_standing_guard(
            StandingGuard::ArmorAtMost {
                max_category: ArmorCategory::Medium,
            },
        ),
        GuardNode::new("feat.rapid_shot_style", "Rapid Shot (Combat Style)")
            .with_parent("ranger.combat_style")
            .with_prereq(StandingGuard::AbilityAtLeast {
                ability: AbilityKind::Dex,
                min_score: 19,
            })
            .ignoring_prerequisites(),
    ];

    let empty_channels = BTreeMap::new();
    let empty_flags = BTreeSet::new();

    // Healthy STR 14 + Medium Armor -> Power Attack, Cleave, Combat Style, and Rapid Shot ALL active
    // (Rapid Shot bypasses its DEX 19 prereq via `ignoring_prerequisites()`!).
    let light_eq = EquipmentTopology {
        armor: ArmorBranchSpec {
            category: ArmorCategory::Medium,
            ..ArmorBranchSpec::default()
        },
        ..EquipmentTopology::default()
    }
    .evaluate();
    let healthy_abilities = AbilityBlock::from_scores(14, 12, 12, 10, 10, 10);
    let healthy_eval = match evaluate_guard_nodes(
        &nodes,
        &GuardEvalContext {
            equipment: &light_eq,
            abilities: &healthy_abilities,
            channels: &empty_channels,
            flags: &empty_flags,
            effective_conditions: ConditionBits::EMPTY,
        },
    ) {
        Ok(ev) => ev,
        Err(err) => panic!("healthy guard evaluation failed: {err}"),
    };
    assert!(healthy_eval.active_nodes.contains("feat.power_attack"));
    assert!(healthy_eval.active_nodes.contains("feat.cleave"));
    assert!(healthy_eval.active_nodes.contains("ranger.combat_style"));
    assert!(healthy_eval.active_nodes.contains("feat.rapid_shot_style"));

    // Apply STR damage dropping effective STR to 12 (< 13) AND don Heavy Armor:
    // - Power Attack suspends (`PrerequisiteFailed`) -> Cleave transitively suspends!
    // - Ranger Combat Style suspends (`StandingGuardFailed`) -> Rapid Shot bonus feat
    //   transitively suspends (`AncestorSuspended`) despite ignoring prerequisites!
    let heavy_eq = EquipmentTopology {
        armor: ArmorBranchSpec {
            category: ArmorCategory::Heavy,
            ..ArmorBranchSpec::default()
        },
        ..EquipmentTopology::default()
    }
    .evaluate();
    let damaged_abilities = AbilityBlock::from_scores(12, 12, 12, 10, 10, 10);
    let degraded_eval = match evaluate_guard_nodes(
        &nodes,
        &GuardEvalContext {
            equipment: &heavy_eq,
            abilities: &damaged_abilities,
            channels: &empty_channels,
            flags: &empty_flags,
            effective_conditions: ConditionBits::EMPTY,
        },
    ) {
        Ok(ev) => ev,
        Err(err) => panic!("degraded guard evaluation failed: {err}"),
    };
    assert_eq!(
        degraded_eval.statuses.get("feat.power_attack"),
        Some(&NodeStatus::Suspended {
            reason: SuspensionReason::PrerequisiteFailed,
        })
    );
    assert_eq!(
        degraded_eval.statuses.get("feat.cleave"),
        Some(&NodeStatus::Suspended {
            reason: SuspensionReason::PrerequisiteFailed,
        })
    );
    assert_eq!(
        degraded_eval.statuses.get("ranger.combat_style"),
        Some(&NodeStatus::Suspended {
            reason: SuspensionReason::StandingGuardFailed,
        })
    );
    assert_eq!(
        degraded_eval.statuses.get("feat.rapid_shot_style"),
        Some(&NodeStatus::Suspended {
            reason: SuspensionReason::AncestorSuspended {
                ancestor_id: "ranger.combat_style".to_string(),
            },
        })
    );
}

#[test]
fn golden_5_multi_modal_dagger_thrown_off_turn_parry_and_rapier_power_denial() {
    let make_dagger = |post_throw_state: PostThrowState| WeaponSpec {
        id: "dagger".to_string(),
        name: "Dagger".to_string(),
        base_damage: DiceTerm::dice_only(1, 4),
        base_size: CreatureSize::Medium,
        crit_profile: CritProfile::new(2, 0, 0),
        crit_multiplier: D20Mult::new(2),
        is_light: true,
        is_finesseable: true,
        damage_types: vec!["piercing".to_string(), "slashing".to_string()],
        modes: vec![
            WeaponUsageMode::MeleeOneHanded,
            WeaponUsageMode::MeleeTwoHanded {
                two_hand_power_eligible: false,
            },
            WeaponUsageMode::Thrown {
                range_increment: 10,
                draw_action: DrawAction::MoveUnlessQuickDraw,
                post_throw_state,
            },
        ],
    };

    let ctx = WeaponEvalContext {
        ability_mods: BTreeMap::from([("STR".to_string(), 1), ("DEX".to_string(), 5)]),
        has_weapon_finesse: true,
        has_quick_draw: true,
        stat_replacements: vec![StatReplacementRule {
            source: "Unchained Rogue Finesse Training (Dagger)".to_string(),
            weapon_id_filter: Some("dagger".to_string()),
            scope: FeatureDeliveryScope::OnlyDelivery(AttackDelivery::Melee),
            replaces_attack: true,
            replaces_damage: true,
            ability: "DEX".to_string(),
        }],
        ..WeaponEvalContext::default()
    };

    // Returning Dagger vs Blinkback Belt Dagger
    let returning_dagger = make_dagger(PostThrowState::ReturnNextTurnStart);
    let blinkback_dagger = make_dagger(PostThrowState::ImmediateReturn);

    let eval_ret = evaluate_weapon_modes(&returning_dagger, &ctx);
    let melee = match eval_ret.melee_one_handed() {
        Some(m) => m,
        None => panic!("dagger must expose MeleeOneHanded"),
    };
    let thrown_ret = match eval_ret.thrown() {
        Some(t) => t,
        None => panic!("dagger must expose Thrown"),
    };
    // Finesse Training grants DEX (+5) damage in Melee ONLY; Thrown MUST stay STR (+1)!
    assert_eq!(melee.damage_ability, "DEX");
    assert_eq!(melee.damage_ability_bonus, 5);
    assert_eq!(thrown_ret.attack_ability, "DEX");
    assert_eq!(thrown_ret.damage_ability, "STR");
    assert_eq!(thrown_ret.damage_ability_bonus, 1);

    let econ_ret = match thrown_ret.thrown_economy {
        Some(e) => e,
        None => panic!("expected thrown_economy for Returning dagger"),
    };
    assert!(!econ_ret.same_weapon_ready_for_iteratives);
    assert!(!econ_ret.weapon_in_hand_after_throw);

    let eval_blink = evaluate_weapon_modes(&blinkback_dagger, &ctx);
    let econ_blink = match eval_blink.thrown().and_then(|t| t.thrown_economy) {
        Some(e) => e,
        None => panic!("expected thrown_economy for Blinkback Belt dagger"),
    };
    assert!(econ_blink.same_weapon_ready_for_iteratives);
    assert!(econ_blink.weapon_in_hand_after_throw);

    // Off-turn Opportune Parry via MeleeOneHanded with ZERO blueprint mutation:
    // - Returning dagger without backup is NOT in hand off-turn;
    // - Blinkback Belt dagger IS immediately in hand for off-turn Opportune Parry!
    let parry_returning = query_off_turn_melee_reaction(
        &returning_dagger,
        OffTurnReactionQuery {
            last_attack_delivery: Some(AttackDelivery::Thrown),
            last_thrown_post_state: Some(PostThrowState::ReturnNextTurnStart),
            has_backup_weapon_in_hand: false,
            active_topology: WieldTopology::OneHanded,
        },
    );
    assert!(!parry_returning.can_parry_or_react_melee);

    let parry_blinkback = query_off_turn_melee_reaction(
        &blinkback_dagger,
        OffTurnReactionQuery {
            last_attack_delivery: Some(AttackDelivery::Thrown),
            last_thrown_post_state: Some(PostThrowState::ImmediateReturn),
            has_backup_weapon_in_hand: false,
            active_topology: WieldTopology::OneHanded,
        },
    );
    assert!(parry_blinkback.can_parry_or_react_melee);

    // Rapier two-handed grip strictly denies 1.5x STR / +50% Power Attack (`two_hand_power_eligible: false`).
    let rapier = WeaponSpec {
        id: "rapier".to_string(),
        name: "Rapier".to_string(),
        base_damage: DiceTerm::dice_only(1, 6),
        base_size: CreatureSize::Medium,
        crit_profile: CritProfile::new(3, 0, 0),
        crit_multiplier: D20Mult::new(2),
        is_light: false,
        is_finesseable: true,
        damage_types: vec!["piercing".to_string()],
        modes: vec![
            WeaponUsageMode::MeleeOneHanded,
            WeaponUsageMode::MeleeTwoHanded {
                two_hand_power_eligible: false,
            },
        ],
    };
    let rapier_ctx = WeaponEvalContext {
        ability_mods: BTreeMap::from([("STR".to_string(), 4), ("DEX".to_string(), 4)]),
        ..WeaponEvalContext::default()
    };
    let rapier_eval = evaluate_weapon_modes(&rapier, &rapier_ctx);
    let rapier_2h = match rapier_eval.melee_two_handed() {
        Some(m) => m,
        None => panic!("rapier must expose MeleeTwoHanded"),
    };
    assert!(!rapier_2h.two_hand_power_eligible);
    assert_eq!(rapier_2h.damage_ability_multiplier, Rational::ONE);
    assert_eq!(rapier_2h.damage_ability_bonus, 4);
}

#[test]
fn golden_6_four_step_size_sacred_weapon_and_impact_order() {
    // Enlarged Large Warpriest 1 with Medium Dagger (1d4), Sacred Weapon (1d6 Medium),
    // and Impact (+1 virtual size) under Paizo 2015 Unified Chart:
    // Step 1: RealSize Medium + Enlarge (+1) = Large
    // Step 2: Natural Dagger 1d4 -> 1d6 at Large
    // Step 3: Sacred Weapon 1d6 -> 1d8 at Large; max_expected(1d6, 1d8) = 1d8 (SacredWeapon wins!)
    // Step 4: Impact (+1 virtual size from Large) -> 2d6!
    let eval = evaluate_base_die(BaseDieSpec {
        natural_die: DiceTerm::dice_only(1, 4),
        natural_base_size: CreatureSize::Medium,
        sacred_weapon_die: Some(DiceTerm::dice_only(1, 6)),
        sacred_base_size: CreatureSize::Medium,
        real_size: RealSize {
            base_size: CreatureSize::Medium,
            polymorph_size: None,
            non_polymorph_delta: 1,
            weapon_size_offset: 0,
        },
        virtual_size: VirtualSize::from_deltas([1]),
        chart: DieSizeChart::Pf1Unified2015,
    });
    assert_eq!(eval.real_creature_size, CreatureSize::Large);
    assert_eq!(eval.natural_at_real_weapon_size, DiceTerm::dice_only(1, 6));
    assert_eq!(
        eval.sacred_at_real_creature_size,
        Some(DiceTerm::dice_only(1, 8))
    );
    assert_eq!(eval.selected_source, BaseDieSource::SacredWeapon);
    assert_eq!(eval.pre_virtual_die, DiceTerm::dice_only(1, 8));
    assert_eq!(eval.final_die, DiceTerm::dice_only(2, 6));

    // [Polymorph] priority suppresses non-polymorph Enlarge Person size delta cleanly.
    let poly_eval = evaluate_base_die(BaseDieSpec {
        natural_die: DiceTerm::dice_only(1, 4),
        natural_base_size: CreatureSize::Medium,
        sacred_weapon_die: Some(DiceTerm::dice_only(1, 6)),
        sacred_base_size: CreatureSize::Medium,
        real_size: RealSize {
            base_size: CreatureSize::Medium,
            polymorph_size: Some(CreatureSize::Large),
            non_polymorph_delta: 1,
            weapon_size_offset: 0,
        },
        virtual_size: VirtualSize::from_deltas([1]),
        chart: DieSizeChart::Pf1Unified2015,
    });
    assert!(poly_eval.polymorph_suppressed_non_polymorph);
    assert_eq!(poly_eval.real_creature_size, CreatureSize::Large);
    assert_eq!(poly_eval.final_die, DiceTerm::dice_only(2, 6));
}

#[test]
fn golden_7_stacked_huntsmaster_ravener_pet_cap_magical_knack_and_ur_priest() {
    let empty_nodes = BTreeSet::new();

    // 1. Stacked Sacred Huntsmaster + Ravener Hunter (Inquisitor 6): BOTH archetypes contribute
    //    rate=1/lvl on the exact same frames 1..=6 -> per-frame max coalescing yields 1xLvl = 6,
    //    eliminating ZFavoredClass's 2xLvl (= 12) bug!
    let mut pet_track = ScalingTrackSpec::new(ScalingTrackId::new("track.animal_companion"))
        .with_per_frame_cap(Some(Rational::ONE));
    for lvl in 1..=6 {
        pet_track.add_frame_rate(lvl, "archetype:sacred_huntsmaster", Rational::ONE);
        pet_track.add_frame_rate(lvl, "archetype:ravener_hunter", Rational::ONE);
    }
    let pet_snap = pet_track.evaluate(&[], Rational::from_integer(6), &empty_nodes);
    assert_eq!(pet_snap.raw_level, Rational::from_integer(6));
    assert_eq!(pet_snap.effective_level, Rational::from_integer(6));

    // 2. Magical Knack (+2 HD-capped) on Fighter 1 / Wizard 3 (HD = 4) clamps at 4 (not 5),
    //    while Orange Prism Ioun Stone (+1 uncapped) lifts it cleanly to 5!
    let mut knack_track = ScalingTrackSpec::new(ScalingTrackId::new("track.magic.wizard.cl"));
    for lvl in 2..=4 {
        knack_track.add_frame_rate(lvl, "class:wizard", Rational::ONE);
    }
    knack_track.add_boost(TrackBoost::hd_capped(
        "trait:magical_knack",
        "Magical Knack",
        Rational::from_integer(2),
    ));
    let knack_only = knack_track.evaluate(&[], Rational::from_integer(4), &empty_nodes);
    assert_eq!(knack_only.raw_level, Rational::from_integer(3));
    assert_eq!(knack_only.effective_level, Rational::from_integer(4));

    knack_track.add_boost(TrackBoost::uncapped(
        "item:orange_prism",
        "Orange Prism Ioun Stone",
        Rational::ONE,
    ));
    let knack_plus_prism = knack_track.evaluate(&[], Rational::from_integer(4), &empty_nodes);
    assert_eq!(knack_plus_prism.effective_level, Rational::from_integer(5));

    // 3. Innate raw > HD (Ur-Priest 5 with base 5 + 3/2*2 = 8 > HD 7) preserves full raw without
    //    clamping downward to character_hd!
    let mut ur_priest = ScalingTrackSpec::new(ScalingTrackId::new("track.magic.ur_priest.cl"))
        .with_startup(Rational::from_integer(3));
    for lvl in 1..=7 {
        ur_priest.add_frame_rate(lvl, "class:ur_priest", Rational::ONE);
    }
    ur_priest.add_boost(TrackBoost::hd_capped(
        "trait:magical_knack",
        "Magical Knack",
        Rational::from_integer(2),
    ));
    let ur_snap = ur_priest.evaluate(&[], Rational::from_integer(7), &empty_nodes);
    assert_eq!(ur_snap.raw_level, Rational::from_integer(10));
    assert_eq!(
        ur_snap.effective_level,
        Rational::from_integer(10),
        "raw > character_hd must never be clamped down by HD-capped boosts"
    );
}

#[test]
fn golden_8_arcanist_metamixing_lease_id_martial_flex_and_empower_maximize() {
    // 1. ArcanistHybrid Metamixing: disjoint M_prep and M_cast allowed with zero cast-time bump
    //    when has_metamixing=true; overlapping metamagic rejected cleanly!
    let m_prep = BTreeSet::from(["Empower Spell".to_string()]);
    let m_cast = BTreeSet::from(["Reach Spell".to_string()]);
    let legal = check_metamixing_legality(&m_prep, &m_cast, true);
    assert!(legal.legal);
    assert!(!legal.increases_casting_time);

    let overlap = check_metamixing_legality(&m_prep, &m_prep, true);
    assert!(!overlap.legal);

    let without_exploit = check_metamixing_legality(&m_prep, &m_cast, false);
    assert!(!without_exploit.legal);

    // 2. LeaseId Martial Flexibility sequential prerequisite chain [Power Attack -> Cleave -> Great Cleave]
    //    plus independent Swift-action leases with strictly monotonic LeaseId(u64).
    let catalog = vec![
        FlexChoiceOption::new("power_attack", "Power Attack"),
        FlexChoiceOption::new("cleave", "Cleave").with_prerequisites(vec!["power_attack".into()]),
        FlexChoiceOption::new("great_cleave", "Great Cleave")
            .with_prerequisites(vec!["power_attack".into(), "cleave".into()]),
        FlexChoiceOption::new("blind_fight", "Blind-Fight"),
    ];
    let chain = vec![
        "power_attack".to_string(),
        "cleave".to_string(),
        "great_cleave".to_string(),
    ];
    let owned = BTreeSet::new();
    assert!(validate_flex_chain(&chain, &owned, &catalog, 3).is_ok());
    assert!(
        validate_flex_chain(
            &["cleave".to_string(), "power_attack".to_string()],
            &owned,
            &catalog,
            3,
        )
        .is_err(),
        "out-of-order sequential prerequisite chain must be rejected"
    );

    let mut ledger = EncounterLedger::new();
    let actor = ActorId::new("brawler");
    let group = ConcurrencyGroupId::new("martial_flexibility");
    ledger.set_concurrency_cap(actor.clone(), group.clone(), 3);

    let lease_move = match ledger.acquire_timed_overlay(AcquireLeaseRequest {
        actor: actor.clone(),
        mechanism_id: MechanismId::new("brawler:martial_flex"),
        overlay_kind: "martial_flexibility".to_string(),
        concurrency: Some(ConcurrencySlot::new(
            group.clone(),
            2,
            ReplacePolicy::NormalCease,
        )),
        granted_choices: vec!["power_attack".into(), "cleave".into()],
        duration_rounds: 10,
        action_cost: ActionEconomyCost::Move,
        daily_lock_key: None,
        evict_ids: Vec::new(),
    }) {
        Ok(id) => id,
        Err(err) => panic!("acquire Move lease failed: {err}"),
    };
    let lease_swift = match ledger.acquire_timed_overlay(AcquireLeaseRequest {
        actor,
        mechanism_id: MechanismId::new("brawler:martial_flex"),
        overlay_kind: "martial_flexibility".to_string(),
        concurrency: Some(ConcurrencySlot::new(group, 1, ReplacePolicy::NormalCease)),
        granted_choices: vec!["blind_fight".into()],
        duration_rounds: 10,
        action_cost: ActionEconomyCost::Swift,
        daily_lock_key: None,
        evict_ids: Vec::new(),
    }) {
        Ok(id) => id,
        Err(err) => panic!("acquire Swift lease failed: {err}"),
    };
    assert!(
        lease_swift > lease_move,
        "LeaseId must be strictly monotonic"
    );
    assert_eq!(ledger.timed_overlays.len(), 2);

    // 3. Orthogonal Empower + Maximize on 2d8 + 10:
    //    (2 * 8 + 10) + floor((roll + 10) / 2) = 26 + floor((roll + 10) / 2).
    let spell_die = DiceTerm::new(2, 8, 10);
    for rolled in [2, 9, 11, 16] {
        let expected = 26_i64 + i64::from(rolled + 10).div_euclid(2);
        assert_eq!(
            spell_die.resolve_empower_maximize(rolled, true, true),
            expected,
            "Empower+Maximize mismatch for 2d8+10 with roll={rolled}"
        );
    }
}

fn cut_skill(
    id: &str,
    name: &str,
    mask: FacetMask,
    key_ability: &str,
    acp: bool,
    trained_only: bool,
) -> CutSkillEntry {
    CutSkillEntry {
        id: id.into(),
        name: name.into(),
        mask,
        key_ability: key_ability.into(),
        armor_check_penalty: acp,
        trained_only,
        sub_track: None,
    }
}

fn build_core_and_external_cuts() -> (CutSpec, CutSpec, CutSpec, CutSpec) {
    let perc = FacetMask::LISTEN | FacetMask::SEARCH | FacetMask::SPOT | FacetMask::READ_LIPS;
    let cut_35 = CutSpec {
        id: CutId::new("dnd35"),
        name: "D&D 3.5e".into(),
        skills: vec![
            cut_skill("tumble", "Tumble", FacetMask::TUMBLE, "DEX", true, true),
            cut_skill(
                "escape_artist",
                "Escape Artist",
                FacetMask::ESCAPE_ARTIST,
                "DEX",
                true,
                false,
            ),
            cut_skill("heal", "Heal", FacetMask::HEAL, "WIS", false, false),
            cut_skill("spot", "Spot", FacetMask::SPOT, "WIS", false, false),
        ],
    };
    let cut_pf1 = CutSpec {
        id: CutId::new("pf1_core"),
        name: "PF1 Core".into(),
        skills: vec![
            cut_skill(
                "acrobatics",
                "Acrobatics",
                FacetMask::BALANCE | FacetMask::JUMP | FacetMask::TUMBLE,
                "DEX",
                true,
                false,
            ),
            cut_skill(
                "escape_artist",
                "Escape Artist",
                FacetMask::ESCAPE_ARTIST,
                "DEX",
                true,
                false,
            ),
            cut_skill("heal", "Heal", FacetMask::HEAL, "WIS", false, false),
            cut_skill("perception", "Perception", perc, "WIS", false, false),
        ],
    };
    let cut_unchained = CutSpec {
        id: CutId::new("pf1_unchained"),
        name: "PF1 Unchained 12".into(),
        skills: vec![
            cut_skill(
                "acrobatics",
                "Acrobatics",
                FacetMask::BALANCE | FacetMask::JUMP | FacetMask::TUMBLE | FacetMask::FLY,
                "DEX",
                true,
                false,
            ),
            cut_skill(
                "finesse",
                "Finesse",
                FacetMask::DISABLE_DEVICE
                    | FacetMask::OPEN_LOCK
                    | FacetMask::ESCAPE_ARTIST
                    | FacetMask::SLEIGHT_OF_HAND,
                "DEX",
                true,
                false,
            ),
            cut_skill(
                "nature",
                "Nature",
                FacetMask::HANDLE_ANIMAL
                    | FacetMask::HEAL
                    | FacetMask::KNOWLEDGE_NATURE
                    | FacetMask::SURVIVAL,
                "WIS",
                false,
                false,
            ),
            cut_skill("perception", "Perception", perc, "WIS", false, false),
        ],
    };

    // Verify external extensions/pf1_crpg manifest exists on disk outside crates/ and data/.
    let ext_manifest_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../extensions/pf1_crpg/extension.toml");
    assert!(
        ext_manifest_path.is_file(),
        "expected external pack manifest at {}",
        ext_manifest_path.display()
    );

    let cut_crpg = CutSpec {
        id: CutId::new("ext:pf1_crpg:11skill"),
        name: "PF1 CRPG 11-Skill Cut".into(),
        skills: vec![
            cut_skill(
                "mobility",
                "Mobility",
                FacetMask::BALANCE
                    | FacetMask::TUMBLE
                    | FacetMask::ESCAPE_ARTIST
                    | FacetMask::FLY
                    | FacetMask::RIDE,
                "DEX",
                true,
                false,
            ),
            cut_skill(
                "lore_religion",
                "Lore: Religion",
                FacetMask::KNOWLEDGE_RELIGION | FacetMask::HEAL,
                "WIS",
                false,
                true,
            ),
            cut_skill("perception", "Perception", perc, "WIS", false, false),
        ],
    };

    (cut_35, cut_pf1, cut_unchained, cut_crpg)
}

#[test]
fn golden_9_mixed_edition_lens_switching_and_fail_closed_extension_quarantine() {
    let (cut_35, cut_pf1, cut_unchained, cut_crpg) = build_core_and_external_cuts();

    // Mixed-edition leaf skill state: Escape Artist 5 ranks (class), Heal 4 ranks (class), Spot 5 ranks.
    let mut leaf = LeafSkillState::new();
    leaf.grant_class_skills(FacetMask::ESCAPE_ARTIST | FacetMask::HEAL | FacetMask::SPOT);
    leaf.set_leaf_coord(
        FacetMask::ESCAPE_ARTIST,
        lift_rank_for_model(Rational::from_integer(5), SkillRankModel::Pf1ClassBonus),
    );
    leaf.set_leaf_coord(
        FacetMask::HEAL,
        lift_rank_for_model(Rational::from_integer(4), SkillRankModel::Pf1ClassBonus),
    );
    leaf.set_leaf_coord(
        FacetMask::SPOT,
        lift_rank_for_model(Rational::from_integer(5), SkillRankModel::Pf1ClassBonus),
    );

    let mods = BTreeMap::from([("DEX".to_string(), 3), ("WIS".to_string(), 2)]);
    let proj_35 =
        LensEvaluator::new(RuleLens::dnd35()).project_skills(&cut_35, &leaf, &[], mods.clone(), 0);
    let proj_pf1 = LensEvaluator::new(RuleLens::pf1_core()).project_skills(
        &cut_pf1,
        &leaf,
        &[],
        mods.clone(),
        0,
    );
    let proj_unchained = LensEvaluator::new(RuleLens::pf1_unchained()).project_skills(
        &cut_unchained,
        &leaf,
        &[],
        mods.clone(),
        0,
    );

    let mut crpg_lens = RuleLens::pf1_core();
    crpg_lens.id = LensId::new("ext:pf1_crpg:11skill");
    crpg_lens.horizon.skill_cut = SkillCutLens::new("ext:pf1_crpg:11skill");
    let proj_crpg =
        LensEvaluator::new(crpg_lens.clone()).project_skills(&cut_crpg, &leaf, &[], mods, 0);

    // Same abstract (h, c) coordinates project faithfully under all 4 cuts!
    // Escape Artist: 3.5e Escape Artist (8+3=11), PF1 Core Escape Artist (5+3 class+3 DEX=11),
    // PF1 Unchained Finesse (5+3+3=11), CRPG Mobility (5+3+3=11).
    let find_total = |table: &pcgen_engine_core::lens_eval::ProjectedSkillTable, id: &str| {
        table
            .skills
            .iter()
            .find(|s| s.id == id)
            .map(|s| s.total_check_bonus)
    };
    assert_eq!(find_total(&proj_35, "escape_artist"), Some(11));
    assert_eq!(find_total(&proj_pf1, "escape_artist"), Some(11));
    assert_eq!(find_total(&proj_unchained, "finesse"), Some(11));
    assert_eq!(find_total(&proj_crpg, "mobility"), Some(11));
    assert_eq!(find_total(&proj_crpg, "lore_religion"), Some(9)); // 4 + 3 class + 2 WIS

    // End-to-end Engine::evaluate fail-closed quarantine when ext:pf1_crpg:11skill is active
    // WITHOUT extensions/pf1_crpg mounted vs WITH extensions/pf1_crpg mounted!
    let mut pack = CompiledRulePack::default();
    pack.races
        .insert("Human".to_string(), RaceDefinition::new("Human", "Human"));
    pack.classes.insert(
        "Fighter".to_string(),
        ClassDefinition::new("Fighter", "Fighter"),
    );
    pack.progressions.insert(
        "Fighter".to_string(),
        ClassProgression {
            base_attack_bonus: vec![1, 2],
            fortitude: vec![2, 3],
            reflex: vec![0, 0],
            will: vec![0, 0],
            skill_points_per_level: 2,
            first_level_skill_points: 8,
            hit_die: "1d10".to_string(),
            skill_multiplier: 4,
            levels_per_feat: 0,
            ..ClassProgression::default()
        },
    );
    pack.rule_lenses
        .insert(LensId::new("dnd35"), RuleLens::dnd35());
    pack.rule_lenses
        .insert(LensId::new("pf1_core"), RuleLens::pf1_core());
    pack.skill_cuts.insert(cut_35.id.clone(), cut_35);
    pack.skill_cuts.insert(cut_pf1.id.clone(), cut_pf1);
    pack.default_lens_id = Some(LensId::new("dnd35"));

    let mut hybrid_draft = CharacterDraft {
        id: "hybrid-quarantine".into(),
        name: "Hybrid Duelist".into(),
        race_id: "Human".into(),
        stats: BTreeMap::from([
            ("STR".into(), 14),
            ("DEX".into(), 16),
            ("CON".into(), 12),
            ("INT".into(), 12),
            ("WIS".into(), 14),
            ("CHA".into(), 10),
        ]),
        advancement: vec![
            AdvancementFrame::new(1, vec![AdvancementLane::primary("Fighter", 1, 10, 0)])
                .with_frame_lens(RuleLens::dnd35().frame),
            AdvancementFrame::new(2, vec![AdvancementLane::primary("Fighter", 2, 6, 0)])
                .with_frame_lens(RuleLens::pf1_core().frame),
        ],
        active_lens_id: Some(LensId::new("ext:pf1_crpg:11skill")),
        horizon_lens: Some(HorizonLens {
            skill_cut: SkillCutLens::new("ext:pf1_crpg:11skill"),
            ..HorizonLens::pf1_core()
        }),
        ..CharacterDraft::default()
    };

    // Unmounted: fail-closed quarantine suppresses Skills & General, keeps Combat & CoreStats available!
    let unmounted_engine = Engine::new(pack.clone());
    let quarantined = unmounted_engine.evaluate(&hybrid_draft);
    assert!(matches!(
        quarantined.domain_validity(SnapshotDomain::Skills),
        DomainValidity::Unavailable { .. }
    ));
    assert!(matches!(
        quarantined.domain_validity(SnapshotDomain::General),
        DomainValidity::Unavailable { .. }
    ));
    assert_eq!(
        quarantined.domain_validity(SnapshotDomain::Combat),
        DomainValidity::Available
    );
    assert!(quarantined.missing_extensions.iter().any(|d| matches!(
        d,
        ExtensionDiagnostic::MissingExtension { pack_id, .. }
            if *pack_id == ExtensionPackId::new("pf1_crpg")
    )));
    assert!(quarantined.projected_skills.is_none());

    // Mounted: mounting `pf1_crpg` clears quarantine and projects the 11-skill cut cleanly!
    pack.rule_lenses.insert(crpg_lens.id.clone(), crpg_lens);
    pack.skill_cuts.insert(cut_crpg.id.clone(), cut_crpg);
    pack.mounted_extensions.push(ExtensionPackManifest {
        pack_id: ExtensionPackId::new("pf1_crpg"),
        semver: "1.0.0".to_string(),
        description: "Test mounted pf1_crpg".to_string(),
        lenses: vec![LensId::new("ext:pf1_crpg:11skill")],
        content_sha256: "a".repeat(64),
    });
    let mounted_engine = Engine::new(pack);
    let active_snap = mounted_engine.evaluate(&hybrid_draft);
    assert!(active_snap.missing_extensions.is_empty());
    assert_eq!(
        active_snap.domain_validity(SnapshotDomain::Skills),
        DomainValidity::Available
    );
    assert_eq!(
        active_snap.active_rule_lens.id,
        LensId::new("ext:pf1_crpg:11skill")
    );
    assert!(active_snap.horizon_lens_overridden);
    let projected = match active_snap.projected_skills {
        Some(p) => p,
        None => panic!("expected projected_skills once pf1_crpg is mounted"),
    };
    assert!(projected.skills.iter().any(|s| s.id == "mobility"));
    assert!(projected.skills.iter().any(|s| s.id == "lore_religion"));

    // Pure tabletop draft evaluated against the SAME pack with pf1_crpg mounted has zero external refs.
    hybrid_draft.active_lens_id = Some(LensId::new("pf1_core"));
    hybrid_draft.horizon_lens = None;
    let pure_snap = mounted_engine.evaluate(&hybrid_draft);
    assert!(pure_snap.missing_extensions.is_empty());
    assert!(!pure_snap.horizon_lens_overridden);
    assert_eq!(pure_snap.active_rule_lens.id, LensId::new("pf1_core"));
    assert!(hybrid_draft.referenced_external_symbols().is_empty());
}

#[test]
fn golden_10_pf1_vs_35e_snapshot_skill_points_and_feat_cadence() {
    let mut pack = CompiledRulePack::default();
    pack.races
        .insert("Elf".to_string(), RaceDefinition::new("Elf", "Elf"));
    pack.classes.insert(
        "Fighter".to_string(),
        ClassDefinition::new("Fighter", "Fighter"),
    );
    pack.classes.insert(
        "Wizard".to_string(),
        ClassDefinition::new("Wizard", "Wizard"),
    );
    let fighter_prog = ClassProgression {
        base_attack_bonus: vec![1, 2, 3, 4, 5],
        fortitude: vec![2, 3, 3, 4, 4],
        reflex: vec![0, 0, 1, 1, 1],
        will: vec![0, 0, 1, 1, 1],
        skill_points_per_level: 2,
        first_level_skill_points: 8,
        hit_die: "1d10".to_string(),
        skill_multiplier: 4,
        levels_per_feat: 3,
        ..ClassProgression::default()
    };
    pack.progressions
        .insert("Fighter".to_string(), fighter_prog.clone());
    pack.progressions.insert("Wizard".to_string(), fighter_prog);
    pack.rule_lenses
        .insert(LensId::new("dnd35"), RuleLens::dnd35());
    pack.rule_lenses
        .insert(LensId::new("pf1_core"), RuleLens::pf1_core());
    pack.default_lens_id = Some(LensId::new("dnd35"));

    let engine = Engine::new(pack);

    let make_l5 = |lens: &str, gestalt: bool| {
        let advancement = (1..=5)
            .map(|lvl| {
                let lanes = if gestalt {
                    vec![
                        AdvancementLane::new("a", "Fighter", lvl, 10, 0),
                        AdvancementLane::new("b", "Wizard", lvl, 4, 0),
                    ]
                } else {
                    vec![AdvancementLane::primary("Fighter", lvl, 10, 0)]
                };
                AdvancementFrame::new(lvl, lanes)
            })
            .collect();
        CharacterDraft {
            id: format!("l5-{lens}-{gestalt}"),
            name: "L5 Lens Parity".into(),
            race_id: "Elf".into(),
            stats: BTreeMap::from([
                ("STR".into(), 14),
                ("DEX".into(), 12),
                ("CON".into(), 12),
                ("INT".into(), 12),
                ("WIS".into(), 10),
                ("CHA".into(), 10),
            ]),
            advancement,
            abilities: vec![
                ("FEAT".into(), "Power Attack".into()),
                ("FEAT".into(), "Cleave".into()),
                ("FEAT".into(), "Weapon Focus".into()),
            ],
            active_lens_id: Some(LensId::new(lens)),
            ..CharacterDraft::default()
        }
    };

    // Single-class L5 PF1: 5 * (2 + 1 INT) = 15 skill points; 3 FEAT slots (1, 3, 5) -> NO overspend!
    let pf1_snap = engine.evaluate(&make_l5("pf1_core", false));
    assert_eq!(pf1_snap.skill_points, 15);
    assert_eq!(pf1_snap.feat_slots, 3);
    assert_eq!(pf1_snap.ability_pools.get("feat").copied(), Some(3));
    assert!(
        !pf1_snap
            .diagnostics
            .iter()
            .any(|d| d.contains("ability pool `feat` overspent")),
        "L5 PF1 with 3 feats must not overspend feat pool: {:?}",
        pf1_snap.diagnostics
    );

    // Single-class L5 3.5e: 8 * (2 + 1 INT) = 24 skill points; 2 FEAT slots (1, 3) -> overspends on 3 feats!
    let d35_snap = engine.evaluate(&make_l5("dnd35", false));
    assert_eq!(d35_snap.skill_points, 24);
    assert_eq!(d35_snap.feat_slots, 2);
    assert_eq!(d35_snap.ability_pools.get("feat").copied(), Some(2));
    assert!(d35_snap
        .diagnostics
        .iter()
        .any(|d| d.contains("ability pool `feat` overspent: spent 3 of 2")));

    // Gestalt L5 PF1 vs 3.5e: same no-4x vs 4x skill-point distinction!
    let pf1_gestalt = engine.evaluate(&make_l5("pf1_core", true));
    let d35_gestalt = engine.evaluate(&make_l5("dnd35", true));
    assert_eq!(pf1_gestalt.skill_points, 15);
    assert_eq!(pf1_gestalt.feat_slots, 3);
    assert_eq!(d35_gestalt.skill_points, 24);
    assert_eq!(d35_gestalt.feat_slots, 2);
}

#[test]
fn golden_11_scoped_extension_quarantine_and_mounted_unknown_lens() {
    let (_, cut_pf1, _, _) = build_core_and_external_cuts();
    let mut pack = CompiledRulePack::default();
    pack.races
        .insert("Human".to_string(), RaceDefinition::new("Human", "Human"));
    pack.classes.insert(
        "Fighter".to_string(),
        ClassDefinition::new("Fighter", "Fighter"),
    );
    pack.progressions.insert(
        "Fighter".to_string(),
        ClassProgression {
            base_attack_bonus: vec![1, 2],
            fortitude: vec![2, 3],
            reflex: vec![0, 0],
            will: vec![0, 0],
            skill_points_per_level: 2,
            first_level_skill_points: 8,
            hit_die: "1d10".to_string(),
            skill_multiplier: 4,
            levels_per_feat: 3,
            ..ClassProgression::default()
        },
    );
    pack.rule_lenses
        .insert(LensId::new("pf1_core"), RuleLens::pf1_core());
    pack.skill_cuts.insert(cut_pf1.id.clone(), cut_pf1);
    pack.default_lens_id = Some(LensId::new("pf1_core"));

    // 1. Missing subordinate extension quarantines ONLY `Companions` — Skills & projected_skills remain available!
    let mut sub_draft = CharacterDraft {
        id: "sub-only-ext".into(),
        name: "Ranger With Ext Pet".into(),
        race_id: "Human".into(),
        stats: BTreeMap::from([
            ("STR".into(), 14),
            ("DEX".into(), 14),
            ("CON".into(), 12),
            ("INT".into(), 12),
            ("WIS".into(), 14),
            ("CHA".into(), 10),
        ]),
        advancement: vec![AdvancementFrame::new(
            1,
            vec![AdvancementLane::primary("Fighter", 1, 10, 0)],
        )],
        active_lens_id: Some(LensId::new("pf1_core")),
        subordinates: vec![SubordinateEntity {
            id: "pet_1".into(),
            name: "Ext Wolf".into(),
            kind: SubordinateKind::AnimalCompanion,
            is_active: true,
            within_master_reach: true,
            scaling_track: Some(ScalingTrackId::new("ext:pet_pack:wolf_track")),
            level_offset: 0,
            hp_rule: SubordinateHpRule::OwnHitDice {
                racial_hd_count: 2,
                hit_die_sides: 8,
                rolled_hp: 10,
                flat_bonus_hp: 0,
            },
            share_master_bab: false,
            share_master_base_saves: false,
            stat_dag: StatDag::default(),
            master_grants: Vec::new(),
            nested_subordinates: Vec::new(),
        }],
        ..CharacterDraft::default()
    };

    let unmounted_engine = Engine::new(pack.clone());
    let sub_snap = unmounted_engine.evaluate(&sub_draft);
    assert!(matches!(
        sub_snap.domain_validity(SnapshotDomain::Companions),
        DomainValidity::Unavailable { .. }
    ));
    assert_eq!(
        sub_snap.domain_validity(SnapshotDomain::Skills),
        DomainValidity::Available
    );
    assert_eq!(
        sub_snap.domain_validity(SnapshotDomain::General),
        DomainValidity::Available
    );
    assert!(
        sub_snap.projected_skills.is_some(),
        "Skills domain was not quarantined, so projected_skills must remain populated"
    );

    // 2. Adding an `fcb.target` referencing the same unmounted pack ALSO quarantines `General`.
    sub_draft.fcb_choices.push(FcbChoice::new(
        1,
        "fighter",
        "bonus_channel",
        rat(1, 1),
        Some(FcbChoiceTarget::Channel(ChannelId::new(
            "ext:pet_pack:bonded_pool",
        ))),
    ));
    let fcb_snap = unmounted_engine.evaluate(&sub_draft);
    assert!(matches!(
        fcb_snap.domain_validity(SnapshotDomain::Companions),
        DomainValidity::Unavailable { .. }
    ));
    assert!(matches!(
        fcb_snap.domain_validity(SnapshotDomain::General),
        DomainValidity::Unavailable { .. }
    ));
    assert_eq!(
        fcb_snap.domain_validity(SnapshotDomain::Skills),
        DomainValidity::Available
    );
    assert!(fcb_snap.projected_skills.is_some());

    // 3. Unknown lens ID inside a *mounted* extension emits `unknown active rule lens` instead of silent fallback.
    pack.mounted_extensions.push(ExtensionPackManifest {
        pack_id: ExtensionPackId::new("pf1_crpg"),
        semver: "1.0.0".to_string(),
        description: "Mounted crpg pack".to_string(),
        lenses: vec![LensId::new("ext:pf1_crpg:11skill")],
        content_sha256: "b".repeat(64),
    });
    let mounted_engine = Engine::new(pack);
    let bad_lens_draft = CharacterDraft {
        id: "mounted-unknown-lens".into(),
        name: "Bad Mounted Lens".into(),
        race_id: "Human".into(),
        stats: BTreeMap::from([
            ("STR".into(), 14),
            ("DEX".into(), 12),
            ("CON".into(), 12),
            ("INT".into(), 10),
            ("WIS".into(), 10),
            ("CHA".into(), 10),
        ]),
        advancement: vec![AdvancementFrame::new(
            1,
            vec![AdvancementLane::primary("Fighter", 1, 10, 0)],
        )],
        active_lens_id: Some(LensId::new("ext:pf1_crpg:no_such_lens")),
        ..CharacterDraft::default()
    };
    let bad_snap = mounted_engine.evaluate(&bad_lens_draft);
    assert!(bad_snap.missing_extensions.is_empty());
    assert!(bad_snap
        .diagnostics
        .iter()
        .any(|d| d.contains("unknown active rule lens `ext:pf1_crpg:no_such_lens`")));
    assert!(matches!(
        bad_snap.domain_validity(SnapshotDomain::Skills),
        DomainValidity::Unavailable { .. }
    ));
    assert!(bad_snap.projected_skills.is_none());
}
