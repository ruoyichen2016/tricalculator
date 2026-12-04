//! Complete Psionic p.12 Corruption and Madness psychic aura.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::{
    class_play::ClassPlay,
    corruption_aura::{CorruptionAuraCheck, CorruptionAuraOutcome, CorruptionCastingKind},
};

pub(crate) fn affects(d: &CharacterDraft, actor: &str) -> bool {
    crate::divine_mind::basic_aura_bonus(
        d,
        actor,
        pcgen_core::magic::DivineMindAura::CorruptionAndMadness,
    ) > 0
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct CorruptionCheckInput<'a> {
    pub(crate) actor: &'a str,
    pub(crate) attempt: &'a str,
    pub(crate) resource: &'a str,
    pub(crate) kind: CorruptionCastingKind,
}

#[derive(Debug, Clone, Copy)]
pub struct CorruptionAuraCheckRequest<'a> {
    pub attempt: &'a str,
    pub actor: &'a str,
    pub resource: &'a str,
    pub kind: CorruptionCastingKind,
    pub die: u32,
    pub modifier: i32,
    pub source: &'a str,
    pub actual_context: bool,
}

impl Engine {
    pub fn corruption_aura_dc(
        &self,
        d: &CharacterDraft,
        actor: &str,
    ) -> Result<Option<i64>, String> {
        if !affects(d, actor) {
            return Ok(None);
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let wisdom = *snapshot
            .stats
            .get("WIS")
            .ok_or("Divine Mind Wisdom unavailable")?;
        Ok(Some(
            10 + (i64::from(wisdom) - 10).div_euclid(2)
                + i64::from(d.level_in_class("Divine Mind") / 2),
        ))
    }

    /// Stores input only; the actual committed attempt resolves the check and
    /// its resource cost together. This is not a reusable successful check.
    pub fn queue_corruption_aura_check(
        &self,
        d: &CharacterDraft,
        req: CorruptionAuraCheckRequest<'_>,
    ) -> Result<PlayResult, String> {
        let CorruptionAuraCheckRequest {
            attempt,
            actor,
            resource,
            kind,
            die,
            modifier,
            source,
            actual_context,
        } = req;
        if !actual_context
            || attempt.trim().is_empty()
            || attempt.len() > 200
            || resource.trim().is_empty()
            || resource.len() > 200
            || source.trim().is_empty()
            || source.len() > 1000
            || !(1..=20).contains(&die)
            || modifier.unsigned_abs() > 10000
        {
            return Err("Supply an actual enemy's casting attempt, original resource identity, Concentration d20/modifier and source for the current aura circumstances".into());
        }
        if d.class_play.psionics.corruption_aura_check.is_some() {
            return Err(
                "Resolve or clear the pending Corruption and Madness check input first".into(),
            );
        }
        if d.class_play
            .psionics
            .corruption_aura_outcomes
            .contains_key(attempt)
            || d.class_play
                .combat
                .tactics
                .spelltheft_external_casts
                .contains_key(attempt)
            || d.class_play
                .combat
                .tactics
                .source_sla_attempts
                .contains(attempt)
            || d.class_play
                .psionics
                .paid_power_attempts
                .contains_key(attempt)
        {
            return Err("Use a new actual attempt identity; a resolved check or committed attempt cannot be rerolled".into());
        }
        let dc=self.corruption_aura_dc(d,actor)?.ok_or("This actor is not currently an enemy affected by the active Corruption and Madness aura")?;
        let available = match kind {
            CorruptionCastingKind::Spell => d
                .class_play
                .combat
                .tactics
                .spelltheft_casters
                .get(actor)
                .is_some_and(|ledger| match &ledger.resources {
                    pcgen_core::spelltheft::SpellResources::Prepared { spells } => {
                        spells.contains_key(resource)
                    }
                    pcgen_core::spelltheft::SpellResources::Spontaneous {
                        known,
                        slots,
                        blocked_until,
                    } => known.get(resource).is_some_and(|spell| {
                        slots.get(&spell.level).copied().unwrap_or(0) > 0
                            && blocked_until.get(resource).copied().unwrap_or(0)
                                <= d.class_play.scene.encounter.seconds
                    }),
                }),
            CorruptionCastingKind::SpellLike => d
                .class_play
                .combat
                .tactics
                .spell_like_sources
                .get(actor)
                .and_then(|abilities| abilities.get(resource))
                .is_some_and(|ability| {
                    ability.currently_available && ability.remaining.is_none_or(|uses| uses > 0)
                }),
            CorruptionCastingKind::Power => d
                .class_play
                .psionics
                .power_manifester_resources
                .get(actor)
                .is_some_and(|ledger| {
                    ledger.known.get(resource).is_some_and(|power| {
                        power.base_cost <= ledger.available
                            && power.base_cost <= ledger.manifester_level
                    })
                }),
        };
        if !available {
            return Err("Register a currently available original spell, spell-like or PP-backed known-power resource; psi-like resource execution remains separate".into());
        }
        let mut state = d.class_play.clone();
        state.psionics.corruption_aura_check = Some(CorruptionAuraCheck {
            attempt: attempt.into(),
            actor: actor.into(),
            resource: resource.into(),
            kind,
            die,
            modifier,
            seconds: state.scene.encounter.seconds,
            source: source.trim().into(),
        });
        crate::feature_resolution::finish(state,true,vec![format!("Corruption and Madness input queued for {actor}, {kind:?}, resource {resource}, actual attempt {attempt}. Current DC {dc}; final DC and coverage are derived again when that attempt commits. No spell resource, action or successful-check credit is created. The external Concentration modifier and enemy classification require source evidence: {source}.")])
    }

    pub fn clear_corruption_aura_check(&self, d: &CharacterDraft) -> Result<PlayResult, String> {
        let mut state = d.class_play.clone();
        state.psionics.corruption_aura_check = None;
        crate::feature_resolution::finish(state,true,vec!["Unused Corruption and Madness check input cleared; no actual casting attempt or check outcome is reversed.".into()])
    }

    pub(crate) fn consume_corruption_aura_check(
        &self,
        d: &CharacterDraft,
        state: &mut ClassPlay,
        input: CorruptionCheckInput<'_>,
        facts: &mut Vec<String>,
    ) -> Result<bool, String> {
        let CorruptionCheckInput {
            actor,
            attempt,
            resource,
            kind,
        } = input;
        let mut context = d.clone();
        context.class_play = state.clone();
        let Some(dc) = self.corruption_aura_dc(&context, actor)? else {
            if state
                .psionics
                .corruption_aura_check
                .as_ref()
                .is_some_and(|check| check.attempt == attempt)
            {
                state.psionics.corruption_aura_check = None;
                facts.push("The actor is no longer inside the applicable hostile aura at this actual attempt; its unused queued input was discarded without granting a stored check.".into());
            }
            return Ok(true);
        };
        if state
            .psionics
            .corruption_aura_outcomes
            .contains_key(attempt)
        {
            return Err(
                "This Corruption and Madness attempt already has its one check outcome".into(),
            );
        }
        let check=state.psionics.corruption_aura_check.as_ref().filter(|check|check.actor==actor && check.attempt==attempt && check.resource==resource && check.kind==kind && check.seconds==state.scene.encounter.seconds)
            .ok_or("Queue the current Corruption and Madness Concentration check for this exact actor, attempt and resource before committing the casting")?.clone();
        let total = i64::from(check.die) + i64::from(check.modifier);
        let passed = total >= dc;
        let aura = state
            .psionics
            .divine_mind_auras
            .as_ref()
            .ok_or("Current aura activation unavailable")?;
        let outcome = CorruptionAuraOutcome {
            check,
            dc,
            total,
            passed,
            aura_started: aura.seconds,
            aura_source: aura.source.clone(),
        };
        facts.push(format!("Corruption and Madness: {} Concentration {} + {} = {total} vs DC {dc}, passed {passed}. This is a skill check, with no automatic natural-1 failure or natural-20 success. The committed attempt spends its original resource even on failure; independent casting restrictions still apply. Source: {}.",actor,outcome.check.die,outcome.check.modifier,outcome.check.source));
        state.psionics.corruption_aura_check = None;
        state
            .psionics
            .corruption_aura_outcomes
            .insert(attempt.into(), outcome);
        Ok(passed)
    }

    /// Materialize an already paid source SLA only after its aura check passed.
    /// Other activation success remains an explicit source fact, not a second
    /// activation or a replacement for the original resource ledger.
    pub fn materialize_corruption_sla_attempt(
        &self,
        d: &CharacterDraft,
        attempt: &str,
        other_activation_succeeded: bool,
    ) -> Result<PlayResult, String> {
        let original = d
            .class_play
            .psionics
            .corruption_sla_attempts
            .get(attempt)
            .ok_or("Record the original source SLA attempt first")?
            .clone();
        if !other_activation_succeeded
            || !original.aura_passed
            || original.casting.is_some()
            || original.seconds != d.class_play.scene.encounter.seconds
            || !d
                .class_play
                .combat
                .tactics
                .source_sla_attempts
                .contains(attempt)
        {
            return Err("Materialize only a successful, already paid, not-yet-materialized source SLA in its actual attempt second; a failed aura check cannot be overridden".into());
        }
        let definition = self
            .pack()
            .spells
            .values()
            .find(|spell| {
                spell.name.eq_ignore_ascii_case(&original.spell)
                    || spell.id.eq_ignore_ascii_case(&original.spell)
            })
            .ok_or("Original spell-backed SLA definition unavailable")?;
        if definition.is_psionic
            || definition.profile.ranged_touch
            || definition.profile.range == pcgen_core::magic::SpellRange::Touch
        {
            return Err("Psionic, ranged-attack and touch SLA delivery require their own native source-relative delivery workflow; no effect was materialized".into());
        }
        let damage = definition
            .profile
            .damage
            .as_ref()
            .map(|profile| {
                crate::class_actions::damage_range(profile, original.caster_level, 0, &[])
            })
            .transpose()?;
        let mut state = d.class_play.clone();
        let casting = self.record_spell_effect(
            d,
            &mut state,
            crate::spell_defenses::recording::SpellEffectRecord {
                spell: &original.spell,
                cl: original.caster_level,
                dc: original.save_dc,
                damage: damage.as_ref(),
                use_feats: false,
                metamagic: &[],
            },
        )?;
        let event = state
            .scene
            .cast_effects
            .get_mut(&casting)
            .ok_or("New source SLA effect unavailable")?;
        event.origin = pcgen_core::class_play::EffectOrigin::SpellLike {
            actor_id: original.actor.clone(),
            creature_type: original
                .magical_creature_type
                .clone()
                .unwrap_or_else(|| original.creature_type.clone()),
        };
        event.caster_actor = Some(original.actor.clone());
        event.caster_incorporeal = Some(original.incorporeal);
        event.caster_spirit = original.spirit;
        if event.spell.eq_ignore_ascii_case("Shield") {
            event.bound_target = Some(original.actor.clone());
        }
        state
            .scene
            .casting_planes
            .insert(casting.clone(), original.plane);
        state
            .psionics
            .corruption_sla_attempts
            .get_mut(attempt)
            .ok_or("Original SLA attempt unavailable")?
            .casting = Some(casting.clone());
        crate::feature_resolution::finish(state,true,vec![format!("Source SLA attempt {attempt} materialized once as {casting}; original owner {}, CL {}, DC {}. Original use and aura check are not charged again. Other activation success was source-confirmed; target defenses and effects remain their separate native resolutions.",original.actor,original.caster_level,original.save_dc)])
    }
}
