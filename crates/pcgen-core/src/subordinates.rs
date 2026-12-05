//! 3-Stratum Acyclic `SubordinateEntity` Model.
//!
//! Eliminates circular master-subordinate dependencies (such as a Barbarian
//! with a *Toad Familiar* entering *Rage*) by construction across three
//! strictly ordered acyclic strata:
//!
//! 1. **Stratum 1 (`MasterBase`)**: Evaluates the master's resting [`StatDag`]
//!    excluding all subordinate-granted passives and encounter overlays
//!    (Rage, temporary HP).
//! 2. **Stratum 2 (`Subordinate`)**: Each [`SubordinateEntity`] reads *only*
//!    Stratum 1 (master HD, master base max HP, master base BAB/saves, master
//!    scaling tracks), evaluates its own stats, and emits upward master grants
//!    (e.g., *Toad Familiar* `+3 HP`, proximity-gated *Alertness*).
//! 3. **Stratum 3 (`MasterFinal`)**: Re-evaluates the master's [`StatDag`]
//!    absorbing all active Stratum 2 upward grants plus live encounter overlays
//!    (e.g., *Barbarian Rage* CON bonus / Unchained temporary HP), with zero
//!    feedback edge back to Stratum 2.

use crate::coords::{ChannelId, ScalingTrackId};
use crate::rational::Rational;
use crate::stat_dag::{
    AbilityTarget, AmplifyBonusType, BonusType, ChannelModifier, ChannelSpec, GuardNode, StatDag,
    StatDagError, StatDagOverlay, StatDagSnapshot, CHANNEL_BAB, CHANNEL_HP_MAX, CHANNEL_HP_TEMP,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

const CHANNEL_FORT_BASE: &str = "save.fort.base";
const CHANNEL_REFLEX_BASE: &str = "save.reflex.base";
const CHANNEL_WILL_BASE: &str = "save.will.base";

/// Maximum recursive nesting depth for subordinates that own subordinates
/// (e.g., Master -> Cohort -> Familiar).
pub const MAX_SUBORDINATE_DEPTH: u32 = 4;

/// Canonical tabletop subordinate entity categories.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubordinateKind {
    AnimalCompanion,
    Familiar,
    Eidolon,
    Mount,
    Cohort,
    Phantom,
    BondedWeapon,
}

/// Explicit evaluation stratum marker proving acyclic dataflow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StratumStage {
    MasterBase,
    Subordinate,
    MasterFinal,
}

/// How a subordinate's maximum hit points (and optional item hardness) are computed
/// in Stratum 2 without ever reading Stratum 3.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "rule", rename_all = "snake_case")]
pub enum SubordinateHpRule {
    /// Familiar rule: `max(1, master_base_hp / 2)` reading strictly Stratum 1 base max HP
    /// (excludes familiar's own HP grant, Rage CON HP, and temporary HP).
    HalfMasterBaseHp,
    /// Creature with independent Hit Dice (Animal Companion, Eidolon, Mount, Cohort, Phantom).
    OwnHitDice {
        racial_hd_count: u32,
        hit_die_sides: u32,
        /// Rolled/average base HP from HD before CON/CHA per-HD modifier and flat bonuses.
        rolled_hp: i32,
        flat_bonus_hp: i32,
    },
    /// Intelligent / Arcane Bond / Black Blade weapon hardness and hit points.
    ItemHardnessAndHp {
        base_hardness: u32,
        base_hp: i32,
        enhancement_bonus: i32,
        hp_per_enhancement: i32,
    },
}

/// Master-directed passive grant emitted from Stratum 2 to Stratum 3.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SubordinateMasterGrant {
    pub id: String,
    pub label: String,
    /// If `true`, applies to Stratum 3 only while the subordinate is within arm's reach
    /// (e.g., Familiar *Alertness*). If `false`, applies while subordinate is active
    /// (e.g., Toad Familiar `+3 HP`).
    pub requires_proximity: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub channel_modifiers: Vec<(ChannelId, ChannelModifier)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub amplifiers: Vec<AmplifyBonusType>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub granted_flags: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub granted_nodes: Vec<GuardNode>,
}

/// Complete specification of a subordinate entity owned by a master character.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SubordinateEntity {
    pub id: String,
    pub name: String,
    pub kind: SubordinateKind,
    /// Whether this subordinate is currently alive/bonded/present.
    pub is_active: bool,
    /// Whether this subordinate is within arm's reach of its master (gating *Alertness*).
    pub within_master_reach: bool,
    /// Optional master [`ScalingTrackId`] governing this subordinate's effective level
    /// (defaults to master's Stratum 1 `character_hd` when `None`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scaling_track: Option<ScalingTrackId>,
    /// Signed offset applied to the scaling level (e.g., `-3` for a secondary companion).
    pub level_offset: i32,
    pub hp_rule: SubordinateHpRule,
    /// True for Familiars: effective BAB = `max(own_bab, master_base_bab)`.
    pub share_master_bab: bool,
    /// True for Familiars: each base save = `max(own_base_save, master_base_save)`.
    pub share_master_base_saves: bool,
    /// Independent `StatDag` for the subordinate itself.
    pub stat_dag: StatDag,
    /// Passive bonuses granted upward to the master in Stratum 3.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub master_grants: Vec<SubordinateMasterGrant>,
    /// Optional recursively owned subordinates (e.g., a Cohort's own Familiar).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub nested_subordinates: Vec<SubordinateEntity>,
}

impl SubordinateEntity {
    /// Canonical *Toad Familiar* granting `+3 HP` unconditionally while active and
    /// *Alertness* (`+2 Perception`, `+2 Sense Motive`, flag `feat.alertness`) while
    /// within arm's reach, with Familiar HP strictly equal to `floor(master_base_hp / 2)`.
    pub fn toad_familiar(id: impl Into<String>, name: impl Into<String>) -> Self {
        let sub_id = id.into();
        let toad_dag = StatDag {
            character_hd: 1,
            ..StatDag::default()
        };
        Self {
            id: sub_id.clone(),
            name: name.into(),
            kind: SubordinateKind::Familiar,
            is_active: true,
            within_master_reach: true,
            scaling_track: Some(ScalingTrackId::new("track.familiar")),
            level_offset: 0,
            hp_rule: SubordinateHpRule::HalfMasterBaseHp,
            share_master_bab: true,
            share_master_base_saves: true,
            stat_dag: toad_dag,
            master_grants: vec![
                SubordinateMasterGrant {
                    id: format!("{sub_id}:toad_hp"),
                    label: "Toad Familiar (+3 HP)".to_string(),
                    requires_proximity: false,
                    channel_modifiers: vec![(
                        ChannelId::new(CHANNEL_HP_MAX),
                        ChannelModifier::new(
                            format!("familiar:{sub_id}:hp"),
                            "Toad Familiar",
                            BonusType::Untyped,
                            3,
                        ),
                    )],
                    amplifiers: Vec::new(),
                    granted_flags: Vec::new(),
                    granted_nodes: Vec::new(),
                },
                SubordinateMasterGrant {
                    id: format!("{sub_id}:alertness"),
                    label: "Familiar Alertness".to_string(),
                    requires_proximity: true,
                    channel_modifiers: vec![
                        (
                            ChannelId::new("skill.perception"),
                            ChannelModifier::new(
                                format!("familiar:{sub_id}:alertness"),
                                "Alertness (Familiar)",
                                BonusType::Untyped,
                                2,
                            )
                            .with_stack_key("feat:alertness"),
                        ),
                        (
                            ChannelId::new("skill.sense_motive"),
                            ChannelModifier::new(
                                format!("familiar:{sub_id}:alertness"),
                                "Alertness (Familiar)",
                                BonusType::Untyped,
                                2,
                            )
                            .with_stack_key("feat:alertness"),
                        ),
                    ],
                    amplifiers: Vec::new(),
                    granted_flags: vec!["feat.alertness".to_string()],
                    granted_nodes: Vec::new(),
                },
            ],
            nested_subordinates: Vec::new(),
        }
    }

    /// Construct a standard Animal Companion reading a semantic master `ScalingTrackId`.
    pub fn animal_companion(
        id: impl Into<String>,
        name: impl Into<String>,
        scaling_track: ScalingTrackId,
        hp_rule: SubordinateHpRule,
        stat_dag: StatDag,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            kind: SubordinateKind::AnimalCompanion,
            is_active: true,
            within_master_reach: true,
            scaling_track: Some(scaling_track),
            level_offset: 0,
            hp_rule,
            share_master_bab: false,
            share_master_base_saves: false,
            stat_dag,
            master_grants: Vec::new(),
            nested_subordinates: Vec::new(),
        }
    }

    /// Construct a Bonded Weapon (Arcane Bond / Black Blade) with hardness and HP scaling.
    pub fn bonded_weapon(
        id: impl Into<String>,
        name: impl Into<String>,
        base_hardness: u32,
        base_hp: i32,
        enhancement_bonus: i32,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            kind: SubordinateKind::BondedWeapon,
            is_active: true,
            within_master_reach: true,
            scaling_track: Some(ScalingTrackId::new("track.bonded_weapon")),
            level_offset: 0,
            hp_rule: SubordinateHpRule::ItemHardnessAndHp {
                base_hardness,
                base_hp,
                enhancement_bonus,
                hp_per_enhancement: 10,
            },
            share_master_bab: false,
            share_master_base_saves: false,
            stat_dag: StatDag::default(),
            master_grants: Vec::new(),
            nested_subordinates: Vec::new(),
        }
    }
}

/// Snapshot of base saving throws exported from Stratum 1 to Stratum 2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct MasterBaseSaves {
    pub fort: i32,
    pub reflex: i32,
    pub will: i32,
}

/// Stratum 1 snapshot: Master resting base stats strictly excluding subordinate
/// grants and encounter/Rage overlays.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MasterStratum1Snapshot {
    pub stratum: StratumStage,
    pub master_hd: u32,
    pub master_base_hp: i32,
    pub master_base_bab: i32,
    pub master_base_saves: MasterBaseSaves,
    pub master_track_levels: BTreeMap<ScalingTrackId, Rational>,
    pub snapshot: StatDagSnapshot,
}

/// Stratum 2 snapshot for one evaluated [`SubordinateEntity`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SubordinateSnapshot {
    pub id: String,
    pub name: String,
    pub kind: SubordinateKind,
    pub stratum: StratumStage,
    pub is_active: bool,
    pub within_master_reach: bool,
    pub effective_level: i32,
    pub effective_hp: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_hardness: Option<u32>,
    pub effective_bab: i32,
    pub effective_base_saves: MasterBaseSaves,
    pub stat_snapshot: StatDagSnapshot,
    pub active_master_grant_ids: Vec<String>,
    pub nested: BTreeMap<String, SubordinateSnapshot>,
}

/// Complete 3-stratum acyclic evaluation result covering Master Base, Subordinates,
/// and Master Final (with subordinate passives + live encounter overlays).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ThreeStratumEvaluation {
    pub stratum_1_master_base: MasterStratum1Snapshot,
    pub stratum_2_subordinates: BTreeMap<String, SubordinateSnapshot>,
    pub stratum_3_master_final: StatDagSnapshot,
    pub stratum_3_master_effective_hp: i32,
    pub stratum_3_master_temp_hp: i32,
    pub applied_subordinate_grants: Vec<String>,
}

/// Errors that may occur during 3-stratum subordinate evaluation.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SubordinateError {
    #[error(transparent)]
    StatDag(#[from] StatDagError),
    #[error("subordinate '{subordinate_id}' exceeds maximum nesting depth {max_depth}")]
    MaxNestingDepthExceeded {
        subordinate_id: String,
        max_depth: u32,
    },
    #[error("duplicate subordinate id '{subordinate_id}' at same ownership level")]
    DuplicateSubordinateId { subordinate_id: String },
}

/// Execute explicit 3-stratum acyclic evaluation:
/// - **Stratum 1**: Master Base (`master_dag.evaluate_base()` — no subordinate grants, no encounter overlay).
/// - **Stratum 2**: Evaluate every [`SubordinateEntity`] against Stratum 1 ONLY; collect active upward grants.
/// - **Stratum 3**: Evaluate Master Final (`master_dag.evaluate_with_overlay(stratum_2_grants + encounter_overlay)`).
pub fn evaluate_three_stratum(
    master_dag: &StatDag,
    subordinates: &[SubordinateEntity],
    encounter_overlay: &StatDagOverlay,
) -> Result<ThreeStratumEvaluation, SubordinateError> {
    evaluate_three_stratum_depth(master_dag, subordinates, encounter_overlay, 0)
}

fn evaluate_three_stratum_depth(
    master_dag: &StatDag,
    subordinates: &[SubordinateEntity],
    encounter_overlay: &StatDagOverlay,
    depth: u32,
) -> Result<ThreeStratumEvaluation, SubordinateError> {
    // Stratum 1: Master Base (pure resting state; zero subordinate bonuses, zero Rage/TempHP).
    let base_snap = master_dag.evaluate_base()?;
    let stratum_1 = extract_stratum_1(base_snap);

    // Stratum 2: Subordinates read ONLY Stratum 1.
    let mut stratum_2_subordinates = BTreeMap::new();
    let mut subordinate_overlay = StatDagOverlay::default();
    let mut applied_subordinate_grants = Vec::new();

    for sub in subordinates {
        if stratum_2_subordinates.contains_key(&sub.id) {
            return Err(SubordinateError::DuplicateSubordinateId {
                subordinate_id: sub.id.clone(),
            });
        }
        let (sub_snap, sub_grants_overlay) = evaluate_subordinate(sub, &stratum_1, depth)?;
        applied_subordinate_grants.extend(sub_snap.active_master_grant_ids.iter().cloned());
        subordinate_overlay = subordinate_overlay.combine(&sub_grants_overlay);
        stratum_2_subordinates.insert(sub.id.clone(), sub_snap);
    }

    // Stratum 3: Master Final absorbs Stratum 2 upward grants + encounter overlay (Rage / TempHP).
    // Strictly acyclic: Stratum 3 NEVER feeds back into Stratum 2.
    let final_overlay = subordinate_overlay.combine(encounter_overlay);
    let stratum_3_master_final = master_dag.evaluate_with_overlay(&final_overlay)?;
    let stratum_3_master_effective_hp =
        stratum_3_master_final.channel_total(&ChannelId::new(CHANNEL_HP_MAX));
    let stratum_3_master_temp_hp =
        stratum_3_master_final.channel_total(&ChannelId::new(CHANNEL_HP_TEMP));

    Ok(ThreeStratumEvaluation {
        stratum_1_master_base: stratum_1,
        stratum_2_subordinates,
        stratum_3_master_final,
        stratum_3_master_effective_hp,
        stratum_3_master_temp_hp,
        applied_subordinate_grants,
    })
}

fn extract_stratum_1(snapshot: StatDagSnapshot) -> MasterStratum1Snapshot {
    let master_hd = snapshot.character_hd;
    let master_base_hp = snapshot.channel_total(&ChannelId::new(CHANNEL_HP_MAX));
    let master_base_bab = snapshot.channel_total(&ChannelId::new(CHANNEL_BAB));
    let master_base_saves = MasterBaseSaves {
        fort: snapshot.channel_total(&ChannelId::new(CHANNEL_FORT_BASE)),
        reflex: snapshot.channel_total(&ChannelId::new(CHANNEL_REFLEX_BASE)),
        will: snapshot.channel_total(&ChannelId::new(CHANNEL_WILL_BASE)),
    };
    let master_track_levels = snapshot
        .scaling_tracks
        .iter()
        .map(|(id, snap)| (id.clone(), snap.effective_level))
        .collect();

    MasterStratum1Snapshot {
        stratum: StratumStage::MasterBase,
        master_hd,
        master_base_hp,
        master_base_bab,
        master_base_saves,
        master_track_levels,
        snapshot,
    }
}

fn evaluate_subordinate(
    sub: &SubordinateEntity,
    master_s1: &MasterStratum1Snapshot,
    depth: u32,
) -> Result<(SubordinateSnapshot, StatDagOverlay), SubordinateError> {
    if depth >= MAX_SUBORDINATE_DEPTH {
        return Err(SubordinateError::MaxNestingDepthExceeded {
            subordinate_id: sub.id.clone(),
            max_depth: MAX_SUBORDINATE_DEPTH,
        });
    }

    let raw_level = match &sub.scaling_track {
        Some(track_id) => master_s1
            .master_track_levels
            .get(track_id)
            .map(|r| r.floor() as i32)
            .unwrap_or(master_s1.master_hd as i32),
        None => master_s1.master_hd as i32,
    };
    let effective_level = raw_level.saturating_add(sub.level_offset).max(0);

    // Prepare the subordinate's StatDag seeded with Stratum 1 master projections.
    let mut sub_dag = sub.stat_dag.clone();
    sub_dag.define_channel(ChannelSpec::constant(
        ChannelId::new("subordinate.effective_level"),
        effective_level,
    ));
    sub_dag.define_channel(ChannelSpec::constant(
        ChannelId::new("subordinate.master_hd"),
        master_s1.master_hd as i32,
    ));
    sub_dag.define_channel(ChannelSpec::constant(
        ChannelId::new("subordinate.master_base_hp"),
        master_s1.master_base_hp,
    ));

    // Recursively evaluate nested subordinates (e.g., Cohort -> Familiar) via 3-stratum law.
    let (stat_snapshot, nested) = if sub.nested_subordinates.is_empty() {
        (sub_dag.evaluate_base()?, BTreeMap::new())
    } else {
        let nested_eval = evaluate_three_stratum_depth(
            &sub_dag,
            &sub.nested_subordinates,
            &StatDagOverlay::default(),
            depth + 1,
        )?;
        (
            nested_eval.stratum_3_master_final,
            nested_eval.stratum_2_subordinates,
        )
    };

    let own_bab = stat_snapshot.channel_total(&ChannelId::new(CHANNEL_BAB));
    let effective_bab = if sub.share_master_bab {
        own_bab.max(master_s1.master_base_bab)
    } else {
        own_bab
    };

    let own_fort = stat_snapshot.channel_total(&ChannelId::new(CHANNEL_FORT_BASE));
    let own_ref = stat_snapshot.channel_total(&ChannelId::new(CHANNEL_REFLEX_BASE));
    let own_will = stat_snapshot.channel_total(&ChannelId::new(CHANNEL_WILL_BASE));
    let effective_base_saves = if sub.share_master_base_saves {
        MasterBaseSaves {
            fort: own_fort.max(master_s1.master_base_saves.fort),
            reflex: own_ref.max(master_s1.master_base_saves.reflex),
            will: own_will.max(master_s1.master_base_saves.will),
        }
    } else {
        MasterBaseSaves {
            fort: own_fort,
            reflex: own_ref,
            will: own_will,
        }
    };

    let (effective_hp, effective_hardness) =
        resolve_subordinate_hp(&sub.hp_rule, master_s1.master_base_hp, &stat_snapshot);

    // Collect upward Stratum 2 -> Stratum 3 master grants.
    let mut grant_overlay = StatDagOverlay::default();
    let mut active_master_grant_ids = Vec::new();
    if sub.is_active {
        for grant in &sub.master_grants {
            if grant.requires_proximity && !sub.within_master_reach {
                continue;
            }
            active_master_grant_ids.push(grant.id.clone());
            for (chan, modifier) in &grant.channel_modifiers {
                grant_overlay.add_modifier(chan.clone(), modifier.clone());
            }
            grant_overlay
                .extra_amplifiers
                .extend(grant.amplifiers.iter().cloned());
            grant_overlay
                .extra_flags
                .extend(grant.granted_flags.iter().cloned());
            grant_overlay
                .extra_guard_nodes
                .extend(grant.granted_nodes.iter().cloned());
        }
    }

    let snapshot = SubordinateSnapshot {
        id: sub.id.clone(),
        name: sub.name.clone(),
        kind: sub.kind,
        stratum: StratumStage::Subordinate,
        is_active: sub.is_active,
        within_master_reach: sub.within_master_reach,
        effective_level,
        effective_hp,
        effective_hardness,
        effective_bab,
        effective_base_saves,
        stat_snapshot,
        active_master_grant_ids,
        nested,
    };

    Ok((snapshot, grant_overlay))
}

fn resolve_subordinate_hp(
    rule: &SubordinateHpRule,
    master_base_hp: i32,
    stat_snapshot: &StatDagSnapshot,
) -> (i32, Option<u32>) {
    match rule {
        SubordinateHpRule::HalfMasterBaseHp => {
            let half = master_base_hp.div_euclid(2);
            (if half < 1 { 1 } else { half }, None)
        }
        SubordinateHpRule::OwnHitDice {
            racial_hd_count,
            hit_die_sides: _,
            rolled_hp,
            flat_bonus_hp,
        } => {
            let hp_per_hd = stat_snapshot
                .ability_routing
                .get(&AbilityTarget::HitPointsPerHd)
                .map(|r| r.total_modifier)
                .unwrap_or(0);
            let channel_hp_modifiers = stat_snapshot
                .channel(&ChannelId::new(CHANNEL_HP_MAX))
                .map(|snap| snap.total.saturating_sub(snap.base_value))
                .unwrap_or(0);
            let hd_con_bonus = (*racial_hd_count as i32).saturating_mul(hp_per_hd);
            let total = rolled_hp
                .saturating_add(hd_con_bonus)
                .saturating_add(*flat_bonus_hp)
                .saturating_add(channel_hp_modifiers);
            (if total < 1 { 1 } else { total }, None)
        }
        SubordinateHpRule::ItemHardnessAndHp {
            base_hardness,
            base_hp,
            enhancement_bonus,
            hp_per_enhancement,
        } => {
            let enh_pos = if *enhancement_bonus < 0 {
                0
            } else {
                *enhancement_bonus
            };
            let hp = base_hp.saturating_add(enh_pos.saturating_mul(*hp_per_enhancement));
            let hardness = base_hardness.saturating_add((enh_pos as u32).saturating_mul(2));
            (if hp < 1 { 1 } else { hp }, Some(hardness))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stat_dag::{
        AbilityBlock, AbilityKind, ChannelDerivation, ChannelTerm, ScalingTrackSpec,
        CHANNEL_HP_PER_HD,
    };

    fn build_barbarian_master_dag() -> StatDag {
        // Level 4 Barbarian: CON 14 (+2/HD), 32 rolled HD HP => 32 + 4*2 = 40 base max HP!
        let mut dag = StatDag {
            character_hd: 4,
            abilities: AbilityBlock::from_scores(18, 14, 14, 10, 10, 10),
            ..StatDag::default()
        };
        dag.define_channel(ChannelSpec::constant(ChannelId::new(CHANNEL_BAB), 4));
        dag.define_channel(ChannelSpec::constant(ChannelId::new("save.fort.base"), 4));
        dag.define_channel(ChannelSpec::constant(ChannelId::new("save.reflex.base"), 1));
        dag.define_channel(ChannelSpec::constant(ChannelId::new("save.will.base"), 1));
        dag.define_channel(ChannelSpec::derived(
            ChannelId::new(CHANNEL_HP_MAX),
            32,
            ChannelDerivation::WeightedSum {
                terms: vec![ChannelTerm::scaled(ChannelId::new(CHANNEL_HP_PER_HD), 4, 1)],
            },
        ));
        let mut fam_track = ScalingTrackSpec::new(ScalingTrackId::new("track.familiar"));
        for lvl in 1..=4 {
            fam_track.add_frame_rate(lvl, "class:bloodrager", Rational::ONE);
        }
        dag.add_scaling_track(fam_track);
        dag
    }

    #[test]
    fn three_stratum_toad_familiar_and_barbarian_rage_is_strictly_acyclic() {
        let master = build_barbarian_master_dag();
        let toad = SubordinateEntity::toad_familiar("fam:ribbit", "Ribbit the Toad");

        // Case 1: Resting (no Rage) — Stratum 1 base HP = 40, Toad HP = 20, Stratum 3 Master Final HP = 43!
        let resting = match evaluate_three_stratum(
            &master,
            std::slice::from_ref(&toad),
            &StatDagOverlay::default(),
        ) {
            Ok(v) => v,
            Err(err) => panic!("resting eval failed: {err}"),
        };
        assert_eq!(resting.stratum_1_master_base.master_base_hp, 40);
        let resting_toad = match resting.stratum_2_subordinates.get("fam:ribbit") {
            Some(t) => t,
            None => panic!("expected toad snapshot"),
        };
        // Toad HP = floor(40 / 2) = 20 (NOT floor(43 / 2) = 21!)
        assert_eq!(resting_toad.effective_hp, 20);
        assert_eq!(resting_toad.effective_bab, 4);
        assert_eq!(resting_toad.effective_base_saves.fort, 4);
        assert_eq!(resting.stratum_3_master_effective_hp, 43);
        assert!(resting
            .stratum_3_master_final
            .active_flags
            .contains("feat.alertness"));
        assert_eq!(
            resting
                .stratum_3_master_final
                .channel_total(&ChannelId::new("skill.perception")),
            2
        );

        // Case 2: Barbarian Rage (+4 Morale STR, +4 Morale CON => +2 HP/HD = +8 HP, plus +6 Temp HP)
        let mut rage_overlay = StatDagOverlay::default();
        rage_overlay.add_modifier(
            AbilityKind::Str.score_channel_id(),
            ChannelModifier::new("rage:str", "Barbarian Rage", BonusType::Morale, 4),
        );
        rage_overlay.add_modifier(
            AbilityKind::Con.score_channel_id(),
            ChannelModifier::new("rage:con", "Barbarian Rage", BonusType::Morale, 4),
        );
        rage_overlay.add_modifier(
            ChannelId::new(CHANNEL_HP_TEMP),
            ChannelModifier::new("rage:temp_hp", "Unchained Temp HP", BonusType::Untyped, 6),
        );

        let raging =
            match evaluate_three_stratum(&master, std::slice::from_ref(&toad), &rage_overlay) {
                Ok(v) => v,
                Err(err) => panic!("raging eval failed: {err}"),
            };
        // Stratum 1 stays 40 (no Rage, no Toad)!
        assert_eq!(raging.stratum_1_master_base.master_base_hp, 40);
        // Stratum 2 Toad HP stays strictly 20 — ZERO feedback cycle from Rage or Toad's own +3 HP!
        let raging_toad = match raging.stratum_2_subordinates.get("fam:ribbit") {
            Some(t) => t,
            None => panic!("expected raging toad snapshot"),
        };
        assert_eq!(raging_toad.effective_hp, 20);
        // Stratum 3 Master Final: CON = 18 (+4/HD -> 32 + 16 = 48) + 3 (Toad) = 51 HP + 6 Temp HP!
        assert_eq!(
            raging
                .stratum_3_master_final
                .abilities
                .get(AbilityKind::Con)
                .effective_score(),
            Some(18)
        );
        assert_eq!(
            raging
                .stratum_3_master_final
                .channel_total(&AbilityKind::Con.score_channel_id()),
            18
        );
        assert_eq!(raging.stratum_3_master_effective_hp, 51);
        assert_eq!(raging.stratum_3_master_temp_hp, 6);

        // Case 3: Toad leaves arm's reach -> loses Alertness, keeps Toad +3 HP!
        let mut far_toad = toad;
        far_toad.within_master_reach = false;
        let far_eval = match evaluate_three_stratum(&master, &[far_toad], &rage_overlay) {
            Ok(v) => v,
            Err(err) => panic!("far eval failed: {err}"),
        };
        assert_eq!(far_eval.stratum_3_master_effective_hp, 51);
        assert!(!far_eval
            .stratum_3_master_final
            .active_flags
            .contains("feat.alertness"));
        assert_eq!(
            far_eval
                .stratum_3_master_final
                .channel_total(&ChannelId::new("skill.perception")),
            0
        );
    }

    #[test]
    fn animal_companion_reads_coalesced_scaling_track_and_bonded_weapon_scales_hardness() {
        let mut master = StatDag {
            character_hd: 5,
            ..StatDag::default()
        };
        // Sacred Huntsmaster + Ravener Hunter both grant rate=1 on frames 1..=5 -> coalesces to 5!
        let mut pet_track = ScalingTrackSpec::new(ScalingTrackId::new("track.animal_companion"));
        for lvl in 1..=5 {
            pet_track.add_frame_rate(lvl, "archetype:sacred_huntsmaster", Rational::ONE);
            pet_track.add_frame_rate(lvl, "archetype:ravener_hunter", Rational::ONE);
        }
        master.add_scaling_track(pet_track);

        let wolf_dag = StatDag {
            character_hd: 5,
            abilities: AbilityBlock::from_scores(15, 16, 15, 2, 12, 6),
            ..StatDag::default()
        };
        let wolf = SubordinateEntity::animal_companion(
            "ac:wolf",
            "Fenris",
            ScalingTrackId::new("track.animal_companion"),
            SubordinateHpRule::OwnHitDice {
                racial_hd_count: 5,
                hit_die_sides: 8,
                rolled_hp: 26,
                flat_bonus_hp: 0,
            },
            wolf_dag,
        );
        let blade = SubordinateEntity::bonded_weapon("bw:black_blade", "Nightfang", 10, 5, 2);

        let eval = match evaluate_three_stratum(&master, &[wolf, blade], &StatDagOverlay::default())
        {
            Ok(v) => v,
            Err(err) => panic!("companion eval failed: {err}"),
        };

        let wolf_snap = match eval.stratum_2_subordinates.get("ac:wolf") {
            Some(s) => s,
            None => panic!("expected wolf snapshot"),
        };
        // Effective druid level = 5 (NEVER 10!), HP = 26 + 5 * (+2 CON) = 36
        assert_eq!(wolf_snap.effective_level, 5);
        assert_eq!(wolf_snap.effective_hp, 36);

        let blade_snap = match eval.stratum_2_subordinates.get("bw:black_blade") {
            Some(s) => s,
            None => panic!("expected blade snapshot"),
        };
        // +2 bonded weapon: hardness = 10 + 4 = 14, HP = 5 + 20 = 25
        assert_eq!(blade_snap.effective_hardness, Some(14));
        assert_eq!(blade_snap.effective_hp, 25);
    }

    #[test]
    fn recursive_cohort_with_familiar_undead_phantom_and_error_guards() {
        let master = StatDag {
            character_hd: 8,
            ..StatDag::default()
        };

        // Cohort (level 6, 30 base HP) owning its own Toad Familiar!
        let mut cohort_dag = StatDag {
            character_hd: 6,
            ..StatDag::default()
        };
        cohort_dag.define_channel(ChannelSpec::constant(ChannelId::new(CHANNEL_HP_MAX), 30));
        let mut cohort = SubordinateEntity {
            id: "cohort:squire".to_string(),
            name: "Squire Aldric".to_string(),
            kind: SubordinateKind::Cohort,
            is_active: true,
            within_master_reach: true,
            scaling_track: None,
            level_offset: -2,
            hp_rule: SubordinateHpRule::OwnHitDice {
                racial_hd_count: 6,
                hit_die_sides: 8,
                rolled_hp: 30,
                flat_bonus_hp: 0,
            },
            share_master_bab: false,
            share_master_base_saves: false,
            stat_dag: cohort_dag,
            master_grants: Vec::new(),
            nested_subordinates: vec![SubordinateEntity::toad_familiar(
                "cohort_fam:pip",
                "Pip the Toad",
            )],
        };

        // Undead Phantom with CON = Nonability routing HP/HD to CHA 16 (+3)
        let mut phantom_abilities = AbilityBlock::from_scores(12, 14, 10, 10, 10, 16);
        phantom_abilities.set(
            AbilityKind::Con,
            crate::stat_dag::AbilityScoreValue::Nonability,
        );
        let phantom_dag = StatDag {
            character_hd: 4,
            abilities: phantom_abilities,
            ability_router: crate::stat_dag::AbilityRouter::undead_defaults(),
            ..StatDag::default()
        };
        let phantom = SubordinateEntity {
            id: "phantom:echo".to_string(),
            name: "Echo".to_string(),
            kind: SubordinateKind::Phantom,
            is_active: true,
            within_master_reach: true,
            scaling_track: None,
            level_offset: 0,
            hp_rule: SubordinateHpRule::OwnHitDice {
                racial_hd_count: 4,
                hit_die_sides: 10,
                rolled_hp: 24,
                flat_bonus_hp: 0,
            },
            share_master_bab: false,
            share_master_base_saves: false,
            stat_dag: phantom_dag,
            master_grants: Vec::new(),
            nested_subordinates: Vec::new(),
        };

        let eval = match evaluate_three_stratum(
            &master,
            &[cohort.clone(), phantom],
            &StatDagOverlay::default(),
        ) {
            Ok(v) => v,
            Err(err) => panic!("recursive eval failed: {err}"),
        };

        let cohort_snap = match eval.stratum_2_subordinates.get("cohort:squire") {
            Some(s) => s,
            None => panic!("expected cohort snapshot"),
        };
        assert_eq!(cohort_snap.effective_level, 6);
        // Cohort's nested Toad Familiar gets floor(30 / 2) = 15 HP without cycles!
        let nested_toad = match cohort_snap.nested.get("cohort_fam:pip") {
            Some(s) => s,
            None => panic!("expected nested toad snapshot"),
        };
        assert_eq!(nested_toad.effective_hp, 15);
        // Cohort's Stratum 3 HP channel and effective_hp both absorb nested toad's +3 HP => 33
        assert_eq!(cohort_snap.effective_hp, 33);
        assert_eq!(
            cohort_snap
                .stat_snapshot
                .channel_total(&ChannelId::new(CHANNEL_HP_MAX)),
            33
        );

        // Undead Phantom HP = 24 + 4 * (+3 CHA) = 36
        let phantom_snap = match eval.stratum_2_subordinates.get("phantom:echo") {
            Some(s) => s,
            None => panic!("expected phantom snapshot"),
        };
        assert_eq!(phantom_snap.effective_hp, 36);

        // Duplicate subordinate ID rejected cleanly
        let dup_err = evaluate_three_stratum(
            &master,
            &[cohort.clone(), cohort.clone()],
            &StatDagOverlay::default(),
        );
        assert!(matches!(
            dup_err,
            Err(SubordinateError::DuplicateSubordinateId { .. })
        ));

        // Inactive subordinate emits zero grants
        let mut dead_toad = SubordinateEntity::toad_familiar("fam:gone", "Gone");
        dead_toad.is_active = false;
        let dead_eval =
            match evaluate_three_stratum(&master, &[dead_toad], &StatDagOverlay::default()) {
                Ok(v) => v,
                Err(err) => panic!("dead toad eval failed: {err}"),
            };
        assert!(dead_eval.applied_subordinate_grants.is_empty());
        assert_eq!(dead_eval.stratum_3_master_effective_hp, 0);

        // Exceeding MAX_SUBORDINATE_DEPTH returns MaxNestingDepthExceeded
        let mut deep = SubordinateEntity::toad_familiar("d4", "D4");
        for lvl in (0..MAX_SUBORDINATE_DEPTH).rev() {
            cohort.id = format!("d{lvl}");
            cohort.nested_subordinates = vec![deep];
            deep = cohort.clone();
        }
        let depth_err = evaluate_three_stratum(&master, &[deep], &StatDagOverlay::default());
        assert!(matches!(
            depth_err,
            Err(SubordinateError::MaxNestingDepthExceeded { .. })
        ));
    }

    #[test]
    fn familiar_effective_base_saves_compare_strictly_base_saves_without_ability_mod_leak() {
        // Master base saves: Fort 4, Reflex 1, Will 1
        let master = build_barbarian_master_dag();

        // Familiar with high non-10 abilities (CON 14 [+2], DEX 16 [+3], WIS 12 [+1]) and
        // base saves Fort 0, Reflex 2, Will 0, plus a +2 Resistance cloak on save.will.
        let mut fam = SubordinateEntity::toad_familiar("fam:nimble", "Nimble Toad");
        fam.stat_dag.abilities = AbilityBlock::from_scores(4, 16, 14, 6, 12, 6);
        fam.stat_dag
            .define_channel(ChannelSpec::constant(ChannelId::new(CHANNEL_FORT_BASE), 0));
        fam.stat_dag.define_channel(ChannelSpec::constant(
            ChannelId::new(CHANNEL_REFLEX_BASE),
            2,
        ));
        fam.stat_dag
            .define_channel(ChannelSpec::constant(ChannelId::new(CHANNEL_WILL_BASE), 0));
        fam.stat_dag.add_modifier(
            ChannelId::new("save.will"),
            ChannelModifier::new("cloak:res", "Cloak +2", BonusType::Resistance, 2),
        );

        let eval = match evaluate_three_stratum(&master, &[fam], &StatDagOverlay::default()) {
            Ok(v) => v,
            Err(err) => panic!("nimble familiar eval failed: {err}"),
        };
        let fam_snap = match eval.stratum_2_subordinates.get("fam:nimble") {
            Some(s) => s,
            None => panic!("expected nimble familiar snapshot"),
        };

        // Must compare strictly base saves: max(0, 4) = 4, max(2, 1) = 2 (NOT +3 DEX!), max(0, 1) = 1 (NOT +1 WIS +2 Res!)
        assert_eq!(
            fam_snap.effective_base_saves,
            MasterBaseSaves {
                fort: 4,
                reflex: 2,
                will: 1,
            }
        );
    }
}
