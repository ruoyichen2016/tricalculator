//! Full-stack `pcgen-engine` v8 golden regression suite exercising encounter-level
//! Owlcat & 3PP-Mod anti-pattern immunity end-to-end:
//! - Multi-Paladin Smite Evil `(Source, Kind, Target)` coexistence & Deflection `max` vs *Ring of Protection +2*
//! - Multi-modal Flying Blade Dagger Thrown + off-turn *Opportune Parry* via `MeleeOneHanded`
//! - `ArcanistHybrid` (*Quick Study* + *Metamixing*) & `SlotPoolKind::Restricted` isolation
//! - Brawler *Martial Flexibility* sequential chain & independent Swift `LeaseId`s
//! - 6-stage `resolve_damage_pipeline` with orthogonal `Empower + Maximize` on `2d8 + 10`
//! - Live `pf35_hybrid.toml` + `extensions/pf1_crpg` (`ext:pf1_crpg:11skill`) multi-lens switching

use pcgen_core::abstract_values::{CritProfile, D20Mult, DiceTerm, MetamagicAdjustment};
use pcgen_core::advancement::{AdvancementFrame, AdvancementLane};
use pcgen_core::coords::LensId;
use pcgen_core::encounter_ledger::EncounterLedger;
use pcgen_core::mechanisms::{ActionEconomyCost, ActorId, DamageKindTag, PoolId, PoolResetCadence};
use pcgen_core::rule_lens::{HorizonLens, RuleLens};
use pcgen_core::stat_dag::{BonusType, ChannelModifier};
use pcgen_core::weapon_modes::{
    AttackDelivery, CreatureSize, DrawAction, PostThrowState, WeaponSpec, WeaponUsageMode,
    WieldTopology,
};
use pcgen_core::CompiledRulePack;
use pcgen_engine::magic::{
    register_arcane_reservoir, ArcanistCastRequest, ArcanistHybridDeck, ArcanistPreparedEntry,
    QuickStudyRequest,
};
use pcgen_engine::martial::{
    apply_pf1_smite_evil, evaluate_flying_blade_throw, evaluate_smite_combat_bonus,
    resolve_opportune_parry_and_riposte, FlyingBladeThrowRequest, OpportuneParryRequest,
    Pf1SmiteEvilRequest, POOL_SWASHBUCKLER_PANACHE,
};
use pcgen_engine::mechanism_vm::{
    resolve_damage_pipeline, DamagePipelineRequest, PreRollPoolConfig, RawDamageComponent,
    TargetHpState,
};
use pcgen_engine::shield_ally::dynamic_flex::{
    default_combat_flex_catalog, MartialFlexibilityRequest,
};
use pcgen_engine::{CharacterDraft, Engine};
use pcgen_engine_core::wield_eval::{
    FeatureDeliveryScope, OffTurnReactionQuery, StatReplacementRule, WeaponEvalContext,
};
use pcgen_engine_core::{DomainValidity, SnapshotDomain};
use pcgen_import::books::extension_loader::{load_extension_pack, mount_extension_pack};
use pcgen_import::compile_toml_source;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[test]
fn engine_golden_multi_paladin_smite_evil_and_deflection_max() {
    let mut ledger = EncounterLedger::new();
    let pal_a = ActorId::new("seelah");
    let pal_b = ActorId::new("hospitaler_ally");
    let dragon = ActorId::new("chorussina_dragon");

    let out_a = match apply_pf1_smite_evil(
        &mut ledger,
        &Pf1SmiteEvilRequest {
            paladin: pal_a.clone(),
            target: dragon.clone(),
            paladin_level: 7,
            cha_mod: 4,
            target_is_evil: true,
            target_is_double_damage_type: true,
        },
    ) {
        Ok(o) => o,
        Err(err) => panic!("paladin A smite failed: {err}"),
    };
    let out_b = match apply_pf1_smite_evil(
        &mut ledger,
        &Pf1SmiteEvilRequest {
            paladin: pal_b.clone(),
            target: dragon.clone(),
            paladin_level: 5,
            cha_mod: 3,
            target_is_evil: true,
            target_is_double_damage_type: true,
        },
    ) {
        Ok(o) => o,
        Err(err) => panic!("paladin B smite failed: {err}"),
    };
    assert!(out_a.mark_applied && out_b.mark_applied);
    assert_eq!(ledger.relational_marks.len(), 2);

    // Against Ring of Protection +2, Paladin A's +4 Deflection yields total Deflection 4 (+2 incremental).
    let ring = [ChannelModifier::new(
        "item:ring_prot_2",
        "Ring of Protection +2",
        BonusType::Deflection,
        2,
    )];
    let eval_a = evaluate_smite_combat_bonus(&ledger, &pal_a, &dragon, true, &ring);
    let eval_b = evaluate_smite_combat_bonus(&ledger, &pal_b, &dragon, false, &ring);
    assert!(eval_a.active && eval_b.active);
    assert!(eval_a.bypass_dr && eval_b.bypass_dr);
    assert_eq!(eval_a.effective_deflection_ac, 4);
    assert_eq!(eval_a.incremental_deflection_over_existing, 2);
    assert_eq!(eval_b.effective_deflection_ac, 3);
    assert_eq!(eval_b.incremental_deflection_over_existing, 1);
}

#[test]
fn engine_golden_flying_blade_dagger_throw_and_off_turn_parry_zero_swap() {
    let blinkback_dagger = WeaponSpec {
        id: "dagger_blinkback".to_string(),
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
                post_throw_state: PostThrowState::ImmediateReturn,
            },
        ],
    };

    let ctx = WeaponEvalContext {
        ability_mods: BTreeMap::from([("STR".into(), 1), ("DEX".into(), 5)]),
        has_weapon_finesse: true,
        has_quick_draw: true,
        stat_replacements: vec![StatReplacementRule {
            source: "Finesse Training (Dagger)".into(),
            weapon_id_filter: Some("dagger_blinkback".into()),
            scope: FeatureDeliveryScope::OnlyDelivery(AttackDelivery::Melee),
            replaces_attack: true,
            replaces_damage: true,
            ability: "DEX".into(),
        }],
        ..WeaponEvalContext::default()
    };

    let swash = ActorId::new("flying_blade");
    let thrown = match evaluate_flying_blade_throw(&FlyingBladeThrowRequest {
        swashbuckler: swash.clone(),
        weapon: blinkback_dagger.clone(),
        eval_ctx: ctx,
        swashbuckler_level: 5,
        distance_feet: 20,
        current_panache: 3,
        has_backup_weapon_in_hand: false,
    }) {
        Ok(e) => e,
        Err(err) => panic!("evaluate_flying_blade_throw failed: {err}"),
    };
    // Finesse Training DEX damage does NOT leak onto Thrown attack!
    assert_eq!(thrown.attack_ability, "DEX");
    assert_eq!(thrown.damage_ability, "STR");
    assert_eq!(thrown.damage_ability_mod, 1);
    assert_eq!(thrown.precise_strike_bonus, 5);
    assert!(thrown.off_turn_parry_readiness.can_parry_or_react_melee);

    // Immediately execute off-turn Opportune Parry using the EXACT same WeaponSpec.
    let mut ledger = EncounterLedger::new();
    ledger.register_pool(
        swash.clone(),
        PoolId::new(POOL_SWASHBUCKLER_PANACHE),
        3,
        PoolResetCadence::Daily,
    );
    let parry = match resolve_opportune_parry_and_riposte(
        &mut ledger,
        &OpportuneParryRequest {
            defender: swash,
            weapon: blinkback_dagger,
            reaction_query: OffTurnReactionQuery {
                last_attack_delivery: Some(AttackDelivery::Thrown),
                last_thrown_post_state: Some(PostThrowState::ImmediateReturn),
                has_backup_weapon_in_hand: false,
                active_topology: WieldTopology::OneHanded,
            },
            defender_size: CreatureSize::Medium,
            attacker_size: CreatureSize::Medium,
            parry_attack_bonus: 12,
            incoming_attack_label: "Ogre Greatclub".into(),
            incoming_attack_bonus: 10,
            defender_ac: 19,
            remaining_aoos: 2,
            defender_has_immediate_action: true,
            incoming_pre_roll: PreRollPoolConfig::default(),
            incoming_concealment: None,
        },
        vec![12],
        Some(15),
        None,
    ) {
        Ok(res) => res,
        Err(err) => panic!("resolve_opportune_parry_and_riposte failed: {err}"),
    };
    assert!(parry.parried);
    assert!(parry.riposte_permitted);
    assert_eq!(parry.remaining_panache, 2);
}

#[test]
fn engine_golden_arcanist_quick_study_metamixing_flex_leases_and_empower_maximize() {
    let engine = Engine::new(CompiledRulePack::default());
    let actor = ActorId::new("arcanist_sage");

    // 1. ArcanistHybrid Quick Study + Metamixing
    let mut deck = ArcanistHybridDeck {
        track_key: "Arcanist".into(),
        prepared_distinct_table: BTreeMap::from([(1, 3), (2, 2), (3, 2), (4, 1), (5, 1)]),
        cast_slots_table: BTreeMap::from([(1, 4), (2, 4), (3, 4), (4, 4), (5, 3)]),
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
        max_spell_level: 5,
    };
    if let Err(err) = deck.prepare_distinct_entry(ArcanistPreparedEntry::plain("Magic Missile", 1))
    {
        panic!("prepare Magic Missile failed: {err}");
    }
    if let Err(err) = deck.prepare_distinct_entry(ArcanistPreparedEntry::with_metamagic(
        "Fireball",
        3,
        BTreeSet::from(["Empower Spell".to_string()]),
        5,
    )) {
        panic!("prepare Empowered Fireball failed: {err}");
    }

    let mut ledger = EncounterLedger::new();
    register_arcane_reservoir(&mut ledger, actor.clone(), 5);

    let qs = match engine.arcanist_quick_study(
        &mut deck,
        &mut ledger,
        &QuickStudyRequest {
            actor: actor.clone(),
            level: 1,
            remove_spell: "Magic Missile".into(),
            add_spell: "Shield".into(),
        },
    ) {
        Ok(o) => o,
        Err(err) => panic!("Quick Study failed: {err}"),
    };
    assert_eq!(qs.added_spell, "Shield");
    assert_eq!(qs.reservoir_remaining, 4);

    let draft = CharacterDraft::default();
    let cast = match engine.arcanist_cast_spell(
        &draft,
        &mut deck,
        &mut ledger,
        &ArcanistCastRequest {
            actor,
            prepared_slot_level: 5,
            spell: "Fireball".into(),
            cast_metamagic: BTreeSet::from(["Silent Spell".to_string()]),
            metamagic_adjustments: BTreeMap::from([
                ("Empower Spell".into(), MetamagicAdjustment::new(2, 0, 0)),
                ("Silent Spell".into(), MetamagicAdjustment::new(1, 0, 0)),
            ]),
            spell_metamagic_reduction: 1,
            use_metamixing: true,
            base_casting_time: ActionEconomyCost::Standard,
        },
    ) {
        Ok(o) => o,
        Err(err) => panic!("Metamixing cast failed: {err}"),
    };
    assert!(cast.metamixing_used);
    assert!(!cast.increases_casting_time);
    assert_eq!(cast.effective_action_cost, ActionEconomyCost::Standard);
    assert_eq!(cast.combined_effective_slot_level, 5);
    assert_eq!(cast.reservoir_remaining, 3);

    // 2. Brawler Martial Flexibility Move-action chain + independent Swift LeaseId
    let catalog = default_combat_flex_catalog();
    let flex_draft = CharacterDraft::default();
    let move_out = match engine.activate_martial_flexibility(
        &flex_draft,
        &MartialFlexibilityRequest {
            actor: "brawler".into(),
            brawler_level: 10,
            feat_chain: vec!["power_attack".into(), "cleave".into()],
            action_cost: ActionEconomyCost::Move,
            evict_ids: Vec::new(),
            concurrency_cap_override: None,
        },
        &catalog,
    ) {
        Ok(o) => o,
        Err(err) => panic!("Move Martial Flexibility failed: {err}"),
    };
    let swift_out = match engine.activate_martial_flexibility(
        &move_out.draft,
        &MartialFlexibilityRequest {
            actor: "brawler".into(),
            brawler_level: 10,
            feat_chain: vec!["blind_fight".into()],
            action_cost: ActionEconomyCost::Swift,
            evict_ids: Vec::new(),
            concurrency_cap_override: None,
        },
        &catalog,
    ) {
        Ok(o) => o,
        Err(err) => panic!("Swift Martial Flexibility failed: {err}"),
    };
    assert!(swift_out.lease_id > move_out.lease_id);
    let active_feats = engine.active_flex_feats(&swift_out.draft, "brawler");
    assert!(active_feats.contains("power_attack"));
    assert!(active_feats.contains("cleave"));
    assert!(active_feats.contains("blind_fight"));

    // 3. 6-Stage Damage Pipeline with orthogonal Empower + Maximize on 2d8 + 10 (roll = 9):
    //    (2 * 8 + 10) + floor((9 + 10) / 2) = 26 + 9 = 35.
    let dmg_report = match resolve_damage_pipeline(&DamagePipelineRequest {
        components: vec![RawDamageComponent {
            label: "Empowered Maximized Spell".into(),
            dice: DiceTerm::new(2, 8, 10),
            rolled_dice_sum: 9,
            empowered: true,
            maximized: true,
            kind: DamageKindTag::Force,
            bypass_traits: BTreeSet::new(),
            weapon_enhancement: 0,
            dr_closure: Default::default(),
        }],
        save: None,
        vulnerabilities: BTreeSet::new(),
        immunities: BTreeSet::new(),
        absorb_pools: BTreeMap::new(),
        dr_entries: Vec::new(),
        energy_resistances: BTreeMap::new(),
        splits: Vec::new(),
        target_hp: TargetHpState {
            max_hp: 60,
            current_hp: 60,
            current_temp_hp: 0,
            con_score: 14,
            rage_hp_mode: None,
        },
    }) {
        Ok(r) => r,
        Err(err) => panic!("resolve_damage_pipeline failed: {err}"),
    };
    assert_eq!(dmg_report.component_traces[0].stage_1_raw, 35);
    assert_eq!(dmg_report.lethal_hp_applied, 35);
    assert_eq!(dmg_report.resulting_hp.current_hp, 25);
}

#[test]
fn engine_golden_pf35_hybrid_profile_and_opt_in_crpg_extension_round_trip() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let hybrid_profile = root.join("data/profiles/pf35_hybrid.toml");
    let mut pack = match compile_toml_source(&hybrid_profile) {
        Ok(p) => p,
        Err(err) => panic!("compile pf35_hybrid.toml failed: {err}"),
    };
    assert!(
        pack.mounted_extensions.is_empty(),
        "pure tabletop hybrid profile must never auto-mount external extensions"
    );

    let ext_pack = match load_extension_pack(&root.join("extensions/pf1_crpg")) {
        Ok(e) => e,
        Err(err) => panic!("load extensions/pf1_crpg failed: {err}"),
    };

    // Build a mixed-edition character with Escape Artist & Heal ranks across 3.5e + PF1 frames.
    let mut draft = CharacterDraft {
        id: "mixed-hybrid-blade".into(),
        name: "Warblade Scion".into(),
        race_id: "Human".into(),
        alignment: "CG".into(),
        stats: BTreeMap::from([
            ("STR".into(), 16),
            ("DEX".into(), 14),
            ("CON".into(), 14),
            ("INT".into(), 14),
            ("WIS".into(), 12),
            ("CHA".into(), 14),
        ]),
        advancement: vec![
            AdvancementFrame::new(1, vec![AdvancementLane::primary("Fighter", 1, 10, 0)])
                .with_frame_lens(RuleLens::dnd35().frame),
            AdvancementFrame::new(2, vec![AdvancementLane::primary("Fighter", 2, 6, 0)])
                .with_frame_lens(RuleLens::pf1_core().frame),
        ],
        skills: BTreeMap::from([("Escape Artist".into(), 2.0), ("Heal".into(), 2.0)]),
        active_lens_id: Some(LensId::new("ext:pf1_crpg:11skill")),
        horizon_lens: Some(HorizonLens {
            skill_cut: pcgen_core::rule_lens::SkillCutLens::new("ext:pf1_crpg:11skill"),
            ..HorizonLens::pf1_core()
        }),
        ..CharacterDraft::default()
    };

    // Before mounting extensions/pf1_crpg: fail-closed quarantine on Skills & General.
    let unmounted = Engine::new(pack.clone());
    let snap_q = unmounted.evaluate(&draft);
    assert!(matches!(
        snap_q.domain_validity(SnapshotDomain::Skills),
        DomainValidity::Unavailable { .. }
    ));
    assert!(!snap_q.missing_extensions.is_empty());

    // After mounting extensions/pf1_crpg: 11-skill Kingmaker cut projects cleanly!
    if let Err(err) = mount_extension_pack(&mut pack, &ext_pack) {
        panic!("mount_extension_pack failed: {err}");
    }
    let mounted = Engine::new(pack);
    let snap_ext = mounted.evaluate(&draft);
    assert_eq!(
        snap_ext.domain_validity(SnapshotDomain::Skills),
        DomainValidity::Available
    );
    assert_eq!(
        snap_ext.projected_skills.as_ref().map(|t| t.skills.len()),
        Some(11)
    );

    // Switching back across core tabletop cuts (`dnd35`, `pf1_core`, `pf1_unchained`) on the SAME engine:
    for (lens_id, expected_min_skills) in [
        ("dnd35", 30usize),
        ("pf1_core", 35usize),
        ("pf1_unchained", 12usize),
    ] {
        draft.active_lens_id = Some(LensId::new(lens_id));
        draft.horizon_lens = None;
        let snap = mounted.evaluate(&draft);
        assert_eq!(
            snap.active_rule_lens.id,
            LensId::new(lens_id),
            "expected lens {lens_id}"
        );
        let skill_count = snap
            .projected_skills
            .as_ref()
            .map_or(0, |table| table.skills.len());
        assert!(
            skill_count >= expected_min_skills,
            "lens {lens_id} projected only {skill_count} skills (expected >= {expected_min_skills})"
        );
    }
}
