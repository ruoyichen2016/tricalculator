//! Exhaustive canonical fingerprint encoders for `stat_dag` and `subordinates` types.
//!
//! Zero `Debug` (`{:?}`) formatting is used anywhere in this module. Every struct
//! is destructured exhaustively and every enum is matched exhaustively so adding
//! any field or variant triggers a compile error until hashed.

use super::hasher::{canonical_enum, canonical_struct, CanonicalHash, FingerprintHasher};
use crate::stat_dag::{
    AbilityBlock, AbilityKind, AbilityRouteKind, AbilityRouteRule, AbilityRouter,
    AbilityScoreValue, AbilityTarget, AcProjection, ActiveCondition, AdvancedWeaponTrainingOption,
    AmplifyBonusType, ArmorBranchSnapshot, ArmorBranchSpec, ArmorCategory, BonusType,
    ChannelBucket, ChannelDerivation, ChannelModifier, ChannelSnapshot, ChannelSpec, ChannelTerm,
    ConditionBits, ConditionSuppressionMask, EquipmentSnapshot, EquipmentTopology, GuardNode,
    LoadBranchSnapshot, LoadBranchSpec, LoadCategory, NaturalArmorBreakdown, NodeStatus,
    RoutedContribution, ScalingTrackSnapshot, ScalingTrackSpec, ShieldBranchSnapshot,
    ShieldBranchSpec, ShieldKind, StandingGuard, StatDag, StatDagOverlay, StatDagSnapshot,
    SuppressedAbilityDuplicate, SuppressionEffect, SuspensionReason, TargetRoutingSnapshot,
    TrackBoost, TrackBoostKind, TrackFrameContribution, WeaponTrainingGroup,
    WeaponTrainingSnapshot, WeaponTrainingSpec, WeaponTrainingTick,
};
use crate::subordinates::{
    MasterBaseSaves, MasterStratum1Snapshot, StratumStage, SubordinateEntity, SubordinateHpRule,
    SubordinateKind, SubordinateMasterGrant, SubordinateSnapshot, ThreeStratumEvaluation,
};

// ---------------------------------------------------------------------------
// stat_dag/bonus.rs
// ---------------------------------------------------------------------------

canonical_enum!(BonusType {
    Untyped,
    Alchemical,
    Armor,
    Circumstance,
    Competence,
    Deflection,
    Dodge,
    Enhancement,
    Inherent,
    Insight,
    Luck,
    Morale,
    NaturalArmorBase,
    NaturalArmorIncrease,
    NaturalArmorEnhancement,
    Profane,
    Racial,
    Resistance,
    Sacred,
    Shield,
    Size,
    Trait,
    Penalty,
});

canonical_struct!(ChannelModifier {
    source_id,
    label,
    bonus_type,
    value,
    stack_key,
    guard_node_id,
});

canonical_struct!(AmplifyBonusType {
    source_id,
    label,
    bonus_type,
    delta,
    target_channel,
    stack_key,
    guard_node_id,
});

canonical_struct!(ChannelBucket {
    positive_winner,
    amplification_applied,
    effective_positive,
    penalties,
    net,
    contributors,
});

canonical_struct!(ChannelSnapshot {
    channel,
    base_value,
    buckets,
    total,
});

canonical_struct!(NaturalArmorBreakdown {
    base,
    increase,
    enhancement,
    total,
});

canonical_struct!(AcProjection {
    total,
    touch,
    flat_footed,
    natural_armor,
});

// ---------------------------------------------------------------------------
// stat_dag/equipment.rs
// ---------------------------------------------------------------------------

canonical_enum!(ArmorCategory {
    None,
    Light,
    Medium,
    Heavy,
});

canonical_enum!(ShieldKind {
    None,
    Buckler,
    Light,
    Heavy,
    Tower,
});

canonical_enum!(LoadCategory {
    Light,
    Medium,
    Heavy,
    Overloaded,
});

canonical_struct!(ArmorBranchSpec {
    category,
    base_ac,
    enhancement_bonus,
    base_acp,
    base_max_dex,
    acp_reduction,
    max_dex_increase,
    ignore_speed_penalty,
});

canonical_struct!(ArmorBranchSnapshot {
    category,
    ac_total,
    effective_acp,
    effective_max_dex,
    slows_speed,
    reduces_run,
});

canonical_struct!(ShieldBranchSpec {
    kind,
    base_ac,
    enhancement_bonus,
    base_acp,
    base_max_dex,
    acp_reduction,
    max_dex_increase,
    waive_tower_attack_penalty,
});

canonical_struct!(ShieldBranchSnapshot {
    kind,
    ac_total,
    ac_suppressed,
    effective_acp,
    effective_max_dex,
    tower_attack_penalty,
});

canonical_struct!(LoadBranchSpec {
    category,
    ignore_speed_penalty,
});

canonical_struct!(LoadBranchSnapshot {
    category,
    effective_acp,
    effective_max_dex,
    slows_speed,
    reduces_run,
});

canonical_struct!(EquipmentTopology {
    armor,
    shield,
    load,
    base_land_speed,
    wield_topology,
});

canonical_struct!(EquipmentSnapshot {
    armor,
    shield,
    load,
    effective_acp,
    effective_max_dex,
    effective_speed,
    run_multiplier,
});

// ---------------------------------------------------------------------------
// stat_dag/ability.rs
// ---------------------------------------------------------------------------

canonical_enum!(AbilityKind {
    Str,
    Dex,
    Con,
    Int,
    Wis,
    Cha,
});

canonical_enum!(AbilityScoreValue {
    unit: [Nonability],
    fields: [Score {
        base_and_bonuses,
        drain,
        damage
    },],
});

canonical_struct!(AbilityBlock { scores });

canonical_enum!(AbilityTarget {
    ArmorClass,
    CombatManeuverDefense,
    HitPointsPerHd,
    FortitudeSave,
    ReflexSave,
    WillSave,
    Concentration,
    Initiative,
    MeleeAttack,
    MeleeDamage,
    RangedAttack,
});

canonical_enum!(AbilityRouteKind {
    ReplacePrimary,
    AddModifier,
    NonabilityFallback,
});

canonical_struct!(AbilityRouteRule {
    id,
    label,
    target,
    kind,
    ability,
    priority,
    non_negative_only,
    max_cap,
    respects_max_dex_cap,
    bonus_type,
    guard_node_id,
});

canonical_struct!(RoutedContribution {
    rule_id,
    label,
    ability,
    bonus_type,
    value,
    is_primary,
});

canonical_struct!(SuppressedAbilityDuplicate {
    rule_id,
    target,
    ability,
});

canonical_struct!(TargetRoutingSnapshot {
    target,
    primary_ability,
    primary_value,
    contributions,
    suppressed_duplicates,
    total_modifier,
});

canonical_struct!(AbilityRouter { rules });

// ---------------------------------------------------------------------------
// stat_dag/guards.rs
// ---------------------------------------------------------------------------

impl CanonicalHash for ConditionBits {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        let Self(bits) = self;
        hasher.begin_struct("ConditionBits");
        hasher.write_u64(*bits);
        hasher.end_struct();
    }
}

canonical_struct!(ActiveCondition {
    id,
    condition,
    source,
    stacks,
    remaining_rounds,
});

canonical_struct!(SuppressionEffect {
    id,
    label,
    suppressed_mask,
    remaining_rounds,
});

canonical_struct!(ConditionSuppressionMask {
    active_conditions,
    suppressions,
});

canonical_enum!(StandingGuard {
    unit: [Always],
    tuple: [All(items), Any(items), Not(inner)],
    fields: [
        ArmorAtMost { max_category },
        ShieldAtMost { max_kind },
        LoadAtMost { max_load },
        AbilityAtLeast { ability, min_score },
        ChannelAtLeast { channel, min_value },
        ChannelAtMost { channel, max_value },
        NodeActive { node_id },
        HasFlag { flag },
        NotCondition { mask },
        HasCondition { mask },
    ],
});

canonical_enum!(SuspensionReason {
    unit: [StandingGuardFailed, PrerequisiteFailed],
    fields: [AncestorSuspended { ancestor_id },],
});

canonical_enum!(NodeStatus {
    unit: [Active],
    fields: [Suspended { reason },],
});

canonical_struct!(GuardNode {
    id,
    label,
    parent_id,
    standing_guard,
    prereq,
    ignore_prerequisites,
    granted_modifiers,
    granted_amplifiers,
    granted_flags,
});

// ---------------------------------------------------------------------------
// stat_dag/scaling.rs
// ---------------------------------------------------------------------------

canonical_struct!(WeaponTrainingGroup {
    group_id,
    acquired_milestone,
    guard_node_id,
});

canonical_struct!(WeaponTrainingTick {
    milestone,
    guard_node_id,
});

canonical_struct!(AdvancedWeaponTrainingOption {
    option_id,
    label,
    acquired_milestone,
    guard_node_id,
});

canonical_struct!(WeaponTrainingSpec {
    groups,
    bonus_ticks,
    awt_options,
});

canonical_struct!(WeaponTrainingSnapshot {
    group_bonuses,
    highest_bonus,
    active_awt_options,
    global_delta,
});

canonical_struct!(TrackFrameContribution {
    frame_index,
    source_id,
    rate,
    guard_node_id,
});

canonical_enum!(TrackBoostKind { HdCapped, Uncapped });

canonical_struct!(TrackBoost {
    source_id,
    label,
    amount,
    kind,
    guard_node_id,
});

canonical_struct!(ScalingTrackSpec {
    track_id,
    startup,
    per_frame_rate_cap,
    frame_contributions,
    boosts,
});

canonical_struct!(ScalingTrackSnapshot {
    track_id,
    raw_level,
    hd_capped_boost,
    uncapped_bonus,
    effective_level,
    effective_floor,
});

// ---------------------------------------------------------------------------
// stat_dag/graph.rs
// ---------------------------------------------------------------------------

canonical_struct!(ChannelTerm {
    channel,
    multiplier,
    divisor,
});

canonical_enum!(ChannelDerivation {
    unit: [Constant],
    fields: [WeightedSum { terms }, MaxOf { sources }, MinOf { sources },],
});

canonical_struct!(ChannelSpec {
    channel,
    base_value,
    derivation,
});

canonical_struct!(StatDag {
    character_hd,
    abilities,
    equipment,
    ability_router,
    conditions,
    flags,
    guard_nodes,
    scaling_tracks,
    weapon_training,
    channels,
    modifiers,
    amplifiers,
    retains_dex_when_flat_footed,
});

canonical_struct!(StatDagOverlay {
    ability_damage,
    ability_drain,
    equipment_override,
    conditions_overlay,
    extra_flags,
    extra_guard_nodes,
    extra_modifiers,
    extra_amplifiers,
    extra_track_boosts,
    retains_dex_when_flat_footed_override,
});

canonical_struct!(StatDagSnapshot {
    character_hd,
    equipment,
    conditions,
    effective_conditions,
    suppressed_conditions,
    abilities,
    guard_statuses,
    active_flags,
    ability_routing,
    scaling_tracks,
    channels,
    weapon_training,
    ac_projection,
    evaluation_order,
});

// ---------------------------------------------------------------------------
// subordinates.rs
// ---------------------------------------------------------------------------

canonical_enum!(SubordinateKind {
    AnimalCompanion,
    Familiar,
    Eidolon,
    Mount,
    Cohort,
    Phantom,
    BondedWeapon,
});

canonical_enum!(StratumStage {
    MasterBase,
    Subordinate,
    MasterFinal,
});

canonical_enum!(SubordinateHpRule {
    unit: [HalfMasterBaseHp],
    fields: [
        OwnHitDice {
            racial_hd_count,
            hit_die_sides,
            rolled_hp,
            flat_bonus_hp
        },
        ItemHardnessAndHp {
            base_hardness,
            base_hp,
            enhancement_bonus,
            hp_per_enhancement
        },
    ],
});

canonical_struct!(SubordinateMasterGrant {
    id,
    label,
    requires_proximity,
    channel_modifiers,
    amplifiers,
    granted_flags,
    granted_nodes,
});

canonical_struct!(SubordinateEntity {
    id,
    name,
    kind,
    is_active,
    within_master_reach,
    scaling_track,
    level_offset,
    hp_rule,
    share_master_bab,
    share_master_base_saves,
    stat_dag,
    master_grants,
    nested_subordinates,
});

canonical_struct!(MasterBaseSaves { fort, reflex, will });

canonical_struct!(MasterStratum1Snapshot {
    stratum,
    master_hd,
    master_base_hp,
    master_base_bab,
    master_base_saves,
    master_track_levels,
    snapshot,
});

canonical_struct!(SubordinateSnapshot {
    id,
    name,
    kind,
    stratum,
    is_active,
    within_master_reach,
    effective_level,
    effective_hp,
    effective_hardness,
    effective_bab,
    effective_base_saves,
    stat_snapshot,
    active_master_grant_ids,
    nested,
});

canonical_struct!(ThreeStratumEvaluation {
    stratum_1_master_base,
    stratum_2_subordinates,
    stratum_3_master_final,
    stratum_3_master_effective_hp,
    stratum_3_master_temp_hp,
    applied_subordinate_grants,
});

// ---------------------------------------------------------------------------
// Public FingerprintHasher writers & standalone deterministic digest helpers
// ---------------------------------------------------------------------------

impl FingerprintHasher {
    pub fn write_bonus_type(&mut self, value: BonusType) {
        value.canonical_hash(self);
    }

    pub fn write_channel_modifier(&mut self, value: &ChannelModifier) {
        value.canonical_hash(self);
    }

    pub fn write_amplify_bonus_type(&mut self, value: &AmplifyBonusType) {
        value.canonical_hash(self);
    }

    pub fn write_channel_snapshot(&mut self, value: &ChannelSnapshot) {
        value.canonical_hash(self);
    }

    pub fn write_equipment_topology(&mut self, value: &EquipmentTopology) {
        value.canonical_hash(self);
    }

    pub fn write_ability_router(&mut self, value: &AbilityRouter) {
        value.canonical_hash(self);
    }

    pub fn write_condition_suppression_mask(&mut self, value: &ConditionSuppressionMask) {
        value.canonical_hash(self);
    }

    pub fn write_guard_node(&mut self, value: &GuardNode) {
        value.canonical_hash(self);
    }

    pub fn write_scaling_track_spec(&mut self, value: &ScalingTrackSpec) {
        value.canonical_hash(self);
    }

    pub fn write_weapon_training_spec(&mut self, value: &WeaponTrainingSpec) {
        value.canonical_hash(self);
    }

    pub fn write_stat_dag(&mut self, value: &StatDag) {
        value.canonical_hash(self);
    }

    pub fn write_stat_dag_overlay(&mut self, value: &StatDagOverlay) {
        value.canonical_hash(self);
    }

    pub fn write_stat_dag_snapshot(&mut self, value: &StatDagSnapshot) {
        value.canonical_hash(self);
    }

    pub fn write_subordinate_kind(&mut self, value: SubordinateKind) {
        value.canonical_hash(self);
    }

    pub fn write_subordinate_entity(&mut self, value: &SubordinateEntity) {
        value.canonical_hash(self);
    }

    pub fn write_three_stratum_evaluation(&mut self, value: &ThreeStratumEvaluation) {
        value.canonical_hash(self);
    }
}

/// Deterministic fingerprint of a Tier 1 [`StatDag`].
pub fn stat_dag_fingerprint(dag: &StatDag) -> String {
    let mut hasher = FingerprintHasher::new();
    hasher.write_tag("pcgen-rust/stat-dag");
    hasher.write_stat_dag(dag);
    hasher.finish()
}

/// Deterministic fingerprint of an evaluated [`StatDagSnapshot`].
pub fn stat_dag_snapshot_fingerprint(snapshot: &StatDagSnapshot) -> String {
    let mut hasher = FingerprintHasher::new();
    hasher.write_tag("pcgen-rust/stat-dag-snapshot");
    hasher.write_stat_dag_snapshot(snapshot);
    hasher.finish()
}

/// Deterministic fingerprint of a [`SubordinateEntity`].
pub fn subordinate_entity_fingerprint(sub: &SubordinateEntity) -> String {
    let mut hasher = FingerprintHasher::new();
    hasher.write_tag("pcgen-rust/subordinate-entity");
    hasher.write_subordinate_entity(sub);
    hasher.finish()
}

/// Deterministic fingerprint of a [`ThreeStratumEvaluation`].
pub fn three_stratum_fingerprint(eval: &ThreeStratumEvaluation) -> String {
    let mut hasher = FingerprintHasher::new();
    hasher.write_tag("pcgen-rust/three-stratum-evaluation");
    hasher.write_three_stratum_evaluation(eval);
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coords::ChannelId;
    use crate::stat_dag::{AbilityBlock, CHANNEL_AC};
    use crate::subordinates::evaluate_three_stratum;

    #[test]
    fn stat_dag_and_snapshot_fingerprints_are_deterministic_and_sensitive() {
        let mut dag = StatDag {
            character_hd: 5,
            abilities: AbilityBlock::from_scores(16, 14, 14, 10, 12, 10),
            ..StatDag::default()
        };
        dag.add_modifier(
            ChannelId::new(CHANNEL_AC),
            ChannelModifier::new("race:na", "Natural Armor", BonusType::NaturalArmorBase, 2),
        );

        let fp1 = stat_dag_fingerprint(&dag);
        let fp2 = stat_dag_fingerprint(&dag);
        assert_eq!(fp1, fp2);
        assert!(fp1.starts_with("fnv1a64:"));

        // Mutating BonusType from NaturalArmorBase -> NaturalArmorIncrease must change digest
        let mut dag_mod = dag.clone();
        dag_mod.modifiers.clear();
        dag_mod.add_modifier(
            ChannelId::new(CHANNEL_AC),
            ChannelModifier::new(
                "race:na",
                "Natural Armor",
                BonusType::NaturalArmorIncrease,
                2,
            ),
        );
        assert_ne!(fp1, stat_dag_fingerprint(&dag_mod));

        // Adding Fate's Favored must change digest
        let mut dag_amp = dag.clone();
        dag_amp.add_amplifier(AmplifyBonusType::fates_favored());
        assert_ne!(fp1, stat_dag_fingerprint(&dag_amp));

        // Evaluated snapshot fingerprint stability and sensitivity
        let snap1 = match dag.evaluate_base() {
            Ok(s) => s,
            Err(err) => panic!("eval failed: {err}"),
        };
        let snap2 = match dag.evaluate_base() {
            Ok(s) => s,
            Err(err) => panic!("eval failed: {err}"),
        };
        assert_eq!(
            stat_dag_snapshot_fingerprint(&snap1),
            stat_dag_snapshot_fingerprint(&snap2)
        );

        let mut overlay = StatDagOverlay::default();
        overlay.add_ability_damage(AbilityKind::Str, 2);
        let snap_damaged = match dag.evaluate_with_overlay(&overlay) {
            Ok(s) => s,
            Err(err) => panic!("damaged eval failed: {err}"),
        };
        assert_ne!(
            stat_dag_snapshot_fingerprint(&snap1),
            stat_dag_snapshot_fingerprint(&snap_damaged)
        );
    }

    #[test]
    fn subordinate_and_three_stratum_fingerprints_capture_proximity_and_kind() {
        let mut toad_near = SubordinateEntity::toad_familiar("fam:toad", "Hopper");
        let mut toad_far = toad_near.clone();
        toad_far.within_master_reach = false;

        assert_ne!(
            subordinate_entity_fingerprint(&toad_near),
            subordinate_entity_fingerprint(&toad_far)
        );

        let master = StatDag {
            character_hd: 3,
            ..StatDag::default()
        };
        let eval_near = match evaluate_three_stratum(
            &master,
            std::slice::from_ref(&toad_near),
            &StatDagOverlay::default(),
        ) {
            Ok(v) => v,
            Err(err) => panic!("eval_near failed: {err}"),
        };
        let eval_far = match evaluate_three_stratum(
            &master,
            std::slice::from_ref(&toad_far),
            &StatDagOverlay::default(),
        ) {
            Ok(v) => v,
            Err(err) => panic!("eval_far failed: {err}"),
        };
        assert_ne!(
            three_stratum_fingerprint(&eval_near),
            three_stratum_fingerprint(&eval_far)
        );

        // Changing SubordinateKind changes digest
        toad_near.kind = SubordinateKind::Mount;
        assert_ne!(
            subordinate_entity_fingerprint(&toad_near),
            subordinate_entity_fingerprint(&SubordinateEntity::toad_familiar("fam:toad", "Hopper"))
        );
    }
}
