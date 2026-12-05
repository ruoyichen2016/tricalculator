//! Complete Psionic p.12: subtype-specific DR bypass while the emitter focuses.
use crate::divine_mind::aura_engine::{reject_rule, MantleAuraEngine, OptionExt};
use crate::{CharacterDraft, EngineResult};
use pcgen_core::{
    class_play::TargetBody,
    combat::PhysicalReduction,
    magic::{DivineMindAura, ElementsAuraAttack, MantleElement},
};

pub(crate) fn target_snapshot_checked(
    d: &CharacterDraft,
    target: &str,
    element: MantleElement,
) -> EngineResult<ElementsAuraAttack> {
    let actor = MantleAuraEngine::aura_context(d)
        .actor(target, "Register the Elements aura attack's recipient")?;
    let target_subtypes = if actor.body == TargetBody::Object {
        Vec::new()
    } else {
        d.class_play.scene.actor_subtypes.get(target).cloned().or_missing(
            "Record the creature's actual complete subtype list, including an explicit empty list when it has none, before resolving Elements aura DR bypass",
        )?
    };
    Ok(ElementsAuraAttack {
        element,
        target: target.into(),
        target_subtypes,
        seconds: d.class_play.scene.encounter.seconds,
    })
}

pub(crate) fn target_snapshot(
    d: &CharacterDraft,
    target: &str,
    element: MantleElement,
) -> Result<ElementsAuraAttack, String> {
    target_snapshot_checked(d, target, element).map_err(Into::into)
}

pub(crate) fn capture_checked(
    d: &CharacterDraft,
    attacker: &str,
    target: &str,
) -> EngineResult<Option<ElementsAuraAttack>> {
    if !crate::psionic_focus::focused(&d.class_play)
        || crate::divine_mind::basic_aura_bonus(d, attacker, DivineMindAura::Elements) == 0
    {
        return Ok(None);
    }
    let msg = "Select air, earth, fire or water at this Elements aura activation before resolving its attacks";
    let element = MantleAuraEngine::aura_context(d)
        .active_state(msg)?
        .element
        .or_missing(msg)?;
    target_snapshot_checked(d, target, element).map(Some)
}

pub(crate) fn capture(
    d: &CharacterDraft,
    attacker: &str,
    target: &str,
) -> Result<Option<ElementsAuraAttack>, String> {
    capture_checked(d, attacker, target).map_err(Into::into)
}

/// Only DR is removed. Hardness, energy resistance and incorporeal defenses
/// remain with their own consumers; this does not enchant a weapon.
pub(crate) fn apply_checked(
    record: Option<&ElementsAuraAttack>,
    target: &str,
    rules: &mut Vec<PhysicalReduction>,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    let Some(record) = record else {
        return Ok(());
    };
    reject_rule(
        record.target != target,
        "Elements aura bypass belongs to a different damage recipient",
    )?;
    let name = match record.element {
        MantleElement::Air => "air",
        MantleElement::Earth => "earth",
        MantleElement::Fire => "fire",
        MantleElement::Water => "water",
    };
    if record
        .target_subtypes
        .iter()
        .any(|subtype| subtype.trim().eq_ignore_ascii_case(name))
    {
        rules.clear();
        facts.push(format!("Elements aura: focused emitter aligned to {name}; the attack overcomes {target}'s DR using its recorded matching subtype. No energy resistance, hardness or incorporeal protection is bypassed."));
    }
    Ok(())
}

pub(crate) fn apply(
    record: Option<&ElementsAuraAttack>,
    target: &str,
    rules: &mut Vec<PhysicalReduction>,
    facts: &mut Vec<String>,
) -> Result<(), String> {
    apply_checked(record, target, rules, facts).map_err(Into::into)
}
