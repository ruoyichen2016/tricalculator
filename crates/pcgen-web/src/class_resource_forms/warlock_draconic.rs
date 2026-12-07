//! Warlock (Eldritch Blast, Single Ray, Invocations, Brimstone, Vitriolic, Entropic,
//! Resilience), Draconic Auras / Adaptation / Voice / Feather Fall / Frightful Presence,
//! Spider Climb, and Hexblade Dark Companion / Cursed Blow / Hamper Magic / Eldritch Erosion forms.

use super::super::forms::{activation_injuries, number, value, FormError, FormResult};
use super::serde_form::{
    checkbox, deserialize_form, from_str, opt_from_str, opt_nonempty, opt_parse_enum, opt_scalar,
    opt_str, parse_enum, scalar,
};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub(super) enum WarlockDraconicOp {
    // Warlock invocations, blasts & essences
    WarlockSuppression,
    WarlockInvocationSuppression,
    WarlockLuckSaveSync,
    WarlockInvocationVision,
    WarlockVoidsenseLocation,
    WarlockFellFlightProfile,
    WarlockBlastDeliver,
    SingleRayDeliver,
    WarlockBlastDismiss,
    WarlockSpiderwalkProfile,
    WarlockWalkUnseenAttack,
    WarlockSkillInvocationDismiss,
    WarlockSkillInvocationStart,
    WarlockResilienceStart,
    WarlockResilienceTurn,
    BrimstoneBurning,
    BrimstoneExtinguish,
    BrimstoneSuppression,
    VitriolicAcid,
    EntropicRangedSpell,
    EntropicTrailSegment,
    EntropicScent,
    // Draconic auras, adaptation, voice, feather fall, frightful presence & spider climb
    DraconicAuraActivate,
    DraconicAuraDismiss,
    DraconicAdaptationShare,
    DraconicAdaptationRescind,
    DraconicAdaptationSuppress,
    DraconicAdaptationSuppressionSource,
    FeatherDescentBegin,
    FeatherDescentAdvance,
    FeatherDescentInterrupt,
    DraconicFeatherFall,
    DragonVoiceActivate,
    DragonVoiceEmit,
    DragonVoiceDisbelief,
    DragonVoiceProof,
    DragonVoiceWarning,
    DragonVoiceSuppress,
    DragonVoiceDismiss,
    DragonVoiceDispel,
    ExternalFrightfulPresence,
    SpiderClimbTraverse,
    DraconicAdaptationActivate,
    DraconicVigorTurn,
    DraconicEnergyShield,
    // Hexblade shadows & ambush magic disruption
    HamperMagicQueue,
    EldritchErosionQueue,
    EldritchErosionClear,
    DarkCompanionSelect,
    DarkCompanionBegin,
    DarkCompanionComplete,
    DarkCompanionMagic,
    DarkCompanionReform,
    DarkCompanionRecall,
    DarkCompanionInterrupt,
    DarkCompanionMove,
    CursedBlowComplete,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
pub(super) struct BrimstoneBurningForm {
    pub(super) target: String,
    #[serde(deserialize_with = "from_str")]
    pub(super) burn_die_one: u32,
    #[serde(deserialize_with = "from_str")]
    pub(super) burn_die_two: u32,
    #[serde(default, deserialize_with = "opt_from_str")]
    pub(super) burn_massive: Option<u32>,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
pub(super) struct ExternalFrightfulPresenceForm {
    pub(super) presence_event: String,
    pub(super) presence_origin: String,
    pub(super) presence_target: String,
    pub(super) presence_source: String,
    #[serde(default, deserialize_with = "checkbox")]
    pub(super) presence_confirmed: bool,
    #[serde(deserialize_with = "from_str")]
    pub(super) presence_radius: u32,
    #[serde(deserialize_with = "from_str")]
    pub(super) presence_dc: i32,
    #[serde(default, deserialize_with = "opt_from_str")]
    pub(super) presence_save: Option<u32>,
    pub(super) presence_condition: String,
    #[serde(deserialize_with = "from_str")]
    pub(super) presence_rounds: u32,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
pub(super) struct DarkCompanionMoveForm {
    #[serde(deserialize_with = "from_str")]
    pub(super) companion_x: i32,
    #[serde(deserialize_with = "from_str")]
    pub(super) companion_y: i32,
    pub(super) movement_mode: String,
    #[serde(deserialize_with = "from_str")]
    pub(super) path_feet: u32,
    pub(super) source: String,
    #[serde(default, deserialize_with = "checkbox")]
    pub(super) actual_route: bool,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
pub(super) struct CursedBlowCompleteForm {
    pub(super) payment_class: String,
    #[serde(deserialize_with = "from_str")]
    pub(super) slot_level: u32,
    #[serde(default, deserialize_with = "opt_nonempty")]
    pub(super) prepared_spell: Option<String>,
    #[serde(deserialize_with = "from_str")]
    pub(super) will_die: u32,
    pub(super) adjudication: String,
}

fn execute_blast_or_ray(
    single_ray: bool,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    let optional = |key: &str| opt_scalar::<u32>(f, key, &format!("Invalid {key}"));
    let damage_roll = opt_scalar::<i64>(f, "blast_damage", "Invalid blast damage")?;
    let defense = pcgen_core::class_play::DefenseRequest {
        effect_roll: optional("ray_effect_die")?,
        target: value(f, "target")?.into(),
        sr_roll: optional("blast_sr")?,
        save_roll: optional("blast_essence_save")?,
        sr_lowered: f.contains_key("sr_lowered"),
        damage_roll,
        massive_roll: optional("blast_massive")?,
        ..Default::default()
    };
    let ray = pcgen_core::warlock::EldritchBlastDelivery {
        repelling: if f.contains_key("repelling_facts") {
            Some(pcgen_core::warlock::RepellingImpact {
                distance_die: number(f, "repelling_die")?,
                travelled_feet: number(f, "repelling_feet")?,
                destination_x: scalar(f, "repelling_x")?,
                destination_y: scalar(f, "repelling_y")?,
                directly_away: f.contains_key("repelling_away"),
                solid_collision: f.contains_key("repelling_collision"),
                collision_dice: value(f, "repelling_dice")?
                    .split_whitespace()
                    .map(|die| {
                        die.parse::<u32>()
                            .map_err(|_| FormError::invalid_field("Invalid collision d6"))
                    })
                    .collect::<Result<Vec<_>, _>>()?,
            })
        } else {
            None
        },
        casting: value(f, "blast_casting")?.into(),
        attack_die: number(f, "blast_attack")?,
        confirmation: optional("blast_confirmation")?,
        target_in_melee: f.contains_key("target_in_melee"),
        concealment: number(f, "blast_concealment")?,
        concealment_die: optional("blast_concealment_die")?,
        incorporeal_die: optional("blast_incorporeal_die")?,
        defense,
    };
    if single_ray {
        let nonvisual = ray.concealment;
        if let Some(visual) = optional("ray_visual_chance")? {
            Ok(engine.deliver_single_ray_with_concealment_components(
                d,
                &ray.into(),
                visual,
                nonvisual,
            )?)
        } else {
            Ok(engine.deliver_single_ray_with_concealment_kind(
                d,
                &ray.into(),
                f.contains_key("ray_visual_concealment"),
            )?)
        }
    } else {
        Ok(engine.deliver_eldritch_blast_with_concealment_components(
            d,
            &ray,
            optional("blast_visual_chance")?.unwrap_or(0),
            ray.concealment,
        )?)
    }
}

pub(super) fn execute(
    op: WarlockDraconicOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    use WarlockDraconicOp as Op;
    match op {
        Op::WarlockSuppression
        | Op::WarlockInvocationSuppression
        | Op::WarlockLuckSaveSync
        | Op::WarlockInvocationVision
        | Op::WarlockVoidsenseLocation
        | Op::WarlockFellFlightProfile
        | Op::WarlockBlastDeliver
        | Op::SingleRayDeliver
        | Op::WarlockBlastDismiss
        | Op::WarlockSpiderwalkProfile
        | Op::WarlockWalkUnseenAttack
        | Op::WarlockSkillInvocationDismiss
        | Op::WarlockResilienceStart
        | Op::WarlockResilienceTurn
        | Op::BrimstoneBurning
        | Op::BrimstoneExtinguish
        | Op::BrimstoneSuppression
        | Op::VitriolicAcid
        | Op::EntropicRangedSpell
        | Op::EntropicTrailSegment
        | Op::EntropicScent => execute_warlock(op, engine, d, f),
        Op::WarlockSkillInvocationStart => execute_warlock_skill_invocation_start(engine, d, f),
        Op::DraconicAuraActivate
        | Op::DraconicAuraDismiss
        | Op::DraconicAdaptationShare
        | Op::DraconicAdaptationRescind
        | Op::DraconicAdaptationSuppress
        | Op::DraconicAdaptationSuppressionSource
        | Op::DraconicAdaptationActivate
        | Op::DraconicVigorTurn
        | Op::DraconicEnergyShield => execute_draconic_auras_and_adaptation(op, engine, d, f),
        Op::FeatherDescentBegin
        | Op::FeatherDescentAdvance
        | Op::FeatherDescentInterrupt
        | Op::DraconicFeatherFall
        | Op::ExternalFrightfulPresence
        | Op::SpiderClimbTraverse => execute_draconic_descent_and_presence(op, engine, d, f),
        Op::DragonVoiceActivate
        | Op::DragonVoiceEmit
        | Op::DragonVoiceDisbelief
        | Op::DragonVoiceProof
        | Op::DragonVoiceWarning
        | Op::DragonVoiceSuppress
        | Op::DragonVoiceDismiss
        | Op::DragonVoiceDispel => execute_dragon_voice(op, engine, d, f),
        Op::HamperMagicQueue
        | Op::EldritchErosionQueue
        | Op::EldritchErosionClear
        | Op::DarkCompanionSelect
        | Op::DarkCompanionBegin
        | Op::DarkCompanionComplete
        | Op::DarkCompanionMagic
        | Op::DarkCompanionReform
        | Op::DarkCompanionRecall
        | Op::DarkCompanionInterrupt
        | Op::DarkCompanionMove
        | Op::CursedBlowComplete => execute_hexblade_and_ambush(op, engine, d, f),
    }
}

fn execute_warlock(
    op: WarlockDraconicOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    use WarlockDraconicOp as Op;
    match op {
        Op::WarlockSuppression => {
            Ok(engine.record_warlock_supernatural_suppression(d, f.contains_key("suppressed"))?)
        }
        Op::WarlockInvocationSuppression => {
            Ok(engine.record_warlock_invocation_suppression(d, f.contains_key("suppressed"))?)
        }
        Op::WarlockLuckSaveSync => {
            Ok(engine.synchronize_warlock_luck_saves(d, f.contains_key("exclude_invocation"))?)
        }
        Op::WarlockInvocationVision => Ok(engine.warlock_invocation_vision(
            d,
            &pcgen_core::warlock::InvocationVisionRequest {
                target: value(f, "target")?.into(),
                otherwise_visible: f.contains_key("otherwise_visible"),
                unlit: f.contains_key("unlit"),
                magical_darkness: f.contains_key("magical_darkness"),
                invisible: f.contains_key("invisible"),
            },
        )?),
        Op::WarlockVoidsenseLocation => Ok(engine.warlock_voidsense_location(
            d,
            value(f, "target")?,
            f.contains_key("nonvisual_conditions_allow"),
        )?),
        Op::WarlockFellFlightProfile => Ok(engine.warlock_fell_flight_profile(d)?),
        Op::WarlockBlastDeliver => execute_blast_or_ray(false, engine, d, f),
        Op::SingleRayDeliver => execute_blast_or_ray(true, engine, d, f),
        Op::WarlockBlastDismiss => Ok(engine.dismiss_warlock_blast_effect(
            d,
            value(f, "blast_casting")?,
            f.contains_key("standard_available"),
            f.contains_key("gesture_available"),
        )?),
        Op::WarlockSpiderwalkProfile => {
            Ok(engine.warlock_spiderwalk_profile(d, f.contains_key("hands_free"))?)
        }
        Op::WarlockWalkUnseenAttack => Ok(engine.record_walk_unseen_hostile_action(
            d,
            value(f, "source")?,
            f.contains_key("direct_attack_or_foe_spell"),
        )?),
        Op::WarlockSkillInvocationDismiss => Ok(engine.dismiss_warlock_skill_invocation(
            d,
            value(f, "invocation")?,
            f.contains_key("standard_available"),
        )?),
        Op::WarlockResilienceStart => Ok(engine.activate_warlock_resilience(d)?),
        Op::WarlockResilienceTurn => {
            Ok(engine.resolve_warlock_resilience_turn(d, number(f, "eligible_wounds")?)?)
        }
        Op::BrimstoneBurning => {
            let req: BrimstoneBurningForm = deserialize_form(f)?;
            Ok(engine.resolve_brimstone_burning(
                d,
                &req.target,
                [req.burn_die_one, req.burn_die_two],
                req.burn_massive,
            )?)
        }
        Op::BrimstoneExtinguish => Ok(engine.extinguish_actor_brimstone(
            d,
            value(f, "target")?,
            f.contains_key("full_round_available"),
        )?),
        Op::BrimstoneSuppression => Ok(engine.record_brimstone_suppression(
            d,
            value(f, "burn_casting")?,
            f.contains_key("suppressed"),
        )?),
        Op::VitriolicAcid => Ok(engine.resolve_vitriolic_acid(
            d,
            value(f, "acid_casting")?,
            [number(f, "acid_die_one")?, number(f, "acid_die_two")?],
            None,
        )?),
        Op::EntropicRangedSpell => Ok(engine.resolve_entropic_ranged_spell(
            d,
            value(f, "incoming_casting")?,
            f.contains_key("requires_ranged_attack"),
            f.contains_key("otherwise_hit"),
            number(f, "ward_percentile")?,
        )?),
        Op::EntropicTrailSegment => {
            Ok(engine.record_entropic_trail_segment(d, value(f, "trail_segment")?)?)
        }
        Op::EntropicScent => Ok(engine.entropic_scent_interaction(
            d,
            if f.contains_key("scent_tracking") {
                Some(value(f, "trail_segment")?)
            } else {
                None
            },
            f.contains_key("ordinary_scent_success"),
        )?),
        _ => Err(FormError::invalid_field("Unknown operation")),
    }
}

fn execute_warlock_skill_invocation_start(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    let optional = |key: &str| opt_scalar::<u32>(f, key, &format!("Invalid {key}"));
    let armor = pcgen_core::magic::ArmorContext {
        armor: parse_enum(f, "armor_weight", "Invalid armor weight")?,
        shield: parse_enum(f, "shield_weight", "Invalid shield weight")?,
        armor_failure: number(f, "armor_failure")?,
        shield_failure: number(f, "shield_failure")?,
    };
    let mut injuries = vec![];
    for index in 0..4 {
        let hit_key = format!("invocation_injury_{index}");
        let die_key = format!("invocation_injury_die_{index}");
        let hit = f.get(&hit_key).map(|value| value.trim()).unwrap_or("");
        let roll = f.get(&die_key).map(|value| value.trim()).unwrap_or("");
        if hit.is_empty() && roll.is_empty() {
            continue;
        }
        if hit.is_empty() {
            return Err(FormError::invalid_field(
                "Supply the invocation injury hit ID",
            ));
        }
        injuries.push(pcgen_core::warlock::InvocationInjury {
            hit_id: hit.into(),
            die: roll
                .parse()
                .map_err(|_| FormError::invalid_field("Invalid invocation injury d20"))?,
        });
    }
    let save = opt_parse_enum(f, "luck_save", "Invalid invocation save type")?;
    let blast_shape = opt_parse_enum(f, "blast_shape", "Invalid blast shape")?;
    let blast_essence = opt_parse_enum(f, "blast_essence", "Invalid blast essence")?;
    Ok(engine.activate_warlock_skill_invocation(
        d,
        &pcgen_core::warlock::SkillInvocationActivation {
            name: value(f, "invocation")?.into(),
            blast_shape,
            blast_essence,
            save,
            armor,
            standard_available: f.contains_key("standard_available"),
            somatic_available: f.contains_key("somatic_available"),
            defensive_die: optional("defensive_die")?,
            failure_die: optional("failure_die")?,
            injuries,
        },
    )?)
}

fn execute_draconic_auras_and_adaptation(
    op: WarlockDraconicOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    use WarlockDraconicOp as Op;
    match op {
        Op::DraconicAuraActivate => Ok(
            engine.activate_draconic_aura(d, parse_enum(f, "aura", "Invalid Draconic Aura")?)?
        ),
        Op::DraconicAuraDismiss => Ok(engine.dismiss_draconic_aura(d)?),
        Op::DraconicAdaptationShare => Ok(engine.share_extraordinary_draconic_adaptation(
            d,
            f.iter()
                .filter(|(key, _)| key.starts_with("adaptation_recipient_"))
                .map(|(_, target)| target.clone())
                .collect(),
        )?),
        Op::DraconicAdaptationRescind => Ok(engine.rescind_draconic_adaptation(d)?),
        Op::DraconicAdaptationSuppress => {
            Ok(engine
                .record_draconic_adaptation_magic_suppression(d, f.contains_key("suppressed"))?)
        }
        Op::DraconicAdaptationSuppressionSource => Ok(engine
            .record_draconic_adaptation_suppression_source(
                d,
                value(f, "suppression_target")?,
                value(f, "suppression_source")?,
                f.contains_key("source_present"),
            )?),
        Op::DraconicAdaptationActivate => {
            let defensive = opt_scalar(f, "defensive_die", "Invalid defensive Concentration d20")?;
            let mut injuries = activation_injuries(f, "adaptation_activation_injury_")?;
            injuries.extend(activation_injuries(f, "adaptation_native_injury_")?);
            if let Some(hit) = f.get("injury_hit_id").filter(|hit| !hit.trim().is_empty()) {
                injuries.push(pcgen_core::spelltheft::SpellLikeActivationInjury {
                    hit_id: hit.clone(),
                    die: number(f, "injury_die")?,
                });
            }
            let recipients = f
                .iter()
                .filter(|(key, _)| key.starts_with("adaptation_spell_recipient_"))
                .map(|(_, target)| target.clone())
                .collect();
            let environment: Vec<pcgen_core::spelltheft::SpellLikeEnvironmentCheck> = f
                .get("adaptation_environment")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    serde_json::from_str(value).map_err(|error| {
                        FormError::invalid_field(format!(
                            "Invalid actual adaptation environment checks: {error}"
                        ))
                    })
                })
                .transpose()?
                .unwrap_or_default();
            Ok(engine.activate_draconic_adaptation_with_context(
                d,
                defensive,
                f.contains_key("threats_resolved"),
                &injuries,
                &recipients,
                &environment,
            )?)
        }
        Op::DraconicVigorTurn => {
            Ok(engine.resolve_draconic_vigor_turn(d, number(f, "eligible_hit_point_loss")?)?)
        }
        Op::DraconicEnergyShield => Ok(engine.resolve_draconic_energy_shield(
            d,
            value(f, "hit_id")?,
            parse_enum(f, "contact", "Invalid Energy Shield contact")?,
        )?),
        _ => Err(FormError::invalid_field("Unknown operation")),
    }
}

fn execute_draconic_descent_and_presence(
    op: WarlockDraconicOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    use WarlockDraconicOp as Op;
    match op {
        Op::FeatherDescentBegin => Ok(engine.begin_draconic_feather_descent(
            d,
            value(f, "descent_casting")?,
            number(f, "descent_height")?,
        )?),
        Op::FeatherDescentAdvance => {
            Ok(engine.advance_draconic_feather_descent(d, number(f, "descent_seconds")?)?)
        }
        Op::FeatherDescentInterrupt => {
            Ok(engine.interrupt_draconic_feather_descent(d, value(f, "descent_source")?)?)
        }
        Op::DraconicFeatherFall => {
            let defensive = opt_scalar(
                f,
                "fall_defensive_die",
                "Invalid defensive Concentration d20",
            )?;
            let mut injuries = activation_injuries(f, "fall_activation_injury_")?;
            injuries.extend(activation_injuries(f, "fall_native_injury_")?);
            let environment: Vec<pcgen_core::spelltheft::SpellLikeEnvironmentCheck> = f
                .get("fall_environment")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    serde_json::from_str(value).map_err(|error| {
                        FormError::invalid_field(format!(
                            "Invalid actual Feather Fall environment checks: {error}"
                        ))
                    })
                })
                .transpose()?
                .unwrap_or_default();
            Ok(engine.activate_draconic_feather_fall(
                d,
                pcgen_engine::dragon_adaptation::DraconicFeatherFallRequest {
                    free_fall_confirmed: f.contains_key("fall_free_fall"),
                    load_confirmed: f.contains_key("fall_load"),
                    defensive_die: defensive,
                    threats_resolved: f.contains_key("fall_threats_resolved"),
                    injuries: &injuries,
                    environment: &environment,
                },
            )?)
        }
        Op::ExternalFrightfulPresence => {
            let req: ExternalFrightfulPresenceForm = deserialize_form(f)?;
            Ok(engine.resolve_external_frightful_presence(
                d,
                &pcgen_core::fear::FrightfulPresenceRequest {
                    event: req.presence_event,
                    origin: req.presence_origin,
                    target: req.presence_target,
                    source: req.presence_source,
                    trigger_and_eligibility_confirmed: req.presence_confirmed,
                    radius_feet: req.presence_radius,
                    dc: req.presence_dc,
                    save_die: req.presence_save,
                    failed_condition: req.presence_condition,
                    duration_rounds: req.presence_rounds,
                },
            )?)
        }
        Op::SpiderClimbTraverse => Ok(engine.traverse_spider_climb(
            d,
            pcgen_engine::dragon_adaptation::SpiderClimbRequest {
                source: parse_enum(f, "climb_source", "Invalid Spider Climb source")?,
                surface: parse_enum(f, "climb_surface", "Invalid climbing surface")?,
                distance_feet: number(f, "climb_distance")?,
                both_hands_free: f.contains_key("both_hands_free"),
                running: false,
                movement_interruptions_resolved: f.contains_key("movement_interruptions_resolved"),
            },
        )?),
        _ => Err(FormError::invalid_field("Unknown operation")),
    }
}

fn execute_dragon_voice(
    op: WarlockDraconicOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    use WarlockDraconicOp as Op;
    match op {
        Op::DragonVoiceActivate => {
            let die = opt_scalar(
                f,
                "voice_defensive_die",
                "Invalid defensive Concentration roll",
            )?;
            let mut injuries = activation_injuries(f, "voice_activation_injury_")?;
            injuries.extend(activation_injuries(f, "voice_native_injury_")?);
            if let Some(hit) = f
                .get("voice_injury_hit")
                .filter(|hit| !hit.trim().is_empty())
            {
                injuries.push(pcgen_core::spelltheft::SpellLikeActivationInjury {
                    hit_id: hit.clone(),
                    die: number(f, "voice_injury_die")?,
                });
            }
            let environment: Vec<pcgen_core::spelltheft::SpellLikeEnvironmentCheck> = f
                .get("voice_environment")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    serde_json::from_str(value).map_err(|error| {
                        FormError::invalid_field(format!(
                            "Invalid actual Ventriloquism environment checks: {error}"
                        ))
                    })
                })
                .transpose()?
                .unwrap_or_default();
            let recipients = f
                .iter()
                .filter(|(key, _)| key.starts_with("voice_recipient_"))
                .map(|(_, target)| target.clone())
                .collect();
            Ok(engine.activate_draconic_ventriloquism_with_sharing(
                d,
                pcgen_engine::dragon_voice::DraconicVentriloquismActivation {
                    x: scalar(f, "voice_x")?,
                    y: scalar(f, "voice_y")?,
                    line_of_effect: f.contains_key("voice_line_of_effect"),
                    defensive_die: die,
                    threats_resolved: f.contains_key("voice_threats_resolved"),
                    injuries: &injuries,
                    environment: &environment,
                    recipients: Some(&recipients),
                },
            )?)
        }
        Op::DragonVoiceEmit => Ok(engine.emit_draconic_ventriloquism(
            d,
            pcgen_engine::dragon_voice::DraconicVentriloquismEmission {
                key: value(f, "projection_id")?,
                sound: value(f, "voice_sound")?,
                language: opt_str(f, "voice_language"),
                normally_vocalizable: f.contains_key("voice_vocalizable"),
                heard: f
                    .iter()
                    .filter(|(key, _)| key.starts_with("voice_listener_"))
                    .map(|(_, listener)| listener.clone())
                    .collect(),
                source: value(f, "voice_hearing_source")?,
            },
        )?),
        Op::DragonVoiceDisbelief => Ok(engine.disbelieve_draconic_ventriloquism_with_warning(
            d,
            value(f, "projection_id")?,
            value(f, "voice_observer")?,
            number(f, "voice_save")?,
            f.contains_key("voice_interacted"),
            f.contains_key("voice_use_warning"),
        )?),
        Op::DragonVoiceProof => Ok(engine.record_ventriloquism_proof(
            d,
            value(f, "projection_id")?,
            value(f, "voice_proof_listener")?,
            value(f, "voice_proof_source")?,
            f.contains_key("voice_proof_confirmed"),
        )?),
        Op::DragonVoiceWarning => Ok(engine.record_ventriloquism_warning(
            d,
            value(f, "projection_id")?,
            value(f, "voice_warning_from")?,
            value(f, "voice_warning_listener")?,
            value(f, "voice_warning_source")?,
            f.contains_key("voice_warning_communicated"),
        )?),
        Op::DragonVoiceSuppress => Ok(engine.record_ventriloquism_suppression(
            d,
            value(f, "projection_id")?,
            value(f, "voice_suppression_source")?,
            f.contains_key("voice_suppression_present"),
        )?),
        Op::DragonVoiceDismiss => {
            Ok(engine.dismiss_draconic_ventriloquism(d, value(f, "projection_id")?)?)
        }
        Op::DragonVoiceDispel => {
            let die = opt_scalar(f, "voice_dispel_die", "Invalid dispel-check d20")?;
            Ok(engine.dispel_draconic_ventriloquism(
                d,
                value(f, "projection_id")?,
                value(f, "voice_dispel_casting")?,
                die,
                f.contains_key("voice_dispel_path"),
            )?)
        }
        _ => Err(FormError::invalid_field("Unknown operation")),
    }
}

fn execute_hexblade_and_ambush(
    op: WarlockDraconicOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    use WarlockDraconicOp as Op;
    match op {
        Op::HamperMagicQueue => Ok(engine.queue_hamper_magic_attack(
            d,
            pcgen_core::spelltheft::HamperMagicAttack {
                target: value(f, "target")?.into(),
                dice_forgone: number(f, "dice_forgone")?,
                will_die: number(f, "will_die")?,
                will_bonus: 0,
                adjudication: value(f, "adjudication")?.into(),
            },
        )?),
        Op::EldritchErosionQueue => Ok(engine.queue_eldritch_erosion_attack_with_pool(
            d,
            value(f, "target")?,
            parse_enum(f, "precision", "Invalid ambush precision pool")?,
            value(f, "source")?,
            f.contains_key("before_attack_roll"),
        )?),
        Op::EldritchErosionClear => Ok(engine.clear_eldritch_erosion_attack(d)?),
        Op::DarkCompanionSelect => Ok(engine.select_dark_companion(
            d,
            value(f, "source")?,
            f.contains_key("historical"),
        )?),
        Op::DarkCompanionBegin => Ok(engine.begin_dark_companion_creation(
            d,
            value(f, "source")?,
            f.contains_key("materials_paid"),
        )?),
        Op::DarkCompanionComplete => Ok(engine.complete_dark_companion_creation(
            d,
            [scalar(f, "companion_x")?, scalar(f, "companion_y")?],
            value(f, "source")?,
            f.contains_key("uninterrupted"),
        )?),
        Op::DarkCompanionMagic => Ok(engine.record_dark_companion_magic_cause(
            d,
            value(f, "magic_kind")?,
            value(f, "suppression_cause")?,
            value(f, "source")?,
            f.contains_key("actual_magic"),
        )?),
        Op::DarkCompanionReform => Ok(engine.reform_dark_companion(
            d,
            [scalar(f, "companion_x")?, scalar(f, "companion_y")?],
            value(f, "source")?,
            f.contains_key("actual_return"),
        )?),
        Op::DarkCompanionRecall => Ok(engine.recall_dark_companion(
            d,
            [scalar(f, "companion_x")?, scalar(f, "companion_y")?],
            value(f, "source")?,
            f.contains_key("line_of_effect_lost"),
        )?),
        Op::DarkCompanionInterrupt => Ok(engine.interrupt_dark_companion_creation(
            d,
            value(f, "source")?,
            f.contains_key("actual_interruption"),
        )?),
        Op::DarkCompanionMove => {
            let req: DarkCompanionMoveForm = deserialize_form(f)?;
            Ok(engine.move_dark_companion(
                d,
                [req.companion_x, req.companion_y],
                &req.movement_mode,
                req.path_feet,
                &req.source,
                req.actual_route,
            )?)
        }
        Op::CursedBlowComplete => {
            let req: CursedBlowCompleteForm = deserialize_form(f)?;
            Ok(engine.complete_cursed_blow_payment(
                d,
                &req.payment_class,
                req.slot_level,
                req.prepared_spell.as_deref(),
                req.will_die,
                &req.adjudication,
            )?)
        }
        _ => Err(FormError::invalid_field("Unknown operation")),
    }
}
