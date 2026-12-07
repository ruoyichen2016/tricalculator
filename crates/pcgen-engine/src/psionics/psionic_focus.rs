//! SRD psionic Concentration: an actual reserve and one native focus.
use crate::divine_mind::aura_engine::{
    reject_input, reject_rule, ActionCost, AuraContext, MantleAuraEngine, MantleGate,
};
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineResult};
pub(crate) use pcgen_engine_core::play_queries::psionic_focus::focused;

const FOCUS_LOST_CONDITIONS: &[&str] = &["unconscious", "sleeping", "asleep", "meditative trance"];

pub(crate) fn refresh(state: &mut pcgen_core::class_play::ClassPlay) {
    if !focused(state) {
        state.psionics.psionic_focus = None;
    }
    let lost: Vec<_> = state
        .psionics
        .external_psionic_focus
        .iter()
        .filter(|(target, record)| {
            record.focused
                && (record.available == Some(0)
                    || AuraContext::is_incapacitated(state, target, FOCUS_LOST_CONDITIONS))
        })
        .map(|(target, _)| target.clone())
        .collect();
    for target in lost {
        if let Some(record) = state.psionics.external_psionic_focus.get_mut(&target) {
            record.focused = false;
            record.seconds = state.scene.encounter.seconds;
            record.source = format!(
                "Focus lost through current consciousness/reserve state; previous evidence: {}",
                record.source
            );
        }
    }
}

impl Engine {
    /// Reconcile externally resolved resources; never grants a native meditation.
    pub fn record_external_psionic_focus(
        &self,
        d: &CharacterDraft,
        target: &str,
        available: u32,
        is_focused: bool,
        actual_acquisition: bool,
        source: &str,
    ) -> EngineResult<PlayResult> {
        let req_msg = "Use the native self reserve/focus operations; external actors require their own current evidence source";
        reject_input(target == "self", req_msg)?;
        let trimmed_source = MantleGate::require_source(source, true, 1000, req_msg)?;
        MantleAuraEngine::aura_context(d).actor(target, "Register the external psionic actor")?;
        reject_rule(
            d.class_play
                .psionics
                .power_manifester_resources
                .get(target)
                .is_some_and(|ledger| ledger.available != available),
            "External focus evidence must use the registered actual manifestation reserve; it cannot restore drained or paid points",
        )?;
        reject_rule(
            is_focused
                && (available == 0
                    || AuraContext::is_incapacitated(&d.class_play, target, FOCUS_LOST_CONDITIONS)),
            "Actual external focus requires consciousness and a positive actual PP reserve",
        )?;
        reject_rule(
            is_focused
                && d.class_play
                    .psionics
                    .external_psionic_focus
                    .get(target)
                    .is_some_and(|prior| !prior.focused)
                && !actual_acquisition,
            "Restoring a recorded lost focus requires confirmation that a new actual acquisition was resolved externally",
        )?;
        let mut state = d.class_play.clone();
        refresh(&mut state);
        reject_rule(
            is_focused
                && state
                    .psionics
                    .external_psionic_focus
                    .get(target)
                    .is_some_and(|prior| !prior.focused)
                && !actual_acquisition,
            "Reconcile the actual newly acquired focus after its previous loss",
        )?;
        state.psionics.external_psionic_focus.insert(
            target.into(),
            pcgen_core::class_play::ExternalPsionicFocus {
                focused: is_focused,
                available: Some(available),
                seconds: state.scene.encounter.seconds,
                source: trimmed_source.into(),
            },
        );
        MantleAuraEngine::finish(state, true, vec![format!("External psionic evidence for {target}: actual reserve {available}, focus {is_focused}, new acquisition resolved externally {actual_acquisition}. No native PP recovery, meditation or action expenditure granted. Source: {source}")])
    }

    /// Sourced reconciliation of an actual shared reserve, not free recovery.
    pub fn record_actual_psionic_reserve(
        &self,
        d: &CharacterDraft,
        available: u32,
        source: &str,
        actual_reserve: bool,
    ) -> EngineResult<PlayResult> {
        let trimmed_source = MantleGate::require_source(
            source,
            actual_reserve,
            4000,
            "Record the actual remaining shared power points and their source; this does not recover or create power points",
        )?;
        let snapshot = MantleGate::evaluate_available(self, d, None)?;
        let capacity = MantleGate::total_psionic_capacity(&snapshot)?;
        reject_rule(
            available > capacity,
            "The actual reserve exceeds currently supported native class capacities; external bonus sources require separate implementation",
        )?;
        let mut state = d.class_play.clone();
        state.psionics.psionic_reserve = Some(pcgen_core::magic::PsionicReserve {
            available,
            seconds: state.scene.encounter.seconds,
            source: trimmed_source.into(),
        });
        refresh(&mut state);
        MantleAuraEngine::finish(state, true, vec![format!("Actual shared psionic reserve reconciled to {available}; no recovery or manifestation is granted. Zero ordinary PP ends native focus unless currently usable drained PP remain. Source: {source}")])
    }

    pub fn gain_psionic_focus(
        &self,
        d: &CharacterDraft,
        die: u32,
        source: &str,
        actual_opportunities_and_distractions_resolved: bool,
    ) -> EngineResult<PlayResult> {
        self.gain_psionic_focus_with_element(
            d,
            die,
            source,
            actual_opportunities_and_distractions_resolved,
            None,
        )
    }

    pub fn gain_psionic_focus_with_element(
        &self,
        d: &CharacterDraft,
        die: u32,
        source: &str,
        actual_opportunities_and_distractions_resolved: bool,
        element: Option<pcgen_core::magic::MantleElement>,
    ) -> EngineResult<PlayResult> {
        self.gain_psionic_focus_with_fate(
            d,
            die,
            source,
            actual_opportunities_and_distractions_resolved,
            element,
            None,
        )
    }

    pub fn gain_psionic_focus_with_fate(
        &self,
        d: &CharacterDraft,
        die: u32,
        source: &str,
        actual_opportunities_and_distractions_resolved: bool,
        element: Option<pcgen_core::magic::MantleElement>,
        fate_class: Option<&str>,
    ) -> EngineResult<PlayResult> {
        let gate = MantleAuraEngine::gate(d);
        reject_input(
            crate::divine_mind::elements_mantle_acquired(d) != element.is_some(),
            "Select one element when gaining focus with the acquired Elements mantle; other characters do not acquire an elemental grant",
        )?;
        gate.require_action_available()?;
        gate.require_attention()?;
        reject_rule(
            crate::mantle_confusion::confused(d, "self")
                && !d
                    .class_play
                    .combat
                    .tactics
                    .confusion_turn
                    .is_some_and(|(_, behavior)| {
                        behavior == pcgen_core::combat::ConfusionBehavior::ActNormally
                    }),
            "Gaining psionic focus while confused requires the current Act Normally result; immunity begins only after successful meditation",
        )?;
        let req_msg = "Resolve the actual provoking full-round meditation and distractions, then supply a Concentration d20 and source";
        MantleGate::require_d20(die, req_msg)?;
        let trimmed_source = MantleGate::require_source(
            source,
            actual_opportunities_and_distractions_resolved,
            4000,
            req_msg,
        )?;
        let mut state = d.class_play.clone();
        let mut ledger = d.encounter_ledger.clone();
        refresh(&mut state);
        let mut facts = Vec::new();
        let fate_event = format!("psionic-focus:{}", d.class_play.revision);
        let granted_fate = if let Some(class) = fate_class {
            reject_rule(
                ledger.fate_mantle_concentration().is_some(),
                "Choose either the queued Fate Concentration declaration or this direct Fate option, not both",
            )?;
            reject_rule(
                ledger.repose_declaration().is_some(),
                "Clear the unused Repose declaration before spending the same focus on Fate for meditation",
            )?;
            crate::fate_granted::consume(d, &mut state, class, &fate_event, die, source)?
        } else {
            crate::fate_granted::consume_concentration(
                d,
                &mut state,
                &mut ledger,
                &fate_event,
                die,
                &mut facts,
            )?
        };
        let repose = crate::repose::consume(d, &mut state, &mut ledger, &fate_event, &mut facts)?;
        let temp_pp = crate::lurk_drain::temporary_available(&state)?;
        reject_rule(
            state.psionics.psionic_focus.is_some()
                || (state
                    .psionics
                    .psionic_reserve
                    .as_ref()
                    .is_none_or(|reserve| reserve.available == 0)
                    && temp_pp == 0),
            "Require at least one actual remaining power point and no existing psionic focus",
        )?;
        let mut context = MantleAuraEngine::draft_with_state(d, &state);
        let capacity = MantleGate::total_psionic_capacity(&self.evaluate(&context))?;
        reject_rule(
            state
                .psionics
                .psionic_reserve
                .as_ref()
                .is_some_and(|reserve| reserve.available > capacity),
            "Reconcile the actual psionic reserve after class/ability eligibility changed before gaining focus",
        )?;
        facts.extend(crate::weaken_heart::trigger_attempt(
            &mut state,
            "self",
            &fate_event,
            source,
        )?);
        context.class_play = state.clone();
        let fate = self.consume_divine_mind_fate(
            &context,
            &mut state,
            crate::mantle_fate::DivineMindFateCheck {
                recipient: "self",
                roll: pcgen_core::magic::FateAuraRoll::PsionicFocus,
                subject: "Concentration",
                die,
                event: &fate_event,
                save: None,
            },
            &mut facts,
        )?;
        let total = self.skill_check_total(&context, "Concentration", Some(die), true)?
            + i64::from(fate)
            + i64::from(repose)
            + i64::from(granted_fate);
        if granted_fate > 0 {
            facts.push(format!("Fate granted ability: +{granted_fate} from its selected granting class. The old focus and today's granted use were spent before deriving Concentration; only a successful meditation creates a new focus."));
        }
        MantleGate::spend_action(&mut state, &ledger, ActionCost::FullRound)?;
        let passed = total >= 20;
        state
            .psionics
            .psionic_focus_attempts
            .push(pcgen_core::magic::PsionicFocusAttempt {
                seconds: state.scene.encounter.seconds,
                die,
                total,
                passed,
                source: trimmed_source.into(),
            });
        if passed {
            state.psionics.psionic_focus = Some(pcgen_core::magic::PsionicFocus {
                element,
                seconds: state.scene.encounter.seconds,
                source: trimmed_source.into(),
            });
        }
        facts.push(format!("Psionic focus Concentration {total} vs DC 20, passed {passed}. One full-round action spent on success or failure; no power point paid. Actual opportunity attacks and distractions were resolved separately. Source: {source}"));
        crate::feature_resolution::finish_ledger(state, ledger, passed, facts)
    }
}
