//! Transitive `StandingGuard`s, live reactive feat suspension, and
//! `ConditionSuppressionMask` (*Unbreakable Heart*, *Remove Fear*, *Death Ward*).

use crate::algorithms::{strongly_connected_components, topological_sort};
use crate::coords::ChannelId;
use crate::stat_dag::ability::{AbilityBlock, AbilityKind};
use crate::stat_dag::bonus::{AmplifyBonusType, ChannelModifier};
use crate::stat_dag::equipment::{ArmorCategory, EquipmentSnapshot, LoadCategory, ShieldKind};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign};
use thiserror::Error;

/// 64-bit canonical d20 condition bitmask (1-cycle bitwise union/difference).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct ConditionBits(pub u64);

impl ConditionBits {
    pub const EMPTY: Self = Self(0);

    pub const SHAKEN: Self = Self(1u64 << 0);
    pub const FRIGHTENED: Self = Self(1u64 << 1);
    pub const PANICKED: Self = Self(1u64 << 2);
    pub const COWERING: Self = Self(1u64 << 3);
    pub const CONFUSED: Self = Self(1u64 << 4);
    pub const FASCINATED: Self = Self(1u64 << 5);
    pub const CHARMED: Self = Self(1u64 << 6);
    pub const DOMINATED: Self = Self(1u64 << 7);
    pub const NEGATIVE_LEVEL: Self = Self(1u64 << 8);
    pub const FATIGUED: Self = Self(1u64 << 9);
    pub const EXHAUSTED: Self = Self(1u64 << 10);
    pub const PRONE: Self = Self(1u64 << 11);
    pub const GRAPPLED: Self = Self(1u64 << 12);
    pub const PINNED: Self = Self(1u64 << 13);
    pub const ENTANGLED: Self = Self(1u64 << 14);
    pub const STAGGERED: Self = Self(1u64 << 15);
    pub const STUNNED: Self = Self(1u64 << 16);
    pub const PARALYZED: Self = Self(1u64 << 17);
    pub const DAZED: Self = Self(1u64 << 18);
    pub const DAZZLED: Self = Self(1u64 << 19);
    pub const NAUSEATED: Self = Self(1u64 << 20);
    pub const SICKENED: Self = Self(1u64 << 21);
    pub const BLINDED: Self = Self(1u64 << 22);
    pub const DEAFENED: Self = Self(1u64 << 23);
    pub const HELPLESS: Self = Self(1u64 << 24);
    pub const UNCONSCIOUS: Self = Self(1u64 << 25);
    pub const FLAT_FOOTED: Self = Self(1u64 << 26);
    pub const BLEEDING: Self = Self(1u64 << 27);
    pub const INCORPOREAL: Self = Self(1u64 << 28);
    pub const INVISIBLE: Self = Self(1u64 << 29);
    pub const PETRIFIED: Self = Self(1u64 << 30);
    pub const DYING: Self = Self(1u64 << 31);
    pub const DISABLED: Self = Self(1u64 << 32);

    /// Fear condition family (suppressed by *Remove Fear*).
    pub const FEAR_ALL: Self =
        Self(Self::SHAKEN.0 | Self::FRIGHTENED.0 | Self::PANICKED.0 | Self::COWERING.0);

    /// Emotion / confusion / fear / charm conditions suppressed by *Unbreakable Heart*.
    pub const UNBREAKABLE_HEART_SUPPRESSED: Self =
        Self(Self::FEAR_ALL.0 | Self::CONFUSED.0 | Self::FASCINATED.0 | Self::CHARMED.0);

    /// Negative energy condition suppressed by *Death Ward* without deleting underlying duration.
    pub const DEATH_WARD_SUPPRESSED: Self = Self::NEGATIVE_LEVEL;

    pub const fn bits(self) -> u64 {
        self.0
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn intersection(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }

    pub const fn difference(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    pub const fn intersects(self, other: Self) -> bool {
        (self.0 & other.0) != 0
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

impl BitOr for ConditionBits {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for ConditionBits {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for ConditionBits {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

impl BitAndAssign for ConditionBits {
    fn bitand_assign(&mut self, rhs: Self) {
        self.0 &= rhs.0;
    }
}

/// An underlying applied condition with intact stack count and remaining duration.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ActiveCondition {
    pub id: String,
    pub condition: ConditionBits,
    pub source: String,
    /// Intensity or stack count (e.g., `2` negative levels).
    pub stacks: u32,
    /// Remaining duration in rounds (`None` = indefinite/permanent until cured).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remaining_rounds: Option<u32>,
}

impl ActiveCondition {
    pub fn new(
        id: impl Into<String>,
        condition: ConditionBits,
        source: impl Into<String>,
        stacks: u32,
        remaining_rounds: Option<u32>,
    ) -> Self {
        Self {
            id: id.into(),
            condition,
            source: source.into(),
            stacks,
            remaining_rounds,
        }
    }

    pub const fn is_present(&self) -> bool {
        !matches!(self.remaining_rounds, Some(0))
    }
}

/// An active condition-suppression overlay (e.g., *Unbreakable Heart*, *Remove Fear*, *Death Ward*).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SuppressionEffect {
    pub id: String,
    pub label: String,
    pub suppressed_mask: ConditionBits,
    /// Remaining duration in rounds (`None` = constant/indefinite).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remaining_rounds: Option<u32>,
}

impl SuppressionEffect {
    pub fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        suppressed_mask: ConditionBits,
        remaining_rounds: Option<u32>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            suppressed_mask,
            remaining_rounds,
        }
    }

    pub fn remove_fear(remaining_rounds: Option<u32>) -> Self {
        Self::new(
            "spell:remove_fear",
            "Remove Fear",
            ConditionBits::FEAR_ALL,
            remaining_rounds,
        )
    }

    pub fn unbreakable_heart(remaining_rounds: Option<u32>) -> Self {
        Self::new(
            "spell:unbreakable_heart",
            "Unbreakable Heart",
            ConditionBits::UNBREAKABLE_HEART_SUPPRESSED,
            remaining_rounds,
        )
    }

    pub fn death_ward(remaining_rounds: Option<u32>) -> Self {
        Self::new(
            "spell:death_ward",
            "Death Ward",
            ConditionBits::DEATH_WARD_SUPPRESSED,
            remaining_rounds,
        )
    }

    pub const fn is_active(&self) -> bool {
        !matches!(self.remaining_rounds, Some(0))
    }
}

/// Tracks underlying active conditions alongside non-destructive suppression overlays.
///
/// Suppressing a condition (e.g. *Death Ward* suppressing `NEGATIVE_LEVEL` or
/// *Remove Fear* suppressing `FRIGHTENED`) masks its active penalties without
/// deleting its underlying entry or halting its duration countdown.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct ConditionSuppressionMask {
    pub active_conditions: Vec<ActiveCondition>,
    pub suppressions: Vec<SuppressionEffect>,
}

impl ConditionSuppressionMask {
    pub fn apply_condition(&mut self, condition: ActiveCondition) {
        self.active_conditions.push(condition);
    }

    pub fn add_suppression(&mut self, suppression: SuppressionEffect) {
        self.suppressions.push(suppression);
    }

    /// Union of all underlying conditions currently present (even if suppressed).
    pub fn raw_active_mask(&self) -> ConditionBits {
        let mut mask = ConditionBits::EMPTY;
        for entry in &self.active_conditions {
            if entry.is_present() {
                mask |= entry.condition;
            }
        }
        mask
    }

    /// Union of all currently active suppression masks.
    pub fn suppressed_mask(&self) -> ConditionBits {
        let mut mask = ConditionBits::EMPTY;
        for suppression in &self.suppressions {
            if suppression.is_active() {
                mask |= suppression.suppressed_mask;
            }
        }
        mask
    }

    /// Effective conditions currently impacting the creature: `raw_active & !suppressed`.
    pub fn effective_active_mask(&self) -> ConditionBits {
        self.raw_active_mask().difference(self.suppressed_mask())
    }

    pub fn is_effectively_active(&self, query: ConditionBits) -> bool {
        self.effective_active_mask().intersects(query)
    }

    pub fn is_underlying_present(&self, query: ConditionBits) -> bool {
        self.raw_active_mask().intersects(query)
    }

    /// True if at least one bit of `query` is underlying-present AND every matching bit is suppressed.
    pub fn is_suppressed(&self, query: ConditionBits) -> bool {
        let present = self.raw_active_mask().intersection(query);
        !present.is_empty() && !self.effective_active_mask().intersects(present)
    }

    /// Total stack count of `query` across underlying present conditions (ignoring suppression).
    pub fn underlying_stacks(&self, query: ConditionBits) -> u32 {
        self.active_conditions
            .iter()
            .filter(|c| c.is_present() && c.condition.intersects(query))
            .fold(0u32, |acc, c| acc.saturating_add(c.stacks))
    }

    /// Total stack count of `query` across currently unsuppressed conditions (`0` if suppressed).
    pub fn effective_stacks(&self, query: ConditionBits) -> u32 {
        let suppressed = self.suppressed_mask();
        self.active_conditions
            .iter()
            .filter(|c| {
                c.is_present()
                    && !c
                        .condition
                        .intersection(query)
                        .difference(suppressed)
                        .is_empty()
            })
            .fold(0u32, |acc, c| acc.saturating_add(c.stacks))
    }

    /// Advance elapsed time by `rounds`, decrementing BOTH underlying conditions and suppressions.
    ///
    /// When a suppression expires before an underlying condition, the underlying condition
    /// immediately resumes taking effect with its remaining duration intact.
    pub fn advance_rounds(&mut self, rounds: u32) {
        for condition in &mut self.active_conditions {
            if let Some(rem) = &mut condition.remaining_rounds {
                *rem = rem.saturating_sub(rounds);
            }
        }
        self.active_conditions.retain(ActiveCondition::is_present);

        for suppression in &mut self.suppressions {
            if let Some(rem) = &mut suppression.remaining_rounds {
                *rem = rem.saturating_sub(rounds);
            }
        }
        self.suppressions.retain(SuppressionEffect::is_active);
    }

    /// Combine a base mask with a residual encounter overlay non-destructively.
    pub fn merge_overlay(&self, overlay: &Self) -> Self {
        let mut active_conditions = self.active_conditions.clone();
        active_conditions.extend(overlay.active_conditions.iter().cloned());
        let mut suppressions = self.suppressions.clone();
        suppressions.extend(overlay.suppressions.iter().cloned());
        Self {
            active_conditions,
            suppressions,
        }
    }
}

/// Declarative standing guard / prerequisite predicate evaluated live inside `StatDAG`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum StandingGuard {
    #[default]
    Always,
    All(Vec<StandingGuard>),
    Any(Vec<StandingGuard>),
    Not(Box<StandingGuard>),
    ArmorAtMost {
        max_category: ArmorCategory,
    },
    ShieldAtMost {
        max_kind: ShieldKind,
    },
    LoadAtMost {
        max_load: LoadCategory,
    },
    AbilityAtLeast {
        ability: AbilityKind,
        min_score: i32,
    },
    ChannelAtLeast {
        channel: ChannelId,
        min_value: i32,
    },
    ChannelAtMost {
        channel: ChannelId,
        max_value: i32,
    },
    NodeActive {
        node_id: String,
    },
    HasFlag {
        flag: String,
    },
    NotCondition {
        mask: ConditionBits,
    },
    HasCondition {
        mask: ConditionBits,
    },
}

impl StandingGuard {
    /// Collect every `NodeActive { node_id }` dependency referenced inside this guard.
    pub fn collect_node_dependencies(&self, out: &mut BTreeSet<String>) {
        match self {
            Self::Always
            | Self::ArmorAtMost { .. }
            | Self::ShieldAtMost { .. }
            | Self::LoadAtMost { .. }
            | Self::AbilityAtLeast { .. }
            | Self::ChannelAtLeast { .. }
            | Self::ChannelAtMost { .. }
            | Self::HasFlag { .. }
            | Self::NotCondition { .. }
            | Self::HasCondition { .. } => {}
            Self::NodeActive { node_id } => {
                out.insert(node_id.clone());
            }
            Self::All(items) | Self::Any(items) => {
                for item in items {
                    item.collect_node_dependencies(out);
                }
            }
            Self::Not(inner) => inner.collect_node_dependencies(out),
        }
    }

    /// Collect every `HasFlag { flag }` dependency referenced inside this guard.
    pub fn collect_flag_dependencies(&self, out: &mut BTreeSet<String>) {
        match self {
            Self::Always
            | Self::ArmorAtMost { .. }
            | Self::ShieldAtMost { .. }
            | Self::LoadAtMost { .. }
            | Self::AbilityAtLeast { .. }
            | Self::ChannelAtLeast { .. }
            | Self::ChannelAtMost { .. }
            | Self::NodeActive { .. }
            | Self::NotCondition { .. }
            | Self::HasCondition { .. } => {}
            Self::HasFlag { flag } => {
                out.insert(flag.clone());
            }
            Self::All(items) | Self::Any(items) => {
                for item in items {
                    item.collect_flag_dependencies(out);
                }
            }
            Self::Not(inner) => inner.collect_flag_dependencies(out),
        }
    }

    /// Evaluate this guard against current equipment, abilities, channels, conditions, and active nodes.
    pub fn evaluate(&self, ctx: &GuardEvalContext<'_>, active_nodes: &BTreeSet<String>) -> bool {
        match self {
            Self::Always => true,
            Self::All(items) => items.iter().all(|g| g.evaluate(ctx, active_nodes)),
            Self::Any(items) => items.iter().any(|g| g.evaluate(ctx, active_nodes)),
            Self::Not(inner) => !inner.evaluate(ctx, active_nodes),
            Self::ArmorAtMost { max_category } => ctx.equipment.armor.category <= *max_category,
            Self::ShieldAtMost { max_kind } => ctx.equipment.shield.kind <= *max_kind,
            Self::LoadAtMost { max_load } => ctx.equipment.load.category <= *max_load,
            Self::AbilityAtLeast { ability, min_score } => {
                ctx.abilities.get(*ability).meets_minimum(*min_score)
            }
            Self::ChannelAtLeast { channel, min_value } => {
                ctx.channels.get(channel).copied().unwrap_or(0) >= *min_value
            }
            Self::ChannelAtMost { channel, max_value } => {
                ctx.channels.get(channel).copied().unwrap_or(0) <= *max_value
            }
            Self::NodeActive { node_id } => active_nodes.contains(node_id),
            Self::HasFlag { flag } => ctx.flags.contains(flag),
            Self::NotCondition { mask } => !ctx.effective_conditions.intersects(*mask),
            Self::HasCondition { mask } => ctx.effective_conditions.contains(*mask),
        }
    }
}

/// Read-only evaluation context passed to [`StandingGuard::evaluate`].
pub struct GuardEvalContext<'a> {
    pub equipment: &'a EquipmentSnapshot,
    pub abilities: &'a AbilityBlock,
    pub channels: &'a BTreeMap<ChannelId, i32>,
    pub flags: &'a BTreeSet<String>,
    pub effective_conditions: ConditionBits,
}

/// Reason a feature/feat node is currently suspended.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SuspensionReason {
    /// Conjunctively suspended because an ancestor node in the feature tree is suspended.
    AncestorSuspended { ancestor_id: String },
    /// Node's own standing guard (e.g., armor/shield/load/condition restriction) failed.
    StandingGuardFailed,
    /// Node's live prerequisite (e.g., `STR >= 13` or upstream feat) failed.
    PrerequisiteFailed,
}

/// Live reactive status of a [`GuardNode`] in `StatDAG`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum NodeStatus {
    Active,
    Suspended { reason: SuspensionReason },
}

impl NodeStatus {
    pub const fn is_active(&self) -> bool {
        matches!(self, Self::Active)
    }
}

/// A reactive feature, class ability, or feat node in `StatDAG`.
///
/// Child nodes conjunctively inherit ancestor `StandingGuard`s via `parent_id`.
/// General feats set `ignore_prerequisites: false` so mid-encounter stat changes
/// reactively suspend and re-awaken prerequisite chains (`Power Attack -> Cleave`).
/// Bonus feats granted by class features (e.g. Ranger Combat Style) set
/// `ignore_prerequisites: true` while still inheriting their ancestor's `StandingGuard`!
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct GuardNode {
    pub id: String,
    pub label: String,
    /// Optional ancestor node whose `StandingGuard` is conjunctively inherited.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<String>,
    /// Environmental/equipment/condition guard (e.g. `ArmorAtMost { Light }`).
    #[serde(default)]
    pub standing_guard: StandingGuard,
    /// Live prerequisite predicate (e.g. `AbilityAtLeast { Str, 13 }`, `NodeActive { "feat.power_attack" }`).
    #[serde(default)]
    pub prereq: StandingGuard,
    /// If `true`, `prereq` is bypassed (e.g. Ranger Combat Style bonus feat) while
    /// ancestor & own `standing_guard` remain strictly enforced.
    #[serde(default)]
    pub ignore_prerequisites: bool,
    /// Modifiers emitted to StatDAG channels whenever this node is [`NodeStatus::Active`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub granted_modifiers: Vec<(ChannelId, ChannelModifier)>,
    /// Bonus-type amplifiers emitted whenever this node is [`NodeStatus::Active`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub granted_amplifiers: Vec<AmplifyBonusType>,
    /// Flags enabled whenever this node is [`NodeStatus::Active`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub granted_flags: Vec<String>,
}

impl GuardNode {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            parent_id: None,
            standing_guard: StandingGuard::Always,
            prereq: StandingGuard::Always,
            ignore_prerequisites: false,
            granted_modifiers: Vec::new(),
            granted_amplifiers: Vec::new(),
            granted_flags: Vec::new(),
        }
    }

    pub fn with_parent(mut self, parent_id: impl Into<String>) -> Self {
        self.parent_id = Some(parent_id.into());
        self
    }

    pub fn with_standing_guard(mut self, guard: StandingGuard) -> Self {
        self.standing_guard = guard;
        self
    }

    pub fn with_prereq(mut self, prereq: StandingGuard) -> Self {
        self.prereq = prereq;
        self
    }

    pub fn ignoring_prerequisites(mut self) -> Self {
        self.ignore_prerequisites = true;
        self
    }

    pub fn with_modifier(mut self, channel: ChannelId, modifier: ChannelModifier) -> Self {
        self.granted_modifiers.push((channel, modifier));
        self
    }

    pub fn with_amplifier(mut self, amplifier: AmplifyBonusType) -> Self {
        self.granted_amplifiers.push(amplifier);
        self
    }

    pub fn with_flag(mut self, flag: impl Into<String>) -> Self {
        self.granted_flags.push(flag.into());
        self
    }
}

/// Error returned when the feature/guard dependency graph contains a directed cycle.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum GuardGraphError {
    #[error("cyclic guard/prerequisite dependency involving nodes: {cycle_members:?}")]
    CyclicGuardGraph { cycle_members: Vec<String> },
}

/// Result of evaluating all [`GuardNode`]s in topological order.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GuardEvaluation {
    pub statuses: BTreeMap<String, NodeStatus>,
    pub active_nodes: BTreeSet<String>,
    pub active_flags: BTreeSet<String>,
    pub emitted_modifiers: Vec<(ChannelId, ChannelModifier)>,
    pub emitted_amplifiers: Vec<AmplifyBonusType>,
}

/// Deterministically evaluate all [`GuardNode`]s in topological order (`parent` &
/// `NodeActive` dependencies evaluated strictly before dependents).
pub fn evaluate_guard_nodes(
    nodes: &[GuardNode],
    base_ctx: &GuardEvalContext<'_>,
) -> Result<GuardEvaluation, GuardGraphError> {
    // Deduplicate deterministically by node ID (later node overrides earlier with same ID).
    let mut by_id: BTreeMap<String, &GuardNode> = BTreeMap::new();
    for node in nodes {
        by_id.insert(node.id.clone(), node);
    }

    let ordered_ids: Vec<String> = by_id.keys().cloned().collect();
    let index_by_id: BTreeMap<&str, usize> = ordered_ids
        .iter()
        .enumerate()
        .map(|(idx, id)| (id.as_str(), idx))
        .collect();

    let mut flag_providers: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (idx, id) in ordered_ids.iter().enumerate() {
        if let Some(node) = by_id.get(id) {
            for flag in &node.granted_flags {
                flag_providers.entry(flag.as_str()).or_default().push(idx);
            }
        }
    }

    let mut adjacency = vec![Vec::new(); ordered_ids.len()];
    for (idx, id) in ordered_ids.iter().enumerate() {
        let Some(node) = by_id.get(id) else {
            continue;
        };
        let mut deps = BTreeSet::new();
        if let Some(parent) = &node.parent_id {
            deps.insert(parent.clone());
        }
        node.standing_guard.collect_node_dependencies(&mut deps);
        if !node.ignore_prerequisites {
            node.prereq.collect_node_dependencies(&mut deps);
        }
        for dep in deps {
            if let Some(&dep_idx) = index_by_id.get(dep.as_str()) {
                adjacency[dep_idx].push(idx);
            }
        }
        let mut flag_deps = BTreeSet::new();
        node.standing_guard
            .collect_flag_dependencies(&mut flag_deps);
        if !node.ignore_prerequisites {
            node.prereq.collect_flag_dependencies(&mut flag_deps);
        }
        for flag in flag_deps {
            if let Some(providers) = flag_providers.get(flag.as_str()) {
                for &prov_idx in providers {
                    if prov_idx != idx {
                        adjacency[prov_idx].push(idx);
                    }
                }
            }
        }
    }

    let Some(topo_order) = topological_sort(&adjacency) else {
        let sccs = strongly_connected_components(&adjacency);
        let mut cycle_members = Vec::new();
        for comp in sccs {
            let is_cycle =
                comp.len() > 1 || (comp.len() == 1 && adjacency[comp[0]].contains(&comp[0]));
            if is_cycle {
                for idx in comp {
                    cycle_members.push(ordered_ids[idx].clone());
                }
            }
        }
        return Err(GuardGraphError::CyclicGuardGraph { cycle_members });
    };

    let mut statuses: BTreeMap<String, NodeStatus> = BTreeMap::new();
    let mut active_nodes = BTreeSet::new();
    let mut active_flags = base_ctx.flags.clone();
    let mut emitted_modifiers = Vec::new();
    let mut emitted_amplifiers = Vec::new();

    for idx in topo_order {
        let id = &ordered_ids[idx];
        let Some(node) = by_id.get(id) else {
            continue;
        };

        let status = evaluate_single_node(node, base_ctx, &statuses, &active_nodes, &active_flags);

        if status.is_active() {
            active_nodes.insert(node.id.clone());
            for flag in &node.granted_flags {
                active_flags.insert(flag.clone());
            }
            emitted_modifiers.extend(node.granted_modifiers.iter().cloned());
            emitted_amplifiers.extend(node.granted_amplifiers.iter().cloned());
        }
        statuses.insert(node.id.clone(), status);
    }

    Ok(GuardEvaluation {
        statuses,
        active_nodes,
        active_flags,
        emitted_modifiers,
        emitted_amplifiers,
    })
}

fn evaluate_single_node(
    node: &GuardNode,
    base_ctx: &GuardEvalContext<'_>,
    statuses: &BTreeMap<String, NodeStatus>,
    active_nodes: &BTreeSet<String>,
    active_flags: &BTreeSet<String>,
) -> NodeStatus {
    // 1. Transitive ancestor StandingGuard inheritance (conjunctive).
    if let Some(parent_id) = &node.parent_id {
        match statuses.get(parent_id) {
            Some(NodeStatus::Active) => {}
            Some(NodeStatus::Suspended {
                reason: SuspensionReason::AncestorSuspended { ancestor_id },
            }) => {
                return NodeStatus::Suspended {
                    reason: SuspensionReason::AncestorSuspended {
                        ancestor_id: ancestor_id.clone(),
                    },
                };
            }
            Some(NodeStatus::Suspended { .. }) | None => {
                return NodeStatus::Suspended {
                    reason: SuspensionReason::AncestorSuspended {
                        ancestor_id: parent_id.clone(),
                    },
                };
            }
        }
    }

    let live_ctx = GuardEvalContext {
        equipment: base_ctx.equipment,
        abilities: base_ctx.abilities,
        channels: base_ctx.channels,
        flags: active_flags,
        effective_conditions: base_ctx.effective_conditions,
    };

    // 2. Node's own standing guard.
    if !node.standing_guard.evaluate(&live_ctx, active_nodes) {
        return NodeStatus::Suspended {
            reason: SuspensionReason::StandingGuardFailed,
        };
    }

    // 3. Live prerequisite evaluation (unless bypassed by bonus feat grant).
    if !node.ignore_prerequisites && !node.prereq.evaluate(&live_ctx, active_nodes) {
        return NodeStatus::Suspended {
            reason: SuspensionReason::PrerequisiteFailed,
        };
    }

    NodeStatus::Active
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stat_dag::equipment::{ArmorBranchSpec, EquipmentTopology};

    #[test]
    fn condition_suppression_mask_preserves_underlying_duration_across_death_ward_and_remove_fear()
    {
        let mut mask = ConditionSuppressionMask::default();
        // Permanent/24h negative levels (2 stacks, 100 rounds) + Frightened (3 rounds)
        mask.apply_condition(ActiveCondition::new(
            "drain:enervation",
            ConditionBits::NEGATIVE_LEVEL,
            "Enervation",
            2,
            Some(100),
        ));
        mask.apply_condition(ActiveCondition::new(
            "fear:cause_fear",
            ConditionBits::FRIGHTENED,
            "Cause Fear",
            1,
            Some(3),
        ));

        // Before suppressions: both active
        assert!(mask.is_effectively_active(ConditionBits::NEGATIVE_LEVEL));
        assert_eq!(mask.effective_stacks(ConditionBits::NEGATIVE_LEVEL), 2);
        assert!(mask.is_effectively_active(ConditionBits::FRIGHTENED));

        // Cast Death Ward (7 rounds) and Remove Fear (10 rounds)
        mask.add_suppression(SuppressionEffect::death_ward(Some(7)));
        mask.add_suppression(SuppressionEffect::remove_fear(Some(10)));

        // Both are suppressed, yet BOTH remain underlying-present with intact stacks!
        assert!(mask.is_suppressed(ConditionBits::NEGATIVE_LEVEL));
        assert!(!mask.is_effectively_active(ConditionBits::NEGATIVE_LEVEL));
        assert_eq!(mask.effective_stacks(ConditionBits::NEGATIVE_LEVEL), 0);
        assert_eq!(mask.underlying_stacks(ConditionBits::NEGATIVE_LEVEL), 2);
        assert!(mask.is_suppressed(ConditionBits::FRIGHTENED));
        assert!(!mask.is_effectively_active(ConditionBits::FRIGHTENED));

        // Advance 4 rounds: Frightened (3 rounds) expired while suppressed; Death Ward (3 rem) still holds
        mask.advance_rounds(4);
        assert!(!mask.is_underlying_present(ConditionBits::FRIGHTENED));
        assert!(mask.is_suppressed(ConditionBits::NEGATIVE_LEVEL));
        assert_eq!(mask.underlying_stacks(ConditionBits::NEGATIVE_LEVEL), 2);

        // Advance 3 more rounds (total 7): Death Ward expires -> negative levels IMMEDIATELY return!
        mask.advance_rounds(3);
        assert!(mask.is_effectively_active(ConditionBits::NEGATIVE_LEVEL));
        assert_eq!(mask.effective_stacks(ConditionBits::NEGATIVE_LEVEL), 2);
        assert!(!mask.is_suppressed(ConditionBits::NEGATIVE_LEVEL));
        assert_eq!(mask.active_conditions[0].remaining_rounds, Some(93));
    }

    #[test]
    fn transitive_heavy_armor_guard_suspends_ranger_combat_style_and_bonus_feats() {
        let nodes = vec![
            GuardNode::new("ranger.combat_style", "Ranger Combat Style").with_standing_guard(
                StandingGuard::ArmorAtMost {
                    max_category: ArmorCategory::Light,
                },
            ),
            GuardNode::new("feat.rapid_shot", "Rapid Shot (Bonus)")
                .with_parent("ranger.combat_style")
                .with_prereq(StandingGuard::AbilityAtLeast {
                    ability: AbilityKind::Dex,
                    min_score: 13,
                })
                .ignoring_prerequisites(),
            GuardNode::new("feat.manyshot", "Manyshot (Bonus)")
                .with_parent("feat.rapid_shot")
                .ignoring_prerequisites(),
        ];

        // Even with DEX 10 (< 13), bonus feats work in Light Armor because prereqs are bypassed
        let abilities = AbilityBlock::from_scores(14, 10, 12, 10, 12, 10);
        let light_equip = EquipmentTopology {
            armor: ArmorBranchSpec {
                category: ArmorCategory::Light,
                ..ArmorBranchSpec::default()
            },
            ..EquipmentTopology::default()
        }
        .evaluate();
        let channels = BTreeMap::new();
        let flags = BTreeSet::new();
        let ctx_light = GuardEvalContext {
            equipment: &light_equip,
            abilities: &abilities,
            channels: &channels,
            flags: &flags,
            effective_conditions: ConditionBits::EMPTY,
        };
        let eval_light = match evaluate_guard_nodes(&nodes, &ctx_light) {
            Ok(v) => v,
            Err(err) => panic!("unexpected guard cycle: {err}"),
        };
        assert!(eval_light.active_nodes.contains("ranger.combat_style"));
        assert!(eval_light.active_nodes.contains("feat.rapid_shot"));
        assert!(eval_light.active_nodes.contains("feat.manyshot"));

        // Switching to Heavy Armor suspends ranger.combat_style AND transitively both child feats!
        let heavy_equip = EquipmentTopology {
            armor: ArmorBranchSpec {
                category: ArmorCategory::Heavy,
                ..ArmorBranchSpec::default()
            },
            ..EquipmentTopology::default()
        }
        .evaluate();
        let ctx_heavy = GuardEvalContext {
            equipment: &heavy_equip,
            abilities: &abilities,
            channels: &channels,
            flags: &flags,
            effective_conditions: ConditionBits::EMPTY,
        };
        let eval_heavy = match evaluate_guard_nodes(&nodes, &ctx_heavy) {
            Ok(v) => v,
            Err(err) => panic!("unexpected guard cycle: {err}"),
        };
        assert!(!eval_heavy.active_nodes.contains("ranger.combat_style"));
        assert!(!eval_heavy.active_nodes.contains("feat.rapid_shot"));
        assert!(!eval_heavy.active_nodes.contains("feat.manyshot"));
        assert_eq!(
            eval_heavy.statuses.get("feat.manyshot"),
            Some(&NodeStatus::Suspended {
                reason: SuspensionReason::AncestorSuspended {
                    ancestor_id: "ranger.combat_style".to_string(),
                }
            })
        );
    }
}
