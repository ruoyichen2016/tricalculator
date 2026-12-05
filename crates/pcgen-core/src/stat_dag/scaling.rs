//! Staggered Weapon Training (`wt.global_delta` + AWT) and Semantic `ScalingTrackId`
//! evaluator with per-frame `max` coalescing and Ur-Priest-safe HD clamping.

use crate::abstract_values::ScalingTrackFormula;
use crate::coords::{ChannelId, ScalingTrackId};
use crate::rational::Rational;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Canonical StatDAG channel carrying global Weapon Training delta (e.g. *Gloves of Dueling* `+2`).
pub const WT_GLOBAL_DELTA_CHANNEL: &str = "wt.global_delta";

/// Canonical StatDAG channel carrying the fighter's highest active Weapon Training bonus.
pub const WT_MAX_BONUS_CHANNEL: &str = "wt.max_bonus";

/// One Fighter Weapon Training weapon group acquired at milestone `m_g`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct WeaponTrainingGroup {
    pub group_id: String,
    /// Milestone index / class level `m_g` when this group was acquired (e.g., 5, 9, 13, 17).
    pub acquired_milestone: u32,
    /// Optional guard node ID that must be active for this group to apply.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guard_node_id: Option<String>,
}

impl WeaponTrainingGroup {
    pub fn new(group_id: impl Into<String>, acquired_milestone: u32) -> Self {
        Self {
            group_id: group_id.into(),
            acquired_milestone,
            guard_node_id: None,
        }
    }

    pub fn with_guard(mut self, node_id: impl Into<String>) -> Self {
        self.guard_node_id = Some(node_id.into());
        self
    }

    pub fn channel_id(&self) -> ChannelId {
        ChannelId::new(format!("wt.group.{}", self.group_id))
    }
}

/// One `+1` staggered Weapon Training progression tick occurring at `milestone`
/// (e.g. Fighter levels 9, 13, 17).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct WeaponTrainingTick {
    pub milestone: u32,
    /// Optional guard node ID that must be active for this tick to count.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guard_node_id: Option<String>,
}

impl WeaponTrainingTick {
    pub const fn new(milestone: u32) -> Self {
        Self {
            milestone,
            guard_node_id: None,
        }
    }

    pub fn with_guard(mut self, node_id: impl Into<String>) -> Self {
        self.guard_node_id = Some(node_id.into());
        self
    }
}

/// An Advanced Weapon Training (AWT) option taken instead of a new group or via AWT feat.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AdvancedWeaponTrainingOption {
    pub option_id: String,
    pub label: String,
    pub acquired_milestone: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guard_node_id: Option<String>,
}

impl AdvancedWeaponTrainingOption {
    pub fn new(
        option_id: impl Into<String>,
        label: impl Into<String>,
        acquired_milestone: u32,
    ) -> Self {
        Self {
            option_id: option_id.into(),
            label: label.into(),
            acquired_milestone,
            guard_node_id: None,
        }
    }
}

/// Complete staggered Weapon Training specification (`groups`, `bonus_ticks`, `awt_options`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct WeaponTrainingSpec {
    pub groups: Vec<WeaponTrainingGroup>,
    pub bonus_ticks: Vec<WeaponTrainingTick>,
    pub awt_options: Vec<AdvancedWeaponTrainingOption>,
}

impl WeaponTrainingSpec {
    /// Evaluate `wt_bonus(g) = 1 + active_count(bonus_tick, after = m_g) + channel(wt.global_delta)`.
    pub fn evaluate(
        &self,
        wt_global_delta: i32,
        active_nodes: &BTreeSet<String>,
    ) -> WeaponTrainingSnapshot {
        let active_ticks: Vec<u32> = self
            .bonus_ticks
            .iter()
            .filter(|tick| is_guard_satisfied(&tick.guard_node_id, active_nodes))
            .map(|tick| tick.milestone)
            .collect();

        let mut group_bonuses = BTreeMap::new();
        let mut highest_bonus = 0i32;

        for group in &self.groups {
            if !is_guard_satisfied(&group.guard_node_id, active_nodes) {
                continue;
            }
            let ticks_after = active_ticks
                .iter()
                .filter(|&&tick_m| tick_m > group.acquired_milestone)
                .count() as i32;
            let bonus = 1i32
                .saturating_add(ticks_after)
                .saturating_add(wt_global_delta);
            if bonus > highest_bonus {
                highest_bonus = bonus;
            }
            group_bonuses.insert(group.group_id.clone(), bonus);
        }

        let active_awt_options = if group_bonuses.is_empty() {
            Vec::new()
        } else {
            self.awt_options
                .iter()
                .filter(|opt| is_guard_satisfied(&opt.guard_node_id, active_nodes))
                .map(|opt| opt.option_id.clone())
                .collect()
        };

        WeaponTrainingSnapshot {
            group_bonuses,
            highest_bonus,
            active_awt_options,
            global_delta: wt_global_delta,
        }
    }
}

/// Resolved snapshot of staggered Weapon Training bonuses and active AWT options.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct WeaponTrainingSnapshot {
    pub group_bonuses: BTreeMap<String, i32>,
    pub highest_bonus: i32,
    pub active_awt_options: Vec<String>,
    pub global_delta: i32,
}

impl WeaponTrainingSnapshot {
    pub fn bonus_for(&self, group_id: &str) -> Option<i32> {
        self.group_bonuses.get(group_id).copied()
    }
}

// ---------------------------------------------------------------------------
// Semantic ScalingTrackId Evaluator
// ---------------------------------------------------------------------------

/// One advancement-frame contribution `rate_{t,s}` toward a [`ScalingTrackId`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TrackFrameContribution {
    /// Character advancement frame index `t` (e.g., level `1..=20`).
    pub frame_index: u32,
    pub source_id: String,
    /// Advancement rate contributed by `source_id` on frame `t` (e.g. `1`, `1/2`).
    pub rate: Rational,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guard_node_id: Option<String>,
}

impl TrackFrameContribution {
    pub fn new(frame_index: u32, source_id: impl Into<String>, rate: Rational) -> Self {
        Self {
            frame_index,
            source_id: source_id.into(),
            rate,
            guard_node_id: None,
        }
    }
}

/// Whether a scaling track boost is clamped by `character_hd` (*Boon Companion*,
/// *Magical Knack*) or uncapped (*Orange Prism Ioun Stone*, *Bead of Karma*).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackBoostKind {
    /// Clamped by `character_hd` via `max(raw, min(character_hd, raw + hd_capped_boost))`.
    HdCapped,
    /// Added strictly outside the `character_hd` clamp.
    Uncapped,
}

/// A boost targeting a semantic [`ScalingTrackId`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TrackBoost {
    pub source_id: String,
    pub label: String,
    pub amount: Rational,
    pub kind: TrackBoostKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guard_node_id: Option<String>,
}

impl TrackBoost {
    pub fn hd_capped(
        source_id: impl Into<String>,
        label: impl Into<String>,
        amount: Rational,
    ) -> Self {
        Self {
            source_id: source_id.into(),
            label: label.into(),
            amount,
            kind: TrackBoostKind::HdCapped,
            guard_node_id: None,
        }
    }

    pub fn uncapped(
        source_id: impl Into<String>,
        label: impl Into<String>,
        amount: Rational,
    ) -> Self {
        Self {
            source_id: source_id.into(),
            label: label.into(),
            amount,
            kind: TrackBoostKind::Uncapped,
            guard_node_id: None,
        }
    }

    pub fn with_guard(mut self, node_id: impl Into<String>) -> Self {
        self.guard_node_id = Some(node_id.into());
        self
    }
}

/// Complete specification of a semantic scaling track (`ScalingTrackId`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ScalingTrackSpec {
    pub track_id: ScalingTrackId,
    /// Constant startup offset (e.g., innate monster casting level, or Ranger `-3` pet offset).
    pub startup: Rational,
    /// Optional per-frame ceiling on `max_{s in Frame[t]} rate_{t,s}` (e.g. `Some(1)` for animal companion).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub per_frame_rate_cap: Option<Rational>,
    pub frame_contributions: Vec<TrackFrameContribution>,
    pub boosts: Vec<TrackBoost>,
}

impl ScalingTrackSpec {
    pub fn new(track_id: ScalingTrackId) -> Self {
        Self {
            track_id,
            startup: Rational::ZERO,
            per_frame_rate_cap: Some(Rational::ONE),
            frame_contributions: Vec::new(),
            boosts: Vec::new(),
        }
    }

    pub fn with_startup(mut self, startup: Rational) -> Self {
        self.startup = startup;
        self
    }

    pub fn with_per_frame_cap(mut self, cap: Option<Rational>) -> Self {
        self.per_frame_rate_cap = cap;
        self
    }

    pub fn add_frame_rate(
        &mut self,
        frame_index: u32,
        source_id: impl Into<String>,
        rate: Rational,
    ) {
        self.frame_contributions
            .push(TrackFrameContribution::new(frame_index, source_id, rate));
    }

    pub fn add_boost(&mut self, boost: TrackBoost) {
        self.boosts.push(boost);
    }

    /// Evaluate this track using per-frame `max` coalescing and the Ur-Priest-safe HD clamp:
    /// `raw = sum_t max_{s in Frame[t]} rate_{t,s} + startup`
    /// `eff = max(raw, min(character_hd, raw + hd_capped_boost)) + uncapped_bonus`.
    pub fn evaluate(
        &self,
        extra_boosts: &[TrackBoost],
        character_hd: Rational,
        active_nodes: &BTreeSet<String>,
    ) -> ScalingTrackSnapshot {
        let mut by_frame: BTreeMap<u32, Vec<Rational>> = BTreeMap::new();
        for contrib in &self.frame_contributions {
            if is_guard_satisfied(&contrib.guard_node_id, active_nodes) {
                by_frame
                    .entry(contrib.frame_index)
                    .or_default()
                    .push(contrib.rate);
            }
        }

        let mut hd_capped_boost = Rational::ZERO;
        let mut uncapped_bonus = Rational::ZERO;
        for boost in self.boosts.iter().chain(extra_boosts.iter()) {
            if !is_guard_satisfied(&boost.guard_node_id, active_nodes) {
                continue;
            }
            match boost.kind {
                TrackBoostKind::HdCapped => {
                    if let Some(sum) = hd_capped_boost.checked_add(boost.amount) {
                        hd_capped_boost = sum;
                    }
                }
                TrackBoostKind::Uncapped => {
                    if let Some(sum) = uncapped_bonus.checked_add(boost.amount) {
                        uncapped_bonus = sum;
                    }
                }
            }
        }

        let formula = ScalingTrackFormula::new(
            self.startup,
            self.per_frame_rate_cap,
            hd_capped_boost,
            uncapped_bonus,
        );
        let slices: Vec<&[Rational]> = by_frame.values().map(Vec::as_slice).collect();
        let raw_level = formula.raw_level(&slices);
        let effective_level = ScalingTrackFormula::effective_level(
            raw_level,
            character_hd,
            hd_capped_boost,
            uncapped_bonus,
        );
        let floored = effective_level.floor();
        let effective_floor = if floored > i64::from(i32::MAX) {
            i32::MAX
        } else if floored < i64::from(i32::MIN) {
            i32::MIN
        } else {
            floored as i32
        };

        ScalingTrackSnapshot {
            track_id: self.track_id.clone(),
            raw_level,
            hd_capped_boost,
            uncapped_bonus,
            effective_level,
            effective_floor,
        }
    }
}

/// Resolved snapshot of a single semantic [`ScalingTrackId`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ScalingTrackSnapshot {
    pub track_id: ScalingTrackId,
    pub raw_level: Rational,
    pub hd_capped_boost: Rational,
    pub uncapped_bonus: Rational,
    pub effective_level: Rational,
    pub effective_floor: i32,
}

fn is_guard_satisfied(guard_node_id: &Option<String>, active_nodes: &BTreeSet<String>) -> bool {
    match guard_node_id {
        Some(id) => active_nodes.contains(id),
        None => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn staggered_weapon_training_with_gloves_of_dueling_and_awt() {
        // Fighter 17:
        // L5 heavy_blades, L9 bows, L13 AWT (Armed Bravery, still grants L13 tick!), L17 close
        let spec = WeaponTrainingSpec {
            groups: vec![
                WeaponTrainingGroup::new("heavy_blades", 5),
                WeaponTrainingGroup::new("bows", 9),
                WeaponTrainingGroup::new("polearms", 13),
                WeaponTrainingGroup::new("close", 17),
            ],
            bonus_ticks: vec![
                WeaponTrainingTick::new(9),
                WeaponTrainingTick::new(13),
                WeaponTrainingTick::new(17),
            ],
            awt_options: vec![AdvancedWeaponTrainingOption::new(
                "awt:armed_bravery",
                "Armed Bravery",
                13,
            )],
        };

        let active = BTreeSet::new();
        // Base without Gloves of Dueling: +4 / +3 / +2 / +1
        let base = spec.evaluate(0, &active);
        assert_eq!(base.bonus_for("heavy_blades"), Some(4));
        assert_eq!(base.bonus_for("bows"), Some(3));
        assert_eq!(base.bonus_for("polearms"), Some(2));
        assert_eq!(base.bonus_for("close"), Some(1));
        assert_eq!(base.highest_bonus, 4);
        assert_eq!(base.active_awt_options, vec!["awt:armed_bravery"]);

        // With Gloves of Dueling (channel wt.global_delta = +2): +6 / +5 / +4 / +3
        let gloves = spec.evaluate(2, &active);
        assert_eq!(gloves.bonus_for("heavy_blades"), Some(6));
        assert_eq!(gloves.bonus_for("bows"), Some(5));
        assert_eq!(gloves.bonus_for("polearms"), Some(4));
        assert_eq!(gloves.bonus_for("close"), Some(3));
        assert_eq!(gloves.highest_bonus, 6);

        // Character with NO weapon groups never gets phantom WT from Gloves of Dueling
        let empty = WeaponTrainingSpec::default().evaluate(2, &active);
        assert_eq!(empty.highest_bonus, 0);
        assert!(empty.group_bonuses.is_empty());
    }

    #[test]
    fn scaling_track_kills_double_pet_bug_and_handles_split_magic_and_ur_priest() {
        let active = BTreeSet::new();

        // 1. Sacred Huntsmaster + Ravener Hunter (5 levels): both contribute rate=1 on every frame
        // Per-frame max coalescing yields 1xLvl = 5, NEVER 2xLvl = 10!
        let mut pet_track = ScalingTrackSpec::new(ScalingTrackId::new("track.animal_companion"));
        for lvl in 1..=5 {
            pet_track.add_frame_rate(lvl, "archetype:sacred_huntsmaster", Rational::ONE);
            pet_track.add_frame_rate(lvl, "archetype:ravener_hunter", Rational::ONE);
        }
        let pet_snap = pet_track.evaluate(&[], Rational::from_integer(5), &active);
        assert_eq!(pet_snap.raw_level, Rational::from_integer(5));
        assert_eq!(pet_snap.effective_level, Rational::from_integer(5));
        assert_eq!(pet_snap.effective_floor, 5);

        // 2. Fighter 1 / Wizard 4 (HD 5) with Magical Knack (+2 HD-capped CL) + Orange Prism (+1 uncapped CL)
        // table_level stays 4 while caster_level becomes max(4, min(5, 4 + 2)) + 1 = 6!
        let mut wiz_table = ScalingTrackSpec::new(ScalingTrackId::magic_table_level("wizard"));
        let mut wiz_cl = ScalingTrackSpec::new(ScalingTrackId::magic_caster_level("wizard"));
        for lvl in 2..=5 {
            wiz_table.add_frame_rate(lvl, "class:wizard", Rational::ONE);
            wiz_cl.add_frame_rate(lvl, "class:wizard", Rational::ONE);
        }
        wiz_cl.add_boost(TrackBoost::hd_capped(
            "trait:magical_knack",
            "Magical Knack",
            Rational::from_integer(2),
        ));
        wiz_cl.add_boost(TrackBoost::uncapped(
            "item:orange_prism",
            "Orange Prism Ioun Stone",
            Rational::ONE,
        ));
        let hd5 = Rational::from_integer(5);
        assert_eq!(wiz_table.evaluate(&[], hd5, &active).effective_floor, 4);
        assert_eq!(wiz_cl.evaluate(&[], hd5, &active).effective_floor, 6);

        // 3. Innate / Ur-Priest caster with raw = 12 on character_hd = 8:
        // HD-capped Magical Knack (+2) must NOT truncate raw (12) down to HD (8)!
        // Uncapped Orange Prism (+1) pushes effective CL to 13!
        let mut ur_priest = ScalingTrackSpec::new(ScalingTrackId::magic_caster_level("ur_priest"))
            .with_startup(Rational::from_integer(12))
            .with_per_frame_cap(None);
        ur_priest.add_boost(TrackBoost::hd_capped(
            "trait:magical_knack",
            "Magical Knack",
            Rational::from_integer(2),
        ));
        let ur_snap = ur_priest.evaluate(
            &[TrackBoost::uncapped(
                "item:orange_prism",
                "Orange Prism",
                Rational::ONE,
            )],
            Rational::from_integer(8),
            &active,
        );
        assert_eq!(ur_snap.raw_level, Rational::from_integer(12));
        assert_eq!(ur_snap.effective_level, Rational::from_integer(13));
        assert_eq!(ur_snap.effective_floor, 13);
    }
}
