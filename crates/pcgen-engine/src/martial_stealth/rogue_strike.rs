//! PHB Rogue Sneak Attack and Crippling Strike; native one-attack melee execution.
#[path = "precision_pipeline.rs"]
pub(crate) mod precision_pipeline;

use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{
    class_play::{ClassPlay, TargetBody},
    tactics::RogueSneakAttack,
};
pub(crate) use pcgen_engine_core::play_queries::rogue_strike::{
    extra_sneak_dice, lurk_learning_errors, native_sneak_dice,
};
use precision_pipeline::{
    checked_expiry, evaluate_available_checked, evaluate_class_play_sneak, finish_play,
    lurk_augment_window_active, registered_actor, validate_d20, validate_d6_slice,
    validate_source_text, OptionExt,
};

pub(crate) fn require_supported_lurk_delivery(d: &CharacterDraft) -> EngineResult<()> {
    let state = &d.class_play;
    let ledger = &d.encounter_ledger;
    if crate::lurk_drain::stygian_active(state)
        || crate::lurk_drain::active(state, ledger)
        || lurk_synaptic_active(state)
        || lurk_stunning_active(state)
        || lurk_unfocusing_active(state)
        || lurk_planar_active(state)
        || lurk_deceptive_active(state, ledger)
        || lurk_ignore_concealment_active(state, ledger)
        || extra_sneak_dice(state) > 0
        || solid_strike_active(state)
        || mental_assault_active(state)
        || lurk_aligned_attack_active(state)
        || lurk_sneak_undead_active(state, ledger)
        || lurk_sneak_constructs_active(state, ledger)
    {
        return Err(EngineError::rule_failure(
            "A pending Lurk augment requires its supported native delivery; this independent touch attack needs its own augment damage rule. Resolve or explicitly end the pending effect first",
        ));
    }
    Ok(())
}

pub(crate) fn solid_strike_active(state: &ClassPlay) -> bool {
    state
        .psionics
        .lurk_solid_strike
        .as_ref()
        .is_some_and(|a| lurk_augment_window_active(state, a.expires, a.activated_turn))
}

pub(crate) fn mental_assault_active(state: &ClassPlay) -> bool {
    state
        .psionics
        .lurk_mental_assault
        .as_ref()
        .is_some_and(|a| lurk_augment_window_active(state, a.expires, a.activated_turn))
}

pub(crate) fn require_synaptic_access(d: &CharacterDraft, target: &str) -> EngineResult<()> {
    let state = &d.class_play;
    if d.encounter_ledger.synaptic_blocks().iter().any(|effect| {
        effect.target == target
            && effect.active(
                state.scene.encounter.seconds,
                state
                    .combat
                    .tactics
                    .reactive_actions
                    .as_ref()
                    .map(|turn| turn.turn),
            )
    }) {
        return Err(EngineError::rule_failure(
            "Synaptic Disconnect prevents new spells, powers, spell-like and psi-like abilities; supernatural and extraordinary abilities remain separate",
        ));
    }
    Ok(())
}

pub(crate) fn lurk_synaptic_active(state: &ClassPlay) -> bool {
    state
        .psionics
        .lurk_synaptic
        .as_ref()
        .is_some_and(|a| lurk_augment_window_active(state, a.expires, a.activated_turn))
}

pub(crate) fn lurk_stunning_active(state: &ClassPlay) -> bool {
    state
        .psionics
        .lurk_stunning
        .as_ref()
        .is_some_and(|a| lurk_augment_window_active(state, a.expires, a.activated_turn))
}

pub(crate) fn lurk_unfocusing_active(state: &ClassPlay) -> bool {
    state
        .psionics
        .lurk_unfocusing
        .as_ref()
        .is_some_and(|a| lurk_augment_window_active(state, a.expires, a.activated_turn))
}

pub(crate) fn lurk_planar_active(state: &ClassPlay) -> bool {
    state
        .psionics
        .lurk_planar_attack
        .as_ref()
        .is_some_and(|a| lurk_augment_window_active(state, a.expires, a.activated_turn))
}

pub(crate) fn lurk_deceptive_active(
    state: &ClassPlay,
    ledger: &pcgen_core::encounter_ledger::EncounterLedger,
) -> bool {
    ledger
        .lurk_deceptive_strike()
        .is_some_and(|a| lurk_augment_window_active(state, a.expires, a.activated_turn))
}

pub(crate) fn lurk_deceptive_denies(d: &CharacterDraft, target: &str) -> EngineResult<bool> {
    if !lurk_deceptive_active(&d.class_play, &d.encounter_ledger) {
        return Ok(false);
    }
    let defense = d
        .class_play
        .psionics
        .lurk_deceptive_defenses
        .get(target)
        .or_missing(
        "Record current target AC, dodge and effective Rogue-level evidence for Deceptive Strike",
    )?;
    let normal = d
        .class_play
        .combat
        .tactics
        .actors
        .get(target)
        .or_missing("Register target normal AC")?
        .armor_class;
    if defense.seconds != d.class_play.scene.encounter.seconds
        || defense.normal_ac != normal
        || defense.source.trim().is_empty()
    {
        return Err(EngineError::rule_failure(
            "Deceptive Strike defense evidence is stale; record current target defenses",
        ));
    }
    Ok(!defense.uncanny_dodge
        || d.level_in_class("Lurk").saturating_sub(4) >= defense.effective_rogue_level)
}

pub(crate) fn lurk_deceptive_ac_delta(
    d: &CharacterDraft,
    target: &str,
    already_denied: bool,
) -> EngineResult<i32> {
    if !lurk_deceptive_denies(d, target)?
        || already_denied
        || crate::combat::helpless(&d.class_play, target)
        || ["stunned", "blind", "blinded"]
            .iter()
            .any(|name| crate::combat::condition(&d.class_play, target, name))
    {
        return Ok(0);
    }
    let defense = d
        .class_play
        .psionics
        .lurk_deceptive_defenses
        .get(target)
        .or_missing("Deceptive Strike defense evidence missing")?;
    let dex = (crate::necromancy::score(&d.class_play, target, "DEX")? - 10)
        .div_euclid(2)
        .max(0);
    Ok(-dex - defense.included_dodge)
}

pub(crate) fn lurk_ignore_concealment_active(
    state: &ClassPlay,
    ledger: &pcgen_core::encounter_ledger::EncounterLedger,
) -> bool {
    ledger
        .lurk_ignore_concealment()
        .is_some_and(|a| lurk_augment_window_active(state, a.expires, a.activated_turn))
}

pub(crate) fn lurk_ghost_touch_active(
    state: &ClassPlay,
    ledger: &pcgen_core::encounter_ledger::EncounterLedger,
) -> bool {
    ledger
        .lurk_ghost_touch()
        .is_some_and(|a| lurk_augment_window_active(state, a.expires, a.activated_turn))
}

pub(crate) fn lurk_aligned_attack_active(state: &ClassPlay) -> bool {
    state
        .psionics
        .lurk_aligned_attack
        .as_ref()
        .is_some_and(|a| lurk_augment_window_active(state, a.expires, a.activated_turn))
}

pub(crate) fn lurk_sneak_constructs_active(
    state: &ClassPlay,
    ledger: &pcgen_core::encounter_ledger::EncounterLedger,
) -> bool {
    ledger
        .lurk_sneak_constructs()
        .is_some_and(|a| lurk_augment_window_active(state, a.expires, a.activated_turn))
}

pub(crate) fn lurk_sneak_undead_active(
    state: &ClassPlay,
    ledger: &pcgen_core::encounter_ledger::EncounterLedger,
) -> bool {
    ledger
        .lurk_sneak_undead()
        .is_some_and(|a| lurk_augment_window_active(state, a.expires, a.activated_turn))
}

pub(crate) fn sneak_damage(d: &CharacterDraft, r: &RogueSneakAttack) -> EngineResult<i64> {
    sneak_damage_for_delivery(d, r, false)
}

pub(crate) fn sneak_damage_for_delivery(
    d: &CharacterDraft,
    r: &RogueSneakAttack,
    ranged: bool,
) -> EngineResult<i64> {
    evaluate_class_play_sneak(d, r, ranged)
}

fn end_pending_lurk_augment_checked<T>(
    d: &CharacterDraft,
    reason: &str,
    empty_msg: &str,
    missing_msg: &str,
    take: impl FnOnce(&mut ClassPlay) -> Option<T>,
    fact: impl FnOnce(T) -> String,
) -> EngineResult<PlayResult> {
    validate_source_text(reason, 1000, empty_msg)?;
    let mut state = d.class_play.clone();
    let taken = take(&mut state).or_rule(missing_msg)?;
    finish_play(state, true, vec![fact(taken)])
}

fn end_pending_lurk_ledger_augment<T>(
    d: &CharacterDraft,
    reason: &str,
    empty_msg: &str,
    missing_msg: &str,
    take: impl FnOnce(&mut pcgen_core::encounter_ledger::EncounterLedger) -> Option<T>,
    fact: impl FnOnce(T) -> String,
) -> EngineResult<PlayResult> {
    validate_source_text(reason, 1000, empty_msg)?;
    let mut ledger = d.encounter_ledger.clone();
    let taken = take(&mut ledger).or_rule(missing_msg)?;
    crate::feature_resolution::finish_ledger(d.class_play.clone(), ledger, true, vec![fact(taken)])
}

fn require_surviving_creature_target(
    state: &ClassPlay,
    target: &str,
    missing_msg: &str,
    invalid_msg: &str,
) -> EngineResult<()> {
    let actor = registered_actor(state, target, missing_msg)?;
    if actor.dead || actor.body == TargetBody::Object {
        return Err(EngineError::rule_failure(invalid_msg));
    }
    Ok(())
}

struct ParsedLurkAugmentPlan {
    count: u32,
    minimum: u32,
    points: u32,
    aligned: Option<String>,
    mental: Option<(u32, String)>,
}

fn count_lurk_selections(selection: &pcgen_core::lurk::AugmentSelection) -> u32 {
    let first = u32::from(selection.solid_points.is_some())
        + u32::from(selection.mental_assault.is_some())
        + u32::from(selection.ignore_concealment)
        + u32::from(selection.ghost_touch)
        + u32::from(selection.aligned_attack.is_some());
    first
        + u32::from(selection.stygian_points.is_some())
        + u32::from(selection.power_drain.is_some())
        + u32::from(selection.synaptic_points.is_some())
        + u32::from(selection.stunning_points.is_some())
        + u32::from(selection.unfocusing_points.is_some())
        + u32::from(selection.planar_attack.is_some())
        + u32::from(selection.deceptive_strike)
        + u32::from(selection.sneak_attack_constructs)
        + u32::from(selection.sneak_attack_undead)
        + u32::from(selection.additional_sneak_points.is_some())
}

fn parse_lurk_aligned_choice(
    d: &CharacterDraft,
    aligned_attack: &Option<String>,
) -> EngineResult<Option<String>> {
    let Some(chosen) = aligned_attack else {
        return Ok(None);
    };
    let chosen = chosen.to_ascii_lowercase();
    let owner = d.alignment.to_ascii_uppercase();
    let permitted = match owner.as_str() {
        "LG" | "NG" | "CG" | "LAWFUL GOOD" | "NEUTRAL GOOD" | "CHAOTIC GOOD" => chosen == "good",
        "LE" | "NE" | "CE" | "LAWFUL EVIL" | "NEUTRAL EVIL" | "CHAOTIC EVIL" => chosen == "evil",
        "LN" | "N" | "TN" | "NN" | "CN" | "LAWFUL NEUTRAL" | "TRUE NEUTRAL" | "CHAOTIC NEUTRAL" => {
            chosen == "good" || chosen == "evil"
        }
        _ => false,
    };
    if !permitted {
        return Err(EngineError::rule_failure(
            "Aligned Attack must match a good/evil Lurk's alignment; a neutral Lurk chooses good or evil",
        ));
    }
    Ok(Some(chosen))
}

fn validate_lurk_augment_selection(
    d: &CharacterDraft,
    selection: &pcgen_core::lurk::AugmentSelection,
) -> EngineResult<ParsedLurkAugmentPlan> {
    let count = count_lurk_selections(selection);
    let aligned = parse_lurk_aligned_choice(d, &selection.aligned_attack)?;
    let actual_level = d.level_in_class("Lurk");
    let individual_points = [
        selection.stygian_points,
        selection.synaptic_points,
        selection.stunning_points,
        selection.unfocusing_points,
        selection.additional_sneak_points,
        selection.solid_points,
        selection.mental_assault.as_ref().map(|(spent, _)| *spent),
        selection.planar_attack.as_ref().map(|(spent, _)| *spent),
    ];
    if individual_points
        .into_iter()
        .flatten()
        .any(|spent| spent > actual_level)
    {
        return Err(EngineError::rule_failure(
            "Each individual Lurk augment is capped at actual Lurk class level, even in a combined activation",
        ));
    }

    let mut minimum = 1u32;
    let mut points = 0u32;
    if let Some(spent) = selection.stygian_points {
        if !spent.is_multiple_of(4) {
            return Err(EngineError::invalid_input(
                "Stygian Weapon duration enhancement requires complete four-PP increments",
            ));
        }
        minimum = minimum.max(14);
        points = points
            .checked_add(spent)
            .or_overflow("Stygian PP total overflow")?;
    }
    if let Some(greater) = selection.power_drain {
        minimum = minimum.max(if greater { 20 } else { 11 });
    }
    for (maybe_spent, req_level, msg) in [
        (
            selection.synaptic_points,
            17,
            "Synaptic Disconnect requires complete two-PP increments",
        ),
        (
            selection.stunning_points,
            3,
            "Stunning Attack requires complete two-PP increments",
        ),
        (
            selection.unfocusing_points,
            1,
            "Unfocusing Strike requires complete two-PP increments",
        ),
        (
            selection.additional_sneak_points,
            1,
            "Additional Sneak Attack requires complete two-PP increments",
        ),
    ] {
        if let Some(spent) = maybe_spent {
            if !spent.is_multiple_of(2) {
                return Err(EngineError::invalid_input(msg));
            }
            minimum = minimum.max(req_level);
            points = points
                .checked_add(spent)
                .or_overflow("Augment PP overflow")?;
        }
    }
    if let Some(spent) = selection.solid_points {
        minimum = minimum.max(3);
        points = points
            .checked_add(spent)
            .or_overflow("Augment PP overflow")?;
    }
    let mental = if let Some((spent, ability)) = &selection.mental_assault {
        let ability = ability.to_ascii_uppercase();
        if !spent.is_multiple_of(2) || !["INT", "WIS"].contains(&ability.as_str()) {
            return Err(EngineError::invalid_input(
                "Mental Assault requires complete two-PP increments and INT or WIS",
            ));
        }
        minimum = minimum.max(5);
        points = points
            .checked_add(*spent)
            .or_overflow("Augment PP overflow")?;
        Some((*spent, ability))
    } else {
        None
    };
    if let Some((spent, alignment)) = &selection.planar_attack {
        if !matches!(alignment.as_str(), "good" | "evil") {
            return Err(EngineError::invalid_input(
                "Choose good or evil creatures for Planar Attack at activation",
            ));
        }
        minimum = minimum.max(17);
        points = points
            .checked_add(*spent)
            .or_overflow("Planar Attack PP overflow")?;
    }
    for (enabled, req_level) in [
        (selection.deceptive_strike, 8),
        (selection.ignore_concealment, 5),
        (selection.ghost_touch, 11),
        (aligned.is_some(), 11),
        (selection.sneak_attack_undead, 8),
        (selection.sneak_attack_constructs, 14),
    ] {
        if enabled {
            minimum = minimum.max(req_level);
        }
    }
    Ok(ParsedLurkAugmentPlan {
        count,
        minimum,
        points,
        aligned,
        mental,
    })
}

fn apply_lurk_augment_selection(
    d: &CharacterDraft,
    state: &mut ClassPlay,
    ledger: &mut pcgen_core::encounter_ledger::EncounterLedger,
    selection: &pcgen_core::lurk::AugmentSelection,
    plan: &ParsedLurkAugmentPlan,
    expires: u64,
    source: &str,
) -> EngineResult<()> {
    let activated_turn = state
        .combat
        .tactics
        .reactive_actions
        .as_ref()
        .map(|turn| turn.turn);
    let trimmed = source.trim();
    if let Some(spent) = selection.stygian_points {
        state.psionics.lurk_stygian = Some(pcgen_core::class_play::LurkStygian {
            activated_turn: activated_turn
                .or_rule("Stygian Weapon requires actual turn tracking")?,
            expires,
            power_points: spent,
            source: trimmed.into(),
            impact: None,
        });
    }
    if let Some(greater) = selection.power_drain {
        ledger.set_lurk_power_drain(Some(pcgen_core::class_play::LurkPowerDrain {
            activated_turn: activated_turn.or_rule("Power Drain requires actual turn tracking")?,
            expires,
            greater,
            source: trimmed.into(),
        }));
    }
    if let Some(spent) = selection.synaptic_points {
        state.psionics.lurk_synaptic = Some(pcgen_core::class_play::LurkSynaptic {
            activated_turn,
            expires,
            power_points: spent,
            source: trimmed.into(),
            save: None,
        });
    }
    if let Some(spent) = selection.stunning_points {
        state.psionics.lurk_stunning = Some(pcgen_core::class_play::LurkStunning {
            activated_turn,
            expires,
            power_points: spent,
            source: trimmed.into(),
            save: None,
        });
    }
    if let Some(spent) = selection.unfocusing_points {
        state.psionics.lurk_unfocusing = Some(pcgen_core::class_play::LurkUnfocusing {
            activated_turn,
            expires,
            power_points: spent,
            source: trimmed.into(),
            save: None,
        });
    }
    if let Some(spent) = selection.additional_sneak_points {
        state.psionics.lurk_extra_sneak = Some(pcgen_core::class_play::LurkExtraSneak {
            activated_turn,
            expires,
            power_points: spent,
            dice: 1 + spent / 2,
            source: trimmed.into(),
        });
    }
    if let Some(spent) = selection.solid_points {
        let damage = 2i32
            .checked_add(
                i32::try_from(spent)
                    .map_err(|_| EngineError::overflow("Solid Strike PP overflow"))?,
            )
            .or_overflow("Solid Strike damage overflow")?;
        state.psionics.lurk_solid_strike = Some(pcgen_core::class_play::LurkSolidStrike {
            activated_turn,
            started: state.scene.encounter.seconds,
            expires,
            power_points: spent,
            damage,
            source: trimmed.into(),
        });
    }
    if let Some((spent, ability)) = &plan.mental {
        state.psionics.lurk_mental_assault = Some(pcgen_core::class_play::LurkMentalAssault {
            activated_turn,
            expires,
            power_points: *spent,
            ability: ability.clone(),
            damage: 2 + spent / 2,
            source: trimmed.into(),
        });
    }
    if let Some((spent, alignment)) = &selection.planar_attack {
        state.psionics.lurk_planar_attack = Some(pcgen_core::class_play::LurkPlanarAttack {
            activated_turn,
            expires,
            power_points: *spent,
            alignment: alignment.clone(),
            source: trimmed.into(),
            roll: None,
        });
    }
    if selection.deceptive_strike {
        ledger.set_lurk_deceptive_strike(Some(pcgen_core::class_play::LurkDeceptiveStrike {
            activated_turn,
            expires,
            source: trimmed.into(),
        }));
    }
    if selection.ignore_concealment {
        ledger.set_lurk_ignore_concealment(Some(pcgen_core::class_play::LurkIgnoreConcealment {
            activated_turn,
            expires,
            source: trimmed.into(),
        }));
    }
    if selection.ghost_touch {
        ledger.set_lurk_ghost_touch(Some(pcgen_core::class_play::LurkGhostTouch {
            activated_turn,
            expires,
            source: trimmed.into(),
        }));
    }
    if let Some(alignment) = &plan.aligned {
        state.psionics.lurk_aligned_attack = Some(pcgen_core::class_play::LurkAlignedAttack {
            activated_turn,
            expires,
            alignment: alignment.clone(),
            owner_alignment: d.alignment.clone(),
            source: trimmed.into(),
        });
    }
    if selection.sneak_attack_constructs {
        ledger.set_lurk_sneak_constructs(Some(pcgen_core::class_play::LurkSneakConstructs {
            activated_turn,
            expires,
            source: trimmed.into(),
        }));
    }
    if selection.sneak_attack_undead {
        ledger.set_lurk_sneak_undead(Some(pcgen_core::class_play::LurkSneakUndead {
            activated_turn,
            expires,
            source: trimmed.into(),
        }));
    }
    Ok(())
}

impl Engine {
    pub fn prepare_lurk_synaptic(
        &self,
        d: &CharacterDraft,
        target: &str,
        die: u32,
        source: &str,
    ) -> EngineResult<PlayResult> {
        if !lurk_synaptic_active(&d.class_play)
            || validate_d20(die, "invalid d20").is_err()
            || validate_source_text(source, 1000, "invalid source").is_err()
        {
            return Err(EngineError::rule_failure(
                "Activate Synaptic Disconnect and record an actual target Will d20 and source",
            ));
        }
        require_surviving_creature_target(
            &d.class_play,
            target,
            "Register target",
            "Synaptic Disconnect targets a surviving creature",
        )?;
        let mut state = d.class_play.clone();
        state
            .psionics
            .lurk_synaptic
            .as_mut()
            .or_rule("No pending Synaptic Disconnect")?
            .save = Some(pcgen_core::class_play::LurkUnfocusingSave {
            target: target.into(),
            seconds: state.scene.encounter.seconds,
            die,
            source: source.trim().into(),
        });
        finish_play(
            state,
            true,
            vec![format!(
                "Synaptic Disconnect target {target}: Will d20 {die} recorded. No attack, save resolution or payment. Source: {source}"
            )],
        )
    }

    pub fn end_lurk_synaptic(&self, d: &CharacterDraft, reason: &str) -> EngineResult<PlayResult> {
        end_pending_lurk_augment_checked(
            d,
            reason,
            "Record why the pending Synaptic Disconnect ends",
            "No pending Synaptic Disconnect",
            |s| s.psionics.lurk_synaptic.take(),
            |_| {
                format!(
                    "Pending Synaptic Disconnect ended: {reason}. No action, daily use or PP refunded; applied blocks retain their durations."
                )
            },
        )
    }

    pub fn prepare_lurk_stunning(
        &self,
        d: &CharacterDraft,
        target: &str,
        die: u32,
        source: &str,
    ) -> EngineResult<PlayResult> {
        if !lurk_stunning_active(&d.class_play)
            || validate_d20(die, "invalid d20").is_err()
            || validate_source_text(source, 1000, "invalid source").is_err()
        {
            return Err(EngineError::rule_failure(
                "Activate Stunning Attack and record an actual target Fortitude d20 and source",
            ));
        }
        require_surviving_creature_target(
            &d.class_play,
            target,
            "Register target",
            "Stunning Attack targets a surviving creature",
        )?;
        let mut state = d.class_play.clone();
        state
            .psionics
            .lurk_stunning
            .as_mut()
            .or_rule("No pending Stunning Attack")?
            .save = Some(pcgen_core::class_play::LurkStunningSave {
            target: target.into(),
            seconds: state.scene.encounter.seconds,
            die,
            source: source.trim().into(),
        });
        finish_play(
            state,
            true,
            vec![format!(
                "Stunning Attack target {target}: Fortitude d20 {die} recorded. No attack, save resolution or new payment. Source: {source}"
            )],
        )
    }

    pub fn end_lurk_stunning(&self, d: &CharacterDraft, reason: &str) -> EngineResult<PlayResult> {
        end_pending_lurk_augment_checked(
            d,
            reason,
            "Record why Stunning Attack ends",
            "No pending Stunning Attack",
            |s| s.psionics.lurk_stunning.take(),
            |_| format!("Stunning Attack ended: {reason}. No action, daily use or PP refunded."),
        )
    }

    pub fn prepare_lurk_unfocusing(
        &self,
        d: &CharacterDraft,
        target: &str,
        die: u32,
        focused: bool,
        source: &str,
    ) -> EngineResult<PlayResult> {
        if !lurk_unfocusing_active(&d.class_play)
            || validate_d20(die, "invalid d20").is_err()
            || validate_source_text(source, 1000, "invalid source").is_err()
        {
            return Err(EngineError::rule_failure(
                "Activate Unfocusing Strike and record an actual target Will d20 and current focus evidence source",
            ));
        }
        require_surviving_creature_target(
            &d.class_play,
            target,
            "Register target",
            "Unfocusing Strike targets a surviving creature",
        )?;
        if target == "self" && focused != crate::psionic_focus::focused(&d.class_play) {
            return Err(EngineError::rule_failure(
                "Self focus evidence must match actual native focus",
            ));
        }
        let mut state = d.class_play.clone();
        crate::psionic_focus::refresh(&mut state);
        if target != "self" {
            let record = state.psionics.external_psionic_focus.get(target).or_missing(
                "Reconcile the actual external target PP reserve and focus before preparing Unfocusing Strike",
            )?;
            if record.seconds != state.scene.encounter.seconds
                || record.focused != focused
                || record.available.is_none()
                || (focused && record.available == Some(0))
            {
                return Err(EngineError::rule_failure(
                    "Refresh the actual external PP/focus evidence; preparing a save cannot grant or restore focus",
                ));
            }
        }
        state
            .psionics
            .lurk_unfocusing
            .as_mut()
            .or_rule("No pending Unfocusing Strike")?
            .save = Some(pcgen_core::class_play::LurkUnfocusingSave {
            target: target.into(),
            seconds: state.scene.encounter.seconds,
            die,
            source: source.trim().into(),
        });
        finish_play(
            state,
            true,
            vec![format!(
                "Unfocusing Strike target {target}: actual focus {focused}, Will d20 {die} recorded with source {source}. No save resolved, focus gained, damage or action spent."
            )],
        )
    }

    pub fn end_lurk_unfocusing(
        &self,
        d: &CharacterDraft,
        reason: &str,
    ) -> EngineResult<PlayResult> {
        end_pending_lurk_augment_checked(
            d,
            reason,
            "Record why Unfocusing Strike ends",
            "No pending Unfocusing Strike",
            |s| s.psionics.lurk_unfocusing.take(),
            |_| format!("Unfocusing Strike ended: {reason}. No action, daily use or PP refunded."),
        )
    }

    pub fn record_lurk_planar_roll(
        &self,
        d: &CharacterDraft,
        target: &str,
        alignment: &str,
        dice: Vec<u32>,
        source: &str,
    ) -> EngineResult<PlayResult> {
        if !lurk_planar_active(&d.class_play) {
            return Err(EngineError::rule_failure(
                "Activate Planar Attack before recording its target and dice",
            ));
        }
        let actor = registered_actor(&d.class_play, target, "Register the Planar Attack target")?;
        if actor.dead
            || actor.body == TargetBody::Object
            || !matches!(alignment, "good" | "evil" | "neutral")
            || validate_source_text(source, 1000, "invalid source").is_err()
        {
            return Err(EngineError::invalid_input(
                "Record a surviving creature, actual good/evil/neutral alignment and source",
            ));
        }
        if d.class_play
            .scene
            .actor_evil
            .get(target)
            .is_some_and(|evil| *evil != (alignment == "evil"))
        {
            return Err(EngineError::rule_failure(
                "Reconcile conflicting recorded target evil alignment first",
            ));
        }
        let augment = d
            .class_play
            .psionics
            .lurk_planar_attack
            .as_ref()
            .or_rule("Planar Attack unavailable")?;
        let count = if augment.alignment == alignment {
            2 + augment.power_points
        } else {
            0
        };
        validate_d6_slice(
            &dice,
            Some(count as usize),
            &format!("Supply exactly {count} Planar Attack d6 results for this target alignment"),
        )?;
        let mut state = d.class_play.clone();
        state
            .psionics
            .lurk_planar_attack
            .as_mut()
            .or_rule("Planar Attack unavailable")?
            .roll = Some(pcgen_core::class_play::LurkPlanarRoll {
            target: target.into(),
            seconds: state.scene.encounter.seconds,
            alignment: alignment.into(),
            dice,
            source: source.trim().into(),
        });
        finish_play(
            state,
            true,
            vec![format!(
                "Planar Attack target/dice recorded for {target}: {alignment}, {count} dice. No attack, damage or additional payment. Source: {source}"
            )],
        )
    }

    pub fn end_lurk_planar(&self, d: &CharacterDraft, reason: &str) -> EngineResult<PlayResult> {
        end_pending_lurk_augment_checked(
            d,
            reason,
            "Record why Planar Attack ends",
            "No pending Planar Attack",
            |s| s.psionics.lurk_planar_attack.take(),
            |_| format!("Planar Attack ended: {reason}. No action, daily use or PP refunded."),
        )
    }

    pub(crate) fn lurk_ranged_delivery(&self, d: &CharacterDraft, target: &str) -> bool {
        self.lurk_feat_active(d, "Lurk Augment, Ranged")
            && d.class_play
                .scene
                .actors
                .get("self")
                .zip(d.class_play.scene.actors.get(target))
                .is_some_and(|(origin, target)| crate::targeting::distance(origin, target) <= 30)
    }

    pub(crate) fn lurk_dire_stun(&self, d: &CharacterDraft) -> bool {
        self.lurk_feat_active(d, "Dire Stun") && self.lurk_feat_active(d, "Lurk Augment, Extra")
    }

    fn lurk_feat_active(&self, d: &CharacterDraft, name: &str) -> bool {
        d.level_in_class("Lurk") > 0
            && self.pack().entities.iter().any(|entity| {
                entity.name.eq_ignore_ascii_case(name)
                    && crate::effects::ability_matches_draft(self.pack(), d, entity)
            })
    }

    /// Lurk Master changes available augment choices only, not class level.
    pub fn lurk_augment_selection_level(&self, d: &CharacterDraft) -> u32 {
        let level = d.level_in_class("Lurk");
        level.saturating_add(if self.lurk_feat_active(d, "Lurk Master") {
            2
        } else {
            0
        })
    }

    pub fn record_lurk_deceptive_defense(
        &self,
        d: &CharacterDraft,
        target: &str,
        dodge: i32,
        uncanny: bool,
        rogue: u32,
        source: &str,
    ) -> EngineResult<PlayResult> {
        if target == "self"
            || !d.class_play.scene.actors.contains_key(target)
            || !(0..=100).contains(&dodge)
            || rogue > 1000
            || (!uncanny && rogue != 0)
            || validate_source_text(source, 1000, "invalid source").is_err()
        {
            return Err(EngineError::invalid_input(
                "Record a registered target, included dodge bonus, actual Uncanny Dodge/effective Rogue level and source",
            ));
        }
        let normal_ac = d
            .class_play
            .combat
            .tactics
            .actors
            .get(target)
            .or_missing("Register target normal AC")?
            .armor_class;
        let mut state = d.class_play.clone();
        state.psionics.lurk_deceptive_defenses.insert(
            target.into(),
            pcgen_core::class_play::LurkDeceptiveDefense {
                seconds: state.scene.encounter.seconds,
                normal_ac,
                included_dodge: dodge,
                uncanny_dodge: uncanny,
                effective_rogue_level: rogue,
                source: source.trim().into(),
            },
        );
        finish_play(
            state,
            true,
            vec![format!(
                "Deceptive Strike defense evidence for {target}: normal AC {normal_ac}, included dodge {dodge}, Uncanny Dodge {uncanny}, effective Rogue level {rogue}. No action, attack, denial or augment granted. Source: {source}"
            )],
        )
    }

    pub fn end_lurk_deceptive(&self, d: &CharacterDraft, reason: &str) -> EngineResult<PlayResult> {
        end_pending_lurk_ledger_augment(
            d,
            reason,
            "Record why Deceptive Strike ends",
            "No pending Deceptive Strike",
            |l| l.take_lurk_deceptive_strike(),
            |_| format!("Lurk Deceptive Strike ended: {reason}. No resource or action refunded."),
        )
    }

    pub fn end_lurk_ignore_concealment(
        &self,
        d: &CharacterDraft,
        reason: &str,
    ) -> EngineResult<PlayResult> {
        end_pending_lurk_ledger_augment(
            d,
            reason,
            "Record why Ignore Concealment ends",
            "No pending Ignore Concealment",
            |l| l.take_lurk_ignore_concealment(),
            |_| {
                format!(
                    "Lurk Ignore Concealment ended: {reason}. No action, daily use or PP is refunded."
                )
            },
        )
    }

    pub fn end_lurk_precision_exception(
        &self,
        d: &CharacterDraft,
        constructs: bool,
        reason: &str,
    ) -> EngineResult<PlayResult> {
        validate_source_text(
            reason,
            1000,
            "Record why the pending precision exception ends",
        )?;
        let state = d.class_play.clone();
        let mut ledger = d.encounter_ledger.clone();
        let name = if constructs {
            ledger
                .take_lurk_sneak_constructs()
                .or_rule("No pending Sneak Attack Constructs")?;
            "Sneak Attack Constructs"
        } else {
            ledger
                .take_lurk_sneak_undead()
                .or_rule("No pending Sneak Attack Undead")?;
            "Sneak Attack Undead"
        };
        crate::feature_resolution::finish_ledger(
            state,
            ledger,
            true,
            vec![format!(
                "Lurk {name} ended: {reason}. Its swift action and daily use remain spent; no attack, damage or refund created."
            )],
        )
    }

    pub fn end_lurk_extra_sneak(
        &self,
        d: &CharacterDraft,
        reason: &str,
    ) -> EngineResult<PlayResult> {
        end_pending_lurk_augment_checked(
            d,
            reason,
            "Record the actual reason Additional Sneak Attack ends",
            "No pending Additional Sneak Attack",
            |s| s.psionics.lurk_extra_sneak.take(),
            |augment| {
                format!(
                    "Additional Sneak Attack ended: {reason}. Its {} PP, swift action and daily use remain spent; no attack, damage or refund created.",
                    augment.power_points
                )
            },
        )
    }

    pub fn end_lurk_aligned_attack(
        &self,
        d: &CharacterDraft,
        reason: &str,
    ) -> EngineResult<PlayResult> {
        end_pending_lurk_augment_checked(
            d,
            reason,
            "Record the actual reason Aligned Attack ends",
            "No pending Aligned Attack",
            |s| s.psionics.lurk_aligned_attack.take(),
            |augment| {
                format!(
                    "Lurk Aligned Attack ({}) ended: {reason}. Its swift action and daily use remain spent; no attack or refund created.",
                    augment.alignment
                )
            },
        )
    }

    pub fn activate_lurk_augments(
        &self,
        d: &CharacterDraft,
        selection: &pcgen_core::lurk::AugmentSelection,
        source: &str,
    ) -> EngineResult<PlayResult> {
        let plan = validate_lurk_augment_selection(d, selection)?;
        let mut state = self.pay_lurk_augment(d, plan.points, plan.minimum, plan.count, source)?;
        let mut ledger = d.encounter_ledger.clone();
        let expires = checked_expiry(state.scene.encounter.seconds, 6, "Augment expiry overflow")?;
        apply_lurk_augment_selection(
            d,
            &mut state,
            &mut ledger,
            selection,
            &plan,
            expires,
            source,
        )?;
        crate::feature_resolution::finish_ledger(
            state,
            ledger,
            true,
            vec![format!(
                "Activated {} distinct supported Lurk augments in one swift action: {} daily uses and {} total PP spent. All selected effects share the next attack and original expiry {expires}; a miss refunds none. Source: {source}",
                plan.count, plan.count, plan.points
            )],
        )
    }

    pub fn end_lurk_ghost_touch(
        &self,
        d: &CharacterDraft,
        reason: &str,
    ) -> EngineResult<PlayResult> {
        end_pending_lurk_ledger_augment(
            d,
            reason,
            "Record the actual reason Lurk Ghost Touch ends",
            "No pending Lurk Ghost Touch",
            |l| l.take_lurk_ghost_touch(),
            |_| {
                format!(
                    "Lurk Ghost Touch ended: {reason}. The swift action and daily augment use remain spent; no attack, damage or refund created."
                )
            },
        )
    }

    pub fn activate_lurk_ghost_touch(
        &self,
        d: &CharacterDraft,
        source: &str,
    ) -> EngineResult<PlayResult> {
        let state = self.pay_lurk_augment(d, 0, 11, 1, source)?;
        let mut ledger = d.encounter_ledger.clone();
        let expires = checked_expiry(
            state.scene.encounter.seconds,
            6,
            "Ghost Touch expiration overflow",
        )?;
        ledger.set_lurk_ghost_touch(Some(pcgen_core::class_play::LurkGhostTouch {
            activated_turn: state
                .combat
                .tactics
                .reactive_actions
                .as_ref()
                .map(|turn| turn.turn),
            expires,
            source: source.trim().into(),
        }));
        crate::feature_resolution::finish_ledger(
            state,
            ledger,
            true,
            vec![format!(
                "Lurk Ghost Touch activated: one swift action and daily augment use, no PP expenditure. Next supported melee weapon attack gains ghost touch until second {expires} or the next own turn. Ordinary concealment, critical immunity and precision immunity remain."
            )],
        )
    }

    pub fn activate_lurk_solid_and_mental(
        &self,
        d: &CharacterDraft,
        solid_points: u32,
        mental_points: u32,
        ability: &str,
        source: &str,
    ) -> EngineResult<PlayResult> {
        let ability = ability.to_ascii_uppercase();
        if !["INT", "WIS"].contains(&ability.as_str()) || !mental_points.is_multiple_of(2) {
            return Err(EngineError::invalid_input(
                "Choose INT or WIS and complete two-PP Mental Assault increments",
            ));
        }
        if solid_points > d.level_in_class("Lurk") || mental_points > d.level_in_class("Lurk") {
            return Err(EngineError::rule_failure(
                "Each combined augment is capped at actual Lurk class level",
            ));
        }
        let points = solid_points
            .checked_add(mental_points)
            .or_overflow("Combined augment PP overflow")?;
        let mut state = self.pay_lurk_augment(d, points, 10, 2, source)?;
        let expires = checked_expiry(
            state.scene.encounter.seconds,
            6,
            "Augment expiration overflow",
        )?;
        let activated_turn = state
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .map(|ledger| ledger.turn);
        let solid_damage = 2i32
            .checked_add(
                i32::try_from(solid_points)
                    .map_err(|_| EngineError::overflow("Solid Strike PP overflow"))?,
            )
            .or_overflow("Solid Strike damage overflow")?;
        state.psionics.lurk_solid_strike = Some(pcgen_core::class_play::LurkSolidStrike {
            activated_turn,
            started: state.scene.encounter.seconds,
            expires,
            power_points: solid_points,
            damage: solid_damage,
            source: source.trim().into(),
        });
        state.psionics.lurk_mental_assault = Some(pcgen_core::class_play::LurkMentalAssault {
            activated_turn,
            expires,
            power_points: mental_points,
            ability: ability.clone(),
            damage: 2 + mental_points / 2,
            source: source.trim().into(),
        });
        finish_play(
            state,
            true,
            vec![format!(
                "Solid Strike and Mental Assault activated together: one swift action, two daily augment uses, {points} total PP ({solid_points}/{mental_points}). Both share the next attack and original round interval; no duplicate action or refund. Chosen ability {ability}. Source: {source}"
            )],
        )
    }

    pub fn end_lurk_mental_assault(
        &self,
        d: &CharacterDraft,
        reason: &str,
    ) -> EngineResult<PlayResult> {
        end_pending_lurk_augment_checked(
            d,
            reason,
            "Record the actual reason Mental Assault ends",
            "No pending Mental Assault",
            |s| s.psionics.lurk_mental_assault.take(),
            |augment| {
                format!(
                    "Mental Assault ended: {reason}; original {} PP, swift action and daily use remain spent. No attack or ability damage created.",
                    augment.power_points
                )
            },
        )
    }

    pub fn activate_lurk_mental_assault(
        &self,
        d: &CharacterDraft,
        points: u32,
        ability: &str,
        source: &str,
    ) -> EngineResult<PlayResult> {
        let ability = ability.to_ascii_uppercase();
        if !["INT", "WIS"].contains(&ability.as_str()) || !points.is_multiple_of(2) {
            return Err(EngineError::invalid_input(
                "Mental Assault chooses INT or WIS at activation and uses complete two-PP augmentation increments",
            ));
        }
        let mut state = self.pay_lurk_augment(d, points, 5, 1, source)?;
        let expires = checked_expiry(
            state.scene.encounter.seconds,
            6,
            "Mental Assault expiration overflow",
        )?;
        let damage = 2 + points / 2;
        state.psionics.lurk_mental_assault = Some(pcgen_core::class_play::LurkMentalAssault {
            activated_turn: state
                .combat
                .tactics
                .reactive_actions
                .as_ref()
                .map(|ledger| ledger.turn),
            expires,
            power_points: points,
            ability: ability.clone(),
            damage,
            source: source.trim().into(),
        });
        finish_play(
            state,
            true,
            vec![format!(
                "Mental Assault: swift action, one augment use and {points} PP spent. Next supported melee hit deals {damage} {ability} damage; ability chosen now. Expires at second {expires} or next own turn; a miss wastes the benefit."
            )],
        )
    }

    pub fn learn_lurk_power(
        &self,
        d: &CharacterDraft,
        slot: u32,
        power: &str,
        intelligence: i32,
        source: &str,
        historical_confirmed: bool,
    ) -> EngineResult<PlayResult> {
        let errors = lurk_learning_errors(d);
        if !errors.is_empty() {
            return Err(EngineError::rule_failure(errors.join("; ")));
        }
        if slot == 0
            || slot > 20
            || slot > d.level_in_class("Lurk")
            || d.class_play.psionics.lurk_powers.contains_key(&slot)
            || validate_source_text(source, 1000, "invalid source").is_err()
            || !(1..=1000).contains(&intelligence)
        {
            return Err(EngineError::invalid_input(
                "Choose an acquired unfilled Lurk learning level, bounded acquisition Intelligence and source",
            ));
        }
        let (name, power_level) = pcgen_core::lurk::power_catalog()
            .find(|(name, _)| name.eq_ignore_ascii_case(power.trim()))
            .or_input("Select a power on the printed native Lurk list")?;
        if power_level > pcgen_core::lurk::maximum_power_level(slot)
            || intelligence < 10 + power_level as i32
        {
            return Err(EngineError::rule_failure(
                "The power exceeds the level or Intelligence available at this Lurk acquisition",
            ));
        }
        if d.class_play
            .psionics
            .lurk_powers
            .values()
            .any(|record| record.power.eq_ignore_ascii_case(name))
        {
            return Err(EngineError::rule_failure(
                "This Lurk power is already known; normal class learning cannot select it twice",
            ));
        }
        let at = d
            .advancement
            .iter()
            .find(|frame| {
                frame.lanes.iter().any(|lane| {
                    lane.class_id.eq_ignore_ascii_case("Lurk") && lane.class_level == slot
                })
            })
            .map(|frame| frame.character_level)
            .or_missing("Lurk acquisition frame unavailable")?;
        if at == d.total_level() {
            let snapshot = evaluate_available_checked(self, d)?;
            if snapshot.stats.get("INT").copied() != Some(intelligence) {
                return Err(EngineError::rule_failure(
                    "Current acquisition must use the actual current Intelligence score",
                ));
            }
        } else if !historical_confirmed {
            return Err(EngineError::missing_evidence(
                "Confirm sourced acquisition-time Intelligence for an earlier Lurk level; current higher Intelligence cannot replace it",
            ));
        }
        let mut state = d.class_play.clone();
        state.psionics.lurk_powers.insert(
            slot,
            pcgen_core::lurk::PowerAcquisition {
                power: name.into(),
                power_level,
                class_level: slot,
                character_level: at,
                intelligence,
                source: source.trim().into(),
            },
        );
        finish_play(
            state,
            true,
            vec![format!(
                "Lurk level {slot}, character level {at}: learned {name} (power level {power_level}) using acquisition Intelligence {intelligence}. No PP, action or manifestation is granted. Source: {source}"
            )],
        )
    }

    pub fn require_lurk_augment_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> EngineResult<()> {
        if before.class_play.psionics.lurk_powers != after.class_play.psionics.lurk_powers {
            return Err(EngineError::rule_failure(
                "Ordinary editing cannot rewrite acquired Lurk powers; use native learning or a sourced historical correction",
            ));
        }
        if before.class_play.psionics.lurk_solid_strike
            != after.class_play.psionics.lurk_solid_strike
            || before.class_play.psionics.lurk_mental_assault
                != after.class_play.psionics.lurk_mental_assault
            || before.class_play.psionics.lurk_stygian != after.class_play.psionics.lurk_stygian
            || before.encounter_ledger.lurk_power_drain()
                != after.encounter_ledger.lurk_power_drain()
            || before.class_play.psionics.divine_mind_power_costs
                != after.class_play.psionics.divine_mind_power_costs
            || before.class_play.psionics.lurk_power_costs
                != after.class_play.psionics.lurk_power_costs
            || before.class_play.arcane.read_magic_ward_checks
                != after.class_play.arcane.read_magic_ward_checks
            || before.class_play.arcane.magical_inscriptions
                != after.class_play.arcane.magical_inscriptions
            || before.class_play.arcane.read_magic_readings
                != after.class_play.arcane.read_magic_readings
            || before.class_play.arcane.ghost_sound_listen_checks
                != after.class_play.arcane.ghost_sound_listen_checks
            || before.class_play.companions.dark_companion
                != after.class_play.companions.dark_companion
            || before.class_play.bard.bardic_knack_source
                != after.class_play.bard.bardic_knack_source
            || before.class_play.divine.spontaneous_domain_casting
                != after.class_play.divine.spontaneous_domain_casting
            || before.class_play.divine.spontaneous_domain_changes
                != after.class_play.divine.spontaneous_domain_changes
            || before.class_play.divine.cleric_faith_events
                != after.class_play.divine.cleric_faith_events
            || before.class_play.divine.cleric_war_weapon
                != after.class_play.divine.cleric_war_weapon
            || before.class_play.divine.cleric_war_history
                != after.class_play.divine.cleric_war_history
            || before.class_play.arcane.magic_domain_scrolls
                != after.class_play.arcane.magic_domain_scrolls
            || before.class_play.arcane.scroll_decipher_attempts
                != after.class_play.arcane.scroll_decipher_attempts
            || before.class_play.arcane.scroll_creator_readings
                != after.class_play.arcane.scroll_creator_readings
            || before.class_play.scene.barbarian_literacy
                != after.class_play.scene.barbarian_literacy
            || before.class_play.scene.ordinary_readings != after.class_play.scene.ordinary_readings
            || before.class_play.divine.cleric_polarity != after.class_play.divine.cleric_polarity
            || before.class_play.divine.cleric_preparation_kinds
                != after.class_play.divine.cleric_preparation_kinds
            || before.encounter_ledger.cleric_domain_slots_spent()
                != after.encounter_ledger.cleric_domain_slots_spent()
            || before.class_play.arcane.ghost_sounds != after.class_play.arcane.ghost_sounds
            || before.class_play.arcane.dancing_lights != after.class_play.arcane.dancing_lights
            || before.class_play.arcane.read_magic_sessions
                != after.class_play.arcane.read_magic_sessions
            || before.class_play.psionics.psionic_drain_choices
                != after.class_play.psionics.psionic_drain_choices
            || before.class_play.psionics.psionic_level_losses
                != after.class_play.psionics.psionic_level_losses
            || before.class_play.psionics.lurk_point_payments
                != after.class_play.psionics.lurk_point_payments
            || before.class_play.psionics.lurk_drained_points
                != after.class_play.psionics.lurk_drained_points
            || before.class_play.psionics.lurk_synaptic != after.class_play.psionics.lurk_synaptic
            || before.encounter_ledger.synaptic_blocks() != after.encounter_ledger.synaptic_blocks()
            || before.class_play.psionics.lurk_stunning != after.class_play.psionics.lurk_stunning
            || before.class_play.psionics.lurk_stuns != after.class_play.psionics.lurk_stuns
            || before.class_play.psionics.lurk_unfocusing
                != after.class_play.psionics.lurk_unfocusing
            || before.class_play.psionics.external_psionic_focus
                != after.class_play.psionics.external_psionic_focus
            || before.class_play.psionics.lurk_planar_attack
                != after.class_play.psionics.lurk_planar_attack
            || before.encounter_ledger.lurk_deceptive_strike()
                != after.encounter_ledger.lurk_deceptive_strike()
            || before.class_play.psionics.lurk_deceptive_defenses
                != after.class_play.psionics.lurk_deceptive_defenses
            || before.encounter_ledger.lurk_ignore_concealment()
                != after.encounter_ledger.lurk_ignore_concealment()
            || before.encounter_ledger.lurk_ghost_touch()
                != after.encounter_ledger.lurk_ghost_touch()
            || before.class_play.psionics.lurk_aligned_attack
                != after.class_play.psionics.lurk_aligned_attack
            || before.encounter_ledger.lurk_sneak_constructs()
                != after.encounter_ledger.lurk_sneak_constructs()
            || before.encounter_ledger.lurk_sneak_undead()
                != after.encounter_ledger.lurk_sneak_undead()
            || before.class_play.psionics.lurk_extra_sneak
                != after.class_play.psionics.lurk_extra_sneak
            || before.class_play.scene.resources.daily.get("lurk_augments")
                != after.class_play.scene.resources.daily.get("lurk_augments")
        {
            return Err(EngineError::rule_failure(
                "Ordinary editing cannot rewrite paid Lurk Augments or their daily expenditure; use native activation, next-attack consumption, ending or daily refresh",
            ));
        }
        Ok(())
    }

    pub fn end_lurk_solid_strike(
        &self,
        d: &CharacterDraft,
        reason: &str,
    ) -> EngineResult<PlayResult> {
        end_pending_lurk_augment_checked(
            d,
            reason,
            "Record why the pending Solid Strike ends",
            "No pending Solid Strike",
            |s| s.psionics.lurk_solid_strike.take(),
            |augment| {
                format!(
                    "Solid Strike ended: {reason}. Original {} PP, swift action and daily augment use remain spent; no attack or damage created.",
                    augment.power_points
                )
            },
        )
    }

    pub(crate) fn pay_lurk_augment(
        &self,
        d: &CharacterDraft,
        points: u32,
        minimum: u32,
        count: u32,
        source: &str,
    ) -> EngineResult<ClassPlay> {
        let level = d.level_in_class("Lurk");
        let max_slots = if level >= 18 {
            3
        } else if level >= 10 {
            2
        } else {
            1
        };
        if level == 0
            || self.lurk_augment_selection_level(d) < minimum
            || (count == 1 && points > level)
            || count == 0
            || count > max_slots
            || validate_source_text(source, 1000, "invalid source").is_err()
        {
            return Err(EngineError::rule_failure(
                "Require effective augment access, actual class-level combination slots, source and a legal single-augment PP expenditure",
            ));
        }
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        let state = &d.class_play;
        let ledger = &d.encounter_ledger;
        if crate::lurk_drain::stygian_active(state)
            || crate::lurk_drain::active(state, ledger)
            || lurk_ignore_concealment_active(state, ledger)
            || extra_sneak_dice(state) > 0
            || solid_strike_active(state)
            || mental_assault_active(state)
            || lurk_ghost_touch_active(state, ledger)
            || lurk_aligned_attack_active(state)
            || lurk_sneak_undead_active(state, ledger)
            || lurk_sneak_constructs_active(state, ledger)
            || lurk_deceptive_active(state, ledger)
            || lurk_planar_active(state)
            || lurk_unfocusing_active(state)
            || lurk_stunning_active(state)
            || lurk_synaptic_active(state)
        {
            return Err(EngineError::rule_failure(
                "Resolve the existing native Lurk augment before another activation; combined activation needs its own transaction",
            ));
        }
        let snapshot = evaluate_available_checked(self, d)?;
        if count > 1 {
            let manifester_level =
                u32::try_from(*snapshot.manifester_levels.get("Lurk").or_missing(
                    "Native Lurk manifester level unavailable for combined augmentation",
                )?)
                .map_err(|_| {
                    EngineError::rule_failure("Native Lurk manifester level cannot be negative")
                })?;
            if points > manifester_level {
                return Err(EngineError::rule_failure(
                    "Combined Lurk augment PP total exceeds this class's native manifester level; another class's ML cannot fund this cap",
                ));
            }
        }
        let intellect = *snapshot
            .stats
            .get("INT")
            .or_missing("Lurk Intelligence unavailable")?;
        let extra = if self.lurk_feat_active(d, "Lurk Augment, Extra") {
            3
        } else {
            0
        };
        let limit =
            (i64::from(level) + i64::from((intellect - 10).div_euclid(2)) + extra).max(0) as u64;
        let used = d
            .class_play
            .scene
            .resources
            .daily
            .get("lurk_augments")
            .copied()
            .unwrap_or(0);
        let after = used
            .checked_add(count)
            .or_overflow("Lurk Augment daily counter overflow")?;
        if u64::from(after) > limit {
            return Err(EngineError::rule_failure(
                "Insufficient daily Lurk Augment uses for the selected number of augments",
            ));
        }
        let mut next = d.class_play.clone();
        crate::reactive_actions::spend_swift(&mut next, &d.encounter_ledger)?;
        if points > 0 {
            let capacity = snapshot
                .power_points
                .values()
                .try_fold(0u32, |sum, value| sum.checked_add((*value).max(0) as u32))
                .or_overflow("PP capacity overflow")?;
            let reserve =
                next.psionics.psionic_reserve.as_ref().or_missing(
                    "Record the actual shared PP reserve before powering a Lurk augment",
                )?;
            if reserve.available > capacity {
                return Err(EngineError::rule_failure(
                    "Reconcile the PP reserve after capacity changed",
                ));
            }
            crate::lurk_drain::spend(
                &mut next,
                points,
                &format!("Lurk augment activation, {count} selections: {source}"),
            )?;
        }
        crate::psionic_focus::refresh(&mut next);
        next.scene
            .resources
            .daily
            .insert("lurk_augments".into(), after);
        Ok(next)
    }

    pub fn activate_lurk_solid_strike(
        &self,
        d: &CharacterDraft,
        points: u32,
        source: &str,
    ) -> EngineResult<PlayResult> {
        let mut state = self.pay_lurk_augment(d, points, 3, 1, source)?;
        let damage = 2i32
            .checked_add(
                i32::try_from(points)
                    .map_err(|_| EngineError::overflow("Solid Strike PP overflow"))?,
            )
            .or_overflow("Solid Strike damage overflow")?;
        let expires = checked_expiry(
            state.scene.encounter.seconds,
            6,
            "Solid Strike expiration overflow",
        )?;
        let activated_turn = state
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .map(|ledger| ledger.turn);
        state.psionics.lurk_solid_strike = Some(pcgen_core::class_play::LurkSolidStrike {
            activated_turn,
            started: state.scene.encounter.seconds,
            expires,
            power_points: points,
            damage,
            source: source.trim().into(),
        });
        finish_play(
            state,
            true,
            vec![format!(
                "Solid Strike activated: swift action, one daily augment use and {points} actual PP spent; +{damage} flat damage on the next native melee weapon attack before second {expires}. A miss wastes the use. Focus is not an activation requirement; spending the last PP can end maintained focus."
            )],
        )
    }

    pub fn rogue_opportunist(
        &self,
        d: &CharacterDraft,
        hit_id: &str,
        strike: &pcgen_core::tactics::MeleeStrike,
        immediate: bool,
        cover: bool,
        total_concealment: bool,
    ) -> EngineResult<PlayResult> {
        let snapshot = evaluate_available_checked(self, d)?;
        if !snapshot
            .active_abilities
            .iter()
            .any(|id| id == "rogue_special_ability_~_opportunist")
        {
            return Err(EngineError::rule_failure("Opportunist is not acquired"));
        }
        let hit = d
            .class_play
            .combat
            .tactics
            .incoming_weapon_hits
            .get(hit_id)
            .or_missing("Resolve the triggering melee hit's damage first")?;
        let round = d.class_play.scene.encounter.seconds / 6;
        if !immediate
            || d.class_play
                .combat
                .tactics
                .last_other_melee_damage
                .as_deref()
                != Some(hit_id)
            || hit.attacker == "self"
            || hit.target != strike.target
            || strike.target == "self"
            || hit.source != pcgen_core::tactics::PhysicalWeaponSource::Melee
            || hit.cancelled
            || !hit.resolved_damage.is_some_and(|damage| damage > 0)
            || hit.resolved_at != Some(d.class_play.scene.encounter.seconds)
        {
            return Err(EngineError::rule_failure(
                "Opportunist requires an immediate response to the latest damaging melee hit by another character against this opponent",
            ));
        }
        let tracked_turn = d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .map(|ledger| ledger.turn);
        let already_used = match (
            tracked_turn,
            d.class_play.combat.tactics.rogue_opportunist_turn,
        ) {
            (Some(current), Some(previous)) => current == previous,
            _ => d.class_play.combat.tactics.rogue_opportunist_round == Some(round),
        };
        if already_used {
            return Err(EngineError::rule_failure(
                "Opportunist has already been used this round, regardless of Combat Reflexes; advancing seconds does not refresh a tracked use",
            ));
        }
        let event = pcgen_core::tactics::OpportunityEvent {
            id: hit_id.into(),
            opponent: strike.target.clone(),
            movement: false,
            movement_protection: pcgen_core::tactics::MovementProtection::None,
            cover,
            total_concealment,
        };
        let mut working = d.clone();
        working.class_play = self.spend_opportunity(d, &event)?;
        working.class_play.combat.tactics.rogue_opportunist_round = Some(round);
        working.class_play.combat.tactics.rogue_opportunist_turn = tracked_turn;
        working.class_play.combat.tactics.last_other_melee_damage = None;
        let mut result = self.resolve_melee_attack_without_action(&working, strike)?;
        result.facts.push(
            "Opportunist consumed once this round and one shared opportunity attack; full melee bonus used. Combat Reflexes does not grant a second Opportunist use."
                .into(),
        );
        Ok(result)
    }

    pub fn queue_rogue_sneak_attack(
        &self,
        d: &CharacterDraft,
        r: RogueSneakAttack,
    ) -> EngineResult<PlayResult> {
        self.queue_rogue_sneak_attack_for_delivery(d, r, false)
    }

    pub fn queue_rogue_sneak_attack_for_delivery(
        &self,
        d: &CharacterDraft,
        r: RogueSneakAttack,
        ranged: bool,
    ) -> EngineResult<PlayResult> {
        let mut context = d.clone();
        if ranged && !self.lurk_ranged_delivery(d, &r.target) {
            context.class_play.psionics.lurk_extra_sneak = None;
            context.encounter_ledger.set_lurk_sneak_undead(None);
            context.encounter_ledger.set_lurk_sneak_constructs(None);
            context.encounter_ledger.set_lurk_deceptive_strike(None);
        }
        let count = native_sneak_dice(&context);
        if r.dice.len() != count as usize {
            return Err(EngineError::invalid_input(format!(
                "Supply exactly {count} currently available Sneak Attack d6 results: ordinary Rogue/Spellthief first, focused Lurk last"
            )));
        }
        if d.class_play.combat.tactics.rogue_sneak_attack.is_some() {
            return Err(EngineError::rule_failure(
                "Resolve or clear the pending Rogue Sneak Attack",
            ));
        }
        if sneak_damage_for_delivery(&context, &r, ranged)? == 0 {
            return Err(EngineError::rule_failure(
                "Sneak Attack requires denied Dexterity or a qualifying flank, visible reachable vitals, and a susceptible target without concealment",
            ));
        }
        let mut state = d.class_play.clone();
        state.combat.tactics.rogue_sneak_attack = Some(r);
        finish_play(
            state,
            true,
            vec![
                "Sneak Attack queued for the next native weapon attack, consumed on a miss or a different target. Actual delivery rechecks its qualifications; ranged precision requires a target within 30 feet and cannot qualify from flanking alone."
                    .into(),
            ],
        )
    }

    pub fn clear_rogue_sneak_attack(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        let mut state = d.class_play.clone();
        state.combat.tactics.rogue_sneak_attack = None;
        finish_play(
            state,
            true,
            vec!["Pending Rogue Sneak Attack cleared.".into()],
        )
    }

    pub(crate) fn resolve_crippling_strike(
        &self,
        d: &CharacterDraft,
        state: &mut ClassPlay,
        target: &str,
        sneak_damage: i64,
        actual_damage: i64,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        if sneak_damage <= 0 || actual_damage <= 0 {
            return Ok(());
        }
        let snapshot = evaluate_available_checked(self, d)?;
        if snapshot
            .active_abilities
            .iter()
            .any(|id| id == "rogue_special_ability_~_crippling_strike")
        {
            crate::ability_damage::apply(d, state, target, "STR", 2, facts)?;
            facts.push(
                "Acquired Crippling Strike: a damaging Rogue Sneak Attack inflicts 2 Strength damage; no separate saving throw."
                    .into(),
            );
        }
        Ok(())
    }
}
