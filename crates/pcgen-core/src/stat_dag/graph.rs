//! Two-Tier Residual `StatDAG` with deterministic topological channel evaluation.
//!
//! - **Tier 1 (`StatDag`)**: permanent/resting build state (abilities, 3-branch
//!   equipment topology, `AbilityRouter`, guard/feat graph, semantic scaling tracks,
//!   weapon training, channel formulas, and typed modifiers/amplifiers).
//! - **Tier 2 (`StatDagOverlay`)**: non-destructive encounter residual deltas
//!   (ability damage/drain, temporary buffs, condition suppression masks, temporary
//!   equipment overrides, temporary track boosts) evaluated cleanly without mutating
//!   Tier 1.

use crate::algorithms::{strongly_connected_components, topological_sort};
use crate::coords::{ChannelId, ScalingTrackId};
use crate::rational::Rational;
use crate::stat_dag::ability::{
    AbilityBlock, AbilityKind, AbilityRouter, AbilityTarget, TargetRoutingSnapshot,
};
use crate::stat_dag::bonus::{
    AcProjection, AmplifyBonusType, BonusType, ChannelModifier, ChannelSnapshot,
};
use crate::stat_dag::equipment::{EquipmentSnapshot, EquipmentTopology};
use crate::stat_dag::guards::{
    evaluate_guard_nodes, ConditionBits, ConditionSuppressionMask, GuardEvalContext,
    GuardGraphError, GuardNode, NodeStatus,
};
use crate::stat_dag::scaling::{
    ScalingTrackSnapshot, ScalingTrackSpec, TrackBoost, WeaponTrainingSnapshot, WeaponTrainingSpec,
    WT_GLOBAL_DELTA_CHANNEL, WT_MAX_BONUS_CHANNEL,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

pub const CHANNEL_AC: &str = "combat.ac";
pub const CHANNEL_BAB: &str = "combat.bab";
pub const CHANNEL_FORT: &str = "save.fort";
pub const CHANNEL_REFLEX: &str = "save.reflex";
pub const CHANNEL_WILL: &str = "save.will";
pub const CHANNEL_HP_MAX: &str = "vitality.hp.max";
pub const CHANNEL_HP_TEMP: &str = "vitality.hp.temp";
pub const CHANNEL_HP_PER_HD: &str = "vitality.hp_per_hd";
pub const CHANNEL_EQUIP_ARMOR_ACP: &str = "equip.armor.acp";
pub const CHANNEL_EQUIP_ARMOR_MAX_DEX: &str = "equip.armor.max_dex";
pub const CHANNEL_EQUIP_SHIELD_ACP: &str = "equip.shield.acp";
pub const CHANNEL_EQUIP_SHIELD_MAX_DEX: &str = "equip.shield.max_dex";
pub const CHANNEL_EQUIP_SHIELD_TOWER_ATK: &str = "equip.shield.tower_attack_penalty";
pub const CHANNEL_EQUIP_LOAD_ACP: &str = "equip.load.acp";
pub const CHANNEL_EQUIP_LOAD_MAX_DEX: &str = "equip.load.max_dex";
pub const CHANNEL_EQUIP_ACP: &str = "equip.acp";
pub const CHANNEL_EQUIP_MAX_DEX: &str = "equip.max_dex";
pub const CHANNEL_EQUIP_SPEED: &str = "equip.speed";

/// One linear upstream channel term `(channel_total * multiplier) / divisor`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ChannelTerm {
    pub channel: ChannelId,
    pub multiplier: i32,
    pub divisor: i32,
}

impl ChannelTerm {
    pub fn unit(channel: ChannelId) -> Self {
        Self {
            channel,
            multiplier: 1,
            divisor: 1,
        }
    }

    pub fn scaled(channel: ChannelId, multiplier: i32, divisor: i32) -> Self {
        Self {
            channel,
            multiplier,
            divisor: if divisor == 0 { 1 } else { divisor },
        }
    }

    pub fn evaluate(&self, upstream_total: i32) -> i32 {
        let div = if self.divisor == 0 { 1 } else { self.divisor };
        let prod = i64::from(upstream_total).saturating_mul(i64::from(self.multiplier));
        let quot = prod.div_euclid(i64::from(div));
        if quot > i64::from(i32::MAX) {
            i32::MAX
        } else if quot < i64::from(i32::MIN) {
            i32::MIN
        } else {
            quot as i32
        }
    }
}

/// Acyclic dependency formula computing a channel's base value from upstream channels.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ChannelDerivation {
    #[default]
    Constant,
    WeightedSum {
        terms: Vec<ChannelTerm>,
    },
    MaxOf {
        sources: Vec<ChannelId>,
    },
    MinOf {
        sources: Vec<ChannelId>,
    },
}

impl ChannelDerivation {
    pub fn dependencies(&self) -> Vec<ChannelId> {
        match self {
            Self::Constant => Vec::new(),
            Self::WeightedSum { terms } => terms.iter().map(|t| t.channel.clone()).collect(),
            Self::MaxOf { sources } | Self::MinOf { sources } => sources.clone(),
        }
    }

    pub fn resolve_base(&self, base_value: i32, evaluated: &BTreeMap<ChannelId, i32>) -> i32 {
        match self {
            Self::Constant => base_value,
            Self::WeightedSum { terms } => {
                let mut total = base_value;
                for term in terms {
                    let up = evaluated.get(&term.channel).copied().unwrap_or(0);
                    total = total.saturating_add(term.evaluate(up));
                }
                total
            }
            Self::MaxOf { sources } => {
                let best = sources
                    .iter()
                    .map(|id| evaluated.get(id).copied().unwrap_or(0))
                    .max()
                    .unwrap_or(0);
                base_value.saturating_add(best)
            }
            Self::MinOf { sources } => {
                let worst = sources
                    .iter()
                    .map(|id| evaluated.get(id).copied().unwrap_or(0))
                    .min()
                    .unwrap_or(0);
                base_value.saturating_add(worst)
            }
        }
    }
}

/// Specification for one node in the channel DAG.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ChannelSpec {
    pub channel: ChannelId,
    pub base_value: i32,
    #[serde(default)]
    pub derivation: ChannelDerivation,
}

impl ChannelSpec {
    pub fn constant(channel: ChannelId, base_value: i32) -> Self {
        Self {
            channel,
            base_value,
            derivation: ChannelDerivation::Constant,
        }
    }

    pub fn derived(channel: ChannelId, base_value: i32, derivation: ChannelDerivation) -> Self {
        Self {
            channel,
            base_value,
            derivation,
        }
    }
}

/// Errors returned when evaluating a malformed `StatDag`.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum StatDagError {
    #[error(transparent)]
    GuardGraph(#[from] GuardGraphError),
    #[error("cyclic channel dependency graph involving: {cycle_channels:?}")]
    CyclicChannelGraph { cycle_channels: Vec<ChannelId> },
}

/// Tier 1 (Base / Build) deterministic `StatDAG`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct StatDag {
    pub character_hd: u32,
    pub abilities: AbilityBlock,
    pub equipment: EquipmentTopology,
    pub ability_router: AbilityRouter,
    pub conditions: ConditionSuppressionMask,
    pub flags: BTreeSet<String>,
    pub guard_nodes: Vec<GuardNode>,
    pub scaling_tracks: BTreeMap<ScalingTrackId, ScalingTrackSpec>,
    pub weapon_training: WeaponTrainingSpec,
    pub channels: BTreeMap<ChannelId, ChannelSpec>,
    pub modifiers: BTreeMap<ChannelId, Vec<ChannelModifier>>,
    pub amplifiers: Vec<AmplifyBonusType>,
    pub retains_dex_when_flat_footed: bool,
}

impl Default for StatDag {
    fn default() -> Self {
        Self {
            character_hd: 1,
            abilities: AbilityBlock::default(),
            equipment: EquipmentTopology::default(),
            ability_router: AbilityRouter::default(),
            conditions: ConditionSuppressionMask::default(),
            flags: BTreeSet::new(),
            guard_nodes: Vec::new(),
            scaling_tracks: BTreeMap::new(),
            weapon_training: WeaponTrainingSpec::default(),
            channels: BTreeMap::new(),
            modifiers: BTreeMap::new(),
            amplifiers: Vec::new(),
            retains_dex_when_flat_footed: false,
        }
    }
}

impl StatDag {
    pub fn define_channel(&mut self, spec: ChannelSpec) {
        self.channels.insert(spec.channel.clone(), spec);
    }

    pub fn add_modifier(&mut self, channel: ChannelId, modifier: ChannelModifier) {
        self.modifiers.entry(channel).or_default().push(modifier);
    }

    pub fn add_amplifier(&mut self, amplifier: AmplifyBonusType) {
        self.amplifiers.push(amplifier);
    }

    pub fn add_guard_node(&mut self, node: GuardNode) {
        self.guard_nodes.push(node);
    }

    pub fn add_scaling_track(&mut self, spec: ScalingTrackSpec) {
        self.scaling_tracks.insert(spec.track_id.clone(), spec);
    }

    /// Evaluate Tier 1 (resting build state) with an empty Tier 2 overlay.
    pub fn evaluate_base(&self) -> Result<StatDagSnapshot, StatDagError> {
        self.evaluate_with_overlay(&StatDagOverlay::default())
    }

    /// Evaluate Tier 1 + Tier 2 residual encounter overlay non-destructively.
    pub fn evaluate_with_overlay(
        &self,
        overlay: &StatDagOverlay,
    ) -> Result<StatDagSnapshot, StatDagError> {
        // Stage 1: Merge conditions & 3-branch equipment topology.
        let conditions = self.conditions.merge_overlay(&overlay.conditions_overlay);
        let effective_conditions = conditions.effective_active_mask();
        let suppressed_conditions = conditions.suppressed_mask();
        let equipment = match &overlay.equipment_override {
            Some(ov) => ov.evaluate(),
            None => self.equipment.evaluate(),
        };

        // Stage 2: Resolve ability scores (base + active unconditional/overlay modifiers + drain/damage).
        let unguarded_amps =
            collect_unguarded_amplifiers(&self.amplifiers, &overlay.extra_amplifiers);
        let (abilities, ability_snapshots) = resolve_abilities(self, overlay, &unguarded_amps);

        // Stage 3: Build pre-guard channel map (equipment + abilities + base tracks + topo base channels).
        let mut pre_channels = seed_equipment_and_ability_channels(&equipment, &abilities);
        let empty_active = BTreeSet::new();
        let hd_rat = Rational::from_integer(i64::from(self.character_hd));
        for (track_id, spec) in &self.scaling_tracks {
            let extra = overlay
                .extra_track_boosts
                .get(track_id)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            let snap = spec.evaluate(extra, hd_rat, &empty_active);
            pre_channels.insert(ChannelId::new(track_id.as_str()), snap.effective_floor);
        }
        evaluate_pre_guard_channels(
            self,
            overlay,
            &ability_snapshots,
            &unguarded_amps,
            &mut pre_channels,
        )?;

        // Stage 4: Topological evaluation of transitive StandingGuards & live feat prerequisites.
        let mut merged_flags = self.flags.clone();
        merged_flags.extend(overlay.extra_flags.iter().cloned());
        let mut merged_nodes = self.guard_nodes.clone();
        merged_nodes.extend(overlay.extra_guard_nodes.iter().cloned());

        let guard_ctx = GuardEvalContext {
            equipment: &equipment,
            abilities: &abilities,
            channels: &pre_channels,
            flags: &merged_flags,
            effective_conditions,
        };
        let guard_eval = evaluate_guard_nodes(&merged_nodes, &guard_ctx)?;

        // Stage 5: AbilityRouter (Nonability fallback + custom routing + anti-double-dip).
        let ability_routing = self.ability_router.resolve_all(
            &abilities,
            equipment.effective_max_dex,
            &guard_eval.active_nodes,
        );

        // Stage 6: Semantic ScalingTrackId evaluation (with live guarded boosts).
        let mut scaling_tracks = BTreeMap::new();
        for (track_id, spec) in &self.scaling_tracks {
            let extra = overlay
                .extra_track_boosts
                .get(track_id)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            let snap = spec.evaluate(extra, hd_rat, &guard_eval.active_nodes);
            scaling_tracks.insert(track_id.clone(), snap);
        }

        // Stage 7: Final deterministic topological evaluation over all ChannelIds.
        let channel_ctx = ChannelEvalInputs {
            dag: self,
            overlay,
            equipment: &equipment,
            abilities: &abilities,
            ability_snapshots: &ability_snapshots,
            ability_routing: &ability_routing,
            scaling_tracks: &scaling_tracks,
            guard_eval: &guard_eval,
        };
        let (mut channels, evaluation_order) = evaluate_all_channels(&channel_ctx)?;

        // Stage 8: Staggered Weapon Training reading resolved `wt.global_delta` channel.
        let wt_global_delta = channels
            .get(&ChannelId::new(WT_GLOBAL_DELTA_CHANNEL))
            .map(|c| c.total)
            .unwrap_or(0);
        let weapon_training = self
            .weapon_training
            .evaluate(wt_global_delta, &guard_eval.active_nodes);
        for (group_id, &bonus) in &weapon_training.group_bonuses {
            let chan = ChannelId::new(format!("wt.group.{group_id}"));
            channels.insert(
                chan.clone(),
                ChannelSnapshot::evaluate(chan, bonus, &[], &[]),
            );
        }
        let max_wt_chan = ChannelId::new(WT_MAX_BONUS_CHANNEL);
        channels.insert(
            max_wt_chan.clone(),
            ChannelSnapshot::evaluate(max_wt_chan, weapon_training.highest_bonus, &[], &[]),
        );

        // Stage 9: AC projection (Total, Touch excluding all 3 NA types, Flat-Footed).
        let ac_chan = ChannelId::new(CHANNEL_AC);
        let ac_snap = channels
            .get(&ac_chan)
            .cloned()
            .unwrap_or_else(|| ChannelSnapshot::evaluate(ac_chan, 10, &[], &[]));
        let primary_ac_ability = ability_routing
            .get(&AbilityTarget::ArmorClass)
            .map(|r| r.primary_value)
            .unwrap_or(0);
        let retains_dex = overlay
            .retains_dex_when_flat_footed_override
            .unwrap_or(self.retains_dex_when_flat_footed);
        let ac_projection =
            AcProjection::from_ac_snapshot(&ac_snap, primary_ac_ability, retains_dex);

        Ok(StatDagSnapshot {
            character_hd: self.character_hd,
            equipment,
            conditions,
            effective_conditions,
            suppressed_conditions,
            abilities,
            guard_statuses: guard_eval.statuses,
            active_flags: guard_eval.active_flags,
            ability_routing,
            scaling_tracks,
            channels,
            weapon_training,
            ac_projection,
            evaluation_order,
        })
    }
}

/// Tier 2 (Residual / Encounter) non-destructive overlay applied atop a Tier 1 [`StatDag`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct StatDagOverlay {
    pub ability_damage: BTreeMap<AbilityKind, i32>,
    pub ability_drain: BTreeMap<AbilityKind, i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub equipment_override: Option<EquipmentTopology>,
    pub conditions_overlay: ConditionSuppressionMask,
    pub extra_flags: BTreeSet<String>,
    pub extra_guard_nodes: Vec<GuardNode>,
    pub extra_modifiers: BTreeMap<ChannelId, Vec<ChannelModifier>>,
    pub extra_amplifiers: Vec<AmplifyBonusType>,
    pub extra_track_boosts: BTreeMap<ScalingTrackId, Vec<TrackBoost>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retains_dex_when_flat_footed_override: Option<bool>,
}

impl StatDagOverlay {
    pub fn add_modifier(&mut self, channel: ChannelId, modifier: ChannelModifier) {
        self.extra_modifiers
            .entry(channel)
            .or_default()
            .push(modifier);
    }

    pub fn add_ability_damage(&mut self, ability: AbilityKind, amount: i32) {
        let entry = self.ability_damage.entry(ability).or_insert(0);
        *entry = entry.saturating_add(amount.max(0));
    }

    pub fn add_ability_drain(&mut self, ability: AbilityKind, amount: i32) {
        let entry = self.ability_drain.entry(ability).or_insert(0);
        *entry = entry.saturating_add(amount.max(0));
    }

    pub fn add_track_boost(&mut self, track_id: ScalingTrackId, boost: TrackBoost) {
        self.extra_track_boosts
            .entry(track_id)
            .or_default()
            .push(boost);
    }

    /// Combine two overlays non-destructively (used by Stratum 3 to combine subordinate
    /// master grants with live encounter effects like Barbarian Rage).
    pub fn combine(&self, other: &Self) -> Self {
        let mut ability_damage = self.ability_damage.clone();
        for (&ab, &val) in &other.ability_damage {
            let entry = ability_damage.entry(ab).or_insert(0);
            *entry = entry.saturating_add(val);
        }
        let mut ability_drain = self.ability_drain.clone();
        for (&ab, &val) in &other.ability_drain {
            let entry = ability_drain.entry(ab).or_insert(0);
            *entry = entry.saturating_add(val);
        }
        let equipment_override = other
            .equipment_override
            .clone()
            .or_else(|| self.equipment_override.clone());
        let conditions_overlay = self
            .conditions_overlay
            .merge_overlay(&other.conditions_overlay);
        let mut extra_flags = self.extra_flags.clone();
        extra_flags.extend(other.extra_flags.iter().cloned());
        let mut extra_guard_nodes = self.extra_guard_nodes.clone();
        extra_guard_nodes.extend(other.extra_guard_nodes.iter().cloned());
        let mut extra_modifiers = self.extra_modifiers.clone();
        for (chan, mods) in &other.extra_modifiers {
            extra_modifiers
                .entry(chan.clone())
                .or_default()
                .extend(mods.iter().cloned());
        }
        let mut extra_amplifiers = self.extra_amplifiers.clone();
        extra_amplifiers.extend(other.extra_amplifiers.iter().cloned());
        let mut extra_track_boosts = self.extra_track_boosts.clone();
        for (track, boosts) in &other.extra_track_boosts {
            extra_track_boosts
                .entry(track.clone())
                .or_default()
                .extend(boosts.iter().cloned());
        }
        let retains_dex_when_flat_footed_override = other
            .retains_dex_when_flat_footed_override
            .or(self.retains_dex_when_flat_footed_override);

        Self {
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
        }
    }
}

/// Complete deterministic evaluation snapshot produced by [`StatDag`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct StatDagSnapshot {
    pub character_hd: u32,
    pub equipment: EquipmentSnapshot,
    pub conditions: ConditionSuppressionMask,
    pub effective_conditions: ConditionBits,
    pub suppressed_conditions: ConditionBits,
    pub abilities: AbilityBlock,
    pub guard_statuses: BTreeMap<String, NodeStatus>,
    pub active_flags: BTreeSet<String>,
    pub ability_routing: BTreeMap<AbilityTarget, TargetRoutingSnapshot>,
    pub scaling_tracks: BTreeMap<ScalingTrackId, ScalingTrackSnapshot>,
    pub channels: BTreeMap<ChannelId, ChannelSnapshot>,
    pub weapon_training: WeaponTrainingSnapshot,
    pub ac_projection: AcProjection,
    pub evaluation_order: Vec<ChannelId>,
}

impl StatDagSnapshot {
    pub fn channel_total(&self, channel: &ChannelId) -> i32 {
        self.channels.get(channel).map(|c| c.total).unwrap_or(0)
    }

    pub fn channel(&self, channel: &ChannelId) -> Option<&ChannelSnapshot> {
        self.channels.get(channel)
    }

    pub fn is_node_active(&self, node_id: &str) -> bool {
        self.guard_statuses
            .get(node_id)
            .is_some_and(NodeStatus::is_active)
    }

    pub fn track_level(&self, track_id: &ScalingTrackId) -> Option<Rational> {
        self.scaling_tracks
            .get(track_id)
            .map(|snap| snap.effective_level)
    }
}

fn evaluate_pre_guard_channels(
    dag: &StatDag,
    overlay: &StatDagOverlay,
    ability_snapshots: &BTreeMap<ChannelId, ChannelSnapshot>,
    unguarded_amps: &[AmplifyBonusType],
    pre_channels: &mut BTreeMap<ChannelId, i32>,
) -> Result<(), StatDagError> {
    let ordered_ids: Vec<ChannelId> = dag
        .channels
        .keys()
        .filter(|id| !ability_snapshots.contains_key(*id))
        .cloned()
        .collect();
    if ordered_ids.is_empty() {
        return Ok(());
    }
    let idx_by_id: BTreeMap<&ChannelId, usize> = ordered_ids
        .iter()
        .enumerate()
        .map(|(idx, id)| (id, idx))
        .collect();
    let mut adjacency = vec![Vec::new(); ordered_ids.len()];
    for (idx, id) in ordered_ids.iter().enumerate() {
        if let Some(spec) = dag.channels.get(id) {
            for dep in spec.derivation.dependencies() {
                if let Some(&dep_idx) = idx_by_id.get(&dep) {
                    adjacency[dep_idx].push(idx);
                }
            }
        }
    }
    let Some(topo) = topological_sort(&adjacency) else {
        let sccs = strongly_connected_components(&adjacency);
        let mut cycle_channels = Vec::new();
        for comp in sccs {
            let is_cycle =
                comp.len() > 1 || (comp.len() == 1 && adjacency[comp[0]].contains(&comp[0]));
            if is_cycle {
                for idx in comp {
                    cycle_channels.push(ordered_ids[idx].clone());
                }
            }
        }
        return Err(StatDagError::CyclicChannelGraph { cycle_channels });
    };
    for idx in topo {
        let channel = &ordered_ids[idx];
        let Some(spec) = dag.channels.get(channel) else {
            continue;
        };
        let base = spec.derivation.resolve_base(spec.base_value, pre_channels);
        let mods =
            collect_unguarded_channel_mods(channel, &dag.modifiers, &overlay.extra_modifiers);
        let snap = ChannelSnapshot::evaluate(channel.clone(), base, &mods, unguarded_amps);
        pre_channels.insert(channel.clone(), snap.total);
    }
    Ok(())
}

fn collect_unguarded_amplifiers(
    base: &[AmplifyBonusType],
    overlay: &[AmplifyBonusType],
) -> Vec<AmplifyBonusType> {
    base.iter()
        .chain(overlay.iter())
        .filter(|a| a.guard_node_id.is_none())
        .cloned()
        .collect()
}

fn collect_unguarded_channel_mods(
    channel: &ChannelId,
    base: &BTreeMap<ChannelId, Vec<ChannelModifier>>,
    overlay: &BTreeMap<ChannelId, Vec<ChannelModifier>>,
) -> Vec<ChannelModifier> {
    let mut out = Vec::new();
    if let Some(items) = base.get(channel) {
        out.extend(items.iter().filter(|m| m.guard_node_id.is_none()).cloned());
    }
    if let Some(items) = overlay.get(channel) {
        out.extend(items.iter().filter(|m| m.guard_node_id.is_none()).cloned());
    }
    out
}

struct ChannelEvalInputs<'a> {
    dag: &'a StatDag,
    overlay: &'a StatDagOverlay,
    equipment: &'a EquipmentSnapshot,
    abilities: &'a AbilityBlock,
    ability_snapshots: &'a BTreeMap<ChannelId, ChannelSnapshot>,
    ability_routing: &'a BTreeMap<AbilityTarget, TargetRoutingSnapshot>,
    scaling_tracks: &'a BTreeMap<ScalingTrackId, ScalingTrackSnapshot>,
    guard_eval: &'a crate::stat_dag::guards::GuardEvaluation,
}

fn resolve_abilities(
    dag: &StatDag,
    overlay: &StatDagOverlay,
    amplifiers: &[AmplifyBonusType],
) -> (AbilityBlock, BTreeMap<ChannelId, ChannelSnapshot>) {
    let mut resolved = AbilityBlock::default();
    let mut snapshots = BTreeMap::new();
    for ability in AbilityKind::ALL {
        let base_val = dag.abilities.get(ability);
        if base_val.is_nonability() {
            resolved.set(
                ability,
                crate::stat_dag::ability::AbilityScoreValue::Nonability,
            );
            continue;
        }
        let chan = ability.score_channel_id();
        let mut mods =
            collect_unguarded_channel_mods(&chan, &dag.modifiers, &overlay.extra_modifiers);
        let (base_score, base_drain, base_damage) = match base_val {
            crate::stat_dag::ability::AbilityScoreValue::Score {
                base_and_bonuses,
                drain,
                damage,
            } => (base_and_bonuses, drain, damage),
            crate::stat_dag::ability::AbilityScoreValue::Nonability => (0, 0, 0),
        };
        let pre_snap = ChannelSnapshot::evaluate(chan.clone(), base_score, &mods, amplifiers);
        let total_drain = base_drain.saturating_add(
            overlay
                .ability_drain
                .get(&ability)
                .copied()
                .unwrap_or(0)
                .max(0),
        );
        let total_damage = base_damage.saturating_add(
            overlay
                .ability_damage
                .get(&ability)
                .copied()
                .unwrap_or(0)
                .max(0),
        );
        let final_val = crate::stat_dag::ability::AbilityScoreValue::Score {
            base_and_bonuses: pre_snap.total,
            drain: total_drain,
            damage: total_damage,
        };
        let clamped_score = final_val.effective_score().unwrap_or(0);
        let applied_drop = pre_snap.total.saturating_sub(clamped_score);
        if applied_drop > 0 {
            mods.push(ChannelModifier::new(
                format!("ability_penalty:{}", ability.key()),
                "Ability Drain/Damage",
                BonusType::Penalty,
                -applied_drop,
            ));
        }
        let final_snap = ChannelSnapshot::evaluate(chan.clone(), base_score, &mods, amplifiers);
        snapshots.insert(chan, final_snap);
        resolved.set(ability, final_val);
    }
    (resolved, snapshots)
}

fn seed_equipment_and_ability_channels(
    equipment: &EquipmentSnapshot,
    abilities: &AbilityBlock,
) -> BTreeMap<ChannelId, i32> {
    let mut out = BTreeMap::new();
    out.insert(
        ChannelId::new(CHANNEL_EQUIP_ARMOR_ACP),
        equipment.armor.effective_acp,
    );
    if let Some(cap) = equipment.armor.effective_max_dex {
        out.insert(ChannelId::new(CHANNEL_EQUIP_ARMOR_MAX_DEX), cap);
    }
    out.insert(
        ChannelId::new(CHANNEL_EQUIP_SHIELD_ACP),
        equipment.shield.effective_acp,
    );
    if let Some(cap) = equipment.shield.effective_max_dex {
        out.insert(ChannelId::new(CHANNEL_EQUIP_SHIELD_MAX_DEX), cap);
    }
    out.insert(
        ChannelId::new(CHANNEL_EQUIP_SHIELD_TOWER_ATK),
        equipment.shield.tower_attack_penalty,
    );
    out.insert(
        ChannelId::new(CHANNEL_EQUIP_LOAD_ACP),
        equipment.load.effective_acp,
    );
    if let Some(cap) = equipment.load.effective_max_dex {
        out.insert(ChannelId::new(CHANNEL_EQUIP_LOAD_MAX_DEX), cap);
    }
    out.insert(ChannelId::new(CHANNEL_EQUIP_ACP), equipment.effective_acp);
    if let Some(cap) = equipment.effective_max_dex {
        out.insert(ChannelId::new(CHANNEL_EQUIP_MAX_DEX), cap);
    }
    out.insert(
        ChannelId::new(CHANNEL_EQUIP_SPEED),
        equipment.effective_speed,
    );

    for ability in AbilityKind::ALL {
        let val = abilities.get(ability);
        if let Some(score) = val.effective_score() {
            out.insert(ability.score_channel_id(), score);
        }
        out.insert(ability.mod_channel_id(), val.modifier_or_zero());
    }
    out
}

fn evaluate_all_channels(
    ctx: &ChannelEvalInputs<'_>,
) -> Result<(BTreeMap<ChannelId, ChannelSnapshot>, Vec<ChannelId>), StatDagError> {
    let mut specs =
        build_effective_channel_specs(ctx.dag, ctx.equipment, ctx.abilities, ctx.scaling_tracks);
    let mut mods_by_channel = collect_all_active_modifiers(
        ctx.dag,
        ctx.overlay,
        ctx.equipment,
        ctx.ability_routing,
        ctx.guard_eval,
    );
    let active_amps = collect_all_active_amplifiers(ctx.dag, ctx.overlay, ctx.guard_eval);

    // Pre-resolved ability score channels stay authoritative (prevents double-counting score mods).
    for ability_chan in ctx.ability_snapshots.keys() {
        mods_by_channel.remove(ability_chan);
    }

    // Ensure every channel referenced by modifiers or derivations has a ChannelSpec.
    let mut all_ids: BTreeSet<ChannelId> = specs.keys().cloned().collect();
    for id in mods_by_channel.keys() {
        all_ids.insert(id.clone());
    }
    let deps_snapshot: Vec<ChannelId> = specs
        .values()
        .flat_map(|s| s.derivation.dependencies())
        .collect();
    for dep in deps_snapshot {
        all_ids.insert(dep);
    }
    for id in &all_ids {
        specs
            .entry(id.clone())
            .or_insert_with(|| ChannelSpec::constant(id.clone(), 0));
    }

    let ordered_ids: Vec<ChannelId> = specs.keys().cloned().collect();
    let idx_by_id: BTreeMap<&ChannelId, usize> = ordered_ids
        .iter()
        .enumerate()
        .map(|(idx, id)| (id, idx))
        .collect();

    let mut adjacency = vec![Vec::new(); ordered_ids.len()];
    for (idx, id) in ordered_ids.iter().enumerate() {
        if ctx.ability_snapshots.contains_key(id) {
            continue;
        }
        if let Some(spec) = specs.get(id) {
            for dep in spec.derivation.dependencies() {
                if let Some(&dep_idx) = idx_by_id.get(&dep) {
                    adjacency[dep_idx].push(idx);
                }
            }
        }
    }

    let Some(topo) = topological_sort(&adjacency) else {
        let sccs = strongly_connected_components(&adjacency);
        let mut cycle_channels = Vec::new();
        for comp in sccs {
            let is_cycle =
                comp.len() > 1 || (comp.len() == 1 && adjacency[comp[0]].contains(&comp[0]));
            if is_cycle {
                for idx in comp {
                    cycle_channels.push(ordered_ids[idx].clone());
                }
            }
        }
        return Err(StatDagError::CyclicChannelGraph { cycle_channels });
    };

    let mut evaluated_totals: BTreeMap<ChannelId, i32> = BTreeMap::new();
    let mut snapshots: BTreeMap<ChannelId, ChannelSnapshot> = BTreeMap::new();
    let mut evaluation_order = Vec::with_capacity(topo.len());

    for idx in topo {
        let id = ordered_ids[idx].clone();
        if let Some(pre_snap) = ctx.ability_snapshots.get(&id) {
            evaluated_totals.insert(id.clone(), pre_snap.total);
            snapshots.insert(id.clone(), pre_snap.clone());
            evaluation_order.push(id);
            continue;
        }
        let spec = match specs.get(&id) {
            Some(s) => s,
            None => continue,
        };
        let base = spec
            .derivation
            .resolve_base(spec.base_value, &evaluated_totals);
        let mods = mods_by_channel.remove(&id).unwrap_or_default();
        let snap = ChannelSnapshot::evaluate(id.clone(), base, &mods, &active_amps);
        evaluated_totals.insert(id.clone(), snap.total);
        snapshots.insert(id.clone(), snap);
        evaluation_order.push(id);
    }

    Ok((snapshots, evaluation_order))
}

fn build_effective_channel_specs(
    dag: &StatDag,
    equipment: &EquipmentSnapshot,
    abilities: &AbilityBlock,
    scaling_tracks: &BTreeMap<ScalingTrackId, ScalingTrackSnapshot>,
) -> BTreeMap<ChannelId, ChannelSpec> {
    let mut specs = dag.channels.clone();
    specs
        .entry(ChannelId::new(CHANNEL_AC))
        .or_insert_with(|| ChannelSpec::constant(ChannelId::new(CHANNEL_AC), 10));

    let seeded = seed_equipment_and_ability_channels(equipment, abilities);
    for (chan, val) in seeded {
        specs
            .entry(chan.clone())
            .or_insert_with(|| ChannelSpec::constant(chan, val));
    }
    for (track_id, snap) in scaling_tracks {
        let chan = ChannelId::new(track_id.as_str());
        specs.insert(
            chan.clone(),
            ChannelSpec::constant(chan, snap.effective_floor),
        );
    }
    specs
}

fn collect_all_active_modifiers(
    dag: &StatDag,
    overlay: &StatDagOverlay,
    equipment: &EquipmentSnapshot,
    ability_routing: &BTreeMap<AbilityTarget, TargetRoutingSnapshot>,
    guard_eval: &crate::stat_dag::guards::GuardEvaluation,
) -> BTreeMap<ChannelId, Vec<ChannelModifier>> {
    let mut out: BTreeMap<ChannelId, Vec<ChannelModifier>> = BTreeMap::new();

    for (chan, mods) in &dag.modifiers {
        for m in mods {
            if modifier_guard_active(&m.guard_node_id, &guard_eval.active_nodes) {
                out.entry(chan.clone()).or_default().push(m.clone());
            }
        }
    }
    for (chan, mods) in &overlay.extra_modifiers {
        for m in mods {
            if modifier_guard_active(&m.guard_node_id, &guard_eval.active_nodes) {
                out.entry(chan.clone()).or_default().push(m.clone());
            }
        }
    }
    for (chan, m) in &guard_eval.emitted_modifiers {
        out.entry(chan.clone()).or_default().push(m.clone());
    }

    // Equipment AC contributions into `combat.ac`.
    let ac_chan = ChannelId::new(CHANNEL_AC);
    if equipment.armor.ac_total != 0 {
        out.entry(ac_chan.clone())
            .or_default()
            .push(ChannelModifier::new(
                "equip:armor",
                "Worn Armor",
                BonusType::Armor,
                equipment.armor.ac_total,
            ));
    }
    if equipment.shield.ac_total != 0 {
        out.entry(ac_chan).or_default().push(ChannelModifier::new(
            "equip:shield",
            "Equipped Shield",
            BonusType::Shield,
            equipment.shield.ac_total,
        ));
    }

    // Ability-routed modifiers into canonical target channels.
    for (target, route_snap) in ability_routing {
        let chan = target.channel_id();
        let routed_mods = route_snap.to_channel_modifiers();
        if !routed_mods.is_empty() {
            out.entry(chan).or_default().extend(routed_mods);
        }
    }

    out
}

fn collect_all_active_amplifiers(
    dag: &StatDag,
    overlay: &StatDagOverlay,
    guard_eval: &crate::stat_dag::guards::GuardEvaluation,
) -> Vec<AmplifyBonusType> {
    let mut amps = Vec::new();
    for amp in dag.amplifiers.iter().chain(overlay.extra_amplifiers.iter()) {
        if modifier_guard_active(&amp.guard_node_id, &guard_eval.active_nodes) {
            amps.push(amp.clone());
        }
    }
    amps.extend(guard_eval.emitted_amplifiers.iter().cloned());
    amps
}

fn modifier_guard_active(guard_node_id: &Option<String>, active_nodes: &BTreeSet<String>) -> bool {
    match guard_node_id {
        Some(id) => active_nodes.contains(id),
        None => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stat_dag::equipment::{ArmorBranchSpec, ArmorCategory};
    use crate::stat_dag::guards::{StandingGuard, SuspensionReason};

    #[test]
    fn reactive_str_damage_suspends_power_attack_and_cleave_then_restores_on_heal() {
        let mut dag = StatDag {
            character_hd: 4,
            abilities: AbilityBlock::from_scores(13, 12, 14, 10, 10, 10),
            ..StatDag::default()
        };
        dag.define_channel(ChannelSpec::constant(ChannelId::new(CHANNEL_BAB), 4));

        dag.add_guard_node(
            GuardNode::new("feat.power_attack", "Power Attack")
                .with_prereq(StandingGuard::All(vec![
                    StandingGuard::AbilityAtLeast {
                        ability: AbilityKind::Str,
                        min_score: 13,
                    },
                    StandingGuard::ChannelAtLeast {
                        channel: ChannelId::new(CHANNEL_BAB),
                        min_value: 1,
                    },
                ]))
                .with_modifier(
                    ChannelId::new("combat.power_attack.damage"),
                    ChannelModifier::new(
                        "feat:power_attack",
                        "Power Attack",
                        BonusType::Untyped,
                        4,
                    ),
                )
                .with_flag("has_power_attack"),
        );

        dag.add_guard_node(
            GuardNode::new("feat.cleave", "Cleave")
                .with_prereq(StandingGuard::All(vec![
                    StandingGuard::AbilityAtLeast {
                        ability: AbilityKind::Str,
                        min_score: 13,
                    },
                    StandingGuard::NodeActive {
                        node_id: "feat.power_attack".to_string(),
                    },
                ]))
                .with_flag("has_cleave"),
        );

        // Great Cleave depends strictly on NodeActive("feat.cleave") — tests transitive suspension!
        dag.add_guard_node(
            GuardNode::new("feat.great_cleave", "Great Cleave")
                .with_prereq(StandingGuard::NodeActive {
                    node_id: "feat.cleave".to_string(),
                })
                .with_flag("has_great_cleave"),
        );

        // 1. Resting base build (STR 13): all three feats active!
        let base_snap = match dag.evaluate_base() {
            Ok(s) => s,
            Err(err) => panic!("base eval failed: {err}"),
        };
        assert!(base_snap.is_node_active("feat.power_attack"));
        assert!(base_snap.is_node_active("feat.cleave"));
        assert!(base_snap.is_node_active("feat.great_cleave"));
        assert_eq!(
            base_snap.channel_total(&ChannelId::new("combat.power_attack.damage")),
            4
        );

        // 2. Mid-encounter STR damage (-2 => STR 13 -> 11): Power Attack, Cleave, Great Cleave ALL suspend!
        let mut damaged_overlay = StatDagOverlay::default();
        damaged_overlay.add_ability_damage(AbilityKind::Str, 2);
        let damaged_snap = match dag.evaluate_with_overlay(&damaged_overlay) {
            Ok(s) => s,
            Err(err) => panic!("damaged eval failed: {err}"),
        };
        assert_eq!(
            damaged_snap
                .abilities
                .get(AbilityKind::Str)
                .effective_score(),
            Some(11)
        );
        assert!(!damaged_snap.is_node_active("feat.power_attack"));
        assert!(!damaged_snap.is_node_active("feat.cleave"));
        assert!(!damaged_snap.is_node_active("feat.great_cleave"));
        assert_eq!(
            damaged_snap.guard_statuses.get("feat.power_attack"),
            Some(&NodeStatus::Suspended {
                reason: SuspensionReason::PrerequisiteFailed
            })
        );
        assert_eq!(
            damaged_snap.guard_statuses.get("feat.great_cleave"),
            Some(&NodeStatus::Suspended {
                reason: SuspensionReason::PrerequisiteFailed
            })
        );
        assert_eq!(
            damaged_snap.channel_total(&ChannelId::new("combat.power_attack.damage")),
            0
        );
        assert!(!damaged_snap.active_flags.contains("has_cleave"));

        // 3. Lesser Restoration heals STR damage -> all three re-awaken immediately!
        let healed_snap = match dag.evaluate_with_overlay(&StatDagOverlay::default()) {
            Ok(s) => s,
            Err(err) => panic!("healed eval failed: {err}"),
        };
        assert_eq!(
            healed_snap
                .abilities
                .get(AbilityKind::Str)
                .effective_score(),
            Some(13)
        );
        assert!(healed_snap.is_node_active("feat.power_attack"));
        assert!(healed_snap.is_node_active("feat.cleave"));
        assert!(healed_snap.is_node_active("feat.great_cleave"));
        assert_eq!(
            healed_snap.channel_total(&ChannelId::new("combat.power_attack.damage")),
            4
        );
    }

    #[test]
    fn stat_dag_detects_channel_cycles_and_guard_cycles_cleanly() {
        let mut dag = StatDag::default();
        dag.define_channel(ChannelSpec::derived(
            ChannelId::new("chan.a"),
            0,
            ChannelDerivation::WeightedSum {
                terms: vec![ChannelTerm::unit(ChannelId::new("chan.b"))],
            },
        ));
        dag.define_channel(ChannelSpec::derived(
            ChannelId::new("chan.b"),
            0,
            ChannelDerivation::WeightedSum {
                terms: vec![ChannelTerm::unit(ChannelId::new("chan.a"))],
            },
        ));
        let err = dag.evaluate_base();
        assert!(matches!(err, Err(StatDagError::CyclicChannelGraph { .. })));

        let mut guard_cycle = StatDag::default();
        guard_cycle.add_guard_node(GuardNode::new("node.a", "Node A").with_prereq(
            StandingGuard::NodeActive {
                node_id: "node.b".to_string(),
            },
        ));
        guard_cycle.add_guard_node(GuardNode::new("node.b", "Node B").with_prereq(
            StandingGuard::NodeActive {
                node_id: "node.a".to_string(),
            },
        ));
        let guard_err = guard_cycle.evaluate_base();
        assert!(matches!(
            guard_err,
            Err(StatDagError::GuardGraph(
                GuardGraphError::CyclicGuardGraph { .. }
            ))
        ));
    }

    #[test]
    fn stat_dag_overlay_heavy_armor_suspends_ranger_style_without_mutating_tier1() {
        let mut dag = StatDag {
            equipment: EquipmentTopology {
                armor: ArmorBranchSpec {
                    category: ArmorCategory::Light,
                    base_ac: 4,
                    ..ArmorBranchSpec::default()
                },
                ..EquipmentTopology::default()
            },
            ..StatDag::default()
        };
        dag.add_guard_node(
            GuardNode::new("ranger.combat_style", "Combat Style").with_standing_guard(
                StandingGuard::ArmorAtMost {
                    max_category: ArmorCategory::Light,
                },
            ),
        );
        dag.add_guard_node(
            GuardNode::new("feat.rapid_shot", "Rapid Shot")
                .with_parent("ranger.combat_style")
                .ignoring_prerequisites()
                .with_flag("rapid_shot_ready"),
        );

        let base = match dag.evaluate_base() {
            Ok(s) => s,
            Err(err) => panic!("base failed: {err}"),
        };
        assert!(base.active_flags.contains("rapid_shot_ready"));

        let heavy_overlay = StatDagOverlay {
            equipment_override: Some(EquipmentTopology {
                armor: ArmorBranchSpec {
                    category: ArmorCategory::Heavy,
                    base_ac: 9,
                    ..ArmorBranchSpec::default()
                },
                ..EquipmentTopology::default()
            }),
            ..StatDagOverlay::default()
        };
        let heavy = match dag.evaluate_with_overlay(&heavy_overlay) {
            Ok(s) => s,
            Err(err) => panic!("heavy overlay failed: {err}"),
        };
        assert!(!heavy.active_flags.contains("rapid_shot_ready"));
        assert!(!heavy.is_node_active("feat.rapid_shot"));
        // Tier 1 remains untouched!
        let still_light = match dag.evaluate_base() {
            Ok(s) => s,
            Err(err) => panic!("second base failed: {err}"),
        };
        assert!(still_light.active_flags.contains("rapid_shot_ready"));
    }
}
