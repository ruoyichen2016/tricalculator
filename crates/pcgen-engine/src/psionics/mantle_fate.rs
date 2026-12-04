//! Complete Psionic p.12: the Fate psychic aura, separate from its granted power.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::class_play::{ClassPlay, TargetBody};
use pcgen_core::magic::{DivineMindAura, FateAuraDeclaration, FateAuraRoll, SaveKind};

#[derive(Debug, Clone, Copy)]
pub(crate) struct DivineMindFateCheck<'a> {
    pub(crate) recipient: &'a str,
    pub(crate) roll: FateAuraRoll,
    pub(crate) subject: &'a str,
    pub(crate) die: u32,
    pub(crate) event: &'a str,
    pub(crate) save: Option<SaveKind>,
}

fn source_text(source: &str) -> Result<(), String> {
    if source.trim().is_empty() || source.len() > 4000 {
        return Err("Supply the actual event or calendar source, up to 4000 characters".into());
    }
    Ok(())
}

fn current_day(state: &ClassPlay) -> Result<&str, String> {
    let day = state
        .psionics
        .fate_aura_days
        .last()
        .ok_or("Record the actual current campaign day before choosing the Fate aura bonus")?;
    if day.seconds > state.scene.encounter.seconds {
        return Err("The Fate campaign-day record lies after the current native timeline".into());
    }
    Ok(&day.id)
}

fn require_available(d: &CharacterDraft, recipient: &str) -> Result<i32, String> {
    let day = current_day(&d.class_play)?;
    if d.class_play
        .psionics
        .fate_aura_uses
        .iter()
        .any(|used| used.recipient == recipient && used.day == day)
    {
        return Err("This creature already chose the Fate aura bonus on the current campaign day; reactivation or rest cannot renew it".into());
    }
    let actor = d
        .class_play
        .scene
        .actors
        .get(recipient)
        .ok_or("Register the actual Fate aura recipient")?;
    if actor.dead || actor.unconscious || actor.body == TargetBody::Object {
        return Err("A living or otherwise conscious creature must choose the Fate aura bonus; objects cannot receive it".into());
    }
    let bonus = crate::divine_mind::basic_aura_bonus(d, recipient, DivineMindAura::Fate);
    if bonus == 0 {
        return Err("The recipient must currently be self or an eligible ally within the acquired, active, unsuppressed Fate aura".into());
    }
    Ok(bonus)
}

fn save_key(save: SaveKind) -> Result<&'static str, String> {
    match save {
        SaveKind::Fortitude => Ok("SAVE.Fortitude"),
        SaveKind::Reflex => Ok("SAVE.Reflex"),
        SaveKind::Will => Ok("SAVE.Will"),
        SaveKind::None => Err("The bound effect has no saving throw".into()),
    }
}

fn reroll_conflict(d: &CharacterDraft, recipient: &str, roll: FateAuraRoll, subject: &str) -> bool {
    if recipient != "self" {
        return false;
    }
    match roll {
        FateAuraRoll::MeleeAttack | FateAuraRoll::MeleeConfirmation => d
            .class_play
            .combat
            .tactics
            .next_lucky_attack
            .as_ref()
            .is_some_and(|queued| {
                queued.target == subject
                    && queued.seconds == d.class_play.scene.encounter.seconds
                    && match roll {
                        FateAuraRoll::MeleeAttack => {
                            queued.phase == pcgen_core::tactics::LuckyAttackPhase::Attack
                        }
                        _ => queued.phase == pcgen_core::tactics::LuckyAttackPhase::Confirmation,
                    }
            }),
        FateAuraRoll::SpellSave => {
            d.class_play
                .combat
                .tactics
                .next_lucky_save
                .as_ref()
                .is_some_and(|queued| {
                    queued.source == subject
                        && queued.seconds == d.class_play.scene.encounter.seconds
                })
                || d.class_play
                    .arcane
                    .guardian_spirit_save
                    .as_ref()
                    .is_some_and(|queued| {
                        queued.casting == subject
                            && queued.seconds == d.class_play.scene.encounter.seconds
                            && queued.kind == pcgen_core::magic::GuardianSpiritSaveKind::Spell
                    })
        }
        FateAuraRoll::Initiative => d
            .class_play
            .arcane
            .watchful_spirit_initiative
            .contains_key(subject),
        FateAuraRoll::PsionicFocus
        | FateAuraRoll::BardicKnowledge
        | FateAuraRoll::PerformanceConcentration => false,
    }
}

fn insight_value(snapshot: &crate::CharacterSnapshot, key: &str) -> i32 {
    snapshot
        .insight_bonuses
        .iter()
        .filter(|(name, _)| name.eq_ignore_ascii_case(key))
        .map(|(_, value)| *value)
        .max()
        .unwrap_or(0)
        .max(0)
}

impl Engine {
    /// Calendar evidence changes the shared campaign day, never a single
    /// recipient's resource. Old day IDs and expenditures remain immutable.
    pub fn record_fate_campaign_day(
        &self,
        d: &CharacterDraft,
        day_id: &str,
        source: &str,
        actual_new_day: bool,
    ) -> Result<PlayResult, String> {
        source_text(source)?;
        let day_id = day_id.trim();
        if !actual_new_day || day_id.is_empty() || day_id.len() > 200 {
            return Err("Identify the actual campaign calendar day and its boundary evidence; resting or switching an aura is not a new day".into());
        }
        if d.class_play
            .psionics
            .fate_aura_days
            .iter()
            .any(|day| day.id == day_id)
        {
            return Err(
                "That campaign-day ID is already recorded and cannot be reused to renew Fate"
                    .into(),
            );
        }
        if d.class_play
            .psionics
            .fate_aura_days
            .last()
            .is_some_and(|day| d.class_play.scene.encounter.seconds <= day.seconds)
        {
            return Err("Advance the native timeline to the actual later calendar boundary before recording another campaign day".into());
        }
        let mut state = d.class_play.clone();
        state
            .psionics
            .fate_aura_days
            .push(pcgen_core::magic::FateAuraDay {
                id: day_id.into(),
                seconds: state.scene.encounter.seconds,
                source: source.trim().into(),
            });
        state.psionics.fate_aura_pending.clear();
        state.psionics.fate_mantle_melee = None;
        state.psionics.fate_mantle_concentration = None;
        crate::feature_resolution::finish(state,true,vec![format!("Fate campaign day {day_id} recorded from calendar evidence. All prior recipient expenditures remain; unconsumed declarations from the old day ended. This does not refresh class resources or spells. Source: {source}")])
    }

    pub fn queue_divine_mind_fate(
        &self,
        d: &CharacterDraft,
        recipient: &str,
        roll: FateAuraRoll,
        subject: &str,
        included_insight: Option<u32>,
        source: &str,
    ) -> Result<PlayResult, String> {
        source_text(source)?;
        let bonus = require_available(d, recipient)?;
        if subject.trim().is_empty()
            || subject.len() > 200
            || d.class_play
                .psionics
                .fate_aura_pending
                .contains_key(recipient)
        {
            return Err("Supply the next native event's subject and cancel any previous Fate declaration for this recipient first".into());
        }
        if reroll_conflict(d, recipient, roll, subject) {
            return Err("Fate on a selected d20 combined with a queued reroll needs explicit die-selection support; resolve these independently".into());
        }
        let mut declaration = FateAuraDeclaration {
            recipient: recipient.into(),
            roll,
            subject: subject.into(),
            day: current_day(&d.class_play)?.into(),
            seconds: d.class_play.scene.encounter.seconds,
            included_insight,
            save: None,
            defense: None,
            casting_round: None,
            contact_sequence: None,
            source: source.trim().into(),
        };
        match roll {
            FateAuraRoll::Initiative => {
                if recipient != "self"
                    || included_insight.is_some()
                    || d.class_play
                        .scene
                        .native_initiative_checks
                        .contains_key(subject)
                    || d.class_play
                        .arcane
                        .watchful_spirit_initiative
                        .contains_key(subject)
                {
                    return Err("Declare Fate before a new native self initiative event; insight is derived and an existing roll cannot receive it retroactively".into());
                }
            }
            FateAuraRoll::PerformanceConcentration => {
                if recipient != "self"
                    || subject != "Performance Concentration"
                    || included_insight.is_some()
                    || !crate::bard::concentrating(&d.class_play)
                {
                    return Err("Fate on performance Concentration requires self, a currently concentrating performance and the subject Performance Concentration; insight is derived".into());
                }
            }
            FateAuraRoll::BardicKnowledge => {
                if recipient != "self"
                    || d.level_in_class("Bard") == 0
                    || included_insight.is_none_or(|bonus| bonus > 1000)
                {
                    return Err("Fate on Bardic Knowledge requires self with Bard levels and the sourced other insight bonus, including zero; Obscure Lore is derived separately".into());
                }
                if d.class_play
                    .bard
                    .bardic_knowledge_events
                    .contains_key(subject)
                {
                    return Err("This actual Bardic Knowledge check already resolved; Fate cannot be added retroactively".into());
                }
            }
            FateAuraRoll::MeleeAttack | FateAuraRoll::MeleeConfirmation => {
                if recipient != "self"
                    || included_insight.is_some()
                    || !d.class_play.scene.actors.contains_key(subject)
                {
                    return Err("Native Fate melee rolls use self, a registered target and derived insight; do not supply an entered insight component".into());
                }
            }
            FateAuraRoll::PsionicFocus => {
                if recipient != "self" || subject != "Concentration" || included_insight.is_some() {
                    return Err(
                        "Fate on native focus uses self and Concentration with derived insight"
                            .into(),
                    );
                }
                if d.class_play.psionics.psionic_focus.is_some()
                    || d.class_play
                        .psionics
                        .psionic_reserve
                        .as_ref()
                        .is_none_or(|reserve| reserve.available == 0)
                {
                    return Err("Declare the native focus check only while unfocused with a nonempty psionic reserve".into());
                }
            }
            FateAuraRoll::SpellSave => {
                let included=included_insight.filter(|value|*value<=500).ok_or("Record the positive competing insight already included in the current entered save total, including zero")?;
                let cast = d
                    .class_play
                    .scene
                    .cast_effects
                    .get(subject)
                    .filter(|cast| !cast.ended && cast.round < cast.rounds)
                    .ok_or("Bind Fate to an active native casting")?;
                let save = cast
                    .defense
                    .as_ref()
                    .ok_or("The casting has no structured save")?
                    .save;
                save_key(save)?;
                let key = if cast.requires_touch {
                    format!("touch-{}:{recipient}", cast.contact_sequence)
                } else {
                    format!("{}:{recipient}", cast.round)
                };
                if cast.resolved.contains_key(&key) {
                    return Err("This native spell-save event has already resolved".into());
                }
                declaration.save = Some(save);
                declaration.casting_round = Some(cast.round);
                declaration.contact_sequence = Some(cast.contact_sequence);
                declaration.defense = Some(
                    d.class_play
                        .scene
                        .defenses
                        .get(recipient)
                        .cloned()
                        .ok_or("Record the actual recipient save totals first")?,
                );
                if recipient == "self" {
                    let snapshot = self.evaluate(d);
                    if !snapshot.is_available() {
                        return Err(snapshot.diagnostics.join("; "));
                    }
                    if included < i32::max(insight_value(&snapshot, save_key(save)?), 0) as u32 {
                        return Err("The entered self-save insight component is below its currently derived native insight; reconcile the save baseline first".into());
                    }
                }
            }
        }
        let mut state = d.class_play.clone();
        state
            .psionics
            .fate_aura_pending
            .insert(recipient.into(), declaration);
        crate::feature_resolution::finish(state,true,vec![format!("{recipient} chose Fate for the next native {roll:?} involving {subject} at this scene time: +{bonus} insight before same-type competition. No d20, action or daily use is spent by this declaration; an actual matching roll consumes it on either success or failure. Source: {source}")])
    }

    pub fn cancel_divine_mind_fate(
        &self,
        d: &CharacterDraft,
        recipient: &str,
        source: &str,
    ) -> Result<PlayResult, String> {
        source_text(source)?;
        let mut state = d.class_play.clone();
        if state.psionics.fate_aura_pending.remove(recipient).is_none() {
            return Err("No unconsumed Fate declaration exists for this recipient".into());
        }
        crate::feature_resolution::finish(state,true,vec![format!("Cancelled {recipient}'s unconsumed Fate declaration. Previous daily expenditures remain. Source: {source}")])
    }

    /// Call only inside the committed native roll transition. Preview methods
    /// never consume Fate, and failed transitions discard the cloned ledger.
    pub(crate) fn consume_divine_mind_fate(
        &self,
        d: &CharacterDraft,
        state: &mut ClassPlay,
        check: DivineMindFateCheck<'_>,
        facts: &mut Vec<String>,
    ) -> Result<i32, String> {
        let DivineMindFateCheck {
            recipient,
            roll,
            subject,
            die,
            event,
            save,
        } = check;
        let Some(declaration) = state
            .psionics
            .fate_aura_pending
            .get(recipient)
            .filter(|queued| queued.roll == roll && queued.subject == subject)
            .cloned()
        else {
            return Ok(0);
        };
        if !(1..=20).contains(&die) || event.trim().is_empty() {
            return Err("Fate requires an actual identified d20 event".into());
        }
        if declaration.seconds != state.scene.encounter.seconds
            || declaration.day != current_day(state)?
        {
            return Err("The Fate declaration is stale after scene-time or campaign-day changes; cancel it and declare the actual next roll".into());
        }
        let mut context = d.clone();
        context.class_play = state.clone();
        let bonus = require_available(&context, recipient)?;
        if reroll_conflict(d, recipient, roll, subject) {
            return Err("Fate plus this queued reroll has no supported selected-die transition; no resources were consumed".into());
        }
        let included = match roll {
            FateAuraRoll::Initiative => {
                let snapshot = self.evaluate(&context);
                if !snapshot.is_available() {
                    return Err(snapshot.diagnostics.join("; "));
                }
                insight_value(&snapshot, "INITIATIVE")
            }
            FateAuraRoll::BardicKnowledge => {
                if recipient != "self" || d.level_in_class("Bard") == 0 {
                    return Err("The Bardic Knowledge recipient is no longer eligible".into());
                }
                let other = declaration
                    .included_insight
                    .filter(|bonus| *bonus <= 1000)
                    .ok_or("Bardic Knowledge insight source is missing")?
                    as i32;
                other.max(if self.selected_class_pair_feat(&context, "Obscure Lore") {
                    4
                } else {
                    0
                })
            }
            FateAuraRoll::MeleeAttack | FateAuraRoll::MeleeConfirmation => {
                let snapshot = self.evaluate(&context);
                if !snapshot.is_available() {
                    return Err(snapshot.diagnostics.join("; "));
                }
                [
                    "ALL",
                    "COMBAT.TOHIT",
                    "COMBAT.TOHIT.MELEE",
                    "TOHIT",
                    "TOHIT.MELEE",
                ]
                .iter()
                .try_fold(0i32, |sum, key| {
                    sum.checked_add(insight_value(&snapshot, key))
                        .ok_or_else(|| "Melee insight component overflow".to_string())
                })?
            }
            FateAuraRoll::PsionicFocus | FateAuraRoll::PerformanceConcentration => {
                let snapshot = self.evaluate(&context);
                if !snapshot.is_available() {
                    return Err(snapshot.diagnostics.join("; "));
                }
                insight_value(&snapshot, "SKILL.Concentration")
            }
            FateAuraRoll::SpellSave => {
                if save != declaration.save
                    || declaration.defense.as_ref() != state.scene.defenses.get(recipient)
                {
                    return Err("The save kind or entered defenses changed after Fate was declared; reconcile and redeclare it".into());
                }
                let cast = state
                    .scene
                    .cast_effects
                    .get(subject)
                    .ok_or("The bound Fate casting disappeared")?;
                if cast.ended
                    || Some(cast.round) != declaration.casting_round
                    || Some(cast.contact_sequence) != declaration.contact_sequence
                {
                    return Err("The bound Fate casting advanced or ended; this declaration cannot transfer to another save".into());
                }
                let included = declaration
                    .included_insight
                    .ok_or("Fate save insight provenance is missing")?
                    as i32;
                if recipient == "self" {
                    let snapshot = self.evaluate(&context);
                    if !snapshot.is_available() {
                        return Err(snapshot.diagnostics.join("; "));
                    }
                    if included
                        < insight_value(
                            &snapshot,
                            save_key(save.ok_or("Fate saving throw kind missing")?)?,
                        )
                    {
                        return Err("Native save insight changed after declaration; reconcile the entered baseline".into());
                    }
                }
                included
            }
        };
        let applied = (bonus - included).max(0);
        state.psionics.fate_aura_pending.remove(recipient);
        state
            .psionics
            .fate_aura_uses
            .push(pcgen_core::magic::FateAuraUse {
                recipient: recipient.into(),
                roll,
                subject: subject.into(),
                day: declaration.day,
                seconds: state.scene.encounter.seconds,
                die,
                bonus,
                included_insight: included,
                applied,
                event: event.into(),
                source: declaration.source.clone(),
            });
        facts.push(format!("Fate aura: {recipient} uses the day's single benefit on {roll:?} d20 {die}; +{bonus} insight competes with existing +{included}, adding {applied}. The use is consumed even on a failed roll or when a stronger insight source makes the increase zero. Other recipients remain eligible. Source: {}",declaration.source));
        Ok(applied)
    }
}
