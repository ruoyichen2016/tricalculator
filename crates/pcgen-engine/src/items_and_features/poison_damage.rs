//! SRD Poison table: initial/secondary ability loss and sourced temporary effects.
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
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

struct PoisonFailureContext<'a> {
    d: &'a CharacterDraft,
    index: usize,
    exposure: &'a pcgen_core::tactics::PoisonExposure,
    profile: &'a Profile,
    secondary: bool,
    dice: &'a [u32],
}

struct PoisonSaveContext<'a> {
    index: usize,
    exposure: &'a pcgen_core::tactics::PoisonExposure,
    secondary: bool,
    die: u32,
    dc: i32,
    other_bonus: i32,
}

fn apply_poison_stage_failure(
    ctx: PoisonFailureContext<'_>,
    state: &mut pcgen_core::class_play::ClassPlay,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    let target = &ctx.exposure.target;
    let effects = if ctx.secondary {
        &ctx.profile.secondary
    } else {
        &ctx.profile.initial
    };
    let temporary = if ctx.secondary {
        ctx.profile.secondary_condition.as_ref()
    } else {
        ctx.profile.initial_condition.as_ref()
    };
    let count = effects
        .iter()
        .map(|effect| effect.count as usize)
        .sum::<usize>()
        + temporary.map_or(0, |effect| effect.count as usize);
    if ctx.dice.len() != count {
        return Err(EngineError::invalid_input(format!(
            "Supply exactly {count} damage/duration dice in printed effect order for this stage"
        )));
    }
    let mut offset = 0;
    let mut amounts = Vec::new();
    for effect in effects {
        let end = offset + effect.count as usize;
        let component = &ctx.dice[offset..end];
        if component.iter().any(|die| *die == 0 || *die > effect.sides) {
            return Err(EngineError::invalid_input(format!(
                "Supply {}d{} for the {} component in printed effect order",
                effect.count, effect.sides, effect.ability
            )));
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
            crate::ability_damage::apply_drain(ctx.d, state, target, ability, amount, facts)?;
        } else {
            crate::ability_damage::apply(ctx.d, state, target, ability, amount, facts)?;
        }
    }
    if let Some(effect) = temporary {
        let duration_dice = &ctx.dice[offset..];
        if duration_dice
            .iter()
            .any(|die| *die == 0 || *die > effect.sides)
        {
            return Err(EngineError::invalid_input(format!(
                "Supply {}d{} for the temporary poison duration",
                effect.count, effect.sides
            )));
        }
        let seconds = duration_dice
            .iter()
            .copied()
            .sum::<u32>()
            .checked_mul(effect.seconds_per_point)
            .and_then(|duration| duration.checked_add(effect.fixed_seconds))
            .ok_or_else(|| EngineError::overflow("Poison duration overflow"))?;
        let onset = ctx
            .exposure
            .seconds
            .checked_add(if ctx.secondary { 60 } else { 0 })
            .ok_or_else(|| EngineError::overflow("Poison onset overflow"))?;
        let elapsed = state.scene.encounter.seconds.saturating_sub(onset);
        let remaining = u64::from(seconds).saturating_sub(elapsed) as u32;
        let source = format!(
            "{}{}:{}",
            crate::poison_use::temporary_effect_source(ctx.index),
            ctx.exposure.poison.dose_id,
            if ctx.secondary {
                "secondary"
            } else {
                "initial"
            }
        );
        if remaining > 0 {
            state
                .scene
                .encounter
                .conditions
                .push(pcgen_core::class_play::EncounterCondition {
                    target: target.clone(),
                    name: effect.name.into(),
                    source,
                    remaining_seconds: Some(remaining),
                    aura_radius_feet: None,
                });
        }
        crate::spirit_shaman::refresh_blessing_rite(state);
        facts.push(format!("{target}: poison-induced {} for {seconds} seconds from onset {onset}; {remaining} seconds remain after {elapsed} elapsed. Duration dice {:?}. Late recording does not restart duration or reconstruct historical actions/interruptions. Source-bound temporary effect, not an irreversible actor unconsciousness flag.",effect.name,duration_dice));
    }
    Ok(())
}

impl Engine {
    pub fn queue_guardian_spirit_poison_save(
        &self,
        d: &CharacterDraft,
        index: usize,
        secondary: bool,
        reroll: u32,
        immediate_confirmed: bool,
    ) -> EngineResult<PlayResult> {
        let exposure = d
            .class_play
            .combat
            .tactics
            .poison_exposures
            .get(index)
            .ok_or_else(|| EngineError::missing_evidence("Unknown poison exposure"))?;
        let progress = d
            .class_play
            .combat
            .tactics
            .poison_progress
            .get(&index)
            .cloned()
            .unwrap_or_default();
        if !immediate_confirmed || !(1..=20).contains(&reroll) {
            return Err(EngineError::invalid_input("Guardian Spirit requires a due unresolved native poison save on self, its feat, immediate-use confirmation and one remaining daily save reroll"));
        }
        if !self.has_guardian_spirit(d)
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
            return Err(EngineError::rule_failure("Guardian Spirit requires a due unresolved native poison save on self, its feat, immediate-use confirmation and one remaining daily save reroll"));
        }
        if secondary
            && d.class_play.scene.encounter.seconds
                < exposure
                    .seconds
                    .checked_add(60)
                    .ok_or_else(|| EngineError::overflow("Poison stage time overflow"))?
        {
            return Err(EngineError::rule_failure(
                "The secondary poison save is not due",
            ));
        }
        let mut state = d.class_play.clone();
        state.arcane.guardian_spirit_save = Some(pcgen_core::magic::GuardianSpiritSave {
            kind: pcgen_core::magic::GuardianSpiritSaveKind::Poison,
            casting: lucky_source(index, exposure, secondary),
            round: 0,
            seconds: state.scene.encounter.seconds,
            reroll,
        });
        crate::primitives::sla::finish_checked(state,true,vec![format!("Guardian Spirit poison save replacement {reroll} queued for exposure {index}, secondary {secondary}; shared daily save use is charged only when an actual stage save occurs")])
    }
    fn resolve_poison_stage_save(
        &self,
        d: &CharacterDraft,
        state: &mut pcgen_core::class_play::ClassPlay,
        ctx: &PoisonSaveContext<'_>,
        facts: &mut Vec<String>,
    ) -> EngineResult<bool> {
        let target = &ctx.exposure.target;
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
            .and_then(|value| value.checked_add(ctx.other_bonus))
            .ok_or_else(|| EngineError::overflow("Save bonus overflow"))?;
        let original_saved = crate::feature_resolution::saving_throw_succeeds(
            d,
            target,
            ctx.die,
            bonus,
            i64::from(ctx.dc),
        );
        let die = if target == "self" {
            let source = lucky_source(ctx.index, ctx.exposure, ctx.secondary);
            let die = self.guardian_spirit_save_roll(
                d,
                state,
                crate::class_features::GuardianSpiritSaveRoll {
                    kind: pcgen_core::magic::GuardianSpiritSaveKind::Poison,
                    casting: &source,
                    round: 0,
                    original: ctx.die,
                },
                facts,
            )?;
            crate::swashbuckler::lucky_save_roll(
                d,
                state,
                &source,
                SaveKind::Fortitude,
                die,
                original_saved,
                facts,
            )?
        } else {
            ctx.die
        };
        let saved = crate::feature_resolution::saving_throw_succeeds(
            d,
            target,
            die,
            bonus,
            i64::from(ctx.dc),
        );
        facts.push(format!(
            "{} {} Fortitude {die} + {bonus} vs DC {}; saved {saved}",
            ctx.exposure.poison.name,
            if ctx.secondary {
                "secondary"
            } else {
                "initial"
            },
            ctx.dc
        ));
        Ok(saved)
    }

    pub fn resolve_poison_ability_stage(
        &self,
        d: &CharacterDraft,
        index: usize,
        secondary: bool,
        roll: Option<u32>,
        dice: &[u32],
        other_bonus: i32,
    ) -> EngineResult<PlayResult> {
        if !(-100..=100).contains(&other_bonus) {
            return Err(EngineError::invalid_input(
                "Supply a bounded additional poison-only save modifier",
            ));
        }
        let exposure = d
            .class_play
            .combat
            .tactics
            .poison_exposures
            .get(index)
            .ok_or_else(|| EngineError::missing_evidence("Unknown poison exposure index"))?;
        let p = profile(&exposure.poison.name).ok_or_else(|| {
            EngineError::not_implemented(
                "This toxin is not in the native ability-damage profile set",
            )
        })?;
        if p.kind != exposure.poison.kind {
            return Err(EngineError::rule_failure(
                "Exposure delivery does not match the sourced poison profile",
            ));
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
            return Err(EngineError::rule_failure(
                "Resolve each stage once, initial before secondary",
            ));
        }
        if secondary
            && d.class_play.scene.encounter.seconds
                < exposure
                    .seconds
                    .checked_add(60)
                    .ok_or_else(|| EngineError::overflow("Time overflow"))?
        {
            return Err(EngineError::rule_failure(
                "Secondary poison save is not due until one minute after exposure",
            ));
        }
        let target = &exposure.target;
        let actor = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or_else(|| EngineError::missing_evidence("Exposure target unavailable"))?;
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
            let mut next_ledger = d.encounter_ledger.clone();
            crate::item_casting::ledger::sync_poison_effects_to_ledger(&state, &mut next_ledger)?;
            crate::item_casting::ledger::sync_class_feature_daily_pools_to_ledger(
                self,
                d,
                &state,
                &mut next_ledger,
            )?;
            return crate::primitives::sla::finish_ledger_checked(
                state,
                next_ledger,
                true,
                vec![format!(
                    "{target}: no active poison effect from this exposure (dead or poison immune); both stages closed."
                )],
            );
        }
        if actor.body != TargetBody::Living {
            return Err(EngineError::not_implemented(
                "This toxin damage path requires structured living-body HP and ability rules",
            ));
        }
        let die = roll
            .filter(|die| (1..=20).contains(die))
            .ok_or_else(|| EngineError::invalid_input("Supply a Fortitude d20"))?;
        let saved = self.resolve_poison_stage_save(
            d,
            &mut state,
            &PoisonSaveContext {
                index,
                exposure,
                secondary,
                die,
                dc: p.dc,
                other_bonus,
            },
            &mut facts,
        )?;
        if !saved {
            apply_poison_stage_failure(
                PoisonFailureContext {
                    d,
                    index,
                    exposure,
                    profile: &p,
                    secondary,
                    dice,
                },
                &mut state,
                &mut facts,
            )?;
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
        let mut next_ledger = d.encounter_ledger.clone();
        crate::item_casting::ledger::sync_poison_effects_to_ledger(&state, &mut next_ledger)?;
        crate::item_casting::ledger::sync_class_feature_daily_pools_to_ledger(
            self,
            d,
            &state,
            &mut next_ledger,
        )?;
        crate::primitives::sla::finish_ledger_checked(state, next_ledger, saved, facts)
    }
}
