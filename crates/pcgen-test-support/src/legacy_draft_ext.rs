//! Ergonomic abstract-kernel test draft builder extension trait.
//!
//! Keeps convenient test-only draft mutation helpers outside `pcgen-core` so
//! `pcgen-core` stays 100% pure domain types with zero test/legacy shims.

use pcgen_core::coords::LensId;
use pcgen_core::decisions::{DecisionRecord, FcbChoice};
use pcgen_core::rule_lens::{FrameLens, HorizonLens};
use pcgen_core::subordinates::SubordinateEntity;
use pcgen_core::weapon_modes::WieldTopology;
use pcgen_core::{AdvancementFrame, AdvancementLane, CharacterDraft, LaneId};

/// Ergonomic builder extension methods on [`CharacterDraft`] for workspace tests.
pub trait LegacyDraftExt: Sized {
    /// Append a single-lane [`AdvancementFrame`] with optional per-frame [`FrameLens`].
    fn with_frame(
        self,
        character_level: u32,
        class_id: &str,
        class_level: u32,
        hp_gained: i32,
        frame_lens: Option<FrameLens>,
    ) -> Self;

    /// Set a per-character [`HorizonLens`] override.
    fn with_horizon_lens(self, horizon: HorizonLens) -> Self;

    /// Set the active opaque [`LensId`] (core tabletop or external extension).
    fn with_active_lens_id(self, lens_id: impl Into<LensId>) -> Self;

    /// Push a unified [`DecisionRecord`].
    fn with_decision(self, record: DecisionRecord) -> Self;

    /// Push a keyed fractional [`FcbChoice`].
    fn with_fcb_choice(self, choice: FcbChoice) -> Self;

    /// Set the active turn-persisted [`WieldTopology`].
    fn with_wield_topology(self, topology: WieldTopology) -> Self;

    /// Attach a 3-stratum [`SubordinateEntity`].
    fn with_subordinate(self, subordinate: SubordinateEntity) -> Self;

    /// Set a base ability score (`"STR"`, `"DEX"`, etc.).
    fn with_stat(self, stat: impl Into<String>, score: i32) -> Self;

    /// Set raw skill ranks on `skill_name`.
    fn with_skill_rank(self, skill_name: impl Into<String>, ranks: f64) -> Self;

    /// Populate sequential single-lane frames from `(class_id, levels)` slices.
    fn with_class_levels_simple(self, class_levels: &[(&str, u32)]) -> Self;
}

impl LegacyDraftExt for CharacterDraft {
    fn with_frame(
        mut self,
        character_level: u32,
        class_id: &str,
        class_level: u32,
        hp_gained: i32,
        frame_lens: Option<FrameLens>,
    ) -> Self {
        let mut frame =
            AdvancementFrame::single(character_level, class_id, class_level, hp_gained, 0);
        frame.frame_lens = frame_lens;
        self.advancement.push(frame);
        self
    }

    fn with_horizon_lens(mut self, horizon: HorizonLens) -> Self {
        self.horizon_lens = Some(horizon);
        self
    }

    fn with_active_lens_id(mut self, lens_id: impl Into<LensId>) -> Self {
        self.active_lens_id = Some(lens_id.into());
        self
    }

    fn with_decision(mut self, record: DecisionRecord) -> Self {
        self.decisions.push(record);
        self
    }

    fn with_fcb_choice(mut self, choice: FcbChoice) -> Self {
        self.fcb_choices.push(choice);
        self
    }

    fn with_wield_topology(mut self, topology: WieldTopology) -> Self {
        self.wield_topology = topology;
        self
    }

    fn with_subordinate(mut self, subordinate: SubordinateEntity) -> Self {
        self.subordinates.push(subordinate);
        self
    }

    fn with_stat(mut self, stat: impl Into<String>, score: i32) -> Self {
        self.stats.insert(stat.into(), score);
        self
    }

    fn with_skill_rank(mut self, skill_name: impl Into<String>, ranks: f64) -> Self {
        self.skills.insert(skill_name.into(), ranks);
        self
    }

    fn with_class_levels_simple(mut self, class_levels: &[(&str, u32)]) -> Self {
        let mut char_level = self.advancement.len() as u32;
        for &(class_id, count) in class_levels {
            let mut class_lvl = self.level_in_class(class_id);
            for _ in 0..count {
                char_level = char_level.saturating_add(1);
                class_lvl = class_lvl.saturating_add(1);
                self.advancement.push(AdvancementFrame::single(
                    char_level, class_id, class_lvl, 0, 0,
                ));
            }
        }
        self
    }
}

/// Construct a single-lane [`AdvancementFrame`] concisely in test fixtures.
pub fn single_lane_frame(
    character_level: u32,
    class_id: impl Into<String>,
    class_level: u32,
    hp_gained: i32,
    xp_gained: i32,
) -> AdvancementFrame {
    AdvancementFrame::new(
        character_level,
        vec![AdvancementLane::new(
            LaneId::primary(),
            class_id,
            class_level,
            hp_gained,
            xp_gained,
        )],
    )
}

/// Build a [`CharacterDraft`] with `id`, `race_id`, and sequential class levels.
pub fn draft_with_classes(
    id: impl Into<String>,
    race_id: impl Into<String>,
    class_levels: &[(&str, u32)],
) -> CharacterDraft {
    let id_str = id.into();
    CharacterDraft {
        id: id_str.clone(),
        name: id_str,
        race_id: race_id.into(),
        ..CharacterDraft::default()
    }
    .with_class_levels_simple(class_levels)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_core::rule_lens::RuleLens;

    #[test]
    fn legacy_draft_ext_builds_multi_lens_character_cleanly() {
        let draft = draft_with_classes("hybrid-1", "Human", &[("Warblade", 3)])
            .with_frame(4, "Magus", 1, 6, Some(RuleLens::pf1_core().frame))
            .with_horizon_lens(HorizonLens::pf1_core())
            .with_active_lens_id("pf1_core")
            .with_fcb_choice(FcbChoice::hit_point(4, "magus"))
            .with_decision(DecisionRecord::permanent(
                "features.magus.arcana",
                3,
                "arcane_accuracy",
            ))
            .with_wield_topology(WieldTopology::TwoHanded)
            .with_stat("STR", 18)
            .with_skill_rank("Jump", 4.0);

        assert_eq!(draft.total_level(), 4);
        assert_eq!(draft.level_in_class("Warblade"), 3);
        assert_eq!(draft.level_in_class("Magus"), 1);
        assert_eq!(draft.advancement[0].frame_lens, None);
        assert_eq!(
            draft.advancement[3].frame_lens,
            Some(RuleLens::pf1_core().frame)
        );
        assert_eq!(draft.horizon_lens, Some(HorizonLens::pf1_core()));
        assert_eq!(draft.active_lens_id, Some(LensId::new("pf1_core")));
        assert_eq!(draft.fcb_choices.len(), 1);
        assert_eq!(draft.decisions.len(), 1);
        assert_eq!(draft.wield_topology, WieldTopology::TwoHanded);
        assert_eq!(draft.stats.get("STR").copied(), Some(18));
        assert_eq!(draft.skills.get("Jump").copied(), Some(4.0));
    }
}
