//! Phase 2 of delivered spell resolution: target eligibility, immunities,
//! cached/lowered SR, and active spell resistance checks.

use super::delivery::PreparedDelivery;
use crate::{CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{class_play::*, magic::*};

pub(super) struct ValidatedDefenseContext {
    pub(super) chill_undead: bool,
    pub(super) ineligible: bool,
    pub(super) rule: SpellDefenseRule,
    pub(super) defense: SpellDefenses,
    pub(super) protections: Protections,
    pub(super) undead_immune: bool,
    pub(super) ghost_mind_failed: bool,
}

pub(super) struct SrState {
    pub(super) sr_applies: bool,
    pub(super) lowered: bool,
    pub(super) cached_sr: Option<bool>,
    pub(super) sr_checked: Option<bool>,
    pub(super) resisted: bool,
}

pub(super) fn validate_defense_d20_rolls(r: &DefenseRequest) -> EngineResult<()> {
    for roll in [r.sr_roll, r.save_roll, r.massive_roll]
        .into_iter()
        .flatten()
    {
        if !(1..=20).contains(&roll) {
            return Err(EngineError::invalid_input("D20 must be 1–20"));
        }
    }
    Ok(())
}

pub(super) fn check_cached_sr_and_spell_immunity(
    d: &CharacterDraft,
    prepared: &PreparedDelivery<'_>,
    ctx: &ValidatedDefenseContext,
    r: &DefenseRequest,
    facts: &mut Vec<String>,
) -> EngineResult<SrState> {
    let cast = &prepared.cast;
    let source = prepared.source.as_str();
    let rule = &ctx.rule;
    let defense = &ctx.defense;
    let protections = &ctx.protections;
    let mut sr_checked = None;
    let sr_applies = !cast.bypass_sr && rule.spell_resistance && (source != r.target || r.trap);
    let lowered = if sr_applies && (defense.spell_resistance > 0 || protections.spell_immunity) {
        crate::spell_resistance::lowered(d, &r.target, r.sr_lowered)?
    } else {
        false
    };
    let cached_sr = if sr_applies {
        cast.sr_results.get(&r.target).copied()
    } else {
        None
    };
    let resisted = cached_sr.unwrap_or(false)
        || sr_applies && cached_sr.is_none() && protections.spell_immunity && !lowered;
    if let Some(result) = cached_sr {
        facts.push(format!(
            "Reused this casting's original SR result: resisted {result}; no repeat check"
        ));
    }
    if sr_applies && cached_sr.is_none() && protections.spell_immunity && !lowered {
        sr_checked = Some(true);
        facts.push("SR-style spell immunity prevents this spell".into());
    }
    Ok(SrState {
        sr_applies,
        lowered,
        cached_sr,
        sr_checked,
        resisted,
    })
}

impl Engine {
    pub(super) fn validate_defense_inputs(
        &self,
        d: &CharacterDraft,
        casting: &str,
        cast: &mut CastEffect,
        r: &DefenseRequest,
        actor: &SceneActor,
    ) -> EngineResult<ValidatedDefenseContext> {
        let chill_undead = matches!(
            cast.impact,
            Some(pcgen_core::combat::TouchImpact::Chill { .. })
        ) && actor.body == TargetBody::Undead;
        if chill_undead {
            cast.defense = Some(SpellDefenseRule {
                save: SaveKind::Will,
                on_save: SaveEffect::Negates,
                harmless: false,
                spell_resistance: true,
            });
            cast.damage_bounds = None;
            cast.hit_point_damage = Some(false);
            cast.undead_immunity = Some(false);
        }
        let magical_type = self
            .magical_creature_type(d, &r.target)
            .map_err(EngineError::from_legacy)?;
        let oversized = self.exceeds_spell_target_size(d, &r.target, cast.targeting.as_ref())?;
        let ineligible = cast.targeting.as_ref().is_some_and(|t| {
            oversized
                || t.living_only && !actor.living()
                || !t.creature_types.is_empty()
                    && !t
                        .creature_types
                        .iter()
                        .any(|kind| kind.eq_ignore_ascii_case(&magical_type))
        });
        let rule = cast.defense.clone().ok_or_else(|| {
            EngineError::rule_data("Structured saving throw / SR rules unavailable for this spell")
        })?;
        let defense = self.encounter_spell_defenses(d, &r.target)?;
        validate_defense_d20_rolls(r)?;
        let protections = self.encounter_protections(d, &r.target)?;
        crate::necromancy::require_actor(&d.class_play, &r.target)
            .map_err(EngineError::from_legacy)?;
        let undead_immune = if actor.body == TargetBody::Undead {
            cast.undead_immunity.ok_or_else(|| {
                EngineError::needs_ruling(
                    "Undead immunity unavailable: classify whether this Fortitude effect affects objects before resolving it",
                )
            })?
        } else {
            false
        };
        let is_scrying = self
            .pack()
            .spells
            .values()
            .find(|spell| {
                spell.name.eq_ignore_ascii_case(&cast.spell)
                    || spell.id.eq_ignore_ascii_case(&cast.spell)
            })
            .is_some_and(|spell| {
                spell
                    .subschool
                    .as_deref()
                    .is_some_and(|school| school.eq_ignore_ascii_case("Scrying"))
            });
        let ghost_mind_check = d
            .class_play
            .combat
            .tactics
            .ghost_mind_checks
            .get(casting)
            .filter(|check| {
                check.spell == cast.spell
                    && check.caster_level == cast.caster_level
                    && check.caster_actor == cast.caster_actor
            });
        let ghost_mind_active =
            r.target == "self" && is_scrying && crate::ninja::ghost_mind_active(d);
        if ghost_mind_active && ghost_mind_check.is_none() {
            return Err(EngineError::rule_failure(
                "Resolve a matching Ghost Mind check for this spell, original caster and frozen caster level before detecting the ninja; stale records do not authorize another casting",
            ));
        }
        let ghost_mind_failed =
            ghost_mind_active && ghost_mind_check.is_some_and(|check| !check.passed);
        Ok(ValidatedDefenseContext {
            chill_undead,
            ineligible,
            rule,
            defense,
            protections,
            undead_immune,
            ghost_mind_failed,
        })
    }

    pub(super) fn apply_target_immunities(
        &self,
        d: &CharacterDraft,
        cast: &CastEffect,
        r: &DefenseRequest,
        ctx: &ValidatedDefenseContext,
        resisted: &mut bool,
        facts: &mut Vec<String>,
    ) {
        if ctx.ghost_mind_failed {
            *resisted = true;
            facts.push(
                "Recorded Ghost Mind failure prevents this scrying effect from detecting the ninja; other recipients remain independent."
                    .into(),
            );
        }
        let spell_def = self.pack().spells.values().find(|spell| {
            spell.name.eq_ignore_ascii_case(&cast.spell)
                || spell.id.eq_ignore_ascii_case(&cast.spell)
        });
        let fear_spell = spell_def.is_some_and(|spell| {
            spell
                .descriptors
                .iter()
                .any(|descriptor| descriptor.eq_ignore_ascii_case("Fear"))
        });
        let native_name = spell_def
            .map(|spell| spell.name.to_ascii_lowercase())
            .unwrap_or_else(|| cast.spell.to_ascii_lowercase());
        let resolve_sleep =
            crate::dragon_aura::body_immune(self.pack(), d, &r.target, BodyImmunity::Sleep)
                && matches!(native_name.as_str(), "sleep" | "deep slumber");
        let resolve_paralysis =
            crate::dragon_aura::body_immune(self.pack(), d, &r.target, BodyImmunity::Paralysis)
                && (matches!(
                    cast.impact,
                    Some(pcgen_core::combat::TouchImpact::Ghoul { .. })
                ) || matches!(
                    native_name.as_str(),
                    "hold person"
                        | "hold monster"
                        | "mass hold person"
                        | "mass hold monster"
                        | "hold person, mass"
                        | "hold monster, mass"
                ));
        if resolve_sleep || resolve_paralysis {
            *resisted = true;
            facts.push(
                "Active Draconic Resolve prevents this recognized sleep/paralysis effect; no general fear or mind-affecting immunity is inferred."
                    .into(),
            );
        }
        if fear_spell && crate::paladin::fear_immune(d, &r.target) {
            *resisted = true;
            facts.push("Active Paladin Aura of Courage prevents this fear effect.".into());
        }
        if ctx.ineligible
            || (matches!(
                cast.impact,
                Some(
                    pcgen_core::combat::TouchImpact::Idiocy { .. }
                        | pcgen_core::combat::TouchImpact::PhantomThreat { .. }
                )
            ) && (crate::combat::immune(&d.class_play, &r.target, BodyImmunity::MindAffecting)
                || d.class_play
                    .scene
                    .encounter
                    .combat
                    .get(&r.target)
                    .is_some_and(|c| c.intelligence == 0)))
            || (matches!(
                cast.impact,
                Some(pcgen_core::combat::TouchImpact::Fatigue { .. })
            ) && (crate::combat::immune(&d.class_play, &r.target, BodyImmunity::Fatigue)
                || crate::combat::condition(&d.class_play, &r.target, "fatigued")))
        {
            *resisted = true;
            facts.push("Target type or condition immunity prevents this effect".into());
        }
        if ctx.undead_immune {
            *resisted = true;
            facts.push("Undead type immunity prevents this effect".into());
        }
    }

    pub(super) fn resolve_active_spell_resistance(
        &self,
        d: &CharacterDraft,
        prepared: &PreparedDelivery<'_>,
        ctx: &ValidatedDefenseContext,
        r: &DefenseRequest,
        sr: &mut SrState,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        let cast = &prepared.cast;
        let source = prepared.source.as_str();
        let rule = &ctx.rule;
        let defense = &ctx.defense;
        let protections = &ctx.protections;
        if cast.bypass_sr
            || sr.resisted
            || cast
                .energy
                .is_some_and(|e| protections.immunity.contains(&e))
            || !rule.spell_resistance
            || defense.spell_resistance == 0
            || (source == r.target && !r.trap)
            || sr.lowered
            || sr.cached_sr.is_some()
        {
            return Ok(());
        }
        if rule.harmless {
            sr.resisted = true;
            sr.sr_checked = Some(true);
            facts.push(
                "Harmless spell: SR must be voluntarily lowered using the required standard action"
                    .into(),
            );
            return Ok(());
        }
        let die = r
            .sr_roll
            .ok_or_else(|| EngineError::missing_evidence("SR check d20 required"))?;
        let power = crate::spell_resistance::penetration_power(self, d, cast, &r.target)?;
        let planar = crate::divine_mind::planar_spell_penetration(self, d, source, &r.target)?;
        if planar > 0 {
            facts.push(format!(
                "The Planes aura: +{planar} to caster-level penetration against an actual outsider; extraplanar subtype alone is insufficient."
            ));
        }
        let total = i64::from(die)
            + i64::from(cast.caster_level)
            + i64::from(cast.penetration_bonus + power + planar);
        if power > 0 {
            facts.push(format!(
                "Spell Power +{power}: target injured by your melee weapon this encounter"
            ));
        }
        sr.resisted = total < i64::from(defense.spell_resistance);
        sr.sr_checked = Some(sr.resisted);
        facts.push(format!(
            "SR: {die} + CL {} + penetration {} = {total} against {}; natural 1/20 have no automatic result",
            cast.caster_level, cast.penetration_bonus, defense.spell_resistance
        ));
        Ok(())
    }
}
