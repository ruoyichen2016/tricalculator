//! CPsi p.68: class-level bonus, actual focus expenditure, one use per day.
use crate::divine_mind::aura_engine::{
    reject_input, reject_rule, AuraContext, MantleAuraEngine, MantleGate, OptionExt,
};
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{class_play::ClassPlay, fate_granted::FateMantleUse};

fn available_checked(
    d: &CharacterDraft,
    state: &ClassPlay,
    class: &str,
    event: Option<&str>,
) -> EngineResult<(String, &'static str, u32, String)> {
    let context = MantleAuraEngine::draft_with_state(d, state);
    let gate = MantleAuraEngine::gate(&context);
    gate.require_supernatural_self()?;
    MantleGate::require_focused_state(
        state,
        "Fate granted ability requires actual remaining psionic focus",
    )?;
    let day = AuraContext::current_campaign_day(
        state,
        "Record the actual current campaign day before spending daily Fate",
        "Record the actual current campaign day before spending daily Fate",
    )?
    .to_string();
    reject_rule(
        state
            .psionics
            .fate_mantle_uses
            .iter()
            .any(|used| used.day == day || event.is_some_and(|e| used.event == e)),
        "Fate granted ability was already spent on this campaign day or actual event; resting and changing source classes cannot renew it",
    )?;
    let selected = gate.select_required_class(
        "Fate",
        class,
        "Acquire an available Ardent Fate mantle",
        "Acquire an available Divine Mind Fate mantle",
        "Select the actual class granting this Fate mantle; levels are not summed or selected by maximum",
    )?;
    Ok((
        day,
        selected.class_id,
        selected.class_level,
        selected.acquisition_source,
    ))
}

pub(crate) fn consume(
    d: &CharacterDraft,
    state: &mut ClassPlay,
    class: &str,
    event: &str,
    die: u32,
    source: &str,
) -> EngineResult<i32> {
    let msg = "Fate requires an actual identified d20 and bounded source evidence";
    MantleGate::require_d20(die, msg)?;
    reject_input(event.trim().is_empty(), msg)?;
    let trimmed_source = MantleGate::require_source(source, true, 4000, msg)?;
    let (day, class_id, level, mantle_source) = available_checked(d, state, class, Some(event))?;
    let bonus = i32::try_from(level)
        .ok()
        .or_overflow("Fate class-level bonus overflow")?;
    state.psionics.psionic_focus = None;
    state.psionics.fate_mantle_uses.push(FateMantleUse {
        day,
        seconds: state.scene.encounter.seconds,
        event: event.into(),
        die,
        class_id: class_id.into(),
        class_level: level,
        mantle_source,
        source: trimmed_source.into(),
    });
    Ok(bonus)
}
#[derive(Debug, Clone, Copy)]
pub struct FateMentalCheckRequest<'a> {
    pub event: &'a str,
    pub skill: Option<&'a str>,
    pub ability: Option<&'a str>,
    pub class: &'a str,
    pub die: u32,
    pub difficulty: u32,
    pub source: &'a str,
    pub actual_pre_roll_choice: bool,
}

impl Engine {
    pub fn resolve_fate_mental_check(
        &self,
        d: &CharacterDraft,
        req: FateMentalCheckRequest<'_>,
    ) -> EngineResult<PlayResult> {
        let FateMentalCheckRequest {
            event,
            skill,
            ability,
            class,
            die,
            difficulty,
            source,
            actual_pre_roll_choice,
        } = req;
        let req_msg = "Identify one actual mental check, its prior Fate choice, resolved task/action circumstances and bounded difficulty/source";
        let trimmed_source =
            MantleGate::require_source(source, actual_pre_roll_choice, 4000, req_msg)?;
        MantleGate::require_bounded_text(event, 200, req_msg)?;
        reject_input(
            difficulty > 10000
                || d.class_play
                    .psionics
                    .fate_mental_checks
                    .iter()
                    .any(|c| c.event == event),
            req_msg,
        )?;
        MantleAuraEngine::gate(d).require_action_available()?;
        let (name, key) = match (skill, ability) {
            (Some(skill), None) => {
                let def = AuraContext::find_skill(self, skill, "Unknown native skill")?;
                reject_rule(
                    AuraContext::is_knowledge_skill(def),
                    "Use the actual Knowledge-question operation to retain training and no-retry rules",
                )?;
                (
                    def.name.clone(),
                    def.key_stat
                        .clone()
                        .or_data("Skill has no native governing ability")?,
                )
            }
            (None, Some(ability)) => (ability.to_ascii_uppercase(), ability.to_ascii_uppercase()),
            _ => {
                return Err(EngineError::invalid_input(
                    "Choose exactly one mental skill or ability check",
                ))
            }
        };
        reject_rule(
            !["INT", "WIS", "CHA"].contains(&key.as_str()),
            "This entrypoint resolves Intelligence-, Wisdom- or Charisma-based checks; physical checks, attacks and saves use their own consumers",
        )?;
        let mut state = d.class_play.clone();
        let bonus = consume(d, &mut state, class, event, die, source)?;
        let context = MantleAuraEngine::draft_with_state(d, &state);
        let base = if skill.is_some() {
            self.skill_check_total(&context, &name, Some(die), true)?
        } else {
            let snapshot = MantleGate::evaluate_available(self, &context, None)?;
            let score = *snapshot
                .stats
                .get(&key)
                .or_missing("Native mental ability unavailable")?;
            reject_rule(
                score <= 0,
                "A missing or zero mental ability cannot make this check",
            )?;
            i64::from(die) + i64::from((score - 10).div_euclid(2))
                - i64::from(crate::combat::ability_check_condition_penalty(
                    &state, "self",
                ))
                - i64::from(crate::necromancy::negative_levels(&state, "self"))
        };
        let total = base
            .checked_add(i64::from(bonus))
            .or_overflow("Fate mental check total overflow")?;
        let passed = total >= i64::from(difficulty);
        state
            .psionics
            .fate_mental_checks
            .push(pcgen_core::fate_granted::FateMentalCheck {
                event: event.into(),
                check: name.clone(),
                ability: key,
                die,
                bonus,
                total,
                difficulty,
                passed,
                seconds: state.scene.encounter.seconds,
                source: trimmed_source.into(),
            });
        MantleAuraEngine::finish(state, passed, vec![format!("Actual {name} check {event}: native baseline {base} + Fate granting-class bonus {bonus} = {total} vs DC {difficulty}, passed {passed}. Focus and daily use spent on success or failure; modifiers derived after expenditure. This grants no task action, movement, automatic lore or social outcome. Source: {source}")])
    }
    pub fn queue_fate_concentration(
        &self,
        d: &CharacterDraft,
        class: &str,
        source: &str,
        before_roll: bool,
    ) -> EngineResult<PlayResult> {
        let msg = "Declare one actual next Concentration check before rolling; clear existing Fate/Repose declarations first";
        let trimmed_source = MantleGate::require_source(source, before_roll, 4000, msg)?;
        reject_rule(
            d.encounter_ledger.fate_mantle_concentration().is_some()
                || d.encounter_ledger.repose_declaration().is_some(),
            msg,
        )?;
        available_checked(d, &d.class_play, class, None)?;
        let state = d.class_play.clone();
        let mut ledger = d.encounter_ledger.clone();
        let entry = pcgen_core::fate_granted::FateConcentrationDeclaration {
            class_id: class.into(),
            seconds: state.scene.encounter.seconds,
            source: trimmed_source.into(),
        };
        ledger.set_fate_mantle_concentration(Some(entry));
        crate::feature_resolution::finish_ledger(state, ledger, true, vec!["Fate declared for the next supported actual Concentration check at this scene time. No focus, action, die or daily use spent until that check executes.".into()])
    }
    pub fn clear_fate_concentration(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        let mut ledger = d.encounter_ledger.clone();
        reject_rule(
            ledger.take_fate_mantle_concentration().is_none(),
            "No unused Fate Concentration declaration",
        )?;
        crate::feature_resolution::finish_ledger(
            d.class_play.clone(),
            ledger,
            true,
            vec![
                "Unused Fate Concentration choice cleared; actual prior expenditures remain."
                    .into(),
            ],
        )
    }
    pub fn queue_fate_mantle_melee(
        &self,
        d: &CharacterDraft,
        target: &str,
        class: &str,
        source: &str,
        before_roll: bool,
    ) -> EngineResult<PlayResult> {
        let msg = "Declare one actual registered melee target and granting class before the roll; clear any unused Fate declaration first";
        let trimmed_source = MantleGate::require_source(source, before_roll, 4000, msg)?;
        reject_rule(
            target == "self"
                || !d.class_play.scene.actors.contains_key(target)
                || d.encounter_ledger.fate_mantle_melee().is_some(),
            msg,
        )?;
        available_checked(d, &d.class_play, class, None)?;
        let state = d.class_play.clone();
        let mut ledger = d.encounter_ledger.clone();
        let entry = pcgen_core::fate_granted::FateMeleeDeclaration {
            target: target.into(),
            class_id: class.into(),
            seconds: state.scene.encounter.seconds,
            source: trimmed_source.into(),
        };
        ledger.set_fate_mantle_melee(Some(entry));
        crate::feature_resolution::finish_ledger(state, ledger, true, vec!["Fate granted ability declared for the next matching actual melee attack roll at this scene time. No action, focus, daily use or die spent by declaration; a miss still consumes them when the attack executes.".into()])
    }
    pub fn clear_fate_mantle_melee(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        let mut ledger = d.encounter_ledger.clone();
        reject_rule(
            ledger.take_fate_mantle_melee().is_none(),
            "No unused Fate granted melee declaration",
        )?;
        crate::feature_resolution::finish_ledger(
            d.class_play.clone(),
            ledger,
            true,
            vec!["Unused Fate granted melee declaration cleared; previous daily expenditures remain.".into()],
        )
    }
    pub fn require_fate_mantle_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> EngineResult<()> {
        let bp = &before.class_play.psionics;
        let ap = &after.class_play.psionics;
        let has_wild_fate = before
            .class_play
            .scene
            .wild_empathy_outcomes
            .iter()
            .any(|o| o.fate_bonus > 0)
            || after
                .class_play
                .scene
                .wild_empathy_outcomes
                .iter()
                .any(|o| o.fate_bonus > 0);
        MantleGate::require_all(&[
            (
                !has_wild_fate
                    || before.class_play.scene.wild_empathy_outcomes
                        == after.class_play.scene.wild_empathy_outcomes,
                "Use actual Wild Empathy execution instead of rewriting outcomes containing spent Fate benefits",
            ),
            (
                bp.fate_mental_checks == ap.fate_mental_checks,
                "Use actual Fate mental-check operations instead of rewriting completed check results",
            ),
            (
                bp.fate_aura_days == ap.fate_aura_days && bp.fate_aura_uses == ap.fate_aura_uses,
                "Use sourced Fate calendar and actual aura check operations instead of rewriting shared day evidence or daily expenditures",
            ),
            (
                bp.fate_mantle_uses == ap.fate_mantle_uses,
                "Use actual Fate granted checks instead of rewriting daily expenditures or source evidence",
            ),
            (
                before.encounter_ledger.fate_mantle_melee()
                    == after.encounter_ledger.fate_mantle_melee(),
                "Use sourced Fate melee declaration/clear operations instead of editing its next-roll choice",
            ),
            (
                before.encounter_ledger.fate_mantle_concentration()
                    == after.encounter_ledger.fate_mantle_concentration(),
                "Use Fate Concentration declaration/clear operations instead of editing its next-check choice",
            ),
        ])
    }
}

pub(crate) fn consume_concentration(
    d: &CharacterDraft,
    state: &mut ClassPlay,
    ledger: &mut pcgen_core::encounter_ledger::EncounterLedger,
    event: &str,
    die: u32,
    facts: &mut Vec<String>,
) -> EngineResult<i32> {
    let Some(declaration) = ledger.fate_mantle_concentration() else {
        return Ok(0);
    };
    let now = state.scene.encounter.seconds;
    let repose_pending = ledger.repose_declaration().is_some();
    reject_rule(
        declaration.seconds != now || repose_pending,
        "Renew or clear stale/conflicting Fate Concentration declarations before the actual check",
    )?;
    ledger.set_fate_mantle_concentration(None);
    let bonus = consume(
        d,
        state,
        &declaration.class_id,
        event,
        die,
        &declaration.source,
    )?;
    facts.push(format!("Fate granted ability: +{bonus} to actual Concentration {event}; native focus and today's use spent before deriving modifiers. Source: {}", declaration.source));
    Ok(bonus)
}
