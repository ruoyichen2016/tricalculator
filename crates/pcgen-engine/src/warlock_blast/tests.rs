use super::{
    apply_blast_essence_condition_to_ledger, delivery::validate_blast_delivery_inputs,
    essences::validate_repelling_impact, resolve_eldritch_blast_six_stage, start_eldritch_blast_vm,
    tactics::map_confusion_percentile, warlock_blast_damage_kind, WarlockBlastPipelineRequest,
    WarlockBlastVmRequest,
};
use crate::combat::{apply_condition_suppression, ConditionSuppressionPreset};
use crate::mechanism_vm::{
    ConcealmentGateConfig, DamageDefenseContext, DamageSplitRule, MechanismVm, PreRollPoolConfig,
    RollAnswer, RollPipelineConfig, SaveMitigationInput, TargetHpState, VmStep,
};
use crate::EngineError;
use pcgen_core::abstract_values::DiceTerm;
use pcgen_core::encounter_ledger::EncounterLedger;
use pcgen_core::mechanisms::{
    ActorId, ConditionId, DamageKindTag, RollPoolPolicy, SaveDamageEffect,
};
use pcgen_core::rule_lens::DrClosureLens;
use pcgen_core::weapon_modes::AttackDelivery;
use pcgen_core::{
    class_play::{SceneActor, TargetBody, TargetPath},
    combat::ConfusionBehavior,
    warlock::{BlastEssence, RepellingImpact},
};
use std::collections::{BTreeMap, BTreeSet};

fn actor_at(x: i32, y: i32) -> SceneActor {
    SceneActor {
        body: TargetBody::Living,
        creature_type: "Humanoid".into(),
        dead: false,
        allied: false,
        willing: false,
        unconscious: false,
        x,
        y,
        space: 5,
        touch_reach_feet: 5,
        path: TargetPath::Clear,
    }
}

#[test]
fn blast_delivery_input_bounds_reject_invalid_rolls_and_concealment() {
    assert_eq!(validate_blast_delivery_inputs(1, 0, 0, 0), Ok(()));
    assert_eq!(validate_blast_delivery_inputs(20, 50, 50, 50), Ok(()));

    for args in [
        (0, 0, 0, 0),
        (21, 0, 0, 0),
        (10, 51, 0, 0),
        (10, 0, 51, 0),
        (10, 0, 0, 51),
    ] {
        assert!(matches!(
            validate_blast_delivery_inputs(args.0, args.1, args.2, args.3),
            Err(EngineError::InvalidInput(_))
        ));
    }
}

#[test]
fn repelling_impact_validation_checks_geometry_and_collision_dice() {
    let observer = actor_at(0, 0);
    let victim = actor_at(2, 0);

    let full_push = RepellingImpact {
        distance_die: 4,
        travelled_feet: 20,
        destination_x: 6,
        destination_y: 0,
        directly_away: true,
        solid_collision: false,
        collision_dice: vec![],
    };
    assert_eq!(
        validate_repelling_impact(&full_push, &observer, &victim),
        Ok(0)
    );

    let collision_push = RepellingImpact {
        distance_die: 5,
        travelled_feet: 20,
        destination_x: 6,
        destination_y: 0,
        directly_away: true,
        solid_collision: true,
        collision_dice: vec![4, 6],
    };
    assert_eq!(
        validate_repelling_impact(&collision_push, &observer, &victim),
        Ok(10)
    );

    let short_without_collision = RepellingImpact {
        distance_die: 4,
        travelled_feet: 15,
        destination_x: 5,
        destination_y: 0,
        directly_away: true,
        solid_collision: false,
        collision_dice: vec![],
    };
    assert!(matches!(
        validate_repelling_impact(&short_without_collision, &observer, &victim),
        Err(EngineError::InvalidInput(_))
    ));

    let toward_caster = RepellingImpact {
        distance_die: 2,
        travelled_feet: 10,
        destination_x: 0,
        destination_y: 0,
        directly_away: true,
        solid_collision: false,
        collision_dice: vec![],
    };
    assert!(matches!(
        validate_repelling_impact(&toward_caster, &observer, &victim),
        Err(EngineError::InvalidInput(_))
    ));

    let bad_collision_dice = RepellingImpact {
        collision_dice: vec![7, 2],
        ..collision_push
    };
    assert!(matches!(
        validate_repelling_impact(&bad_collision_dice, &observer, &victim),
        Err(EngineError::InvalidInput(_))
    ));
}

#[test]
fn confusion_percentile_maps_every_band_and_rejects_out_of_range() {
    assert_eq!(
        map_confusion_percentile(1),
        Ok(ConfusionBehavior::AttackCaster)
    );
    assert_eq!(
        map_confusion_percentile(10),
        Ok(ConfusionBehavior::AttackCaster)
    );
    assert_eq!(
        map_confusion_percentile(11),
        Ok(ConfusionBehavior::ActNormally)
    );
    assert_eq!(
        map_confusion_percentile(20),
        Ok(ConfusionBehavior::ActNormally)
    );
    assert_eq!(map_confusion_percentile(21), Ok(ConfusionBehavior::Babble));
    assert_eq!(map_confusion_percentile(50), Ok(ConfusionBehavior::Babble));
    assert_eq!(
        map_confusion_percentile(51),
        Ok(ConfusionBehavior::FleeCaster)
    );
    assert_eq!(
        map_confusion_percentile(70),
        Ok(ConfusionBehavior::FleeCaster)
    );
    assert_eq!(
        map_confusion_percentile(71),
        Ok(ConfusionBehavior::AttackNearest)
    );
    assert_eq!(
        map_confusion_percentile(100),
        Ok(ConfusionBehavior::AttackNearest)
    );

    assert!(matches!(
        map_confusion_percentile(0),
        Err(EngineError::InvalidInput(_))
    ));
    assert!(matches!(
        map_confusion_percentile(101),
        Err(EngineError::InvalidInput(_))
    ));
}

#[test]
fn warlock_blast_six_stage_empower_maximize_and_essence_damage_kinds() {
    assert_eq!(warlock_blast_damage_kind(None), DamageKindTag::Untyped);
    assert_eq!(
        warlock_blast_damage_kind(Some(BlastEssence::BrimstoneBlast)),
        DamageKindTag::Fire
    );
    assert_eq!(
        warlock_blast_damage_kind(Some(BlastEssence::HellrimeBlast)),
        DamageKindTag::Cold
    );
    assert_eq!(
        warlock_blast_damage_kind(Some(BlastEssence::VitriolicBlast)),
        DamageKindTag::Acid
    );
    assert_eq!(
        warlock_blast_damage_kind(Some(BlastEssence::UtterdarkBlast)),
        DamageKindTag::Negative
    );

    // Brimstone Eldritch Cone (Empower + Maximize on 2d8 + 10 with roll=10):
    // Stage 1 Raw = (16 + 10) + floor((10 + 10)/2) = 36
    // Stage 2 Save (failed Improved Evasion -> half) = 18
    // Stage 3 Vulnerability (Fire x1.5) = 27
    // Stage 4 Absorb (Fire 10) = 17
    // Stage 5 Energy Resist (Fire 5) = 12
    // Stage 6a Split (Shield Other 1/2) = 6 to protector, 6 to target
    // Stage 6b TempHP 4 absorbs 4 -> 2 lethal HP applied (40 -> 38)
    let report = match resolve_eldritch_blast_six_stage(&WarlockBlastPipelineRequest {
        label: "Empowered Maximized Brimstone Blast".to_string(),
        essence: Some(BlastEssence::BrimstoneBlast),
        dice: DiceTerm::new(2, 8, 10),
        rolled_dice_sum: 10,
        empowered: true,
        maximized: true,
        save: Some(SaveMitigationInput {
            saved: false,
            effect: SaveDamageEffect::ImprovedEvasion,
        }),
        vulnerabilities: BTreeSet::from([DamageKindTag::Fire]),
        immunities: BTreeSet::new(),
        absorb_pools: BTreeMap::from([(DamageKindTag::Fire, 10)]),
        energy_resistances: BTreeMap::from([(DamageKindTag::Fire, 5)]),
        splits: vec![DamageSplitRule {
            linked_actor: ActorId::new("paladin_protector"),
            fraction_numerator: 1,
            fraction_denominator: 2,
            label: "Shield Other".to_string(),
        }],
        target_hp: TargetHpState {
            max_hp: 50,
            current_hp: 40,
            current_temp_hp: 4,
            con_score: 14,
            rage_hp_mode: None,
        },
    }) {
        Ok(r) => r,
        Err(err) => panic!("brimstone 6-stage pipeline failed: {err}"),
    };
    let trace = &report.component_traces[0];
    assert_eq!(trace.stage_1_raw, 36);
    assert_eq!(trace.stage_2_after_save, 18);
    assert_eq!(trace.stage_3_after_vulnerability, 27);
    assert_eq!(trace.stage_4_after_immunity_absorb, 17);
    assert_eq!(trace.stage_5_after_dr_resist, 12);
    assert_eq!(report.split_transfers[0].amount, 6);
    assert_eq!(report.temp_hp_absorbed, 4);
    assert_eq!(report.lethal_hp_applied, 2);
    assert_eq!(report.resulting_hp.current_hp, 38);

    // Unmodified Untyped Eldritch Blast bypasses Fire Resistance completely!
    let untyped = match resolve_eldritch_blast_six_stage(&WarlockBlastPipelineRequest {
        label: "Eldritch Blast".to_string(),
        essence: None,
        dice: DiceTerm::dice_only(5, 6),
        rolled_dice_sum: 20,
        empowered: true,
        maximized: false,
        save: None,
        vulnerabilities: BTreeSet::from([DamageKindTag::Fire]),
        immunities: BTreeSet::from([DamageKindTag::Fire]),
        absorb_pools: BTreeMap::from([(DamageKindTag::Fire, 50)]),
        energy_resistances: BTreeMap::from([(DamageKindTag::Fire, 30)]),
        splits: Vec::new(),
        target_hp: TargetHpState {
            max_hp: 50,
            current_hp: 50,
            current_temp_hp: 0,
            con_score: 14,
            rage_hp_mode: None,
        },
    }) {
        Ok(r) => r,
        Err(err) => panic!("untyped blast failed: {err}"),
    };
    assert_eq!(untyped.component_traces[0].stage_1_raw, 30); // 20 + floor(20/2)
    assert_eq!(untyped.component_traces[0].resist_reduced, 0);
    assert_eq!(untyped.lethal_hp_applied, 30);
}

#[test]
fn warlock_blast_vm_resumes_roll_and_damage_and_essence_conditions_obey_suppression_masks() {
    let mut ledger = EncounterLedger::new();
    let warlock = ActorId::new("warlock");
    let target = ActorId::new("troll");

    // Improved Precise Shot ignores 20% non-total concealment; Fortune rolls 2d20 take high;
    // Empower + Maximize on 2d8 + 10 vs Troll Fire vulnerability (x1.5).
    let step1 = start_eldritch_blast_vm(
        &ledger,
        &WarlockBlastVmRequest {
            caster: warlock.clone(),
            target: target.clone(),
            label: "Brimstone Blast".to_string(),
            essence: Some(BlastEssence::BrimstoneBlast),
            dice: DiceTerm::new(2, 8, 10),
            empowered: true,
            maximized: true,
            roll_config: RollPipelineConfig {
                label: "Brimstone Ray".to_string(),
                delivery: AttackDelivery::Projectile,
                base_modifier: 9,
                target_dc: Some(13),
                crit_profile: None,
                stack_crit_doublers: false,
                pre_roll: PreRollPoolConfig {
                    policies: vec![RollPoolPolicy::RollTwiceTakeHighest],
                },
                concealment: Some(ConcealmentGateConfig {
                    base_miss_chance_percent: 20,
                    total_concealment: false,
                    ignore_non_total_concealment: true,
                    reroll_miss_on_fail: false,
                }),
                post_roll_interrupts: Vec::new(),
            },
            damage_defense: DamageDefenseContext {
                save: None,
                vulnerabilities: BTreeSet::from([DamageKindTag::Fire]),
                immunities: BTreeSet::new(),
                absorb_pools: BTreeMap::new(),
                dr_entries: Vec::new(),
                energy_resistances: BTreeMap::new(),
                splits: Vec::new(),
                target_hp: TargetHpState {
                    max_hp: 63,
                    current_hp: 63,
                    current_temp_hp: 0,
                    con_score: 20,
                    rage_hp_mode: None,
                },
                dr_closure: DrClosureLens::Pf1EnhancementClosure,
            },
        },
    );
    let (atk_req, cont1) = match step1 {
        Ok(VmStep::AwaitRoll {
            request,
            continuation,
        }) => (request, *continuation),
        other => panic!("expected primary 2d20 attack prompt, got {other:?}"),
    };
    assert_eq!(atk_req.dice_count, 2);

    let (dmg_req, cont2) =
        match MechanismVm::resume(cont1, RollAnswer::new(atk_req.request_id, vec![2, 14])) {
            Ok(VmStep::AwaitRoll {
                request,
                continuation,
            }) => (request, *continuation),
            other => panic!("expected 2d8 damage prompt, got {other:?}"),
        };
    assert_eq!(dmg_req.dice_count, 2);
    assert_eq!(dmg_req.sides, 8);

    // Roll 2d8 = [4, 5] (sum 9) -> Raw = 26 + floor(19/2) = 35; Fire Vulnerability x1.5 = 52!
    let final_out =
        match MechanismVm::resume(cont2, RollAnswer::new(dmg_req.request_id, vec![4, 5])) {
            Ok(VmStep::Complete(out)) => *out,
            other => panic!("expected VM completion, got {other:?}"),
        };
    let report = match final_out.damage_report {
        Some(r) => r,
        None => panic!("expected 6-stage damage report"),
    };
    assert_eq!(report.component_traces[0].stage_1_raw, 35);
    assert_eq!(report.component_traces[0].stage_3_after_vulnerability, 52);
    assert_eq!(report.resulting_hp.current_hp, 11);

    // Essence conditions recorded in EncounterLedger are non-destructively suppressed by
    // Remove Fear (shaken) and Death Ward (negative_level), resuming when masks expire!
    let cleric = ActorId::new("cleric");
    assert!(apply_blast_essence_condition_to_ledger(
        &mut ledger,
        "cast1",
        &target,
        BlastEssence::FrightfulBlast,
    )
    .is_ok());
    assert!(apply_blast_essence_condition_to_ledger(
        &mut ledger,
        "cast2",
        &target,
        BlastEssence::UtterdarkBlast,
    )
    .is_ok());
    assert!(ledger.has_effective_condition(&target, &ConditionId::new("shaken")));
    assert!(ledger.has_effective_condition(&target, &ConditionId::new("negative_level")));

    assert!(apply_condition_suppression(
        &mut ledger,
        &cleric,
        &target,
        ConditionSuppressionPreset::RemoveFear,
        Some(2),
    )
    .is_ok());
    assert!(apply_condition_suppression(
        &mut ledger,
        &cleric,
        &target,
        ConditionSuppressionPreset::DeathWard,
        Some(3),
    )
    .is_ok());
    assert!(!ledger.has_effective_condition(&target, &ConditionId::new("shaken")));
    assert!(!ledger.has_effective_condition(&target, &ConditionId::new("negative_level")));

    // Advance 2 rounds: Remove Fear expires -> Frightful shaken resumes; Death Ward still suppresses Utterdark!
    assert!(ledger.advance_rounds(2).is_ok());
    assert!(ledger.has_effective_condition(&target, &ConditionId::new("shaken")));
    assert!(!ledger.has_effective_condition(&target, &ConditionId::new("negative_level")));

    // Advance 1 more round: Death Ward expires -> Utterdark negative levels resume intact!
    assert!(ledger.advance_rounds(1).is_ok());
    assert!(ledger.has_effective_condition(&target, &ConditionId::new("negative_level")));
}

#[test]
fn warlock_blast_ledger_tracks_invocations_brimstone_lockouts_and_resilience() {
    use super::ledger::{
        cease_warlock_invocation_in_ledger, is_warlock_invocation_active_in_ledger,
        is_warlock_lockout_active, record_warlock_invocation_in_ledger, record_warlock_lockout,
        sync_warlock_blast_to_ledger, BRIMSTONE_LOCKOUT_KIND, WARLOCK_RESILIENCE_POOL_ID,
    };
    use pcgen_core::{
        class_play::ClassPlay,
        tactics::WarlockResilience,
        warlock::{ActiveSkillInvocation, BrimstoneBurn},
    };

    let mut ledger = EncounterLedger::default();
    let self_actor = ActorId::new("self");
    let goblin = ActorId::new("goblin");

    // Invocation clock lifecycle in EncounterLedger Table 3.
    assert!(record_warlock_invocation_in_ledger(
        &mut ledger,
        &self_actor,
        "see_the_unseen",
        "See the Unseen",
        Some(10),
    )
    .is_ok());
    assert!(is_warlock_invocation_active_in_ledger(
        &ledger,
        &self_actor,
        "see_the_unseen"
    ));
    assert!(cease_warlock_invocation_in_ledger(&mut ledger, &self_actor, "see_the_unseen").is_ok());
    assert!(!is_warlock_invocation_active_in_ledger(
        &ledger,
        &self_actor,
        "see_the_unseen"
    ));

    // Per-target Brimstone lockout in EncounterLedger Table 7 expires after 6s (1 round).
    assert!(record_warlock_lockout(
        &mut ledger,
        &self_actor,
        BRIMSTONE_LOCKOUT_KIND,
        Some(&goblin),
        6,
        "Brimstone 2d6 per-round cap",
    )
    .is_ok());
    assert!(is_warlock_lockout_active(
        &ledger,
        &self_actor,
        BRIMSTONE_LOCKOUT_KIND,
        Some(&goblin)
    ));
    assert!(ledger.advance_rounds(1).is_ok());
    assert!(!is_warlock_lockout_active(
        &ledger,
        &self_actor,
        BRIMSTONE_LOCKOUT_KIND,
        Some(&goblin)
    ));

    // ClassPlay -> EncounterLedger sync projects invocations, Brimstone burns/lockouts, and Fiendish Resilience.
    let mut play = ClassPlay::default();
    play.scene.encounter.seconds = 12;
    play.combat.tactics.warlock_skill_invocations.insert(
        "Devil's Sight".into(),
        ActiveSkillInvocation {
            caster_level: 8,
            expires: 86412,
            save: None,
        },
    );
    play.combat.tactics.brimstone_burns.insert(
        "blast_1".into(),
        BrimstoneBurn {
            target: "goblin".into(),
            next_tick: 18,
            expires: 24,
        },
    );
    play.combat
        .tactics
        .brimstone_last_damage
        .insert("goblin".into(), 12);
    play.scene
        .resources
        .daily
        .insert("warlock_fiendish_resilience".into(), 1);
    play.combat.tactics.warlock_resilience = Some(WarlockResilience {
        expires: 132,
        fast_healing: 1,
        last_turn: 1,
    });

    assert!(sync_warlock_blast_to_ledger(&play, &mut ledger).is_ok());
    assert!(is_warlock_invocation_active_in_ledger(
        &ledger,
        &self_actor,
        "devil_s_sight"
    ));
    assert!(is_warlock_lockout_active(
        &ledger,
        &self_actor,
        BRIMSTONE_LOCKOUT_KIND,
        Some(&goblin)
    ));
    assert_eq!(
        crate::primitives::pool::ledger_pool_counter(
            &ledger,
            &self_actor,
            &pcgen_core::mechanisms::PoolId::new(WARLOCK_RESILIENCE_POOL_ID),
            1
        )
        .remaining(),
        0
    );
}
