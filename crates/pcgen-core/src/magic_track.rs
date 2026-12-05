//! First-class `MagicTrackIR`, `PrepModel`, `SpontaneousConversionRule`,
//! `SlotPoolKind::{General, Restricted}`, and `WeaponChannelAdapter`.
//!
//! Eliminates linked-spellbook glue by representing prepared, spontaneous,
//! Arcanist-hybrid (*Quick Study* + *Metamixing*), and point/focus-pool magic
//! tracks uniformly in `pcgen-core`.

use crate::abstract_values::D20Mult;
use crate::coords::{ScalingTrackId, SlotPath};
pub use crate::slot_algebra::{MagicPowerSource, MagicTrackSpec, PrepModel};
use crate::weapon_modes::AttackDelivery;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Spell slot pool restriction category controlling spontaneous conversion eligibility.
///
/// - [`SlotPoolKind::General`]: standard class spell slots eligible for spontaneous conversion.
/// - [`SlotPoolKind::Restricted`]: bonus Domain or Specialist School slots blocked from
///   general spontaneous conversion (Cleric Cure/Inflict, Druid SNA, *Greater Spell Specialization*).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum SlotPoolKind {
    #[default]
    General,
    Restricted,
}

impl From<crate::slot_algebra::SlotPoolKind> for SlotPoolKind {
    fn from(kind: crate::slot_algebra::SlotPoolKind) -> Self {
        match kind {
            crate::slot_algebra::SlotPoolKind::Standard => Self::General,
            crate::slot_algebra::SlotPoolKind::Restricted => Self::Restricted,
        }
    }
}

impl From<SlotPoolKind> for crate::slot_algebra::SlotPoolKind {
    fn from(kind: SlotPoolKind) -> Self {
        match kind {
            SlotPoolKind::General => Self::Standard,
            SlotPoolKind::Restricted => Self::Restricted,
        }
    }
}

/// Declarative spontaneous spell conversion rule attached to a [`MagicTrackIR`].
///
/// Covers Cleric *Spontaneous Cure/Inflict*, Druid *Summon Nature's Ally*,
/// *Greater Spell Specialization*, and Skald *Spell Kenning*, enforcing
/// [`SlotPoolKind::Restricted`] isolation against Domain/Specialist slots.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SpontaneousConversionRule {
    pub id: String,
    pub label: String,
    pub target_family: String,
    #[serde(default)]
    pub eligible_pool: SlotPoolKind,
    #[serde(default = "default_min_spell_level")]
    pub min_spell_level: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_spell_level: Option<u32>,
    #[serde(default = "default_true")]
    pub requires_matching_slot_level: bool,
}

const fn default_min_spell_level() -> u32 {
    1
}

const fn default_true() -> bool {
    true
}

impl SpontaneousConversionRule {
    pub fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        target_family: impl Into<String>,
        eligible_pool: SlotPoolKind,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            target_family: target_family.into(),
            eligible_pool,
            min_spell_level: 1,
            max_spell_level: None,
            requires_matching_slot_level: true,
        }
    }

    /// True if a slot from `source_pool` at `slot_level` may be spontaneously
    /// converted to cast a target spell of `target_spell_level`.
    pub const fn can_convert(
        &self,
        source_pool: SlotPoolKind,
        slot_level: u32,
        target_spell_level: u32,
    ) -> bool {
        if matches!(
            (self.eligible_pool, source_pool),
            (SlotPoolKind::General, SlotPoolKind::Restricted)
                | (SlotPoolKind::Restricted, SlotPoolKind::General)
        ) {
            return false;
        }
        if target_spell_level < self.min_spell_level {
            return false;
        }
        if let Some(max_lvl) = self.max_spell_level {
            if target_spell_level > max_lvl {
                return false;
            }
        }
        if self.requires_matching_slot_level {
            slot_level >= target_spell_level
        } else {
            slot_level > 0
        }
    }
}

impl From<&crate::slot_algebra::SpontaneousConversionRule> for SpontaneousConversionRule {
    fn from(rule: &crate::slot_algebra::SpontaneousConversionRule) -> Self {
        Self::new(
            rule.id.clone(),
            rule.id.clone(),
            rule.target_family.clone(),
            SlotPoolKind::from(rule.allowed_pool),
        )
    }
}

/// Validation result for Arcanist *Metamixing* / *Quick Study* hybrid casting laws.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MetamixingLegality {
    pub legal: bool,
    pub increases_casting_time: bool,
    pub reason: Option<String>,
}

/// Evaluates the exact Arcanist *Metamixing* invariant:
/// `M_prep != empty && M_cast != empty && (M_prep ∩ M_cast == empty)` with zero casting-time bump.
pub fn check_metamixing_legality(
    prep_metamagic: &BTreeSet<String>,
    cast_metamagic: &BTreeSet<String>,
    has_metamixing: bool,
) -> MetamixingLegality {
    if prep_metamagic.is_empty() && cast_metamagic.is_empty() {
        return MetamixingLegality {
            legal: true,
            increases_casting_time: false,
            reason: None,
        };
    }
    if cast_metamagic.is_empty() {
        return MetamixingLegality {
            legal: true,
            increases_casting_time: false,
            reason: None,
        };
    }
    let overlap: Vec<&str> = prep_metamagic
        .intersection(cast_metamagic)
        .map(String::as_str)
        .collect();
    if !overlap.is_empty() {
        return MetamixingLegality {
            legal: false,
            increases_casting_time: false,
            reason: Some(format!(
                "duplicate metamagic applied at both preparation and casting: {}",
                overlap.join(", ")
            )),
        };
    }
    if !prep_metamagic.is_empty() && !has_metamixing {
        return MetamixingLegality {
            legal: false,
            increases_casting_time: true,
            reason: Some(
                "combining prepared and spontaneous metamagic on an ArcanistHybrid track requires Metamixing"
                    .to_string(),
            ),
        };
    }
    MetamixingLegality {
        legal: true,
        increases_casting_time: !has_metamixing,
        reason: None,
    }
}

/// Declarative adapter connecting a [`MagicTrackIR`] to weapon-delivery channeling
/// (Magus *Spellstrike*, Duskblade *Arcane Channeling*, Eldritch Archer *Ranged Spellstrike*).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct WeaponChannelAdapter {
    pub id: String,
    pub label: String,
    /// Legal weapon attack deliveries (e.g. `[Melee]` for *Spellstrike*, `[Thrown, Projectile]` for *Eldritch Archer*).
    pub allowed_deliveries: BTreeSet<AttackDelivery>,
    /// True when the channeled spell must be a touch/ranged-touch spell.
    #[serde(default = "default_true")]
    pub requires_touch_spell: bool,
    /// True when a single spell may discharge across a full attack (e.g. Duskblade 13).
    #[serde(default)]
    pub allows_full_attack_channel: bool,
    /// True when spell critical threat follows the weapon's threat range (Magus *Spellstrike*).
    #[serde(default = "default_true")]
    pub inherits_weapon_crit_threat: bool,
    /// Critical multiplier applied to spell damage on a confirmed weapon crit (default `x2`).
    #[serde(default = "default_spell_crit_mult")]
    pub spell_crit_multiplier: D20Mult,
    /// Minimum class/track level required to unlock this adapter.
    #[serde(default = "default_min_spell_level")]
    pub unlocks_at_level: u32,
}

const fn default_spell_crit_mult() -> D20Mult {
    D20Mult::DOUBLE
}

impl WeaponChannelAdapter {
    /// Canonical melee *Spellstrike* / *Arcane Channeling* adapter.
    pub fn melee_spellstrike(id: impl Into<String>, label: impl Into<String>, level: u32) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            allowed_deliveries: BTreeSet::from([AttackDelivery::Melee]),
            requires_touch_spell: true,
            allows_full_attack_channel: false,
            inherits_weapon_crit_threat: true,
            spell_crit_multiplier: D20Mult::DOUBLE,
            unlocks_at_level: level,
        }
    }

    /// Canonical ranged *Eldritch Archer* spellstrike adapter (`Thrown` + `Projectile`).
    pub fn ranged_spellstrike(id: impl Into<String>, label: impl Into<String>, level: u32) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            allowed_deliveries: BTreeSet::from([
                AttackDelivery::Thrown,
                AttackDelivery::Projectile,
            ]),
            requires_touch_spell: false,
            allows_full_attack_channel: false,
            inherits_weapon_crit_threat: true,
            spell_crit_multiplier: D20Mult::DOUBLE,
            unlocks_at_level: level,
        }
    }

    /// True if this adapter allows channeling a spell through `delivery` at `track_level`.
    pub fn can_channel(&self, delivery: AttackDelivery, is_touch: bool, track_level: u32) -> bool {
        track_level >= self.unlocks_at_level
            && self.allowed_deliveries.contains(&delivery)
            && (!self.requires_touch_spell || is_touch)
    }
}

/// Complete domain IR for one character/class magic track.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MagicTrackIR {
    pub track_key: String,
    pub slot_path: SlotPath,
    pub power_source: MagicPowerSource,
    pub prep_model: PrepModel,
    pub casting_ability: String,
    pub spell_list_id: String,
    pub max_spell_level: u32,
    pub table_level_track: ScalingTrackId,
    pub caster_level_track: ScalingTrackId,
    /// Per-pool daily slot counts keyed by `(SlotPoolKind -> spell_level -> count)`.
    #[serde(default)]
    pub slot_pools: BTreeMap<SlotPoolKind, BTreeMap<u32, u32>>,
    #[serde(default)]
    pub spontaneous_conversions: Vec<SpontaneousConversionRule>,
    #[serde(default)]
    pub weapon_channel_adapters: Vec<WeaponChannelAdapter>,
    #[serde(default)]
    pub supports_quick_study: bool,
    #[serde(default)]
    pub supports_metamixing: bool,
    #[serde(default)]
    pub armored_casting_tags: BTreeSet<String>,
}

impl MagicTrackIR {
    /// Lift a [`SlotTree`](crate::slot_algebra::SlotTree) [`MagicTrackSpec`] into a full [`MagicTrackIR`].
    pub fn from_spec(slot_path: SlotPath, spec: &MagicTrackSpec) -> Self {
        let mut slot_pools = BTreeMap::new();
        if let PrepModel::ArcanistHybrid { cast_slots, .. } = &spec.prep_model {
            slot_pools.insert(SlotPoolKind::General, cast_slots.clone());
        }
        Self {
            track_key: spec.track_key.clone(),
            slot_path,
            power_source: spec.power_source,
            prep_model: spec.prep_model.clone(),
            casting_ability: spec.casting_ability.clone(),
            spell_list_id: spec.spell_list_id.clone(),
            max_spell_level: spec.max_spell_level,
            table_level_track: spec.table_level_track.clone(),
            caster_level_track: spec.caster_level_track.clone(),
            slot_pools,
            spontaneous_conversions: spec
                .spontaneous_conversions
                .iter()
                .map(SpontaneousConversionRule::from)
                .collect(),
            weapon_channel_adapters: Vec::new(),
            supports_quick_study: false,
            supports_metamixing: false,
            armored_casting_tags: spec.armored_casting_tags.clone(),
        }
    }

    /// Project this [`MagicTrackIR`] back to a [`SlotPayload::MagicTrack`](crate::slot_algebra::SlotPayload) spec.
    pub fn to_spec(&self) -> MagicTrackSpec {
        let mut spec = MagicTrackSpec::new(
            self.track_key.clone(),
            self.power_source,
            self.prep_model.clone(),
            self.casting_ability.clone(),
            self.spell_list_id.clone(),
            self.max_spell_level,
        );
        spec.table_level_track = self.table_level_track.clone();
        spec.caster_level_track = self.caster_level_track.clone();
        spec.spontaneous_conversions = self
            .spontaneous_conversions
            .iter()
            .map(|rule| crate::slot_algebra::SpontaneousConversionRule {
                id: rule.id.clone(),
                target_family: rule.target_family.clone(),
                allowed_pool: crate::slot_algebra::SlotPoolKind::from(rule.eligible_pool),
            })
            .collect();
        spec.armored_casting_tags = self.armored_casting_tags.clone();
        spec
    }

    /// True if `source_pool` at `slot_level` can convert to `target_family` (`target_spell_level`).
    pub fn allows_spontaneous_conversion(
        &self,
        target_family: &str,
        source_pool: SlotPoolKind,
        slot_level: u32,
        target_spell_level: u32,
    ) -> bool {
        self.spontaneous_conversions.iter().any(|rule| {
            rule.target_family.eq_ignore_ascii_case(target_family)
                && rule.can_convert(source_pool, slot_level, target_spell_level)
        })
    }

    /// Check *Metamixing* legality on this track.
    pub fn evaluate_metamixing(
        &self,
        prep_metamagic: &BTreeSet<String>,
        cast_metamagic: &BTreeSet<String>,
    ) -> MetamixingLegality {
        check_metamixing_legality(prep_metamagic, cast_metamagic, self.supports_metamixing)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spontaneous_conversion_blocks_restricted_domain_and_school_slots() {
        let cure_rule = SpontaneousConversionRule::new(
            "cleric_cure",
            "Spontaneous Cure",
            "cure",
            SlotPoolKind::General,
        );
        assert!(cure_rule.can_convert(SlotPoolKind::General, 3, 2));
        assert!(!cure_rule.can_convert(SlotPoolKind::Restricted, 3, 2));
        assert!(!cure_rule.can_convert(SlotPoolKind::General, 1, 2));
    }

    #[test]
    fn arcanist_hybrid_metamixing_and_weapon_channel_adapter_laws() {
        let spec = MagicTrackSpec::new(
            "arcanist",
            MagicPowerSource::Arcane,
            PrepModel::ArcanistHybrid {
                prep_distinct_slots: BTreeMap::from([(1, 3), (2, 2)]),
                cast_slots: BTreeMap::from([(1, 4), (2, 3)]),
            },
            "INT",
            "wizard",
            9,
        );
        let mut ir = MagicTrackIR::from_spec(SlotPath::new("features.arcanist.magic"), &spec);
        ir.supports_quick_study = true;
        ir.supports_metamixing = true;

        let prep = BTreeSet::from(["empower".to_string()]);
        let cast_disjoint = BTreeSet::from(["silent".to_string()]);
        let cast_overlap = BTreeSet::from(["empower".to_string()]);

        let ok = ir.evaluate_metamixing(&prep, &cast_disjoint);
        assert!(ok.legal);
        assert!(!ok.increases_casting_time);

        let dup = ir.evaluate_metamixing(&prep, &cast_overlap);
        assert!(!dup.legal);

        // Without Metamixing, mixing prep + cast metamagic is rejected.
        ir.supports_metamixing = false;
        let denied = ir.evaluate_metamixing(&prep, &cast_disjoint);
        assert!(!denied.legal);

        // WeaponChannelAdapter distinguishes melee vs ranged spellstrike cleanly.
        let melee = WeaponChannelAdapter::melee_spellstrike("magus_spellstrike", "Spellstrike", 2);
        assert!(melee.can_channel(AttackDelivery::Melee, true, 2));
        assert!(!melee.can_channel(AttackDelivery::Melee, true, 1));
        assert!(!melee.can_channel(AttackDelivery::Thrown, true, 5));
        assert!(!melee.can_channel(AttackDelivery::Melee, false, 5));

        let ranged =
            WeaponChannelAdapter::ranged_spellstrike("eldritch_archer", "Ranged Spellstrike", 2);
        assert!(ranged.can_channel(AttackDelivery::Projectile, false, 2));
        assert!(ranged.can_channel(AttackDelivery::Thrown, false, 2));
        assert!(!ranged.can_channel(AttackDelivery::Melee, true, 2));
    }
}
