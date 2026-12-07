use super::wu_jen_spellbooks::GuardianSpiritSaveRoll;
use crate::{CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::magic::*;
use pcgen_engine_core::play_queries::class_features::same_feat;

impl Engine {
    pub fn extra_spell_secret_count(&self, draft: &CharacterDraft) -> usize {
        draft
            .abilities
            .iter()
            .filter(|(_, name)| {
                self.pack().entities.iter().any(|feat| {
                    feat.name.eq_ignore_ascii_case("Extra Spell Secret")
                        && (same_feat(name, &feat.name) || same_feat(name, &feat.id.key))
                })
            })
            .count()
    }
    pub(super) fn extra_spell_secret_history_sources(
        &self,
        draft: &CharacterDraft,
    ) -> EngineResult<Vec<usize>> {
        use pcgen_core::build::Acquisition;
        let history = draft.build_history.as_ref().ok_or_else(|| {
            EngineError::missing_evidence("Extra Spell Secret acquisition history is missing")
        })?;
        let definition = self
            .pack()
            .entities
            .iter()
            .find(|feat| feat.name.eq_ignore_ascii_case("Extra Spell Secret"))
            .ok_or_else(|| {
                EngineError::rule_data("Extra Spell Secret feat definition unavailable")
            })?;
        let matches =
            |name: &str| same_feat(name, &definition.name) || same_feat(name, &definition.id.key);
        let mut active = Vec::new();
        for (index, event) in history.events.iter().enumerate() {
            match &event.action {
                Acquisition::Feat { name } if matches(name) => active.push(index),
                Acquisition::RetrainFeat { old, new } => {
                    if matches(old) {
                        if active.is_empty() {
                            return Err(EngineError::rule_failure(
                                "Extra Spell Secret retraining has no prior feat acquisition",
                            ));
                        }
                        active.remove(0);
                    }
                    if matches(new) {
                        active.push(index);
                    }
                }
                _ => {}
            }
        }
        Ok(active)
    }
    fn select_extra_wu_jen_spell_secret_historical(
        &self,
        draft: &CharacterDraft,
        history: &pcgen_core::build::BuildHistory,
        slot: u32,
        spell: &str,
        modification: SpellRule,
        taboo: &str,
    ) -> EngineResult<CharacterDraft> {
        let sources = self.extra_spell_secret_history_sources(draft)?;
        let feat_index = *sources.get((slot - 1) as usize).ok_or_else(|| {
            EngineError::missing_evidence(
                "This extra-secret feat instance lacks a recorded acquisition source",
            )
        })?;
        let acquired = history.events[feat_index].level;
        if history.recorded_through < acquired {
            return Err(EngineError::missing_evidence(
                "Record history through the supporting Extra Spell Secret feat first",
            ));
        }
        let index = history
            .events
            .partition_point(|event| event.level <= acquired);
        let mut historical = draft.build_at(acquired, index)?;
        let wu_level = historical.level_in_class("Wu Jen");
        historical
            .wu_jen_spell_secrets
            .retain(|level, _| *level <= wu_level);
        historical
            .wu_jen_taboos
            .retain(|level, _| *level <= wu_level);
        historical
            .extra_wu_jen_spell_secrets
            .retain(|_, record| record.acquired_at <= acquired);
        historical
            .wu_jen_book_acquisitions
            .retain(|level, _| *level <= wu_level);
        let selected =
            self.select_extra_wu_jen_spell_secret(&historical, slot, spell, modification, taboo)?;
        let record = selected
            .extra_wu_jen_spell_secrets
            .get(&slot)
            .ok_or_else(|| EngineError::rule_failure("Validated extra secret disappeared"))?
            .clone();
        let mut updated = draft.clone();
        updated
            .build_history
            .as_mut()
            .ok_or_else(|| EngineError::missing_evidence("History disappeared"))?
            .events
            .insert(
                index,
                pcgen_core::build::BuildEvent {
                    level: acquired,
                    action: pcgen_core::build::Acquisition::WuJenExtraSpellSecret { slot, record },
                },
            );
        updated.refresh_build_projection()?;
        self.require_wu_jen_native_acquisitions(&updated)?;
        self.wu_jen_secret_modifications(&updated, "Wu Jen", spell)?;
        updated.class_play.revision = updated
            .class_play
            .revision
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        Ok(updated)
    }
    pub fn select_extra_wu_jen_spell_secret(
        &self,
        draft: &CharacterDraft,
        slot: u32,
        spell: &str,
        modification: SpellRule,
        taboo: &str,
    ) -> EngineResult<CharacterDraft> {
        if draft.level_in_class("Wu Jen") < 3 {
            return Err(EngineError::rule_failure(
                "Extra Spell Secret requires the Spell Secret class ability",
            ));
        }
        if slot == 0
            || slot as usize > self.extra_spell_secret_count(draft)
            || draft.extra_wu_jen_spell_secrets.contains_key(&slot)
        {
            return Err(EngineError::invalid_input("Select an unfilled ordinal belonging to an actually selected Extra Spell Secret feat"));
        }
        if let Some(history) = &draft.build_history {
            return self.select_extra_wu_jen_spell_secret_historical(
                draft,
                history,
                slot,
                spell,
                modification,
                taboo,
            );
        }
        if !matches!(
            modification,
            SpellRule::Enlarge | SpellRule::Extend | SpellRule::Still | SpellRule::Silent
        ) {
            return Err(EngineError::invalid_input(
                "Extra Spell Secret permits Enlarge, Extend, Still or Silent",
            ));
        }
        let snapshot = self.evaluate(draft);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let mut diagnostics = vec![];
        let levels = crate::magic::casting_levels(self.pack(), draft, &mut diagnostics);
        if !diagnostics.is_empty() {
            return Err(EngineError::rule_failure(diagnostics.join("; ")));
        }
        let can_cast_second = self.pack().classes.values().any(|class| {
            if !matches!(
                class.spell_power,
                pcgen_core::SpellPowerType::Arcane | pcgen_core::SpellPowerType::Divine
            ) {
                return false;
            }
            let Some(progression) = levels.get(&class.id) else {
                return false;
            };
            let Some(ability) = class.spellcasting_ability.as_ref() else {
                return false;
            };
            snapshot.stats.get(ability).copied().unwrap_or(0) >= 12
                && class
                    .spell_slots
                    .get(progression)
                    .is_some_and(|slots| slots.len() >= 3)
                && snapshot
                    .spell_slots
                    .get(&format!("{}|2", class.id))
                    .copied()
                    .unwrap_or(0)
                    > 0
        });
        if !can_cast_second {
            return Err(EngineError::rule_failure("Extra Spell Secret requires second-level spellcasting from an acquired arcane or divine track"));
        }
        let selected = self
            .spell_catalog_checked(draft, "Wu Jen")?
            .into_iter()
            .find(|entry| {
                entry.known && !entry.prohibited && entry.spell.eq_ignore_ascii_case(spell)
            })
            .ok_or_else(|| EngineError::rule_failure("Choose a known Wu Jen spell"))?;
        if self
            .wu_jen_secret_modifications(draft, "Wu Jen", &selected.spell)?
            .contains(&modification)
        {
            return Err(EngineError::rule_failure(
                "This spell already has that permanent modification",
            ));
        }
        let taboo = taboo.trim();
        if taboo.is_empty()
            || taboo.len() > 1000
            || draft
                .wu_jen_taboos
                .values()
                .any(|old| old.trim().eq_ignore_ascii_case(taboo))
            || draft
                .extra_wu_jen_spell_secrets
                .values()
                .any(|old| old.taboo.eq_ignore_ascii_case(taboo))
        {
            return Err(EngineError::invalid_input(
                "Choose an additional distinct taboo for this extra spell secret",
            ));
        }
        let mut updated = draft.clone();
        updated.extra_wu_jen_spell_secrets.insert(
            slot,
            ExtraWuJenSpellSecret {
                secret: WuJenSpellSecret {
                    spell: selected.spell,
                    modification,
                },
                taboo: taboo.into(),
                acquired_at: draft.total_level(),
            },
        );
        updated.class_play.revision = updated
            .class_play
            .revision
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        Ok(updated)
    }
    pub fn has_guardian_spirit(&self, draft: &CharacterDraft) -> bool {
        draft.level_in_class("Wu Jen") > 0
            && self.pack().entities.iter().any(|feat| {
                (feat.name.eq_ignore_ascii_case("Guardian Spirit")
                    || feat.id.key.eq_ignore_ascii_case("guardian_spirit"))
                    && crate::effects::ability_matches_draft(self.pack(), draft, feat)
            })
    }
    pub fn queue_guardian_spirit_spell_save(
        &self,
        draft: &CharacterDraft,
        casting: &str,
        reroll: u32,
        immediate_confirmed: bool,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let cast = draft
            .class_play
            .scene
            .cast_effects
            .get(casting)
            .ok_or_else(|| {
                EngineError::missing_evidence(
                    "Register the incoming spell before selecting Guardian Spirit",
                )
            })?;
        if !immediate_confirmed || !(1..=20).contains(&reroll) {
            return Err(EngineError::invalid_input("Guardian Spirit requires its feat, one unspent daily save reroll, an unresolved save and immediate-use confirmation; resolve other pending save rerolls first"));
        }
        if !self.has_guardian_spirit(draft)
            || draft
                .class_play
                .scene
                .resources
                .daily
                .get("guardian_spirit_save")
                .copied()
                .unwrap_or(0)
                >= 1
            || draft.class_play.arcane.guardian_spirit_save.is_some()
            || draft.class_play.combat.tactics.next_lucky_save.is_some()
            || cast.ended
            || cast.round >= cast.rounds
            || cast
                .bound_target
                .as_deref()
                .is_some_and(|target| target != "self")
            || cast
                .defense
                .as_ref()
                .is_none_or(|defense| defense.save == SaveKind::None)
            || cast.resolved.contains_key(&format!("{}:self", cast.round))
        {
            return Err(EngineError::rule_failure("Guardian Spirit requires its feat, one unspent daily save reroll, an unresolved save and immediate-use confirmation; resolve other pending save rerolls first"));
        }
        let mut state = draft.class_play.clone();
        state.arcane.guardian_spirit_save = Some(GuardianSpiritSave {
            kind: GuardianSpiritSaveKind::Spell,
            casting: casting.into(),
            round: cast.round,
            seconds: state.scene.encounter.seconds,
            reroll,
        });
        crate::primitives::sla::finish_checked(state,true,vec![format!("Guardian Spirit replacement d20 {reroll} queued for self against {casting}, round {}. One daily save use is spent only when the actual save is made; the replacement is used even if worse. Immediate use after the original roll must be confirmed before consequences commit.",cast.round)])
    }
    pub fn clear_guardian_spirit_save(
        &self,
        draft: &CharacterDraft,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let mut state = draft.class_play.clone();
        if state.arcane.guardian_spirit_save.take().is_none() {
            return Err(EngineError::rule_failure(
                "No pending Guardian Spirit save input to clear",
            ));
        }
        crate::primitives::sla::finish_checked(state,true,vec!["Pending Guardian Spirit save input cleared. No completed save was changed and no spent daily use was restored.".into()])
    }
    pub(crate) fn guardian_spirit_save_roll(
        &self,
        draft: &CharacterDraft,
        state: &mut pcgen_core::class_play::ClassPlay,
        req: GuardianSpiritSaveRoll<'_>,
        facts: &mut Vec<String>,
    ) -> EngineResult<u32> {
        let GuardianSpiritSaveRoll {
            kind,
            casting,
            round,
            original,
        } = req;
        if !state
            .arcane
            .guardian_spirit_save
            .as_ref()
            .is_some_and(|queued| {
                queued.kind == kind
                    && queued.casting == casting
                    && queued.round == round
                    && queued.seconds == state.scene.encounter.seconds
            })
        {
            return Ok(original);
        }
        let guardian_pool_key = pcgen_core::encounter_ledger::PoolKey::new(
            pcgen_core::mechanisms::ActorId::new("self"),
            pcgen_core::mechanisms::PoolId::new(
                crate::item_casting::ledger::GUARDIAN_SPIRIT_SAVE_POOL_ID,
            ),
        );
        if !self.has_guardian_spirit(draft)
            || draft
                .encounter_ledger
                .pools
                .get(&guardian_pool_key)
                .is_some_and(|pool| pool.remaining() == 0)
            || state
                .scene
                .resources
                .daily
                .get("guardian_spirit_save")
                .copied()
                .unwrap_or(0)
                >= 1
            || state.combat.tactics.next_lucky_save.is_some()
        {
            return Err(EngineError::rule_failure(
                "Guardian Spirit save eligibility changed or another save reroll is pending",
            ));
        }
        let queued =
            state.arcane.guardian_spirit_save.take().ok_or_else(|| {
                EngineError::missing_evidence("Guardian Spirit queue unavailable")
            })?;
        if !(1..=20).contains(&original) || !(1..=20).contains(&queued.reroll) {
            return Err(EngineError::invalid_input(
                "Guardian Spirit requires two valid save d20 rolls",
            ));
        }
        state
            .scene
            .resources
            .daily
            .insert("guardian_spirit_save".into(), 1);
        facts.push(format!("Guardian Spirit: original save d20 {original} replaced by {}, even if worse; one daily save reroll spent independently of Watchful Spirit initiative uses",queued.reroll));
        Ok(queued.reroll)
    }
    pub fn select_wu_jen_bonus_metamagic(
        &self,
        draft: &CharacterDraft,
        name: &str,
    ) -> EngineResult<CharacterDraft> {
        const POOL: &str = crate::bonus_feats::WU_JEN_BONUS_METAMAGIC_TRACK;
        let Some(&slot_level) =
            crate::bonus_feats::wu_jen_bonus_metamagic_levels(self.pack()).first()
        else {
            return Err(EngineError::rule_data(
                "Wu Jen bonus metamagic feat slot is absent from the active rules",
            ));
        };
        if draft.level_in_class("Wu Jen") < slot_level
            || draft.build_history.is_none() && draft.level_in_class("Wu Jen") != slot_level
        {
            return Err(EngineError::rule_failure(format!("Select the Wu Jen bonus metamagic feat at class level {slot_level} or through its actual historical acquisition frame")));
        }
        if draft
            .abilities
            .iter()
            .any(|(pool, _)| pool.eq_ignore_ascii_case(POOL))
        {
            return Err(EngineError::rule_failure(
                "The Wu Jen first-level bonus feat is already selected",
            ));
        }
        if let Some(history) = &draft.build_history {
            let acquired = draft
                .advancement
                .iter()
                .find(|frame| {
                    frame.lanes.iter().any(|lane| {
                        lane.class_id.eq_ignore_ascii_case("Wu Jen")
                            && lane.class_level == slot_level
                    })
                })
                .map(|frame| frame.character_level)
                .ok_or_else(|| {
                    EngineError::missing_evidence("Initial Wu Jen acquisition frame unavailable")
                })?;
            if history.recorded_through < acquired
                || history.events.iter().any(|event| {
                    matches!(
                        event.action,
                        pcgen_core::build::Acquisition::WuJenBonusMetamagic { .. }
                    )
                })
            {
                return Err(EngineError::rule_failure("Record history through the first Wu Jen frame and retain any existing bonus metamagic event"));
            }
            let index = history
                .events
                .partition_point(|event| event.level <= acquired);
            let historical = draft.build_at(acquired, index)?;
            let selected = self.select_wu_jen_bonus_metamagic(&historical, name)?;
            let feat = selected
                .abilities
                .iter()
                .find(|(pool, _)| pool.eq_ignore_ascii_case(POOL))
                .map(|(_, feat)| feat.clone())
                .ok_or_else(|| EngineError::rule_failure("Validated bonus feat disappeared"))?;
            let definition = self
                .pack()
                .entities
                .iter()
                .find(|entity| entity.name.eq_ignore_ascii_case(&feat))
                .ok_or_else(|| EngineError::rule_data("Validated feat definition disappeared"))?;
            let repeatable = self
                .pack()
                .abilities
                .get(&definition.id.key)
                .is_some_and(|ability| ability.multi == Some(true));
            if !repeatable && crate::effects::ability_matches_draft(self.pack(), draft, definition)
            {
                return Err(EngineError::rule_failure("This nonrepeatable feat was already acquired elsewhere; historical bonus selection cannot duplicate a later acquisition"));
            }
            let mut updated = draft.clone();
            updated
                .build_history
                .as_mut()
                .ok_or_else(|| EngineError::missing_evidence("History disappeared"))?
                .events
                .insert(
                    index,
                    pcgen_core::build::BuildEvent {
                        level: acquired,
                        action: pcgen_core::build::Acquisition::WuJenBonusMetamagic { feat },
                    },
                );
            updated.refresh_build_projection()?;
            self.require_wu_jen_native_acquisitions(&updated)?;
            updated.class_play.revision = updated
                .class_play
                .revision
                .checked_add(1)
                .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
            return Ok(updated);
        }
        let feat = self
            .pack()
            .entities
            .iter()
            .find(|feat| {
                feat.name.eq_ignore_ascii_case(name) || feat.id.key.eq_ignore_ascii_case(name)
            })
            .ok_or_else(|| EngineError::invalid_input("Unknown bonus metamagic feat"))?;
        if !feat
            .type_tags
            .iter()
            .any(|tag| tag.eq_ignore_ascii_case("Metamagic"))
        {
            return Err(EngineError::invalid_input(
                "Wu Jen's first-level bonus feat must be a metamagic feat",
            ));
        }
        let state = self.apply_effects(draft);
        if !state.diagnostics.is_empty() {
            return Err(EngineError::rule_failure(state.diagnostics.join("; ")));
        }
        let repeatable = self
            .pack()
            .abilities
            .get(&feat.id.key)
            .is_some_and(|ability| ability.multi == Some(true));
        if !repeatable && crate::effects::ability_matches_draft(self.pack(), draft, feat) {
            return Err(EngineError::rule_failure(
                "This nonrepeatable metamagic feat is already possessed",
            ));
        }
        if feat.requirements.iter().any(|requirement| {
            crate::effects::predicate_result(Some(requirement), draft, &state) != Some(true)
        }) {
            return Err(EngineError::rule_failure(
                "Wu Jen bonus metamagic prerequisites must be met at acquisition",
            ));
        }
        let mut updated = draft.clone();
        updated.abilities.push((POOL.into(), feat.name.clone()));
        updated
            .feat_acquired_at
            .entry(feat.name.clone())
            .or_insert(draft.total_level());
        updated.class_play.revision = updated
            .class_play
            .revision
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        Ok(updated)
    }
}
