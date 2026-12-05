//! 1-cycle `FacetMask(u64)` Boolean skill capability lattice and cut specifications.
//!
//! Encodes all canonical tabletop d20 (3.0e, 3.5e, PF1 Core, PF1 Unchained)
//! atomic skill micro-facets inside a `Copy` 64-bit bitmask. Any tabletop skill
//! cut — or any opt-in external cut loaded outside core — is simply a partition
//! of `FacetMask` unions plus parameterized open sub-tracks (`Craft`, `Perform`,
//! `Profession`, `Knowledge`).

use crate::coords::CutId;
use crate::rational::Rational;
use serde::{Deserialize, Serialize};
use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign};

/// 64-bit Boolean capability lattice over canonical tabletop d20 skill micro-facets.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct FacetMask(pub u64);

impl FacetMask {
    pub const EMPTY: Self = Self(0);

    // Canonical tabletop d20 atomic micro-facets (bits 0..=60; bits 61..=63 reserved).
    pub const APPRAISE: Self = Self(1u64 << 0);
    pub const AUTOHYPNOSIS: Self = Self(1u64 << 1);
    pub const BALANCE: Self = Self(1u64 << 2);
    pub const BLUFF: Self = Self(1u64 << 3);
    pub const CLIMB: Self = Self(1u64 << 4);
    pub const CONCENTRATION: Self = Self(1u64 << 5);
    pub const CRAFT: Self = Self(1u64 << 6);
    pub const DECIPHER_SCRIPT: Self = Self(1u64 << 7);
    pub const DIPLOMACY: Self = Self(1u64 << 8);
    pub const DISABLE_DEVICE: Self = Self(1u64 << 9);
    pub const DISGUISE: Self = Self(1u64 << 10);
    pub const ESCAPE_ARTIST: Self = Self(1u64 << 11);
    pub const FLY: Self = Self(1u64 << 12);
    pub const FORGERY: Self = Self(1u64 << 13);
    pub const GATHER_INFORMATION: Self = Self(1u64 << 14);
    pub const HANDLE_ANIMAL: Self = Self(1u64 << 15);
    pub const HEAL: Self = Self(1u64 << 16);
    pub const HIDE: Self = Self(1u64 << 17);
    pub const INTIMIDATE: Self = Self(1u64 << 18);
    pub const JUMP: Self = Self(1u64 << 19);
    pub const KNOWLEDGE_ARCANA: Self = Self(1u64 << 20);
    pub const KNOWLEDGE_DUNGEONEERING: Self = Self(1u64 << 21);
    pub const KNOWLEDGE_ENGINEERING: Self = Self(1u64 << 22);
    pub const KNOWLEDGE_GEOGRAPHY: Self = Self(1u64 << 23);
    pub const KNOWLEDGE_HISTORY: Self = Self(1u64 << 24);
    pub const KNOWLEDGE_LOCAL: Self = Self(1u64 << 25);
    pub const KNOWLEDGE_NATURE: Self = Self(1u64 << 26);
    pub const KNOWLEDGE_NOBILITY: Self = Self(1u64 << 27);
    pub const KNOWLEDGE_PLANES: Self = Self(1u64 << 28);
    pub const KNOWLEDGE_RELIGION: Self = Self(1u64 << 29);
    pub const KNOWLEDGE_PSIONICS: Self = Self(1u64 << 30);
    pub const SPEAK_LANGUAGE: Self = Self(1u64 << 31);
    pub const LISTEN: Self = Self(1u64 << 32);
    pub const MOVE_SILENTLY: Self = Self(1u64 << 33);
    pub const OPEN_LOCK: Self = Self(1u64 << 34);
    pub const PERFORM: Self = Self(1u64 << 35);
    pub const PROFESSION: Self = Self(1u64 << 36);
    pub const PSICRAFT: Self = Self(1u64 << 37);
    pub const RIDE: Self = Self(1u64 << 38);
    pub const SEARCH: Self = Self(1u64 << 39);
    pub const SENSE_MOTIVE: Self = Self(1u64 << 40);
    pub const SLEIGHT_OF_HAND: Self = Self(1u64 << 41);
    pub const SPELLCRAFT: Self = Self(1u64 << 42);
    pub const SPOT: Self = Self(1u64 << 43);
    pub const SURVIVAL: Self = Self(1u64 << 44);
    pub const SWIM: Self = Self(1u64 << 45);
    pub const TUMBLE: Self = Self(1u64 << 46);
    pub const USE_MAGIC_DEVICE: Self = Self(1u64 << 47);
    pub const USE_PSIONIC_DEVICE: Self = Self(1u64 << 48);
    pub const USE_ROPE: Self = Self(1u64 << 49);
    pub const INTUIT_DIRECTION: Self = Self(1u64 << 50);
    pub const ANIMAL_EMPATHY: Self = Self(1u64 << 51);
    pub const INNUENDO: Self = Self(1u64 << 52);
    pub const READ_LIPS: Self = Self(1u64 << 53);
    pub const SCRY: Self = Self(1u64 << 54);
    pub const ALCHEMY: Self = Self(1u64 << 55);
    pub const IAIJUTSU_FOCUS: Self = Self(1u64 << 56);
    pub const MARTIAL_LORE: Self = Self(1u64 << 57);
    pub const TRUESPEAK: Self = Self(1u64 << 58);
    pub const KNOWLEDGE_OTHER: Self = Self(1u64 << 59);
    pub const CONTROL_SHAPE: Self = Self(1u64 << 60);

    // Canonical tabletop composite unions (PF1 Core merged skills).
    pub const ACROBATICS: Self = Self(Self::BALANCE.0 | Self::JUMP.0 | Self::TUMBLE.0);
    pub const PERCEPTION: Self =
        Self(Self::LISTEN.0 | Self::SEARCH.0 | Self::SPOT.0 | Self::READ_LIPS.0);
    pub const STEALTH: Self = Self(Self::HIDE.0 | Self::MOVE_SILENTLY.0);
    pub const LINGUISTICS: Self =
        Self(Self::DECIPHER_SCRIPT.0 | Self::FORGERY.0 | Self::SPEAK_LANGUAGE.0);
    pub const PF1_DISABLE_DEVICE: Self = Self(Self::DISABLE_DEVICE.0 | Self::OPEN_LOCK.0);
    pub const PF1_DIPLOMACY: Self = Self(Self::DIPLOMACY.0 | Self::GATHER_INFORMATION.0);

    pub const fn from_bits(bits: u64) -> Self {
        Self(bits)
    }

    pub const fn bits(self) -> u64 {
        self.0
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub const fn count_ones(self) -> u32 {
        self.0.count_ones()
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

    /// Bit index `0..64` if this mask represents a single atomic micro-facet.
    pub const fn single_bit_index(self) -> Option<u32> {
        if self.0.count_ones() == 1 {
            Some(self.0.trailing_zeros())
        } else {
            None
        }
    }

    /// 1-cycle class-skill predicate: true iff at least one facet of `query`
    /// is granted as a class skill in `granted`.
    pub const fn is_class_skill(granted: Self, query: Self) -> bool {
        (granted.0 & query.0) != 0
    }

    /// Effective skill rank across all micro-facets in `query`: takes the maximum
    /// rank among the leaf bits set in `query` (returns `0` if `query` is empty).
    pub fn effective_rank(leaf_ranks: &[Rational; 64], query: Self) -> Rational {
        let mut bits = query.0;
        let mut best = Rational::ZERO;
        let mut seen = false;
        while bits != 0 {
            let idx = bits.trailing_zeros() as usize;
            bits &= bits - 1;
            let rank = leaf_ranks[idx];
            if !seen || rank > best {
                best = rank;
                seen = true;
            }
        }
        best
    }

    /// Effective skill rank from an arbitrary sequence of `(FacetMask, Rational)` entries,
    /// taking the maximum rank of any entry intersecting `query`.
    pub fn effective_rank_from_entries(
        entries: impl IntoIterator<Item = (Self, Rational)>,
        query: Self,
    ) -> Rational {
        if query.is_empty() {
            return Rational::ZERO;
        }
        let mut best = Rational::ZERO;
        let mut seen = false;
        for (mask, rank) in entries {
            if mask.intersects(query) && (!seen || rank > best) {
                best = rank;
                seen = true;
            }
        }
        best
    }

    /// 1-cycle modifier classification against a cut skill `query`:
    /// - `Disjoint` when `mod_mask & query == 0`;
    /// - `Unconditional` when `query != 0` and `query ⊆ mod_mask`;
    /// - `Situational(mod_mask & query)` when `mod_mask` covers only a proper subset of `query`
    ///   (e.g. *Ring of Jumping* `+5` on PF1 `Acrobatics` yields `Situational(JUMP)`).
    pub const fn classify_modifier(mod_mask: Self, query: Self) -> ModifierClassification {
        let overlap = mod_mask.0 & query.0;
        if overlap == 0 {
            ModifierClassification::Disjoint
        } else if overlap == query.0 {
            ModifierClassification::Unconditional
        } else {
            ModifierClassification::Situational(Self(overlap))
        }
    }

    /// Look up a canonical tabletop atomic micro-facet by snake_case identifier.
    pub fn from_canonical_name(name: &str) -> Option<Self> {
        let key = name.trim().to_ascii_lowercase();
        CANONICAL_FACETS
            .iter()
            .find(|&&(facet_name, _)| facet_name == key)
            .map(|&(_, mask)| mask)
    }

    /// Canonical snake_case identifier for a single atomic micro-facet bit index `0..64`.
    pub fn canonical_name_for_bit(bit: u32) -> Option<&'static str> {
        let target = 1u64.checked_shl(bit)?;
        CANONICAL_FACETS
            .iter()
            .find(|&&(_, mask)| mask.0 == target)
            .map(|&(name, _)| name)
    }

    /// Collect canonical names for every atomic bit set in this mask, in ascending bit order.
    pub fn canonical_names(self) -> Vec<&'static str> {
        let mut out = Vec::new();
        let mut bits = self.0;
        while bits != 0 {
            let bit = bits.trailing_zeros();
            bits &= bits - 1;
            if let Some(name) = Self::canonical_name_for_bit(bit) {
                out.push(name);
            }
        }
        out
    }
}

impl BitOr for FacetMask {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for FacetMask {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for FacetMask {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

impl BitAndAssign for FacetMask {
    fn bitand_assign(&mut self, rhs: Self) {
        self.0 &= rhs.0;
    }
}

const CANONICAL_FACETS: &[(&str, FacetMask)] = &[
    ("appraise", FacetMask::APPRAISE),
    ("autohypnosis", FacetMask::AUTOHYPNOSIS),
    ("balance", FacetMask::BALANCE),
    ("bluff", FacetMask::BLUFF),
    ("climb", FacetMask::CLIMB),
    ("concentration", FacetMask::CONCENTRATION),
    ("craft", FacetMask::CRAFT),
    ("decipher_script", FacetMask::DECIPHER_SCRIPT),
    ("diplomacy", FacetMask::DIPLOMACY),
    ("disable_device", FacetMask::DISABLE_DEVICE),
    ("disguise", FacetMask::DISGUISE),
    ("escape_artist", FacetMask::ESCAPE_ARTIST),
    ("fly", FacetMask::FLY),
    ("forgery", FacetMask::FORGERY),
    ("gather_information", FacetMask::GATHER_INFORMATION),
    ("handle_animal", FacetMask::HANDLE_ANIMAL),
    ("heal", FacetMask::HEAL),
    ("hide", FacetMask::HIDE),
    ("intimidate", FacetMask::INTIMIDATE),
    ("jump", FacetMask::JUMP),
    ("knowledge_arcana", FacetMask::KNOWLEDGE_ARCANA),
    (
        "knowledge_dungeoneering",
        FacetMask::KNOWLEDGE_DUNGEONEERING,
    ),
    ("knowledge_engineering", FacetMask::KNOWLEDGE_ENGINEERING),
    ("knowledge_geography", FacetMask::KNOWLEDGE_GEOGRAPHY),
    ("knowledge_history", FacetMask::KNOWLEDGE_HISTORY),
    ("knowledge_local", FacetMask::KNOWLEDGE_LOCAL),
    ("knowledge_nature", FacetMask::KNOWLEDGE_NATURE),
    ("knowledge_nobility", FacetMask::KNOWLEDGE_NOBILITY),
    ("knowledge_planes", FacetMask::KNOWLEDGE_PLANES),
    ("knowledge_religion", FacetMask::KNOWLEDGE_RELIGION),
    ("knowledge_psionics", FacetMask::KNOWLEDGE_PSIONICS),
    ("speak_language", FacetMask::SPEAK_LANGUAGE),
    ("listen", FacetMask::LISTEN),
    ("move_silently", FacetMask::MOVE_SILENTLY),
    ("open_lock", FacetMask::OPEN_LOCK),
    ("perform", FacetMask::PERFORM),
    ("profession", FacetMask::PROFESSION),
    ("psicraft", FacetMask::PSICRAFT),
    ("ride", FacetMask::RIDE),
    ("search", FacetMask::SEARCH),
    ("sense_motive", FacetMask::SENSE_MOTIVE),
    ("sleight_of_hand", FacetMask::SLEIGHT_OF_HAND),
    ("spellcraft", FacetMask::SPELLCRAFT),
    ("spot", FacetMask::SPOT),
    ("survival", FacetMask::SURVIVAL),
    ("swim", FacetMask::SWIM),
    ("tumble", FacetMask::TUMBLE),
    ("use_magic_device", FacetMask::USE_MAGIC_DEVICE),
    ("use_psionic_device", FacetMask::USE_PSIONIC_DEVICE),
    ("use_rope", FacetMask::USE_ROPE),
    ("intuit_direction", FacetMask::INTUIT_DIRECTION),
    ("animal_empathy", FacetMask::ANIMAL_EMPATHY),
    ("innuendo", FacetMask::INNUENDO),
    ("read_lips", FacetMask::READ_LIPS),
    ("scry", FacetMask::SCRY),
    ("alchemy", FacetMask::ALCHEMY),
    ("iaijutsu_focus", FacetMask::IAIJUTSU_FOCUS),
    ("martial_lore", FacetMask::MARTIAL_LORE),
    ("truespeak", FacetMask::TRUESPEAK),
    ("knowledge_other", FacetMask::KNOWLEDGE_OTHER),
    ("control_shape", FacetMask::CONTROL_SHAPE),
];

/// Result of classifying a skill modifier's [`FacetMask`] against a cut skill's mask.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "facets", rename_all = "snake_case")]
pub enum ModifierClassification {
    /// Applies to every micro-facet covered by the cut skill.
    Unconditional,
    /// Applies only to the returned proper subset of the cut skill's micro-facets.
    Situational(FacetMask),
    /// Does not intersect the cut skill.
    Disjoint,
}

/// Parameterized open skill sub-track family (e.g. `Craft (Alchemy)`, `Perform (Oratory)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OpenSubTrackKind {
    Craft,
    Perform,
    Profession,
    Knowledge,
}

/// Single projected skill entry within a [`CutSpec`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CutSkillEntry {
    pub id: String,
    pub name: String,
    pub mask: FacetMask,
    pub key_ability: String,
    pub armor_check_penalty: bool,
    pub trained_only: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sub_track: Option<OpenSubTrackKind>,
}

/// Declarative skill cut partitioning the [`FacetMask`] lattice for a ruleset lens.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CutSpec {
    pub id: CutId,
    pub name: String,
    pub skills: Vec<CutSkillEntry>,
}

impl CutSpec {
    pub fn find_by_id(&self, id: &str) -> Option<&CutSkillEntry> {
        self.skills.iter().find(|entry| entry.id == id)
    }

    pub fn skills_intersecting(&self, mask: FacetMask) -> Vec<&CutSkillEntry> {
        self.skills
            .iter()
            .filter(|entry| entry.mask.intersects(mask))
            .collect()
    }

    /// True if all non-subtrack skill entries in this cut are pairwise bit-disjoint.
    pub fn is_pairwise_disjoint(&self) -> bool {
        let mut seen = FacetMask::EMPTY;
        for entry in &self.skills {
            if entry.sub_track.is_some() {
                continue;
            }
            if seen.intersects(entry.mask) {
                return false;
            }
            seen |= entry.mask;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_facets_are_unique_single_bits() {
        let mut all = FacetMask::EMPTY;
        for &(name, mask) in CANONICAL_FACETS {
            assert_eq!(
                mask.count_ones(),
                1,
                "facet '{name}' must be a single atomic bit"
            );
            assert!(
                !all.intersects(mask),
                "facet '{name}' collides with another facet bit"
            );
            all |= mask;
            assert_eq!(FacetMask::from_canonical_name(name), Some(mask));
            let bit = match mask.single_bit_index() {
                Some(b) => b,
                None => panic!("expected single bit index for {name}"),
            };
            assert_eq!(FacetMask::canonical_name_for_bit(bit), Some(name));
        }
        assert!(CANONICAL_FACETS.len() <= 64);
    }

    #[test]
    fn is_class_skill_and_effective_rank_operate_in_one_cycle() {
        let granted = FacetMask::HIDE | FacetMask::JUMP;
        assert!(FacetMask::is_class_skill(granted, FacetMask::STEALTH));
        assert!(FacetMask::is_class_skill(granted, FacetMask::ACROBATICS));
        assert!(!FacetMask::is_class_skill(granted, FacetMask::PERCEPTION));
        assert!(!FacetMask::is_class_skill(granted, FacetMask::EMPTY));

        let mut leaf_ranks = [Rational::ZERO; 64];
        let hide_idx = match FacetMask::HIDE.single_bit_index() {
            Some(i) => i as usize,
            None => panic!("HIDE must have single bit"),
        };
        let ms_idx = match FacetMask::MOVE_SILENTLY.single_bit_index() {
            Some(i) => i as usize,
            None => panic!("MOVE_SILENTLY must have single bit"),
        };
        leaf_ranks[hide_idx] = Rational::from_integer(4);
        leaf_ranks[ms_idx] = Rational::from_integer(7);

        // Stealth = HIDE | MOVE_SILENTLY => max(4, 7) = 7
        assert_eq!(
            FacetMask::effective_rank(&leaf_ranks, FacetMask::STEALTH),
            Rational::from_integer(7)
        );
        assert_eq!(
            FacetMask::effective_rank(&leaf_ranks, FacetMask::PERCEPTION),
            Rational::ZERO
        );
        assert_eq!(
            FacetMask::effective_rank(&leaf_ranks, FacetMask::EMPTY),
            Rational::ZERO
        );
    }

    #[test]
    fn classify_modifier_handles_unconditional_situational_and_disjoint() {
        // Ring of Jumping (+5 to JUMP)
        // Against 3.5e Jump: Unconditional
        assert_eq!(
            FacetMask::classify_modifier(FacetMask::JUMP, FacetMask::JUMP),
            ModifierClassification::Unconditional
        );
        // Against PF1 Acrobatics (BALANCE | JUMP | TUMBLE): Situational(JUMP)
        assert_eq!(
            FacetMask::classify_modifier(FacetMask::JUMP, FacetMask::ACROBATICS),
            ModifierClassification::Situational(FacetMask::JUMP)
        );
        // Against Stealth: Disjoint
        assert_eq!(
            FacetMask::classify_modifier(FacetMask::JUMP, FacetMask::STEALTH),
            ModifierClassification::Disjoint
        );
        // Alertness (PERCEPTION) against 3.5e Spot: Unconditional (SPOT ⊆ PERCEPTION)
        assert_eq!(
            FacetMask::classify_modifier(FacetMask::PERCEPTION, FacetMask::SPOT),
            ModifierClassification::Unconditional
        );
        // Empty query or empty modifier -> Disjoint
        assert_eq!(
            FacetMask::classify_modifier(FacetMask::JUMP, FacetMask::EMPTY),
            ModifierClassification::Disjoint
        );
        assert_eq!(
            FacetMask::classify_modifier(FacetMask::EMPTY, FacetMask::JUMP),
            ModifierClassification::Disjoint
        );
    }

    #[test]
    fn cut_spec_lookup_and_disjointness() {
        let cut = CutSpec {
            id: CutId::new("pf1_sample"),
            name: "PF1 Sample Cut".to_string(),
            skills: vec![
                CutSkillEntry {
                    id: "acrobatics".to_string(),
                    name: "Acrobatics".to_string(),
                    mask: FacetMask::ACROBATICS,
                    key_ability: "DEX".to_string(),
                    armor_check_penalty: true,
                    trained_only: false,
                    sub_track: None,
                },
                CutSkillEntry {
                    id: "stealth".to_string(),
                    name: "Stealth".to_string(),
                    mask: FacetMask::STEALTH,
                    key_ability: "DEX".to_string(),
                    armor_check_penalty: true,
                    trained_only: false,
                    sub_track: None,
                },
                CutSkillEntry {
                    id: "craft".to_string(),
                    name: "Craft".to_string(),
                    mask: FacetMask::CRAFT,
                    key_ability: "INT".to_string(),
                    armor_check_penalty: false,
                    trained_only: false,
                    sub_track: Some(OpenSubTrackKind::Craft),
                },
            ],
        };
        assert!(cut.is_pairwise_disjoint());
        assert_eq!(cut.skills_intersecting(FacetMask::JUMP).len(), 1);
        assert!(cut.find_by_id("stealth").is_some());
        assert_eq!(
            FacetMask::ACROBATICS.canonical_names(),
            vec!["balance", "jump", "tumble"]
        );
    }
}
