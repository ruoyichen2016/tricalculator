//! SRD psionic Concentration: an actual reserve and one native focus.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
pub(crate) fn focused(state: &pcgen_core::class_play::ClassPlay) -> bool {
    state.psionics.psionic_focus.is_some()
        && (state
            .psionics
            .psionic_reserve
            .as_ref()
            .is_some_and(|reserve| reserve.available > 0)
            || crate::lurk_drain::temporary_available(state).is_ok_and(|points| points > 0))
        && state
            .scene
            .actors
            .get("self")
            .is_some_and(|actor| !actor.dead && !actor.unconscious)
        && !["unconscious", "sleeping", "asleep", "meditative trance"]
            .iter()
            .any(|name| crate::combat::condition(state, "self", name))
}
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
                    || state
                        .scene
                        .actors
                        .get(*target)
                        .is_none_or(|actor| actor.dead || actor.unconscious)
                    || ["unconscious", "sleeping", "asleep", "meditative trance"]
                        .iter()
                        .any(|name| crate::combat::condition(state, target, name)))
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
    ) -> Result<PlayResult, String> {
        if target == "self" || source.trim().is_empty() || source.len() > 1000 {
            return Err("Use the native self reserve/focus operations; external actors require their own current evidence source".into());
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or("Register the external psionic actor")?;
        if d.class_play
            .psionics
            .power_manifester_resources
            .get(target)
            .is_some_and(|ledger| ledger.available != available)
        {
            return Err("External focus evidence must use the registered actual manifestation reserve; it cannot restore drained or paid points".into());
        }
        if is_focused
            && (available == 0
                || actor.dead
                || actor.unconscious
                || ["unconscious", "sleeping", "asleep", "meditative trance"]
                    .iter()
                    .any(|name| crate::combat::condition(&d.class_play, target, name)))
        {
            return Err(
                "Actual external focus requires consciousness and a positive actual PP reserve"
                    .into(),
            );
        }
        if is_focused
            && d.class_play
                .psionics
                .external_psionic_focus
                .get(target)
                .is_some_and(|prior| !prior.focused)
            && !actual_acquisition
        {
            return Err("Restoring a recorded lost focus requires confirmation that a new actual acquisition was resolved externally".into());
        }
        let mut state = d.class_play.clone();
        refresh(&mut state);
        if is_focused
            && state
                .psionics
                .external_psionic_focus
                .get(target)
                .is_some_and(|prior| !prior.focused)
            && !actual_acquisition
        {
            return Err("Reconcile the actual newly acquired focus after its previous loss".into());
        }
        state.psionics.external_psionic_focus.insert(
            target.into(),
            pcgen_core::class_play::ExternalPsionicFocus {
                focused: is_focused,
                available: Some(available),
                seconds: state.scene.encounter.seconds,
                source: source.trim().into(),
            },
        );
        crate::feature_resolution::finish(state,true,vec![format!("External psionic evidence for {target}: actual reserve {available}, focus {is_focused}, new acquisition resolved externally {actual_acquisition}. No native PP recovery, meditation or action expenditure granted. Source: {source}")])
    }

    /// Sourced reconciliation of an actual shared reserve, not free recovery.
    pub fn record_actual_psionic_reserve(
        &self,
        d: &CharacterDraft,
        available: u32,
        source: &str,
        actual_reserve: bool,
    ) -> Result<PlayResult, String> {
        if !actual_reserve || source.trim().is_empty() || source.len() > 4000 {
            return Err("Record the actual remaining shared power points and their source; this does not recover or create power points".into());
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let capacity = snapshot
            .power_points
            .values()
            .try_fold(0u32, |sum, value| sum.checked_add((*value).max(0) as u32))
            .ok_or("Psionic capacity overflow")?;
        if available > capacity {
            return Err("The actual reserve exceeds currently supported native class capacities; external bonus sources require separate implementation".into());
        }
        let mut state = d.class_play.clone();
        state.psionics.psionic_reserve = Some(pcgen_core::magic::PsionicReserve {
            available,
            seconds: state.scene.encounter.seconds,
            source: source.trim().into(),
        });
        refresh(&mut state);
        crate::feature_resolution::finish(state,true,vec![format!("Actual shared psionic reserve reconciled to {available}; no recovery or manifestation is granted. Zero ordinary PP ends native focus unless currently usable drained PP remain. Source: {source}")])
    }
    pub fn gain_psionic_focus(
        &self,
        d: &CharacterDraft,
        die: u32,
        source: &str,
        actual_opportunities_and_distractions_resolved: bool,
    ) -> Result<PlayResult, String> {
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
    ) -> Result<PlayResult, String> {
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
    ) -> Result<PlayResult, String> {
        if crate::divine_mind::elements_mantle_acquired(d) != element.is_some() {
            return Err("Select one element when gaining focus with the acquired Elements mantle; other characters do not acquire an elemental grant".into());
        }
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        if crate::mantle_confusion::confused(d, "self")
            && !d
                .class_play
                .combat
                .tactics
                .confusion_turn
                .is_some_and(|(_, behavior)| {
                    behavior == pcgen_core::combat::ConfusionBehavior::ActNormally
                })
        {
            return Err("Gaining psionic focus while confused requires the current Act Normally result; immunity begins only after successful meditation".into());
        }
        if !(1..=20).contains(&die)
            || source.trim().is_empty()
            || source.len() > 4000
            || !actual_opportunities_and_distractions_resolved
        {
            return Err("Resolve the actual provoking full-round meditation and distractions, then supply a Concentration d20 and source".into());
        }
        let mut state = d.class_play.clone();
        refresh(&mut state);
        let mut facts = Vec::new();
        let fate_event = format!("psionic-focus:{}", d.class_play.revision);
        let granted_fate = if let Some(class) = fate_class {
            if state.psionics.fate_mantle_concentration.is_some() {
                return Err("Choose either the queued Fate Concentration declaration or this direct Fate option, not both".into());
            }
            if state.psionics.repose_declaration.is_some() {
                return Err("Clear the unused Repose declaration before spending the same focus on Fate for meditation".into());
            }
            crate::fate_granted::consume(d, &mut state, class, &fate_event, die, source)?
        } else {
            crate::fate_granted::consume_concentration(d, &mut state, &fate_event, die, &mut facts)?
        };
        let repose = crate::repose::consume(d, &mut state, &fate_event, &mut facts)?;
        if state.psionics.psionic_focus.is_some()
            || (state
                .psionics
                .psionic_reserve
                .as_ref()
                .is_none_or(|reserve| reserve.available == 0)
                && crate::lurk_drain::temporary_available(&state)? == 0)
        {
            return Err(
                "Require at least one actual remaining power point and no existing psionic focus"
                    .into(),
            );
        }
        let mut context = d.clone();
        context.class_play = state.clone();
        let capacity = self
            .evaluate(&context)
            .power_points
            .values()
            .try_fold(0u32, |sum, value| sum.checked_add((*value).max(0) as u32))
            .ok_or("Psionic capacity overflow")?;
        if state
            .psionics
            .psionic_reserve
            .as_ref()
            .is_some_and(|reserve| reserve.available > capacity)
        {
            return Err("Reconcile the actual psionic reserve after class/ability eligibility changed before gaining focus".into());
        }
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
            "self",
            pcgen_core::magic::FateAuraRoll::PsionicFocus,
            "Concentration",
            die,
            &fate_event,
            None,
            &mut facts,
        )?;
        let total = self.skill_check_total(&context, "Concentration", Some(die), true)?
            + i64::from(fate)
            + i64::from(repose)
            + i64::from(granted_fate);
        if granted_fate > 0 {
            facts.push(format!("Fate granted ability: +{granted_fate} from its selected granting class. The old focus and today's granted use were spent before deriving Concentration; only a successful meditation creates a new focus."));
        }
        crate::reactive_actions::spend_full_round_action(&mut state)?;
        let passed = total >= 20;
        state
            .psionics
            .psionic_focus_attempts
            .push(pcgen_core::magic::PsionicFocusAttempt {
                seconds: state.scene.encounter.seconds,
                die,
                total,
                passed,
                source: source.trim().into(),
            });
        if passed {
            state.psionics.psionic_focus = Some(pcgen_core::magic::PsionicFocus {
                element,
                seconds: state.scene.encounter.seconds,
                source: source.trim().into(),
            });
        }
        facts.push(format!("Psionic focus Concentration {total} vs DC 20, passed {passed}. One full-round action spent on success or failure; no power point paid. Actual opportunity attacks and distractions were resolved separately. Source: {source}"));
        crate::feature_resolution::finish(state, passed, facts)
    }
}
