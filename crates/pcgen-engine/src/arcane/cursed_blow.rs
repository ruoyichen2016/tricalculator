//! Dragon 353 pp.84–85: literal printed curse policy, with explicit adjudication.
use crate::{
    class_play::PlayResult,
    primitives::{
        ledger_error_to_engine_error,
        timed::{sync_ledger_clock_from_seconds, SECONDS_PER_ROUND},
    },
    CharacterDraft, CharacterSnapshot, Engine, EngineError, EngineResult,
};
use pcgen_core::{
    class_play::ClassPlay,
    encounter_ledger::{ApplyMarkRequest, EncounterLedger},
    mechanisms::{ActorId, ChannelDelta, MechanismId},
    spelltheft::{CursedBlowEffect, SpellthiefSubstitution},
};

/// Canonical `EncounterLedger` Table 4 relational mark kind for Spellthief *Cursed Blow*.
pub(crate) const CURSED_BLOW_MARK_KIND: &str = "spellthief_cursed_blow";

struct CursedBlowPaymentPlan {
    class_id: String,
    spent_key: String,
    spent: u32,
    prepared_key: Option<(String, u32)>,
}

/// Synchronizes active `CursedBlowEffect` records from `state` onto `ledger.relational_marks`.
pub(crate) fn sync_cursed_blow_to_ledger(
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
) -> EngineResult<()> {
    let now = state.scene.encounter.seconds;
    sync_ledger_clock_from_seconds(ledger, now)?;
    let source = ActorId::new("self");
    ledger
        .relational_marks
        .retain(|k, _| !(k.source == source && k.kind == CURSED_BLOW_MARK_KIND));

    let mut strongest: std::collections::BTreeMap<String, (u32, u64)> =
        std::collections::BTreeMap::new();
    for effect in &state.martial_stealth.cursed_blow_effects {
        if effect.expires <= now {
            continue;
        }
        strongest
            .entry(effect.target.clone())
            .and_modify(|(penalty, expires)| {
                if effect.penalty > *penalty
                    || (effect.penalty == *penalty && effect.expires > *expires)
                {
                    *penalty = effect.penalty;
                    *expires = effect.expires;
                }
            })
            .or_insert((effect.penalty, effect.expires));
    }

    for (target, (penalty, expires)) in strongest {
        let delta = -i32::try_from(penalty)
            .map_err(|_| EngineError::overflow("Cursed Blow penalty overflow"))?;
        let rem_rounds = u32::try_from(expires.saturating_sub(now).div_ceil(SECONDS_PER_ROUND))
            .unwrap_or(u32::MAX)
            .max(1);
        ledger
            .apply_relational_mark(ApplyMarkRequest {
                source: source.clone(),
                kind: CURSED_BLOW_MARK_KIND.to_string(),
                target: ActorId::new(target.as_str()),
                mechanism_id: MechanismId::new("spellthief:cursed_blow"),
                duration_rounds: Some(rem_rounds),
                max_targets_per_source: 0,
                replace_oldest_on_exceed: false,
                bypass_dr: false,
                channel_deltas: vec![
                    ChannelDelta::new("combat.attack", "untyped", delta),
                    ChannelDelta::new("save.all", "untyped", delta),
                    ChannelDelta::new("skill.all", "untyped", delta),
                ],
                target_cooldown_hours: None,
            })
            .map_err(ledger_error_to_engine_error)?;
    }
    Ok(())
}

impl Engine {
    fn validate_cursed_blow_payment(
        &self,
        d: &CharacterDraft,
        snapshot: &CharacterSnapshot,
        payment_class: &str,
        slot_level: u32,
        prepared_spell: Option<&str>,
    ) -> EngineResult<CursedBlowPaymentPlan> {
        let class = self
            .pack()
            .classes
            .values()
            .find(|class| class.id.eq_ignore_ascii_case(payment_class))
            .ok_or_else(|| EngineError::invalid_input("Unknown payment casting class"))?;
        if class.is_psionic
            || !matches!(
                class.casting_type,
                pcgen_core::CastingType::Spontaneous | pcgen_core::CastingType::Prepared
            )
        {
            return Err(EngineError::invalid_input(
                "Payment requires an actual native prepared or spontaneous spell track, not power points",
            ));
        }
        let prepared_key = if class.casting_type == pcgen_core::CastingType::Prepared {
            let name = prepared_spell
                .filter(|name| !name.trim().is_empty())
                .ok_or_else(|| {
                    EngineError::invalid_input("Name the unspent prepared spell to sacrifice")
                })?;
            let definition = self
                .pack()
                .spells
                .values()
                .find(|spell| {
                    spell.name.eq_ignore_ascii_case(name) || spell.id.eq_ignore_ascii_case(name)
                })
                .ok_or_else(|| EngineError::invalid_input("Unknown prepared spell"))?;
            let list_level = definition
                .class_levels
                .iter()
                .find(|(id, _)| id.eq_ignore_ascii_case(&class.id))
                .map(|(_, level)| *level)
                .ok_or_else(|| {
                    EngineError::rule_failure(
                        "Prepared sacrifice requires a recorded ordinary spell on this class list; domain-only and metamagic variants need separate handling",
                    )
                })?;
            if list_level != slot_level {
                return Err(EngineError::invalid_input(
                    "Prepared sacrifice level must match its ordinary class-list level",
                ));
            }
            let copies = d
                .prepared_copies(&class.id, &definition.name)
                .map_err(EngineError::from_legacy)?;
            let key = format!(
                "{}|{}",
                class.id.to_ascii_lowercase(),
                definition.name.to_ascii_lowercase()
            );
            let used = d
                .class_play
                .scene
                .resources
                .prepared_spent
                .get(&key)
                .copied()
                .unwrap_or(0);
            if copies <= used {
                return Err(EngineError::rule_failure(
                    "No unspent prepared copy remains",
                ));
            }
            Some((key, used))
        } else {
            if prepared_spell.is_some_and(|name| !name.trim().is_empty()) {
                return Err(EngineError::invalid_input(
                    "Spontaneous payment does not consume a prepared copy",
                ));
            }
            None
        };

        let ability = class
            .spellcasting_ability
            .as_ref()
            .ok_or_else(|| EngineError::rule_data("Payment track has no casting ability"))?;
        let ability_score = *snapshot
            .stats
            .get(ability)
            .ok_or_else(|| EngineError::missing_evidence("Payment casting ability unavailable"))?;
        let payment_modifier = (ability_score - 10).div_euclid(2);
        let key = format!("{}|{slot_level}", class.id);
        let spent_key = class.id.to_ascii_lowercase();
        if class.casting_type == pcgen_core::CastingType::Spontaneous
            && snapshot.known_limits.get(&key).copied().unwrap_or(0) == 0
        {
            return Err(EngineError::rule_failure(
                "A bonus slot cannot grant a spell level not yet acquired by this casting progression",
            ));
        }
        let base = *snapshot.spell_slots.get(&key).ok_or_else(|| {
            EngineError::rule_failure("This casting progression has no slot at the selected level")
        })?;
        let bonus = if payment_modifier >= slot_level as i32 {
            1 + (payment_modifier - slot_level as i32) / 4
        } else {
            0
        };
        let capacity = base
            .checked_add(bonus as u32)
            .ok_or_else(|| EngineError::overflow("Slot capacity overflow"))?;
        let spent = d
            .class_play
            .scene
            .resources
            .slots_spent
            .get(&spent_key)
            .and_then(|slots| slots.get(&slot_level))
            .copied()
            .unwrap_or(0);
        if spent >= capacity {
            return Err(EngineError::rule_failure(
                "No unspent slot remains on the selected casting track at this level",
            ));
        }
        Ok(CursedBlowPaymentPlan {
            class_id: class.id.clone(),
            spent_key,
            spent,
            prepared_key,
        })
    }

    pub fn complete_cursed_blow(
        &self,
        d: &CharacterDraft,
        slot_level: u32,
        will_die: u32,
        adjudication: &str,
    ) -> EngineResult<PlayResult> {
        self.complete_cursed_blow_with_slot(d, "Spellthief", slot_level, will_die, adjudication)
    }

    pub fn complete_cursed_blow_with_slot(
        &self,
        d: &CharacterDraft,
        payment_class: &str,
        slot_level: u32,
        will_die: u32,
        adjudication: &str,
    ) -> EngineResult<PlayResult> {
        self.complete_cursed_blow_payment(
            d,
            payment_class,
            slot_level,
            None,
            will_die,
            adjudication,
        )
    }

    pub fn complete_cursed_blow_payment(
        &self,
        d: &CharacterDraft,
        payment_class: &str,
        slot_level: u32,
        prepared_spell: Option<&str>,
        will_die: u32,
        adjudication: &str,
    ) -> EngineResult<PlayResult> {
        crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        let level = d.level_in_class("Spellthief");
        if level < 5
            || !d
                .spellthief_substitutions
                .contains(&SpellthiefSubstitution::CursedBlow)
        {
            return Err(EngineError::rule_failure("Select Cursed Blow first"));
        }
        if payment_class.eq_ignore_ascii_case("Spellthief")
            && d.spellthief_substitutions
                .contains(&SpellthiefSubstitution::Spellskill)
        {
            return Err(EngineError::rule_failure(
                "This payment path requires retained native Spellthief slots; other class slots need a separate payment path",
            ));
        }
        if !(1..=4).contains(&slot_level) || !(1..=20).contains(&will_die) {
            return Err(EngineError::invalid_input(
                "Choose an actual Spellthief slot level 1–4 and a Will d20",
            ));
        }
        if adjudication.trim().is_empty() {
            return Err(EngineError::needs_ruling(
                "Record adjudication accepting the literal equal penalty on either save result, level-round duration, ability classification and free-action timing",
            ));
        }
        if adjudication.len() > 2000 {
            return Err(EngineError::invalid_input(
                "Record adjudication accepting the literal equal penalty on either save result, level-round duration, ability classification and free-action timing",
            ));
        }
        let opportunity = d
            .class_play
            .martial_stealth
            .cursed_blow_opportunity
            .as_ref()
            .filter(|event| {
                event.available_revision == d.class_play.revision
                    && event.seconds == d.class_play.scene.encounter.seconds
                    && event.sneak_damage > 0
                    && event.physical_damage > 0
            })
            .ok_or_else(|| {
                EngineError::rule_failure(
                    "Complete Cursed Blow immediately after its native damaging Sneak Attack, before another committed transition",
                )
            })?;
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let payment = self.validate_cursed_blow_payment(
            d,
            &snapshot,
            payment_class,
            slot_level,
            prepared_spell,
        )?;
        let charisma = (*snapshot
            .stats
            .get("CHA")
            .ok_or_else(|| EngineError::missing_evidence("Charisma unavailable"))?
            - 10)
            .div_euclid(2);
        let cl = *snapshot
            .caster_levels
            .get("Spellthief")
            .ok_or_else(|| EngineError::missing_evidence("Spellthief caster level unavailable"))?;
        let cl = crate::spellthief::hampered_caster_level(&d.class_play, "self", cl)?;
        let dc = 10 + i64::from(charisma) + i64::from(cl);
        let save =
            self.effective_save_bonus(d, &opportunity.target, pcgen_core::magic::SaveKind::Will)?;
        let saved = crate::feature_resolution::saving_throw_succeeds(
            d,
            &opportunity.target,
            will_die,
            save,
            dc,
        );
        let expires = d
            .class_play
            .scene
            .encounter
            .seconds
            .checked_add(u64::from(level) * SECONDS_PER_ROUND)
            .ok_or_else(|| EngineError::overflow("Curse duration overflow"))?;
        let mut state = d.class_play.clone();
        state.martial_stealth.cursed_blow_opportunity = None;
        if let Some((key, used)) = payment.prepared_key {
            state.scene.resources.prepared_spent.insert(
                key,
                used.checked_add(1)
                    .ok_or_else(|| EngineError::overflow("Prepared expenditure overflow"))?,
            );
        }
        state
            .scene
            .resources
            .slots_spent
            .entry(payment.spent_key)
            .or_default()
            .insert(
                slot_level,
                payment
                    .spent
                    .checked_add(1)
                    .ok_or_else(|| EngineError::overflow("Slot expenditure overflow"))?,
            );
        state
            .martial_stealth
            .cursed_blow_effects
            .retain(|effect| effect.expires > state.scene.encounter.seconds);
        state
            .martial_stealth
            .cursed_blow_effects
            .push(CursedBlowEffect {
                target: opportunity.target.clone(),
                penalty: slot_level,
                expires,
                saved,
                dc,
                adjudication: adjudication.into(),
            });
        crate::primitives::sla::finish_checked(
            state,
            true,
            vec![format!(
                "Cursed Blow on {}: one level-{slot_level} {} slot spent as a free-action rider; Will {will_die}+{save} vs DC {dc}, saved {saved}. Literal printed penalty -{slot_level} on attacks, saves and skills on either save result, until second {expires}; only the highest Cursed Blow penalty applies. SR bypassed. Adjudication: {adjudication}",
                opportunity.target, payment.class_id
            )],
        )
    }

    /// Completes *Cursed Blow* while keeping the active penalty mark synchronized onto `EncounterLedger`.
    pub fn complete_cursed_blow_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        slot_level: u32,
        will_die: u32,
        adjudication: &str,
    ) -> EngineResult<(PlayResult, EncounterLedger)> {
        let play = self.complete_cursed_blow(d, slot_level, will_die, adjudication)?;
        let mut next_ledger = ledger.clone();
        sync_cursed_blow_to_ledger(&play.state, &mut next_ledger)?;
        Ok((play, next_ledger))
    }
}
