//! Canonical data-driven class bonus feat slot table queries.
//!
//! All class bonus feat slot levels are read from `CompiledRulePack::classes`
//! (`ClassDefinition::bonus_feat_tracks`), populated from RAW TOML (`feat_pools`
//! and `bonus_feat_tracks`). Neither `pcgen-engine` nor `pcgen-web` duplicates
//! hardcoded class bonus feat level tables.

use crate::Engine;
use pcgen_core::{character::MonkBonusFeat, BonusFeatTrack, CompiledRulePack, EntityCategory};
use std::collections::BTreeMap;

pub const SCOUT_BONUS_FEAT_TRACK: &str = "scout_bonus";
pub const DRAGON_SHAMAN_SKILL_FOCUS_TRACK: &str = "dragon_shaman_skill_focus";
pub const FAVORED_SOUL_WEAPON_FOCUS_TRACK: &str = "favored_soul_deity_weapon_focus";
pub const FAVORED_SOUL_WEAPON_SPECIALIZATION_TRACK: &str =
    "favored_soul_deity_weapon_specialization";
pub const HEXBLADE_BONUS_FEAT_TRACK: &str = "hexblade_bonus";
pub const KNIGHT_BONUS_FEAT_TRACK: &str = "knight_bonus_feat";
pub const WU_JEN_BONUS_METAMAGIC_TRACK: &str = "wu_jen_bonus_metamagic_1";

pub const FAVORED_SOUL_DEITY_WEAPON_TRACKS: [&str; 2] = [
    FAVORED_SOUL_WEAPON_FOCUS_TRACK,
    FAVORED_SOUL_WEAPON_SPECIALIZATION_TRACK,
];

/// Format a level slice as human prose, e.g. `[2, 8, 16]` + `"or"` -> `"2, 8 or 16"`.
pub fn format_level_list(levels: &[u32], conjunction: &str) -> String {
    match levels {
        [] => "none".into(),
        [only] => only.to_string(),
        [first, second] => format!("{first} {conjunction} {second}"),
        [init @ .., last] => {
            let head = init
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(", ");
            format!("{head} {conjunction} {last}")
        }
    }
}

/// Format a level slice joined by slashes, e.g. `[2, 8, 16]` -> `"2/8/16"`.
pub fn format_level_slashes(levels: &[u32]) -> String {
    if levels.is_empty() {
        return "none".into();
    }
    levels
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join("/")
}

/// Canonical Scout bonus feat slot levels from `pack`.
pub fn scout_bonus_feat_levels(pack: &CompiledRulePack) -> &[u32] {
    pack.bonus_feat_track_levels("Scout", SCOUT_BONUS_FEAT_TRACK)
}

/// Canonical Dragon Shaman Skill Focus slot levels from `pack`.
pub fn dragon_shaman_skill_focus_levels(pack: &CompiledRulePack) -> &[u32] {
    pack.bonus_feat_track_levels("Dragon Shaman", DRAGON_SHAMAN_SKILL_FOCUS_TRACK)
}

/// Canonical Favored Soul deity Weapon Focus slot levels from `pack`.
pub fn favored_soul_weapon_focus_levels(pack: &CompiledRulePack) -> &[u32] {
    pack.bonus_feat_track_levels("Favored Soul", FAVORED_SOUL_WEAPON_FOCUS_TRACK)
}

/// Canonical Favored Soul deity Weapon Specialization slot levels from `pack`.
pub fn favored_soul_weapon_specialization_levels(pack: &CompiledRulePack) -> &[u32] {
    pack.bonus_feat_track_levels("Favored Soul", FAVORED_SOUL_WEAPON_SPECIALIZATION_TRACK)
}

/// Canonical sorted union of Favored Soul deity weapon bonus feat slot levels from `pack`.
pub fn favored_soul_deity_weapon_levels(pack: &CompiledRulePack) -> Vec<u32> {
    pack.bonus_feat_levels_for_tracks("Favored Soul", &FAVORED_SOUL_DEITY_WEAPON_TRACKS)
}

/// Resolve the Favored Soul deity weapon feat `(display_name, choice_key)` granted at `level`.
pub fn favored_soul_deity_weapon_feat_for_level(
    pack: &CompiledRulePack,
    level: u32,
) -> Option<(&'static str, &'static str)> {
    if favored_soul_weapon_focus_levels(pack).contains(&level) {
        Some(("Weapon Focus", "weapon_focus"))
    } else if favored_soul_weapon_specialization_levels(pack).contains(&level) {
        Some(("Weapon Specialization", "weapon_specialization"))
    } else {
        None
    }
}

/// Canonical Hexblade bonus feat slot levels from `pack`.
pub fn hexblade_bonus_feat_levels(pack: &CompiledRulePack) -> &[u32] {
    pack.bonus_feat_track_levels("Hexblade", HEXBLADE_BONUS_FEAT_TRACK)
}

/// Canonical Knight bonus feat slot levels from `pack`.
pub fn knight_bonus_feat_levels(pack: &CompiledRulePack) -> &[u32] {
    pack.bonus_feat_track_levels("Knight", KNIGHT_BONUS_FEAT_TRACK)
}

/// Canonical Wu Jen bonus metamagic feat slot levels from `pack`.
pub fn wu_jen_bonus_metamagic_levels(pack: &CompiledRulePack) -> &[u32] {
    pack.bonus_feat_track_levels("Wu Jen", WU_JEN_BONUS_METAMAGIC_TRACK)
}

/// Canonical Monk bonus feat slot levels from `pack`.
pub fn monk_bonus_feat_levels(pack: &CompiledRulePack) -> Vec<u32> {
    pack.class_bonus_feat_levels("Monk")
}

/// Resolve all slot levels in `pack` where Monk may select `feat`.
pub fn monk_bonus_feat_levels_for(pack: &CompiledRulePack, feat: MonkBonusFeat) -> Vec<u32> {
    pack.class_bonus_feat_levels_for_feat("Monk", feat.name())
}

/// Resolve the primary slot level in `pack` where Monk selects `feat`.
pub fn monk_bonus_feat_level_for(pack: &CompiledRulePack, feat: MonkBonusFeat) -> Option<u32> {
    monk_bonus_feat_levels_for(pack, feat).into_iter().next()
}

/// Resolve Monk's data-driven bonus feat options grouped by ascending slot level.
pub fn monk_bonus_feat_tiers(pack: &CompiledRulePack) -> Vec<(u32, Vec<MonkBonusFeat>)> {
    let mut by_level: BTreeMap<u32, Vec<MonkBonusFeat>> = BTreeMap::new();
    for track in pack.class_bonus_feat_tracks("Monk") {
        for &level in &track.levels {
            let entry = by_level.entry(level).or_default();
            for feat_name in &track.allowed_feats {
                if let Some(feat) = MonkBonusFeat::from_name(feat_name) {
                    if !entry.contains(&feat) {
                        entry.push(feat);
                    }
                }
            }
        }
    }
    by_level.into_iter().collect()
}

/// Resolve the minimum class level at which `class_id` automatically grants `feat_name`
/// via `ClassMagic::bonus_feats` in `pack`.
pub fn class_auto_bonus_feat_level(
    pack: &CompiledRulePack,
    class_id: &str,
    feat_name: &str,
) -> Option<u32> {
    pack.entities
        .iter()
        .filter(|entity| {
            entity.category == EntityCategory::Class
                && (entity.name.eq_ignore_ascii_case(class_id)
                    || entity.id.key.eq_ignore_ascii_case(class_id))
        })
        .filter_map(|entity| entity.metadata.class_magic.as_ref())
        .flat_map(|magic| magic.bonus_feats.iter())
        .filter(|grant| grant.feat.eq_ignore_ascii_case(feat_name))
        .map(|grant| grant.level)
        .min()
}

impl Engine {
    /// All data-driven bonus feat slot tracks declared for `class_id` in the active rule pack.
    pub fn class_bonus_feat_tracks(&self, class_id: &str) -> &[BonusFeatTrack] {
        self.pack().class_bonus_feat_tracks(class_id)
    }

    /// Bonus feat slot levels for a specific `(class_id, track_id)` pair in the active rule pack.
    pub fn bonus_feat_track_levels(&self, class_id: &str, track_id: &str) -> &[u32] {
        self.pack().bonus_feat_track_levels(class_id, track_id)
    }

    /// Sorted, deduplicated union of all bonus feat slot levels for `class_id`.
    pub fn class_bonus_feat_levels(&self, class_id: &str) -> Vec<u32> {
        self.pack().class_bonus_feat_levels(class_id)
    }

    /// Canonical Scout bonus feat slot levels from the active rule pack.
    pub fn scout_bonus_feat_levels(&self) -> &[u32] {
        scout_bonus_feat_levels(self.pack())
    }

    /// Canonical Dragon Shaman Skill Focus slot levels from the active rule pack.
    pub fn dragon_shaman_skill_focus_levels(&self) -> &[u32] {
        dragon_shaman_skill_focus_levels(self.pack())
    }

    /// Canonical Favored Soul deity weapon bonus feat slot levels (Weapon Focus & Weapon Specialization).
    pub fn favored_soul_deity_weapon_levels(&self) -> Vec<u32> {
        favored_soul_deity_weapon_levels(self.pack())
    }

    /// Canonical Favored Soul deity Weapon Focus slot levels.
    pub fn favored_soul_weapon_focus_levels(&self) -> &[u32] {
        favored_soul_weapon_focus_levels(self.pack())
    }

    /// Canonical Favored Soul deity Weapon Specialization slot levels.
    pub fn favored_soul_weapon_specialization_levels(&self) -> &[u32] {
        favored_soul_weapon_specialization_levels(self.pack())
    }

    /// Canonical Hexblade bonus feat slot levels from the active rule pack.
    pub fn hexblade_bonus_feat_levels(&self) -> &[u32] {
        hexblade_bonus_feat_levels(self.pack())
    }

    /// Canonical Knight bonus feat slot levels from the active rule pack.
    pub fn knight_bonus_feat_levels(&self) -> &[u32] {
        knight_bonus_feat_levels(self.pack())
    }

    /// Canonical Wu Jen bonus metamagic feat slot levels from the active rule pack.
    pub fn wu_jen_bonus_metamagic_levels(&self) -> &[u32] {
        wu_jen_bonus_metamagic_levels(self.pack())
    }

    /// Canonical Monk bonus feat slot levels from the active rule pack.
    pub fn monk_bonus_feat_levels(&self) -> Vec<u32> {
        monk_bonus_feat_levels(self.pack())
    }

    /// Canonical Monk bonus feat options grouped by ascending slot level from the active rule pack.
    pub fn monk_bonus_feat_tiers(&self) -> Vec<(u32, Vec<MonkBonusFeat>)> {
        monk_bonus_feat_tiers(self.pack())
    }
}
