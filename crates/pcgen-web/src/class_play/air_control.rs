//! Air domain turning/rebuking and Incantatrix spell-control operation handlers.

use super::ops::parse_enum;
use crate::forms::{number, value, FormError, FormResult};
use pcgen_core::class_play::{
    AirRequest, AirTarget, ControlEvent, ControlMode, ControlledSpell, SpellController,
};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use serde::Deserialize;
use std::collections::BTreeMap;

/// Air domain and Incantatrix spell-control form operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub(super) enum AirControlOp {
    Air,
    AirManage,
    Register,
    Control,
}

/// Strongly-typed spell-control transition events submitted via the `"event"` select input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum ControlEventKind {
    Seize,
    Snatch,
    Maintain,
    Lapse,
    Reassert,
    Decline,
    Dismiss,
    Advance,
    Dispel,
}

pub(super) fn parse_air_request(f: &BTreeMap<String, String>) -> FormResult<AirRequest> {
    let mode = parse_enum(f, "mode", "Unknown Air action")?;
    let mut targets = vec![];
    for i in 0..8 {
        let id = value(f, &format!("target_{i}"))?;
        if id.is_empty() {
            continue;
        }
        targets.push(AirTarget {
            id: id.into(),
            hit_dice: number(f, &format!("hd_{i}"))?,
            turning_resistance: number(f, &format!("resistance_{i}"))?,
            distance_feet: number(f, &format!("distance_{i}"))?,
            total_cover: f.contains_key(&format!("cover_{i}")),
            air: f.contains_key(&format!("air_{i}")),
            earth: f.contains_key(&format!("earth_{i}")),
        });
    }
    let raw = value(f, "original_check")?;
    let original_turning_check = if raw.is_empty() {
        None
    } else {
        Some(
            raw.parse()
                .map_err(|_| FormError::invalid_field("Invalid original turning check"))?,
        )
    };
    Ok(AirRequest {
        mode,
        roll: number(f, "roll")?,
        damage_die_1: number(f, "die1")?,
        damage_die_2: number(f, "die2")?,
        targets,
        original_turning_check,
    })
}

pub(super) fn parse_controlled_spell(
    f: &BTreeMap<String, String>,
) -> FormResult<(String, ControlledSpell)> {
    let remaining = value(f, "remaining")?;
    let mut variables = BTreeMap::new();
    for i in 0..4 {
        let key = value(f, &format!("variable_{i}"))?;
        if !key.is_empty()
            && variables
                .insert(key.into(), value(f, &format!("value_{i}"))?.into())
                .is_some()
        {
            return Err(FormError::invalid_field("Duplicate casting variable"));
        }
    }
    let effect_id = value(f, "effect")?.to_string();
    let spell = ControlledSpell {
        spell: value(f, "spell")?.into(),
        original_caster: value(f, "original_caster")?.into(),
        original_caster_level: number(f, "original_cl")?,
        spell_level: number(f, "spell_level")?,
        original_divine: f.contains_key("divine"),
        concentration: f.contains_key("concentration"),
        controllable: f.contains_key("controllable"),
        dismissible: f.contains_key("dismissible"),
        remaining_rounds: if remaining.is_empty() {
            None
        } else {
            Some(
                remaining
                    .parse()
                    .map_err(|_| FormError::invalid_field("Invalid remaining duration"))?,
            )
        },
        concentration_tail_rounds: number(f, "tail")?,
        tail_remaining: None,
        variables,
        controller: SpellController::Original,
        control_mode: None,
        awaiting_reassertion: false,
        ended: None,
    };
    Ok((effect_id, spell))
}

pub(super) fn parse_control_event(f: &BTreeMap<String, String>) -> FormResult<ControlEvent> {
    let kind: ControlEventKind = parse_enum(f, "event", "Unknown control event")?;
    Ok(match kind {
        ControlEventKind::Seize | ControlEventKind::Snatch => ControlEvent::Acquire {
            mode: match kind {
                ControlEventKind::Seize => ControlMode::Seize,
                _ => ControlMode::Snatch,
            },
            track: value(f, "track")?.into(),
            distance_feet: number(f, "distance")?,
            willing: f.contains_key("willing"),
            roll: number(f, "roll")?,
            original_roll: number(f, "original_roll")?,
        },
        ControlEventKind::Maintain => ControlEvent::Maintain,
        ControlEventKind::Lapse => ControlEvent::Lapse,
        ControlEventKind::Reassert => ControlEvent::Reassert {
            roll: number(f, "roll")?,
        },
        ControlEventKind::Decline => ControlEvent::DeclineReassertion,
        ControlEventKind::Dismiss => ControlEvent::Dismiss {
            track: value(f, "track")?.into(),
            roll: number(f, "roll")?,
            original_roll: number(f, "original_roll")?,
        },
        ControlEventKind::Advance => ControlEvent::AdvanceTime {
            rounds: number(f, "rounds")?,
        },
        ControlEventKind::Dispel => ControlEvent::Dispel,
    })
}

pub(super) fn execute(
    op: AirControlOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    match op {
        AirControlOp::Air => {
            let request = parse_air_request(f)?;
            Ok(engine.air_attempt(d, &request)?)
        }
        AirControlOp::AirManage => Ok(engine.air_manage(
            d,
            value(f, "operation")?,
            value(f, "target")?,
            number(f, "rounds")?,
        )?),
        AirControlOp::Register => {
            let (effect_id, spell) = parse_controlled_spell(f)?;
            Ok(engine.register_spell_effect(d, &effect_id, spell)?)
        }
        AirControlOp::Control => {
            let event = parse_control_event(f)?;
            Ok(engine.spell_control(d, value(f, "effect")?, &event)?)
        }
    }
}
