use super::types_specs::LAY_ON_HANDS_POOL_KEY;
use super::*;
use crate::{
    mechanism_vm::DamageDefenseContext, primitives::pool::ledger_pool_counter, CharacterDraft,
    Engine,
};
use pcgen_core::{
    class_play::{CombatFacts, HitPoints, SceneActor, SpellDefenses, TargetBody, TargetPath},
    encounter_ledger::EncounterLedger,
    mechanisms::{
        ActionEconomyCost, ActorId, ConditionId, MechanismAtom, PoolId, PoolKind, PoolSpec,
    },
    AdvancementFrame,
};
use std::collections::BTreeSet;

fn paladin_draft() -> CharacterDraft {
    let mut d = CharacterDraft {
        alignment: "LG".into(),
        ..CharacterDraft::default()
    };
    for (stat, value) in [
        ("STR", 16),
        ("DEX", 10),
        ("CON", 14),
        ("INT", 10),
        ("WIS", 12),
        ("CHA", 16),
    ] {
        d.stats.insert(stat.into(), value);
    }
    for lvl in 1..=4 {
        d.advancement
            .push(AdvancementFrame::single(lvl, "Paladin", lvl, 10, 0));
    }
    d.class_play.scene.actors.insert(
        "self".into(),
        SceneActor {
            body: TargetBody::Living,
            creature_type: "humanoid".into(),
            dead: false,
            allied: true,
            willing: true,
            unconscious: false,
            x: 0,
            y: 0,
            space: 5,
            touch_reach_feet: 5,
            path: TargetPath::Clear,
        },
    );
    d.class_play.scene.health.insert(
        "self".into(),
        HitPoints {
            current: 20,
            maximum: 40,
            temporary: 0,
            stable: true,
        },
    );
    d.class_play.scene.actors.insert(
        "undead".into(),
        SceneActor {
            body: TargetBody::Undead,
            creature_type: "undead".into(),
            dead: false,
            allied: false,
            willing: false,
            unconscious: false,
            x: 5,
            y: 0,
            space: 5,
            touch_reach_feet: 5,
            path: TargetPath::Clear,
        },
    );
    d.class_play.scene.health.insert(
        "undead".into(),
        HitPoints {
            current: 30,
            maximum: 30,
            temporary: 0,
            stable: true,
        },
    );
    d.class_play.scene.encounter.combat.insert(
        "undead".into(),
        CombatFacts {
            fear_immune: true,
            touch_ac: 12,
            hit_dice: 4,
            intelligence: 10,
            sense_motive: 0,
            base_attack_bonus: 2,
        },
    );
    d.class_play.scene.defenses.insert(
        "undead".into(),
        SpellDefenses {
            fortitude: 3,
            reflex: 2,
            will: 4,
            spell_resistance: 0,
        },
    );
    d
}

#[test]
fn paladin_lay_on_hands_unifies_pool_clamping_and_undead_damage() {
    let mut pack = pcgen_core::CompiledRulePack::default();
    let mut paladin = pcgen_core::domain::ClassDefinition::new("Paladin", "Paladin");
    paladin.hit_die = "d10".into();
    paladin.attack_progression = pcgen_core::AttackProgression::Full;
    paladin.fortitude = pcgen_core::SaveProgression::Good;
    paladin.reflex = pcgen_core::SaveProgression::Poor;
    paladin.will = pcgen_core::SaveProgression::Poor;
    pack.classes.insert("Paladin".into(), paladin);
    pack.progressions.insert(
        "Paladin".into(),
        pcgen_core::domain::ClassProgression {
            base_attack_bonus: vec![1, 2, 3, 4],
            fortitude: vec![2, 3, 3, 4],
            reflex: vec![0, 0, 1, 1],
            will: vec![0, 0, 1, 1],
            hit_die: "d10".into(),
            ..Default::default()
        },
    );
    let engine = Engine::new(pack);
    let mut d = paladin_draft();

    // Paladin 4 with CHA 16 (+3) has a 12-point daily Lay on Hands pool.
    let pool = match engine.paladin_lay_on_hands_pool_checked(&d) {
        Ok(p) => p,
        Err(err) => panic!("pool available: {err}"),
    };
    assert_eq!(pool.capacity, 12);
    assert_eq!(pool.remaining(), 12);

    // Heal self for 5 points -> HP 20 -> 25, 7 points remain.
    let healed = match engine.paladin_lay_on_hands(
        &d,
        PaladinLayOnHandsRequest {
            target: "self",
            points: 5,
            ..Default::default()
        },
    ) {
        Ok(res) => res,
        Err(err) => panic!("living Lay on Hands succeeds: {err}"),
    };
    assert!(healed.success);
    assert_eq!(healed.state.scene.health["self"].current, 25);
    assert_eq!(healed.state.scene.resources.daily[LAY_ON_HANDS_POOL_KEY], 5);
    d.class_play = healed.state;

    // Missed undead touch spends 0 pool points.
    let missed = match engine.paladin_lay_on_hands(
        &d,
        PaladinLayOnHandsRequest {
            target: "undead",
            points: 7,
            touch_roll: Some(1),
            ..Default::default()
        },
    ) {
        Ok(res) => res,
        Err(err) => panic!("missed undead touch returns success=false: {err}"),
    };
    assert!(!missed.success);
    assert_eq!(missed.state.scene.health["undead"].current, 30);
    assert_eq!(missed.state.scene.resources.daily[LAY_ON_HANDS_POOL_KEY], 5);

    // Clamped undead touch hit (requesting 10 with 7 remaining) deals 7 damage and empties pool.
    let hit = match engine.paladin_lay_on_hands(
        &d,
        PaladinLayOnHandsRequest {
            target: "undead",
            points: 10,
            touch_roll: Some(20),
            clamp_to_remaining: true,
            ..Default::default()
        },
    ) {
        Ok(res) => res,
        Err(err) => panic!("clamped undead touch hit succeeds: {err}"),
    };
    assert!(hit.success);
    assert_eq!(hit.state.scene.health["undead"].current, 23);
    assert_eq!(hit.state.scene.resources.daily[LAY_ON_HANDS_POOL_KEY], 12);
}

fn minimal_paladin_engine(levels: u32) -> Engine {
    let mut pack = pcgen_core::CompiledRulePack::default();
    let mut paladin = pcgen_core::domain::ClassDefinition::new("Paladin", "Paladin");
    paladin.hit_die = "d10".into();
    paladin.attack_progression = pcgen_core::AttackProgression::Full;
    paladin.fortitude = pcgen_core::SaveProgression::Good;
    paladin.reflex = pcgen_core::SaveProgression::Poor;
    paladin.will = pcgen_core::SaveProgression::Poor;
    pack.classes.insert("Paladin".into(), paladin);
    pack.abilities.insert(
        "extra_lay_on_hands".into(),
        pcgen_core::domain::AbilityDefinition {
            id: "extra_lay_on_hands".into(),
            name: "Extra Lay on Hands".into(),
            category: Some("FEAT".into()),
            type_tags: vec!["General".into()],
            stack: Some(true),
            multi: Some(true),
            choose: None,
        },
    );
    pack.progressions.insert(
        "Paladin".into(),
        pcgen_core::domain::ClassProgression {
            base_attack_bonus: (1..=levels as i32).collect(),
            fortitude: (1..=levels as i32).map(|lvl| 2 + lvl / 2).collect(),
            reflex: (1..=levels as i32).map(|lvl| lvl / 3).collect(),
            will: (1..=levels as i32).map(|lvl| lvl / 3).collect(),
            hit_die: "d10".into(),
            levels_per_feat: 2,
            ..Default::default()
        },
    );
    Engine::new(pack)
}

#[test]
fn pf1_lay_on_hands_open_hook_mercies_extensibility_and_suppression() {
    use crate::mechanism_vm::{evaluate_mechanism_card, MechanismEvalContext};
    use pcgen_core::rule_lens::HorizonLens;
    use std::collections::BTreeMap;

    let engine = minimal_paladin_engine(6);
    let mut d = paladin_draft();
    for lvl in 5..=6 {
        d.advancement
            .push(AdvancementFrame::single(lvl, "Paladin", lvl, 10, 0));
    }
    d.horizon_lens = Some(HorizonLens::pf1_core());
    // Two copies of Extra Lay on Hands: base (6/2 + 3 = 6) + 2*2 = 10 uses/day, 3d6 healing.
    d.abilities
        .push(("FEAT".into(), "Extra Lay on Hands".into()));
    d.abilities
        .push(("FEAT".into(), "Extra Lay on Hands".into()));

    let profile = match engine.pf1_lay_on_hands_profile_checked(&d) {
        Ok(p) => p,
        Err(err) => panic!("pf1 profile failed: {err}"),
    };
    assert_eq!(profile.daily_uses, 10);
    assert_eq!(profile.dice_count, 3);
    assert_eq!(profile.extra_lay_on_hands_feats, 2);

    // Build unmodified base LoH spec and attach a brand-new Mercy declaratively via InvokeHook.
    let base_self_spec = pf1_lay_on_hands_spec(profile.daily_uses, profile.dice_count, true, false);
    assert_eq!(base_self_spec.action_cost, ActionEconomyCost::Swift);
    let base_ally_spec =
        pf1_lay_on_hands_spec(profile.daily_uses, profile.dice_count, false, false);
    assert_eq!(base_ally_spec.action_cost, ActionEconomyCost::Standard);

    let custom_mercy = pf1_mercy_rider(
        "mercy_confused",
        "Mercy: Confused",
        "mercy_confused",
        &["confused"],
    );
    let mut all_riders = standard_pf1_mercy_riders();
    all_riders.push(custom_mercy.clone());

    let mut all_mechanisms = vec![base_ally_spec.clone()];
    for r in &all_riders {
        all_mechanisms.push(pf1_mercy_mechanism_spec(r.clone()));
    }

    let owned = BTreeSet::from([
        "mercy_fatigued".to_string(),
        "mercy_confused".to_string(),
        "mercy_ward_fear".to_string(),
    ]);

    let paladin_actor = ActorId::new("self");
    let ally = ActorId::new("fighter");
    let mut ledger = EncounterLedger::new();
    {
        let entry = ledger.conditions.entry(ally.clone()).or_default();
        entry.max_hp = 50;
        entry.current_hp = 20;
    }
    for (inst, cond) in [
        ("c1", "fatigued"),
        ("c2", "confused"),
        ("c3", "shaken"),
        ("c4", "blinded"),
    ] {
        assert!(ledger
            .apply_condition(
                ally.clone(),
                inst.to_string(),
                ConditionId::new(cond),
                "Test".to_string(),
                Some(6),
            )
            .is_ok());
    }

    // Static mechanism card projection automatically discovers both standard & newly added Mercies.
    let catalogs = BTreeMap::new();
    let known = vec![paladin_actor.clone(), ally.clone()];
    let card = evaluate_mechanism_card(
        &MechanismEvalContext {
            actor: &paladin_actor,
            mechanisms: &all_mechanisms,
            ledger: &ledger,
            known_actors: &known,
            owned_features: &owned,
            flex_catalogs: &catalogs,
        },
        &base_ally_spec,
    );
    let projected_ids: BTreeSet<&str> = card
        .active_riders
        .iter()
        .map(|r| r.rider_id.as_str())
        .collect();
    assert!(projected_ids.contains("mercy_fatigued"));
    assert!(projected_ids.contains("mercy_confused"));
    assert!(!projected_ids.contains("mercy_blinded"));

    let suppression = Pf1MercySuppressionMask {
        mask_id: "mask:mercy_ward_fear".to_string(),
        label: "Mercy Ward: Fear".to_string(),
        required_feature: "mercy_ward_fear".to_string(),
        suppressed_conditions: BTreeSet::from([ConditionId::new("shaken")]),
        duration_rounds: Some(3),
    };
    let outcome = match engine.pf1_lay_on_hands_checked(
        &d,
        &ledger,
        Pf1LayOnHandsRequest {
            target: "fighter",
            target_is_undead: false,
            dice_rolls: &[4, 5, 6],
            open_riders: &all_riders,
            owned_features: &owned,
            suppression_masks: &[suppression],
            target_defense: None,
        },
    ) {
        Ok(o) => o,
        Err(err) => panic!("pf1 lay on hands failed: {err}"),
    };
    assert_eq!(outcome.action_cost, ActionEconomyCost::Standard);
    assert_eq!(outcome.dice_sum, 15);
    assert_eq!(outcome.healed_hp, 15);
    assert_eq!(outcome.pool_remaining, 9);
    assert_eq!(outcome.pool_capacity, 10);
    assert_eq!(
        outcome.ledger.conditions.get(&ally).map(|s| s.current_hp),
        Some(35)
    );
    assert!(outcome
        .triggered_riders
        .contains(&"mercy_fatigued".to_string()));
    assert!(outcome
        .triggered_riders
        .contains(&"mercy_confused".to_string()));
    assert!(!outcome
        .triggered_riders
        .contains(&"mercy_blinded".to_string()));
    assert_eq!(
        outcome.applied_suppression_masks,
        vec!["mask:mercy_ward_fear".to_string()]
    );

    // Fatigued & custom Confused cleared permanently; Shaken suppressed non-destructively; Blinded intact.
    let mut next = outcome.ledger;
    assert!(!next.has_effective_condition(&ally, &ConditionId::new("fatigued")));
    assert!(!next.has_effective_condition(&ally, &ConditionId::new("confused")));
    assert!(next.is_condition_suppressed(&ally, &ConditionId::new("shaken")));
    assert!(!next.has_effective_condition(&ally, &ConditionId::new("shaken")));
    assert!(next.has_effective_condition(&ally, &ConditionId::new("blinded")));

    // After 3 rounds the suppression mask expires and shaken returns, while cleared conditions stay gone.
    assert!(next.advance_rounds(3).is_ok());
    assert!(!next.has_effective_condition(&ally, &ConditionId::new("confused")));
    assert!(next.has_effective_condition(&ally, &ConditionId::new("shaken")));
}

#[test]
fn pf1_lay_on_hands_swift_self_mercy_formatting_and_incapacitated_guard() {
    use pcgen_core::rule_lens::HorizonLens;

    let engine = minimal_paladin_engine(6);
    let mut self_paladin = paladin_draft();
    for lvl in 5..=6 {
        self_paladin
            .advancement
            .push(AdvancementFrame::single(lvl, "Paladin", lvl, 10, 0));
    }
    self_paladin.horizon_lens = Some(HorizonLens::pf1_core());
    self_paladin
        .abilities
        .push(("SPECIAL".into(), "Mercy (Fatigued)".into()));
    let paladin_actor = ActorId::new("self");
    let all_riders = standard_pf1_mercy_riders();
    let mut self_ledger = EncounterLedger::new();
    {
        let entry = self_ledger
            .conditions
            .entry(paladin_actor.clone())
            .or_default();
        entry.max_hp = 60;
        entry.current_hp = 30;
    }
    assert!(self_ledger
        .apply_condition(
            paladin_actor.clone(),
            "self_fatigued".to_string(),
            ConditionId::new("fatigued"),
            "Forced March".to_string(),
            None,
        )
        .is_ok());
    let self_loh = match engine.pf1_lay_on_hands_checked(
        &self_paladin,
        &self_ledger,
        Pf1LayOnHandsRequest {
            target: "self",
            target_is_undead: false,
            dice_rolls: &[3, 4, 5],
            open_riders: &all_riders,
            owned_features: &BTreeSet::new(),
            suppression_masks: &[],
            target_defense: None,
        },
    ) {
        Ok(o) => o,
        Err(err) => panic!("swift self LoH failed: {err}"),
    };
    assert_eq!(self_loh.action_cost, ActionEconomyCost::Swift);
    assert_eq!(self_loh.healed_hp, 12);
    assert!(!self_loh
        .ledger
        .has_effective_condition(&paladin_actor, &ConditionId::new("fatigued")));

    let mut stunned_ledger = self_loh.ledger.clone();
    assert!(stunned_ledger
        .apply_condition(
            paladin_actor,
            "self_stun".to_string(),
            ConditionId::new("stunned"),
            "Monk".to_string(),
            Some(1),
        )
        .is_ok());
    assert!(engine
        .pf1_lay_on_hands_checked(
            &self_paladin,
            &stunned_ledger,
            Pf1LayOnHandsRequest {
                target: "self",
                target_is_undead: false,
                dice_rolls: &[3, 3, 3],
                open_riders: &[],
                owned_features: &BTreeSet::new(),
                suppression_masks: &[],
                target_defense: None,
            },
        )
        .is_err());
}

#[test]
fn pf1_lay_on_hands_undead_harm_and_35e_point_pool_extra_scaling_parity() {
    use crate::mechanism_vm::TargetHpState;
    use pcgen_core::rule_lens::{DrClosureLens, HorizonLens};
    use std::collections::BTreeMap;

    let engine = minimal_paladin_engine(4);
    let mut d = paladin_draft();

    // 3.5e lens: PointPool mode with Extra Lay on Hands (+2*CHA_mod) & Hands of a Healer (+level).
    let spec_35 = match engine.lay_on_hands_mechanism_spec(&d, false, false, 5) {
        Ok(s) => s,
        Err(err) => panic!("3.5e spec failed: {err}"),
    };
    assert!(matches!(
        spec_35.atoms.first(),
        Some(MechanismAtom::Pool(PoolSpec {
            kind: PoolKind::PointPool,
            max_charges: 12,
            ..
        }))
    ));

    d.abilities
        .push(("FEAT".into(), "Extra Lay on Hands".into()));
    let pool_extra = match engine.paladin_lay_on_hands_pool_checked(&d) {
        Ok(p) => p,
        Err(err) => panic!("3.5e extra loh pool failed: {err}"),
    };
    assert_eq!(pool_extra.capacity, 18);

    d.abilities
        .push(("FEAT".into(), "Hands of a Healer".into()));
    let pool_both = match engine.paladin_lay_on_hands_pool_checked(&d) {
        Ok(p) => p,
        Err(err) => panic!("3.5e hands+extra pool failed: {err}"),
    };
    // Base 12 + Hands of a Healer (+4) + Extra LoH (2 * effective CHA mod 4 = 8) = 24.
    assert_eq!(pool_both.capacity, 24);

    // BoED p. 44: CHA 10–11 Paladin without Hands of a Healer is rejected; with Hands of a Healer
    // (effective CHA 12–13 -> +1 mod) unlocks capacity == level, while CHA 9 (effective 11) stays rejected.
    let mut cha10 = paladin_draft();
    cha10.stats.insert("CHA".into(), 10);
    assert!(engine.paladin_lay_on_hands_pool_checked(&cha10).is_err());
    cha10
        .abilities
        .push(("FEAT".into(), "Hands of a Healer".into()));
    let cha10_healer = match engine.paladin_lay_on_hands_pool_checked(&cha10) {
        Ok(p) => p,
        Err(err) => panic!("CHA 10 + Hands of a Healer failed: {err}"),
    };
    assert_eq!(cha10_healer.capacity, 4);
    cha10.stats.insert("CHA".into(), 11);
    let cha11_healer = match engine.paladin_lay_on_hands_pool_checked(&cha10) {
        Ok(p) => p,
        Err(err) => panic!("CHA 11 + Hands of a Healer failed: {err}"),
    };
    assert_eq!(cha11_healer.capacity, 4);
    cha10.stats.insert("CHA".into(), 9);
    assert!(engine.paladin_lay_on_hands_pool_checked(&cha10).is_err());

    // 3.5e Lay on Hands spends exact points and updates EncounterLedger HP directly.
    let mut loh_draft = d.clone();
    let bridged = match engine.paladin_lay_on_hands(
        &loh_draft,
        PaladinLayOnHandsRequest {
            target: "self",
            points: 9,
            ..Default::default()
        },
    ) {
        Ok(r) => r,
        Err(err) => panic!("3.5e loh failed: {err}"),
    };
    assert!(bridged.ledger.is_some());
    bridged.apply_to(&mut loh_draft);
    let loh_after = ledger_pool_counter(
        &loh_draft.encounter_ledger,
        &ActorId::new("self"),
        &PoolId::new(PF1_LAY_ON_HANDS_POOL_ID),
        24,
    );
    assert_eq!(loh_after.spent, 9);
    assert_eq!(loh_after.remaining(), 15);
    assert_eq!(
        loh_draft
            .encounter_ledger
            .conditions
            .get(&ActorId::new("self"))
            .map(|s| s.current_hp),
        Some(29)
    );

    // Switch to PF1 horizon: DiscreteUses + undead positive-energy damage via 6-stage pipeline.
    d.horizon_lens = Some(HorizonLens::pf1_core());
    let spec_pf1 = match engine.lay_on_hands_mechanism_spec(&d, true, false, 1) {
        Ok(s) => s,
        Err(err) => panic!("pf1 spec failed: {err}"),
    };
    assert_eq!(spec_pf1.action_cost, ActionEconomyCost::Swift);
    assert!(matches!(
        spec_pf1.atoms.first(),
        Some(MechanismAtom::Pool(PoolSpec {
            kind: PoolKind::DiscreteUses,
            ..
        }))
    ));

    let undead_id = ActorId::new("undead");
    let mut pf1_ledger = EncounterLedger::new();
    assert!(pf1_ledger
        .apply_condition(
            undead_id.clone(),
            "u1".to_string(),
            ConditionId::new("fatigued"),
            "Test".to_string(),
            None,
        )
        .is_ok());
    let riders = standard_pf1_mercy_riders();
    let owned = BTreeSet::from(["mercy_fatigued".to_string()]);
    let harm = match engine.pf1_lay_on_hands_checked(
        &d,
        &pf1_ledger,
        Pf1LayOnHandsRequest {
            target: "undead",
            target_is_undead: true,
            dice_rolls: &[5, 6],
            open_riders: &riders,
            owned_features: &owned,
            suppression_masks: &[],
            target_defense: Some(DamageDefenseContext {
                save: None,
                vulnerabilities: BTreeSet::new(),
                immunities: BTreeSet::new(),
                absorb_pools: BTreeMap::new(),
                dr_entries: Vec::new(),
                energy_resistances: BTreeMap::new(),
                splits: Vec::new(),
                target_hp: TargetHpState {
                    max_hp: 30,
                    current_hp: 30,
                    current_temp_hp: 0,
                    con_score: 10,
                    rage_hp_mode: None,
                },
                dr_closure: DrClosureLens::Pf1EnhancementClosure,
            }),
        },
    ) {
        Ok(o) => o,
        Err(err) => panic!("pf1 undead harm failed: {err}"),
    };
    assert_eq!(harm.action_cost, ActionEconomyCost::Standard);
    assert_eq!(harm.dice_sum, 11);
    assert_eq!(harm.healed_hp, 0);
    assert_eq!(
        harm.damage_report.as_ref().map(|r| r.lethal_hp_applied),
        Some(11)
    );
    assert_eq!(
        harm.ledger.conditions.get(&undead_id).map(|s| s.current_hp),
        Some(19)
    );
    // CureConditions Mercy must NOT cure the harmed undead target!
    assert!(harm.triggered_riders.is_empty());
    assert!(harm
        .ledger
        .has_effective_condition(&undead_id, &ConditionId::new("fatigued")));
}
