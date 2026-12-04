//! CPsi p.68: class-level bonus, actual focus expenditure, one use per day.
use crate::{CharacterDraft, Engine};
use pcgen_core::{class_play::ClassPlay, fate_granted::FateMantleUse};
fn available(
    d: &CharacterDraft,
    state: &ClassPlay,
    class: &str,
    event: Option<&str>,
) -> Result<(String, &'static str, u32, String), String> {
    let mut context = d.clone();
    context.class_play = state.clone();
    crate::spellthief::require_supernatural_use(&context, "self")?;
    if !crate::psionic_focus::focused(state) {
        return Err("Fate granted ability requires actual remaining psionic focus".into());
    }
    let day = state
        .psionics
        .fate_aura_days
        .last()
        .filter(|day| day.seconds <= state.scene.encounter.seconds)
        .ok_or("Record the actual current campaign day before spending daily Fate")?
        .id
        .clone();
    if state
        .psionics
        .fate_mantle_uses
        .iter()
        .any(|used| used.day == day || event.is_some_and(|event| used.event == event))
    {
        return Err("Fate granted ability was already spent on this campaign day or actual event; resting and changing source classes cannot renew it".into());
    }
    let (class_id, level, mantle_source) = if class.eq_ignore_ascii_case("Ardent") {
        let record = crate::ardent::granted_mantle(&context, "Fate")
            .ok_or("Acquire an available Ardent Fate mantle")?;
        ("Ardent", d.level_in_class("Ardent"), record.source.clone())
    } else if class.eq_ignore_ascii_case("Divine Mind") {
        let record = crate::divine_mind::granted_mantle(&context, "Fate")
            .ok_or("Acquire an available Divine Mind Fate mantle")?;
        (
            "Divine Mind",
            d.level_in_class("Divine Mind"),
            record.source.clone(),
        )
    } else {
        return Err("Select the actual class granting this Fate mantle; levels are not summed or selected by maximum".into());
    };
    Ok((day, class_id, level, mantle_source))
}
pub(crate) fn consume(
    d: &CharacterDraft,
    state: &mut ClassPlay,
    class: &str,
    event: &str,
    die: u32,
    source: &str,
) -> Result<i32, String> {
    if !(1..=20).contains(&die)
        || event.trim().is_empty()
        || source.trim().is_empty()
        || source.len() > 4000
    {
        return Err("Fate requires an actual identified d20 and bounded source evidence".into());
    }
    let (day, class_id, level, mantle_source) = available(d, state, class, Some(event))?;
    let bonus = i32::try_from(level).map_err(|_| "Fate class-level bonus overflow")?;
    state.psionics.psionic_focus = None;
    state.psionics.fate_mantle_uses.push(FateMantleUse {
        day,
        seconds: state.scene.encounter.seconds,
        event: event.into(),
        die,
        class_id: class_id.into(),
        class_level: level,
        mantle_source,
        source: source.trim().into(),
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
    ) -> Result<crate::class_play::PlayResult, String> {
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
        if !actual_pre_roll_choice
            || event.trim().is_empty()
            || event.len() > 200
            || difficulty > 10000
            || source.trim().is_empty()
            || source.len() > 4000
            || d.class_play
                .psionics
                .fate_mental_checks
                .iter()
                .any(|check| check.event == event)
        {
            return Err("Identify one actual mental check, its prior Fate choice, resolved task/action circumstances and bounded difficulty/source".into());
        }
        crate::monk_actions::require_action_available(d)?;
        let (name, key) = match (skill, ability) {
            (Some(skill), None) => {
                let definition = self
                    .pack()
                    .skills
                    .values()
                    .find(|entry| {
                        entry.name.eq_ignore_ascii_case(skill)
                            || entry.id.eq_ignore_ascii_case(skill)
                    })
                    .ok_or("Unknown native skill")?;
                if definition
                    .type_tags
                    .iter()
                    .any(|tag| tag.eq_ignore_ascii_case("Knowledge"))
                    || definition
                        .name
                        .to_ascii_lowercase()
                        .starts_with("knowledge (")
                {
                    return Err("Use the actual Knowledge-question operation to retain training and no-retry rules".into());
                }
                (
                    definition.name.clone(),
                    definition
                        .key_stat
                        .clone()
                        .ok_or("Skill has no native governing ability")?,
                )
            }
            (None, Some(ability)) => (ability.to_ascii_uppercase(), ability.to_ascii_uppercase()),
            _ => return Err("Choose exactly one mental skill or ability check".into()),
        };
        if !["INT", "WIS", "CHA"].contains(&key.as_str()) {
            return Err("This entrypoint resolves Intelligence-, Wisdom- or Charisma-based checks; physical checks, attacks and saves use their own consumers".into());
        }
        let mut state = d.class_play.clone();
        let bonus = consume(d, &mut state, class, event, die, source)?;
        let mut context = d.clone();
        context.class_play = state.clone();
        let base = if skill.is_some() {
            self.skill_check_total(&context, &name, Some(die), true)?
        } else {
            let snapshot = self.evaluate(&context);
            if !snapshot.is_available() {
                return Err(snapshot.diagnostics.join("; "));
            }
            let score = *snapshot
                .stats
                .get(&key)
                .ok_or("Native mental ability unavailable")?;
            if score <= 0 {
                return Err("A missing or zero mental ability cannot make this check".into());
            }
            i64::from(die) + i64::from((score - 10).div_euclid(2))
                - i64::from(crate::combat::ability_check_condition_penalty(
                    &state, "self",
                ))
                - i64::from(crate::necromancy::negative_levels(&state, "self"))
        };
        let total = base
            .checked_add(i64::from(bonus))
            .ok_or("Fate mental check total overflow")?;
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
                source: source.trim().into(),
            });
        crate::feature_resolution::finish(state,passed,vec![format!("Actual {name} check {event}: native baseline {base} + Fate granting-class bonus {bonus} = {total} vs DC {difficulty}, passed {passed}. Focus and daily use spent on success or failure; modifiers derived after expenditure. This grants no task action, movement, automatic lore or social outcome. Source: {source}")])
    }
    pub fn queue_fate_concentration(
        &self,
        d: &CharacterDraft,
        class: &str,
        source: &str,
        before_roll: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        if !before_roll
            || source.trim().is_empty()
            || source.len() > 4000
            || d.class_play.psionics.fate_mantle_concentration.is_some()
            || d.class_play.psionics.repose_declaration.is_some()
        {
            return Err("Declare one actual next Concentration check before rolling; clear existing Fate/Repose declarations first".into());
        }
        available(d, &d.class_play, class, None)?;
        let mut state = d.class_play.clone();
        state.psionics.fate_mantle_concentration =
            Some(pcgen_core::fate_granted::FateConcentrationDeclaration {
                class_id: class.into(),
                seconds: state.scene.encounter.seconds,
                source: source.trim().into(),
            });
        crate::feature_resolution::finish(state,true,vec!["Fate declared for the next supported actual Concentration check at this scene time. No focus, action, die or daily use spent until that check executes.".into()])
    }
    pub fn clear_fate_concentration(
        &self,
        d: &CharacterDraft,
    ) -> Result<crate::class_play::PlayResult, String> {
        let mut state = d.class_play.clone();
        if state.psionics.fate_mantle_concentration.take().is_none() {
            return Err("No unused Fate Concentration declaration".into());
        }
        crate::feature_resolution::finish(
            state,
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
    ) -> Result<crate::class_play::PlayResult, String> {
        if !before_roll
            || source.trim().is_empty()
            || source.len() > 4000
            || target == "self"
            || !d.class_play.scene.actors.contains_key(target)
            || d.class_play.psionics.fate_mantle_melee.is_some()
        {
            return Err("Declare one actual registered melee target and granting class before the roll; clear any unused Fate declaration first".into());
        }
        // Pure availability lookup: no provisional die or resource expenditure.
        available(d, &d.class_play, class, None)?;
        let mut state = d.class_play.clone();
        state.psionics.fate_mantle_melee = Some(pcgen_core::fate_granted::FateMeleeDeclaration {
            target: target.into(),
            class_id: class.into(),
            seconds: state.scene.encounter.seconds,
            source: source.trim().into(),
        });
        crate::feature_resolution::finish(state,true,vec!["Fate granted ability declared for the next matching actual melee attack roll at this scene time. No action, focus, daily use or die spent by declaration; a miss still consumes them when the attack executes.".into()])
    }
    pub fn clear_fate_mantle_melee(
        &self,
        d: &CharacterDraft,
    ) -> Result<crate::class_play::PlayResult, String> {
        let mut state = d.class_play.clone();
        if state.psionics.fate_mantle_melee.take().is_none() {
            return Err("No unused Fate granted melee declaration".into());
        }
        crate::feature_resolution::finish(state,true,vec!["Unused Fate granted melee declaration cleared; previous daily expenditures remain.".into()])
    }
    pub fn require_fate_mantle_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> Result<(), String> {
        if (before
            .class_play
            .scene
            .wild_empathy_outcomes
            .iter()
            .any(|outcome| outcome.fate_bonus > 0)
            || after
                .class_play
                .scene
                .wild_empathy_outcomes
                .iter()
                .any(|outcome| outcome.fate_bonus > 0))
            && before.class_play.scene.wild_empathy_outcomes
                != after.class_play.scene.wild_empathy_outcomes
        {
            return Err("Use actual Wild Empathy execution instead of rewriting outcomes containing spent Fate benefits".into());
        }
        if before.class_play.psionics.fate_mental_checks
            != after.class_play.psionics.fate_mental_checks
        {
            return Err("Use actual Fate mental-check operations instead of rewriting completed check results".into());
        }
        if before.class_play.psionics.fate_aura_days != after.class_play.psionics.fate_aura_days
            || before.class_play.psionics.fate_aura_uses != after.class_play.psionics.fate_aura_uses
        {
            return Err("Use sourced Fate calendar and actual aura check operations instead of rewriting shared day evidence or daily expenditures".into());
        }
        if before.class_play.psionics.fate_mantle_uses != after.class_play.psionics.fate_mantle_uses
        {
            return Err("Use actual Fate granted checks instead of rewriting daily expenditures or source evidence".into());
        }
        if before.class_play.psionics.fate_mantle_melee
            != after.class_play.psionics.fate_mantle_melee
        {
            return Err("Use sourced Fate melee declaration/clear operations instead of editing its next-roll choice".into());
        }
        if before.class_play.psionics.fate_mantle_concentration
            != after.class_play.psionics.fate_mantle_concentration
        {
            return Err("Use Fate Concentration declaration/clear operations instead of editing its next-check choice".into());
        }
        Ok(())
    }
}
pub(crate) fn consume_concentration(
    d: &CharacterDraft,
    state: &mut ClassPlay,
    event: &str,
    die: u32,
    facts: &mut Vec<String>,
) -> Result<i32, String> {
    let Some(declaration) = state.psionics.fate_mantle_concentration.clone() else {
        return Ok(0);
    };
    if declaration.seconds != state.scene.encounter.seconds
        || state.psionics.repose_declaration.is_some()
    {
        return Err("Renew or clear stale/conflicting Fate Concentration declarations before the actual check".into());
    }
    let bonus = consume(
        d,
        state,
        &declaration.class_id,
        event,
        die,
        &declaration.source,
    )?;
    state.psionics.fate_mantle_concentration = None;
    facts.push(format!("Fate granted ability: +{bonus} to actual Concentration {event}; native focus and today's use spent before deriving modifiers. Source: {}",declaration.source));
    Ok(bonus)
}
