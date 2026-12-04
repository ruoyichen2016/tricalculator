//! SRD Poison table: initial/secondary ability loss and sourced temporary effects.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::{
    class_play::{BodyImmunity, TargetBody},
    magic::SaveKind,
    necromancy::DiseaseOrigin,
    tactics::WeaponPoisonKind,
};
#[derive(Clone, Copy)]
struct Effect {
    ability: &'static str,
    count: u32,
    sides: u32,
    flat: u32,
    drain: bool,
}
struct TemporaryEffect {
    name: &'static str,
    count: u32,
    sides: u32,
    seconds_per_point: u32,
    fixed_seconds: u32,
}
struct Profile {
    kind: WeaponPoisonKind,
    dc: i32,
    initial: Vec<Effect>,
    secondary: Vec<Effect>,
    initial_condition: Option<TemporaryEffect>,
    secondary_condition: Option<TemporaryEffect>,
}
fn effect(ability: &'static str, count: u32, sides: u32, flat: u32) -> Effect {
    Effect {
        ability,
        count,
        sides,
        flat,
        drain: false,
    }
}
fn profile(name: &str) -> Option<Profile> {
    use WeaponPoisonKind::*;
    if name.trim().eq_ignore_ascii_case("bloodroot") {
        return Some(Profile {
            kind: Injury,
            dc: 12,
            initial: vec![],
            secondary: vec![effect("CON", 1, 4, 0), effect("WIS", 1, 3, 0)],
            initial_condition: None,
            secondary_condition: None,
        });
    }
    if name.trim().eq_ignore_ascii_case("blue whinnis") {
        return Some(Profile {
            kind: Injury,
            dc: 14,
            initial: vec![effect("CON", 0, 0, 1)],
            secondary: vec![],
            initial_condition: None,
            secondary_condition: Some(TemporaryEffect {
                name: "unconscious",
                count: 1,
                sides: 3,
                seconds_per_point: 3600,
                fixed_seconds: 0,
            }),
        });
    }
    if matches!(
        name.trim().to_ascii_lowercase().as_str(),
        "drow poison" | "drow knockout poison"
    ) {
        return Some(Profile {
            kind: Injury,
            dc: 13,
            initial: vec![],
            secondary: vec![],
            initial_condition: Some(TemporaryEffect {
                name: "unconscious",
                count: 0,
                sides: 0,
                seconds_per_point: 1,
                fixed_seconds: 60,
            }),
            secondary_condition: Some(TemporaryEffect {
                name: "unconscious",
                count: 2,
                sides: 4,
                seconds_per_point: 3600,
                fixed_seconds: 0,
            }),
        });
    }
    let (kind, dc, initial, secondary) = match name.trim().to_ascii_lowercase().as_str() {
        "black adder venom" => (Injury, 11, effect("CON", 1, 6, 0), effect("CON", 1, 6, 0)),
        "small centipede poison" => (Injury, 11, effect("DEX", 1, 2, 0), effect("DEX", 1, 2, 0)),
        "greenblood oil" => (Injury, 13, effect("CON", 0, 0, 1), effect("CON", 1, 2, 0)),
        "shadow essence" => (
            Injury,
            17,
            Effect {
                drain: true,
                ..effect("STR", 0, 0, 1)
            },
            effect("STR", 2, 6, 0),
        ),
        "medium spider venom" => (Injury, 14, effect("STR", 1, 4, 0), effect("STR", 1, 4, 0)),
        "wyvern poison" => (Injury, 17, effect("CON", 2, 6, 0), effect("CON", 2, 6, 0)),
        "large scorpion venom" => (Injury, 18, effect("STR", 1, 6, 0), effect("STR", 1, 6, 0)),
        "giant wasp poison" => (Injury, 18, effect("DEX", 1, 6, 0), effect("DEX", 1, 6, 0)),
        "deathblade" => (Injury, 20, effect("CON", 1, 6, 0), effect("CON", 2, 6, 0)),
        "purple worm poison" => (Injury, 24, effect("STR", 1, 6, 0), effect("STR", 2, 6, 0)),
        "nitharit" => (Contact, 13, effect("CON", 0, 0, 0), effect("CON", 3, 6, 0)),
        "malyss root paste" => (Contact, 16, effect("DEX", 0, 0, 1), effect("DEX", 2, 4, 0)),
        "black lotus extract" => (Contact, 20, effect("CON", 3, 6, 0), effect("CON", 3, 6, 0)),
        "dragon bile" => (Contact, 26, effect("STR", 3, 6, 0), effect("STR", 0, 0, 0)),
        "terinav root" => (Contact, 16, effect("DEX", 1, 6, 0), effect("DEX", 2, 6, 0)),
        _ => return None,
    };
    Some(Profile {
        kind,
        dc,
        initial: vec![initial],
        secondary: vec![secondary],
        initial_condition: None,
        secondary_condition: None,
    })
}

pub(crate) fn lucky_source(
    index: usize,
    exposure: &pcgen_core::tactics::PoisonExposure,
    secondary: bool,
) -> String {
    format!(
        "poison:{index}:{}:{}:{}",
        exposure.poison.dose_id,
        exposure.seconds,
        if secondary { "secondary" } else { "initial" }
    )
}

impl Engine {
    pub fn queue_guardian_spirit_poison_save(
        &self,
        d: &CharacterDraft,
        index: usize,
        secondary: bool,
        reroll: u32,
        immediate_confirmed: bool,
    ) -> Result<PlayResult, String> {
        let exposure = d
            .class_play
            .combat
            .tactics
            .poison_exposures
            .get(index)
            .ok_or("Unknown poison exposure")?;
        let progress = d
            .class_play
            .combat
            .tactics
            .poison_progress
            .get(&index)
            .cloned()
            .unwrap_or_default();
        if !self.has_guardian_spirit(d)
            || !immediate_confirmed
            || !(1..=20).contains(&reroll)
            || exposure.target != "self"
            || profile(&exposure.poison.name).is_none()
            || d.class_play.arcane.guardian_spirit_save.is_some()
            || d.class_play.combat.tactics.next_lucky_save.is_some()
            || d.class_play
                .scene
                .resources
                .daily
                .get("guardian_spirit_save")
                .copied()
                .unwrap_or(0)
                >= 1
            || !secondary && progress.initial_resolved
            || secondary && (!progress.initial_resolved || progress.secondary_resolved)
        {
            return Err("Guardian Spirit requires a due unresolved native poison save on self, its feat, immediate-use confirmation and one remaining daily save reroll".into());
        }
        if secondary
            && d.class_play.scene.encounter.seconds
                < exposure
                    .seconds
                    .checked_add(60)
                    .ok_or("Poison stage time overflow")?
        {
            return Err("The secondary poison save is not due".into());
        }
        let mut state = d.class_play.clone();
        state.arcane.guardian_spirit_save = Some(pcgen_core::magic::GuardianSpiritSave {
            kind: pcgen_core::magic::GuardianSpiritSaveKind::Poison,
            casting: lucky_source(index, exposure, secondary),
            round: 0,
            seconds: state.scene.encounter.seconds,
            reroll,
        });
        crate::feature_resolution::finish(state,true,vec![format!("Guardian Spirit poison save replacement {reroll} queued for exposure {index}, secondary {secondary}; shared daily save use is charged only when an actual stage save occurs")])
    }
    pub fn resolve_poison_ability_stage(
        &self,
        d: &CharacterDraft,
        index: usize,
        secondary: bool,
        roll: Option<u32>,
        dice: &[u32],
        other_bonus: i32,
    ) -> Result<PlayResult, String> {
        if !(-100..=100).contains(&other_bonus) {
            return Err("Supply a bounded additional poison-only save modifier".into());
        }
        let exposure = d
            .class_play
            .combat
            .tactics
            .poison_exposures
            .get(index)
            .ok_or("Unknown poison exposure index")?;
        let p = profile(&exposure.poison.name)
            .ok_or("This toxin is not in the native ability-damage profile set")?;
        if p.kind != exposure.poison.kind {
            return Err("Exposure delivery does not match the sourced poison profile".into());
        }
        let progress = d
            .class_play
            .combat
            .tactics
            .poison_progress
            .get(&index)
            .cloned()
            .unwrap_or_default();
        if secondary && (!progress.initial_resolved || progress.secondary_resolved)
            || !secondary && progress.initial_resolved
        {
            return Err("Resolve each stage once, initial before secondary".into());
        }
        if secondary
            && d.class_play.scene.encounter.seconds
                < exposure.seconds.checked_add(60).ok_or("Time overflow")?
        {
            return Err("Secondary poison save is not due until one minute after exposure".into());
        }
        let target = &exposure.target;
        let actor = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or("Exposure target unavailable")?;
        let immune = actor.dead
            || crate::combat::immune(&d.class_play, target, BodyImmunity::Poison)
            || crate::poison_use::neutralized_at(&d.class_play, target, exposure.seconds)
            || ["undead", "ooze", "plant", "elemental"]
                .iter()
                .any(|kind| actor.creature_type.eq_ignore_ascii_case(kind))
            || self.class_affliction_immunity(
                d,
                target,
                BodyImmunity::Poison,
                DiseaseOrigin::Ordinary,
            )?;
        let mut state = d.class_play.clone();
        let mut facts = vec![];
        if immune {
            let progress = state
                .combat
                .tactics
                .poison_progress
                .entry(index)
                .or_default();
            progress.initial_resolved = true;
            progress.secondary_resolved = true;
            return crate::feature_resolution::finish(state,true,vec![format!("{target}: no active poison effect from this exposure (dead or poison immune); both stages closed.")]);
        }
        if actor.body != TargetBody::Living {
            return Err(
                "This toxin damage path requires structured living-body HP and ability rules"
                    .into(),
            );
        }
        let die = roll
            .filter(|die| (1..=20).contains(die))
            .ok_or("Supply a Fortitude d20")?;
        let mental = if target == "self" {
            self.class_feature_values(d)?
                .into_iter()
                .find(|feature| {
                    feature.class_id == "Dread Necromancer" && feature.name == "Mental Bastion"
                })
                .and_then(|feature| {
                    feature
                        .values
                        .get("sleep_stun_poison_paralysis_disease_save_bonus")
                        .copied()
                })
                .unwrap_or(0)
        } else {
            0
        };
        let bonus = self
            .effective_save_bonus(d, target, SaveKind::Fortitude)?
            .checked_add(mental)
            .and_then(|value| value.checked_add(other_bonus))
            .ok_or("Save bonus overflow")?;
        let original_saved = crate::feature_resolution::saving_throw_succeeds(
            d,
            target,
            die,
            bonus,
            i64::from(p.dc),
        );
        let die = if target == "self" {
            let source = lucky_source(index, exposure, secondary);
            let die = self.guardian_spirit_save_roll(
                d,
                &mut state,
                crate::class_features::GuardianSpiritSaveRoll {
                    kind: pcgen_core::magic::GuardianSpiritSaveKind::Poison,
                    casting: &source,
                    round: 0,
                    original: die,
                },
                &mut facts,
            )?;
            crate::swashbuckler::lucky_save_roll(
                d,
                &mut state,
                &source,
                SaveKind::Fortitude,
                die,
                original_saved,
                &mut facts,
            )?
        } else {
            die
        };
        let saved = crate::feature_resolution::saving_throw_succeeds(
            d,
            target,
            die,
            bonus,
            i64::from(p.dc),
        );
        facts.push(format!(
            "{} {} Fortitude {die} + {bonus} vs DC {}; saved {saved}",
            exposure.poison.name,
            if secondary { "secondary" } else { "initial" },
            p.dc
        ));
        if !saved {
            let effects = if secondary { &p.secondary } else { &p.initial };
            let temporary = if secondary {
                p.secondary_condition.as_ref()
            } else {
                p.initial_condition.as_ref()
            };
            let count = effects
                .iter()
                .map(|effect| effect.count as usize)
                .sum::<usize>()
                + temporary.map_or(0, |effect| effect.count as usize);
            if dice.len() != count {
                return Err(format!("Supply exactly {count} damage/duration dice in printed effect order for this stage"));
            }
            let mut offset = 0;
            let mut amounts = Vec::new();
            for effect in effects {
                let end = offset + effect.count as usize;
                let component = &dice[offset..end];
                if component.iter().any(|die| *die == 0 || *die > effect.sides) {
                    return Err(format!(
                        "Supply {}d{} for the {} component in printed effect order",
                        effect.count, effect.sides, effect.ability
                    ));
                }
                amounts.push((
                    effect.ability,
                    component.iter().copied().sum::<u32>() + effect.flat,
                    effect.drain,
                ));
                offset = end;
            }
            for (ability, amount, drain) in amounts {
                if drain {
                    crate::ability_damage::apply_drain(
                        d, &mut state, target, ability, amount, &mut facts,
                    )?;
                } else {
                    crate::ability_damage::apply(
                        d, &mut state, target, ability, amount, &mut facts,
                    )?;
                }
            }
            if let Some(effect) = temporary {
                let duration_dice = &dice[offset..];
                if duration_dice
                    .iter()
                    .any(|die| *die == 0 || *die > effect.sides)
                {
                    return Err(format!(
                        "Supply {}d{} for the temporary poison duration",
                        effect.count, effect.sides
                    ));
                }
                let seconds = duration_dice
                    .iter()
                    .copied()
                    .sum::<u32>()
                    .checked_mul(effect.seconds_per_point)
                    .and_then(|duration| duration.checked_add(effect.fixed_seconds))
                    .ok_or("Poison duration overflow")?;
                let onset = exposure
                    .seconds
                    .checked_add(if secondary { 60 } else { 0 })
                    .ok_or("Poison onset overflow")?;
                let elapsed = state.scene.encounter.seconds.saturating_sub(onset);
                let remaining = u64::from(seconds).saturating_sub(elapsed) as u32;
                let source = format!(
                    "{}{}:{}",
                    crate::poison_use::temporary_effect_source(index),
                    exposure.poison.dose_id,
                    if secondary { "secondary" } else { "initial" }
                );
                if remaining > 0 {
                    state.scene.encounter.conditions.push(
                        pcgen_core::class_play::EncounterCondition {
                            target: target.clone(),
                            name: effect.name.into(),
                            source,
                            remaining_seconds: Some(remaining),
                            aura_radius_feet: None,
                        },
                    );
                }
                crate::spirit_shaman::refresh_blessing_rite(&mut state);
                facts.push(format!("{target}: poison-induced {} for {seconds} seconds from onset {onset}; {remaining} seconds remain after {elapsed} elapsed. Duration dice {:?}. Late recording does not restart duration or reconstruct historical actions/interruptions. Source-bound temporary effect, not an irreversible actor unconsciousness flag.",effect.name,duration_dice));
            }
        }
        let progress = state
            .combat
            .tactics
            .poison_progress
            .entry(index)
            .or_default();
        if secondary {
            progress.secondary_resolved = true;
        } else {
            progress.initial_resolved = true;
        }
        crate::feature_resolution::finish(state, saved, facts)
    }
}
