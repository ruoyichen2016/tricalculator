//! Complete Psionic p.12: subtype-specific DR bypass while the emitter focuses.
use crate::CharacterDraft;
use pcgen_core::{
    class_play::TargetBody,
    combat::PhysicalReduction,
    magic::{DivineMindAura, ElementsAuraAttack, MantleElement},
};

pub(crate) fn target_snapshot(
    d: &CharacterDraft,
    target: &str,
    element: MantleElement,
) -> Result<ElementsAuraAttack, String> {
    let actor = d
        .class_play
        .scene
        .actors
        .get(target)
        .ok_or("Register the Elements aura attack's recipient")?;
    let target_subtypes = if actor.body == TargetBody::Object {
        Vec::new()
    } else {
        d.class_play.scene.actor_subtypes.get(target).cloned()
            .ok_or("Record the creature's actual complete subtype list, including an explicit empty list when it has none, before resolving Elements aura DR bypass")?
    };
    Ok(ElementsAuraAttack {
        element,
        target: target.into(),
        target_subtypes,
        seconds: d.class_play.scene.encounter.seconds,
    })
}

pub(crate) fn capture(
    d: &CharacterDraft,
    attacker: &str,
    target: &str,
) -> Result<Option<ElementsAuraAttack>, String> {
    if !crate::psionic_focus::focused(&d.class_play)
        || crate::divine_mind::basic_aura_bonus(d, attacker, DivineMindAura::Elements) == 0
    {
        return Ok(None);
    }
    let element=d.class_play.psionics.divine_mind_auras.as_ref().and_then(|aura|aura.element)
        .ok_or("Select air, earth, fire or water at this Elements aura activation before resolving its attacks")?;
    target_snapshot(d, target, element).map(Some)
}

/// Only DR is removed. Hardness, energy resistance and incorporeal defenses
/// remain with their own consumers; this does not enchant a weapon.
pub(crate) fn apply(
    record: Option<&ElementsAuraAttack>,
    target: &str,
    rules: &mut Vec<PhysicalReduction>,
    facts: &mut Vec<String>,
) -> Result<(), String> {
    let Some(record) = record else {
        return Ok(());
    };
    if record.target != target {
        return Err("Elements aura bypass belongs to a different damage recipient".into());
    }
    let name = match record.element {
        MantleElement::Air => "air",
        MantleElement::Earth => "earth",
        MantleElement::Fire => "fire",
        MantleElement::Water => "water",
    };
    let matches = record
        .target_subtypes
        .iter()
        .any(|subtype| subtype.trim().eq_ignore_ascii_case(name));
    if matches {
        rules.clear();
        facts.push(format!("Elements aura: focused emitter aligned to {name}; the attack overcomes {target}'s DR using its recorded matching subtype. No energy resistance, hardness or incorporeal protection is bypassed."));
    }
    Ok(())
}
