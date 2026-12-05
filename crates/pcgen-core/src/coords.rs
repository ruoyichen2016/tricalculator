//! Interned opaque symbol identifiers and 2D `(h, c)` skill coordinates.
//!
//! All domain symbols that may be defined either in core tabletop data or in
//! opt-in external extension packs are represented as opaque string newtypes
//! rather than closed Rust enums so external symbols deserialize losslessly.

use crate::extensions::is_external_symbol;
use crate::rational::Rational;
use serde::{Deserialize, Serialize};
use std::borrow::Borrow;
use std::fmt;

macro_rules! define_symbol_id {
    (
        $(#[$meta:meta])*
        $name:ident
    ) => {
        $(#[$meta])*
        #[derive(
            Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
        )]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            pub fn new(id: impl Into<String>) -> Self {
                Self(id.into())
            }

            pub fn as_str(&self) -> &str {
                self.0.as_str()
            }

            pub fn into_inner(self) -> String {
                self.0
            }

            pub fn is_empty(&self) -> bool {
                self.0.is_empty()
            }

            /// True if this identifier belongs to an external extension pack namespace.
            pub fn is_external(&self) -> bool {
                is_external_symbol(self.as_str())
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(self.as_str())
            }
        }

        impl AsRef<str> for $name {
            fn as_ref(&self) -> &str {
                self.as_str()
            }
        }

        impl Borrow<str> for $name {
            fn borrow(&self) -> &str {
                self.as_str()
            }
        }

        impl From<String> for $name {
            fn from(value: String) -> Self {
                Self(value)
            }
        }

        impl From<&str> for $name {
            fn from(value: &str) -> Self {
                Self(value.to_string())
            }
        }
    };
}

define_symbol_id!(
    /// Opaque identifier for an 8-axis [`crate::rule_lens::RuleLens`] preset.
    LensId
);

define_symbol_id!(
    /// Opaque identifier for a [`crate::facet_mask::CutSpec`] skill partition.
    CutId
);

define_symbol_id!(
    /// Hierarchical slot path inside a class or character `SlotTree`
    /// (partitioned into `chassis.*` and `features.*`).
    SlotPath
);

impl SlotPath {
    /// True if this path belongs to the `chassis.*` partition (HD, BAB, saves, skills).
    pub fn is_chassis(&self) -> bool {
        self.as_str().starts_with("chassis.")
    }

    /// True if this path belongs to the `features.*` partition (class features, scaling tracks).
    pub fn is_feature(&self) -> bool {
        self.as_str().starts_with("features.")
    }
}

define_symbol_id!(
    /// Opaque StatDAG channel identifier (e.g. `combat.ac.natural`, `save.fort`).
    ChannelId
);

define_symbol_id!(
    /// Semantic scaling track identifier (e.g. domains, bloodlines, animal companions,
    /// `track.magic.<class>.table_level`, `track.magic.<class>.caster_level`).
    ScalingTrackId
);

impl ScalingTrackId {
    /// Canonical scaling track for a spellcasting class's spell-slot/table progression level.
    pub fn magic_table_level(class_key: &str) -> Self {
        Self(format!("track.magic.{class_key}.table_level"))
    }

    /// Canonical scaling track for a spellcasting class's caster level.
    pub fn magic_caster_level(class_key: &str) -> Self {
        Self(format!("track.magic.{class_key}.caster_level"))
    }
}

define_symbol_id!(
    /// Opaque class family identifier for favored class and stacking queries.
    ClassFamilyId
);

define_symbol_id!(
    /// Opaque favored class bonus option identifier (e.g. `hp`, `skill_point`, racial options).
    FcbOptionId
);

define_symbol_id!(
    /// Stable source key identifying an active aura projector for consent and stacking.
    AuraSourceKey
);

define_symbol_id!(
    /// Opaque identifier for an external declarative extension pack.
    ExtensionPackId
);

/// Monotonic lease identifier for encounter-timed dynamic bindings
/// (e.g. Brawler *Martial Flexibility* chains, swift-action combat leases).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct LeaseId(pub u64);

impl LeaseId {
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn as_u64(self) -> u64 {
        self.0
    }

    /// Return the next strictly greater monotonic lease ID, or `None` on overflow.
    pub const fn next(self) -> Option<Self> {
        match self.0.checked_add(1) {
            Some(next) => Some(Self(next)),
            None => None,
        }
    }
}

impl fmt::Display for LeaseId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "lease:{}", self.0)
    }
}

impl From<u64> for LeaseId {
    fn from(value: u64) -> Self {
        Self(value)
    }
}

/// Edition-invariant 2D skill coordinate `(h, c)`.
///
/// Separates the level-1 head-start / class-skill mastery component `h` (`0..=3`)
/// from the per-level progression component `c` so 3.5e quadruple-first-level ranks
/// and Pathfinder 1e class-skill mastery project losslessly (`pi_d o Lift_d == id_d`)
/// under the universal roll law `floor(h + c)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct SkillCoord {
    /// Head-start / mastery component (`h` in `[0, 3]`).
    pub h: Rational,
    /// Core per-level rank component (`c`).
    pub c: Rational,
}

impl SkillCoord {
    pub const ZERO: Self = Self {
        h: Rational::ZERO,
        c: Rational::ZERO,
    };

    pub const fn new(h: Rational, c: Rational) -> Self {
        Self { h, c }
    }

    /// Lift a 3.5e skill rank count `r` into 2D `(h, c)` coordinates:
    /// `h = clamp(r - 1, 0, 3)`, `c = r - h`.
    pub fn lift_35(r: Rational) -> Self {
        let zero = Rational::ZERO;
        let one = Rational::ONE;
        let three = Rational::from_integer(3);
        let four = Rational::from_integer(4);

        let h = if r <= one {
            zero
        } else if r >= four {
            three
        } else {
            match r.checked_sub(one) {
                Some(delta) => delta,
                None => zero,
            }
        };
        let c = match r.checked_sub(h) {
            Some(rem) => rem,
            None => r,
        };
        Self { h, c }
    }

    /// Lift a PF1 skill rank count `r` into 2D `(h, c)` coordinates:
    /// `h = 0` if `r <= 1`, else `3`; `c = r`.
    pub fn lift_pf1(r: Rational) -> Self {
        let h = if r <= Rational::ONE {
            Rational::ZERO
        } else {
            Rational::from_integer(3)
        };
        Self { h, c: r }
    }

    /// Lift a runtime PF1 purchased rank count with explicit class-skill status:
    /// grants `h = 3` when `is_class_skill && ranks >= 1`, else `h = 0`.
    pub fn from_pf1_trained(ranks: Rational, is_class_skill: bool) -> Self {
        let h = if is_class_skill && ranks >= Rational::ONE {
            Rational::from_integer(3)
        } else {
            Rational::ZERO
        };
        Self { h, c: ranks }
    }

    /// Project back to 3.5e total ranks (`h + c`), saturating cleanly on overflow.
    pub fn project_35(self) -> Rational {
        match self.h.checked_add(self.c) {
            Some(total) => total,
            None => Rational::from_integer(self.effective_rank_bonus()),
        }
    }

    /// Project back to PF1 rank count (`c`).
    pub const fn project_pf1(self) -> Rational {
        self.c
    }

    /// Universal skill rank contribution to a check: `floor(h + c)`.
    pub fn effective_rank_bonus(self) -> i64 {
        match self.h.checked_add(self.c) {
            Some(total) => total.floor(),
            None => self.h.floor().saturating_add(self.c.floor()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rat(n: i64, d: i64) -> Rational {
        match Rational::new(n, d) {
            Ok(v) => v,
            Err(err) => panic!("invalid test rational {n}/{d}: {err}"),
        }
    }

    #[test]
    fn skill_coord_lift_35_round_trips_and_effective_bonus() {
        let cases = [
            (rat(1, 2), rat(0, 1), rat(1, 2), 0),
            (rat(1, 1), rat(0, 1), rat(1, 1), 1),
            (rat(2, 1), rat(1, 1), rat(1, 1), 2),
            (rat(3, 1), rat(2, 1), rat(1, 1), 3),
            (rat(4, 1), rat(3, 1), rat(1, 1), 4),
            (rat(5, 1), rat(3, 1), rat(2, 1), 5),
            (rat(8, 1), rat(3, 1), rat(5, 1), 8),
        ];

        for (r, expected_h, expected_c, expected_bonus) in cases {
            let coord = SkillCoord::lift_35(r);
            assert_eq!(coord.h, expected_h, "lift_35({r}) h mismatch");
            assert_eq!(coord.c, expected_c, "lift_35({r}) c mismatch");
            assert_eq!(coord.project_35(), r, "pi_35(lift_35({r})) must equal {r}");
            assert_eq!(
                coord.effective_rank_bonus(),
                expected_bonus,
                "effective_rank_bonus mismatch for 3.5e rank {r}"
            );
        }
    }

    #[test]
    fn skill_coord_lift_pf1_round_trips_and_effective_bonus() {
        let cases = [
            (rat(1, 2), rat(0, 1), rat(1, 2), 0),
            (rat(1, 1), rat(0, 1), rat(1, 1), 1),
            (rat(2, 1), rat(3, 1), rat(2, 1), 5),
            (rat(3, 1), rat(3, 1), rat(3, 1), 6),
            (rat(4, 1), rat(3, 1), rat(4, 1), 7),
            (rat(5, 1), rat(3, 1), rat(5, 1), 8),
            (rat(8, 1), rat(3, 1), rat(8, 1), 11),
        ];

        for (r, expected_h, expected_c, expected_bonus) in cases {
            let coord = SkillCoord::lift_pf1(r);
            assert_eq!(coord.h, expected_h, "lift_pf1({r}) h mismatch");
            assert_eq!(coord.c, expected_c, "lift_pf1({r}) c mismatch");
            assert_eq!(
                coord.project_pf1(),
                r,
                "pi_pf1(lift_pf1({r})) must equal {r}"
            );
            assert_eq!(
                coord.effective_rank_bonus(),
                expected_bonus,
                "effective_rank_bonus mismatch for PF1 rank {r}"
            );
        }
    }

    #[test]
    fn skill_coord_cross_edition_alignment_matches_level_caps() {
        // 3.5e rank 1 ("trained") == PF1 rank 1
        assert_eq!(
            SkillCoord::lift_35(rat(1, 1)),
            SkillCoord::lift_pf1(rat(1, 1))
        );
        // 3.5e rank 5 (level 2 cap) == PF1 rank 2 (level 2 cap)
        assert_eq!(
            SkillCoord::lift_35(rat(5, 1)),
            SkillCoord::lift_pf1(rat(2, 1))
        );
        // 3.5e rank 8 (level 5 cap) == PF1 rank 5 (level 5 cap)
        assert_eq!(
            SkillCoord::lift_35(rat(8, 1)),
            SkillCoord::lift_pf1(rat(5, 1))
        );

        // Runtime PF1 class-skill mastery at 1 rank gives +4 total (h=3, c=1)
        let trained_cs = SkillCoord::from_pf1_trained(rat(1, 1), true);
        assert_eq!(trained_cs.effective_rank_bonus(), 4);
        assert_eq!(trained_cs.project_pf1(), rat(1, 1));
    }

    #[test]
    fn opaque_symbol_ids_preserve_strings_and_serde_transparent() {
        let lens = LensId::new("dnd35");
        let serialized = match serde_json::to_string(&lens) {
            Ok(s) => s,
            Err(err) => panic!("serialize LensId failed: {err}"),
        };
        assert_eq!(serialized, "\"dnd35\"");
        let decoded: LensId = match serde_json::from_str(&serialized) {
            Ok(v) => v,
            Err(err) => panic!("deserialize LensId failed: {err}"),
        };
        assert_eq!(decoded, lens);
        assert!(!decoded.is_external());

        let chassis = SlotPath::new("chassis.hit_die");
        assert!(chassis.is_chassis());
        assert!(!chassis.is_feature());
        let feature = SlotPath::new("features.smite_evil");
        assert!(feature.is_feature());
        assert!(!feature.is_chassis());

        let table_track = ScalingTrackId::magic_table_level("wizard");
        let cl_track = ScalingTrackId::magic_caster_level("wizard");
        assert_eq!(table_track.as_str(), "track.magic.wizard.table_level");
        assert_eq!(cl_track.as_str(), "track.magic.wizard.caster_level");
    }

    #[test]
    fn lease_id_is_monotonic_and_overflow_safe() {
        let first = LeaseId::new(1);
        assert_eq!(first.next(), Some(LeaseId::new(2)));
        assert_eq!(first.to_string(), "lease:1");
        assert_eq!(LeaseId::new(u64::MAX).next(), None);
    }
}
