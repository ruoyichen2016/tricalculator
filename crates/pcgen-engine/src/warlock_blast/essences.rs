//! Eldritch essence secondary effects applied after blast damage delivery.

use crate::{CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::encounter_ledger::EncounterLedger;
use pcgen_core::mechanisms::{ActorId, ConditionId};
use pcgen_core::{
    class_play::*,
    combat::{ActiveSpell, SpellCondition},
    magic::SaveKind,
    warlock::{BlastEssence, BrimstoneBurn, EldritchBlastDelivery, RepellingImpact, VitriolicAcid},
};

/// Record a failed-save Warlock Blast essence condition directly into `EncounterLedger` Table 8
/// so non-destructive suppression masks (*Remove Fear*, *Unbreakable Heart*, *Death Ward*)
/// can suppress and later resume the condition cleanly without erasing its duration.
pub fn apply_blast_essence_condition_to_ledger(
    ledger: &mut EncounterLedger,
    casting: &str,
    target: &ActorId,
    essence: BlastEssence,
) -> EngineResult<Option<ConditionId>> {
    let (cond_name, duration_rounds, count, source) = match essence {
        BlastEssence::FrightfulBlast => ("shaken", Some(10u32), 1usize, "Frightful Blast"),
        BlastEssence::BewitchingBlast => ("confused", Some(1u32), 1usize, "Bewitching Blast"),
        BlastEssence::UtterdarkBlast => ("negative_level", Some(600u32), 2usize, "Utterdark Blast"),
        BlastEssence::NoxiousBlast => ("nauseated", Some(10u32), 1usize, "Noxious Blast"),
        BlastEssence::BeshadowedBlast => ("blinded", Some(1u32), 1usize, "Beshadowed Blast"),
        BlastEssence::SickeningBlast => ("sickened", Some(10u32), 1usize, "Sickening Blast"),
        BlastEssence::RepellingBlast => ("prone", None, 1usize, "Repelling Blast"),
        BlastEssence::BrimstoneBlast
        | BlastEssence::HellrimeBlast
        | BlastEssence::VitriolicBlast => return Ok(None),
    };
    let cond_id = ConditionId::new(cond_name);
    for idx in 0..count {
        ledger
            .apply_condition(
                target.clone(),
                format!("blast:{casting}:{cond_name}:{idx}"),
                cond_id.clone(),
                source.to_string(),
                duration_rounds,
            )
            .map_err(|err| EngineError::rule_failure(err.to_string()))?;
    }
    Ok(Some(cond_id))
}

pub(super) struct BlastEssenceContext<'a> {
    pub(super) draft: &'a CharacterDraft,
    pub(super) current: &'a CharacterDraft,
    pub(super) delivery: &'a EldritchBlastDelivery,
    pub(super) cast: &'a CastEffect,
    pub(super) observer: &'a SceneActor,
    pub(super) target: &'a SceneActor,
}

fn blast_outcome<'a>(
    state: &'a ClassPlay,
    casting: &str,
    target: &str,
) -> EngineResult<&'a DefenseOutcome> {
    state
        .scene
        .cast_effects
        .get(casting)
        .and_then(|event| event.resolved.get(&format!("0:{target}")))
        .ok_or_else(|| EngineError::rule_failure("Blast damage outcome unavailable"))
}

fn record_essence_save(state: &mut ClassPlay, casting: &str, target: &str, saved: bool) {
    if let Some(outcome) = state
        .scene
        .cast_effects
        .get_mut(casting)
        .and_then(|event| event.resolved.get_mut(&format!("0:{target}")))
    {
        outcome.saved = Some(saved);
    }
}

fn target_alive(state: &ClassPlay, target: &str) -> bool {
    state
        .scene
        .actors
        .get(target)
        .is_some_and(|actor| !actor.dead)
}

fn outcome_blocked(outcome: &DefenseOutcome, include_immune: bool) -> bool {
    outcome.resisted
        || matches!(outcome.effect.as_str(), "negated" | "absorbed")
        || (include_immune && outcome.effect == "immune")
}

struct TimedBlastCondition<'a> {
    casting: &'a str,
    suffix: &'static str,
    name: &'static str,
    target: &'a str,
    caster_level: i32,
    duration_seconds: u64,
    overflow_msg: &'static str,
    condition: SpellCondition,
}

fn insert_timed_blast_condition(
    state: &mut ClassPlay,
    spec: TimedBlastCondition<'_>,
) -> EngineResult<()> {
    let expires = state
        .scene
        .encounter
        .seconds
        .checked_add(spec.duration_seconds)
        .ok_or_else(|| EngineError::overflow(spec.overflow_msg))?;
    state.combat.combat_state.effects.insert(
        format!("{}:{}:{}", spec.casting, spec.suffix, spec.target),
        ActiveSpell {
            casting: spec.casting.into(),
            name: spec.name.into(),
            target: spec.target.into(),
            caster_level: spec.caster_level,
            expires,
            condition: spec.condition,
        },
    );
    Ok(())
}

pub(super) fn validate_repelling_impact(
    impact: &RepellingImpact,
    observer: &SceneActor,
    victim: &SceneActor,
) -> EngineResult<i64> {
    if !(1..=6).contains(&impact.distance_die)
        || !impact.directly_away
        || impact.travelled_feet > impact.distance_die * 5
        || !impact.travelled_feet.is_multiple_of(5)
        || impact.destination_x.unsigned_abs() > 10000
        || impact.destination_y.unsigned_abs() > 10000
    {
        return Err(EngineError::invalid_input(
            "Supply bounded directly-away grid displacement within 1d6 times five feet",
        ));
    }
    if !impact.solid_collision && impact.travelled_feet != impact.distance_die * 5 {
        return Err(EngineError::invalid_input(
            "Without a solid collision, use the full rolled knockback distance",
        ));
    }
    if crate::monk_actions::step_distance(
        victim.x,
        victim.y,
        impact.destination_x,
        impact.destination_y,
    ) != u64::from(impact.travelled_feet)
    {
        return Err(EngineError::invalid_input(
            "Repelling endpoint must match the travelled grid distance",
        ));
    }
    let dx = i64::from(victim.x) - i64::from(observer.x);
    let dy = i64::from(victim.y) - i64::from(observer.y);
    let mx = i64::from(impact.destination_x) - i64::from(victim.x);
    let my = i64::from(impact.destination_y) - i64::from(victim.y);
    if impact.travelled_feet > 0 && dx * mx + dy * my <= 0 {
        return Err(EngineError::invalid_input(
            "Repelling displacement must move away from the caster",
        ));
    }
    let count = if impact.solid_collision {
        impact.travelled_feet / 10
    } else {
        0
    };
    if impact.collision_dice.len() != count as usize
        || impact
            .collision_dice
            .iter()
            .any(|die| !(1..=6).contains(die))
    {
        return Err(EngineError::invalid_input(format!(
            "Supply exactly {count} collision d6 results"
        )));
    }
    Ok(impact
        .collision_dice
        .iter()
        .map(|die| i64::from(*die))
        .sum())
}

impl Engine {
    pub(super) fn apply_blast_essence(
        &self,
        ctx: &BlastEssenceContext<'_>,
        state: &mut ClassPlay,
        ledger: &mut pcgen_core::encounter_ledger::EncounterLedger,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        let Some(essence) = ctx
            .cast
            .native_blast
            .as_ref()
            .and_then(|blast| blast.essence)
        else {
            return Ok(());
        };
        match essence {
            BlastEssence::RepellingBlast => self.apply_repelling_blast(ctx, state, facts),
            BlastEssence::UtterdarkBlast => self.apply_utterdark_blast(ctx, state, ledger, facts),
            BlastEssence::VitriolicBlast => apply_vitriolic_blast(ctx, state, facts),
            BlastEssence::NoxiousBlast => self.apply_noxious_blast(ctx, state, facts),
            BlastEssence::BewitchingBlast => self.apply_bewitching_blast(ctx, state, facts),
            BlastEssence::BrimstoneBlast => self.apply_brimstone_blast(ctx, state, facts),
            BlastEssence::BeshadowedBlast => self.apply_beshadowed_blast(ctx, state, facts),
            BlastEssence::HellrimeBlast => self.apply_hellrime_blast(ctx, state, facts),
            BlastEssence::FrightfulBlast => self.apply_frightful_blast(ctx, state, facts),
            BlastEssence::SickeningBlast => self.apply_sickening_blast(ctx, state, facts),
        }
    }

    fn apply_repelling_blast(
        &self,
        ctx: &BlastEssenceContext<'_>,
        state: &mut ClassPlay,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        let target_id = &ctx.delivery.defense.target;
        let casting = &ctx.delivery.casting;
        let size = ctx
            .draft
            .class_play
            .combat
            .tactics
            .actor_size_categories
            .get(target_id)
            .ok_or_else(|| {
                EngineError::missing_evidence(
                    "Record the struck target's actual size for Repelling Blast",
                )
            })?;
        let outcome = blast_outcome(state, casting, target_id)?;
        if *size > pcgen_core::tactics::CreatureSize::Medium
            || outcome_blocked(outcome, true)
            || !target_alive(state, target_id)
        {
            return Ok(());
        }
        let mut context = ctx.current.clone();
        context.class_play = state.clone();
        let saved = self.effective_save(
            &context,
            target_id,
            SaveKind::Reflex,
            ctx.cast.save_dc,
            ctx.delivery.defense.save_roll,
            facts,
        )?;
        if !saved {
            let impact = ctx.delivery.repelling.as_ref().ok_or_else(|| {
                EngineError::missing_evidence(
                    "Failed Repelling save requires displacement/collision facts",
                )
            })?;
            let victim = state
                .scene
                .actors
                .get(target_id)
                .ok_or_else(|| EngineError::rule_failure("Repelling target unavailable"))?;
            let damage = validate_repelling_impact(impact, ctx.observer, victim)?;
            let victim = state
                .scene
                .actors
                .get_mut(target_id)
                .ok_or_else(|| EngineError::rule_failure("Repelling target unavailable"))?;
            victim.x = impact.destination_x;
            victim.y = impact.destination_y;
            if !crate::combat::condition(state, target_id, "prone") {
                state.scene.encounter.conditions.push(EncounterCondition {
                    source: casting.clone(),
                    target: target_id.clone(),
                    name: "prone".into(),
                    remaining_seconds: None,
                    aura_radius_feet: None,
                });
            }
            if damage > 0 {
                crate::encounter_health::apply_damage(
                    self,
                    &context,
                    state,
                    crate::encounter_health::DamagePacket {
                        target: target_id,
                        damage,
                        massive: None,
                        fort: self.effective_save_bonus(
                            &context,
                            target_id,
                            SaveKind::Fortitude,
                        )?,
                    },
                    facts,
                )?;
            }
            crate::feature_resolution::refresh_aura_conditions(state);
            facts.push(format!(
                "Repelling Blast moved target {} feet directly away and knocked it prone; collision damage {damage}. Forced movement spends no target action and does not provoke opportunity attacks.",
                impact.travelled_feet
            ));
        }
        record_essence_save(state, casting, target_id, saved);
        Ok(())
    }

    fn apply_utterdark_blast(
        &self,
        ctx: &BlastEssenceContext<'_>,
        state: &mut ClassPlay,
        ledger: &mut pcgen_core::encounter_ledger::EncounterLedger,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        let target_id = &ctx.delivery.defense.target;
        let casting = &ctx.delivery.casting;
        let outcome = blast_outcome(state, casting, target_id)?;
        let eligible = !outcome_blocked(outcome, true)
            && target_alive(state, target_id)
            && !crate::combat::immune(state, target_id, BodyImmunity::EnergyDrain)
            && !crate::combat::immune(
                state,
                target_id,
                BodyImmunity::FortitudeUnlessObjectOrHarmless,
            );
        if !eligible {
            facts.push(
                "Utterdark energy drain not applied: resisted/negated, dead, or energy-drain/nonobject-Fortitude immunity. Undead negative-energy healing remains independent."
                    .into(),
            );
            return Ok(());
        }
        let mut context = ctx.current.clone();
        context.class_play = state.clone();
        let saved = self.effective_save(
            &context,
            target_id,
            SaveKind::Fortitude,
            ctx.cast.save_dc,
            ctx.delivery.defense.save_roll,
            facts,
        )?;
        if !saved {
            crate::necromancy::apply_timed_negative_levels(
                self,
                &context,
                state,
                ledger,
                crate::necromancy::TimedNegativeLevels {
                    source: casting,
                    target: target_id,
                    count: 2,
                    seconds: 3600,
                },
                facts,
            )?;
        }
        record_essence_save(state, casting, target_id, saved);
        facts.push(format!(
            "Utterdark Blast Fortitude DC {}: saved {saved}; failure adds two temporary negative levels for one hour, independently of initial negative-energy HP resolution.",
            ctx.cast.save_dc
        ));
        Ok(())
    }

    fn apply_noxious_blast(
        &self,
        ctx: &BlastEssenceContext<'_>,
        state: &mut ClassPlay,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        let target_id = &ctx.delivery.defense.target;
        let casting = &ctx.delivery.casting;
        let outcome = blast_outcome(state, casting, target_id)?;
        let eligible = !outcome_blocked(outcome, true)
            && target_alive(state, target_id)
            && !crate::combat::immune(
                state,
                target_id,
                BodyImmunity::FortitudeUnlessObjectOrHarmless,
            )
            && !crate::combat::immune(state, target_id, BodyImmunity::Nauseated);
        if !eligible {
            return Ok(());
        }
        let mut context = ctx.current.clone();
        context.class_play = state.clone();
        let saved = self.effective_save(
            &context,
            target_id,
            SaveKind::Fortitude,
            ctx.cast.save_dc,
            ctx.delivery.defense.save_roll,
            facts,
        )?;
        if !saved {
            insert_timed_blast_condition(
                state,
                TimedBlastCondition {
                    casting,
                    suffix: "noxious",
                    name: "Noxious Blast",
                    target: target_id,
                    caster_level: ctx.cast.caster_level,
                    duration_seconds: 60,
                    overflow_msg: "Noxious duration overflow",
                    condition: SpellCondition::Nauseated,
                },
            )?;
        }
        record_essence_save(state, casting, target_id, saved);
        facts.push(format!(
            "Noxious Blast Fortitude DC {}: saved {saved}; failure nauseates for one minute without reducing initial blast damage. This essence is not classified as poison.",
            ctx.cast.save_dc
        ));
        Ok(())
    }

    fn apply_bewitching_blast(
        &self,
        ctx: &BlastEssenceContext<'_>,
        state: &mut ClassPlay,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        let target_id = &ctx.delivery.defense.target;
        let casting = &ctx.delivery.casting;
        let outcome = blast_outcome(state, casting, target_id)?;
        let protected = crate::mantle_confusion::protected_in_state(ctx.draft, state, target_id);
        let eligible = !outcome_blocked(outcome, true)
            && target_alive(state, target_id)
            && !crate::combat::immune(state, target_id, BodyImmunity::MindAffecting)
            && !protected;
        if !eligible {
            facts.push(format!(
                "Bewitching confusion not applied: resisted/negated, dead, mind-affecting immunity or focused Corruption and Madness protection ({protected}); initial damage remains independent. No dormant confusion is created by a protected application."
            ));
            return Ok(());
        }
        let mut context = ctx.current.clone();
        context.class_play = state.clone();
        let saved = self.effective_save(
            &context,
            target_id,
            SaveKind::Will,
            ctx.cast.save_dc,
            ctx.delivery.defense.save_roll,
            facts,
        )?;
        if !saved {
            insert_timed_blast_condition(
                state,
                TimedBlastCondition {
                    casting,
                    suffix: "bewitching",
                    name: "Bewitching Blast",
                    target: target_id,
                    caster_level: ctx.cast.caster_level,
                    duration_seconds: 6,
                    overflow_msg: "Bewitching duration overflow",
                    condition: SpellCondition::Confused,
                },
            )?;
        }
        record_essence_save(state, casting, target_id, saved);
        facts.push(format!(
            "Bewitching Blast Will DC {}: saved {saved}; failure confuses for one round. This mind-affecting aspect does not reduce blast damage.",
            ctx.cast.save_dc
        ));
        Ok(())
    }

    fn apply_brimstone_blast(
        &self,
        ctx: &BlastEssenceContext<'_>,
        state: &mut ClassPlay,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        let target_id = &ctx.delivery.defense.target;
        let casting = &ctx.delivery.casting;
        let outcome = blast_outcome(state, casting, target_id)?;
        if outcome_blocked(outcome, false) || !target_alive(state, target_id) {
            return Ok(());
        }
        let mut context = ctx.current.clone();
        context.class_play = state.clone();
        let saved = self.effective_save(
            &context,
            target_id,
            SaveKind::Reflex,
            ctx.cast.save_dc,
            ctx.delivery.defense.save_roll,
            facts,
        )?;
        if !saved {
            let rounds = (ctx.cast.caster_level.max(0) as u64) / 5;
            let now = state.scene.encounter.seconds;
            if rounds > 0 {
                let expires = now
                    .checked_add(rounds * 6)
                    .ok_or_else(|| EngineError::overflow("Brimstone duration overflow"))?;
                let next_tick = now
                    .checked_add(6)
                    .ok_or_else(|| EngineError::overflow("Brimstone tick overflow"))?;
                state.combat.tactics.brimstone_burns.insert(
                    casting.clone(),
                    BrimstoneBurn {
                        target: target_id.clone(),
                        next_tick,
                        expires,
                    },
                );
            }
        }
        record_essence_save(state, casting, target_id, saved);
        facts.push(format!(
            "Brimstone Blast Reflex DC {}: saved {saved}; failure ignites for one round per five frozen Warlock caster levels. Full-round extinguishing ends the flames; overlapping burns share a 2d6 per-round cap.",
            ctx.cast.save_dc
        ));
        Ok(())
    }

    fn apply_beshadowed_blast(
        &self,
        ctx: &BlastEssenceContext<'_>,
        state: &mut ClassPlay,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        let target_id = &ctx.delivery.defense.target;
        let casting = &ctx.delivery.casting;
        let outcome = blast_outcome(state, casting, target_id)?;
        let eligible = !outcome_blocked(outcome, true)
            && state
                .scene
                .actors
                .get(target_id)
                .is_some_and(|actor| actor.living() && !actor.dead)
            && !crate::combat::immune(
                state,
                target_id,
                BodyImmunity::FortitudeUnlessObjectOrHarmless,
            );
        if !eligible {
            facts.push(
                "Beshadowed aspect not applied: resisted/immune, nonliving or dead; applicable blast damage remains independent."
                    .into(),
            );
            return Ok(());
        }
        let mut context = ctx.current.clone();
        context.class_play = state.clone();
        let saved = self.effective_save(
            &context,
            target_id,
            SaveKind::Fortitude,
            ctx.cast.save_dc,
            ctx.delivery.defense.save_roll,
            facts,
        )?;
        if !saved {
            insert_timed_blast_condition(
                state,
                TimedBlastCondition {
                    casting,
                    suffix: "beshadowed",
                    name: "Beshadowed Blast",
                    target: target_id,
                    caster_level: ctx.cast.caster_level,
                    duration_seconds: 6,
                    overflow_msg: "Beshadowed duration overflow",
                    condition: SpellCondition::Blinded,
                },
            )?;
        }
        record_essence_save(state, casting, target_id, saved);
        facts.push(format!(
            "Beshadowed Blast Fortitude DC {}: saved {saved}; failure blinds the living target for one round without changing blast damage.",
            ctx.cast.save_dc
        ));
        Ok(())
    }

    fn apply_hellrime_blast(
        &self,
        ctx: &BlastEssenceContext<'_>,
        state: &mut ClassPlay,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        let target_id = &ctx.delivery.defense.target;
        let casting = &ctx.delivery.casting;
        let outcome = blast_outcome(state, casting, target_id)?;
        let eligible = !outcome_blocked(outcome, false)
            && target_alive(state, target_id)
            && !crate::combat::immune(
                state,
                target_id,
                BodyImmunity::FortitudeUnlessObjectOrHarmless,
            );
        if !eligible {
            facts.push(
                "Hellrime Dexterity aspect not applied: resisted/negated, dead or immune to the nonobject Fortitude effect. The cold damage result remains independent."
                    .into(),
            );
            return Ok(());
        }
        let mut context = ctx.current.clone();
        context.class_play = state.clone();
        let saved = self.effective_save(
            &context,
            target_id,
            SaveKind::Fortitude,
            ctx.cast.save_dc,
            ctx.delivery.defense.save_roll,
            facts,
        )?;
        if !saved {
            insert_timed_blast_condition(
                state,
                TimedBlastCondition {
                    casting,
                    suffix: "hellrime",
                    name: "Hellrime Blast",
                    target: target_id,
                    caster_level: ctx.cast.caster_level,
                    duration_seconds: 600,
                    overflow_msg: "Hellrime duration overflow",
                    condition: SpellCondition::HellrimeDexterity,
                },
            )?;
        }
        record_essence_save(state, casting, target_id, saved);
        facts.push(format!(
            "Hellrime Blast Fortitude DC {}: saved {saved}; failure adds -4 Dexterity for 10 minutes. Hellrime penalties do not add together; cold damage immunity/resistance alone does not prevent this separate aspect.",
            ctx.cast.save_dc
        ));
        Ok(())
    }

    fn apply_frightful_blast(
        &self,
        ctx: &BlastEssenceContext<'_>,
        state: &mut ClassPlay,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        let target_id = &ctx.delivery.defense.target;
        let casting = &ctx.delivery.casting;
        let outcome = blast_outcome(state, casting, target_id)?;
        let fear_immune = crate::combat::immune(state, target_id, BodyImmunity::MindAffecting)
            || crate::paladin::fear_immune(ctx.draft, target_id)
            || state
                .scene
                .encounter
                .combat
                .get(target_id)
                .is_some_and(|actor| actor.fear_immune || actor.intelligence == 0);
        let already_afraid = ["shaken", "frightened", "panicked"]
            .iter()
            .any(|name| crate::combat::condition(state, target_id, name));
        if outcome_blocked(outcome, true)
            || fear_immune
            || already_afraid
            || !target_alive(state, target_id)
        {
            facts.push(
                "Frightful aspect not applied: resisted/immune, mindless, dead or already afraid. Existing fear is not refreshed or escalated, and applicable blast damage remains unchanged."
                    .into(),
            );
            return Ok(());
        }
        let mut context = ctx.current.clone();
        context.class_play = state.clone();
        let saved = self.effective_fear_save(
            &context,
            target_id,
            SaveKind::Will,
            ctx.cast.save_dc,
            ctx.delivery.defense.save_roll,
            facts,
        )?;
        if !saved {
            insert_timed_blast_condition(
                state,
                TimedBlastCondition {
                    casting,
                    suffix: "frightful",
                    name: "Frightful Blast",
                    target: target_id,
                    caster_level: ctx.cast.caster_level,
                    duration_seconds: 60,
                    overflow_msg: "Frightful duration overflow",
                    condition: SpellCondition::Shaken,
                },
            )?;
        }
        record_essence_save(state, casting, target_id, saved);
        facts.push(format!(
            "Frightful Blast Will DC {}: saved {saved}; failure adds one minute shaken without changing blast damage.",
            ctx.cast.save_dc
        ));
        Ok(())
    }

    fn apply_sickening_blast(
        &self,
        ctx: &BlastEssenceContext<'_>,
        state: &mut ClassPlay,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        let target_id = &ctx.delivery.defense.target;
        let casting = &ctx.delivery.casting;
        let outcome = blast_outcome(state, casting, target_id)?;
        let eligible = !outcome_blocked(outcome, true)
            && ctx.target.living()
            && target_alive(state, target_id)
            && !crate::combat::immune(
                state,
                target_id,
                BodyImmunity::FortitudeUnlessObjectOrHarmless,
            )
            && !crate::combat::immune(state, target_id, BodyImmunity::Sickened)
            && !crate::combat::condition(state, target_id, "sickened");
        if !eligible {
            facts.push(
                "Sickening aspect not applied: resisted/immune, nonliving/dead or already sickened; otherwise applicable blast damage remains unchanged and existing sickness is not refreshed."
                    .into(),
            );
            return Ok(());
        }
        let mut context = ctx.current.clone();
        context.class_play = state.clone();
        let saved = self.effective_save(
            &context,
            target_id,
            SaveKind::Fortitude,
            ctx.cast.save_dc,
            ctx.delivery.defense.save_roll,
            facts,
        )?;
        record_essence_save(state, casting, target_id, saved);
        if !saved {
            insert_timed_blast_condition(
                state,
                TimedBlastCondition {
                    casting,
                    suffix: "sickening",
                    name: "Sickening Blast",
                    target: target_id,
                    caster_level: ctx.cast.caster_level,
                    duration_seconds: 60,
                    overflow_msg: "Sickening duration overflow",
                    condition: SpellCondition::Sickened,
                },
            )?;
        }
        facts.push(format!(
            "Sickening Blast Fortitude DC {}: saved {saved}; a failed save adds one minute of sickness without reducing blast damage.",
            ctx.cast.save_dc
        ));
        Ok(())
    }
}

fn apply_vitriolic_blast(
    ctx: &BlastEssenceContext<'_>,
    state: &mut ClassPlay,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    let target_id = &ctx.delivery.defense.target;
    let casting = &ctx.delivery.casting;
    let outcome = blast_outcome(state, casting, target_id)?;
    if matches!(outcome.effect.as_str(), "negated" | "absorbed") || !target_alive(state, target_id)
    {
        return Ok(());
    }
    let now = state.scene.encounter.seconds;
    let rounds = ctx.cast.caster_level.max(0) as u64 / 5;
    if rounds > 0 {
        let expires = now
            .checked_add(rounds * 6)
            .ok_or_else(|| EngineError::overflow("Vitriolic duration overflow"))?;
        let next_tick = now
            .checked_add(6)
            .ok_or_else(|| EngineError::overflow("Vitriolic tick overflow"))?;
        state.combat.tactics.vitriolic_acid.insert(
            casting.clone(),
            VitriolicAcid {
                target: target_id.clone(),
                next_tick,
                expires,
            },
        );
        facts.push(format!(
            "Vitriolic acid persists for {rounds} following rounds, 2d6 acid each round, no ignition save and no SR. Initial acid resistance does not remove the remaining acid."
        ));
    }
    Ok(())
}
