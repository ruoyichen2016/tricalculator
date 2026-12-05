//! Complete Psionic p.10 Consumption; source-bound payment, not power effects.
use crate::divine_mind::aura_engine::{
    reject_input, reject_missing, reject_rule, reject_ruling, ActionCost, AuraContext, LegacyExt,
    MantleAuraEngine, MantleGate, OptionExt,
};
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::consumption_aura::{
    ConsumptionReaction, ManifestationPowerResource, PaidPowerAttempt, PaidPowerStatus,
    PowerManifesterResources,
};

const MANIFESTER_INCAPACITATED: &[&str] = &[
    "unconscious",
    "asleep",
    "sleeping",
    "stunned",
    "dazed",
    "nauseated",
];

fn require_source(source: &str, actual: bool) -> EngineResult<&str> {
    MantleGate::require_source(
        source,
        actual,
        4000,
        "Supply the actual source-confirmed power resources or committed manifestation circumstances; this operation does not establish them from a checkbox",
    )
}

fn external_actor(d: &CharacterDraft, actor: &str) -> EngineResult<()> {
    reject_missing(
        actor == "self" || !d.class_play.scene.actors.contains_key(actor),
        "Register an external manifester; self manifestation and stealing from one's own reserve need a separate native workflow",
    )
}

#[derive(Debug, Clone, Copy)]
pub struct PowerManifesterRequest<'a> {
    pub actor: &'a str,
    pub available: u32,
    pub maximum: u32,
    pub manifester_level: u32,
    pub source: &'a str,
    pub actual_profile: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct ManifestationPowerRequest<'a> {
    pub actor: &'a str,
    pub resource: &'a str,
    pub power: &'a str,
    pub power_level: u32,
    pub base_cost: u32,
    pub source: &'a str,
    pub actual_known: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct PaidPowerAttemptRequest<'a> {
    pub attempt: &'a str,
    pub actor: &'a str,
    pub resource: &'a str,
    pub cost: u32,
    pub consume: bool,
    pub source: &'a str,
    pub actual_context: bool,
    pub other_manifestation_succeeded: bool,
}

struct ConsumptionReactionOutcome {
    reaction: ConsumptionReaction,
    paid: u32,
    stolen: u32,
    status: PaidPowerStatus,
}

impl Engine {
    /// Initialize once. Neither adding another known power nor recording an
    /// attempt can restore this reserve or replace its original parameters.
    pub fn register_power_manifester_checked(
        &self,
        d: &CharacterDraft,
        req: PowerManifesterRequest<'_>,
    ) -> EngineResult<PlayResult> {
        let PowerManifesterRequest {
            actor,
            available,
            maximum,
            manifester_level,
            source,
            actual_profile,
        } = req;
        let trimmed_source = require_source(source, actual_profile)?;
        external_actor(d, actor)?;
        reject_input(
            maximum > 100000 || available > maximum || !(1..=1000).contains(&manifester_level),
            "Supply a bounded actual remaining/maximum reserve and positive manifester level",
        )?;
        reject_rule(
            d.class_play.psionics.power_manifester_resources.contains_key(actor),
            "This manifester's reserve is already registered; re-registration cannot replenish power points or replace the original profile",
        )?;
        reject_rule(
            d.class_play
                .psionics
                .external_psionic_focus
                .get(actor)
                .and_then(|focus| focus.available)
                .is_some_and(|points| points != available),
            "Actual reserve registration must agree with the existing external focus reserve evidence",
        )?;
        let mut state = d.class_play.clone();
        state.psionics.power_manifester_resources.insert(
            actor.into(),
            PowerManifesterResources {
                available,
                maximum,
                manifester_level,
                registered: state.scene.encounter.seconds,
                source: trimmed_source.into(),
                known: Default::default(),
            },
        );
        MantleAuraEngine::finish(state, true, vec![format!("Actual external manifester {actor}: {available}/{maximum} remaining PP, ML {manifester_level}. This one-time source registration creates no recovery, known power, manifestation or power effect. Source: {source}")])
    }
    pub fn register_power_manifester(
        &self,
        d: &CharacterDraft,
        req: PowerManifesterRequest<'_>,
    ) -> Result<PlayResult, String> {
        self.register_power_manifester_checked(d, req)
            .map_err(Into::into)
    }

    pub fn register_manifestation_power_checked(
        &self,
        d: &CharacterDraft,
        req: ManifestationPowerRequest<'_>,
    ) -> EngineResult<PlayResult> {
        let ManifestationPowerRequest {
            actor,
            resource,
            power,
            power_level,
            base_cost,
            source,
            actual_known,
        } = req;
        let trimmed_source = require_source(source, actual_known)?;
        external_actor(d, actor)?;
        let ledger = d
            .class_play
            .psionics
            .power_manifester_resources
            .get(actor)
            .or_missing("Register the actual manifester reserve first")?;
        let param_msg = "Supply a unique resource identity, actual power level 1–9 and positive sourced base PP cost within the registered manifester level";
        MantleGate::require_bounded_text(resource, 200, param_msg)?;
        reject_input(
            !(1..=9).contains(&power_level)
                || base_cost == 0
                || base_cost > ledger.manifester_level,
            param_msg,
        )?;
        let (def_id, def_name) = self.find_psionic_power(power).or_input(
            "Select a native psionic power definition; ordinary spells, free text and psi-like use records cannot spend this PP ledger",
        )?;
        reject_rule(
            ledger.known.contains_key(resource)
                || ledger.known.values().any(|known| known.power == def_id),
            "This power or resource identity is already registered; aliases cannot replace its original source cost or parameters",
        )?;
        let mut state = d.class_play.clone();
        state
            .psionics
            .power_manifester_resources
            .get_mut(actor)
            .or_rule("Original manifester ledger unavailable")?
            .known
            .insert(
                resource.into(),
                ManifestationPowerResource {
                    power: def_id,
                    power_level,
                    base_cost,
                    source: trimmed_source.into(),
                },
            );
        MantleAuraEngine::finish(state, true, vec![format!("{actor} known power {resource}: {def_name}, level {power_level}, base {base_cost} PP. Actual class access, ability prerequisite and cost come from the recorded source because the native power catalog does not yet model them fully. No point or action is spent. Source: {source}")])
    }
    pub fn register_manifestation_power(
        &self,
        d: &CharacterDraft,
        req: ManifestationPowerRequest<'_>,
    ) -> Result<PlayResult, String> {
        self.register_manifestation_power_checked(d, req)
            .map_err(Into::into)
    }

    pub fn consumption_aura_amount(&self, d: &CharacterDraft, actor: &str) -> u32 {
        if crate::divine_mind::basic_aura_bonus(
            d,
            actor,
            pcgen_core::magic::DivineMindAura::Consumption,
        ) == 0
        {
            return 0;
        }
        match d.level_in_class("Divine Mind") {
            20.. => 4,
            14..=19 => 3,
            7..=13 => 2,
            _ => 1,
        }
    }

    fn resolve_consumption_reaction(
        &self,
        d: &CharacterDraft,
        state: &mut pcgen_core::class_play::ClassPlay,
        req: PaidPowerAttemptRequest<'_>,
        before: u32,
        facts: &mut Vec<String>,
    ) -> EngineResult<ConsumptionReactionOutcome> {
        let PaidPowerAttemptRequest {
            attempt,
            actor,
            cost,
            source,
            ..
        } = req;
        let gate = MantleAuraEngine::gate(d);
        gate.require_action_available()?;
        gate.require_attention()?;
        gate.require_supernatural_self()?;
        reject_rule(
            crate::bard::fascinated(d, "self") || !crate::psionic_focus::focused(state),
            "Consumption requires the emitter's actual psionic focus and ability to react",
        )?;
        reject_rule(
            crate::mantle_confusion::confused(d, "self")
                && !d.class_play.combat.tactics.confusion_turn.is_some_and(|(_, b)| {
                    b == pcgen_core::combat::ConfusionBehavior::ActNormally
                }),
            "A deliberate Consumption reaction while confused requires the current Act Normally result",
        )?;
        let amount = self.consumption_aura_amount(d, actor);
        reject_rule(
            amount == 0,
            "This actual manifester is outside the acquired active Consumption aura or its current coverage is suppressed",
        )?;
        let snapshot = MantleGate::evaluate_available(self, d, None)?;
        let maximum = snapshot
            .power_points
            .values()
            .try_fold(0u32, |sum, v| sum.checked_add((*v).max(0) as u32))
            .or_overflow("Psionic capacity overflow")?;
        let own = state
            .psionics
            .psionic_reserve
            .as_ref()
            .or_missing("Record the emitter's actual native power-point reserve")?
            .available;
        reject_rule(
            own > maximum,
            "Reconcile the actual emitter reserve after its native maximum changed",
        )?;
        reject_rule(
            own == maximum,
            "Consumption has no effect at a full reserve; commit the original power attempt without electing this reaction",
        )?;
        reject_ruling(
            maximum - own < amount,
            "The emitter has less room than the printed theft amount; partial-capacity withdrawal ordering requires an explicit ruling and is not silently inferred",
        )?;
        let aura = state
            .psionics
            .divine_mind_auras
            .as_ref()
            .or_rule("Current Consumption activation unavailable")?;
        let (aura_started, aura_source) = (aura.seconds, aura.source.clone());
        let focus_source = state
            .psionics
            .psionic_focus
            .as_ref()
            .or_rule("Actual focus unavailable")?
            .source
            .clone();
        MantleGate::spend_focus_and_action(state, ActionCost::Immediate)?;
        crate::divine_mind::interrupt_aura_meditation(
            state,
            "Consumption reaction interrupted aura meditation",
        );
        // The power was affordable before the reaction. The printed
        // prevention clause rolls back both PP debits, not the reaction.
        let prevented = before - cost < amount;
        let gained = if prevented { 0 } else { amount };
        let (paid, stolen, status) = if prevented {
            (0, 0, PaidPowerStatus::PreventedByConsumption)
        } else {
            (cost, amount, PaidPowerStatus::PaidEffectsPending)
        };
        let own_after = own
            .checked_add(gained)
            .or_overflow("Psionic reserve overflow")?;
        if gained > 0 {
            let now = state.scene.encounter.seconds;
            let reserve = state
                .psionics
                .psionic_reserve
                .as_mut()
                .or_rule("Actual emitter reserve unavailable")?;
            reserve.available = own_after;
            reserve.seconds = now;
            reserve.source =
                format!("Consumption from {actor}, committed power attempt {attempt}; {source}");
        }
        let reaction = ConsumptionReaction {
            amount,
            stolen,
            gained,
            prevented,
            own_reserve_before: own,
            own_reserve_after: own_after,
            own_maximum: maximum,
            aura_started,
            aura_source,
            focus_source,
        };
        facts.push(format!("Consumption reaction spent one native immediate action and actual psionic focus. Printed theft {amount}; prevented {prevented}, stolen {stolen}, gained {gained}; emitter reserve {own} -> {own_after}/{maximum}. A prevented manifestation pays no power points and transfers none; the reaction action and focus remain spent."));
        Ok(ConsumptionReactionOutcome {
            reaction,
            paid,
            stolen,
            status,
        })
    }

    /// Commits the source actor's actual attempt once, paying its PP in the
    /// same state transition as concentration and any Consumption reaction.
    /// The success status deliberately leaves power effects pending.
    pub fn record_paid_power_attempt_checked(
        &self,
        d: &CharacterDraft,
        req: PaidPowerAttemptRequest<'_>,
    ) -> EngineResult<PlayResult> {
        let PaidPowerAttemptRequest {
            attempt,
            actor,
            resource,
            cost,
            consume,
            source,
            actual_context,
            other_manifestation_succeeded,
        } = req;
        let trimmed_source = require_source(source, actual_context)?;
        external_actor(d, actor)?;
        crate::rogue_strike::require_synaptic_access(&d.class_play, actor).engine()?;
        let attempt_msg = "Use one new actual committed manifestation identity; a paid, prevented or failed attempt cannot be replayed";
        MantleGate::require_bounded_text(attempt, 200, attempt_msg)?;
        reject_input(
            AuraContext::has_shared_attempt_collision(&d.class_play, attempt),
            attempt_msg,
        )?;
        MantleAuraEngine::aura_context(d).actor(actor, "Register the manifester")?;
        reject_rule(
            AuraContext::is_incapacitated(&d.class_play, actor, MANIFESTER_INCAPACITATED)
                || crate::bard::fascinated(d, actor),
            "This actor cannot currently perform the actual manifestation attempt",
        )?;
        let ledger = d
            .class_play
            .psionics
            .power_manifester_resources
            .get(actor)
            .or_missing("Register the actual original manifester reserve")?;
        let power = ledger
            .known
            .get(resource)
            .or_missing("Register the actor's actual known power resource first")?
            .clone();
        reject_rule(
            crate::psionic_drain::blocked(&d.class_play, actor, resource),
            "This power resource is currently inaccessible through a native negative level",
        )?;
        if self.find_psionic_power(&power.power).is_none() {
            return Err(EngineError::rule_data(
                "The registered native power is no longer available",
            ));
        }
        let baseline_manifester_level = ledger.manifester_level;
        let negative_level_penalty =
            crate::necromancy::negative_levels(&d.class_play, actor).max(0) as u32;
        let manifester_level = baseline_manifester_level.saturating_sub(negative_level_penalty);
        reject_rule(
            cost < power.base_cost || cost > manifester_level || cost > ledger.available,
            "The actual chosen power cost must meet its sourced base cost, fit the actual remaining reserve and not exceed the original ML reduced by current negative levels; cost exceptions require their own implementation",
        )?;
        let before = ledger.available;
        let mut state = d.class_play.clone();
        let mut facts = Vec::new();
        let corruption_passed = self.consume_corruption_aura_check_checked(
            d,
            &mut state,
            crate::corruption_aura::CorruptionCheckInput {
                actor,
                attempt,
                resource,
                kind: pcgen_core::corruption_aura::CorruptionCastingKind::Power,
            },
            &mut facts,
        )?;
        let (mut reaction, mut paid, mut stolen) = (None, cost, 0u32);
        let mut status = if !corruption_passed {
            PaidPowerStatus::FailedConcentration
        } else if !other_manifestation_succeeded {
            PaidPowerStatus::FailedOtherCircumstances
        } else {
            PaidPowerStatus::PaidEffectsPending
        };
        if consume && corruption_passed && other_manifestation_succeeded {
            let outcome =
                self.resolve_consumption_reaction(d, &mut state, req, before, &mut facts)?;
            reaction = Some(outcome.reaction);
            paid = outcome.paid;
            stolen = outcome.stolen;
            status = outcome.status;
        } else if consume {
            facts.push("The power failed its concentration or other source-resolved manifestation circumstances before becoming a Consumption trigger. Its ordinary PP cost is lost; no Consumption action, focus or transfer is charged.".into());
        }
        let after = before
            .checked_sub(paid)
            .and_then(|v| v.checked_sub(stolen))
            .or_rule("Original manifester reserve is insufficient")?;
        state
            .psionics
            .power_manifester_resources
            .get_mut(actor)
            .or_rule("Original manifester ledger unavailable")?
            .available = after;
        if let Some(focus) = state.psionics.external_psionic_focus.get_mut(actor) {
            focus.available = Some(after);
            focus.seconds = state.scene.encounter.seconds;
            focus.source = format!(
                "Paid native power attempt {attempt}; previous evidence: {}",
                focus.source
            );
        }
        crate::psionic_focus::refresh(&mut state);
        state.psionics.paid_power_attempts.insert(
            attempt.into(),
            PaidPowerAttempt {
                baseline_manifester_level: Some(baseline_manifester_level),
                negative_level_penalty,
                actor: actor.into(),
                resource: resource.into(),
                power,
                manifester_level,
                seconds: state.scene.encounter.seconds,
                cost,
                paid,
                reserve_before: before,
                reserve_after: after,
                corruption_passed,
                other_circumstances_passed: other_manifestation_succeeded,
                consumption_requested: consume,
                consumption: reaction,
                status,
                source: trimmed_source.into(),
            },
        );
        facts.push(format!("Power attempt {attempt}: {status:?}; original manifester {actor}, baseline ML {baseline_manifester_level} - {negative_level_penalty} negative levels = effective ML {manifester_level}, chosen cost {cost}, paid {paid}, reserve {before} -> {after}. The attempt identity cannot be reused. External action timing, known-power eligibility, chosen augmentation and other interruption resolution are sourced inputs: {source}. PaidEffectsPending is payment and aura resolution only; no power effect, attack, save, resistance result or target change was materialized."));
        MantleAuraEngine::finish(state, status == PaidPowerStatus::PaidEffectsPending, facts)
    }
    pub fn record_paid_power_attempt(
        &self,
        d: &CharacterDraft,
        req: PaidPowerAttemptRequest<'_>,
    ) -> Result<PlayResult, String> {
        self.record_paid_power_attempt_checked(d, req)
            .map_err(Into::into)
    }
}
