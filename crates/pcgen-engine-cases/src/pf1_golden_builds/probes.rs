//! Live PF1 engine subsystem probes executed per golden build.

use super::{Pf1GoldenBuildCase, Pf1GoldenCheckResult, Pf1SubsystemProbe};
use pcgen_core::abstract_values::{
    BabGrade, ContainerKind, DiceTerm, MetamagicAdjustment, SaveGrade,
};
use pcgen_core::coords::{ScalingTrackId, SlotPath};
use pcgen_core::creature_body::{
    build_race_slot_tree, compose_racial_patches_strict, resolve_race_art_patches,
};
use pcgen_core::decisions::DecisionRecord;
use pcgen_core::encounter_ledger::EncounterLedger;
use pcgen_core::facet_mask::FacetMask;
use pcgen_core::mechanisms::{ActionEconomyCost, ActorId, AuraConsent, PoolId, PoolResetCadence};
use pcgen_core::rational::Rational;
use pcgen_core::slot_algebra::{
    AlignedClassAdvance, AlterDelta, AttrDelta, AttrValue, ChassisSpec, DecisionSlotSpec,
    DomainQuery, PrepModel, RebindCadence, SaveGrades, SlotNode, SlotPatch, SlotPayload, SlotTree,
};
use pcgen_core::weapon_modes::{
    AttackDelivery, CreatureSize, DieSizeChart, DrawAction, PostThrowState, WeaponSpec,
    WeaponUsageMode, WieldTopology,
};
use pcgen_engine::bard::skald_rage::{
    resolve_inspired_rage_for_party, set_inspired_rage_consent, start_skald_inspired_rage,
    AllyRageProfile, RageEdition, RageProfile, SkaldInspiredRageProfile,
};
use pcgen_engine::magic::{
    dragon_disciple_slot_tree, eldritch_scion_slot_patch, mystic_theurge_slot_tree,
    register_arcane_reservoir, ArcanistCastRequest, ArcanistHybridDeck, ArcanistPreparedEntry,
    ClassTrackPrepModel, QuickStudyRequest,
};
use pcgen_engine::martial::{
    apply_witch_hex, cackle_extend_hexes, evaluate_flying_blade_throw,
    resolve_opportune_parry_and_riposte, EvilEyeFacet, FlyingBladeThrowRequest,
    OpportuneParryRequest, PolymorphSizeTracker, SizeEffectKind, WitchHexKind, WitchHexRequest,
    POOL_SWASHBUCKLER_PANACHE,
};
use pcgen_engine::mechanism_vm::PreRollPoolConfig;
use pcgen_engine::shield_ally::dynamic_flex::{
    default_combat_flex_catalog, MartialFlexibilityRequest,
};
use pcgen_engine::{CharacterDraft, CharacterSnapshot, Engine};
use pcgen_engine_core::wield_eval::{
    FeatureDeliveryScope, OffTurnReactionQuery, StatReplacementRule, WeaponEvalContext,
};
use std::collections::{BTreeMap, BTreeSet};

fn probe_result(
    check: impl Into<String>,
    expected: impl Into<String>,
    actual: impl Into<String>,
    passed: bool,
    failure_msg: impl FnOnce() -> String,
) -> Pf1GoldenCheckResult {
    Pf1GoldenCheckResult {
        check: check.into(),
        expected: expected.into(),
        actual: actual.into(),
        passed,
        diagnostic: (!passed).then(failure_msg),
    }
}

fn probe_hybrid_eldritch_scion(
    engine: &Engine,
    snap: &CharacterSnapshot,
    expected_il: u32,
) -> Pf1GoldenCheckResult {
    let magus_magic_path = engine
        .pack()
        .slot_trees
        .get("Magus")
        .and_then(|tree| tree.magic_tracks().first().map(|(path, _)| (*path).clone()));
    let prep_mutated = magus_magic_path.and_then(|path| {
        let patch = eldritch_scion_slot_patch(path);
        engine
            .as_core()
            .effective_class_slot_tree("Magus", &[patch])
            .ok()
            .map(|tree| {
                let model = ClassTrackPrepModel::from_slot_tree(&tree);
                let cha_ability = tree
                    .magic_tracks()
                    .first()
                    .is_some_and(|(_, spec)| spec.casting_ability == "CHA");
                model == ClassTrackPrepModel::Native(PrepModel::SpontaneousKnown) && cha_ability
            })
    }) == Some(true);

    let warblade_il = snap
        .martial_adept
        .as_ref()
        .and_then(|ma| {
            ma.tracks
                .iter()
                .find(|track| track.class_id.eq_ignore_ascii_case("Warblade"))
        })
        .map(|track| track.initiator_level)
        .unwrap_or(0);
    let passed = prep_mutated && warblade_il == expected_il;
    probe_result(
        "probe.hybrid_eldritch_scion",
        format!("SpontaneousKnown(CHA) + Warblade IL {expected_il}"),
        format!("mutated={prep_mutated}, warblade_il={warblade_il}"),
        passed,
        || {
            format!(
                "Eldritch Scion mutation={prep_mutated}, Warblade IL expected {expected_il}, got {warblade_il}"
            )
        },
    )
}

fn probe_flying_blade_and_warpriest(
    swash_level: u32,
    expected_precise: i32,
    expected_sacred_sides: u32,
) -> Pf1GoldenCheckResult {
    let dagger = WeaponSpec {
        id: "dagger_blinkback".to_string(),
        name: "Dagger".to_string(),
        base_damage: DiceTerm::dice_only(1, 4),
        base_size: CreatureSize::Medium,
        crit_profile: pcgen_core::abstract_values::CritProfile::new(2, 0, 0),
        crit_multiplier: pcgen_core::abstract_values::D20Mult::new(2),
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
                post_throw_state: PostThrowState::ImmediateReturn,
            },
        ],
    };
    let ctx = WeaponEvalContext {
        ability_mods: BTreeMap::from([("STR".into(), 1), ("DEX".into(), 4)]),
        has_weapon_finesse: true,
        has_quick_draw: true,
        stat_replacements: vec![StatReplacementRule {
            source: "Slashing Grace".into(),
            weapon_id_filter: Some("dagger_blinkback".into()),
            scope: FeatureDeliveryScope::OnlyDelivery(AttackDelivery::Melee),
            replaces_attack: true,
            replaces_damage: true,
            ability: "DEX".into(),
        }],
        ..WeaponEvalContext::default()
    };
    let swash = ActorId::new("flying_blade_warpriest");
    let throw_eval = evaluate_flying_blade_throw(&FlyingBladeThrowRequest {
        swashbuckler: swash.clone(),
        weapon: dagger.clone(),
        eval_ctx: ctx,
        swashbuckler_level: swash_level,
        distance_feet: 20,
        current_panache: 3,
        has_backup_weapon_in_hand: false,
    });
    let mut ledger = EncounterLedger::new();
    ledger.register_pool(
        swash.clone(),
        PoolId::new(POOL_SWASHBUCKLER_PANACHE),
        3,
        PoolResetCadence::Daily,
    );
    let parry_eval = resolve_opportune_parry_and_riposte(
        &mut ledger,
        &OpportuneParryRequest {
            defender: swash,
            weapon: dagger,
            reaction_query: OffTurnReactionQuery {
                last_attack_delivery: Some(AttackDelivery::Thrown),
                last_thrown_post_state: Some(PostThrowState::ImmediateReturn),
                has_backup_weapon_in_hand: false,
                active_topology: WieldTopology::OneHanded,
            },
            defender_size: CreatureSize::Medium,
            attacker_size: CreatureSize::Medium,
            parry_attack_bonus: 13,
            incoming_attack_label: "Ogre Strike".into(),
            incoming_attack_bonus: 10,
            defender_ac: 20,
            remaining_aoos: 2,
            defender_has_immediate_action: true,
            incoming_pre_roll: PreRollPoolConfig::default(),
            incoming_concealment: None,
        },
        vec![12],
        Some(15),
        None,
    );

    let mut tracker = PolymorphSizeTracker::new(CreatureSize::Medium);
    let _ = tracker.apply_effect(
        "spell:enlarge_person",
        "Enlarge Person",
        SizeEffectKind::NonPolymorphDelta { size_delta: 1 },
        1,
        Some(10),
    );
    let die_eval = tracker.evaluate_weapon_base_die(
        1,
        DiceTerm::dice_only(1, 4),
        CreatureSize::Medium,
        Some((DiceTerm::dice_only(1, 6), CreatureSize::Medium)),
        DieSizeChart::Pf1Unified2015,
    );

    match (throw_eval, parry_eval) {
        (Ok(thrown), Ok(parry)) => {
            let passed = thrown.damage_ability == "STR"
                && thrown.precise_strike_bonus == expected_precise
                && thrown.off_turn_parry_readiness.can_parry_or_react_melee
                && parry.parried
                && parry.riposte_permitted
                && die_eval.final_die.sides == expected_sacred_sides;
            probe_result(
                "probe.flying_blade_parry_and_sacred_weapon",
                format!(
                    "thrown_dmg=STR, precise={expected_precise}, parried=true, sacred=1d{expected_sacred_sides}"
                ),
                format!(
                    "thrown_dmg={}, precise={}, parried={}, sacred={}d{}",
                    thrown.damage_ability,
                    thrown.precise_strike_bonus,
                    parry.parried,
                    die_eval.final_die.count,
                    die_eval.final_die.sides
                ),
                passed,
                || {
                    format!(
                        "Flying Blade/Warpriest probe mismatch: thrown_dmg={}, precise={}, parried={}, sacred_sides={}",
                        thrown.damage_ability,
                        thrown.precise_strike_bonus,
                        parry.parried,
                        die_eval.final_die.sides
                    )
                },
            )
        }
        (Err(err), _) | (_, Err(err)) => probe_result(
            "probe.flying_blade_parry_and_sacred_weapon",
            "ok",
            err.to_string(),
            false,
            || format!("Flying Blade probe error: {err}"),
        ),
    }
}

fn probe_arcanist_quick_study_metamixing(
    engine: &Engine,
    draft: &CharacterDraft,
    exp_res_qs: u32,
    exp_res_meta: u32,
    exp_slot_lvl: u32,
) -> Pf1GoldenCheckResult {
    let actor = ActorId::new(&draft.id);
    let mut deck = ArcanistHybridDeck {
        track_key: "Arcanist".into(),
        prepared_distinct_table: BTreeMap::from([(1, 5), (2, 3), (3, 2)]),
        cast_slots_table: BTreeMap::from([(1, 4), (2, 4), (3, 3)]),
        bonus_cast_slots: BTreeMap::new(),
        prepared_distinct: BTreeMap::new(),
        cast_slots_spent: BTreeMap::new(),
        spellbook_known: BTreeMap::from([
            ("Magic Missile".into(), 1),
            ("Shield".into(), 1),
            ("Fireball".into(), 3),
        ]),
        has_quick_study: true,
        has_metamixing: true,
        max_spell_level: 3,
    };
    if let Err(err) = deck.prepare_distinct_entry(ArcanistPreparedEntry::plain("Magic Missile", 1))
    {
        return probe_result(
            "probe.arcanist_quick_study_metamixing",
            "ok",
            err.to_string(),
            false,
            || format!("Arcanist prepare Magic Missile failed: {err}"),
        );
    }
    if let Err(err) = deck.prepare_distinct_entry(ArcanistPreparedEntry::plain("Fireball", 3)) {
        return probe_result(
            "probe.arcanist_quick_study_metamixing",
            "ok",
            err.to_string(),
            false,
            || format!("Arcanist prepare Fireball failed: {err}"),
        );
    }

    let mut ledger = EncounterLedger::new();
    register_arcane_reservoir(&mut ledger, actor.clone(), 6);
    let qs = engine.arcanist_quick_study(
        &mut deck,
        &mut ledger,
        &QuickStudyRequest {
            actor: actor.clone(),
            level: 1,
            remove_spell: "Magic Missile".into(),
            add_spell: "Shield".into(),
        },
    );
    let Ok(qs) = qs else {
        return probe_result(
            "probe.arcanist_quick_study_metamixing",
            "quick_study ok",
            format!("{qs:?}"),
            false,
            || format!("Quick Study failed: {qs:?}"),
        );
    };

    let cast = engine.arcanist_cast_spell(
        draft,
        &mut deck,
        &mut ledger,
        &ArcanistCastRequest {
            actor,
            prepared_slot_level: 3,
            spell: "Fireball".into(),
            cast_metamagic: BTreeSet::from(["Silent Spell".to_string()]),
            metamagic_adjustments: BTreeMap::from([(
                "Silent Spell".into(),
                MetamagicAdjustment::new(1, 0, 0),
            )]),
            spell_metamagic_reduction: 1,
            use_metamixing: true,
            base_casting_time: ActionEconomyCost::Standard,
        },
    );
    let Ok(cast) = cast else {
        return probe_result(
            "probe.arcanist_quick_study_metamixing",
            "metamixing cast ok",
            format!("{cast:?}"),
            false,
            || format!("Metamixing cast failed: {cast:?}"),
        );
    };

    let passed = qs.added_spell == "Shield"
        && qs.reservoir_remaining == exp_res_qs
        && cast.metamixing_used
        && !cast.increases_casting_time
        && cast.effective_action_cost == ActionEconomyCost::Standard
        && cast.combined_effective_slot_level == exp_slot_lvl
        && cast.reservoir_remaining == exp_res_meta;
    probe_result(
        "probe.arcanist_quick_study_metamixing",
        format!("qs_res={exp_res_qs}, meta_res={exp_res_meta}, slot={exp_slot_lvl}, standard=true"),
        format!(
            "qs_res={}, meta_res={}, slot={}, standard={}",
            qs.reservoir_remaining,
            cast.reservoir_remaining,
            cast.combined_effective_slot_level,
            !cast.increases_casting_time
        ),
        passed,
        || {
            format!(
                "Arcanist Quick Study + Metamixing mismatch: qs_res={}, meta_res={}, slot={}",
                qs.reservoir_remaining,
                cast.reservoir_remaining,
                cast.combined_effective_slot_level
            )
        },
    )
}

fn probe_mystic_theurge_dual_track(
    engine: &Engine,
    draft: &CharacterDraft,
    exp_wiz: i32,
    exp_clr: i32,
    exp_scribes: u32,
) -> Pf1GoldenCheckResult {
    let Ok(mt_tree) = mystic_theurge_slot_tree(true, false) else {
        return probe_result(
            "probe.mystic_theurge_dual_track",
            "mt_tree ok",
            "error",
            false,
            || "Failed building Mystic Theurge SlotTree".to_string(),
        );
    };
    let mut patched = BTreeMap::from([("Mystic Theurge".to_string(), mt_tree)]);
    for base_cls in ["Wizard", "Cleric"] {
        if let Some(tree) = engine.pack().slot_trees.get(base_cls) {
            patched.insert(base_cls.to_string(), tree.clone());
        }
    }
    let mut probe_draft = draft.clone();
    probe_draft.decisions.push(
        DecisionRecord::permanent("features.mystic_theurge.arcane_track", 7, "wizard")
            .with_owner_class("Mystic Theurge"),
    );
    probe_draft.decisions.push(
        DecisionRecord::permanent("features.mystic_theurge.divine_track", 7, "cleric")
            .with_owner_class("Mystic Theurge"),
    );
    match engine.evaluate_prestige_track_advancement(&probe_draft, &patched, &BTreeMap::new()) {
        Ok(rep) => {
            let wiz = rep.effective_table_level("wizard").unwrap_or(0);
            let clr = rep.effective_table_level("cleric").unwrap_or(0);
            let scribes = rep.wizard_free_scribes;
            let passed = wiz == exp_wiz && clr == exp_clr && scribes == exp_scribes;
            probe_result(
                "probe.mystic_theurge_dual_track",
                format!("wizard={exp_wiz}, cleric={exp_clr}, free_scribes={exp_scribes}"),
                format!("wizard={wiz}, cleric={clr}, free_scribes={scribes}"),
                passed,
                || {
                    format!(
                        "Mystic Theurge dual track expected wiz={exp_wiz}/clr={exp_clr}/scribes={exp_scribes}, got {wiz}/{clr}/{scribes}"
                    )
                },
            )
        }
        Err(errs) => probe_result(
            "probe.mystic_theurge_dual_track",
            "ok",
            format!("{errs:?}"),
            false,
            || format!("Mystic Theurge prestige advancement failed: {errs:?}"),
        ),
    }
}

fn probe_dragon_disciple_split_tracks(
    engine: &Engine,
    draft: &CharacterDraft,
    snap: &CharacterSnapshot,
    exp_bloodline: i32,
    exp_sorc: i32,
    exp_str: i32,
) -> Pf1GoldenCheckResult {
    let Ok(dd_tree) = dragon_disciple_slot_tree() else {
        return probe_result(
            "probe.dragon_disciple_split_tracks",
            "dd_tree ok",
            "error",
            false,
            || "Failed building Dragon Disciple SlotTree".to_string(),
        );
    };
    let mut patched = BTreeMap::from([("Dragon Disciple".to_string(), dd_tree)]);
    if let Some(sorc_tree) = engine.pack().slot_trees.get("Sorcerer") {
        let mut with_bloodline = sorc_tree.clone();
        if with_bloodline.get(&SlotPath::new("features")).is_none() {
            let _ = with_bloodline.insert_node(SlotNode::new(
                "features",
                1,
                SlotPayload::Container {
                    attrs: BTreeMap::new(),
                },
            ));
        }
        if with_bloodline
            .get(&SlotPath::new("features.sorcerer"))
            .is_none()
        {
            let _ = with_bloodline.insert_node(SlotNode::new(
                "features.sorcerer",
                1,
                SlotPayload::Container {
                    attrs: BTreeMap::new(),
                },
            ));
        }
        let _ = with_bloodline.insert_node(SlotNode::new(
            "features.sorcerer.bloodline_draconic",
            1,
            SlotPayload::ScalingTrackGrant(pcgen_core::slot_algebra::ScalingTrackGrant::new(
                ScalingTrackId::new("track.bloodline.draconic"),
                Rational::ONE,
                Rational::ZERO,
            )),
        ));
        patched.insert("Sorcerer".to_string(), with_bloodline);
    }
    let mut probe_draft = draft.clone();
    probe_draft.decisions.push(
        DecisionRecord::permanent(
            "features.dragon_disciple.casting.arcane_track",
            7,
            "sorcerer",
        )
        .with_owner_class("Dragon Disciple"),
    );
    match engine.evaluate_prestige_track_advancement(&probe_draft, &patched, &BTreeMap::new()) {
        Ok(rep) => {
            let bloodline = rep
                .effective_scaling_level("track.bloodline.draconic")
                .unwrap_or(0);
            let sorc = rep.effective_table_level("sorcerer").unwrap_or(0);
            let eff_str = snap.stats.get("STR").copied().unwrap_or(10);
            let passed = bloodline == exp_bloodline && sorc == exp_sorc && eff_str == exp_str;
            probe_result(
                "probe.dragon_disciple_split_tracks",
                format!("bloodline={exp_bloodline}, sorcerer={exp_sorc}, STR={exp_str}"),
                format!("bloodline={bloodline}, sorcerer={sorc}, STR={eff_str}"),
                passed,
                || {
                    format!(
                        "Dragon Disciple split tracks expected bloodline={exp_bloodline}/sorc={exp_sorc}/STR={exp_str}, got {bloodline}/{sorc}/{eff_str}"
                    )
                },
            )
        }
        Err(errs) => probe_result(
            "probe.dragon_disciple_split_tracks",
            "ok",
            format!("{errs:?}"),
            false,
            || format!("Dragon Disciple prestige advancement failed: {errs:?}"),
        ),
    }
}

fn probe_evangelist_aligned_class(
    engine: &Engine,
    prestige_levels: u32,
    base_class_levels: u32,
    exp_feature_lvl: u32,
) -> Pf1GoldenCheckResult {
    let Some(cleric_tree) = engine.pack().slot_trees.get("Cleric") else {
        return probe_result(
            "probe.evangelist_aligned_class",
            "Cleric SlotTree present",
            "missing",
            false,
            || "Cleric SlotTree missing from pack".to_string(),
        );
    };
    let adv = AlignedClassAdvance::from_prestige_levels("Evangelist", "Cleric", prestige_levels, 1);
    match cleric_tree.project_with_aligned(base_class_levels, &[adv]) {
        Ok(projected) => {
            let chassis_ok = projected.level_split.chassis_levels == base_class_levels;
            let feature_ok = projected.level_split.effective_feature_level == exp_feature_lvl;
            let passed = chassis_ok && feature_ok;
            probe_result(
                "probe.evangelist_aligned_class",
                format!("chassis={base_class_levels}, feature_level={exp_feature_lvl}"),
                format!(
                    "chassis={}, feature_level={}",
                    projected.level_split.chassis_levels,
                    projected.level_split.effective_feature_level
                ),
                passed,
                || {
                    format!(
                        "Evangelist Aligned Class mismatch: chassis={}, feature_level={}",
                        projected.level_split.chassis_levels,
                        projected.level_split.effective_feature_level
                    )
                },
            )
        }
        Err(err) => probe_result(
            "probe.evangelist_aligned_class",
            "ok",
            err.to_string(),
            false,
            || format!("Evangelist Aligned Class projection failed: {err}"),
        ),
    }
}

fn probe_inquisitor_dual_pet_cap(
    engine: &Engine,
    draft: &CharacterDraft,
    exp_pet_lvl: i32,
) -> Pf1GoldenCheckResult {
    let pet_track = ScalingTrackId::new("track.animal_companion");
    let pet_snap = engine
        .as_core()
        .evaluate_companion_scaling_track(draft, &pet_track, &[]);
    let passed = pet_snap.effective_floor == exp_pet_lvl
        && pet_snap.raw_level == Rational::from_integer(i64::from(exp_pet_lvl));
    probe_result(
        "probe.inquisitor_dual_pet_cap",
        format!("pet_level={exp_pet_lvl} (1x cap, never 2x)"),
        format!(
            "raw={}, effective_floor={}",
            pet_snap.raw_level, pet_snap.effective_floor
        ),
        passed,
        || {
            format!(
                "Inquisitor dual pet cap expected {exp_pet_lvl}, got raw={} floor={}",
                pet_snap.raw_level, pet_snap.effective_floor
            )
        },
    )
}

fn probe_brawler_martial_flexibility(
    engine: &Engine,
    draft: &CharacterDraft,
    brawler_level: u32,
    exp_count: usize,
) -> Pf1GoldenCheckResult {
    let catalog = default_combat_flex_catalog();
    let move_out = engine.activate_martial_flexibility(
        draft,
        &MartialFlexibilityRequest {
            actor: "brawler".into(),
            brawler_level,
            feat_chain: vec!["power_attack".into()],
            action_cost: ActionEconomyCost::Move,
            evict_ids: Vec::new(),
            concurrency_cap_override: None,
        },
        &catalog,
    );
    let Ok(move_out) = move_out else {
        return probe_result(
            "probe.brawler_martial_flexibility",
            "move lease ok",
            format!("{move_out:?}"),
            false,
            || format!("Brawler Move Martial Flexibility failed: {move_out:?}"),
        );
    };
    let swift_out = engine.activate_martial_flexibility(
        &move_out.draft,
        &MartialFlexibilityRequest {
            actor: "brawler".into(),
            brawler_level,
            feat_chain: vec!["blind_fight".into()],
            action_cost: ActionEconomyCost::Swift,
            evict_ids: Vec::new(),
            concurrency_cap_override: None,
        },
        &catalog,
    );
    let Ok(swift_out) = swift_out else {
        return probe_result(
            "probe.brawler_martial_flexibility",
            "swift lease ok",
            format!("{swift_out:?}"),
            false,
            || format!("Brawler Swift Martial Flexibility failed: {swift_out:?}"),
        );
    };
    let overflow_rejected = engine
        .activate_martial_flexibility(
            &swift_out.draft,
            &MartialFlexibilityRequest {
                actor: "brawler".into(),
                brawler_level,
                feat_chain: vec!["cleave".into()],
                action_cost: ActionEconomyCost::Swift,
                evict_ids: Vec::new(),
                concurrency_cap_override: None,
            },
            &catalog,
        )
        .is_err();
    let active = engine.active_flex_feats(&swift_out.draft, "brawler");
    let distinct_leases = swift_out.lease_id > move_out.lease_id;
    let passed = distinct_leases && overflow_rejected && active.len() == exp_count;
    probe_result(
        "probe.brawler_martial_flexibility",
        format!("distinct_leases=true, cap_enforced=true, active_feats={exp_count}"),
        format!(
            "distinct_leases={distinct_leases}, cap_enforced={overflow_rejected}, active_feats={}",
            active.len()
        ),
        passed,
        || {
            format!(
                "Brawler Martial Flexibility mismatch: distinct_leases={distinct_leases}, cap_enforced={overflow_rejected}, active={active:?}"
            )
        },
    )
}

fn probe_skald_inspired_rage(skald_level: u32, exp_affected: usize) -> Pf1GoldenCheckResult {
    let skald = ActorId::new("skald");
    let fighter = ActorId::new("ally_fighter");
    let barbarian = ActorId::new("ally_barbarian");
    let wizard = ActorId::new("ally_wizard");
    let profile = SkaldInspiredRageProfile {
        skald_level,
        charisma_modifier: 3,
        extra_performance_feats: 0,
        has_lingering_performance: true,
        radius_feet: 30,
        shared_rage_powers: Vec::new(),
        skald_owned_features: BTreeSet::new(),
    };
    let Ok(started) = start_skald_inspired_rage(&EncounterLedger::new(), &skald, &profile) else {
        return probe_result(
            "probe.skald_inspired_rage",
            "start ok",
            "failed",
            false,
            || "Skald Inspired Rage failed to start".to_string(),
        );
    };
    let mut ledger = started.ledger;
    let _ = set_inspired_rage_consent(
        &mut ledger,
        fighter.clone(),
        AuraConsent::AcceptExternal,
        false,
    );
    let _ = set_inspired_rage_consent(
        &mut ledger,
        barbarian.clone(),
        AuraConsent::UseOwnRageStats,
        true,
    );
    let _ = set_inspired_rage_consent(&mut ledger, wizard.clone(), AuraConsent::Decline, false);

    let party = vec![
        AllyRageProfile {
            actor: fighter,
            hit_dice: 6,
            own_rage: None,
            own_rage_powers: Vec::new(),
            own_features: BTreeSet::new(),
            can_cast_while_raging: false,
        },
        AllyRageProfile {
            actor: barbarian,
            hit_dice: 6,
            own_rage: Some(RageProfile {
                edition: RageEdition::Pf1Unchained,
                barbarian_level: 6,
                hit_dice: 6,
                base_con_score: 16,
                extra_rage_feats: 0,
                tireless_override: false,
            }),
            own_rage_powers: Vec::new(),
            own_features: BTreeSet::new(),
            can_cast_while_raging: false,
        },
        AllyRageProfile {
            actor: wizard,
            hit_dice: 6,
            own_rage: None,
            own_rage_powers: Vec::new(),
            own_features: BTreeSet::new(),
            can_cast_while_raging: false,
        },
    ];
    match resolve_inspired_rage_for_party(&ledger, &skald, &profile, &party) {
        Ok(resolutions) => {
            let affected = resolutions.iter().filter(|r| r.affected).count();
            let barb_own = resolutions
                .iter()
                .any(|r| r.using_own_rage_stats && !r.consumes_own_rage_rounds);
            let wiz_declined = resolutions
                .iter()
                .any(|r| r.consent == AuraConsent::Decline && !r.affected);
            let passed = affected == exp_affected && barb_own && wiz_declined;
            probe_result(
                "probe.skald_inspired_rage",
                format!("affected={exp_affected}, barb_own=true, wizard_declined=true"),
                format!("affected={affected}, barb_own={barb_own}, wizard_declined={wiz_declined}"),
                passed,
                || {
                    format!(
                        "Skald Inspired Rage mismatch: affected={affected}, barb_own={barb_own}, wizard_declined={wiz_declined}"
                    )
                },
            )
        }
        Err(err) => probe_result(
            "probe.skald_inspired_rage",
            "ok",
            err.to_string(),
            false,
            || format!("Skald Inspired Rage resolution failed: {err}"),
        ),
    }
}

fn probe_scaled_fist_ki_power_retention(expected_slot: &str) -> Pf1GoldenCheckResult {
    let mut tree = SlotTree::new(
        "Monk (Unchained)",
        ChassisSpec::new(
            ContainerKind::BaseClass,
            10,
            BabGrade::Full,
            SaveGrades::new(SaveGrade::Good, SaveGrade::Good, SaveGrade::Poor),
            4,
            FacetMask::PERCEPTION | FacetMask::ACROBATICS | FacetMask::STEALTH,
        ),
    );
    let _ = tree.insert_node(SlotNode::new(
        "features",
        1,
        SlotPayload::Container {
            attrs: BTreeMap::new(),
        },
    ));
    let _ = tree.insert_node(SlotNode::new(
        "features.ki_pool",
        4,
        SlotPayload::Container {
            attrs: BTreeMap::from([("key_ability".to_string(), AttrValue::text("WIS"))]),
        },
    ));
    let _ = tree.insert_node(SlotNode::new(
        expected_slot,
        12,
        SlotPayload::DecisionSlot(DecisionSlotSpec {
            rebind: RebindCadence::BuildPermanent,
            domain_query: DomainQuery::FeaturePool {
                pool_id: "ki_powers".to_string(),
                min_level: None,
            },
            distinct_from: BTreeSet::new(),
            allow_unbound_noop: false,
            daily_choice_lock: false,
            concurrency_group: None,
        }),
    ));
    let patch = SlotPatch::new("scaled_fist").with_alter(
        "features.ki_pool",
        AlterDelta::container(AttrDelta::set("key_ability", AttrValue::text("CHA"))),
    );
    match tree.apply_patch(&patch) {
        Ok(patched) => {
            let slot_retained = patched.get(&SlotPath::new(expected_slot)).is_some();
            let cha_swapped = patched
                .get(&SlotPath::new("features.ki_pool"))
                .is_some_and(|node| match &node.payload {
                    SlotPayload::Container { attrs } => {
                        attrs.get("key_ability") == Some(&AttrValue::text("CHA"))
                    }
                    _ => false,
                });
            let passed = slot_retained && cha_swapped;
            probe_result(
                "probe.scaled_fist_ki_power_retention",
                format!("key_ability=CHA, retained={expected_slot}"),
                format!("key_ability_cha={cha_swapped}, slot_retained={slot_retained}"),
                passed,
                || {
                    format!(
                        "Scaled Fist L12 Ki Power retention failed: cha={cha_swapped}, retained={slot_retained}"
                    )
                },
            )
        }
        Err(err) => probe_result(
            "probe.scaled_fist_ki_power_retention",
            "ok",
            err.to_string(),
            false,
            || format!("Scaled Fist SlotPatch apply failed: {err}"),
        ),
    }
}

fn probe_witch_hexes_and_cackle(
    witch_level: u32,
    exp_extended: usize,
    exp_skipped: usize,
) -> Pf1GoldenCheckResult {
    let mut ledger = EncounterLedger::new();
    let witch = ActorId::new("witch");
    let ogre = ActorId::new("ogre_target");
    let ee = apply_witch_hex(
        &mut ledger,
        &WitchHexRequest {
            witch: witch.clone(),
            target: ogre.clone(),
            witch_level,
            int_mod: 4,
            hex: WitchHexKind::EvilEye {
                facet: EvilEyeFacet::ArmorClass,
            },
            target_will_die: 18,
            target_will_bonus: 3,
            target_mind_affecting_immune: false,
            target_sleep_immune: false,
        },
    );
    let misf = apply_witch_hex(
        &mut ledger,
        &WitchHexRequest {
            witch: witch.clone(),
            target: ogre.clone(),
            witch_level,
            int_mod: 4,
            hex: WitchHexKind::Misfortune,
            target_will_die: 4,
            target_will_bonus: 3,
            target_mind_affecting_immune: false,
            target_sleep_immune: false,
        },
    );
    let slumb = apply_witch_hex(
        &mut ledger,
        &WitchHexRequest {
            witch: witch.clone(),
            target: ogre.clone(),
            witch_level,
            int_mod: 4,
            hex: WitchHexKind::Slumber,
            target_will_die: 4,
            target_will_bonus: 3,
            target_mind_affecting_immune: false,
            target_sleep_immune: false,
        },
    );
    let cackle = cackle_extend_hexes(&mut ledger, &witch, &BTreeSet::from([ogre]));
    match (ee, misf, slumb, cackle) {
        (Ok(ee_out), Ok(misf_out), Ok(slumb_out), Ok(cackle_out)) => {
            let passed = ee_out.mark_applied
                && misf_out.mark_applied
                && slumb_out.mark_applied
                && !slumb_out.cackle_extendable
                && cackle_out.action_cost == ActionEconomyCost::Move
                && cackle_out.extended_marks.len() == exp_extended
                && cackle_out.skipped_ineligible_marks.len() == exp_skipped;
            probe_result(
                "probe.witch_hexes_and_cackle",
                format!("extended={exp_extended}, skipped={exp_skipped}, action=Move"),
                format!(
                    "extended={}, skipped={}, action={:?}",
                    cackle_out.extended_marks.len(),
                    cackle_out.skipped_ineligible_marks.len(),
                    cackle_out.action_cost
                ),
                passed,
                || {
                    format!(
                        "Witch Hex+Cackle mismatch: extended={}, skipped={}",
                        cackle_out.extended_marks.len(),
                        cackle_out.skipped_ineligible_marks.len()
                    )
                },
            )
        }
        (res_a, res_b, res_c, res_d) => probe_result(
            "probe.witch_hexes_and_cackle",
            "ok",
            format!("{res_a:?} / {res_b:?} / {res_c:?} / {res_d:?}"),
            false,
            || "Witch Hex+Cackle returned unexpected error".to_string(),
        ),
    }
}

fn probe_featured_race_ancestry_and_art(
    engine: &Engine,
    race_id: &str,
    expected_family: &str,
    expected_counts_as: &[String],
    expected_art_ids: &[String],
    expected_conflicts: &[(String, String)],
) -> Pf1GoldenCheckResult {
    let Some(race) = engine.pack().races.get(race_id) else {
        return probe_result(
            "probe.featured_race_ancestry_and_art",
            format!("race `{race_id}` present"),
            "missing".to_string(),
            false,
            || format!("Race `{race_id}` not found in compiled PF1 rule pack"),
        );
    };

    let family_ok = race
        .effective_species_family()
        .eq_ignore_ascii_case(expected_family);
    let counts_as_ok = expected_counts_as
        .iter()
        .all(|tag| race.counts_as.iter().any(|c| c.eq_ignore_ascii_case(tag)));

    let base_tree = build_race_slot_tree(race);
    let arts_applied_ok = match resolve_race_art_patches(race, expected_art_ids) {
        Ok(patches) => compose_racial_patches_strict(&base_tree, &patches).is_ok(),
        Err(_) => false,
    };

    let mut conflicts_ok = true;
    for (first, second) in expected_conflicts {
        let pair = [first.clone(), second.clone()];
        let pair_conflicts = match resolve_race_art_patches(race, &pair) {
            Ok(patches) => compose_racial_patches_strict(&base_tree, &patches).is_err(),
            Err(_) => false,
        };
        if !pair_conflicts {
            conflicts_ok = false;
        }
    }

    let passed = family_ok && counts_as_ok && arts_applied_ok && conflicts_ok;
    probe_result(
        "probe.featured_race_ancestry_and_art",
        format!(
            "family={expected_family}, counts_as={expected_counts_as:?}, arts={expected_art_ids:?}, conflicts={}",
            expected_conflicts.len()
        ),
        format!(
            "family={}, counts_as={:?}, arts_ok={arts_applied_ok}, conflicts_ok={conflicts_ok}",
            race.effective_species_family(),
            race.counts_as
        ),
        passed,
        || {
            format!(
                "Featured race `{race_id}` ancestry/ART check failed: family_ok={family_ok}, counts_as_ok={counts_as_ok}, arts_applied_ok={arts_applied_ok}, conflicts_ok={conflicts_ok}"
            )
        },
    )
}

/// Runs all declared PF1 signature subsystem probes for `case`.
pub(super) fn evaluate_subsystem_probes(
    engine: &Engine,
    draft: &CharacterDraft,
    snap: &CharacterSnapshot,
    case: &Pf1GoldenBuildCase,
) -> Vec<Pf1GoldenCheckResult> {
    let mut out = Vec::new();
    for probe in &case.expected.subsystem_probes {
        let res = match probe {
            Pf1SubsystemProbe::HybridEldritchScion {
                expected_warblade_initiator_level,
            } => probe_hybrid_eldritch_scion(engine, snap, *expected_warblade_initiator_level),
            Pf1SubsystemProbe::FlyingBladeParryAndSacredWeapon {
                swashbuckler_level,
                expected_precise_strike_bonus,
                expected_sacred_die_sides,
            } => probe_flying_blade_and_warpriest(
                *swashbuckler_level,
                *expected_precise_strike_bonus,
                *expected_sacred_die_sides,
            ),
            Pf1SubsystemProbe::ArcanistQuickStudyMetamixing {
                expected_reservoir_after_quick_study,
                expected_reservoir_after_metamixing,
                expected_combined_slot_level,
            } => probe_arcanist_quick_study_metamixing(
                engine,
                draft,
                *expected_reservoir_after_quick_study,
                *expected_reservoir_after_metamixing,
                *expected_combined_slot_level,
            ),
            Pf1SubsystemProbe::MysticTheurgeDualTrack {
                expected_wizard_table_level,
                expected_cleric_table_level,
                expected_wizard_free_scribes,
            } => probe_mystic_theurge_dual_track(
                engine,
                draft,
                *expected_wizard_table_level,
                *expected_cleric_table_level,
                *expected_wizard_free_scribes,
            ),
            Pf1SubsystemProbe::DragonDiscipleSplitTracks {
                expected_draconic_bloodline_level,
                expected_sorcerer_table_level,
                expected_effective_str,
            } => probe_dragon_disciple_split_tracks(
                engine,
                draft,
                snap,
                *expected_draconic_bloodline_level,
                *expected_sorcerer_table_level,
                *expected_effective_str,
            ),
            Pf1SubsystemProbe::EvangelistAlignedClass {
                prestige_levels,
                base_class_levels,
                expected_effective_feature_level,
            } => probe_evangelist_aligned_class(
                engine,
                *prestige_levels,
                *base_class_levels,
                *expected_effective_feature_level,
            ),
            Pf1SubsystemProbe::InquisitorDualPetCap {
                expected_effective_pet_level,
            } => probe_inquisitor_dual_pet_cap(engine, draft, *expected_effective_pet_level),
            Pf1SubsystemProbe::BrawlerMartialFlexibility {
                brawler_level,
                expected_active_flex_count,
            } => probe_brawler_martial_flexibility(
                engine,
                draft,
                *brawler_level,
                *expected_active_flex_count,
            ),
            Pf1SubsystemProbe::SkaldInspiredRage {
                skald_level,
                expected_affected_allies,
            } => probe_skald_inspired_rage(*skald_level, *expected_affected_allies),
            Pf1SubsystemProbe::ScaledFistKiPowerRetention {
                expected_retained_slot,
            } => probe_scaled_fist_ki_power_retention(expected_retained_slot),
            Pf1SubsystemProbe::WitchHexesAndCackle {
                witch_level,
                expected_extended_count,
                expected_skipped_count,
            } => probe_witch_hexes_and_cackle(
                *witch_level,
                *expected_extended_count,
                *expected_skipped_count,
            ),
            Pf1SubsystemProbe::FeaturedRaceAncestryAndArt {
                expected_species_family,
                expected_counts_as,
                expected_art_ids,
                expected_conflicting_arts,
            } => probe_featured_race_ancestry_and_art(
                engine,
                &case.race_id,
                expected_species_family,
                expected_counts_as,
                expected_art_ids,
                expected_conflicting_arts,
            ),
        };
        out.push(res);
    }
    out
}
