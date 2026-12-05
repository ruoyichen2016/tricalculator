//! Exhaustive canonical fingerprint encoders for `decisions.rs`, `magic_track.rs`,
//! and `advancement.rs`.
//!
//! Zero `Debug` (`{:?}`) formatting is used anywhere in this module. Every struct
//! is destructured exhaustively and every enum is matched exhaustively so adding
//! any field or variant triggers a compile error until hashed.

use super::hasher::{canonical_enum, canonical_struct, CanonicalHash, FingerprintHasher};
use crate::advancement::{AdvancementFrame, AdvancementLane, LaneId};
use crate::decisions::{
    ActiveMagicTrackCandidate, DecisionBinding, DecisionRecord, DecisionValidationError, FcbChoice,
    FcbChoiceTarget, UnboundPolicy,
};
use crate::magic_track::{
    MagicTrackIR, MetamixingLegality, SlotPoolKind as MagicSlotPoolKind,
    SpontaneousConversionRule as MagicSpontaneousConversionRule, WeaponChannelAdapter,
};

// ---------------------------------------------------------------------------
// advancement.rs
// ---------------------------------------------------------------------------

impl CanonicalHash for LaneId {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        let Self(raw) = self;
        hasher.begin_struct("LaneId");
        hasher.write_str(raw);
        hasher.end_struct();
    }
}

canonical_struct!(AdvancementLane {
    lane_id,
    class_id,
    class_level,
    hit_points_gained,
    experience_gained,
    advances,
    archetype,
    substitution_level,
    subclass,
    deity,
    domains,
});

canonical_struct!(AdvancementFrame {
    character_level,
    lanes,
    frame_lens,
});

// ---------------------------------------------------------------------------
// decisions.rs
// ---------------------------------------------------------------------------

canonical_enum!(UnboundPolicy {
    Required,
    AllowUnboundNoOp,
});

canonical_enum!(DecisionBinding {
    unit: [UnboundNoOp],
    tuple: [Bound(value), BoundChain(chain)],
});

canonical_struct!(DecisionRecord {
    slot_path,
    owner_class_id,
    acquired_at_level,
    cadence,
    lease_id,
    binding,
    unbound_policy,
    distinct_from,
});

canonical_struct!(ActiveMagicTrackCandidate {
    track_key,
    power_source,
    max_accessible_spell_level,
});

canonical_enum!(DecisionValidationError {
    fields: [
        MissingRequiredBinding { slot_path },
        UnboundNoOpDisallowed { slot_path },
        DuplicateDistinctBinding {
            slot_path,
            peer_slot,
            value
        },
        MissingLeaseId { slot_path },
        ValueOutsideDomain { slot_path, value },
    ],
});

canonical_enum!(FcbChoiceTarget {
    tuple: [Channel(channel), DecisionBudget(slot_path)],
});

canonical_struct!(FcbChoice {
    character_level,
    class_family,
    option_id,
    slope,
    target,
});

// ---------------------------------------------------------------------------
// magic_track.rs
// ---------------------------------------------------------------------------

canonical_enum!(MagicSlotPoolKind {
    General,
    Restricted,
});

canonical_struct!(MagicSpontaneousConversionRule {
    id,
    label,
    target_family,
    eligible_pool,
    min_spell_level,
    max_spell_level,
    requires_matching_slot_level,
});

canonical_struct!(MetamixingLegality {
    legal,
    increases_casting_time,
    reason,
});

canonical_struct!(WeaponChannelAdapter {
    id,
    label,
    allowed_deliveries,
    requires_touch_spell,
    allows_full_attack_channel,
    inherits_weapon_crit_threat,
    spell_crit_multiplier,
    unlocks_at_level,
});

canonical_struct!(MagicTrackIR {
    track_key,
    slot_path,
    power_source,
    prep_model,
    casting_ability,
    spell_list_id,
    max_spell_level,
    table_level_track,
    caster_level_track,
    slot_pools,
    spontaneous_conversions,
    weapon_channel_adapters,
    supports_quick_study,
    supports_metamixing,
    armored_casting_tags,
});

// ---------------------------------------------------------------------------
// Public FingerprintHasher writers & standalone helpers
// ---------------------------------------------------------------------------

impl FingerprintHasher {
    pub fn write_advancement_frame(&mut self, value: &AdvancementFrame) {
        value.canonical_hash(self);
    }

    pub fn write_decision_record(&mut self, value: &DecisionRecord) {
        value.canonical_hash(self);
    }

    pub fn write_fcb_choice(&mut self, value: &FcbChoice) {
        value.canonical_hash(self);
    }

    pub fn write_magic_track_ir(&mut self, value: &MagicTrackIR) {
        value.canonical_hash(self);
    }

    pub fn write_weapon_channel_adapter(&mut self, value: &WeaponChannelAdapter) {
        value.canonical_hash(self);
    }
}

/// Deterministic canonical fingerprint of a [`DecisionRecord`].
pub fn decision_record_fingerprint(record: &DecisionRecord) -> String {
    let mut hasher = FingerprintHasher::new();
    hasher.write_tag("pcgen-rust/decisions/record");
    hasher.write_decision_record(record);
    hasher.finish()
}

/// Deterministic canonical fingerprint of an [`FcbChoice`].
pub fn fcb_choice_fingerprint(choice: &FcbChoice) -> String {
    let mut hasher = FingerprintHasher::new();
    hasher.write_tag("pcgen-rust/decisions/fcb-choice");
    hasher.write_fcb_choice(choice);
    hasher.finish()
}

/// Deterministic canonical fingerprint of a [`MagicTrackIR`].
pub fn magic_track_ir_fingerprint(track: &MagicTrackIR) -> String {
    let mut hasher = FingerprintHasher::new();
    hasher.write_tag("pcgen-rust/magic/track-ir");
    hasher.write_magic_track_ir(track);
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coords::{LeaseId, SlotPath};
    use crate::magic_track::{MagicPowerSource, MagicTrackSpec, PrepModel};
    use crate::rule_lens::RuleLens;
    use std::collections::BTreeSet;

    #[test]
    fn decision_fcb_magic_and_frame_fingerprints_are_deterministic_and_sensitive() {
        let rec_a = DecisionRecord::permanent("features.ki.power", 4, "barkskin");
        let rec_b = rec_a.clone().with_distinct_from("features.ki.power_alt");
        let rec_c = DecisionRecord::encounter_lease(
            "features.brawler.flex",
            6,
            LeaseId::new(1),
            vec!["power_attack".to_string(), "cleave".to_string()],
        );
        let digests = BTreeSet::from([
            decision_record_fingerprint(&rec_a),
            decision_record_fingerprint(&rec_b),
            decision_record_fingerprint(&rec_c),
        ]);
        assert_eq!(digests.len(), 3);
        assert_eq!(
            decision_record_fingerprint(&rec_a),
            decision_record_fingerprint(&rec_a)
        );

        let fcb_hp = FcbChoice::hit_point(1, "fighter");
        let fcb_sk = FcbChoice::skill_point(1, "fighter");
        assert_ne!(
            fcb_choice_fingerprint(&fcb_hp),
            fcb_choice_fingerprint(&fcb_sk)
        );

        let spec = MagicTrackSpec::new(
            "magus",
            MagicPowerSource::Arcane,
            PrepModel::SlotPrepared,
            "INT",
            "magus",
            6,
        );
        let ir1 = MagicTrackIR::from_spec(SlotPath::new("features.magus.magic"), &spec);
        let mut ir2 = ir1.clone();
        ir2.weapon_channel_adapters
            .push(WeaponChannelAdapter::melee_spellstrike(
                "spellstrike",
                "Spellstrike",
                2,
            ));
        assert_ne!(
            magic_track_ir_fingerprint(&ir1),
            magic_track_ir_fingerprint(&ir2)
        );

        let f1 = AdvancementFrame::single(1, "Fighter", 1, 10, 0);
        let f2 = f1.clone().with_frame_lens(RuleLens::pf1_core().frame);
        let mut h1 = FingerprintHasher::new();
        h1.write_advancement_frame(&f1);
        let mut h2 = FingerprintHasher::new();
        h2.write_advancement_frame(&f2);
        assert_ne!(h1.finish(), h2.finish());
    }
}
