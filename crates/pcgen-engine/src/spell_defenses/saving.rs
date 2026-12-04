//! Phase 3 of delivered spell resolution: saving throw evaluation, rerolls,
//! Countersong, Absorb Spell, Evasion, Mettle, and outcome classification.

use super::delivery::PreparedDelivery;
use super::resistance::ValidatedDefenseContext;
use crate::{spell_saves::SpellSaveAdjustments, CharacterDraft, Engine, EngineError};
use pcgen_core::{class_play::*, magic::*};

pub(super) struct DefenseOutcomeInput<'a> {
    pub(super) saving_context: &'a CharacterDraft,
    pub(super) prepared: &'a PreparedDelivery<'a>,
    pub(super) ctx: &'a ValidatedDefenseContext,
    pub(super) resisted: bool,
    pub(super) saved: Option<bool>,
    pub(super) request: &'a DefenseRequest,
}

fn push_conditional_save_facts(
    adj: &SpellSaveAdjustments,
    spell: &str,
    source: &str,
    trap_bonus: i32,
    facts: &mut Vec<String>,
) {
    if adj.psychic_aura > 0 {
        facts.push(format!(
            "Life/Mental Power psychic aura: conditional +{} from native death/mind-affecting classification; excluded from unconditional entered saves.",
            adj.psychic_aura
        ));
    }
    if adj.natures_lure != 0 {
        facts.push(format!(
            "Resist Nature's Lure +{} against a fey spell-like ability",
            adj.natures_lure
        ));
    }
    if adj.class_bonus() != 0 {
        facts.push(format!(
            "Conditional class save bonus +{} against {spell}",
            adj.class_bonus()
        ));
    }
    if trap_bonus != 0 {
        facts.push(format!(
            "Trap sense +{trap_bonus} on Reflex against this trap"
        ));
    }
    if adj.devotion > 0 {
        facts.push(format!(
            "Companion Devotion: additional morale save bonus +{}",
            adj.devotion
        ));
    }
    if adj.courage > 0 {
        facts.push(format!(
            "Courage sources: additional morale save bonus +{}",
            adj.courage
        ));
    }
    if adj.alignment_resistance > 0 {
        facts.push(format!(
            "Law/Chaos psychic aura: source creature {source}; resistance increase +{}, competing with other resistance increases.",
            adj.alignment_resistance
        ));
    }
    if adj.spirit_resistance > 0 {
        facts.push(format!(
            "Blessing of the Spirits: source is a spirit; resistance increase +{}, taking the highest eligible resistance increase rather than stacking it.",
            adj.spirit_resistance
        ));
    }
}

impl Engine {
    pub(super) fn resolve_saving_throw(
        &self,
        d: &CharacterDraft,
        prepared: &PreparedDelivery<'_>,
        ctx: &ValidatedDefenseContext,
        resisted: bool,
        r: &DefenseRequest,
        facts: &mut Vec<String>,
    ) -> Result<(CharacterDraft, Option<bool>), String> {
        let casting = prepared.casting;
        let cast = &prepared.cast;
        let event_key = prepared.event_key.as_str();
        let source = prepared.source.as_str();
        let rule = &ctx.rule;
        let protections = &ctx.protections;
        let mut saving_context = d.clone();
        if resisted
            || cast
                .energy
                .is_some_and(|e| protections.immunity.contains(&e))
            || rule.save == SaveKind::None
        {
            return Ok((saving_context, None));
        }
        if r.waive_save {
            facts.push("Saving throw voluntarily waived".into());
            return Ok((saving_context, Some(false)));
        }
        let die = r.save_roll.ok_or_else(|| {
            EngineError::missing_evidence("Saving throw d20 required (or explicitly waive)")
        })?;
        // Unconditional part: the same `save_bonus` every other save path
        // uses (recorded save, conditions, curses, morale, familiar
        // resistance, Divine Grace / Time deltas, knight code, contexts).
        // Conditional part: the shared spell-source adjustments.
        let adj = self.spell_save_adjustments(d, &r.target, cast, rule.save)?;
        let trap_bonus = if r.trap && r.target == "self" && rule.save == SaveKind::Reflex {
            self.core_trap_sense_bonus(d)
        } else {
            0
        };
        push_conditional_save_facts(&adj, &cast.spell, source, trap_bonus, facts);
        let bonus = self
            .effective_save_bonus(d, &r.target, rule.save)?
            .checked_add(adj.over_save_bonus()?)
            .and_then(|n| n.checked_add(trap_bonus))
            .ok_or_else(|| EngineError::overflow("Spell save bonus overflow"))?;
        let fate_event = format!("spell:{casting}:{}:{event_key}", cast.round);
        let fate = self.consume_divine_mind_fate(
            d,
            &mut saving_context.class_play,
            crate::mantle_fate::DivineMindFateCheck {
                recipient: &r.target,
                roll: FateAuraRoll::SpellSave,
                subject: casting,
                die,
                event: &fate_event,
                save: Some(rule.save),
            },
            facts,
        )?;
        let bonus = bonus
            .checked_add(fate)
            .ok_or_else(|| EngineError::overflow("Spell save bonus overflow"))?;
        let original_saved = crate::feature_resolution::saving_throw_succeeds(
            d,
            &r.target,
            die,
            bonus,
            i64::from(cast.save_dc),
        );
        let original_saved =
            if let Some(performance) = self.countersong_save_total(d, &r.target, &cast.spell) {
                original_saved
                    || performance > i64::from(die) + i64::from(bonus)
                        && performance >= i64::from(cast.save_dc)
            } else {
                original_saved
            };
        let die = if r.target == "self" {
            let die = self.guardian_spirit_save_roll(
                d,
                &mut saving_context.class_play,
                crate::class_features::GuardianSpiritSaveRoll {
                    kind: GuardianSpiritSaveKind::Spell,
                    casting,
                    round: cast.round,
                    original: die,
                },
                facts,
            )?;
            crate::swashbuckler::lucky_save_roll(
                d,
                &mut saving_context.class_play,
                casting,
                rule.save,
                die,
                original_saved,
                facts,
            )?
        } else {
            die
        };
        let success = crate::feature_resolution::saving_throw_succeeds(
            d,
            &r.target,
            die,
            bonus,
            i64::from(cast.save_dc),
        );
        facts.push(format!(
            "{:?}: d20 {die} + {bonus} against DC {}: {}",
            rule.save,
            cast.save_dc,
            if success { "saved" } else { "failed" }
        ));
        if die == 1 {
            facts.push(
                "Natural 1: check exposed carried equipment separately if the spell can damage objects"
                    .into(),
            );
        }
        let success =
            if let Some(performance) = self.countersong_save_total(d, &r.target, &cast.spell) {
                if performance > i64::from(die) + i64::from(bonus) {
                    facts.push(format!(
                        "Countersong substitutes Perform total {performance}"
                    ));
                    success || performance >= i64::from(cast.save_dc)
                } else {
                    success
                }
            } else {
                success
            };
        Ok((saving_context, Some(success)))
    }

    pub(super) fn classify_defense_outcome(
        &self,
        d: &CharacterDraft,
        input: &DefenseOutcomeInput<'_>,
        facts: &mut Vec<String>,
    ) -> Result<(&'static str, Option<ClassPlay>), String> {
        let saving_context = input.saving_context;
        let casting = input.prepared.casting;
        let cast = &input.prepared.cast;
        let actor = input.prepared.actor;
        let rule = &input.ctx.rule;
        let protections = &input.ctx.protections;
        let resisted = input.resisted;
        let saved = input.saved;
        let r = input.request;
        let evasion = rule.save == SaveKind::Reflex
            && rule.on_save == SaveEffect::Half
            && self.evasion_with_freedom(d, &d.class_play, &r.target, actor, protections);
        let immune = cast
            .energy
            .is_some_and(|e| protections.immunity.contains(&e));
        let absorption = if let Some(request) = &r.absorb {
            if r.target != "self" {
                return Err(EngineError::rule_failure(
                    "Absorb Spell applies only to the spellthief's own successful save",
                )
                .into());
            }
            if saved == Some(true) && !resisted && !r.waive_save {
                self.absorb_spell_before_impact(saving_context, casting, request, facts)?
            } else {
                facts.push(
                    "Absorb Spell did not trigger: no actual successful unresisted self save; normal spell outcome resolves."
                        .into(),
                );
                None
            }
        } else {
            None
        };
        let absorbed = absorption.is_some();
        let mettle = saved == Some(true)
            && !r.waive_save
            && crate::hexblade::mettle_active(d, &r.target)
            && matches!(rule.save, SaveKind::Fortitude | SaveKind::Will)
            && matches!(rule.on_save, SaveEffect::Half | SaveEffect::Partial);
        let effect = if absorbed {
            "absorbed"
        } else if immune {
            "immune"
        } else if resisted {
            "resisted"
        } else if saved == Some(true) {
            if mettle {
                facts.push(
                    "Hexblade Mettle: actual successful Fortitude/Will save negates the normally lesser effect; extraordinary benefit retained after loss of supernatural powers."
                        .into(),
                );
                "negated"
            } else {
                match rule.on_save {
                    SaveEffect::Negates => "negated",
                    SaveEffect::Half if evasion && protections.evasion != Evasion::None => "evaded",
                    SaveEffect::Half => "half",
                    SaveEffect::None => "full",
                    SaveEffect::Partial => {
                        return Err(EngineError::not_implemented(
                            "This partial-save outcome requires a source-specific lesser-effect transition; it is not ordinary half damage",
                        )
                        .into())
                    }
                }
            }
        } else if evasion && protections.evasion == Evasion::Improved && !r.waive_save {
            "half"
        } else {
            "full"
        };
        Ok((effect, absorption))
    }
}
