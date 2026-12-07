//! Historical character draft reconstruction from ordered [`BuildHistory`] events.

use super::{arcane, wu_jen, Acquisition, BuildEvent, BuildHistory};
use crate::character::SkillMasterySelection;
use crate::favored_enemy::{FavoredEnemyAcquisition, RangerCombatStyle};
use crate::magic_mantle::MagicSkillReconciliation;
use crate::{AdvancementFrame, CharacterDraft, CoreError, CoreResult};
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct ReplayState {
    pub wizard_book_levels: BTreeSet<u32>,
    pub core_spell_events: BTreeSet<u32>,
    pub core_spell_exchanges: BTreeSet<(String, u32)>,
}

pub(super) struct ReplayCtx<'a> {
    pub source: &'a CharacterDraft,
    pub draft: &'a mut CharacterDraft,
    pub state: &'a mut ReplayState,
}

pub(super) fn has_class_level_at_frame(
    advancement: &[AdvancementFrame],
    character_level: u32,
    class_id: &str,
    class_level: u32,
) -> bool {
    advancement.iter().any(|frame| {
        frame.character_level == character_level
            && frame.lanes.iter().any(|lane| {
                lane.class_id.eq_ignore_ascii_case(class_id) && lane.class_level == class_level
            })
    })
}

pub(super) fn has_class_through_level(
    advancement: &[AdvancementFrame],
    max_character_level: u32,
    class_id: &str,
) -> bool {
    advancement
        .iter()
        .filter(|frame| frame.character_level <= max_character_level)
        .flat_map(|frame| frame.lanes.iter())
        .any(|lane| lane.class_id.eq_ignore_ascii_case(class_id))
}

fn prepare_draft_for_replay(
    source: &CharacterDraft,
    history: &BuildHistory,
    level: u32,
) -> CharacterDraft {
    let mut d = source.clone();
    d.build_history = None;
    d.preparations.clear();
    d.advancement.retain(|f| f.character_level <= level);
    d.acquired_templates
        .retain(|step| step.acquired_at_level <= level);
    if history
        .events
        .iter()
        .any(|event| matches!(event.action, Acquisition::RangerFavoredEnemy { .. }))
    {
        d.favored_enemies.clear();
    } else {
        let ranger = d.level_in_class("Ranger");
        d.favored_enemies
            .retain(|record| record.ranger_level <= ranger);
    }
    d.stats = history.initial_stats.clone();
    d.alignment = history.initial_alignment.clone();
    d.skills.clear();
    d.magic_skill_reconciliations.clear();
    d.spells.clear();
    d.abilities.clear();
    if history
        .events
        .iter()
        .any(|event| matches!(event.action, Acquisition::RogueSkillMastery { .. }))
    {
        d.skill_mastery.clear();
    }
    d.choices.clear();
    // Native historical mastery is reconstructed from its acquisition,
    // never copied backward from the final materialized selection.
    if history
        .events
        .iter()
        .any(|event| matches!(event.action, Acquisition::WuJenElementalMastery { .. }))
    {
        d.wu_jen_elemental_mastery = None;
    }
    for event in &history.events {
        if let Acquisition::WuJenBookAcquisition { class_level, .. } = &event.action {
            d.wu_jen_book_acquisitions.remove(class_level);
        }
        if let Acquisition::WuJenExtraSpellSecret { slot, .. } = &event.action {
            d.extra_wu_jen_spell_secrets.remove(slot);
        }
        if matches!(event.action, Acquisition::WuJenInitialTaboo { .. }) {
            d.wu_jen_taboos.remove(&1);
        }
        if let Acquisition::WuJenSpellSecret { class_level, .. } = &event.action {
            d.wu_jen_spell_secrets.remove(class_level);
            d.wu_jen_taboos.remove(class_level);
        }
    }
    d.active_states.clear();
    d.feat_acquired_at.clear();
    d.martial_training
        .acquisitions
        .retain(|a| a.character_level <= level);
    // Equipment and encounter state must never prove historical prerequisites.
    d.equipment.clear();
    d.equipment_modifiers.clear();
    d.equipment_base_items.clear();
    d.equip_slots.clear();
    d.class_play = Default::default();
    d.encounter_ledger = Default::default();
    d.wield_topology = Default::default();
    d
}

fn apply_rogue_skill_mastery(
    ctx: &mut ReplayCtx<'_>,
    level: u32,
    selection: u32,
    record: &SkillMasterySelection,
) -> CoreResult<()> {
    let acquired = ctx.source.advancement.iter().any(|frame| {
        frame.character_level == level
            && frame.lanes.iter().any(|lane| {
                lane.class_id.eq_ignore_ascii_case("Rogue")
                    && [10, 13, 16, 19].contains(&lane.class_level)
            })
    });
    let required = record
        .intelligence_modifier_at_selection
        .saturating_add(3)
        .max(0) as usize;
    let unique = record
        .skills
        .iter()
        .map(|skill| skill.to_ascii_lowercase())
        .collect::<BTreeSet<_>>();
    if !acquired
        || selection == 0
        || ctx.draft.skill_mastery.contains_key(&selection)
        || record.skills.len() != required
        || unique.len() != required
    {
        return Err(CoreError::rule_violation("Record one distinct correctly sized Skill Mastery selection in its actual Rogue special-ability acquisition frame"));
    }
    ctx.draft.skill_mastery.insert(selection, record.clone());
    Ok(())
}

fn apply_ranger_favored_enemy(
    ctx: &mut ReplayCtx<'_>,
    level: u32,
    record: &FavoredEnemyAcquisition,
) -> CoreResult<()> {
    let acquired = has_class_level_at_frame(
        &ctx.source.advancement,
        level,
        "Ranger",
        record.ranger_level,
    );
    if !acquired
        || [1, 5, 10, 15, 20]
            .get(ctx.draft.favored_enemies.len())
            .copied()
            != Some(record.ranger_level)
    {
        return Err(CoreError::rule_violation(
            "Acquire favored enemies in order in their actual Ranger milestone frames",
        ));
    }
    ctx.draft.favored_enemies.push(record.clone());
    Ok(())
}

fn apply_ranger_combat_style(
    ctx: &mut ReplayCtx<'_>,
    level: u32,
    style: RangerCombatStyle,
) -> CoreResult<()> {
    let acquired = has_class_level_at_frame(&ctx.source.advancement, level, "Ranger", 2);
    if !acquired
        || ctx.draft.abilities.iter().any(|(_, name)| {
            name.eq_ignore_ascii_case("Archery Combat Style")
                || name.eq_ignore_ascii_case("Two-Weapon Fighting Combat Style")
        })
    {
        return Err(CoreError::rule_violation(
            "Record one core combat style in the actual Ranger level-2 acquisition frame",
        ));
    }
    ctx.draft
        .abilities
        .push(("Special Ability".into(), style.ability_name().into()));
    Ok(())
}

fn apply_magic_mantle_skill_ranks(
    ctx: &mut ReplayCtx<'_>,
    level: u32,
    record: &MagicSkillReconciliation,
) -> CoreResult<()> {
    let d = &mut *ctx.draft;
    let original = d.skills.get(&record.skill).copied().unwrap_or(0.0);
    let additional = f64::from(record.prior_cross_class_points) / 2.0;
    let sources_valid = !record.mantle_sources.is_empty()
        && record.mantle_sources.iter().all(|(class, source)| {
            if class.eq_ignore_ascii_case("Ardent") {
                d.ardent_mantles.values().any(|mantle| {
                    mantle.mantle.eq_ignore_ascii_case("Magic")
                        && mantle.character_level <= level
                        && mantle.acquisition_class_level <= d.level_in_class("Ardent")
                        && mantle.source == *source
                })
            } else if class.eq_ignore_ascii_case("Divine Mind") {
                d.level_in_class("Divine Mind") > 0
                    && d.divine_mind_mantles.values().any(|mantle| {
                        mantle.mantle.eq_ignore_ascii_case("Magic")
                            && mantle.character_level <= level
                            && mantle.source == *source
                    })
            } else {
                false
            }
        });
    if !record.skill.eq_ignore_ascii_case("Use Magic Device")
        || record.character_level != level
        || !d.magic_skill_reconciliations.is_empty()
        || !sources_valid
        || record.source.trim().is_empty()
        || record.source.len() > 4000
        || !(1..=2000).contains(&record.prior_cross_class_points)
        || !original.is_finite()
        || original < additional
        || original != record.original_ranks
        || record.additional_ranks != additional
        || record.resulting_ranks != original + additional
        || record.resulting_ranks.fract() != 0.0
        || record.resulting_ranks > f64::from(level.saturating_add(3))
    {
        return Err(CoreError::rule_violation("Magic mantle rank acquisition requires original ordered UMD ranks, matching acquired source evidence and one bounded nonspending adjustment"));
    }
    d.skills
        .insert(record.skill.clone(), record.resulting_ranks);
    d.magic_skill_reconciliations.push(record.clone());
    Ok(())
}

fn apply_skill(draft: &mut CharacterDraft, name: &str, ranks: f64) -> CoreResult<()> {
    if !ranks.is_finite() || ranks <= 0.0 {
        return Err(CoreError::invalid_input(
            "Skill rank increments must be finite and positive",
        ));
    }
    let total = draft.skills.entry(name.to_owned()).or_default();
    *total += ranks;
    if !total.is_finite() {
        return Err(CoreError::overflow("Skill rank total overflow"));
    }
    Ok(())
}

fn apply_retrain_feat(
    draft: &mut CharacterDraft,
    level: u32,
    old: &str,
    new: &str,
) -> CoreResult<()> {
    let i = draft
        .abilities
        .iter()
        .position(|(c, n)| c == "FEAT" && n == old)
        .ok_or_else(|| CoreError::rule_violation("Retrained feat was not previously acquired"))?;
    draft.abilities[i].1 = new.to_owned();
    draft.feat_acquired_at.remove(old);
    draft.feat_acquired_at.insert(new.to_owned(), level);
    Ok(())
}

fn apply_ability_increase(draft: &mut CharacterDraft, ability: &str) -> CoreResult<()> {
    let score = draft
        .stats
        .get_mut(ability)
        .ok_or_else(|| CoreError::invalid_input("Unknown ability score"))?;
    *score = score
        .checked_add(1)
        .ok_or_else(|| CoreError::overflow("Ability score overflow"))?;
    Ok(())
}

fn apply_acquisition_event(ctx: &mut ReplayCtx<'_>, event: &BuildEvent) -> CoreResult<()> {
    let level = event.level;
    match &event.action {
        Acquisition::RogueSkillMastery { selection, record } => {
            apply_rogue_skill_mastery(ctx, level, *selection, record)
        }
        Acquisition::RangerFavoredEnemy { record } => {
            apply_ranger_favored_enemy(ctx, level, record)
        }
        Acquisition::RangerCombatStyle { style } => apply_ranger_combat_style(ctx, level, *style),
        Acquisition::MagicMantleSkillRanks { record } => {
            apply_magic_mantle_skill_ranks(ctx, level, record)
        }
        Acquisition::Skill { name, ranks } => apply_skill(ctx.draft, name, *ranks),
        Acquisition::PoolFeat { name, pool } => {
            ctx.draft.abilities.push((pool.clone(), name.clone()));
            ctx.draft.feat_acquired_at.insert(name.clone(), level);
            Ok(())
        }
        Acquisition::Feat { name } => {
            ctx.draft.abilities.push(("FEAT".into(), name.clone()));
            ctx.draft.feat_acquired_at.insert(name.clone(), level);
            Ok(())
        }
        Acquisition::RetrainFeat { old, new } => apply_retrain_feat(ctx.draft, level, old, new),
        Acquisition::Spell { spell } => {
            ctx.draft.spells.push(spell.clone());
            Ok(())
        }
        Acquisition::WizardLevelBook { record } => {
            arcane::apply_wizard_level_book(ctx, level, record)
        }
        Acquisition::WizardSpecialization { record } => {
            arcane::apply_wizard_specialization(ctx, level, record)
        }
        Acquisition::WizardInitialBook { record } => {
            arcane::apply_wizard_initial_book(ctx, level, record)
        }
        Acquisition::CoreSpontaneousSpell { index, record } => {
            arcane::apply_core_spontaneous_spell(ctx, level, *index, record)
        }
        Acquisition::Choice { key, value } => {
            ctx.draft.choices.insert(key.clone(), value.clone());
            Ok(())
        }
        Acquisition::WuJenElementalMastery { element } => {
            wu_jen::apply_elemental_mastery(ctx, level, *element)
        }
        Acquisition::WuJenSpellSecret {
            class_level,
            secret,
            taboo,
        } => wu_jen::apply_spell_secret(ctx, level, *class_level, secret, taboo),
        Acquisition::WuJenInitialTaboo { taboo } => wu_jen::apply_initial_taboo(ctx, level, taboo),
        Acquisition::WuJenBonusMetamagic { feat } => {
            wu_jen::apply_bonus_metamagic(ctx, level, feat)
        }
        Acquisition::WuJenExtraSpellSecret { slot, record } => {
            wu_jen::apply_extra_spell_secret(ctx, level, *slot, record)
        }
        Acquisition::WuJenBookAcquisition {
            class_level,
            record,
            spells,
        } => wu_jen::apply_book_acquisition(ctx, level, *class_level, record, spells),
        Acquisition::WuJenCopiedSpell { writing, spell, .. } => {
            wu_jen::apply_copied_spell(ctx, level, writing, spell)
        }
        Acquisition::WuJenReconstructedSpell {
            operation,
            spell,
            source_book,
        } => {
            wu_jen::apply_reconstructed_spell(ctx, level, operation, spell, source_book.as_deref())
        }
        Acquisition::Evidence { statement } => {
            ctx.draft.active_states.push(statement.clone());
            Ok(())
        }
        Acquisition::AbilityIncrease { ability } => apply_ability_increase(ctx.draft, ability),
    }
}

impl CharacterDraft {
    /// Materialize only recorded acquisitions, never final-state skills/feats at an earlier level.
    pub fn build_at(&self, level: u32, event_limit: usize) -> CoreResult<Self> {
        let history = self
            .build_history
            .as_ref()
            .ok_or_else(|| CoreError::missing_evidence("Acquisition history is missing"))?;
        let mut draft = prepare_draft_for_replay(self, history, level);
        let mut state = ReplayState::default();
        let mut ctx = ReplayCtx {
            source: self,
            draft: &mut draft,
            state: &mut state,
        };
        let mut previous = 0;
        for event in history.events.iter().take(event_limit) {
            if event.level == 0 || event.level < previous || event.level > self.total_level() {
                return Err(CoreError::invalid_input(
                    "Acquisition events must be ordered and belong to recorded character levels",
                ));
            }
            previous = event.level;
            if event.level > level {
                continue;
            }
            apply_acquisition_event(&mut ctx, event)?;
        }
        Ok(draft)
    }

    /// Final projection preserves current equipment and encounter state, separately from acquisitions.
    pub fn materialized(&self) -> CoreResult<Self> {
        let mut d = match &self.build_history {
            Some(h) => self.build_at(self.total_level(), h.events.len())?,
            None => self.clone(),
        };
        d.preparations = self.preparations.clone();
        d.class_play = self.class_play.clone();
        d.encounter_ledger = self.encounter_ledger.clone();
        d.wield_topology = self.wield_topology;
        d.equipment = self.equipment.clone();
        d.equipment_modifiers = self.equipment_modifiers.clone();
        d.equipment_base_items = self.equipment_base_items.clone();
        d.equip_slots = self.equip_slots.clone();
        Ok(d)
    }

    pub fn refresh_build_projection(&mut self) -> CoreResult<()> {
        let history = self.build_history.clone();
        let preparations = self.preparations.clone();
        let mut d = self.materialized()?;
        d.build_history = history;
        d.preparations = preparations;
        *self = d;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::{Acquisition, BuildEvent, BuildHistory};
    use crate::weapon_modes::WieldTopology;
    use std::collections::BTreeMap;

    #[test]
    fn replay_clears_wield_topology_and_encounter_ledger_while_materialized_preserves_them() {
        let mut draft = CharacterDraft {
            advancement: vec![crate::AdvancementFrame::single(1, "Fighter", 1, 10, 0)],
            wield_topology: WieldTopology::BucklerSharedHand {
                suppress_shield_ac_until_next_turn: true,
                unhindering: false,
            },
            build_history: Some(BuildHistory {
                initial_stats: BTreeMap::from([("STR".to_string(), 14)]),
                initial_alignment: "N".to_string(),
                recorded_through: 1,
                events: vec![BuildEvent {
                    level: 1,
                    action: Acquisition::Feat {
                        name: "Power Attack".to_string(),
                    },
                }],
            }),
            ..CharacterDraft::default()
        };
        draft.encounter_ledger.clock.round = 7;

        let replayed = match draft.build_at(1, 1) {
            Ok(d) => d,
            Err(err) => panic!("build_at(1, 1) failed: {err}"),
        };
        assert_eq!(replayed.wield_topology, WieldTopology::OneHanded);
        assert_eq!(replayed.encounter_ledger.clock.round, 1);

        let mat = match draft.materialized() {
            Ok(d) => d,
            Err(err) => panic!("materialized() failed: {err}"),
        };
        assert_eq!(mat.wield_topology, draft.wield_topology);
        assert_eq!(mat.encounter_ledger.clock.round, 7);
    }
}
