use super::{
    learned_spells, resolve_feature_values_checked, sudden_pool, sudden_slots_checked,
    validate_replacements, ResolvedClassFeature, SuddenReplacement,
};
use crate::{CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::magic::*;
use pcgen_core::CompiledRulePack;
use pcgen_engine_core::play_queries::class_features::{same_feat, selected_level};
use serde::Serialize;

impl Engine {
    /// Initiative order and the just-made original check are supplied by the
    /// encounter controller; this transaction does not spend a turn action.
    pub fn reroll_watchful_spirit_initiative(
        &self,
        draft: &CharacterDraft,
        event: &str,
        source: &str,
        original: u32,
        reroll: u32,
        immediate_before_order_known: bool,
    ) -> EngineResult<crate::class_play::PlayResult> {
        if draft.level_in_class("Wu Jen") == 0 {
            return Err(EngineError::rule_failure(
                "Watchful Spirit requires a Wu Jen level",
            ));
        }
        if !immediate_before_order_known
            || !(1..=20).contains(&original)
            || !(1..=20).contains(&reroll)
        {
            return Err(EngineError::invalid_input("Supply both initiative d20 rolls and confirm immediate use before initiative order is known"));
        }
        if event.trim().is_empty()
            || event.len() > 200
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err(EngineError::invalid_input(
                "Identify the original initiative event and its timing source",
            ));
        }
        if draft
            .class_play
            .arcane
            .watchful_spirit_initiative
            .contains_key(event)
        {
            return Err(EngineError::rule_failure(
                "Watchful Spirit already rerolled this initiative event",
            ));
        }
        let native = draft.class_play.scene.native_initiative_checks.get(event);
        if draft.class_play.psionics.fate_aura_uses.iter().any(|used| {
            used.roll == FateAuraRoll::Initiative
                && used.recipient == "self"
                && used.subject == event
        }) || draft
            .class_play
            .psionics
            .fate_mantle_uses
            .iter()
            .any(|used| used.event == event)
        {
            return Err(EngineError::needs_ruling("Watchful Spirit combined with an already spent Fate initiative bonus needs explicit selected-die ordering support"));
        }
        if native.is_some_and(|check| {
            check.die != original || check.seconds != draft.class_play.scene.encounter.seconds
        }) {
            return Err(EngineError::rule_failure(
                "Use the original native initiative die immediately at its recorded encounter time",
            ));
        }
        let snapshot = self.evaluate(draft);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let guardian = self.pack().entities.iter().any(|feat| {
            (feat.name.eq_ignore_ascii_case("Guardian Spirit")
                || feat.id.key.eq_ignore_ascii_case("guardian_spirit"))
                && crate::effects::ability_matches_draft(self.pack(), draft, feat)
        });
        let limit = if guardian { 2 } else { 1 };
        let mut state = draft.class_play.clone();
        let self_actor = pcgen_core::mechanisms::ActorId::new("self");
        let ws_pool = pcgen_core::mechanisms::PoolId::new(
            crate::item_casting::ledger::WATCHFUL_SPIRIT_INITIATIVE_POOL_ID,
        );
        let ledger_pool =
            draft
                .encounter_ledger
                .pools
                .get(&pcgen_core::encounter_ledger::PoolKey::new(
                    self_actor, ws_pool,
                ));
        if ledger_pool.is_some_and(|pool| pool.remaining() == 0) {
            return Err(EngineError::rule_failure(
                "No Watchful Spirit initiative rerolls remain today",
            ));
        }
        let mirror_used = state
            .scene
            .resources
            .daily
            .get("watchful_spirit_initiative")
            .copied()
            .unwrap_or(0);
        let used = mirror_used.max(ledger_pool.map_or(0, |pool| pool.spent));
        if used >= limit {
            return Err(EngineError::rule_failure(
                "No Watchful Spirit initiative rerolls remain today",
            ));
        }
        let selected = original.max(reroll);
        let modifier = native.map_or(snapshot.initiative, |check| check.modifier);
        let total = i64::from(selected) + i64::from(modifier);
        let seconds = state.scene.encounter.seconds;
        state.arcane.watchful_spirit_initiative.insert(
            event.into(),
            WatchfulSpiritInitiative {
                source: source.into(),
                original,
                reroll,
                selected,
                modifier,
                total,
                seconds,
            },
        );
        state
            .scene
            .resources
            .daily
            .insert("watchful_spirit_initiative".into(), used + 1);
        let mut next_ledger = draft.encounter_ledger.clone();
        crate::item_casting::ledger::sync_class_feature_daily_pools_to_ledger(
            self,
            draft,
            &state,
            &mut next_ledger,
        )?;
        crate::primitives::sla::finish_ledger_checked(
            state,
            next_ledger,
            true,
            vec![format!(
                "Watchful Spirit initiative {event}: keep {selected} from {original}/{reroll}, modifier {:+}, total {total}; daily use {}/{limit}. No turn action spent. Original-check timing confirmed by: {source}",
                modifier,
                used + 1
            )],
        )
    }
    /// PHB II p.7: an acquired Beguiler Advanced Learning spell is permanent.
    pub fn require_beguiler_learning_choice_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> EngineResult<()> {
        learned_spells(self.pack(), self.effect_index(), after, "Beguiler")?;
        let Some(learning) = self
            .class_magic("Beguiler")
            .and_then(|magic| magic.advanced_learning.as_ref())
        else {
            return Ok(());
        };
        for level in learning
            .levels
            .iter()
            .copied()
            .filter(|level| *level <= before.level_in_class("Beguiler"))
        {
            if !self.beguiler_learning_choice_is_permanent(before, level) {
                continue;
            }
            let key = format!("Beguiler.AdvancedLearning.{level}");
            let old = before.choices.get(&key).ok_or_else(|| {
                EngineError::missing_evidence("Original acquired Beguiler spell unavailable")
            })?;
            if after
                .choices
                .get(&key)
                .is_none_or(|new| !new.trim().eq_ignore_ascii_case(old.trim()))
            {
                return Err(EngineError::rule_failure(format!("Beguiler Advanced Learning at class level {level} permanently adds {old}; ordinary editing cannot remove or replace it")));
            }
        }
        Ok(())
    }
    pub fn beguiler_learning_choice_is_permanent(&self, d: &CharacterDraft, level: u32) -> bool {
        if level > d.level_in_class("Beguiler") {
            return false;
        }
        let key = format!("Beguiler.AdvancedLearning.{level}");
        let mut isolated = d.clone();
        isolated.choices.retain(|choice, _| {
            !choice.starts_with("Beguiler.AdvancedLearning.") || choice == &key
        });
        let Ok(spells) = learned_spells(self.pack(), self.effect_index(), &isolated, "Beguiler")
        else {
            return false;
        };
        let Some((name, _)) = spells.first() else {
            return false;
        };
        !d.choices.iter().any(|(prior, value)| {
            prior
                .strip_prefix("Beguiler.AdvancedLearning.")
                .and_then(|number| number.parse::<u32>().ok())
                .is_some_and(|prior_level| {
                    prior_level < level
                        && value.trim().eq_ignore_ascii_case(name)
                        && self.beguiler_learning_choice_is_permanent(d, prior_level)
                })
        })
    }
    /// CAr p.14: an acquired Warmage Advanced Learning spell is permanent.
    /// This protects ordinary persisted edits; historical corrections and
    /// explicitly sourced retraining need their own transactions.
    pub fn require_warmage_learning_choice_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> EngineResult<()> {
        learned_spells(self.pack(), self.effect_index(), after, "Warmage")?;
        let level = before.level_in_class("Warmage");
        if level == 0 {
            return Ok(());
        }
        let Some(learning) = self
            .class_magic("Warmage")
            .and_then(|magic| magic.advanced_learning.as_ref())
        else {
            return Ok(());
        };
        for acquired in learning
            .levels
            .iter()
            .filter(|acquired| **acquired <= level)
        {
            let key = format!("Warmage.AdvancedLearning.{acquired}");
            let Some(old) = before
                .choices
                .get(&key)
                .filter(|spell| !spell.trim().is_empty())
            else {
                continue;
            };
            if !self.warmage_learning_choice_is_permanent(before, *acquired) {
                continue;
            }
            if after
                .choices
                .get(&key)
                .is_none_or(|new| !new.trim().eq_ignore_ascii_case(old.trim()))
            {
                return Err(EngineError::rule_failure(format!("Warmage Advanced Learning at class level {acquired} permanently adds {old}; ordinary editing cannot remove or replace that selection")));
            }
        }
        Ok(())
    }
    /// A nonempty editor field alone does not establish a legal acquisition.
    /// Isolate this slot so unrelated invalid input cannot unlock valid spells.
    pub fn warmage_learning_choice_is_permanent(&self, d: &CharacterDraft, level: u32) -> bool {
        if level > d.level_in_class("Warmage") {
            return false;
        }
        let key = format!("Warmage.AdvancedLearning.{level}");
        let mut isolated = d.clone();
        isolated
            .choices
            .retain(|choice, _| !choice.starts_with("Warmage.AdvancedLearning.") || choice == &key);
        let Ok(spells) = learned_spells(self.pack(), self.effect_index(), &isolated, "Warmage")
        else {
            return false;
        };
        let Some((name, _)) = spells.first() else {
            return false;
        };
        // A duplicate later slot was never a second acquisition of a new spell.
        !d.choices.iter().any(|(prior, value)| {
            prior
                .strip_prefix("Warmage.AdvancedLearning.")
                .and_then(|number| number.parse::<u32>().ok())
                .is_some_and(|prior_level| {
                    prior_level < level
                        && value.trim().eq_ignore_ascii_case(name)
                        && self.warmage_learning_choice_is_permanent(d, prior_level)
                })
        })
    }
}

pub(crate) fn improved_cost(pack: &CompiledRulePack, draft: &CharacterDraft, cost: u32) -> u32 {
    let reduced = crate::engine::effective_class_levels(pack, draft)
        .iter()
        .any(|l| {
            crate::magic::class_magic(pack, &l.class_id)
                .is_some_and(|m| m.improved_metamagic.is_some_and(|n| l.level >= n))
        });
    if reduced && cost > 0 {
        cost.saturating_sub(1).max(1)
    } else {
        cost
    }
}
pub(crate) fn instant_uses(pack: &CompiledRulePack, draft: &CharacterDraft) -> u32 {
    crate::engine::effective_class_levels(pack, draft)
        .iter()
        .filter_map(|l| {
            crate::magic::class_magic(pack, &l.class_id).and_then(|m| {
                m.instant_metamagic
                    .iter()
                    .filter(|t| t.level <= l.level)
                    .max_by_key(|t| t.level)
                    .map(|t| t.uses)
            })
        })
        .max()
        .unwrap_or(0)
}
pub(crate) fn sudden_granted(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    rule: SpellRule,
) -> bool {
    if !draft.abilities.is_empty()
        && pack.entities.iter().rev().any(|e| {
            e.metadata.sudden_rule == Some(rule)
                && crate::effects::ability_matches_draft(pack, draft, e)
        })
    {
        return true;
    }
    crate::engine::effective_class_levels(pack, draft)
        .iter()
        .any(|l| {
            crate::magic::class_magic(pack, &l.class_id).is_some_and(|m| {
                m.sudden_grants
                    .iter()
                    .any(|g| l.level >= g.level && g.rule == rule)
            })
        })
}
#[derive(Debug, Serialize)]
pub struct FeatureSummary {
    pub class_id: String,
    pub level: u32,
    pub features: Vec<FeatureLevel>,
    pub choices: Vec<String>,
}
impl Engine {
    pub fn class_features(&self, draft: &CharacterDraft) -> Vec<FeatureSummary> {
        crate::engine::effective_class_levels(self.pack(), draft)
            .iter()
            .filter_map(|l| {
                let m = self.class_magic(&l.class_id)?;
                Some(FeatureSummary {
                    class_id: l.class_id.clone(),
                    level: l.level,
                    features: m
                        .progression
                        .iter()
                        .filter(|f| f.level <= l.level)
                        .cloned()
                        .map(|mut feature| {
                            if l.class_id.eq_ignore_ascii_case("Bard") && draft.class_play.bard.bardic_knack_source.is_some() && feature.level==1 {
                                feature.name=feature.name.split(',').map(str::trim).filter(|name|!name.eq_ignore_ascii_case("bardic knowledge")).collect::<Vec<_>>().join(", ");
                                if let Some(start)=feature.summary.find("Bardic knowledge uses ") {
                                    if let Some(end)=feature.summary[start..].find(". ") {feature.summary.replace_range(start..start+end+2,"");}
                                }
                                feature.summary.push_str(" Bardic Knack (PHB II p.35) replaces Bardic Knowledge: rolled skill checks may substitute rounded-up half Bard level; take 10 and training use actual ranks.");
                                feature.coverage.note="Bardic Knowledge surrendered by source-recorded Bardic Knack selection. Shared and specified specialized skill checks implemented and verified; remaining consumers and historical acquisition remain partial. Other composite-row grants retain their separate implementation boundaries.".into();
                            }
                            if l.class_id.eq_ignore_ascii_case("Cleric") && feature.level==1 {
                                if let Some(record)=&draft.class_play.divine.cleric_war_weapon {
                                    feature.summary.push_str(&format!(" Recorded War-domain weapon: {}; this source currently active: {}. Independent feat choices remain separate.",record.weapon,crate::cleric_war::active_grant(draft).is_some()));
                                }
                                if let Some(choice)=&draft.class_play.divine.spontaneous_domain_casting {
                                    feature.summary=feature.summary.replace("Spontaneous cure/inflict conversion consumes a non-domain prepared spell of the same or higher level.","Spontaneous Domain Casting (PHB II p.37) replaces spontaneous cure/inflict conversion: surrender an ordinary prepared spell for a selected-domain spell of the same or lower level. Same-level cure/inflict spells matching original polarity may occupy domain slots.");
                                    feature.summary.push_str(&format!(" Permanent conversion domain: {}. Current access: {}. Original cure/inflict polarity: {}.",choice.domain,draft.domains.iter().any(|domain|domain.eq_ignore_ascii_case(&choice.domain)),match choice.original_cure {Some(true)=>"cure",Some(false)=>"inflict",None=>"not recorded"}));
                                    feature.coverage.note.push_str(" Active alternative: source-recorded Spontaneous Domain Casting; native conversion, extra domain preparation and explicit-origin payments are implemented and verified. Metamagic, legacy consumers, historical replay and exceptional domain identities remain boundary-scoped. The surrendered conversion is not granted by this summary.");
                                }
                            }
                            if l.class_id.eq_ignore_ascii_case("Hexblade") && draft.class_play.companions.dark_companion.is_some() && feature.name.eq_ignore_ascii_case("Familiar") {
                                feature.name="Dark Companion".into();
                                feature.summary="PHB II p.47: replaces the Hexblade familiar. Create in 24 hours with 100 gp magical materials; a noncreature companion sharing the owner's movement modes, imposing -2 AC and saves on adjacent enemies while occupying its own square. Can be suppressed/dispelled; dispelled companion reforms after 24 hours. Mandatory adjacent recall on loss of line of effect or beyond 120 feet at owner-turn start.".into();
                                feature.coverage.note="Native creation, movement, suppression, dispel, recall and AC/save consumers are implemented and verified. Additional movement budgets, geometry, automatic return-square selection and remaining external consumers are boundary-scoped. Selection alone does not create the companion. Other classes' familiar grants remain independent.".into();
                            }
                            feature
                        })
                        .collect(),
                    choices: m
                        .advanced_learning
                        .iter()
                        .flat_map(|r| r.levels.iter())
                        .filter(|n| **n <= l.level)
                        .map(|n| format!("{}.AdvancedLearning.{n}", l.class_id))
                        .collect(),
                })
            })
            .collect()
    }
}

impl Engine {
    /// CAr p.14 grants a replacement feat, not a freely reselectable daily option.
    /// Only an established legal selection is protected; correcting an invalid
    /// imported draft must not turn its editor text into an acquired feat.
    pub fn require_warmage_sudden_choice_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> EngineResult<()> {
        let Some(magic) = self.class_magic("Warmage") else {
            return Ok(());
        };
        let mut previous = Vec::new();
        for grant in &magic.sudden_grants {
            let Some(at) = before
                .advancement
                .iter()
                .find(|frame| {
                    frame.lanes.iter().any(|lane| {
                        lane.class_id.eq_ignore_ascii_case("Warmage")
                            && lane.class_level == grant.level
                    })
                })
                .map(|frame| frame.character_level)
            else {
                continue;
            };
            let mut acquired = before.clone();
            acquired
                .advancement
                .retain(|frame| frame.character_level <= at);
            acquired.abilities.retain(|(pool, name)| {
                selected_level(self.pack(), before, pool, name).is_none_or(|level| level <= at)
            });
            // Later unfinished replacement fields cannot invalidate a feat
            // already legally acquired at this earlier advancement frame.
            for entity in &self.pack().entities {
                if let Some(class_magic) = &entity.metadata.class_magic {
                    for later in &class_magic.sudden_grants {
                        if acquired.level_in_class(&entity.name) < later.level {
                            let future = sudden_pool(&entity.name, later.level);
                            acquired
                                .abilities
                                .retain(|(pool, _)| !pool.eq_ignore_ascii_case(&future));
                        }
                    }
                }
            }
            let Ok(slots) = sudden_slots_checked(self.pack(), self.effect_index(), &acquired)
            else {
                continue;
            };
            if validate_replacements(self.pack(), self.effect_index(), &acquired).is_err() {
                continue;
            }
            let pool = sudden_pool("Warmage", grant.level);
            previous.extend(
                slots
                    .into_iter()
                    .filter(|slot| slot.pool.eq_ignore_ascii_case(&pool)),
            );
        }
        let retained = sudden_slots_checked(self.pack(), self.effect_index(), after)?;
        for slot in previous
            .iter()
            .filter(|slot| slot.class_id.eq_ignore_ascii_case("Warmage"))
        {
            let Some(name) = &slot.selected else {
                continue;
            };
            if !retained.iter().any(|new| {
                new.pool.eq_ignore_ascii_case(&slot.pool)
                    && new.available
                    && new
                        .selected
                        .as_ref()
                        .is_some_and(|selected| same_feat(selected, name))
            }) {
                return Err(EngineError::rule_failure(format!("Ordinary editing cannot remove or replace the acquired Warmage bonus feat {name} at class level {}; a sourced feat/history transition is required",slot.class_level)));
            }
        }
        Ok(())
    }
    pub fn sudden_replacements(
        &self,
        draft: &CharacterDraft,
    ) -> EngineResult<Vec<SuddenReplacement>> {
        sudden_slots_checked(self.pack(), self.effect_index(), draft)
    }
}

impl Engine {
    pub fn class_proficiencies(&self, draft: &CharacterDraft) -> Vec<ProficiencyGrant> {
        crate::engine::effective_class_levels(self.pack(), draft)
            .iter()
            .flat_map(|l| {
                self.class_magic(&l.class_id)
                    .into_iter()
                    .flat_map(|m| m.proficiencies.iter())
                    .filter(|g| g.level <= l.level)
                    .cloned()
            })
            .collect()
    }
}

impl Engine {
    pub fn class_feature_values(
        &self,
        d: &CharacterDraft,
    ) -> EngineResult<Vec<ResolvedClassFeature>> {
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        resolve_feature_values_checked(self.pack(), d, &snapshot.stats)
    }
}

impl Engine {
    /// PHB II p.37: acquisition only; not a conversion, spell grant or preparation.
    pub fn select_spontaneous_domain_casting(
        &self,
        d: &CharacterDraft,
        domain: &str,
        source: &str,
        historical: bool,
    ) -> EngineResult<crate::class_play::PlayResult> {
        if d.level_in_class("Cleric") == 0
            || source.trim().is_empty()
            || source.len() > 1000
            || d.class_play.divine.spontaneous_domain_casting.is_some()
        {
            return Err(EngineError::rule_failure("Select Spontaneous Domain Casting at Cleric 1 with its actual acquisition source; an existing permanent choice cannot be overwritten"));
        }
        if d.level_in_class("Cleric") > 1 && !historical {
            return Err(EngineError::rule_failure(
                "Confirm actual Cleric-1 selection; this does not grant later-level retraining",
            ));
        }
        let selected = d
            .domains
            .iter()
            .find(|name| name.eq_ignore_ascii_case(domain.trim()))
            .ok_or_else(|| {
                EngineError::invalid_input(
                    "Choose one of the character's selected domains, not an offered deity domain",
                )
            })?;
        if !self
            .pack()
            .domains
            .keys()
            .any(|name| name.eq_ignore_ascii_case(selected))
        {
            return Err(EngineError::rule_data(
                "The selected domain is not available in the active native catalog",
            ));
        }
        let mut state = d.class_play.clone();
        state.divine.spontaneous_domain_casting =
            Some(pcgen_core::class_play::SpontaneousDomainCasting {
                domain: selected.clone(),
                source: source.trim().into(),
                selected_at: state.scene.encounter.seconds,
                original_cure: state
                    .divine
                    .cleric_polarity
                    .as_ref()
                    .map(|record| record.cure),
                polarity_source: state
                    .divine
                    .cleric_polarity
                    .as_ref()
                    .map(|record| record.source.clone()),
                context: Some(pcgen_core::class_play::SpontaneousDomainContext {
                    alignment: d.alignment.clone(),
                    deity: d.deity.clone(),
                }),
            });
        crate::primitives::sla::finish_checked(state,true,vec![format!("Spontaneous Domain Casting selected for {selected}. This records the permanent replacement choice; native conversion and additional domain preparation use their own operations and current implementation boundaries. No spell or resource granted. Source: {source}")])
    }
}

impl Engine {
    /// Bind current preparation counts to their actual slot origins before any
    /// copy is spent. This does not prepare spells or grant slot capacity.
    pub fn record_cleric_preparation_kinds(
        &self,
        d: &CharacterDraft,
        spell: &str,
        ordinary: u32,
        domain: u32,
        source: &str,
        actual: bool,
    ) -> EngineResult<crate::class_play::PlayResult> {
        if !actual
            || d.level_in_class("Cleric") == 0
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err(EngineError::invalid_input(
                "Record the actual current Cleric preparation-slot provenance and source",
            ));
        }
        let definition = self
            .pack()
            .spells
            .values()
            .find(|s| {
                s.id.eq_ignore_ascii_case(spell.trim()) || s.name.eq_ignore_ascii_case(spell.trim())
            })
            .ok_or_else(|| {
                EngineError::invalid_input("Choose a native spell with current Cleric preparations")
            })?;
        let copies = d.prepared_copies("Cleric", &definition.name)?;
        if copies == 0 || ordinary.checked_add(domain) != Some(copies) || copies > 10000 {
            return Err(EngineError::invalid_input("Ordinary and domain copies must exactly partition the current positive prepared count"));
        }
        let key = format!("cleric|{}", definition.name.to_ascii_lowercase());
        if d.encounter_ledger.prepared_spell_spent(&key) > 0 {
            return Err(EngineError::rule_failure("Record slot provenance before spending any copy; aggregate expenditure does not identify which slot was consumed"));
        }
        if d.class_play
            .divine
            .cleric_preparation_kinds
            .contains_key(&key)
        {
            return Err(EngineError::rule_failure("Current preparation provenance already recorded; do not overwrite its actual slot origins"));
        }
        let level = definition
            .class_levels
            .iter()
            .find(|(class, _)| class.eq_ignore_ascii_case("Cleric"))
            .map(|(_, level)| *level)
            .ok_or_else(|| {
                EngineError::rule_data(
                    "Domain-only preparations need their own native domain-list level identity",
                )
            })?;
        if domain > 1 {
            return Err(EngineError::needs_ruling("This ordinary-list preparation record supports at most one domain copy of a spell; reconcile exceptional domain capacity separately"));
        }
        let existing = d
            .class_play
            .divine
            .cleric_preparation_kinds
            .values()
            .filter(|record| record.level == level)
            .try_fold(0u32, |sum, record| sum.checked_add(record.domain))
            .ok_or_else(|| EngineError::overflow("Domain preparation count overflow"))?;
        if domain > 0 && (level == 0 || existing.checked_add(domain).is_none_or(|count| count > 1))
        {
            return Err(EngineError::rule_failure("The standard Cleric has one additional domain preparation per nonzero spell level across all spells, not one per domain or spell"));
        }

        let mut state = d.class_play.clone();
        let now = state.scene.encounter.seconds;
        state.divine.cleric_preparation_kinds.insert(
            key,
            pcgen_core::class_play::ClericPreparationKinds {
                spell: definition.name.clone(),
                level,
                copies,
                ordinary,
                domain,
                source: source.trim().into(),
                seconds: now,
                ordinary_spent: 0,
                domain_spent: 0,
                spending_history: Vec::new(),
            },
        );
        crate::primitives::sla::finish_checked(state,true,vec![format!("Current Cleric {} preparations classified: {ordinary} ordinary, {domain} domain, total {copies}. No preparation or slot granted; this source record alone does not execute spontaneous conversion. Source: {source}",definition.name)])
    }
}
