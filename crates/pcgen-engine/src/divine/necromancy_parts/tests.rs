use super::*;
use crate::{CharacterDraft, Engine};
use pcgen_core::{
    class_play::*,
    encounter_ledger::{EncounterLedger, PoolKey},
    mechanisms::{
        ActionEconomyCost, ActorId, ConditionId, HookTag, HookTrigger, PoolId, RiderHookSpec,
        RiderPayload,
    },
    necromancy::*,
    AdvancementFrame,
};
use std::collections::BTreeSet;

fn cleric_engine() -> Engine {
    let mut pack = pcgen_core::CompiledRulePack::default();
    let mut cleric = pcgen_core::domain::ClassDefinition::new("Cleric", "Cleric");
    cleric.hit_die = "d8".into();
    cleric.attack_progression = pcgen_core::AttackProgression::ThreeQuarter;
    cleric.fortitude = pcgen_core::SaveProgression::Good;
    cleric.reflex = pcgen_core::SaveProgression::Poor;
    cleric.will = pcgen_core::SaveProgression::Good;
    pack.classes.insert("Cleric".into(), cleric);
    pack.progressions.insert(
        "Cleric".into(),
        pcgen_core::domain::ClassProgression {
            base_attack_bonus: vec![0, 1, 2, 3, 3, 4],
            fortitude: vec![2, 3, 3, 4, 4, 5],
            reflex: vec![0, 0, 1, 1, 1, 2],
            will: vec![2, 3, 3, 4, 4, 5],
            hit_die: "d8".into(),
            levels_per_feat: 2,
            ..Default::default()
        },
    );
    for dom in ["Good", "Sun", "Evil", "Death"] {
        pack.domains.insert(
            dom.into(),
            pcgen_core::domain::DomainDefinition::new(dom, dom),
        );
    }
    let mut pelor = pcgen_core::domain::DeityDefinition::new("Pelor", "Pelor");
    pelor.alignment = Some("NG".into());
    pelor.domains = vec!["Good".into(), "Sun".into()];
    pack.deities.insert("Pelor".into(), pelor);
    let mut nerull = pcgen_core::domain::DeityDefinition::new("Nerull", "Nerull");
    nerull.alignment = Some("NE".into());
    nerull.domains = vec!["Evil".into(), "Death".into()];
    pack.deities.insert("Nerull".into(), nerull);
    Engine::new(pack)
}

fn channel_cleric_draft(alignment: &str, level: u32, cha: i32) -> CharacterDraft {
    let (deity, domains) = if alignment.eq_ignore_ascii_case("NE") {
        ("Nerull", vec!["Evil".into(), "Death".into()])
    } else {
        ("Pelor", vec!["Good".into(), "Sun".into()])
    };
    let mut d = CharacterDraft {
        alignment: alignment.into(),
        deity: Some(deity.into()),
        domains,
        ..CharacterDraft::default()
    };
    for (stat, val) in [
        ("STR", 12),
        ("DEX", 10),
        ("CON", 14),
        ("INT", 10),
        ("WIS", 16),
        ("CHA", cha),
    ] {
        d.stats.insert(stat.into(), val);
    }
    for lvl in 1..=level {
        d.advancement
            .push(AdvancementFrame::single(lvl, "Cleric", lvl, 8, 0));
    }
    d
}

fn set_ledger_hp(ledger: &mut EncounterLedger, id: &str, current: i64, max: i64) {
    let entry = ledger.conditions.entry(ActorId::new(id)).or_default();
    entry.current_hp = current;
    entry.max_hp = max;
}

fn channel_target(
    id: &str,
    body: TargetBody,
    distance_feet: u32,
    will_save_succeeded: Option<bool>,
) -> ChannelEnergyTarget {
    ChannelEnergyTarget {
        actor_id: ActorId::new(id),
        body,
        distance_feet,
        has_line_of_effect: true,
        same_plane: true,
        will_save_succeeded,
        defense: None,
    }
}

fn good_channel_cleric() -> CharacterDraft {
    let mut cleric = channel_cleric_draft("NG", 5, 16);
    cleric
        .abilities
        .push(("FEAT".into(), "Selective Channeling".into()));
    cleric
        .abilities
        .push(("FEAT".into(), "Quick Channel".into()));
    cleric
        .abilities
        .push(("FEAT".into(), "Extra Channel".into()));
    cleric
}

#[test]
fn pf1_channel_energy_positive_heal_and_selective_channel_cap() {
    let engine = cleric_engine();
    let good_cleric = good_channel_cleric();
    let owned = BTreeSet::from(["purifying_channel_rider".to_string()]);
    let profile = match engine.pf1_channel_energy_profile_checked(
        &good_cleric,
        ChannelPolarity::Positive,
        &owned,
    ) {
        Ok(p) => p,
        Err(err) => panic!("profile failed: {err}"),
    };
    // 3 + CHA(+3) + Extra Channel(+2) = 8 uses; L5 -> 3d6; DC 10 + 2 + 3 = 15; Selective cap 3.
    assert_eq!(profile.daily_uses, 8);
    assert_eq!(profile.dice_count, 3);
    assert_eq!(profile.save_dc, 15);
    assert!(profile.has_selective_channel);
    assert_eq!(profile.max_selective_exclusions, 3);
    assert!(profile.has_quick_channel);

    let mut ledger = EncounterLedger::new();
    set_ledger_hp(&mut ledger, "ally_near", 10, 40);
    set_ledger_hp(&mut ledger, "bandit_excluded", 10, 40);
    set_ledger_hp(&mut ledger, "ally_far", 10, 40);
    set_ledger_hp(&mut ledger, "skeleton_1", 30, 30);
    let heal_targets = vec![
        channel_target("ally_near", TargetBody::Living, 20, None),
        channel_target("bandit_excluded", TargetBody::Living, 15, None),
        channel_target("ally_far", TargetBody::Living, 35, None),
        channel_target("skeleton_1", TargetBody::Undead, 10, None),
    ];

    // 1. Standard Positive Heal Living with Selective Channeling excluding enemy bandit.
    let healed = match engine.pf1_channel_energy_checked(
        &good_cleric,
        &ledger,
        ChannelEnergyRequest {
            polarity: ChannelPolarity::Positive,
            intent: ChannelIntent::Heal,
            quick_channel: false,
            dice_rolls: &[4, 5, 6],
            targets: &heal_targets,
            excluded_targets: &[ActorId::new("bandit_excluded")],
            open_riders: &[],
            owned_features: &owned,
        },
    ) {
        Ok(o) => o,
        Err(err) => panic!("positive heal failed: {err}"),
    };
    assert_eq!(healed.action_cost, ActionEconomyCost::Standard);
    assert_eq!(healed.uses_spent, 1);
    assert_eq!(healed.uses_remaining, 7);
    assert_eq!(healed.dice_sum, 15);
    assert_eq!(
        healed
            .ledger
            .conditions
            .get(&ActorId::new("ally_near"))
            .map(|s| s.current_hp),
        Some(25)
    );
    assert_eq!(
        healed
            .ledger
            .conditions
            .get(&ActorId::new("bandit_excluded"))
            .map(|s| s.current_hp),
        Some(10)
    );
    assert_eq!(
        healed.target_outcomes[1].disposition,
        ChannelTargetDisposition::ExcludedBySelectiveChannel
    );
    assert_eq!(
        healed.target_outcomes[2].disposition,
        ChannelTargetDisposition::OutOfRangeOrBlocked
    );
    assert_eq!(
        healed.target_outcomes[3].disposition,
        ChannelTargetDisposition::UnaffectedBodyType
    );

    // 2. Exceeding Selective Channeling cap (> CHA mod 3) is rejected atomically;
    // excluding "self" is free per PF1 CRB p.40 and does not consume a Selective slot.
    let too_many_excluded = [
        ActorId::new("e1"),
        ActorId::new("e2"),
        ActorId::new("e3"),
        ActorId::new("e4"),
    ];
    assert!(engine
        .pf1_channel_energy_checked(
            &good_cleric,
            &healed.ledger,
            ChannelEnergyRequest {
                polarity: ChannelPolarity::Positive,
                intent: ChannelIntent::Heal,
                quick_channel: false,
                dice_rolls: &[3, 3, 3],
                targets: &[],
                excluded_targets: &too_many_excluded,
                open_riders: &[],
                owned_features: &owned,
            },
        )
        .is_err());

    let self_plus_three = [
        ActorId::new("self"),
        ActorId::new("e1"),
        ActorId::new("e2"),
        ActorId::new("e3"),
    ];
    let with_self_excl = match engine.pf1_channel_energy_checked(
        &good_cleric,
        &healed.ledger,
        ChannelEnergyRequest {
            polarity: ChannelPolarity::Positive,
            intent: ChannelIntent::Heal,
            quick_channel: false,
            dice_rolls: &[3, 3, 3],
            targets: &[],
            excluded_targets: &self_plus_three,
            open_riders: &[],
            owned_features: &owned,
        },
    ) {
        Ok(o) => o,
        Err(err) => panic!("free self exclusion failed: {err}"),
    };
    assert_eq!(with_self_excl.uses_remaining, 6);

    // 3. Incapacitated (stunned) Cleric cannot Channel Energy.
    let mut stunned_ledger = with_self_excl.ledger;
    assert!(stunned_ledger
        .apply_condition(
            ActorId::new("self"),
            "stun_1".to_string(),
            ConditionId::new("stunned"),
            "Test".to_string(),
            Some(1),
        )
        .is_ok());
    assert!(engine
        .pf1_channel_energy_checked(
            &good_cleric,
            &stunned_ledger,
            ChannelEnergyRequest {
                polarity: ChannelPolarity::Positive,
                intent: ChannelIntent::Heal,
                quick_channel: false,
                dice_rolls: &[3, 3, 3],
                targets: &[],
                excluded_targets: &[],
                open_riders: &[],
                owned_features: &owned,
            },
        )
        .is_err());
}

#[test]
fn pf1_channel_energy_quick_channel_move_action_two_uses_and_open_rider() {
    let engine = cleric_engine();
    let good_cleric = good_channel_cleric();
    let owned = BTreeSet::from(["purifying_channel_rider".to_string()]);
    let mut ledger = EncounterLedger::new();
    set_ledger_hp(&mut ledger, "skeleton_1", 30, 30);
    set_ledger_hp(&mut ledger, "skeleton_2", 20, 20);
    set_ledger_hp(&mut ledger, "ally_near", 25, 40);

    let channel_rider = RiderHookSpec {
        rider_id: "channel_bless_temp_hp".to_string(),
        label: "Blessed Channel Temp HP".to_string(),
        trigger: HookTrigger::InvokeHook {
            hook_tag: HookTag::new(CHANNEL_ENERGY_HOOK_TAG),
        },
        required_features: vec!["purifying_channel_rider".to_string()],
        payload: RiderPayload::GrantTempHp {
            pool_name: "channel_ward".to_string(),
            amount: 5,
        },
    };
    let harm_targets = vec![
        channel_target("skeleton_1", TargetBody::Undead, 15, Some(false)),
        channel_target("skeleton_2", TargetBody::Undead, 20, Some(true)),
        channel_target("ally_near", TargetBody::Living, 10, None),
    ];
    let quick = match engine.pf1_channel_energy_checked(
        &good_cleric,
        &ledger,
        ChannelEnergyRequest {
            polarity: ChannelPolarity::Positive,
            intent: ChannelIntent::Harm,
            quick_channel: true,
            dice_rolls: &[5, 4, 3],
            targets: &harm_targets,
            excluded_targets: &[],
            open_riders: &[channel_rider],
            owned_features: &owned,
        },
    ) {
        Ok(o) => o,
        Err(err) => panic!("quick channel harm failed: {err}"),
    };
    assert_eq!(quick.action_cost, ActionEconomyCost::Move);
    assert_eq!(quick.uses_spent, 2);
    assert_eq!(quick.uses_remaining, 6);
    assert_eq!(quick.dice_sum, 12);
    // Skeleton 1 failed Will save -> 12 damage (30 -> 18); Skeleton 2 saved -> 6 damage (20 -> 14).
    assert_eq!(
        quick
            .ledger
            .conditions
            .get(&ActorId::new("skeleton_1"))
            .map(|s| s.current_hp),
        Some(18)
    );
    assert_eq!(
        quick
            .ledger
            .conditions
            .get(&ActorId::new("skeleton_2"))
            .map(|s| s.current_hp),
        Some(14)
    );
    assert_eq!(
        quick.triggered_riders,
        vec!["channel_bless_temp_hp".to_string()]
    );

    // Quick Channel fails when only 1 use remains in pool.
    let mut low_ledger = quick.ledger.clone();
    if let Some(pool) = low_ledger.pools.get_mut(&PoolKey::new(
        ActorId::new("self"),
        PoolId::new(CHANNEL_ENERGY_POOL_ID),
    )) {
        pool.spent = 7; // 1 remaining
    }
    assert!(engine
        .pf1_channel_energy_checked(
            &good_cleric,
            &low_ledger,
            ChannelEnergyRequest {
                polarity: ChannelPolarity::Positive,
                intent: ChannelIntent::Heal,
                quick_channel: true,
                dice_rolls: &[3, 3, 3],
                targets: &[],
                excluded_targets: &[],
                open_riders: &[],
                owned_features: &owned,
            },
        )
        .is_err());
}

#[test]
fn pf1_channel_energy_negative_polarity_and_missing_feat_rejection() {
    let engine = cleric_engine();
    let evil_cleric = channel_cleric_draft("NE", 3, 14);
    let empty_features = BTreeSet::new();
    let base_ledger = EncounterLedger::new();
    assert!(engine
        .pf1_channel_energy_checked(
            &evil_cleric,
            &base_ledger,
            ChannelEnergyRequest {
                polarity: ChannelPolarity::Negative,
                intent: ChannelIntent::Harm,
                quick_channel: true,
                dice_rolls: &[4, 4],
                targets: &[],
                excluded_targets: &[],
                open_riders: &[],
                owned_features: &empty_features,
            },
        )
        .is_err());
    assert!(engine
        .pf1_channel_energy_checked(
            &evil_cleric,
            &base_ledger,
            ChannelEnergyRequest {
                polarity: ChannelPolarity::Negative,
                intent: ChannelIntent::Harm,
                quick_channel: false,
                dice_rolls: &[4, 4],
                targets: &[],
                excluded_targets: &[ActorId::new("ally_near")],
                open_riders: &[],
                owned_features: &empty_features,
            },
        )
        .is_err());
    let mut neg_ledger = EncounterLedger::new();
    set_ledger_hp(&mut neg_ledger, "hero", 30, 30);
    set_ledger_hp(&mut neg_ledger, "ghoul", 10, 30);
    let neg_targets = vec![
        ChannelEnergyTarget {
            actor_id: ActorId::new("hero"),
            body: TargetBody::Living,
            distance_feet: 15,
            has_line_of_effect: true,
            same_plane: true,
            will_save_succeeded: Some(false),
            defense: None,
        },
        ChannelEnergyTarget {
            actor_id: ActorId::new("ghoul"),
            body: TargetBody::Undead,
            distance_feet: 15,
            has_line_of_effect: true,
            same_plane: true,
            will_save_succeeded: None,
            defense: None,
        },
    ];
    let neg_harm = match engine.pf1_channel_energy_checked(
        &evil_cleric,
        &neg_ledger,
        ChannelEnergyRequest {
            polarity: ChannelPolarity::Negative,
            intent: ChannelIntent::Harm,
            quick_channel: false,
            dice_rolls: &[5, 6],
            targets: &neg_targets,
            excluded_targets: &[],
            open_riders: &[],
            owned_features: &empty_features,
        },
    ) {
        Ok(o) => o,
        Err(err) => panic!("negative harm failed: {err}"),
    };
    assert_eq!(neg_harm.uses_capacity, 5);
    assert_eq!(neg_harm.uses_remaining, 4);
    assert_eq!(
        neg_harm
            .ledger
            .conditions
            .get(&ActorId::new("hero"))
            .map(|s| s.current_hp),
        Some(19)
    );
    assert_eq!(
        neg_harm
            .ledger
            .conditions
            .get(&ActorId::new("ghoul"))
            .map(|s| s.current_hp),
        Some(10)
    );
    let neg_heal = match engine.pf1_channel_energy_checked(
        &evil_cleric,
        &neg_harm.ledger,
        ChannelEnergyRequest {
            polarity: ChannelPolarity::Negative,
            intent: ChannelIntent::Heal,
            quick_channel: false,
            dice_rolls: &[6, 4],
            targets: &neg_targets,
            excluded_targets: &[],
            open_riders: &[],
            owned_features: &empty_features,
        },
    ) {
        Ok(o) => o,
        Err(err) => panic!("negative heal undead failed: {err}"),
    };
    assert_eq!(neg_heal.uses_remaining, 3);
    assert_eq!(
        neg_heal
            .ledger
            .conditions
            .get(&ActorId::new("ghoul"))
            .map(|s| s.current_hp),
        Some(20)
    );
    assert_eq!(
        neg_heal
            .ledger
            .conditions
            .get(&ActorId::new("hero"))
            .map(|s| s.current_hp),
        Some(19)
    );
}

#[test]
fn dnd35_turning_ledger_parity_preserves_classic_turn_undead() {
    let engine = Engine::new(pcgen_test_support::official_pack().clone());
    let mut d = channel_cleric_draft("NG", 4, 14);
    d.race_id = "Human".into();
    d.deity = None;
    d.domains.clear();
    d.class_play.scene.actors.insert(
        "self".into(),
        SceneActor {
            body: TargetBody::Living,
            creature_type: "Humanoid".into(),
            dead: false,
            allied: true,
            willing: true,
            unconscious: false,
            x: 0,
            y: 0,
            space: 1,
            touch_reach_feet: 5,
            path: TargetPath::Clear,
        },
    );
    d.class_play.scene.actors.insert(
        "zombie".into(),
        SceneActor {
            body: TargetBody::Undead,
            creature_type: "Undead".into(),
            dead: false,
            allied: false,
            willing: false,
            unconscious: false,
            x: 4,
            y: 0,
            space: 1,
            touch_reach_feet: 5,
            path: TargetPath::Clear,
        },
    );
    d.class_play.scene.encounter.combat.insert(
        "zombie".into(),
        CombatFacts {
            fear_immune: true,
            touch_ac: 10,
            hit_dice: 3,
            intelligence: 0,
            sense_motive: 0,
            base_attack_bonus: 1,
        },
    );
    d.class_play
        .divine
        .necromancy
        .actors
        .insert("zombie".into(), AfflictedActor::default());

    let turned = match engine.turn_undead(&d, 18, [5, 5]) {
        Ok(o) => o,
        Err(err) => panic!("3.5e turn undead failed: {err}"),
    };
    assert_eq!(turned.state.scene.resources.turning_spent, 1);
    assert!(turned
        .state
        .scene
        .encounter
        .conditions
        .iter()
        .any(|c| c.target == "zombie" && c.name == "turned"));
    assert!(turned.ledger.is_some());
    turned.apply_to(&mut d);
    // Cleric with CHA 14 (+2) -> 5 uses/day -> 4 remaining in EncounterLedger.
    let pool = d.encounter_ledger.pools.get(&PoolKey::new(
        ActorId::new("self"),
        PoolId::new(TURN_UNDEAD_POOL_ID),
    ));
    assert_eq!(pool.map(|p| (p.remaining(), p.capacity)), Some((4, 5)));
    assert!(!d
        .encounter_ledger
        .conditions
        .contains_key(&ActorId::new("self")));
    assert!(d
        .encounter_ledger
        .has_effective_condition(&ActorId::new("zombie"), &ConditionId::new("turned")));
}
