//! Turn/rebuke undead and uncanny dodge derived snapshot features.

use super::stats::effective_class_levels;
use super::Engine;
use crate::draft::CharacterDraft;
use crate::snapshot::{TurningMode, TurningSnapshot, UncannyDodgeSnapshot};
use std::collections::{BTreeMap, BTreeSet};

impl Engine {
    /// Uncanny dodge and improved uncanny dodge.
    ///
    /// The classes grant the abilities themselves, and the data sums the
    /// granting class levels into `UncannyDodgeFlankingLevel` (the RSRD gives
    /// that variable `TYPE=EachClass.REPLACE` from both the barbarian and the
    /// rogue records, so the values accumulate).  What the data does not state
    /// is the SRD's conversion rule:
    ///
    /// > When a barbarian/rogue would gain uncanny dodge a second time (for her
    /// > second class), she instead gains improved uncanny dodge, if she does
    /// > not already have it.
    pub(super) fn uncanny_dodge(
        &self,
        active_abilities: &BTreeSet<String>,
        variables: &BTreeMap<String, i32>,
    ) -> Option<UncannyDodgeSnapshot> {
        let active: Vec<String> = active_abilities.iter().cloned().collect();
        let (uncanny_classes, improved_classes) = crate::snapshot::uncanny_dodge_classes(&active);
        if uncanny_classes.is_empty() && improved_classes.is_empty() {
            return None;
        }
        let uncanny_dodge = !uncanny_classes.is_empty();
        // A second granting class turns its own uncanny dodge into improved
        // uncanny dodge, unless improved uncanny dodge is already held.
        let improved_from_second_class = improved_classes.is_empty() && uncanny_classes.len() >= 2;
        let improved = !improved_classes.is_empty() || improved_from_second_class;
        let raw_flanking = variables
            .get("UncannyDodgeFlankingLevel")
            .copied()
            .unwrap_or(0)
            .max(0) as u32;
        let flanking_level = if improved {
            raw_flanking.saturating_sub(4)
        } else {
            raw_flanking
        };
        Some(UncannyDodgeSnapshot {
            uncanny_dodge,
            improved,
            flanking_level,
            improved_from_second_class,
            uncanny_dodge_classes: uncanny_classes,
            improved_classes,
        })
    }

    /// Turn or rebuke undead state.
    ///
    /// The SRD's paladin and multiclass rules are already encoded in the data:
    /// the Cleric record sets `TurnLevelBase` to `ClericLVL`, and the Paladin
    /// record (granted from 4th level) sets it to `PaladinLVL - 3`.  Because
    /// those bonuses accumulate, a Cleric 3 / Paladin 6 reaches 6, which is
    /// exactly "her cleric level plus her paladin level minus 3".
    ///
    /// What the data cannot express is which energy the character channels.
    /// The SRD ties that to alignment and never to a specific deity, so no
    /// deity data is needed:
    ///
    /// > A good cleric (or a neutral cleric who worships a good deity) can turn
    /// > or destroy undead creatures. An evil cleric (or a neutral cleric who
    /// > worships an evil deity) instead rebukes or commands such creatures. A
    /// > neutral cleric of a neutral deity must choose [...]
    pub(super) fn turning(
        &self,
        draft: &CharacterDraft,
        variables: &BTreeMap<String, i32>,
        stat_mods: &BTreeMap<String, i32>,
    ) -> Option<TurningSnapshot> {
        let paladin_level = draft.level_in_class("Paladin");
        let paladin_turning = if crate::play_queries::paladin::active(draft) && paladin_level >= 4 {
            paladin_level - 3
        } else {
            0
        };
        let native_level: u32 = effective_class_levels(&self.pack, draft)
            .iter()
            .filter(|l| {
                !l.class_id.eq_ignore_ascii_case("Paladin")
                    && (!l.class_id.eq_ignore_ascii_case("Cleric")
                        || crate::play_queries::cleric_faith::active(draft))
                    && self
                        .class_magic(&l.class_id)
                        .is_some_and(|m| m.turning_from_level.is_some_and(|n| l.level >= n))
            })
            .map(|l| l.level)
            .sum();
        let native_level = native_level.checked_add(paladin_turning)?;
        let imported_turning = variables.get("TurnLevelBase").copied().unwrap_or(0);
        let base_level = imported_turning.checked_add(i32::try_from(native_level).ok()?)?;
        if base_level <= 0 {
            return None;
        }
        let negative_level_penalty =
            crate::play_queries::necromancy::negative_levels(&draft.class_play, "self");
        let level = base_level.saturating_sub(negative_level_penalty).max(0);
        let (mode, note) = self.resolve_turning_mode(draft, imported_turning);
        let note = if negative_level_penalty > 0 {
            let explanation = format!("Current negative levels reduce turning level from {base_level} to {level} and its level-dependent damage contribution; the separate Charisma-check penalty is applied by the actual turning operation. Existing commands are not automatically relinquished.");
            Some(match note {
                Some(previous) => format!("{previous} {explanation}"),
                None => explanation,
            })
        } else {
            note
        };
        Some(TurningSnapshot {
            level: level as u32,
            mode,
            times_per_day: if native_level > 0 {
                variables
                    .get("TurnTimesBase")
                    .copied()
                    .unwrap_or(3 + stat_mods.get("CHA").copied()?)
            } else {
                variables.get("TurnTimesBase").copied()?
            },
            damage_bonus: if native_level > 0 {
                level + stat_mods.get("CHA").copied()?
            } else {
                variables
                    .get("TurnDamagePlusBase")
                    .copied()?
                    .checked_sub(negative_level_penalty)?
            },
            note,
        })
    }

    fn resolve_turning_mode(
        &self,
        draft: &CharacterDraft,
        imported_turning: i32,
    ) -> (TurningMode, Option<String>) {
        let forced = effective_class_levels(&self.pack, draft)
            .iter()
            .filter(|l| {
                !l.class_id.eq_ignore_ascii_case("Paladin")
                    && (!l.class_id.eq_ignore_ascii_case("Cleric")
                        || crate::play_queries::cleric_faith::active(draft))
            })
            .filter_map(|l| {
                self.class_magic(&l.class_id)
                    .filter(|m| m.turning_from_level.is_some_and(|n| l.level >= n))
                    .and_then(|m| m.turning_mode)
            })
            .next();
        let (mode, note) = match (forced, imported_turning) {
            (Some(pcgen_core::magic::TurningModeRule::Rebuke), 0) => (TurningMode::Rebuke, None),
            (Some(pcgen_core::magic::TurningModeRule::Turn), 0) => (TurningMode::Turn, None),
            _ => match crate::snapshot::alignment_morality(&draft.alignment) {
                Some(true) => (TurningMode::Turn, None),
                Some(false) => (TurningMode::Rebuke, None),
                None => {
                    // Neutral Clerics require deity data or their original
                    // permanent choice; unknown character alignment is not neutral.
                    let note = if draft.alignment.trim().is_empty() {
                        "character alignment is not set, so turn or rebuke cannot be decided"
                            .to_string()
                    } else {
                        "turning mode requires the actual recognized alignment, applicable deity data or a source-recorded permanent neutral choice"
                            .to_string()
                    };
                    (TurningMode::Choice, Some(note))
                }
            },
        };
        let neutral_cleric =
            crate::play_queries::spontaneous_domain::cleric_alignment_axes(&draft.alignment)
                .is_ok_and(|(_, morality)| morality == 0)
                && draft.level_in_class("Cleric") > 0
                && crate::play_queries::cleric_faith::active(draft);
        if mode != TurningMode::Choice || !neutral_cleric {
            return (mode, note);
        }
        let deity = draft.deity.as_deref().and_then(|name| {
            self.pack.deities.values().find(|entry| {
                entry.id.eq_ignore_ascii_case(name) || entry.name.eq_ignore_ascii_case(name)
            })
        });
        let (mode, note) = match deity
            .and_then(|entry| entry.alignment.as_deref())
            .and_then(|alignment| crate::play_queries::spontaneous_domain::cleric_alignment_axes(alignment).ok())
            .map(|(_, morality)| morality)
        {
            Some(1) => (
                TurningMode::Turn,
                Some("Neutral Cleric turns undead according to the selected native deity's good alignment.".into()),
            ),
            Some(-1) => (
                TurningMode::Rebuke,
                Some("Neutral Cleric rebukes undead according to the selected native deity's evil alignment.".into()),
            ),
            Some(0) => (
                mode,
                Some("Neutral Cleric of a neutral deity requires the original permanent turn/rebuke and cure/inflict choice.".into()),
            ),
            _ => (mode, note),
        };
        if mode != TurningMode::Choice {
            return (mode, note);
        }
        if let Some(cure) = self.cleric_conversion_cure(draft).ok().flatten() {
            return (
                if cure {
                    TurningMode::Turn
                } else {
                    TurningMode::Rebuke
                },
                Some(
                    "Cleric mode follows the source-recorded permanent cure/inflict polarity."
                        .into(),
                ),
            );
        }
        if draft.class_play.divine.cleric_polarity.is_none() {
            if let Some(cure) = draft
                .class_play
                .divine
                .spontaneous_domain_casting
                .as_ref()
                .filter(|choice| {
                    choice
                        .polarity_source
                        .as_ref()
                        .is_some_and(|source| !source.trim().is_empty())
                })
                .and_then(|choice| choice.original_cure)
            {
                return (
                    if cure {
                        TurningMode::Turn
                    } else {
                        TurningMode::Rebuke
                    },
                    Some("Neutral Cleric mode follows the source-recorded original cure/inflict polarity; Spontaneous Domain Casting does not surrender turning.".into()),
                );
            }
        }
        (mode, note)
    }
}
