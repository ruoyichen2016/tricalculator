//! Complete Psionic p.12: the Fate psychic aura, separate from its granted power.
use crate::divine_mind::aura_engine::{
    reject_input, reject_missing, reject_rule, reject_unimpl, AuraContext, AuraEligibilitySpec,
    MantleAuraEngine, MantleGate, OptionExt, QueuedTriggerLedger,
};
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::class_play::ClassPlay;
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

const FATE_RECIPIENT_SPEC: AuraEligibilitySpec = AuraEligibilitySpec {
    allow_self: true,
    require_allied: false,
    require_conscious: true,
    reject_dead: true,
    reject_object: true,
    require_same_plane: false,
    max_distance_feet: None,
    require_line_of_effect: false,
    forbidden_conditions: &[],
};

fn source_text(source: &str) -> EngineResult<&str> {
    MantleGate::require_source(
        source,
        true,
        4000,
        "Supply the actual event or calendar source, up to 4000 characters",
    )
}

fn current_day(state: &ClassPlay) -> EngineResult<&str> {
    AuraContext::current_campaign_day(
        state,
        "Record the actual current campaign day before choosing the Fate aura bonus",
        "The Fate campaign-day record lies after the current native timeline",
    )
}

fn require_available(d: &CharacterDraft, recipient: &str) -> EngineResult<i32> {
    let day = current_day(&d.class_play)?;
    reject_rule(
        d.class_play
            .psionics
            .fate_aura_uses
            .iter()
            .any(|used| used.recipient == recipient && used.day == day),
        "This creature already chose the Fate aura bonus on the current campaign day; reactivation or rest cannot renew it",
    )?;
    let ctx = MantleAuraEngine::aura_context(d);
    ctx.require_actor_eligible(
        recipient,
        &FATE_RECIPIENT_SPEC,
        "Register the actual Fate aura recipient",
        "A living or otherwise conscious creature must choose the Fate aura bonus; objects cannot receive it",
    )?;
    ctx.require_active_aura(
        recipient,
        DivineMindAura::Fate,
        "The recipient must currently be self or an eligible ally within the acquired, active, unsuppressed Fate aura",
    )
}

fn save_key(save: SaveKind) -> EngineResult<&'static str> {
    match save {
        SaveKind::Fortitude => Ok("SAVE.Fortitude"),
        SaveKind::Reflex => Ok("SAVE.Reflex"),
        SaveKind::Will => Ok("SAVE.Will"),
        SaveKind::None => Err(EngineError::rule_failure(
            "The bound effect has no saving throw",
        )),
    }
}

fn reroll_conflict(d: &CharacterDraft, recipient: &str, roll: FateAuraRoll, subject: &str) -> bool {
    if recipient != "self" {
        return false;
    }
    let now = d.class_play.scene.encounter.seconds;
    match roll {
        FateAuraRoll::MeleeAttack | FateAuraRoll::MeleeConfirmation => d
            .class_play
            .combat
            .tactics
            .next_lucky_attack
            .as_ref()
            .is_some_and(|q| {
                q.target == subject
                    && q.seconds == now
                    && match roll {
                        FateAuraRoll::MeleeAttack => {
                            q.phase == pcgen_core::tactics::LuckyAttackPhase::Attack
                        }
                        _ => q.phase == pcgen_core::tactics::LuckyAttackPhase::Confirmation,
                    }
            }),
        FateAuraRoll::SpellSave => {
            d.class_play
                .combat
                .tactics
                .next_lucky_save
                .as_ref()
                .is_some_and(|q| q.source == subject && q.seconds == now)
                || d.class_play
                    .arcane
                    .guardian_spirit_save
                    .as_ref()
                    .is_some_and(|q| {
                        q.casting == subject
                            && q.seconds == now
                            && q.kind == pcgen_core::magic::GuardianSpiritSaveKind::Spell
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
    pub fn record_fate_campaign_day_checked(
        &self,
        d: &CharacterDraft,
        day_id: &str,
        source: &str,
        actual_new_day: bool,
    ) -> EngineResult<PlayResult> {
        let trimmed_source = source_text(source)?;
        let day_id = day_id.trim();
        reject_missing(
            !actual_new_day || day_id.is_empty() || day_id.len() > 200,
            "Identify the actual campaign calendar day and its boundary evidence; resting or switching an aura is not a new day",
        )?;
        reject_input(
            d.class_play
                .psionics
                .fate_aura_days
                .iter()
                .any(|day| day.id == day_id),
            "That campaign-day ID is already recorded and cannot be reused to renew Fate",
        )?;
        reject_rule(
            d.class_play
                .psionics
                .fate_aura_days
                .last()
                .is_some_and(|day| d.class_play.scene.encounter.seconds <= day.seconds),
            "Advance the native timeline to the actual later calendar boundary before recording another campaign day",
        )?;
        let mut state = d.class_play.clone();
        state
            .psionics
            .fate_aura_days
            .push(pcgen_core::magic::FateAuraDay {
                id: day_id.into(),
                seconds: state.scene.encounter.seconds,
                source: trimmed_source.into(),
            });
        state.psionics.fate_aura_pending.clear();
        state.psionics.fate_mantle_melee = None;
        state.psionics.fate_mantle_concentration = None;
        MantleAuraEngine::finish(state, true, vec![format!("Fate campaign day {day_id} recorded from calendar evidence. All prior recipient expenditures remain; unconsumed declarations from the old day ended. This does not refresh class resources or spells. Source: {source}")])
    }
    pub fn record_fate_campaign_day(
        &self,
        d: &CharacterDraft,
        day_id: &str,
        source: &str,
        actual_new_day: bool,
    ) -> Result<PlayResult, String> {
        self.record_fate_campaign_day_checked(d, day_id, source, actual_new_day)
            .map_err(Into::into)
    }

    pub fn queue_divine_mind_fate_checked(
        &self,
        d: &CharacterDraft,
        recipient: &str,
        roll: FateAuraRoll,
        subject: &str,
        included_insight: Option<u32>,
        source: &str,
    ) -> EngineResult<PlayResult> {
        let trimmed_source = source_text(source)?;
        let bonus = require_available(d, recipient)?;
        let pending_msg = "Supply the next native event's subject and cancel any previous Fate declaration for this recipient first";
        MantleGate::require_bounded_text(subject, 200, pending_msg)?;
        reject_rule(
            d.class_play
                .psionics
                .fate_aura_pending
                .contains_key(recipient),
            pending_msg,
        )?;
        reject_unimpl(
            reroll_conflict(d, recipient, roll, subject),
            "Fate on a selected d20 combined with a queued reroll needs explicit die-selection support; resolve these independently",
        )?;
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
            source: trimmed_source.into(),
        };
        match roll {
            FateAuraRoll::Initiative => reject_rule(
                recipient != "self"
                    || included_insight.is_some()
                    || d.class_play.scene.native_initiative_checks.contains_key(subject)
                    || d.class_play.arcane.watchful_spirit_initiative.contains_key(subject),
                "Declare Fate before a new native self initiative event; insight is derived and an existing roll cannot receive it retroactively",
            )?,
            FateAuraRoll::PerformanceConcentration => reject_rule(
                recipient != "self"
                    || subject != "Performance Concentration"
                    || included_insight.is_some()
                    || !crate::bard::concentrating(&d.class_play),
                "Fate on performance Concentration requires self, a currently concentrating performance and the subject Performance Concentration; insight is derived",
            )?,
            FateAuraRoll::BardicKnowledge => {
                reject_rule(
                    recipient != "self"
                        || d.level_in_class("Bard") == 0
                        || included_insight.is_none_or(|b| b > 1000),
                    "Fate on Bardic Knowledge requires self with Bard levels and the sourced other insight bonus, including zero; Obscure Lore is derived separately",
                )?;
                reject_rule(
                    d.class_play.bard.bardic_knowledge_events.contains_key(subject),
                    "This actual Bardic Knowledge check already resolved; Fate cannot be added retroactively",
                )?;
            }
            FateAuraRoll::MeleeAttack | FateAuraRoll::MeleeConfirmation => reject_rule(
                recipient != "self"
                    || included_insight.is_some()
                    || !d.class_play.scene.actors.contains_key(subject),
                "Native Fate melee rolls use self, a registered target and derived insight; do not supply an entered insight component",
            )?,
            FateAuraRoll::PsionicFocus => {
                reject_rule(
                    recipient != "self" || subject != "Concentration" || included_insight.is_some(),
                    "Fate on native focus uses self and Concentration with derived insight",
                )?;
                reject_rule(
                    d.class_play.psionics.psionic_focus.is_some()
                        || d.class_play
                            .psionics
                            .psionic_reserve
                            .as_ref()
                            .is_none_or(|r| r.available == 0),
                    "Declare the native focus check only while unfocused with a nonempty psionic reserve",
                )?;
            }
            FateAuraRoll::SpellSave => {
                let included = included_insight.filter(|v| *v <= 500).or_missing(
                    "Record the positive competing insight already included in the current entered save total, including zero",
                )?;
                let cast = d
                    .class_play
                    .scene
                    .cast_effects
                    .get(subject)
                    .filter(|c| !c.ended && c.round < c.rounds)
                    .or_missing("Bind Fate to an active native casting")?;
                let save = cast.defense.as_ref().or_rule("The casting has no structured save")?.save;
                save_key(save)?;
                let key = if cast.requires_touch {
                    format!("touch-{}:{recipient}", cast.contact_sequence)
                } else {
                    format!("{}:{recipient}", cast.round)
                };
                reject_rule(
                    cast.resolved.contains_key(&key),
                    "This native spell-save event has already resolved",
                )?;
                declaration.save = Some(save);
                declaration.casting_round = Some(cast.round);
                declaration.contact_sequence = Some(cast.contact_sequence);
                declaration.defense = Some(
                    d.class_play
                        .scene
                        .defenses
                        .get(recipient)
                        .cloned()
                        .or_missing("Record the actual recipient save totals first")?,
                );
                if recipient == "self" {
                    let snapshot = MantleGate::evaluate_available(self, d, None)?;
                    reject_rule(
                        included < i32::max(insight_value(&snapshot, save_key(save)?), 0) as u32,
                        "The entered self-save insight component is below its currently derived native insight; reconcile the save baseline first",
                    )?;
                }
            }
        }
        let mut state = d.class_play.clone();
        QueuedTriggerLedger::queue_keyed(
            &mut state.psionics.fate_aura_pending,
            recipient,
            declaration,
            pending_msg,
        )?;
        MantleAuraEngine::finish(state, true, vec![format!("{recipient} chose Fate for the next native {roll:?} involving {subject} at this scene time: +{bonus} insight before same-type competition. No d20, action or daily use is spent by this declaration; an actual matching roll consumes it on either success or failure. Source: {source}")])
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
        self.queue_divine_mind_fate_checked(d, recipient, roll, subject, included_insight, source)
            .map_err(Into::into)
    }

    pub fn cancel_divine_mind_fate_checked(
        &self,
        d: &CharacterDraft,
        recipient: &str,
        source: &str,
    ) -> EngineResult<PlayResult> {
        source_text(source)?;
        let mut state = d.class_play.clone();
        QueuedTriggerLedger::cancel_keyed(
            &mut state.psionics.fate_aura_pending,
            recipient,
            "No unconsumed Fate declaration exists for this recipient",
        )?;
        MantleAuraEngine::finish(state, true, vec![format!("Cancelled {recipient}'s unconsumed Fate declaration. Previous daily expenditures remain. Source: {source}")])
    }
    pub fn cancel_divine_mind_fate(
        &self,
        d: &CharacterDraft,
        recipient: &str,
        source: &str,
    ) -> Result<PlayResult, String> {
        self.cancel_divine_mind_fate_checked(d, recipient, source)
            .map_err(Into::into)
    }

    /// Call only inside the committed native roll transition. Preview methods
    /// never consume Fate, and failed transitions discard the cloned ledger.
    pub(crate) fn consume_divine_mind_fate_checked(
        &self,
        d: &CharacterDraft,
        state: &mut ClassPlay,
        check: DivineMindFateCheck<'_>,
        facts: &mut Vec<String>,
    ) -> EngineResult<i32> {
        let DivineMindFateCheck {
            recipient,
            roll,
            subject,
            die,
            event,
            save,
        } = check;
        let Some(declaration) = QueuedTriggerLedger::peek_keyed_matching(
            &state.psionics.fate_aura_pending,
            recipient,
            |queued| queued.roll == roll && queued.subject == subject,
        )
        .cloned() else {
            return Ok(0);
        };
        let die_msg = "Fate requires an actual identified d20 event";
        MantleGate::require_d20(die, die_msg)?;
        reject_input(event.trim().is_empty(), die_msg)?;
        reject_rule(
            declaration.seconds != state.scene.encounter.seconds
                || declaration.day != current_day(state)?,
            "The Fate declaration is stale after scene-time or campaign-day changes; cancel it and declare the actual next roll",
        )?;
        let context = MantleAuraEngine::draft_with_state(d, state);
        let bonus = require_available(&context, recipient)?;
        reject_unimpl(
            reroll_conflict(d, recipient, roll, subject),
            "Fate plus this queued reroll has no supported selected-die transition; no resources were consumed",
        )?;
        let included = match roll {
            FateAuraRoll::Initiative => {
                let snapshot = MantleGate::evaluate_available(self, &context, None)?;
                insight_value(&snapshot, "INITIATIVE")
            }
            FateAuraRoll::BardicKnowledge => {
                reject_rule(
                    recipient != "self" || d.level_in_class("Bard") == 0,
                    "The Bardic Knowledge recipient is no longer eligible",
                )?;
                let other = declaration
                    .included_insight
                    .filter(|b| *b <= 1000)
                    .or_missing("Bardic Knowledge insight source is missing")?
                    as i32;
                other.max(if self.selected_class_pair_feat(&context, "Obscure Lore") {
                    4
                } else {
                    0
                })
            }
            FateAuraRoll::MeleeAttack | FateAuraRoll::MeleeConfirmation => {
                let snapshot = MantleGate::evaluate_available(self, &context, None)?;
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
                        .or_overflow("Melee insight component overflow")
                })?
            }
            FateAuraRoll::PsionicFocus | FateAuraRoll::PerformanceConcentration => {
                let snapshot = MantleGate::evaluate_available(self, &context, None)?;
                insight_value(&snapshot, "SKILL.Concentration")
            }
            FateAuraRoll::SpellSave => {
                reject_rule(
                    save != declaration.save
                        || declaration.defense.as_ref() != state.scene.defenses.get(recipient),
                    "The save kind or entered defenses changed after Fate was declared; reconcile and redeclare it",
                )?;
                let cast = state
                    .scene
                    .cast_effects
                    .get(subject)
                    .or_rule("The bound Fate casting disappeared")?;
                reject_rule(
                    cast.ended
                        || Some(cast.round) != declaration.casting_round
                        || Some(cast.contact_sequence) != declaration.contact_sequence,
                    "The bound Fate casting advanced or ended; this declaration cannot transfer to another save",
                )?;
                let included = declaration
                    .included_insight
                    .or_missing("Fate save insight provenance is missing")?
                    as i32;
                if recipient == "self" {
                    let snapshot = MantleGate::evaluate_available(self, &context, None)?;
                    let save_kind = save.or_missing("Fate saving throw kind missing")?;
                    reject_rule(
                        included < insight_value(&snapshot, save_key(save_kind)?),
                        "Native save insight changed after declaration; reconcile the entered baseline",
                    )?;
                }
                included
            }
        };
        let applied = (bonus - included).max(0);
        QueuedTriggerLedger::cancel_keyed(
            &mut state.psionics.fate_aura_pending,
            recipient,
            "No unconsumed Fate declaration exists for this recipient",
        )?;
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
        facts.push(format!("Fate aura: {recipient} uses the day's single benefit on {roll:?} d20 {die}; +{bonus} insight competes with existing +{included}, adding {applied}. The use is consumed even on a failed roll or when a stronger insight source makes the increase zero. Other recipients remain eligible. Source: {}", declaration.source));
        Ok(applied)
    }
    pub(crate) fn consume_divine_mind_fate(
        &self,
        d: &CharacterDraft,
        state: &mut ClassPlay,
        check: DivineMindFateCheck<'_>,
        facts: &mut Vec<String>,
    ) -> Result<i32, String> {
        self.consume_divine_mind_fate_checked(d, state, check, facts)
            .map_err(Into::into)
    }
}
