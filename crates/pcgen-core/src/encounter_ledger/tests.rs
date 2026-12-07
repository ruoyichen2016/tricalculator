use super::*;
use crate::coords::{AuraSourceKey, LeaseId};
use crate::mechanisms::encounter_ledger_fingerprint;
use crate::mechanisms::{
    ActionEconomyCost, ActorId, AuraConsent, ChannelDelta, ConcurrencyGroupId, ConcurrencySlot,
    ConditionId, MechanismId, PoolId, PoolResetCadence, ReplacePolicy,
};
use std::collections::BTreeSet;

#[test]
fn relational_marks_keyed_by_source_kind_target_prevent_multi_paladin_collisions() {
    let mut ledger = EncounterLedger::new();
    let paladin_a = ActorId::new("paladin_a");
    let paladin_b = ActorId::new("paladin_b");
    let dragon = ActorId::new("red_dragon");

    let res_a = ledger.apply_relational_mark(ApplyMarkRequest {
        source: paladin_a.clone(),
        kind: "smite_evil".to_string(),
        target: dragon.clone(),
        mechanism_id: MechanismId::new("smite_evil"),
        duration_rounds: None,
        max_targets_per_source: 1,
        replace_oldest_on_exceed: true,
        bypass_dr: true,
        channel_deltas: vec![ChannelDelta::new("combat.attack", "untyped", 4)],
        target_cooldown_hours: None,
    });
    assert!(res_a.is_ok());

    let res_b = ledger.apply_relational_mark(ApplyMarkRequest {
        source: paladin_b.clone(),
        kind: "smite_evil".to_string(),
        target: dragon.clone(),
        mechanism_id: MechanismId::new("smite_evil"),
        duration_rounds: None,
        max_targets_per_source: 1,
        replace_oldest_on_exceed: true,
        bypass_dr: true,
        channel_deltas: vec![ChannelDelta::new("combat.attack", "untyped", 6)],
        target_cooldown_hours: None,
    });
    assert!(res_b.is_ok());

    assert_eq!(ledger.relational_marks.len(), 2);
    let key_a = RelationalMarkKey::new(paladin_a, "smite_evil", dragon.clone());
    let key_b = RelationalMarkKey::new(paladin_b, "smite_evil", dragon);
    assert_eq!(
        ledger
            .relational_marks
            .get(&key_a)
            .map(|m| m.channel_deltas[0].amount),
        Some(4)
    );
    assert_eq!(
        ledger
            .relational_marks
            .get(&key_b)
            .map(|m| m.channel_deltas[0].amount),
        Some(6)
    );
}

#[test]
fn concurrency_slot_radio_skip_linger_and_multi_slot_explicit_eviction() {
    let mut ledger = EncounterLedger::new();
    let bard = ActorId::new("bard");
    let group = ConcurrencyGroupId::new("bardic_performance");

    // Cap = 1 (default): start Inspire Courage with 2 linger rounds.
    let r1 = ledger.start_clock(StartClockRequest {
        actor: bard.clone(),
        clock_id: "inspire_courage".to_string(),
        mechanism_id: MechanismId::new("inspire_courage"),
        display_name: "Inspire Courage".to_string(),
        concurrency: Some(ConcurrencySlot::new(
            group.clone(),
            1,
            ReplacePolicy::SkipLinger,
        )),
        max_duration_rounds: None,
        linger_rounds: 2,
        on_cease_conditions: Vec::new(),
        evict_ids: Vec::new(),
    });
    assert_eq!(r1, Ok(Vec::new()));

    // Radio auto-replace with SkipLinger cancels lingering of Inspire Courage.
    let r2 = ledger.start_clock(StartClockRequest {
        actor: bard.clone(),
        clock_id: "inspire_greatness".to_string(),
        mechanism_id: MechanismId::new("inspire_greatness"),
        display_name: "Inspire Greatness".to_string(),
        concurrency: Some(ConcurrencySlot::new(
            group.clone(),
            1,
            ReplacePolicy::SkipLinger,
        )),
        max_duration_rounds: None,
        linger_rounds: 2,
        on_cease_conditions: Vec::new(),
        evict_ids: Vec::new(),
    });
    assert_eq!(r2, Ok(vec!["clock:inspire_courage".to_string()]));
    let old = ledger
        .sustained_clocks
        .get(&ClockInstanceKey::new(bard.clone(), "inspire_courage"));
    assert_eq!(
        old.map(|c| (c.active, c.lingering_until_round)),
        Some((false, None))
    );

    // Normal cease triggers lingering_until_round = current + 2.
    let ceased = ledger.cease_clock(&bard, "inspire_greatness");
    assert!(ceased.is_ok());
    let ended = ledger
        .sustained_clocks
        .get(&ClockInstanceKey::new(bard, "inspire_greatness"));
    assert_eq!(
        ended.map(|c| (c.active, c.lingering_until_round)),
        Some((false, Some(3)))
    );

    // Multi-slot group (cap == 2, e.g. Inquisitor Second Judgment) requires explicit eviction.
    let inq = ActorId::new("inquisitor");
    let jgroup = ConcurrencyGroupId::new("judgment");
    ledger.set_concurrency_cap(inq.clone(), jgroup.clone(), 2);

    for j in ["destruction", "justice"] {
        let res = ledger.start_clock(StartClockRequest {
            actor: inq.clone(),
            clock_id: j.to_string(),
            mechanism_id: MechanismId::new(format!("judgment_{j}")),
            display_name: format!("Judgment: {j}"),
            concurrency: Some(ConcurrencySlot::new(
                jgroup.clone(),
                1,
                ReplacePolicy::NormalCease,
            )),
            max_duration_rounds: None,
            linger_rounds: 0,
            on_cease_conditions: Vec::new(),
            evict_ids: Vec::new(),
        });
        assert!(res.is_ok());
    }

    // Adding a 3rd judgment without evict_ids must fail with ConcurrencyEvictionRequired.
    let blocked = ledger.start_clock(StartClockRequest {
        actor: inq.clone(),
        clock_id: "protection".to_string(),
        mechanism_id: MechanismId::new("judgment_protection"),
        display_name: "Judgment: Protection".to_string(),
        concurrency: Some(ConcurrencySlot::new(
            jgroup.clone(),
            1,
            ReplacePolicy::NormalCease,
        )),
        max_duration_rounds: None,
        linger_rounds: 0,
        on_cease_conditions: Vec::new(),
        evict_ids: Vec::new(),
    });
    assert!(matches!(
        blocked,
        Err(LedgerError::ConcurrencyEvictionRequired {
            occupied: 2,
            capacity: 2,
            needed_weight: 1,
            ..
        })
    ));

    // Providing explicit eviction succeeds.
    let ok = ledger.start_clock(StartClockRequest {
        actor: inq.clone(),
        clock_id: "protection".to_string(),
        mechanism_id: MechanismId::new("judgment_protection"),
        display_name: "Judgment: Protection".to_string(),
        concurrency: Some(ConcurrencySlot::new(
            jgroup.clone(),
            1,
            ReplacePolicy::NormalCease,
        )),
        max_duration_rounds: None,
        linger_rounds: 0,
        on_cease_conditions: Vec::new(),
        evict_ids: vec!["clock:destruction".to_string()],
    });
    assert_eq!(ok, Ok(vec!["clock:destruction".to_string()]));
    assert_eq!(ledger.group_occupancy(&inq, &jgroup), 2);
}

#[test]
fn martial_flexibility_monotonic_leases_independent_swift_and_paragon_surge_lock() {
    let mut ledger = EncounterLedger::new();
    let brawler = ActorId::new("brawler");
    let flex_group = ConcurrencyGroupId::new("martial_flexibility");
    ledger.set_concurrency_cap(brawler.clone(), flex_group.clone(), 3);

    // Move action: sequential chain [power_attack, cleave] taking weight 2 for 10 rounds.
    let first = ledger.acquire_timed_overlay(AcquireLeaseRequest {
        actor: brawler.clone(),
        mechanism_id: MechanismId::new("martial_flexibility"),
        overlay_kind: "combat_feat_chain".to_string(),
        concurrency: Some(ConcurrencySlot::new(
            flex_group.clone(),
            2,
            ReplacePolicy::SkipLinger,
        )),
        granted_choices: vec!["power_attack".to_string(), "cleave".to_string()],
        duration_rounds: 10,
        action_cost: ActionEconomyCost::Move,
        daily_lock_key: None,
        evict_ids: Vec::new(),
    });
    let (lease1, _) = match first {
        Ok(v) => v,
        Err(err) => panic!("first lease failed: {err}"),
    };
    assert_eq!(lease1, LeaseId::new(1));

    // Advance 3 rounds, then acquire an independent Swift-action 10-round lease (weight 1).
    assert!(ledger.advance_rounds(3).is_ok());
    let second = ledger.acquire_timed_overlay(AcquireLeaseRequest {
        actor: brawler.clone(),
        mechanism_id: MechanismId::new("martial_flexibility_swift"),
        overlay_kind: "combat_feat_swift".to_string(),
        concurrency: Some(ConcurrencySlot::new(
            flex_group.clone(),
            1,
            ReplacePolicy::SkipLinger,
        )),
        granted_choices: vec!["improved_trip".to_string()],
        duration_rounds: 10,
        action_cost: ActionEconomyCost::Swift,
        daily_lock_key: None,
        evict_ids: Vec::new(),
    });
    let (lease2, _) = match second {
        Ok(v) => v,
        Err(err) => panic!("second swift lease failed: {err}"),
    };
    assert_eq!(lease2, LeaseId::new(2));
    assert!(lease2 > lease1);
    assert_eq!(ledger.group_occupancy(&brawler, &flex_group), 3);

    // Advance 7 more rounds (now round 11): lease1 expires at round 11, lease2 survives until 14!
    assert!(ledger.advance_rounds(7).is_ok());
    assert!(!ledger.timed_overlays.contains_key(&lease1));
    assert!(ledger.timed_overlays.contains_key(&lease2));

    // Paragon Surge daily_choice_lock: first casting locks choice; mismatched second fails.
    let caster = ActorId::new("half_elf_sorcerer");
    let ps1 = ledger.acquire_timed_overlay(AcquireLeaseRequest {
        actor: caster.clone(),
        mechanism_id: MechanismId::new("paragon_surge"),
        overlay_kind: "paragon_surge_feat".to_string(),
        concurrency: None,
        granted_choices: vec!["expanded_arcana".to_string()],
        duration_rounds: 10,
        action_cost: ActionEconomyCost::Standard,
        daily_lock_key: Some("paragon_surge".to_string()),
        evict_ids: Vec::new(),
    });
    assert!(ps1.is_ok());

    let ps_mismatch = ledger.acquire_timed_overlay(AcquireLeaseRequest {
        actor: caster.clone(),
        mechanism_id: MechanismId::new("paragon_surge"),
        overlay_kind: "paragon_surge_feat".to_string(),
        concurrency: None,
        granted_choices: vec!["improved_initiative".to_string()],
        duration_rounds: 10,
        action_cost: ActionEconomyCost::Standard,
        daily_lock_key: Some("paragon_surge".to_string()),
        evict_ids: Vec::new(),
    });
    assert!(matches!(
        ps_mismatch,
        Err(LedgerError::DailyChoiceLocked { .. })
    ));

    // Same choice succeeds, and daily reset clears the lock.
    let ps_same = ledger.acquire_timed_overlay(AcquireLeaseRequest {
        actor: caster.clone(),
        mechanism_id: MechanismId::new("paragon_surge"),
        overlay_kind: "paragon_surge_feat".to_string(),
        concurrency: None,
        granted_choices: vec!["expanded_arcana".to_string()],
        duration_rounds: 10,
        action_cost: ActionEconomyCost::Standard,
        daily_lock_key: Some("paragon_surge".to_string()),
        evict_ids: Vec::new(),
    });
    assert!(ps_same.is_ok());
    ledger.reset_cadence(PoolResetCadence::Daily);
    assert!(ledger.daily_choice_locks.is_empty());
}

#[test]
fn witch_hex_24h_lockout_cackle_extension_aura_consent_and_condition_suppression() {
    let mut ledger = EncounterLedger::new();
    let witch = ActorId::new("witch");
    let ogre = ActorId::new("ogre");

    // Witch applies Evil Eye (duration 3 rounds, 24h target lockout).
    assert!(ledger
        .apply_relational_mark(ApplyMarkRequest {
            source: witch.clone(),
            kind: "evil_eye".to_string(),
            target: ogre.clone(),
            mechanism_id: MechanismId::new("hex_evil_eye"),
            duration_rounds: Some(3),
            max_targets_per_source: 0,
            replace_oldest_on_exceed: false,
            bypass_dr: false,
            channel_deltas: vec![ChannelDelta::new("combat.ac", "untyped", -2)],
            target_cooldown_hours: Some(24),
        })
        .is_ok());

    // Re-applying Evil Eye to same ogre fails due to 24h lockout.
    let dup = ledger.apply_relational_mark(ApplyMarkRequest {
        source: witch.clone(),
        kind: "evil_eye".to_string(),
        target: ogre.clone(),
        mechanism_id: MechanismId::new("hex_evil_eye"),
        duration_rounds: Some(3),
        max_targets_per_source: 0,
        replace_oldest_on_exceed: false,
        bypass_dr: false,
        channel_deltas: Vec::new(),
        target_cooldown_hours: Some(24),
    });
    assert!(matches!(dup, Err(LedgerError::LockedOut { .. })));

    // Cackle extends Evil Eye by +1 round (expires 4 -> 5).
    let mark_key = RelationalMarkKey::new(witch, "evil_eye", ogre.clone());
    assert_eq!(ledger.extend_relational_mark(&mark_key, 1), Ok(Some(5)));

    // Skald Inspired Rage consent choices.
    let aura_key = AuraSourceKey::new("skald:inspired_rage");
    ledger.set_active_aura(ActiveAuraState {
        source_key: aura_key.clone(),
        projector: ActorId::new("skald"),
        mechanism_id: MechanismId::new("inspired_rage"),
        label: "Inspired Rage".to_string(),
        radius_feet: 30,
        requires_consent: true,
        own_rage_override_allowed: true,
        active: true,
    });
    let barb = ActorId::new("barbarian");
    let wiz = ActorId::new("wizard");
    assert!(ledger
        .set_aura_consent(barb.clone(), aura_key.clone(), AuraConsent::UseOwnRageStats)
        .is_ok());
    assert_eq!(
        ledger.aura_consent(&barb, &aura_key),
        AuraConsent::UseOwnRageStats
    );
    assert_eq!(ledger.aura_consent(&wiz, &aura_key), AuraConsent::Decline);

    // Condition suppression mask (Unbreakable Heart suppresses confused for 2 rounds while confused lasts 5).
    let confused = ConditionId::new("confused");
    assert!(ledger
        .apply_condition(
            ogre.clone(),
            "confusion_spell".to_string(),
            confused.clone(),
            "Confusion".to_string(),
            Some(5),
        )
        .is_ok());
    assert!(ledger.has_effective_condition(&ogre, &confused));

    let mask_set = BTreeSet::from([confused.clone()]);
    assert!(ledger
        .add_suppression_mask(
            ogre.clone(),
            "unbreakable_heart".to_string(),
            mask_set,
            "Unbreakable Heart".to_string(),
            Some(2),
        )
        .is_ok());
    assert!(ledger.is_condition_suppressed(&ogre, &confused));
    assert!(!ledger.has_effective_condition(&ogre, &confused));

    // After 2 rounds, Unbreakable Heart expires and Confusion resumes automatically!
    assert!(ledger.advance_rounds(2).is_ok());
    assert!(!ledger.is_condition_suppressed(&ogre, &confused));
    assert!(ledger.has_effective_condition(&ogre, &confused));

    // Deterministic canonical fingerprint changes when state changes.
    let fp1 = encounter_ledger_fingerprint(&ledger);
    assert!(fp1.starts_with("fnv1a64:"));
    assert!(ledger.advance_rounds(1).is_ok());
    let fp2 = encounter_ledger_fingerprint(&ledger);
    assert_ne!(fp1, fp2);
}

#[test]
fn failed_lease_preserves_daily_lock_normal_cease_eviction_applies_conditions_and_mark_caps_enforce(
) {
    let mut ledger = EncounterLedger::new();

    // 1. Atomicity: failed acquire_timed_overlay (ConcurrencyEvictionRequired) must NOT mutate daily_choice_locks.
    let caster = ActorId::new("half_elf_brawler");
    let group = ConcurrencyGroupId::new("flex");
    ledger.set_concurrency_cap(caster.clone(), group.clone(), 2);
    assert!(ledger
        .acquire_timed_overlay(AcquireLeaseRequest {
            actor: caster.clone(),
            mechanism_id: MechanismId::new("flex_a"),
            overlay_kind: "flex".to_string(),
            concurrency: Some(ConcurrencySlot::new(
                group.clone(),
                2,
                ReplacePolicy::SkipLinger,
            )),
            granted_choices: vec!["power_attack".to_string(), "cleave".to_string()],
            duration_rounds: 10,
            action_cost: ActionEconomyCost::Move,
            daily_lock_key: None,
            evict_ids: Vec::new(),
        })
        .is_ok());

    let failed_ps = ledger.acquire_timed_overlay(AcquireLeaseRequest {
        actor: caster.clone(),
        mechanism_id: MechanismId::new("paragon_surge"),
        overlay_kind: "paragon_surge".to_string(),
        concurrency: Some(ConcurrencySlot::new(group, 1, ReplacePolicy::SkipLinger)),
        granted_choices: vec!["expanded_arcana".to_string()],
        duration_rounds: 10,
        action_cost: ActionEconomyCost::Standard,
        daily_lock_key: Some("paragon_surge".to_string()),
        evict_ids: Vec::new(),
    });
    assert!(matches!(
        failed_ps,
        Err(LedgerError::ConcurrencyEvictionRequired { .. })
    ));
    assert!(ledger.daily_choice_locks.is_empty());

    // 2. NormalCease eviction applies on_cease_conditions AND linger rounds.
    let barb = ActorId::new("barbarian");
    let stance_group = ConcurrencyGroupId::new("rage_stance");
    assert!(ledger
        .start_clock(StartClockRequest {
            actor: barb.clone(),
            clock_id: "bloodrage".to_string(),
            mechanism_id: MechanismId::new("bloodrage"),
            display_name: "Bloodrage".to_string(),
            concurrency: Some(ConcurrencySlot::new(
                stance_group.clone(),
                1,
                ReplacePolicy::NormalCease,
            )),
            max_duration_rounds: None,
            linger_rounds: 1,
            on_cease_conditions: vec![ConditionId::new("fatigued")],
            evict_ids: Vec::new(),
        })
        .is_ok());
    assert!(ledger
        .start_clock(StartClockRequest {
            actor: barb.clone(),
            clock_id: "calm_stance".to_string(),
            mechanism_id: MechanismId::new("calm_stance"),
            display_name: "Calm Stance".to_string(),
            concurrency: Some(ConcurrencySlot::new(
                stance_group,
                1,
                ReplacePolicy::NormalCease,
            )),
            max_duration_rounds: None,
            linger_rounds: 0,
            on_cease_conditions: Vec::new(),
            evict_ids: Vec::new(),
        })
        .is_ok());
    assert!(ledger.has_effective_condition(&barb, &ConditionId::new("fatigued")));
    let displaced = ledger
        .sustained_clocks
        .get(&ClockInstanceKey::new(barb, "bloodrage"));
    assert_eq!(displaced.and_then(|c| c.lingering_until_round), Some(2));

    // 3. Per-source mark target cap enforcement: replace_oldest_on_exceed = true vs false,
    //    while keeping distinct sources' marks untouched.
    let pal_a = ActorId::new("paladin_a");
    let pal_b = ActorId::new("paladin_b");
    let boss_1 = ActorId::new("boss_1");
    let boss_2 = ActorId::new("boss_2");

    for (src, tgt) in [(&pal_a, &boss_1), (&pal_b, &boss_1)] {
        assert!(ledger
            .apply_relational_mark(ApplyMarkRequest {
                source: src.clone(),
                kind: "smite_evil".to_string(),
                target: tgt.clone(),
                mechanism_id: MechanismId::new("smite_evil"),
                duration_rounds: None,
                max_targets_per_source: 1,
                replace_oldest_on_exceed: true,
                bypass_dr: true,
                channel_deltas: Vec::new(),
                target_cooldown_hours: None,
            })
            .is_ok());
    }

    // Strict cap (replace_oldest_on_exceed = false) rejects a second target for paladin_a.
    let rejected = ledger.apply_relational_mark(ApplyMarkRequest {
        source: pal_a.clone(),
        kind: "smite_evil".to_string(),
        target: boss_2.clone(),
        mechanism_id: MechanismId::new("smite_evil"),
        duration_rounds: None,
        max_targets_per_source: 1,
        replace_oldest_on_exceed: false,
        bypass_dr: true,
        channel_deltas: Vec::new(),
        target_cooldown_hours: None,
    });
    assert!(matches!(
        rejected,
        Err(LedgerError::MarkTargetCapExceeded { max_targets: 1, .. })
    ));
    assert!(ledger
        .relational_marks
        .contains_key(&RelationalMarkKey::new(
            pal_a.clone(),
            "smite_evil",
            boss_1.clone()
        )));

    // replace_oldest_on_exceed = true evicts paladin_a's boss_1 mark and keeps paladin_b's boss_1 mark!
    assert!(ledger
        .apply_relational_mark(ApplyMarkRequest {
            source: pal_a.clone(),
            kind: "smite_evil".to_string(),
            target: boss_2.clone(),
            mechanism_id: MechanismId::new("smite_evil"),
            duration_rounds: None,
            max_targets_per_source: 1,
            replace_oldest_on_exceed: true,
            bypass_dr: true,
            channel_deltas: Vec::new(),
            target_cooldown_hours: None,
        })
        .is_ok());
    assert!(!ledger
        .relational_marks
        .contains_key(&RelationalMarkKey::new(
            pal_a.clone(),
            "smite_evil",
            boss_1.clone()
        )));
    assert!(ledger
        .relational_marks
        .contains_key(&RelationalMarkKey::new(pal_a, "smite_evil", boss_2)));
    assert!(ledger
        .relational_marks
        .contains_key(&RelationalMarkKey::new(pal_b, "smite_evil", boss_1)));
}

#[test]
fn mark_multi_target_evicts_oldest_allows_refresh_and_skip_linger_skips_cease_conditions() {
    let mut ledger = EncounterLedger::new();
    let slayer = ActorId::new("slayer");
    let foes = [
        ActorId::new("foe_1"),
        ActorId::new("foe_2"),
        ActorId::new("foe_3"),
    ];

    // Cap = 2 in same round: applying foe_1, foe_2, foe_3 evicts oldest (foe_1).
    for foe in &foes {
        assert!(ledger
            .apply_relational_mark(ApplyMarkRequest {
                source: slayer.clone(),
                kind: "studied_target".to_string(),
                target: foe.clone(),
                mechanism_id: MechanismId::new("studied_target"),
                duration_rounds: None,
                max_targets_per_source: 2,
                replace_oldest_on_exceed: true,
                bypass_dr: false,
                channel_deltas: Vec::new(),
                target_cooldown_hours: None,
            })
            .is_ok());
    }
    assert!(!ledger
        .relational_marks
        .contains_key(&RelationalMarkKey::new(
            slayer.clone(),
            "studied_target",
            foes[0].clone(),
        )));
    assert!(ledger
        .relational_marks
        .contains_key(&RelationalMarkKey::new(
            slayer.clone(),
            "studied_target",
            foes[1].clone(),
        )));
    assert!(ledger
        .relational_marks
        .contains_key(&RelationalMarkKey::new(
            slayer.clone(),
            "studied_target",
            foes[2].clone(),
        )));

    // Refreshing an existing active mark at cap succeeds even with replace_oldest_on_exceed = false.
    assert!(ledger
        .apply_relational_mark(ApplyMarkRequest {
            source: slayer.clone(),
            kind: "studied_target".to_string(),
            target: foes[1].clone(),
            mechanism_id: MechanismId::new("studied_target"),
            duration_rounds: Some(5),
            max_targets_per_source: 2,
            replace_oldest_on_exceed: false,
            bypass_dr: false,
            channel_deltas: Vec::new(),
            target_cooldown_hours: None,
        })
        .is_ok());

    // SkipLinger eviction does NOT apply on_cease_conditions.
    let bard = ActorId::new("skald");
    let perf = ConcurrencyGroupId::new("performance");
    assert!(ledger
        .start_clock(StartClockRequest {
            actor: bard.clone(),
            clock_id: "song_a".to_string(),
            mechanism_id: MechanismId::new("song_a"),
            display_name: "Song A".to_string(),
            concurrency: Some(ConcurrencySlot::new(
                perf.clone(),
                1,
                ReplacePolicy::SkipLinger,
            )),
            max_duration_rounds: None,
            linger_rounds: 2,
            on_cease_conditions: vec![ConditionId::new("fatigued")],
            evict_ids: Vec::new(),
        })
        .is_ok());
    assert!(ledger
        .start_clock(StartClockRequest {
            actor: bard.clone(),
            clock_id: "song_b".to_string(),
            mechanism_id: MechanismId::new("song_b"),
            display_name: "Song B".to_string(),
            concurrency: Some(ConcurrencySlot::new(perf, 1, ReplacePolicy::SkipLinger)),
            max_duration_rounds: None,
            linger_rounds: 0,
            on_cease_conditions: Vec::new(),
            evict_ids: Vec::new(),
        })
        .is_ok());
    assert!(!ledger.has_effective_condition(&bard, &ConditionId::new("fatigued")));

    // Overflow in acquire_timed_overlay also preserves daily_choice_locks atomically.
    ledger.clock.round = u64::MAX;
    let overflow_res = ledger.acquire_timed_overlay(AcquireLeaseRequest {
        actor: bard,
        mechanism_id: MechanismId::new("paragon_surge"),
        overlay_kind: "paragon_surge".to_string(),
        concurrency: None,
        granted_choices: vec!["expanded_arcana".to_string()],
        duration_rounds: 1,
        action_cost: ActionEconomyCost::Standard,
        daily_lock_key: Some("paragon_surge".to_string()),
        evict_ids: Vec::new(),
    });
    assert!(matches!(overflow_res, Err(LedgerError::Overflow(_))));
    assert!(ledger.daily_choice_locks.is_empty());
}

#[test]
fn encounter_ledger_serde_json_round_trip_with_all_struct_keyed_tables() {
    let mut ledger = EncounterLedger::new();
    let hero = ActorId::new("hero");
    let ally = ActorId::new("ally");
    let foe = ActorId::new("foe");
    let group = ConcurrencyGroupId::new("performance");

    ledger.register_pool(
        hero.clone(),
        PoolId::new("ki_pool"),
        5,
        PoolResetCadence::Daily,
    );
    ledger.set_concurrency_cap(hero.clone(), group.clone(), 2);
    assert!(ledger
        .start_clock(StartClockRequest {
            actor: hero.clone(),
            clock_id: "raging_song".to_string(),
            mechanism_id: MechanismId::new("raging_song"),
            display_name: "Raging Song".to_string(),
            concurrency: Some(ConcurrencySlot::new(group, 1, ReplacePolicy::NormalCease)),
            max_duration_rounds: Some(10),
            linger_rounds: 0,
            on_cease_conditions: Vec::new(),
            evict_ids: Vec::new(),
        })
        .is_ok());
    assert!(ledger
        .apply_relational_mark(ApplyMarkRequest {
            source: hero.clone(),
            kind: "smite_evil".to_string(),
            target: foe.clone(),
            mechanism_id: MechanismId::new("smite_evil"),
            duration_rounds: Some(10),
            max_targets_per_source: 1,
            replace_oldest_on_exceed: true,
            bypass_dr: true,
            channel_deltas: vec![ChannelDelta::new("combat.attack", "untyped", 4)],
            target_cooldown_hours: Some(24),
        })
        .is_ok());
    assert!(ledger
        .acquire_timed_overlay(AcquireLeaseRequest {
            actor: hero.clone(),
            mechanism_id: MechanismId::new("paragon_surge"),
            overlay_kind: "paragon_surge".to_string(),
            concurrency: None,
            granted_choices: vec!["expanded_arcana".to_string()],
            duration_rounds: 5,
            action_cost: ActionEconomyCost::Standard,
            daily_lock_key: Some("paragon_surge".to_string()),
            evict_ids: Vec::new(),
        })
        .is_ok());
    assert!(ledger
        .set_aura_consent(
            ally,
            AuraSourceKey::new("raging_song"),
            AuraConsent::AcceptExternal,
        )
        .is_ok());

    let json = match serde_json::to_string(&ledger) {
        Ok(s) => s,
        Err(err) => panic!("EncounterLedger JSON serialize failed: {err}"),
    };
    let restored: EncounterLedger = match serde_json::from_str(&json) {
        Ok(l) => l,
        Err(err) => panic!("EncounterLedger JSON deserialize failed: {err}"),
    };
    assert_eq!(restored, ledger);
    assert_eq!(restored.pools.len(), 1);
    assert_eq!(restored.sustained_clocks.len(), 1);
    assert_eq!(restored.concurrency_caps.len(), 1);
    assert_eq!(restored.relational_marks.len(), 1);
    assert_eq!(restored.daily_choice_locks.len(), 1);
    assert_eq!(restored.aura_consents.len(), 1);
    assert_eq!(restored.cooldown_lockouts.len(), 1);
}
