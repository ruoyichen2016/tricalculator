//! 9-atom `MechanismIR`, `ConcurrencySlot` / `LeaseId` bindings, and 4-hook roll / 6-stage damage pipelines.

pub mod atoms;
pub mod hash;
pub mod spec;

pub use atoms::{
    AuraProjectionSpec, ChannelDelta, ClockSpec, ConcurrencySlot, ConditionEffectSpec,
    ConditionOperation, DamageKindTag, DamageStageHook, DamageTransformSpec, DrRule,
    EnergyResistRule, HookTrigger, MechanismAtom, PoolKind, PoolResetCadence, PoolSpec,
    PostRollInterruptKind, RageHpMode, RelationalMarkSpec, ReplacePolicy, RiderHookSpec,
    RiderPayload, RollHookStage, RollModifierSpec, RollPoolPolicy, SaveDamageEffect,
    TimedOverlaySpec,
};
pub use hash::{
    decision_slot_fingerprint, encounter_ledger_fingerprint, mechanism_spec_fingerprint,
    CanonicalHash,
};
pub use spec::{
    ActionEconomyCost, ActorId, AuraConsent, ChoiceItem, ConcurrencyGroupId, ConditionId,
    DecisionSlotSpec, HookTag, MechanismId, MechanismSpec, ParamSpec, PoolId, RebindCadence,
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::abstract_values::{BypassFormula, DiceTerm};
    use crate::coords::AuraSourceKey;
    use std::collections::BTreeSet;

    #[test]
    fn nine_atom_ir_round_trips_serde_and_hashes_deterministically() {
        let mut spec = MechanismSpec::new(
            "paladin_lay_on_hands",
            "Lay on Hands",
            ActionEconomyCost::Standard,
        );
        spec.emits_invoke_hooks.push(HookTag::new("lay_on_hands"));
        spec.atoms = vec![
            MechanismAtom::Pool(PoolSpec {
                pool_id: PoolId::new("lay_on_hands"),
                max_charges: 6,
                spend_cost: 1,
                cadence: PoolResetCadence::Daily,
                kind: PoolKind::DiscreteUses,
                clamp_to_remaining: false,
            }),
            MechanismAtom::Clock(ClockSpec {
                clock_id: "rage".to_string(),
                display_name: "Rage".to_string(),
                max_duration_rounds: Some(8),
                upkeep_pool: Some(PoolId::new("rage_rounds")),
                upkeep_cost_per_round: 1,
                linger_rounds: 0,
                concurrency: Some(ConcurrencySlot::new(
                    "rage_state",
                    1,
                    ReplacePolicy::NormalCease,
                )),
                on_cease_conditions: vec![ConditionId::new("fatigued")],
            }),
            MechanismAtom::RelationalMark(RelationalMarkSpec {
                kind: "smite_evil".to_string(),
                duration_rounds: None,
                max_targets_per_source: 1,
                replace_oldest_on_exceed: true,
                bypass_dr: true,
                channel_deltas: vec![ChannelDelta::new("combat.attack", "untyped", 4)],
                target_cooldown_hours: None,
            }),
            MechanismAtom::OpenRider(RiderHookSpec {
                rider_id: "mercy_fatigued".to_string(),
                label: "Mercy: Fatigued".to_string(),
                trigger: HookTrigger::InvokeHook {
                    hook_tag: HookTag::new("lay_on_hands"),
                },
                required_features: vec!["mercy_fatigued".to_string()],
                payload: RiderPayload::CureConditions {
                    conditions: vec![ConditionId::new("fatigued")],
                },
            }),
            MechanismAtom::AuraProjection(AuraProjectionSpec {
                source_key: AuraSourceKey::new("skald:inspired_rage"),
                radius_feet: 30,
                affects_self: true,
                affects_allies: true,
                affects_enemies: false,
                requires_consent: true,
                own_rage_override_allowed: true,
                shared_clock_id: Some("inspired_rage".to_string()),
                granted_deltas: vec![ChannelDelta::new("stat.str", "morale", 2)],
                shared_rider_clocks: vec!["rage".to_string()],
            }),
            MechanismAtom::TimedOverlay(TimedOverlaySpec {
                overlay_kind: "martial_flexibility".to_string(),
                duration_rounds: 10,
                concurrency: Some(ConcurrencySlot::new(
                    "martial_flexibility",
                    2,
                    ReplacePolicy::SkipLinger,
                )),
                max_chain_len: 3,
                allow_independent_lease: true,
                daily_choice_lock_key: None,
                action_cost: ActionEconomyCost::Move,
                catalog_key: "combat_feats".to_string(),
            }),
            MechanismAtom::ConditionEffect(ConditionEffectSpec {
                operation: ConditionOperation::SuppressMask {
                    mask_id: "remove_fear".to_string(),
                    suppressed_conditions: BTreeSet::from([
                        ConditionId::new("shaken"),
                        ConditionId::new("frightened"),
                    ]),
                    duration_rounds: Some(100),
                    source: "Remove Fear".to_string(),
                },
                applies_to_target: true,
            }),
            MechanismAtom::RollModifier(RollModifierSpec {
                modifier_id: "fortune_hex".to_string(),
                stage: RollHookStage::PreRollPool {
                    policy: RollPoolPolicy::RollTwiceTakeHighest,
                },
            }),
            MechanismAtom::DamageTransform(DamageTransformSpec {
                transform_id: "empowered_max_blast".to_string(),
                stage: DamageStageHook::RawDice {
                    term: DiceTerm::new(2, 8, 10),
                    empowered: true,
                    maximized: true,
                    damage_kind: DamageKindTag::Fire,
                    bypass_traits: BTreeSet::from(["magic".to_string()]),
                    weapon_enhancement: 0,
                },
            }),
        ];

        assert_eq!(spec.atoms.len(), 9);
        let json = match serde_json::to_string(&spec) {
            Ok(s) => s,
            Err(err) => panic!("serialize MechanismSpec failed: {err}"),
        };
        let decoded: MechanismSpec = match serde_json::from_str(&json) {
            Ok(v) => v,
            Err(err) => panic!("deserialize MechanismSpec failed: {err}"),
        };
        assert_eq!(decoded, spec);

        let fp1 = mechanism_spec_fingerprint(&spec);
        let fp2 = mechanism_spec_fingerprint(&decoded);
        assert_eq!(fp1, fp2);
        assert!(fp1.starts_with("fnv1a64:"));

        // Mutating any nested atom field must alter the canonical fingerprint.
        let mut mutated = spec;
        mutated
            .atoms
            .push(MechanismAtom::DamageTransform(DamageTransformSpec {
                transform_id: "dr_check".to_string(),
                stage: DamageStageHook::DrOrEnergyResist {
                    dr: Some(DrRule::new(10, BypassFormula::atom("good"))),
                    energy_resist: None,
                },
            }));
        assert_ne!(fp1, mechanism_spec_fingerprint(&mutated));
    }

    #[test]
    fn aura_consent_wire_tokens_round_trip() {
        for variant in [
            AuraConsent::AcceptExternal,
            AuraConsent::UseOwnRageStats,
            AuraConsent::Decline,
        ] {
            assert_eq!(AuraConsent::parse_str(variant.as_str()), Some(variant));
        }
        assert_eq!(AuraConsent::parse_str("unknown"), None);
    }

    #[test]
    fn decision_slot_fingerprint_is_sensitive_to_cadence_and_constraints() {
        let mut slot = DecisionSlotSpec::new(
            "wandering_spirit",
            "Wandering Spirit",
            RebindCadence::DailyRest,
            1,
        );
        slot.distinct_from.push("primary_spirit".to_string());
        slot.options.push(ChoiceItem::new("life", "Life Spirit"));

        let fp1 = decision_slot_fingerprint(&slot);
        let mut changed = slot;
        changed.cadence = RebindCadence::EncounterTimed;
        assert_ne!(fp1, decision_slot_fingerprint(&changed));
    }
}
