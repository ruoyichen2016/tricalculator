//! Phases 4 and 5 of delivered spell resolution: damage calculation,
//! energy/incorporeal reductions, HP & concentration updates, enchantment
//! retries, and committing the defense record.

use super::delivery::PreparedDelivery;
use super::resistance::{SrState, ValidatedDefenseContext};
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{class_play::*, magic::*};

pub(super) struct SpellDamageInput<'a> {
    pub(super) effective_state: &'a ClassPlay,
    pub(super) prepared: &'a PreparedDelivery<'a>,
    pub(super) ctx: &'a ValidatedDefenseContext,
    pub(super) request: &'a DefenseRequest,
    pub(super) effect: &'a str,
    pub(super) critical: bool,
}

pub(super) struct DeliveredSpellCommit<'a> {
    pub(super) state: ClassPlay,
    pub(super) prepared: &'a PreparedDelivery<'a>,
    pub(super) rule: &'a SpellDefenseRule,
    pub(super) sr: &'a SrState,
    pub(super) request: &'a DefenseRequest,
    pub(super) saved: Option<bool>,
    pub(super) effect: &'static str,
    pub(super) damage_res: ResolvedSpellDamage,
    pub(super) facts: Vec<String>,
}

struct EnchantmentRetryContext<'a> {
    prepared: &'a PreparedDelivery<'a>,
    rule: &'a SpellDefenseRule,
    request: &'a DefenseRequest,
    saved: Option<bool>,
    effect: &'a str,
}

pub(super) struct ResolvedSpellDamage {
    pub(super) rolled: Option<i64>,
    pub(super) damage: Option<i64>,
    pub(super) negative_healing: i64,
}

fn is_negated_effect(effect: &str) -> bool {
    matches!(
        effect,
        "resisted" | "negated" | "immune" | "evaded" | "absorbed"
    )
}

impl Engine {
    pub(super) fn resolve_spell_damage(
        &self,
        d: &CharacterDraft,
        input: &SpellDamageInput<'_>,
        facts: &mut Vec<String>,
    ) -> EngineResult<ResolvedSpellDamage> {
        let effective_state = input.effective_state;
        let casting = input.prepared.casting;
        let cast = &input.prepared.cast;
        let protections = &input.ctx.protections;
        let chill_undead = input.ctx.chill_undead;
        let r = input.request;
        let effect = input.effect;
        let critical = input.critical;
        if cast.shared_damage
            && r.damage_roll
                .zip(cast.shared_damage_roll)
                .is_some_and(|(a, b)| a != b)
        {
            return Err(EngineError::rule_failure(
                "Area damage is already rolled for this casting; all targets use the same roll",
            ));
        }
        let rolled = r
            .damage_roll
            .or(cast.shared_damage_roll)
            .or_else(|| cast.damage_bounds.filter(|(a, b)| a == b).map(|(a, _)| a));
        let pre_resistance = if let Some(rolled) = rolled {
            let (min, max) = cast.damage_bounds.ok_or_else(|| {
                EngineError::invalid_input(
                    "A single damage packet is not available; do not enter a damage total",
                )
            })?;
            if rolled < min || rolled > max {
                return Err(EngineError::invalid_input(format!(
                    "Damage total must be within the resolved {min}–{max} range"
                )));
            }
            let attack_bonus = if cast.hit_point_damage == Some(true) {
                i64::from(cast.attack_damage_bonus)
                    .checked_mul(if critical { 2 } else { 1 })
                    .ok_or_else(|| EngineError::overflow("Attack damage bonus overflow"))?
            } else {
                0
            };
            if attack_bonus != 0 {
                facts.push(format!(
                    "This attack's flat HP-damage rider adds {attack_bonus} after the verified spell dice roll, before save reduction and resistance; it does not alter future contacts or ability damage."
                ));
            }
            let total = rolled
                .checked_add(attack_bonus)
                .ok_or_else(|| EngineError::overflow("Attack damage total overflow"))?;
            Some(if is_negated_effect(effect) {
                0
            } else if effect == "half" {
                total / 2
            } else {
                total
            })
        } else {
            None
        };
        let mut negative_healing = 0;
        let damage = if cast.damage_bounds.is_some() {
            let kind = cast.damage_kind.ok_or_else(|| {
                EngineError::rule_data("Damage classification unavailable; HP cannot be resolved")
            })?;
            let n = if is_negated_effect(effect) {
                0
            } else {
                pre_resistance.ok_or_else(|| {
                    EngineError::missing_evidence(
                        "Damage roll required before committing this event",
                    )
                })?
            };
            let n = match kind {
                pcgen_core::combat::DamageKind::Energy(energy) => {
                    crate::encounter_health::energy_after_resistance(
                        &crate::spellthief_resistance::energy_protection(d, &r.target, protections),
                        energy,
                        n,
                        facts,
                    )
                }
                pcgen_core::combat::DamageKind::NegativeEnergy
                    if effective_state
                        .scene
                        .actors
                        .get(&r.target)
                        .is_some_and(|actor| actor.body == TargetBody::Undead) =>
                {
                    negative_healing = n;
                    facts.push(
                        "Negative energy heals the undead target instead of causing HP damage"
                            .into(),
                    );
                    0
                }
                pcgen_core::combat::DamageKind::Untyped
                | pcgen_core::combat::DamageKind::NegativeEnergy => n,
            };
            let contact = if cast.requires_touch {
                d.class_play.scene.touch_incorporeal_defenses.get(&format!(
                    "{casting}:touch-{}:{}",
                    cast.contact_sequence, r.target
                ))
            } else {
                None
            };
            let n = if let Some(contact) = contact {
                if contact.casting != casting
                    || contact.contact != cast.contact_sequence
                    || contact.target != r.target
                    || contact.seconds != d.class_play.scene.encounter.seconds
                {
                    return Err(EngineError::rule_failure(
                        "Touch incorporeal defense belongs to a different contact/time; resolve the original impact in order",
                    ));
                }
                facts.push(format!(
                    "Original touch contact defense: Force aura {}, percentile {:?}, HP damage ignored {}",
                    contact.force_aura, contact.die, contact.ignored
                ));
                if contact.ignored {
                    0
                } else {
                    n
                }
            } else if r.target == "self" && cast.hit_point_damage != Some(false) {
                self.spirit_form_spell_damage(d, casting, cast, n, facts)
                    .map_err(EngineError::from_legacy)?
            } else {
                n
            };
            Some(n)
        } else {
            if cast.hit_point_damage != Some(false) && !chill_undead {
                return Err(EngineError::rule_failure(
                    "Damage packet unavailable; this event cannot be partially committed",
                ));
            }
            None
        };
        Ok(ResolvedSpellDamage {
            rolled,
            damage,
            negative_healing,
        })
    }

    pub(super) fn commit_delivered_spell(
        &self,
        d: &CharacterDraft,
        commit: DeliveredSpellCommit<'_>,
    ) -> EngineResult<PlayResult> {
        let DeliveredSpellCommit {
            mut state,
            prepared,
            rule,
            sr,
            request: r,
            saved,
            effect,
            damage_res,
            mut facts,
        } = commit;
        let casting = prepared.casting;
        if let Some(event) = state.scene.cast_effects.get_mut(casting) {
            event.attack_damage_bonus = 0;
        }
        if damage_res.negative_healing > 0 {
            crate::encounter_health::apply_healing(
                &mut state,
                &r.target,
                damage_res.negative_healing,
                false,
                &mut facts,
            )?;
        }
        let victim_hp_before = if matches!(
            prepared.cast.impact,
            Some(pcgen_core::combat::TouchImpact::Vampiric { .. })
        ) {
            state
                .scene
                .health
                .get(&r.target)
                .ok_or_else(|| {
                    EngineError::missing_evidence("Target HP unavailable for Vampiric Touch")
                })?
                .current
        } else {
            0
        };
        if let Some(n) = damage_res.damage.filter(|n| *n > 0) {
            self.apply_spell_hp_damage_and_concentration(
                d, &mut state, prepared, r, n, &mut facts,
            )?;
        }
        if !is_negated_effect(effect) {
            self.resolve_touch_impact(
                &crate::spell_impacts::TouchImpactContext {
                    draft: d,
                    cast: &prepared.cast,
                    casting,
                    request: r,
                    saved,
                    damage: damage_res.damage,
                    victim_hp_before,
                },
                &mut state,
                &mut facts,
            )?;
        }
        self.record_enchantment_retry_hooks(
            d,
            &mut state,
            &EnchantmentRetryContext {
                prepared,
                rule,
                request: r,
                saved,
                effect,
            },
            &mut facts,
        )?;
        facts.push(format!("Result: {effect}"));
        let outcome = DefenseOutcome {
            resisted: sr.resisted,
            saved,
            damage: damage_res.damage,
            effect: effect.into(),
            facts: facts.clone(),
        };
        if sr.lowered && sr.sr_applies && sr.cached_sr.is_none() {
            state
                .combat
                .tactics
                .lowered_sr_exposures
                .insert((casting.into(), r.target.clone()));
        }
        let changed = state
            .scene
            .cast_effects
            .get_mut(casting)
            .ok_or_else(|| EngineError::rule_failure("Casting disappeared"))?;
        if let Some(result) = sr.sr_checked {
            changed.sr_results.insert(r.target.clone(), result);
        }
        if prepared.cast.rounds > 1 && !prepared.cast.requires_touch {
            changed.bound_target = Some(r.target.clone());
        }
        if prepared.cast.shared_damage {
            changed.shared_damage_roll = damage_res.rolled;
        }
        changed.resolved.insert(prepared.event_key.clone(), outcome);
        crate::loyal_death::close_untriggered_spell(
            &mut state,
            casting,
            &prepared.event_key,
            "Original spell target resolution completed without triggering this survival declaration",
            &mut facts,
        );
        let seconds = state.scene.encounter.seconds;
        state
            .scene
            .spell_defense_times
            .entry(casting.into())
            .or_default()
            .insert(prepared.event_key.clone(), seconds);
        if prepared.cast.spell.eq_ignore_ascii_case("Magic Missile") {
            crate::magic_missile::finish_if_resolved(&mut state, casting);
        }
        if prepared.cast.spell.eq_ignore_ascii_case("Hail of Stone") {
            crate::one_round_casting::finish_hail_if_resolved(&mut state, casting);
        }
        state.revision = state
            .revision
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        Ok(PlayResult {
            state,
            success: true,
            facts,
        })
    }

    fn apply_spell_hp_damage_and_concentration(
        &self,
        d: &CharacterDraft,
        state: &mut ClassPlay,
        prepared: &PreparedDelivery<'_>,
        r: &DefenseRequest,
        n: i64,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        let casting = prepared.casting;
        let cast = &prepared.cast;
        let event_key = prepared.event_key.as_str();
        let source = prepared.source.as_str();
        let continuous =
            cast.recurring_damage && (cast.round > 0 || d.class_play.scene.encounter.seconds == 0);
        if r.target == "self" {
            crate::loyal_death::trigger_spell(
                self,
                d,
                state,
                crate::loyal_death::LoyalDeathSpellTrigger {
                    casting,
                    event: event_key,
                    attacker: source,
                    cast,
                    damage: n,
                },
                facts,
            )
            .map_err(EngineError::from_legacy)?;
        }
        let injury_start = state.combat.native_damage_events.len();
        let knight_hp = if r.target == "self" {
            let hp = state
                .scene
                .health
                .get("self")
                .ok_or_else(|| EngineError::missing_evidence("Self HP missing"))?;
            Some((
                hp.current,
                hp.current
                    .checked_sub(n - hp.temporary.min(n))
                    .ok_or_else(|| EngineError::overflow("Knight spell defeat HP overflow"))?,
            ))
        } else {
            None
        };
        crate::encounter_health::apply_damage_concentration(
            self,
            d,
            state,
            crate::encounter_health::DamagePacket {
                target: &r.target,
                damage: n,
                massive: r.massive_roll,
                fort: self.effective_save_bonus(d, &r.target, SaveKind::Fortitude)?,
            },
            continuous,
            facts,
        )?;
        if r.target == "self" {
            for event in state
                .combat
                .native_damage_events
                .iter_mut()
                .skip(injury_start)
                .filter(|event| event.target == "self")
            {
                event.source = format!("Native spell injury {casting}, resolution {event_key}");
            }
        }
        if let Some((before, after)) = knight_hp {
            crate::tactical_features::record_native_knight_defeat(
                d,
                state,
                crate::tactical_features::NativeKnightDefeat {
                    attacker: source,
                    original_target: &r.target,
                    event: &format!("spell:{casting}:{event_key}"),
                    before,
                    after,
                },
                facts,
            )
            .map_err(EngineError::from_legacy)?;
        }
        if r.target == "self" && n > 0 {
            let incapacitated = state
                .scene
                .actors
                .get("self")
                .is_some_and(|actor| actor.unconscious || actor.dead);
            for (id, spell) in &mut state.arcane.spells {
                if spell.ended.is_none()
                    && spell.concentration
                    && spell.controller == SpellController::Incantatrix
                {
                    if incapacitated {
                        spell.controller = SpellController::None;
                        spell.awaiting_reassertion = true;
                        facts.push(format!(
                            "{id}: incapacitated; concentration lapsed, original caster may reassert"
                        ));
                    } else {
                        let damage_dc = if continuous { n / 2 } else { n };
                        let dc = 10 + damage_dc + i64::from(spell.spell_level);
                        let key = format!("{casting}:{}:{id}", cast.round);
                        state.scene.concentration_checks.insert(
                            key.clone(),
                            ConcentrationCheck {
                                spell: id.clone(),
                                dc,
                                success: None,
                                fact: format!(
                                    "{id}: Concentration DC {dc}; {} damage {n}",
                                    if continuous {
                                        "continuous"
                                    } else {
                                        "interrupting"
                                    }
                                ),
                            },
                        );
                        facts.push(format!("Concentration check pending: {key}, DC {dc}"));
                    }
                }
            }
        }
        Ok(())
    }

    fn record_enchantment_retry_hooks(
        &self,
        d: &CharacterDraft,
        state: &mut ClassPlay,
        ctx: &EnchantmentRetryContext<'_>,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        let casting = ctx.prepared.casting;
        let cast = &ctx.prepared.cast;
        let rule = ctx.rule;
        let r = ctx.request;
        let saved = ctx.saved;
        let effect = ctx.effect;
        let eligible = r.target == "self"
            && saved == Some(false)
            && !r.waive_save
            && !matches!(effect, "resisted" | "negated" | "immune" | "evaded")
            && state.combat.combat_state.effects.values().any(|effect| {
                effect.casting == casting
                    && effect.target == "self"
                    && effect.expires > state.scene.encounter.seconds
            })
            && self.pack().spells.values().any(|s| {
                (s.name.eq_ignore_ascii_case(&cast.spell) || s.id.eq_ignore_ascii_case(&cast.spell))
                    && s.school.eq_ignore_ascii_case("Enchantment")
            });
        if !eligible {
            return Ok(());
        }
        let snapshot = self.evaluate(d);
        if d.level_in_class("Spirit Shaman") >= 5
            && crate::spellthief::require_supernatural_use(d, "self").is_ok()
            && !state
                .spirit
                .follow_guide_retries
                .values()
                .any(|retry| retry.casting == casting)
        {
            state.spirit.follow_guide_retries.insert(
                format!("guide:self:{casting}"),
                pcgen_core::rogue::SlipperyMindRetry {
                    casting: casting.into(),
                    save: rule.save,
                    dc: cast.save_dc,
                    due_seconds: state
                        .scene
                        .encounter
                        .seconds
                        .checked_add(6)
                        .ok_or_else(|| EngineError::overflow("Follow the Guide time overflow"))?,
                    resolved: false,
                },
            );
            facts.push(
                "Follow the Guide: one supernatural extra save at the original DC becomes available one round later."
                    .into(),
            );
        }
        if crate::swashbuckler::slippery_mind(d, &snapshot.active_abilities)
            && !state
                .martial_stealth
                .slippery_mind
                .values()
                .any(|retry| retry.casting == casting)
        {
            let key = format!("slippery:self:{casting}");
            let due_seconds = state
                .scene
                .encounter
                .seconds
                .checked_add(6)
                .ok_or_else(|| EngineError::overflow("Time overflow"))?;
            state.martial_stealth.slippery_mind.entry(key).or_insert(
                pcgen_core::rogue::SlipperyMindRetry {
                    casting: casting.into(),
                    save: rule.save,
                    dc: cast.save_dc,
                    due_seconds,
                    resolved: false,
                },
            );
            facts.push(
                "Slippery Mind: one extra save at the original DC is available one round later."
                    .into(),
            );
        }
        Ok(())
    }

    /// Evaluate a spell's `DiceTerm` under orthogonal *Empower* + *Maximize*:
    /// - Neither: `rolled_dice_sum + flat_attached`
    /// - Empower only: `(rolled_dice_sum + flat_attached) + floor((rolled_dice_sum + flat_attached) / 2)`
    /// - Maximize only: `count * sides + flat_attached`
    /// - Empower + Maximize (orthogonal): `(count * sides + flat_attached) + floor((rolled_dice_sum + flat_attached) / 2)`
    pub fn resolve_spell_dice_empower_maximize(
        &self,
        dice: pcgen_core::abstract_values::DiceTerm,
        rolled_dice_sum: i32,
        metamagic: &[SpellRule],
    ) -> i64 {
        let empowered = metamagic.contains(&SpellRule::Empower);
        let maximized = metamagic.contains(&SpellRule::Maximize);
        dice.resolve_empower_maximize(rolled_dice_sum, empowered, maximized)
    }

    /// Route a spell's damage components through the canonical 6-stage damage pipeline
    /// (`Raw [orthogonal Empower+Maximize] -> Save/Evasion -> Vulnerability ->
    /// Immunity/Absorb -> DR/Energy Resist -> Split & TempHP/Lethal`), applying the
    /// draft's active `RuleLens::dr_closure` policy automatically.
    pub fn resolve_spell_damage_pipeline_for_draft(
        &self,
        draft: &CharacterDraft,
        request: &crate::mechanism_vm::damage_pipeline::DamagePipelineRequest,
    ) -> crate::EngineResult<crate::mechanism_vm::damage_pipeline::DamagePipelineReport> {
        let lens = self.effective_casting_rule_lens(draft);
        let mut effective = request.clone();
        for comp in &mut effective.components {
            comp.dr_closure = lens.horizon.dr_closure;
        }
        crate::mechanism_vm::damage_pipeline::resolve_damage_pipeline(&effective)
    }
}
