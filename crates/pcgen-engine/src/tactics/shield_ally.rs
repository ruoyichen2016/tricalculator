//! PHB II p.28. Commit absorption after a confirmed physical weapon hit and
//! before supplying damage dice. Spell damage is outside this event channel.
#[path = "dynamic_flex.rs"]
pub mod dynamic_flex;
#[path = "maneuver_contest.rs"]
pub mod maneuver_contest;
#[path = "teamwork.rs"]
pub mod teamwork;

use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::tactics::*;

fn eligible(d: &CharacterDraft, ally: &str) -> Result<(), String> {
    if d.level_in_class("Knight") < 6 {
        return Err("Shield Ally requires Knight 6".into());
    }
    let knight = d
        .class_play
        .scene
        .actors
        .get("self")
        .ok_or("Register self")?;
    let target = d
        .class_play
        .scene
        .actors
        .get(ally)
        .ok_or("Register the protected ally")?;
    if knight.dead
        || knight.unconscious
        || ally == "self"
        || target.dead
        || !target.allied
        || ["stunned", "paralyzed", "fascinated"]
            .iter()
            .any(|condition| crate::combat::condition(&d.class_play, "self", condition))
    {
        return Err("A capable knight and a separate allied recipient are required".into());
    }
    crate::monk_actions::require_same_plane(&d.class_play, "self", ally)?;
    if crate::targeting::distance(knight, target) != 5 {
        return Err("Shield Ally requires adjacent occupied spaces".into());
    }
    Ok(())
}
impl Engine {
    pub fn activate_shield_ally(
        &self,
        d: &CharacterDraft,
        ally: &str,
        mitigation: ShieldAllyMitigation,
        immediate_available: bool,
    ) -> Result<PlayResult, String> {
        eligible(d, ally)?;
        let now = d.class_play.scene.encounter.seconds;
        if !immediate_available || d.class_play.combat.tactics.shield_ally_next_immediate > now {
            return Err("Confirm an available immediate action and resolve any retained legacy immediate-action deadline".into());
        }
        let expires = now.checked_add(6).ok_or("Time overflow")?;
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_immediate(&mut state)?;
        let ends_on_own_turn = state
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .ok_or("Actual turn tracking unavailable")?
            .turn
            .checked_add(1)
            .ok_or("Shield Ally turn overflow")?;
        state.combat.tactics.shield_ally = Some(ShieldAllyProtection {
            ends_on_own_turn: Some(ends_on_own_turn),
            ally: ally.into(),
            expires,
            mitigation,
        });
        state.combat.tactics.shield_ally_next_immediate = 0;
        crate::feature_resolution::finish(state,true,vec![format!("Shield Ally protects {ally} until actual own turn {ends_on_own_turn} begins. Native immediate action spent, including its swift-action cost/debt; elapsed seconds do not renew the action or end this tracked protection. DR ordering: {mitigation:?}.")]).map_err(Into::into)
    }

    /// Use this at the actual next turn when initiative does not match elapsed time.
    pub fn end_shield_ally_at_next_turn(&self, d: &CharacterDraft) -> Result<PlayResult, String> {
        let mut state = d.class_play.clone();
        state.combat.tactics.shield_ally = None;
        crate::feature_resolution::finish(state,true,vec!["Shield Ally ended at the knight's next turn. Already committed hit decisions remain attached to their original attack.".into()]).map_err(Into::into)
    }

    pub fn commit_shield_ally(
        &self,
        d: &CharacterDraft,
        hit_id: &str,
        share: ShieldAllyShare,
    ) -> Result<PlayResult, String> {
        let hit = d
            .class_play
            .combat
            .tactics
            .incoming_weapon_hits
            .get(hit_id)
            .ok_or("Unknown confirmed weapon hit")?;
        if hit.cancelled || hit.resolved_damage.is_some() || hit.shield_ally_absorption.is_some() {
            return Err(
                "Choose absorption once, after a successful attack and before its damage roll"
                    .into(),
            );
        }
        crate::mounted_combat::require_resolved_weapon_miss_chance(hit)?;
        let protection = d
            .class_play
            .combat
            .tactics
            .shield_ally
            .as_ref()
            .ok_or("Activate Shield Ally first")?;
        let now = d.class_play.scene.encounter.seconds;
        let active = if let Some(end_turn) = protection.ends_on_own_turn {
            d.class_play
                .combat
                .tactics
                .reactive_actions
                .as_ref()
                .ok_or("Restore actual turn tracking before using turn-bound Shield Ally")?
                .turn
                < end_turn
        } else {
            protection.expires > now
        };
        if !active || protection.ally != hit.target {
            return Err("The selected ally is not currently protected".into());
        }
        eligible(d, &hit.target)?;
        if share == ShieldAllyShare::All
            && (d.level_in_class("Knight") < 14
                || d.class_play.combat.tactics.shield_ally_next_full > now)
        {
            return Err(
                "Full absorption requires Knight 14 and an unused once-per-round application"
                    .into(),
            );
        }
        let mut state = d.class_play.clone();
        if share == ShieldAllyShare::All {
            let turn=state.combat.tactics.reactive_actions.as_ref().ok_or("Full absorption requires actual own-turn tracking for its once-per-round limit")?.turn;
            if state.combat.tactics.shield_ally_full_turn == Some(turn) {
                return Err("Full Shield Ally absorption was already committed in this tracked round; half absorption remains available".into());
            }
            state.combat.tactics.shield_ally_full_turn = Some(turn);
            state.combat.tactics.shield_ally_next_full = 0;
        }
        let elements_aura = if protection.mitigation == ShieldAllyMitigation::BeforeRecipientDr {
            hit.elements_aura
                .as_ref()
                .map(|attack| {
                    crate::mantle_elements_aura::target_snapshot(d, "self", attack.element)
                })
                .transpose()?
        } else {
            None
        };
        state
            .combat
            .tactics
            .incoming_weapon_hits
            .get_mut(hit_id)
            .ok_or("Hit unavailable")?
            .shield_ally_absorption = Some(ShieldAllyAbsorption {
            elements_aura,
            share,
            mitigation: protection.mitigation,
        });
        crate::feature_resolution::finish(state,true,vec![format!("Shield Ally {share:?} absorption committed to {hit_id} before damage dice. The committed choice cannot be revised after seeing damage.")]).map_err(Into::into)
    }
}
