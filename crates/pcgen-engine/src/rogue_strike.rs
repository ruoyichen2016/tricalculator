//! PHB Rogue Sneak Attack and Crippling Strike; native one-attack melee execution.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::{
    class_play::{BodyImmunity, ClassPlay, TargetPath},
    tactics::RogueSneakAttack,
};
pub(crate) fn native_sneak_dice(d: &CharacterDraft) -> u32 {
    let rogue = d.level_in_class("Rogue");
    (if rogue == 0 {
        0
    } else {
        1 + (rogue.min(20) - 1) / 2
    }) + crate::spellthief::sneak_attack_dice(d)
        + extra_sneak_dice(&d.class_play)
        + if crate::psionic_focus::focused(&d.class_play) {
            lurk_sneak_dice(d)
        } else {
            0
        }
}
pub(crate) fn extra_sneak_dice(state: &ClassPlay) -> u32 {
    state
        .psionics
        .lurk_extra_sneak
        .as_ref()
        .filter(|augment| {
            augment.expires > state.scene.encounter.seconds
                && augment.activated_turn.is_none_or(|turn| {
                    state
                        .combat
                        .tactics
                        .reactive_actions
                        .as_ref()
                        .is_some_and(|ledger| ledger.turn == turn)
                })
        })
        .map_or(0, |augment| augment.dice)
}
fn lurk_sneak_dice(d: &CharacterDraft) -> u32 {
    match d.level_in_class("Lurk") {
        0..=1 => 0,
        2..=6 => 1,
        7..=11 => 2,
        12..=16 => 3,
        _ => 4,
    }
}
pub(crate) fn lurk_learning_errors(d: &CharacterDraft) -> Vec<String> {
    let mut errors = Vec::new();
    let mut names = std::collections::BTreeSet::new();
    for (slot, record) in &d.class_play.psionics.lurk_powers {
        let frame = d.advancement.iter().find(|frame| {
            frame
                .lanes
                .iter()
                .any(|lane| lane.class_id.eq_ignore_ascii_case("Lurk") && lane.class_level == *slot)
        });
        let valid = *slot > 0
            && *slot <= 20
            && record.class_level == *slot
            && pcgen_core::lurk::power_level(&record.power) == Some(record.power_level)
            && record.power_level <= pcgen_core::lurk::maximum_power_level(*slot)
            && (1..=1000).contains(&record.intelligence)
            && record.intelligence >= 10 + record.power_level as i32
            && !record.source.trim().is_empty()
            && record.source.len() <= 1000
            && frame.is_some_and(|frame| frame.character_level == record.character_level);
        if !valid {
            errors.push(format!("Lurk power acquisition at class level {slot} lacks valid list, Intelligence, source or advancement-frame evidence"));
        }
        if !names.insert(record.power.trim().to_ascii_lowercase()) {
            errors.push(format!(
                "Lurk power {} is selected more than once",
                record.power
            ));
        }
    }
    errors
}
pub(crate) fn require_supported_lurk_delivery(d: &CharacterDraft) -> Result<(), String> {
    if crate::lurk_drain::stygian_active(&d.class_play)
        || crate::lurk_drain::active(&d.class_play)
        || lurk_synaptic_active(&d.class_play)
        || lurk_stunning_active(&d.class_play)
        || lurk_unfocusing_active(&d.class_play)
        || lurk_planar_active(&d.class_play)
        || lurk_deceptive_active(&d.class_play)
        || lurk_ignore_concealment_active(&d.class_play)
        || extra_sneak_dice(&d.class_play) > 0
        || solid_strike_active(&d.class_play)
        || mental_assault_active(&d.class_play)
        || lurk_aligned_attack_active(&d.class_play)
        || lurk_sneak_undead_active(&d.class_play)
        || lurk_sneak_constructs_active(&d.class_play)
    {
        return Err("A pending Lurk augment requires its supported native delivery; this independent touch attack needs its own augment damage rule. Resolve or explicitly end the pending effect first".into());
    }
    Ok(())
}
pub(crate) fn solid_strike_active(state: &ClassPlay) -> bool {
    state
        .psionics
        .lurk_solid_strike
        .as_ref()
        .is_some_and(|augment| {
            augment.expires > state.scene.encounter.seconds
                && augment.activated_turn.is_none_or(|turn| {
                    state
                        .combat
                        .tactics
                        .reactive_actions
                        .as_ref()
                        .is_some_and(|ledger| ledger.turn == turn)
                })
        })
}
pub(crate) fn mental_assault_active(state: &ClassPlay) -> bool {
    state
        .psionics
        .lurk_mental_assault
        .as_ref()
        .is_some_and(|augment| {
            augment.expires > state.scene.encounter.seconds
                && augment.activated_turn.is_none_or(|turn| {
                    state
                        .combat
                        .tactics
                        .reactive_actions
                        .as_ref()
                        .is_some_and(|ledger| ledger.turn == turn)
                })
        })
}
pub(crate) fn require_synaptic_access(state: &ClassPlay, target: &str) -> Result<(), String> {
    if state.psionics.synaptic_blocks.iter().any(|effect| {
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
        return Err("Synaptic Disconnect prevents new spells, powers, spell-like and psi-like abilities; supernatural and extraordinary abilities remain separate".into());
    }
    Ok(())
}
pub(crate) fn lurk_synaptic_active(state: &ClassPlay) -> bool {
    state.psionics.lurk_synaptic.as_ref().is_some_and(|a| {
        a.expires > state.scene.encounter.seconds
            && a.activated_turn.is_none_or(|turn| {
                state
                    .combat
                    .tactics
                    .reactive_actions
                    .as_ref()
                    .is_some_and(|ledger| ledger.turn == turn)
            })
    })
}
pub(crate) fn lurk_stunning_active(state: &ClassPlay) -> bool {
    state.psionics.lurk_stunning.as_ref().is_some_and(|a| {
        a.expires > state.scene.encounter.seconds
            && a.activated_turn.is_none_or(|turn| {
                state
                    .combat
                    .tactics
                    .reactive_actions
                    .as_ref()
                    .is_some_and(|ledger| ledger.turn == turn)
            })
    })
}
pub(crate) fn lurk_unfocusing_active(state: &ClassPlay) -> bool {
    state.psionics.lurk_unfocusing.as_ref().is_some_and(|a| {
        a.expires > state.scene.encounter.seconds
            && a.activated_turn.is_none_or(|turn| {
                state
                    .combat
                    .tactics
                    .reactive_actions
                    .as_ref()
                    .is_some_and(|ledger| ledger.turn == turn)
            })
    })
}
pub(crate) fn lurk_planar_active(state: &ClassPlay) -> bool {
    state.psionics.lurk_planar_attack.as_ref().is_some_and(|a| {
        a.expires > state.scene.encounter.seconds
            && a.activated_turn.is_none_or(|turn| {
                state
                    .combat
                    .tactics
                    .reactive_actions
                    .as_ref()
                    .is_some_and(|ledger| ledger.turn == turn)
            })
    })
}
pub(crate) fn lurk_deceptive_active(state: &ClassPlay) -> bool {
    state
        .psionics
        .lurk_deceptive_strike
        .as_ref()
        .is_some_and(|a| {
            a.expires > state.scene.encounter.seconds
                && a.activated_turn.is_none_or(|turn| {
                    state
                        .combat
                        .tactics
                        .reactive_actions
                        .as_ref()
                        .is_some_and(|ledger| ledger.turn == turn)
                })
        })
}
pub(crate) fn lurk_deceptive_denies(d: &CharacterDraft, target: &str) -> Result<bool, String> {
    if !lurk_deceptive_active(&d.class_play) {
        return Ok(false);
    }
    let defense = d
        .class_play
        .psionics
        .lurk_deceptive_defenses
        .get(target)
        .ok_or(
        "Record current target AC, dodge and effective Rogue-level evidence for Deceptive Strike",
    )?;
    let normal = d
        .class_play
        .combat
        .tactics
        .actors
        .get(target)
        .ok_or("Register target normal AC")?
        .armor_class;
    if defense.seconds != d.class_play.scene.encounter.seconds
        || defense.normal_ac != normal
        || defense.source.trim().is_empty()
    {
        return Err(
            "Deceptive Strike defense evidence is stale; record current target defenses".into(),
        );
    }
    Ok(!defense.uncanny_dodge
        || d.level_in_class("Lurk").saturating_sub(4) >= defense.effective_rogue_level)
}
pub(crate) fn lurk_deceptive_ac_delta(
    d: &CharacterDraft,
    target: &str,
    already_denied: bool,
) -> Result<i32, String> {
    if !lurk_deceptive_denies(d, target)?
        || already_denied
        || crate::combat::helpless(&d.class_play, target)
        || ["stunned", "blind", "blinded"]
            .iter()
            .any(|name| crate::combat::condition(&d.class_play, target, name))
    {
        return Ok(0);
    }
    let defense = &d.class_play.psionics.lurk_deceptive_defenses[target];
    let dex = (crate::necromancy::score(&d.class_play, target, "DEX")? - 10)
        .div_euclid(2)
        .max(0);
    Ok(-dex - defense.included_dodge)
}
pub(crate) fn lurk_ignore_concealment_active(state: &ClassPlay) -> bool {
    state
        .psionics
        .lurk_ignore_concealment
        .as_ref()
        .is_some_and(|augment| {
            augment.expires > state.scene.encounter.seconds
                && augment.activated_turn.is_none_or(|turn| {
                    state
                        .combat
                        .tactics
                        .reactive_actions
                        .as_ref()
                        .is_some_and(|ledger| ledger.turn == turn)
                })
        })
}
pub(crate) fn lurk_ghost_touch_active(state: &ClassPlay) -> bool {
    state
        .psionics
        .lurk_ghost_touch
        .as_ref()
        .is_some_and(|augment| {
            augment.expires > state.scene.encounter.seconds
                && augment.activated_turn.is_none_or(|turn| {
                    state
                        .combat
                        .tactics
                        .reactive_actions
                        .as_ref()
                        .is_some_and(|ledger| ledger.turn == turn)
                })
        })
}
pub(crate) fn lurk_aligned_attack_active(state: &ClassPlay) -> bool {
    state
        .psionics
        .lurk_aligned_attack
        .as_ref()
        .is_some_and(|augment| {
            augment.expires > state.scene.encounter.seconds
                && augment.activated_turn.is_none_or(|turn| {
                    state
                        .combat
                        .tactics
                        .reactive_actions
                        .as_ref()
                        .is_some_and(|ledger| ledger.turn == turn)
                })
        })
}
pub(crate) fn lurk_sneak_constructs_active(state: &ClassPlay) -> bool {
    state
        .psionics
        .lurk_sneak_constructs
        .as_ref()
        .is_some_and(|augment| {
            augment.expires > state.scene.encounter.seconds
                && augment.activated_turn.is_none_or(|turn| {
                    state
                        .combat
                        .tactics
                        .reactive_actions
                        .as_ref()
                        .is_some_and(|ledger| ledger.turn == turn)
                })
        })
}
pub(crate) fn lurk_sneak_undead_active(state: &ClassPlay) -> bool {
    state
        .psionics
        .lurk_sneak_undead
        .as_ref()
        .is_some_and(|augment| {
            augment.expires > state.scene.encounter.seconds
                && augment.activated_turn.is_none_or(|turn| {
                    state
                        .combat
                        .tactics
                        .reactive_actions
                        .as_ref()
                        .is_some_and(|ledger| ledger.turn == turn)
                })
        })
}
pub(crate) fn sneak_damage(d: &CharacterDraft, r: &RogueSneakAttack) -> Result<i64, String> {
    sneak_damage_for_delivery(d, r, false)
}
pub(crate) fn sneak_damage_for_delivery(
    d: &CharacterDraft,
    r: &RogueSneakAttack,
    ranged: bool,
) -> Result<i64, String> {
    if ranged {
        let origin = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        let target = d
            .class_play
            .scene
            .actors
            .get(&r.target)
            .ok_or("Register precision target")?;
        if crate::targeting::distance(origin, target) > 30 {
            return Ok(0);
        }
    }
    let level = d.level_in_class("Rogue");
    let spellthief = d.level_in_class("Spellthief");
    let lurk = lurk_sneak_dice(d);
    if level == 0 && spellthief == 0 && lurk == 0 && extra_sneak_dice(&d.class_play) == 0 {
        return Err(
            "Native Sneak Attack requires Rogue, Spellthief or Lurk precision levels".into(),
        );
    }
    let ordinary = (if level == 0 {
        0
    } else {
        1 + (level.min(20) - 1) / 2
    }) + crate::spellthief::sneak_attack_dice(d)
        + extra_sneak_dice(&d.class_play);
    let maximum = ordinary + lurk;
    if r.dice.len() != ordinary as usize && r.dice.len() != maximum as usize
        || r.dice.iter().any(|die| !(1..=6).contains(die))
    {
        return Err("Sneak Attack dice must retain their combined ordinary-first, Lurk-last source allocation".into());
    }
    let target = d
        .class_play
        .scene
        .actors
        .get(&r.target)
        .ok_or("Register the Sneak Attack target")?;
    let invisible = if ranged {
        crate::ninja_ghost::invisible_ranged_terms(d, &r.target)?.2
    } else {
        crate::ninja_ghost::invisible_melee_terms(d, &r.target)?.2
    };
    let denied = lurk_deceptive_denies(d, &r.target)?
        || r.denied_dexterity
        || invisible
        || !ranged && crate::feature_resolution::feint_applies(d, &r.target)
        || target.unconscious
        || crate::confusion_movement::running_denies_dex(&d.class_play, &r.target)
        || ["helpless", "paralyzed", "stunned", "blind", "blinded"]
            .iter()
            .any(|name| crate::combat::condition(&d.class_play, &r.target, name));
    let undead_exception = lurk_sneak_undead_active(&d.class_play)
        && target.body == pcgen_core::class_play::TargetBody::Undead
        && target.creature_type.eq_ignore_ascii_case("undead")
        && !target.dead;
    let construct_exception = lurk_sneak_constructs_active(&d.class_play)
        && matches!(
            target.body,
            pcgen_core::class_play::TargetBody::Construct
                | pcgen_core::class_play::TargetBody::LivingConstruct
        )
        && target.creature_type.eq_ignore_ascii_case("construct")
        && !target.dead;
    let immune = if undead_exception || construct_exception {
        d.class_play
            .combat
            .combat_state
            .immunities
            .get(&r.target)
            .is_some_and(|immunities| {
                immunities.contains(&BodyImmunity::CriticalHits)
                    || immunities.contains(&BodyImmunity::PrecisionDamage)
            })
            || crate::spirit_form::incorporeal(&d.class_play, &r.target)
                && !crate::ninja_ghost::strike_active(&d.class_play)
    } else {
        crate::combat::precision_damage_immune(&d.class_play, &r.target)
    };
    let blindsight = crate::scout::attack_blindsight(d, &r.target);
    let phantom_flank = !ranged
        && d.class_play
            .combat
            .tactics
            .next_melee_flank
            .as_ref()
            .is_some_and(|flank| flank.target == r.target && flank.phantom_threat_effect.is_some());
    if phantom_flank {
        crate::swashbuckler::melee_flank_delta(d, &r.target)?;
    }
    if immune
        || ranged && crate::spirit_form::incorporeal(&d.class_play, &r.target)
        || !denied && (ranged || !r.qualifying_flank) && !phantom_flank
        || !r.discernible_anatomy
        || !r.vitals_reachable
        || (r.target_has_concealment || crate::combat::blinded(&d.class_play, "self"))
            && !blindsight
        || !(target.path == TargetPath::Clear || blindsight && target.path == TargetPath::Obscured)
    {
        return Ok(0);
    }
    let usable = if crate::psionic_focus::focused(&d.class_play) {
        r.dice.len()
    } else {
        ordinary as usize
    };
    Ok(r.dice.iter().take(usable).map(|die| i64::from(*die)).sum())
}
impl Engine {
    pub fn prepare_lurk_synaptic(
        &self,
        d: &CharacterDraft,
        target: &str,
        die: u32,
        source: &str,
    ) -> Result<PlayResult, String> {
        if !lurk_synaptic_active(&d.class_play)
            || !(1..=20).contains(&die)
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err(
                "Activate Synaptic Disconnect and record an actual target Will d20 and source"
                    .into(),
            );
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or("Register target")?;
        if actor.dead || actor.body == pcgen_core::class_play::TargetBody::Object {
            return Err("Synaptic Disconnect targets a surviving creature".into());
        }
        let mut state = d.class_play.clone();
        state
            .psionics
            .lurk_synaptic
            .as_mut()
            .ok_or("No pending Synaptic Disconnect")?
            .save = Some(pcgen_core::class_play::LurkUnfocusingSave {
            target: target.into(),
            seconds: state.scene.encounter.seconds,
            die,
            source: source.trim().into(),
        });
        crate::feature_resolution::finish(state,true,vec![format!("Synaptic Disconnect target {target}: Will d20 {die} recorded. No attack, save resolution or payment. Source: {source}")])
    }
    pub fn end_lurk_synaptic(
        &self,
        d: &CharacterDraft,
        reason: &str,
    ) -> Result<PlayResult, String> {
        if reason.trim().is_empty() || reason.len() > 1000 {
            return Err("Record why the pending Synaptic Disconnect ends".into());
        }
        let mut state = d.class_play.clone();
        state
            .psionics
            .lurk_synaptic
            .take()
            .ok_or("No pending Synaptic Disconnect")?;
        crate::feature_resolution::finish(state,true,vec![format!("Pending Synaptic Disconnect ended: {reason}. No action, daily use or PP refunded; applied blocks retain their durations.")])
    }

    pub fn prepare_lurk_stunning(
        &self,
        d: &CharacterDraft,
        target: &str,
        die: u32,
        source: &str,
    ) -> Result<PlayResult, String> {
        if !lurk_stunning_active(&d.class_play)
            || !(1..=20).contains(&die)
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err(
                "Activate Stunning Attack and record an actual target Fortitude d20 and source"
                    .into(),
            );
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or("Register target")?;
        if actor.dead || actor.body == pcgen_core::class_play::TargetBody::Object {
            return Err("Stunning Attack targets a surviving creature".into());
        }
        let mut state = d.class_play.clone();
        state
            .psionics
            .lurk_stunning
            .as_mut()
            .ok_or("No pending Stunning Attack")?
            .save = Some(pcgen_core::class_play::LurkStunningSave {
            target: target.into(),
            seconds: state.scene.encounter.seconds,
            die,
            source: source.trim().into(),
        });
        crate::feature_resolution::finish(state,true,vec![format!("Stunning Attack target {target}: Fortitude d20 {die} recorded. No attack, save resolution or new payment. Source: {source}")])
    }
    pub fn end_lurk_stunning(
        &self,
        d: &CharacterDraft,
        reason: &str,
    ) -> Result<PlayResult, String> {
        if reason.trim().is_empty() || reason.len() > 1000 {
            return Err("Record why Stunning Attack ends".into());
        }
        let mut state = d.class_play.clone();
        state
            .psionics
            .lurk_stunning
            .take()
            .ok_or("No pending Stunning Attack")?;
        crate::feature_resolution::finish(
            state,
            true,
            vec![format!(
                "Stunning Attack ended: {reason}. No action, daily use or PP refunded."
            )],
        )
    }

    pub fn prepare_lurk_unfocusing(
        &self,
        d: &CharacterDraft,
        target: &str,
        die: u32,
        focused: bool,
        source: &str,
    ) -> Result<PlayResult, String> {
        if !lurk_unfocusing_active(&d.class_play)
            || !(1..=20).contains(&die)
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err("Activate Unfocusing Strike and record an actual target Will d20 and current focus evidence source".into());
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or("Register target")?;
        if actor.dead || actor.body == pcgen_core::class_play::TargetBody::Object {
            return Err("Unfocusing Strike targets a surviving creature".into());
        }
        if target == "self" && focused != crate::psionic_focus::focused(&d.class_play) {
            return Err("Self focus evidence must match actual native focus".into());
        }
        let mut state = d.class_play.clone();
        crate::psionic_focus::refresh(&mut state);
        if target != "self" {
            let record=state.psionics.external_psionic_focus.get(target).ok_or("Reconcile the actual external target PP reserve and focus before preparing Unfocusing Strike")?;
            if record.seconds != state.scene.encounter.seconds
                || record.focused != focused
                || record.available.is_none()
                || focused && record.available == Some(0)
            {
                return Err("Refresh the actual external PP/focus evidence; preparing a save cannot grant or restore focus".into());
            }
        }
        state
            .psionics
            .lurk_unfocusing
            .as_mut()
            .ok_or("No pending Unfocusing Strike")?
            .save = Some(pcgen_core::class_play::LurkUnfocusingSave {
            target: target.into(),
            seconds: state.scene.encounter.seconds,
            die,
            source: source.trim().into(),
        });
        crate::feature_resolution::finish(state,true,vec![format!("Unfocusing Strike target {target}: actual focus {focused}, Will d20 {die} recorded with source {source}. No save resolved, focus gained, damage or action spent.")])
    }
    pub fn end_lurk_unfocusing(
        &self,
        d: &CharacterDraft,
        reason: &str,
    ) -> Result<PlayResult, String> {
        if reason.trim().is_empty() || reason.len() > 1000 {
            return Err("Record why Unfocusing Strike ends".into());
        }
        let mut state = d.class_play.clone();
        state
            .psionics
            .lurk_unfocusing
            .take()
            .ok_or("No pending Unfocusing Strike")?;
        crate::feature_resolution::finish(
            state,
            true,
            vec![format!(
                "Unfocusing Strike ended: {reason}. No action, daily use or PP refunded."
            )],
        )
    }

    pub fn record_lurk_planar_roll(
        &self,
        d: &CharacterDraft,
        target: &str,
        alignment: &str,
        dice: Vec<u32>,
        source: &str,
    ) -> Result<PlayResult, String> {
        if !lurk_planar_active(&d.class_play) {
            return Err("Activate Planar Attack before recording its target and dice".into());
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or("Register the Planar Attack target")?;
        if actor.dead
            || actor.body == pcgen_core::class_play::TargetBody::Object
            || !matches!(alignment, "good" | "evil" | "neutral")
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err(
                "Record a surviving creature, actual good/evil/neutral alignment and source".into(),
            );
        }
        if d.class_play
            .scene
            .actor_evil
            .get(target)
            .is_some_and(|evil| *evil != (alignment == "evil"))
        {
            return Err("Reconcile conflicting recorded target evil alignment first".into());
        }
        let augment = d
            .class_play
            .psionics
            .lurk_planar_attack
            .as_ref()
            .ok_or("Planar Attack unavailable")?;
        let count = if augment.alignment == alignment {
            2 + augment.power_points
        } else {
            0
        };
        if dice.len() != count as usize || dice.iter().any(|die| !(1..=6).contains(die)) {
            return Err(format!(
                "Supply exactly {count} Planar Attack d6 results for this target alignment"
            ));
        }
        let mut state = d.class_play.clone();
        state
            .psionics
            .lurk_planar_attack
            .as_mut()
            .ok_or("Planar Attack unavailable")?
            .roll = Some(pcgen_core::class_play::LurkPlanarRoll {
            target: target.into(),
            seconds: state.scene.encounter.seconds,
            alignment: alignment.into(),
            dice,
            source: source.trim().into(),
        });
        crate::feature_resolution::finish(state,true,vec![format!("Planar Attack target/dice recorded for {target}: {alignment}, {count} dice. No attack, damage or additional payment. Source: {source}")])
    }
    pub fn end_lurk_planar(&self, d: &CharacterDraft, reason: &str) -> Result<PlayResult, String> {
        if reason.trim().is_empty() || reason.len() > 1000 {
            return Err("Record why Planar Attack ends".into());
        }
        let mut state = d.class_play.clone();
        state
            .psionics
            .lurk_planar_attack
            .take()
            .ok_or("No pending Planar Attack")?;
        crate::feature_resolution::finish(
            state,
            true,
            vec![format!(
                "Planar Attack ended: {reason}. No action, daily use or PP refunded."
            )],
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
    ) -> Result<PlayResult, String> {
        if target == "self"
            || !d.class_play.scene.actors.contains_key(target)
            || !(0..=100).contains(&dodge)
            || rogue > 1000
            || (!uncanny && rogue != 0)
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err("Record a registered target, included dodge bonus, actual Uncanny Dodge/effective Rogue level and source".into());
        }
        let normal_ac = d
            .class_play
            .combat
            .tactics
            .actors
            .get(target)
            .ok_or("Register target normal AC")?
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
        crate::feature_resolution::finish(state,true,vec![format!("Deceptive Strike defense evidence for {target}: normal AC {normal_ac}, included dodge {dodge}, Uncanny Dodge {uncanny}, effective Rogue level {rogue}. No action, attack, denial or augment granted. Source: {source}")])
    }
    pub fn end_lurk_deceptive(
        &self,
        d: &CharacterDraft,
        reason: &str,
    ) -> Result<PlayResult, String> {
        if reason.trim().is_empty() || reason.len() > 1000 {
            return Err("Record why Deceptive Strike ends".into());
        }
        let mut state = d.class_play.clone();
        state
            .psionics
            .lurk_deceptive_strike
            .take()
            .ok_or("No pending Deceptive Strike")?;
        crate::feature_resolution::finish(
            state,
            true,
            vec![format!(
                "Lurk Deceptive Strike ended: {reason}. No resource or action refunded."
            )],
        )
    }
    pub fn end_lurk_ignore_concealment(
        &self,
        d: &CharacterDraft,
        reason: &str,
    ) -> Result<PlayResult, String> {
        if reason.trim().is_empty() || reason.len() > 1000 {
            return Err("Record why Ignore Concealment ends".into());
        }
        let mut state = d.class_play.clone();
        state
            .psionics
            .lurk_ignore_concealment
            .take()
            .ok_or("No pending Ignore Concealment")?;
        crate::feature_resolution::finish(
            state,
            true,
            vec![format!(
                "Lurk Ignore Concealment ended: {reason}. No action, daily use or PP is refunded."
            )],
        )
    }
    pub fn end_lurk_precision_exception(
        &self,
        d: &CharacterDraft,
        constructs: bool,
        reason: &str,
    ) -> Result<PlayResult, String> {
        if reason.trim().is_empty() || reason.len() > 1000 {
            return Err("Record why the pending precision exception ends".into());
        }
        let mut state = d.class_play.clone();
        let name = if constructs {
            state
                .psionics
                .lurk_sneak_constructs
                .take()
                .ok_or("No pending Sneak Attack Constructs")?;
            "Sneak Attack Constructs"
        } else {
            state
                .psionics
                .lurk_sneak_undead
                .take()
                .ok_or("No pending Sneak Attack Undead")?;
            "Sneak Attack Undead"
        };
        crate::feature_resolution::finish(state,true,vec![format!("Lurk {name} ended: {reason}. Its swift action and daily use remain spent; no attack, damage or refund created.")])
    }
    pub fn end_lurk_extra_sneak(
        &self,
        d: &CharacterDraft,
        reason: &str,
    ) -> Result<PlayResult, String> {
        if reason.trim().is_empty() || reason.len() > 1000 {
            return Err("Record the actual reason Additional Sneak Attack ends".into());
        }
        let mut state = d.class_play.clone();
        let augment = state
            .psionics
            .lurk_extra_sneak
            .take()
            .ok_or("No pending Additional Sneak Attack")?;
        crate::feature_resolution::finish(state,true,vec![format!("Additional Sneak Attack ended: {reason}. Its {} PP, swift action and daily use remain spent; no attack, damage or refund created.",augment.power_points)])
    }
    pub fn end_lurk_aligned_attack(
        &self,
        d: &CharacterDraft,
        reason: &str,
    ) -> Result<PlayResult, String> {
        if reason.trim().is_empty() || reason.len() > 1000 {
            return Err("Record the actual reason Aligned Attack ends".into());
        }
        let mut state = d.class_play.clone();
        let augment = state
            .psionics
            .lurk_aligned_attack
            .take()
            .ok_or("No pending Aligned Attack")?;
        crate::feature_resolution::finish(state,true,vec![format!("Lurk Aligned Attack ({}) ended: {reason}. Its swift action and daily use remain spent; no attack or refund created.",augment.alignment)])
    }
    pub fn activate_lurk_augments(
        &self,
        d: &CharacterDraft,
        selection: &pcgen_core::lurk::AugmentSelection,
        source: &str,
    ) -> Result<PlayResult, String> {
        let count = u32::from(selection.solid_points.is_some())
            + u32::from(selection.mental_assault.is_some())
            + u32::from(selection.ignore_concealment)
            + u32::from(selection.ghost_touch)
            + u32::from(selection.aligned_attack.is_some());
        let count = count
            + u32::from(selection.stygian_points.is_some())
            + u32::from(selection.power_drain.is_some())
            + u32::from(selection.synaptic_points.is_some())
            + u32::from(selection.stunning_points.is_some())
            + u32::from(selection.unfocusing_points.is_some())
            + u32::from(selection.planar_attack.is_some())
            + u32::from(selection.deceptive_strike)
            + u32::from(selection.sneak_attack_constructs)
            + u32::from(selection.sneak_attack_undead)
            + u32::from(selection.additional_sneak_points.is_some());
        let aligned = if let Some(chosen) = &selection.aligned_attack {
            let chosen = chosen.to_ascii_lowercase();
            let owner = d.alignment.to_ascii_uppercase();
            let permitted = match owner.as_str() {
                "LG" | "NG" | "CG" | "LAWFUL GOOD" | "NEUTRAL GOOD" | "CHAOTIC GOOD" => {
                    chosen == "good"
                }
                "LE" | "NE" | "CE" | "LAWFUL EVIL" | "NEUTRAL EVIL" | "CHAOTIC EVIL" => {
                    chosen == "evil"
                }
                "LN" | "N" | "TN" | "NN" | "CN" | "LAWFUL NEUTRAL" | "TRUE NEUTRAL"
                | "CHAOTIC NEUTRAL" => chosen == "good" || chosen == "evil",
                _ => false,
            };
            if !permitted {
                return Err("Aligned Attack must match a good/evil Lurk's alignment; a neutral Lurk chooses good or evil".into());
            }
            Some(chosen)
        } else {
            None
        };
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
            return Err("Each individual Lurk augment is capped at actual Lurk class level, even in a combined activation".into());
        }
        let mut minimum = 1;
        let mut points = 0u32;
        if let Some(spent) = selection.stygian_points {
            if spent % 4 != 0 {
                return Err(
                    "Stygian Weapon duration enhancement requires complete four-PP increments"
                        .into(),
                );
            }
            minimum = minimum.max(14);
            points = points
                .checked_add(spent)
                .ok_or("Stygian PP total overflow")?;
        }
        if let Some(greater) = selection.power_drain {
            minimum = minimum.max(if greater { 20 } else { 11 });
        }
        if let Some(spent) = selection.synaptic_points {
            if spent % 2 != 0 {
                return Err("Synaptic Disconnect requires complete two-PP increments".into());
            }
            minimum = minimum.max(17);
            points = points.checked_add(spent).ok_or("Augment PP overflow")?;
        }
        if let Some(spent) = selection.stunning_points {
            if spent % 2 != 0 {
                return Err("Stunning Attack requires complete two-PP increments".into());
            }
            minimum = minimum.max(3);
            points = points.checked_add(spent).ok_or("Augment PP overflow")?;
        }
        if let Some(spent) = selection.unfocusing_points {
            if spent % 2 != 0 {
                return Err("Unfocusing Strike requires complete two-PP increments".into());
            }
            points = points.checked_add(spent).ok_or("Augment PP overflow")?;
        }
        if let Some(spent) = selection.additional_sneak_points {
            if spent % 2 != 0 {
                return Err("Additional Sneak Attack requires complete two-PP increments".into());
            }
            points = points.checked_add(spent).ok_or("Augment PP overflow")?;
        }
        if let Some(spent) = selection.solid_points {
            minimum = minimum.max(3);
            points = points.checked_add(spent).ok_or("Augment PP overflow")?;
        }
        let mental = if let Some((spent, ability)) = &selection.mental_assault {
            let ability = ability.to_ascii_uppercase();
            if spent % 2 != 0 || !["INT", "WIS"].contains(&ability.as_str()) {
                return Err(
                    "Mental Assault requires complete two-PP increments and INT or WIS".into(),
                );
            }
            minimum = minimum.max(5);
            points = points.checked_add(*spent).ok_or("Augment PP overflow")?;
            Some((*spent, ability))
        } else {
            None
        };
        if let Some((spent, alignment)) = &selection.planar_attack {
            if !matches!(alignment.as_str(), "good" | "evil") {
                return Err("Choose good or evil creatures for Planar Attack at activation".into());
            }
            minimum = minimum.max(17);
            points = points
                .checked_add(*spent)
                .ok_or("Planar Attack PP overflow")?;
        }
        if selection.deceptive_strike {
            minimum = minimum.max(8);
        }
        if selection.ignore_concealment {
            minimum = minimum.max(5);
        }
        if selection.ghost_touch {
            minimum = minimum.max(11);
        }
        if aligned.is_some() {
            minimum = minimum.max(11);
        }
        if selection.sneak_attack_undead {
            minimum = minimum.max(8);
        }
        if selection.sneak_attack_constructs {
            minimum = minimum.max(14);
        }
        let mut state = self.pay_lurk_augment(d, points, minimum, count, source)?;
        let expires = state
            .scene
            .encounter
            .seconds
            .checked_add(6)
            .ok_or("Augment expiry overflow")?;
        let activated_turn = state
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .map(|turn| turn.turn);
        if let Some(spent) = selection.stygian_points {
            state.psionics.lurk_stygian = Some(pcgen_core::class_play::LurkStygian {
                activated_turn: activated_turn
                    .ok_or("Stygian Weapon requires actual turn tracking")?,
                expires,
                power_points: spent,
                source: source.trim().into(),
                impact: None,
            });
        }
        if let Some(greater) = selection.power_drain {
            state.psionics.lurk_power_drain = Some(pcgen_core::class_play::LurkPowerDrain {
                activated_turn: activated_turn
                    .ok_or("Power Drain requires actual turn tracking")?,
                expires,
                greater,
                source: source.trim().into(),
            });
        }
        if let Some(spent) = selection.synaptic_points {
            state.psionics.lurk_synaptic = Some(pcgen_core::class_play::LurkSynaptic {
                activated_turn,
                expires,
                power_points: spent,
                source: source.trim().into(),
                save: None,
            });
        }
        if let Some(spent) = selection.stunning_points {
            state.psionics.lurk_stunning = Some(pcgen_core::class_play::LurkStunning {
                activated_turn,
                expires,
                power_points: spent,
                source: source.trim().into(),
                save: None,
            });
        }
        if let Some(spent) = selection.unfocusing_points {
            state.psionics.lurk_unfocusing = Some(pcgen_core::class_play::LurkUnfocusing {
                activated_turn,
                expires,
                power_points: spent,
                source: source.trim().into(),
                save: None,
            });
        }
        if let Some(spent) = selection.additional_sneak_points {
            state.psionics.lurk_extra_sneak = Some(pcgen_core::class_play::LurkExtraSneak {
                activated_turn,
                expires,
                power_points: spent,
                dice: 1 + spent / 2,
                source: source.trim().into(),
            });
        }
        if let Some(spent) = selection.solid_points {
            let damage = 2i32
                .checked_add(i32::try_from(spent).map_err(|_| "Solid Strike PP overflow")?)
                .ok_or("Solid Strike damage overflow")?;
            state.psionics.lurk_solid_strike = Some(pcgen_core::class_play::LurkSolidStrike {
                activated_turn,
                started: state.scene.encounter.seconds,
                expires,
                power_points: spent,
                damage,
                source: source.trim().into(),
            });
        }
        if let Some((spent, ability)) = mental {
            state.psionics.lurk_mental_assault = Some(pcgen_core::class_play::LurkMentalAssault {
                activated_turn,
                expires,
                power_points: spent,
                ability,
                damage: 2 + spent / 2,
                source: source.trim().into(),
            });
        }
        if let Some((spent, alignment)) = &selection.planar_attack {
            state.psionics.lurk_planar_attack = Some(pcgen_core::class_play::LurkPlanarAttack {
                activated_turn,
                expires,
                power_points: *spent,
                alignment: alignment.clone(),
                source: source.trim().into(),
                roll: None,
            });
        }
        if selection.deceptive_strike {
            state.psionics.lurk_deceptive_strike =
                Some(pcgen_core::class_play::LurkDeceptiveStrike {
                    activated_turn,
                    expires,
                    source: source.trim().into(),
                });
        }
        if selection.ignore_concealment {
            state.psionics.lurk_ignore_concealment =
                Some(pcgen_core::class_play::LurkIgnoreConcealment {
                    activated_turn,
                    expires,
                    source: source.trim().into(),
                });
        }
        if selection.ghost_touch {
            state.psionics.lurk_ghost_touch = Some(pcgen_core::class_play::LurkGhostTouch {
                activated_turn,
                expires,
                source: source.trim().into(),
            });
        }
        if let Some(alignment) = aligned {
            state.psionics.lurk_aligned_attack = Some(pcgen_core::class_play::LurkAlignedAttack {
                activated_turn,
                expires,
                alignment,
                owner_alignment: d.alignment.clone(),
                source: source.trim().into(),
            });
        }
        if selection.sneak_attack_constructs {
            state.psionics.lurk_sneak_constructs =
                Some(pcgen_core::class_play::LurkSneakConstructs {
                    activated_turn,
                    expires,
                    source: source.trim().into(),
                });
        }
        if selection.sneak_attack_undead {
            state.psionics.lurk_sneak_undead = Some(pcgen_core::class_play::LurkSneakUndead {
                activated_turn,
                expires,
                source: source.trim().into(),
            });
        }
        crate::feature_resolution::finish(state,true,vec![format!("Activated {count} distinct supported Lurk augments in one swift action: {count} daily uses and {points} total PP spent. All selected effects share the next attack and original expiry {expires}; a miss refunds none. Source: {source}")])
    }
    pub fn end_lurk_ghost_touch(
        &self,
        d: &CharacterDraft,
        reason: &str,
    ) -> Result<PlayResult, String> {
        if reason.trim().is_empty() || reason.len() > 1000 {
            return Err("Record the actual reason Lurk Ghost Touch ends".into());
        }
        let mut state = d.class_play.clone();
        state
            .psionics
            .lurk_ghost_touch
            .take()
            .ok_or("No pending Lurk Ghost Touch")?;
        crate::feature_resolution::finish(state,true,vec![format!("Lurk Ghost Touch ended: {reason}. The swift action and daily augment use remain spent; no attack, damage or refund created.")])
    }
    pub fn activate_lurk_ghost_touch(
        &self,
        d: &CharacterDraft,
        source: &str,
    ) -> Result<PlayResult, String> {
        let mut state = self.pay_lurk_augment(d, 0, 11, 1, source)?;
        let expires = state
            .scene
            .encounter
            .seconds
            .checked_add(6)
            .ok_or("Ghost Touch expiration overflow")?;
        state.psionics.lurk_ghost_touch = Some(pcgen_core::class_play::LurkGhostTouch {
            activated_turn: state
                .combat
                .tactics
                .reactive_actions
                .as_ref()
                .map(|turn| turn.turn),
            expires,
            source: source.trim().into(),
        });
        crate::feature_resolution::finish(state,true,vec![format!("Lurk Ghost Touch activated: one swift action and daily augment use, no PP expenditure. Next supported melee weapon attack gains ghost touch until second {expires} or the next own turn. Ordinary concealment, critical immunity and precision immunity remain.")])
    }
    pub fn activate_lurk_solid_and_mental(
        &self,
        d: &CharacterDraft,
        solid_points: u32,
        mental_points: u32,
        ability: &str,
        source: &str,
    ) -> Result<PlayResult, String> {
        let ability = ability.to_ascii_uppercase();
        if !["INT", "WIS"].contains(&ability.as_str()) || !mental_points.is_multiple_of(2) {
            return Err("Choose INT or WIS and complete two-PP Mental Assault increments".into());
        }
        if solid_points > d.level_in_class("Lurk") || mental_points > d.level_in_class("Lurk") {
            return Err("Each combined augment is capped at actual Lurk class level".into());
        }
        let points = solid_points
            .checked_add(mental_points)
            .ok_or("Combined augment PP overflow")?;
        let mut state = self.pay_lurk_augment(d, points, 10, 2, source)?;
        let expires = state
            .scene
            .encounter
            .seconds
            .checked_add(6)
            .ok_or("Augment expiration overflow")?;
        let activated_turn = state
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .map(|ledger| ledger.turn);
        let solid_damage = 2i32
            .checked_add(i32::try_from(solid_points).map_err(|_| "Solid Strike PP overflow")?)
            .ok_or("Solid Strike damage overflow")?;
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
        crate::feature_resolution::finish(state,true,vec![format!("Solid Strike and Mental Assault activated together: one swift action, two daily augment uses, {points} total PP ({solid_points}/{mental_points}). Both share the next attack and original round interval; no duplicate action or refund. Chosen ability {ability}. Source: {source}")])
    }
    pub fn end_lurk_mental_assault(
        &self,
        d: &CharacterDraft,
        reason: &str,
    ) -> Result<PlayResult, String> {
        if reason.trim().is_empty() || reason.len() > 1000 {
            return Err("Record the actual reason Mental Assault ends".into());
        }
        let mut state = d.class_play.clone();
        let augment = state
            .psionics
            .lurk_mental_assault
            .take()
            .ok_or("No pending Mental Assault")?;
        crate::feature_resolution::finish(state,true,vec![format!("Mental Assault ended: {reason}; original {} PP, swift action and daily use remain spent. No attack or ability damage created.",augment.power_points)])
    }
    pub fn activate_lurk_mental_assault(
        &self,
        d: &CharacterDraft,
        points: u32,
        ability: &str,
        source: &str,
    ) -> Result<PlayResult, String> {
        let ability = ability.to_ascii_uppercase();
        if !["INT", "WIS"].contains(&ability.as_str()) || !points.is_multiple_of(2) {
            return Err("Mental Assault chooses INT or WIS at activation and uses complete two-PP augmentation increments".into());
        }
        let mut state = self.pay_lurk_augment(d, points, 5, 1, source)?;
        let expires = state
            .scene
            .encounter
            .seconds
            .checked_add(6)
            .ok_or("Mental Assault expiration overflow")?;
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
        crate::feature_resolution::finish(state,true,vec![format!("Mental Assault: swift action, one augment use and {points} PP spent. Next supported melee hit deals {damage} {ability} damage; ability chosen now. Expires at second {expires} or next own turn; a miss wastes the benefit.")])
    }
    pub fn learn_lurk_power(
        &self,
        d: &CharacterDraft,
        slot: u32,
        power: &str,
        intelligence: i32,
        source: &str,
        historical_confirmed: bool,
    ) -> Result<PlayResult, String> {
        let errors = lurk_learning_errors(d);
        if !errors.is_empty() {
            return Err(errors.join("; "));
        }
        if slot == 0
            || slot > 20
            || slot > d.level_in_class("Lurk")
            || d.class_play.psionics.lurk_powers.contains_key(&slot)
            || source.trim().is_empty()
            || source.len() > 1000
            || !(1..=1000).contains(&intelligence)
        {
            return Err("Choose an acquired unfilled Lurk learning level, bounded acquisition Intelligence and source".into());
        }
        let (name, power_level) = pcgen_core::lurk::power_catalog()
            .find(|(name, _)| name.eq_ignore_ascii_case(power.trim()))
            .ok_or("Select a power on the printed native Lurk list")?;
        if power_level > pcgen_core::lurk::maximum_power_level(slot)
            || intelligence < 10 + power_level as i32
        {
            return Err(
                "The power exceeds the level or Intelligence available at this Lurk acquisition"
                    .into(),
            );
        }
        if d.class_play
            .psionics
            .lurk_powers
            .values()
            .any(|record| record.power.eq_ignore_ascii_case(name))
        {
            return Err(
                "This Lurk power is already known; normal class learning cannot select it twice"
                    .into(),
            );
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
            .ok_or("Lurk acquisition frame unavailable")?;
        if at == d.total_level() {
            let snapshot = self.evaluate(d);
            if !snapshot.is_available() {
                return Err(snapshot.diagnostics.join("; "));
            }
            if snapshot.stats.get("INT").copied() != Some(intelligence) {
                return Err(
                    "Current acquisition must use the actual current Intelligence score".into(),
                );
            }
        } else if !historical_confirmed {
            return Err("Confirm sourced acquisition-time Intelligence for an earlier Lurk level; current higher Intelligence cannot replace it".into());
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
        crate::feature_resolution::finish(state,true,vec![format!("Lurk level {slot}, character level {at}: learned {name} (power level {power_level}) using acquisition Intelligence {intelligence}. No PP, action or manifestation is granted. Source: {source}")])
    }
    pub fn require_lurk_augment_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> Result<(), String> {
        if before.class_play.psionics.lurk_powers != after.class_play.psionics.lurk_powers {
            return Err("Ordinary editing cannot rewrite acquired Lurk powers; use native learning or a sourced historical correction".into());
        }
        if before.class_play.psionics.lurk_solid_strike
            != after.class_play.psionics.lurk_solid_strike
            || before.class_play.psionics.lurk_mental_assault
                != after.class_play.psionics.lurk_mental_assault
            || before.class_play.psionics.lurk_stygian != after.class_play.psionics.lurk_stygian
            || before.class_play.psionics.lurk_power_drain
                != after.class_play.psionics.lurk_power_drain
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
            || before.class_play.divine.cleric_domain_slots_spent
                != after.class_play.divine.cleric_domain_slots_spent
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
            || before.class_play.psionics.synaptic_blocks
                != after.class_play.psionics.synaptic_blocks
            || before.class_play.psionics.lurk_stunning != after.class_play.psionics.lurk_stunning
            || before.class_play.psionics.lurk_stuns != after.class_play.psionics.lurk_stuns
            || before.class_play.psionics.lurk_unfocusing
                != after.class_play.psionics.lurk_unfocusing
            || before.class_play.psionics.external_psionic_focus
                != after.class_play.psionics.external_psionic_focus
            || before.class_play.psionics.lurk_planar_attack
                != after.class_play.psionics.lurk_planar_attack
            || before.class_play.psionics.lurk_deceptive_strike
                != after.class_play.psionics.lurk_deceptive_strike
            || before.class_play.psionics.lurk_deceptive_defenses
                != after.class_play.psionics.lurk_deceptive_defenses
            || before.class_play.psionics.lurk_ignore_concealment
                != after.class_play.psionics.lurk_ignore_concealment
            || before.class_play.psionics.lurk_ghost_touch
                != after.class_play.psionics.lurk_ghost_touch
            || before.class_play.psionics.lurk_aligned_attack
                != after.class_play.psionics.lurk_aligned_attack
            || before.class_play.psionics.lurk_sneak_constructs
                != after.class_play.psionics.lurk_sneak_constructs
            || before.class_play.psionics.lurk_sneak_undead
                != after.class_play.psionics.lurk_sneak_undead
            || before.class_play.psionics.lurk_extra_sneak
                != after.class_play.psionics.lurk_extra_sneak
            || before.class_play.scene.resources.daily.get("lurk_augments")
                != after.class_play.scene.resources.daily.get("lurk_augments")
        {
            return Err("Ordinary editing cannot rewrite paid Lurk Augments or their daily expenditure; use native activation, next-attack consumption, ending or daily refresh".into());
        }
        Ok(())
    }
    pub fn end_lurk_solid_strike(
        &self,
        d: &CharacterDraft,
        reason: &str,
    ) -> Result<PlayResult, String> {
        if reason.trim().is_empty() || reason.len() > 1000 {
            return Err("Record why the pending Solid Strike ends".into());
        }
        let mut state = d.class_play.clone();
        let augment = state
            .psionics
            .lurk_solid_strike
            .take()
            .ok_or("No pending Solid Strike")?;
        crate::feature_resolution::finish(state,true,vec![format!("Solid Strike ended: {reason}. Original {} PP, swift action and daily augment use remain spent; no attack or damage created.",augment.power_points)])
    }
    pub(crate) fn pay_lurk_augment(
        &self,
        d: &CharacterDraft,
        points: u32,
        minimum: u32,
        count: u32,
        source: &str,
    ) -> Result<ClassPlay, String> {
        let level = d.level_in_class("Lurk");
        if level == 0
            || self.lurk_augment_selection_level(d) < minimum
            || (count == 1 && points > level)
            || count == 0
            || count
                > if level >= 18 {
                    3
                } else if level >= 10 {
                    2
                } else {
                    1
                }
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err("Require effective augment access, actual class-level combination slots, source and a legal single-augment PP expenditure".into());
        }
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        if crate::lurk_drain::stygian_active(&d.class_play)
            || crate::lurk_drain::active(&d.class_play)
            || lurk_ignore_concealment_active(&d.class_play)
            || extra_sneak_dice(&d.class_play) > 0
            || solid_strike_active(&d.class_play)
            || mental_assault_active(&d.class_play)
            || lurk_ghost_touch_active(&d.class_play)
            || lurk_aligned_attack_active(&d.class_play)
            || lurk_sneak_undead_active(&d.class_play)
            || lurk_sneak_constructs_active(&d.class_play)
            || lurk_deceptive_active(&d.class_play)
            || lurk_planar_active(&d.class_play)
            || lurk_unfocusing_active(&d.class_play)
            || lurk_stunning_active(&d.class_play)
            || lurk_synaptic_active(&d.class_play)
        {
            return Err("Resolve the existing native Lurk augment before another activation; combined activation needs its own transaction".into());
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        if count > 1 {
            let manifester_level = u32::try_from(
                *snapshot
                    .manifester_levels
                    .get("Lurk")
                    .ok_or("Native Lurk manifester level unavailable for combined augmentation")?,
            )
            .map_err(|_| "Native Lurk manifester level cannot be negative")?;
            if points > manifester_level {
                return Err("Combined Lurk augment PP total exceeds this class's native manifester level; another class's ML cannot fund this cap".into());
            }
        }
        let intellect = *snapshot
            .stats
            .get("INT")
            .ok_or("Lurk Intelligence unavailable")?;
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
            .ok_or("Lurk Augment daily counter overflow")?;
        if u64::from(after) > limit {
            return Err(
                "Insufficient daily Lurk Augment uses for the selected number of augments".into(),
            );
        }
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_swift(&mut state)?;
        if points > 0 {
            let capacity = snapshot
                .power_points
                .values()
                .try_fold(0u32, |sum, value| sum.checked_add((*value).max(0) as u32))
                .ok_or("PP capacity overflow")?;
            let reserve = state
                .psionics
                .psionic_reserve
                .as_ref()
                .ok_or("Record the actual shared PP reserve before powering a Lurk augment")?;
            if reserve.available > capacity {
                return Err("Reconcile the PP reserve after capacity changed".into());
            }
            crate::lurk_drain::spend(
                &mut state,
                points,
                &format!("Lurk augment activation, {count} selections: {source}"),
            )?;
        }
        crate::psionic_focus::refresh(&mut state);
        state
            .scene
            .resources
            .daily
            .insert("lurk_augments".into(), after);
        Ok(state)
    }
    pub fn activate_lurk_solid_strike(
        &self,
        d: &CharacterDraft,
        points: u32,
        source: &str,
    ) -> Result<PlayResult, String> {
        let mut state = self.pay_lurk_augment(d, points, 3, 1, source)?;
        let damage = 2i32
            .checked_add(i32::try_from(points).map_err(|_| "Solid Strike PP overflow")?)
            .ok_or("Solid Strike damage overflow")?;
        let expires = state
            .scene
            .encounter
            .seconds
            .checked_add(6)
            .ok_or("Solid Strike expiration overflow")?;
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
        crate::feature_resolution::finish(state,true,vec![format!("Solid Strike activated: swift action, one daily augment use and {points} actual PP spent; +{damage} flat damage on the next native melee weapon attack before second {expires}. A miss wastes the use. Focus is not an activation requirement; spending the last PP can end maintained focus.")])
    }
    pub fn rogue_opportunist(
        &self,
        d: &CharacterDraft,
        hit_id: &str,
        strike: &pcgen_core::tactics::MeleeStrike,
        immediate: bool,
        cover: bool,
        total_concealment: bool,
    ) -> Result<PlayResult, String> {
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        if !snapshot
            .active_abilities
            .iter()
            .any(|id| id == "rogue_special_ability_~_opportunist")
        {
            return Err("Opportunist is not acquired".into());
        }
        let hit = d
            .class_play
            .combat
            .tactics
            .incoming_weapon_hits
            .get(hit_id)
            .ok_or("Resolve the triggering melee hit's damage first")?;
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
            return Err("Opportunist requires an immediate response to the latest damaging melee hit by another character against this opponent".into());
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
            return Err("Opportunist has already been used this round, regardless of Combat Reflexes; advancing seconds does not refresh a tracked use".into());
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
        result.facts.push("Opportunist consumed once this round and one shared opportunity attack; full melee bonus used. Combat Reflexes does not grant a second Opportunist use.".into());
        Ok(result)
    }
    pub fn queue_rogue_sneak_attack(
        &self,
        d: &CharacterDraft,
        r: RogueSneakAttack,
    ) -> Result<PlayResult, String> {
        self.queue_rogue_sneak_attack_for_delivery(d, r, false)
    }
    pub fn queue_rogue_sneak_attack_for_delivery(
        &self,
        d: &CharacterDraft,
        r: RogueSneakAttack,
        ranged: bool,
    ) -> Result<PlayResult, String> {
        let mut context = d.clone();
        if ranged && !self.lurk_ranged_delivery(d, &r.target) {
            context.class_play.psionics.lurk_extra_sneak = None;
            context.class_play.psionics.lurk_sneak_undead = None;
            context.class_play.psionics.lurk_sneak_constructs = None;
            context.class_play.psionics.lurk_deceptive_strike = None;
        }
        let count = native_sneak_dice(&context);
        if r.dice.len() != count as usize {
            return Err(format!("Supply exactly {count} currently available Sneak Attack d6 results: ordinary Rogue/Spellthief first, focused Lurk last"));
        }
        if d.class_play.combat.tactics.rogue_sneak_attack.is_some() {
            return Err("Resolve or clear the pending Rogue Sneak Attack".into());
        }
        if sneak_damage_for_delivery(&context, &r, ranged)? == 0 {
            return Err("Sneak Attack requires denied Dexterity or a qualifying flank, visible reachable vitals, and a susceptible target without concealment".into());
        }
        let mut state = d.class_play.clone();
        state.combat.tactics.rogue_sneak_attack = Some(r);
        crate::feature_resolution::finish(state,true,vec!["Sneak Attack queued for the next native weapon attack, consumed on a miss or a different target. Actual delivery rechecks its qualifications; ranged precision requires a target within 30 feet and cannot qualify from flanking alone.".into()])
    }
    pub fn clear_rogue_sneak_attack(&self, d: &CharacterDraft) -> Result<PlayResult, String> {
        let mut state = d.class_play.clone();
        state.combat.tactics.rogue_sneak_attack = None;
        crate::feature_resolution::finish(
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
    ) -> Result<(), String> {
        if sneak_damage <= 0 || actual_damage <= 0 {
            return Ok(());
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        if snapshot
            .active_abilities
            .iter()
            .any(|id| id == "rogue_special_ability_~_crippling_strike")
        {
            crate::ability_damage::apply(d, state, target, "STR", 2, facts)?;
            facts.push("Acquired Crippling Strike: a damaging Rogue Sneak Attack inflicts 2 Strength damage; no separate saving throw.".into());
        }
        Ok(())
    }
}
