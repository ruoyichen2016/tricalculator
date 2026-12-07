//! `SlotTree`, `SlotNode`, `SlotPayload`, `ChassisSpec`, `DecisionSlotSpec`,
//! `MagicTrackSpec`, `ScalingTrackGrant`, and `StandingGuard` definitions.

use crate::abstract_values::{BabGrade, ContainerKind, SaveGrade};
use crate::coords::{ChannelId, ScalingTrackId, SlotPath};
use crate::facet_mask::FacetMask;
use crate::rational::Rational;
use crate::slot_algebra::patch::{SlotConflict, SlotConflictError, SlotConflictReason};
use crate::slot_algebra::path::{
    ancestor_paths, is_strict_ancestor, parent_path, path_depth, slot_partition,
    validate_slot_path, SlotPartition, CHASSIS_BAB_GRADE, CHASSIS_CLASS_SKILLS,
    CHASSIS_CONTAINER_KIND, CHASSIS_HIT_DIE, CHASSIS_SAVE_GRADES, CHASSIS_SKILL_POINTS,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Saving throw progression grades (`Fort`, `Reflex`, `Will`) stored under `chassis.save_grades`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct SaveGrades {
    pub fort: SaveGrade,
    pub reflex: SaveGrade,
    pub will: SaveGrade,
}

impl SaveGrades {
    pub const fn new(fort: SaveGrade, reflex: SaveGrade, will: SaveGrade) -> Self {
        Self { fort, reflex, will }
    }
}

/// Complete per-frame class chassis specification partitioned under `chassis.*`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ChassisSpec {
    pub container_kind: ContainerKind,
    pub hit_die: u32,
    pub bab_grade: BabGrade,
    pub save_grades: SaveGrades,
    pub skill_points: u32,
    pub class_skills: FacetMask,
}

impl ChassisSpec {
    pub const fn new(
        container_kind: ContainerKind,
        hit_die: u32,
        bab_grade: BabGrade,
        save_grades: SaveGrades,
        skill_points: u32,
        class_skills: FacetMask,
    ) -> Self {
        Self {
            container_kind,
            hit_die,
            bab_grade,
            save_grades,
            skill_points,
            class_skills,
        }
    }
}

/// Typed payload value stored on a `chassis.*` node inside a [`SlotTree`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "chassis_field", content = "value", rename_all = "snake_case")]
pub enum ChassisValue {
    ContainerKind(ContainerKind),
    HitDie(u32),
    BabGrade(BabGrade),
    SaveGrades(SaveGrades),
    SkillPoints(u32),
    ClassSkills(FacetMask),
}

impl ChassisValue {
    pub const fn variant_name(&self) -> &'static str {
        match self {
            Self::ContainerKind(_) => "container_kind",
            Self::HitDie(_) => "hit_die",
            Self::BabGrade(_) => "bab_grade",
            Self::SaveGrades(_) => "save_grades",
            Self::SkillPoints(_) => "skill_points",
            Self::ClassSkills(_) => "class_skills",
        }
    }
}

/// Canonical, deterministic attribute value stored on `Container` and `FeatureGrant` nodes.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum AttrValue {
    Text(String),
    Int(i64),
    Bool(bool),
    Rational(Rational),
    FacetMask(FacetMask),
    Tags(BTreeSet<String>),
}

impl AttrValue {
    pub fn text(value: impl Into<String>) -> Self {
        Self::Text(value.into())
    }
}

/// Standing condition guard attached to a [`SlotNode`] and transitively inherited
/// by all descendant nodes (e.g. Heavy Armor suspending Ranger `combat_style` and
/// every child bonus feat underneath it).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "guard", content = "value", rename_all = "snake_case")]
pub enum StandingGuard {
    /// Active only when worn armor weight is at most `max_category` (e.g. `"none"`, `"light"`, `"medium"`).
    MaxArmorCategory { max_category: String },
    /// Active only when not wielding a shield.
    NoShield,
    /// Active only when carrying load is at most `max_load` (e.g. `"light"`, `"medium"`).
    MaxEncumbrance { max_load: String },
    /// Active only when creature alignment belongs to `allowed`.
    AlignmentIn { allowed: BTreeSet<String> },
    /// Active only when the named ability score is at least `min_score`.
    AbilityAtLeast { ability: String, min_score: i32 },
    /// Active only when the named feature/feat identifier is currently active.
    RequiresFeature { feature_id: String },
    /// Active only when the StatDAG `channel` evaluates to at least `min_value`.
    ChannelAtLeast { channel: ChannelId, min_value: i32 },
    /// Active only when the creature does not suffer from `condition`.
    LacksCondition { condition: String },
    /// Active only when a named runtime flag/stance is active.
    ActiveFlag { flag: String },
    /// Logical negation of an inner guard.
    Not(Box<StandingGuard>),
    /// Logical conjunction of guards.
    All(Vec<StandingGuard>),
    /// Logical disjunction of guards.
    Any(Vec<StandingGuard>),
}

/// How frequently a bound [`DecisionSlotSpec`] may be rebound.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum RebindCadence {
    /// Permanent character-build decision (e.g. Bloodline, Domain, Ki Power, Bonus Feat).
    #[default]
    BuildPermanent,
    /// Rebound each day after rest (e.g. Shaman *Wandering Spirit* / *Wandering Hex*).
    DailyRest,
    /// Dynamically leased during an encounter via monotonic `LeaseId` (e.g. *Martial Flexibility*).
    EncounterTimed,
}

/// Magic power source / tradition classification for [`MagicTrackSpec`].
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum MagicPowerSource {
    #[default]
    Arcane,
    Divine,
    Psychic,
    Psionic,
    Alchemical,
}

/// Declarative query determining the legal option domain of a [`DecisionSlotSpec`].
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "query", content = "value", rename_all = "snake_case")]
pub enum DomainQuery {
    /// Static explicit set of option identifiers.
    ExplicitSet { options: BTreeSet<String> },
    /// Entities matching a category plus required/excluded tags (e.g. Combat Feats).
    EntityTagQuery {
        category: String,
        #[serde(default)]
        required_tags: BTreeSet<String>,
        #[serde(default)]
        excluded_tags: BTreeSet<String>,
    },
    /// Dynamically queries the character's currently active `SlotPayload::MagicTrack` nodes.
    ActiveMagicTracks {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        power_filter: Option<MagicPowerSource>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        min_spell_level: Option<u32>,
    },
    /// Dynamically queries a named class feature selection pool (e.g. `"ki_powers"`, `"rogue_talents"`).
    FeaturePool {
        pool_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        min_level: Option<u32>,
    },
    /// Dynamically queries active classes eligible for *Aligned Class* or favored class selection.
    ActiveClasses {
        #[serde(default)]
        exclude_class_ids: BTreeSet<String>,
    },
    /// Conjunction of sub-queries.
    Intersection(Vec<DomainQuery>),
    /// Disjunction of sub-queries.
    Union(Vec<DomainQuery>),
}

/// Decision slot payload (`SlotPayload::DecisionSlot`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DecisionSlotSpec {
    /// Rebinding cadence (`BuildPermanent`, `DailyRest`, `EncounterTimed`).
    pub rebind: RebindCadence,
    /// Declarative domain query for legal option choices.
    pub domain_query: DomainQuery,
    /// Other slot paths whose selected value must remain distinct from this slot's binding.
    #[serde(default)]
    pub distinct_from: BTreeSet<SlotPath>,
    /// When `true`, leaving this slot unbound is a legal no-op rather than a build error.
    #[serde(default)]
    pub allow_unbound_noop: bool,
    /// When `true`, the first binding chosen in a day locks subsequent bindings for the rest
    /// of that day (e.g. *Paragon Surge*).
    #[serde(default)]
    pub daily_choice_lock: bool,
    /// Optional concurrency group identifier for `EncounterTimed` leases (e.g. `"martial_flexibility"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub concurrency_group: Option<String>,
}

/// Native spell preparation / casting model on a [`MagicTrackSpec`].
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
#[serde(tag = "model", rename_all = "snake_case")]
pub enum PrepModel {
    /// Traditional Vancian slot preparation (Wizard, Cleric, Druid, Magus, Ranger).
    #[default]
    SlotPrepared,
    /// Spontaneous casting from a spells-known repertoire (Sorcerer, Bard, Oracle, Eldritch Scion).
    SpontaneousKnown,
    /// Arcanist-style hybrid: prepare distinct spells per level, cast from shared daily slots.
    ArcanistHybrid {
        prep_distinct_slots: BTreeMap<u32, u32>,
        cast_slots: BTreeMap<u32, u32>,
    },
    /// Point- or focus-pool casting (Psion power points, etc.).
    PointOrFocusPool { pool_id: String },
}

/// Slot pool restriction category controlling spontaneous conversion eligibility.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum SlotPoolKind {
    /// General class spell slots eligible for spontaneous conversion.
    #[default]
    Standard,
    /// Restricted bonus slots (Domain / Specialist School) blocked from spontaneous conversion.
    Restricted,
}

/// Declarative spontaneous spell conversion rule attached to a [`MagicTrackSpec`].
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SpontaneousConversionRule {
    pub id: String,
    pub target_family: String,
    pub allowed_pool: SlotPoolKind,
}

/// First-class spellcasting track node (`SlotPayload::MagicTrack`).
///
/// Modeling spellcasting directly as a `SlotNode` lets archetypes natively:
/// - `Add` casting (*Eldritch Scoundrel*),
/// - `Remove` casting (*Skirmisher*), or
/// - `Alter` casting in place (*Eldritch Scion*: `SlotPrepared` + `INT` -> `SpontaneousKnown` + `CHA`)
///
/// with zero `ReplaceSpellbook` glue.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MagicTrackSpec {
    pub track_key: String,
    pub power_source: MagicPowerSource,
    pub prep_model: PrepModel,
    pub casting_ability: String,
    pub spell_list_id: String,
    pub max_spell_level: u32,
    pub table_level_track: ScalingTrackId,
    pub caster_level_track: ScalingTrackId,
    #[serde(default)]
    pub spontaneous_conversions: BTreeSet<SpontaneousConversionRule>,
    #[serde(default)]
    pub armored_casting_tags: BTreeSet<String>,
}

impl MagicTrackSpec {
    /// Construct a `MagicTrackSpec` with canonical split `.table_level` and `.caster_level` tracks.
    pub fn new(
        track_key: impl Into<String>,
        power_source: MagicPowerSource,
        prep_model: PrepModel,
        casting_ability: impl Into<String>,
        spell_list_id: impl Into<String>,
        max_spell_level: u32,
    ) -> Self {
        let key = track_key.into();
        let table_level_track = ScalingTrackId::magic_table_level(&key);
        let caster_level_track = ScalingTrackId::magic_caster_level(&key);
        Self {
            track_key: key,
            power_source,
            prep_model,
            casting_ability: casting_ability.into(),
            spell_list_id: spell_list_id.into(),
            max_spell_level,
            table_level_track,
            caster_level_track,
            spontaneous_conversions: BTreeSet::new(),
            armored_casting_tags: BTreeSet::new(),
        }
    }
}

/// Grants progression along a semantic [`ScalingTrackId`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ScalingTrackGrant {
    pub track_id: ScalingTrackId,
    pub rate: Rational,
    pub startup: Rational,
}

impl ScalingTrackGrant {
    pub const fn new(track_id: ScalingTrackId, rate: Rational, startup: Rational) -> Self {
        Self {
            track_id,
            rate,
            startup,
        }
    }
}

/// Concrete named class feature grant (`SlotPayload::FeatureGrant`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FeatureGrant {
    pub feature_id: String,
    pub display_name: String,
    #[serde(default)]
    pub attrs: BTreeMap<String, AttrValue>,
}

impl FeatureGrant {
    pub fn new(feature_id: impl Into<String>, display_name: impl Into<String>) -> Self {
        Self {
            feature_id: feature_id.into(),
            display_name: display_name.into(),
            attrs: BTreeMap::new(),
        }
    }
}

/// Payload carried by a [`SlotNode`] inside a [`SlotTree`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum SlotPayload {
    Chassis(ChassisValue),
    FeatureGrant(FeatureGrant),
    DecisionSlot(DecisionSlotSpec),
    MagicTrack(MagicTrackSpec),
    ScalingTrackGrant(ScalingTrackGrant),
    Container {
        #[serde(default)]
        attrs: BTreeMap<String, AttrValue>,
    },
}

impl SlotPayload {
    pub const fn kind_name(&self) -> &'static str {
        match self {
            Self::Chassis(_) => "chassis",
            Self::FeatureGrant(_) => "feature_grant",
            Self::DecisionSlot(_) => "decision_slot",
            Self::MagicTrack(_) => "magic_track",
            Self::ScalingTrackGrant(_) => "scaling_track_grant",
            Self::Container { .. } => "container",
        }
    }
}

/// Single node inside a [`SlotTree`], addressed by its canonical [`SlotPath`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SlotNode {
    pub path: SlotPath,
    pub unlock_level: u32,
    pub payload: SlotPayload,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ui_series_group: Option<String>,
    #[serde(default)]
    pub standing_guards: BTreeSet<StandingGuard>,
}

impl SlotNode {
    pub fn new(path: impl Into<SlotPath>, unlock_level: u32, payload: SlotPayload) -> Self {
        Self {
            path: path.into(),
            unlock_level,
            payload,
            ui_series_group: None,
            standing_guards: BTreeSet::new(),
        }
    }

    pub fn with_ui_series_group(mut self, group: impl Into<String>) -> Self {
        self.ui_series_group = Some(group.into());
        self
    }

    pub fn with_standing_guard(mut self, guard: StandingGuard) -> Self {
        self.standing_guards.insert(guard);
        self
    }
}

/// Algebraic class progression tree strictly partitioned into `chassis.*` and `features.*`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SlotTree {
    pub class_id: String,
    #[serde(default)]
    pub applied_patches: BTreeSet<String>,
    pub nodes: BTreeMap<SlotPath, SlotNode>,
}

impl SlotTree {
    /// Construct a new class `SlotTree` populated with canonical `chassis.*` nodes.
    pub fn new(class_id: impl Into<String>, chassis: ChassisSpec) -> Self {
        let mut nodes = BTreeMap::new();
        let chassis_entries = [
            (
                CHASSIS_CONTAINER_KIND,
                ChassisValue::ContainerKind(chassis.container_kind),
            ),
            (CHASSIS_HIT_DIE, ChassisValue::HitDie(chassis.hit_die)),
            (CHASSIS_BAB_GRADE, ChassisValue::BabGrade(chassis.bab_grade)),
            (
                CHASSIS_SAVE_GRADES,
                ChassisValue::SaveGrades(chassis.save_grades),
            ),
            (
                CHASSIS_SKILL_POINTS,
                ChassisValue::SkillPoints(chassis.skill_points),
            ),
            (
                CHASSIS_CLASS_SKILLS,
                ChassisValue::ClassSkills(chassis.class_skills),
            ),
        ];

        for (path_str, value) in chassis_entries {
            let path = SlotPath::new(path_str);
            let node = SlotNode::new(path.clone(), 1, SlotPayload::Chassis(value));
            nodes.insert(path, node);
        }

        Self {
            class_id: class_id.into(),
            applied_patches: BTreeSet::new(),
            nodes,
        }
    }

    /// Construct an empty racial `SlotTree` ready for `traits.*` nodes.
    pub fn new_racial(race_id: impl Into<String>) -> Self {
        Self {
            class_id: race_id.into(),
            applied_patches: BTreeSet::new(),
            nodes: BTreeMap::new(),
        }
    }

    /// Insert a validated [`SlotNode`] into the tree, enforcing partition and parent connectivity.
    pub fn insert_node(&mut self, node: SlotNode) -> Result<(), SlotConflictError> {
        let partition = match validate_slot_path(&node.path) {
            Ok(p) => p,
            Err(err) => {
                return Err(SlotConflictError::single(
                    node.path,
                    SlotConflictReason::InvalidPath {
                        detail: err.to_string(),
                    },
                    BTreeSet::new(),
                ));
            }
        };

        if partition == SlotPartition::Chassis && !matches!(node.payload, SlotPayload::Chassis(_)) {
            return Err(SlotConflictError::single(
                node.path,
                SlotConflictReason::PayloadKindMismatch {
                    expected: "chassis".to_string(),
                    actual: node.payload.kind_name().to_string(),
                },
                BTreeSet::new(),
            ));
        }
        if matches!(partition, SlotPartition::Features | SlotPartition::Traits)
            && matches!(node.payload, SlotPayload::Chassis(_))
        {
            let expected = if partition == SlotPartition::Traits {
                "trait payload"
            } else {
                "feature payload"
            };
            return Err(SlotConflictError::single(
                node.path,
                SlotConflictReason::PayloadKindMismatch {
                    expected: expected.to_string(),
                    actual: "chassis".to_string(),
                },
                BTreeSet::new(),
            ));
        }

        if self.nodes.contains_key(&node.path) {
            return Err(SlotConflictError::single(
                node.path,
                SlotConflictReason::AlreadyExists,
                BTreeSet::new(),
            ));
        }

        if let Some(parent) = parent_path(&node.path) {
            if !self.nodes.contains_key(&parent) {
                return Err(SlotConflictError::single(
                    node.path,
                    SlotConflictReason::MissingParent { parent },
                    BTreeSet::new(),
                ));
            }
        }

        self.nodes.insert(node.path.clone(), node);
        Ok(())
    }

    /// Look up a node by exact [`SlotPath`].
    pub fn get(&self, path: &SlotPath) -> Option<&SlotNode> {
        self.nodes.get(path)
    }

    /// Iterate over all nodes belonging to the requested [`SlotPartition`].
    pub fn partition_nodes(
        &self,
        partition: SlotPartition,
    ) -> impl Iterator<Item = (&SlotPath, &SlotNode)> {
        self.nodes
            .iter()
            .filter(move |(path, _)| slot_partition(path) == Some(partition))
    }

    /// Iterate over all `chassis.*` nodes.
    pub fn chassis_nodes(&self) -> impl Iterator<Item = (&SlotPath, &SlotNode)> {
        self.partition_nodes(SlotPartition::Chassis)
    }

    /// Iterate over all `features.*` nodes.
    pub fn feature_nodes(&self) -> impl Iterator<Item = (&SlotPath, &SlotNode)> {
        self.partition_nodes(SlotPartition::Features)
    }

    /// Iterate over all `traits.*` nodes.
    pub fn trait_nodes(&self) -> impl Iterator<Item = (&SlotPath, &SlotNode)> {
        self.partition_nodes(SlotPartition::Traits)
    }

    /// Direct children (depth = parent depth + 1) of `path`.
    pub fn children_of<'a>(
        &'a self,
        path: &'a SlotPath,
    ) -> impl Iterator<Item = (&'a SlotPath, &'a SlotNode)> {
        let target_depth = path_depth(path) + 1;
        self.nodes.iter().filter(move |(candidate, _)| {
            is_strict_ancestor(path, candidate) && path_depth(candidate) == target_depth
        })
    }

    /// All strict descendants of `path`.
    pub fn descendants_of<'a>(
        &'a self,
        path: &'a SlotPath,
    ) -> impl Iterator<Item = (&'a SlotPath, &'a SlotNode)> {
        self.nodes
            .iter()
            .filter(move |(candidate, _)| is_strict_ancestor(path, candidate))
    }

    /// All strict ancestor nodes present in the tree from shallowest to immediate parent.
    pub fn ancestors_of(&self, path: &SlotPath) -> Vec<&SlotNode> {
        ancestor_paths(path)
            .iter()
            .filter_map(|anc| self.nodes.get(anc))
            .collect()
    }

    /// Collect all standing guards for `path`, conjunctively inheriting ancestor guards.
    pub fn effective_standing_guards(&self, path: &SlotPath) -> BTreeSet<StandingGuard> {
        let mut guards = BTreeSet::new();
        for anc in self.ancestors_of(path) {
            for guard in &anc.standing_guards {
                guards.insert(guard.clone());
            }
        }
        if let Some(node) = self.nodes.get(path) {
            for guard in &node.standing_guards {
                guards.insert(guard.clone());
            }
        }
        guards
    }

    /// Extract the typed per-frame [`ChassisSpec`] from `chassis.*`.
    pub fn extract_chassis(&self) -> Result<ChassisSpec, SlotConflictError> {
        let container_kind = match self.chassis_value(CHASSIS_CONTAINER_KIND)? {
            ChassisValue::ContainerKind(v) => *v,
            other => {
                return Err(chassis_type_mismatch(
                    CHASSIS_CONTAINER_KIND,
                    "container_kind",
                    other.variant_name(),
                ));
            }
        };
        let hit_die = match self.chassis_value(CHASSIS_HIT_DIE)? {
            ChassisValue::HitDie(v) => *v,
            other => {
                return Err(chassis_type_mismatch(
                    CHASSIS_HIT_DIE,
                    "hit_die",
                    other.variant_name(),
                ));
            }
        };
        let bab_grade = match self.chassis_value(CHASSIS_BAB_GRADE)? {
            ChassisValue::BabGrade(v) => *v,
            other => {
                return Err(chassis_type_mismatch(
                    CHASSIS_BAB_GRADE,
                    "bab_grade",
                    other.variant_name(),
                ));
            }
        };
        let save_grades = match self.chassis_value(CHASSIS_SAVE_GRADES)? {
            ChassisValue::SaveGrades(v) => *v,
            other => {
                return Err(chassis_type_mismatch(
                    CHASSIS_SAVE_GRADES,
                    "save_grades",
                    other.variant_name(),
                ));
            }
        };
        let skill_points = match self.chassis_value(CHASSIS_SKILL_POINTS)? {
            ChassisValue::SkillPoints(v) => *v,
            other => {
                return Err(chassis_type_mismatch(
                    CHASSIS_SKILL_POINTS,
                    "skill_points",
                    other.variant_name(),
                ));
            }
        };
        let class_skills = match self.chassis_value(CHASSIS_CLASS_SKILLS)? {
            ChassisValue::ClassSkills(v) => *v,
            other => {
                return Err(chassis_type_mismatch(
                    CHASSIS_CLASS_SKILLS,
                    "class_skills",
                    other.variant_name(),
                ));
            }
        };

        Ok(ChassisSpec {
            container_kind,
            hit_die,
            bab_grade,
            save_grades,
            skill_points,
            class_skills,
        })
    }

    fn chassis_value(&self, path_str: &str) -> Result<&ChassisValue, SlotConflictError> {
        let path = SlotPath::new(path_str);
        match self.nodes.get(&path) {
            Some(node) => match &node.payload {
                SlotPayload::Chassis(val) => Ok(val),
                other => Err(SlotConflictError::single(
                    path,
                    SlotConflictReason::PayloadKindMismatch {
                        expected: "chassis".to_string(),
                        actual: other.kind_name().to_string(),
                    },
                    BTreeSet::new(),
                )),
            },
            None => Err(SlotConflictError::single(
                path,
                SlotConflictReason::MissingTarget,
                BTreeSet::new(),
            )),
        }
    }

    /// Return all active `SlotPayload::MagicTrack` nodes in the tree.
    pub fn magic_tracks(&self) -> Vec<(&SlotPath, &MagicTrackSpec)> {
        self.nodes
            .iter()
            .filter_map(|(path, node)| match &node.payload {
                SlotPayload::MagicTrack(spec) => Some((path, spec)),
                _ => None,
            })
            .collect()
    }

    /// Return all `SlotPayload::DecisionSlot` nodes in the tree.
    pub fn decision_slots(&self) -> Vec<(&SlotPath, &DecisionSlotSpec)> {
        self.nodes
            .iter()
            .filter_map(|(path, node)| match &node.payload {
                SlotPayload::DecisionSlot(spec) => Some((path, spec)),
                _ => None,
            })
            .collect()
    }

    /// Return all `SlotPayload::ScalingTrackGrant` nodes in the tree.
    pub fn scaling_track_grants(&self) -> Vec<(&SlotPath, &ScalingTrackGrant)> {
        self.nodes
            .iter()
            .filter_map(|(path, node)| match &node.payload {
                SlotPayload::ScalingTrackGrant(grant) => Some((path, grant)),
                _ => None,
            })
            .collect()
    }

    /// Return all nodes belonging to a named `ui_series_group` for sheet continuity.
    pub fn nodes_in_ui_series(&self, group: &str) -> Vec<(&SlotPath, &SlotNode)> {
        self.nodes
            .iter()
            .filter(|(_, node)| node.ui_series_group.as_deref() == Some(group))
            .collect()
    }

    /// Validate all structural invariants of the tree (valid paths, key equality,
    /// partition payload alignment, and connected ancestor chains).
    pub fn validate(&self) -> Result<(), SlotConflictError> {
        let mut conflicts = Vec::new();
        for (key, node) in &self.nodes {
            if &node.path != key {
                conflicts.push(SlotConflict {
                    path: key.clone(),
                    reason: SlotConflictReason::PathKeyMismatch {
                        expected: key.clone(),
                        actual: node.path.clone(),
                    },
                    involved_sources: BTreeSet::new(),
                });
            }
            match validate_slot_path(key) {
                Err(err) => conflicts.push(SlotConflict {
                    path: key.clone(),
                    reason: SlotConflictReason::InvalidPath {
                        detail: err.to_string(),
                    },
                    involved_sources: BTreeSet::new(),
                }),
                Ok(SlotPartition::Chassis) => {
                    if !matches!(node.payload, SlotPayload::Chassis(_)) {
                        conflicts.push(SlotConflict {
                            path: key.clone(),
                            reason: SlotConflictReason::PayloadKindMismatch {
                                expected: "chassis".to_string(),
                                actual: node.payload.kind_name().to_string(),
                            },
                            involved_sources: BTreeSet::new(),
                        });
                    }
                }
                Ok(SlotPartition::Features) => {
                    if matches!(node.payload, SlotPayload::Chassis(_)) {
                        conflicts.push(SlotConflict {
                            path: key.clone(),
                            reason: SlotConflictReason::PayloadKindMismatch {
                                expected: "feature payload".to_string(),
                                actual: "chassis".to_string(),
                            },
                            involved_sources: BTreeSet::new(),
                        });
                    }
                }
                Ok(SlotPartition::Traits) => {
                    if matches!(node.payload, SlotPayload::Chassis(_)) {
                        conflicts.push(SlotConflict {
                            path: key.clone(),
                            reason: SlotConflictReason::PayloadKindMismatch {
                                expected: "trait payload".to_string(),
                                actual: "chassis".to_string(),
                            },
                            involved_sources: BTreeSet::new(),
                        });
                    }
                }
            }
            if let Some(parent) = parent_path(key) {
                if !self.nodes.contains_key(&parent) {
                    conflicts.push(SlotConflict {
                        path: key.clone(),
                        reason: SlotConflictReason::MissingParent { parent },
                        involved_sources: BTreeSet::new(),
                    });
                }
            }
        }
        if conflicts.is_empty() {
            Ok(())
        } else {
            Err(SlotConflictError::from_conflicts(conflicts))
        }
    }
}

fn chassis_type_mismatch(path_str: &str, expected: &str, actual: &str) -> SlotConflictError {
    SlotConflictError::single(
        SlotPath::new(path_str),
        SlotConflictReason::PayloadKindMismatch {
            expected: expected.to_string(),
            actual: actual.to_string(),
        },
        BTreeSet::new(),
    )
}
