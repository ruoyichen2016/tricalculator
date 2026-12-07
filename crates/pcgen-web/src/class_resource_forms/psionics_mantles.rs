//! Divine Mind, Ardent, psionic mantles/auras, psionic focus/reserve, and Lurk forms.

use super::super::forms::{number, value, FormError, FormResult};
use super::serde_form::{
    checkbox, deserialize_form, from_str, opt_nonempty, opt_scalar, opt_serde_str, opt_str,
    parse_enum, scalar,
};
use pcgen_core::magic::{GrappleEscapeOpponent, GrappleEscapeRequest, MantleElement};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub(super) enum PsionicsMantlesOp {
    // Divine Mind / Ardent / Mantles / Auras
    CommunicationRushedDiplomacy,
    PhysicalPowerMantle,
    DivineMindSense,
    ArdentSense,
    DivineMindSenseVisibility,
    EnergyMantleResistance,
    DivineMindForce,
    DivineMindAuraHealing,
    DivineMindEnergy,
    TimeMantleDelayWeapon,
    TimeMantleDamageResolve,
    LoyalDeathTime,
    TimeKnightReconcile,
    PsionicReserveRecord,
    PsionicFocusGain,
    DivineMindFall,
    DivineMindAtonement,
    DivineMindGraceBaseline,
    FeintAcProvenance,
    DivineMindDeceptionFeint,
    PlanarAuraPinpoint,
    DeathAuraObserve,
    AuraMindlinkExchange,
    GrappleEscapeSkill,
    PhysicalPowerCheck,
    DivineMindKnowledge,
    DivineMindAllyPerception,
    DivineMindAllyWeaponAttack,
    DivineMindBasicAuras,
    DivineMindAuraMeditationAbandon,
    DivineMindSourceAlignment,
    DivineMindResistanceBaseline,
    DivineMindTimeSaveBaseline,
    DivineMindAuraSuppression,
    DivineMindPowerCost,
    PsionicDrainChoices,
    // Lurk & External Psionic Focus
    LurkSolidActivate,
    LurkPowerLearn,
    LurkSolidEnd,
    LurkMentalActivate,
    LurkMentalEnd,
    LurkGhostActivate,
    LurkDeceptiveDefense,
    LurkDeceptiveEnd,
    LurkIgnoreConcealmentEnd,
    LurkGhostEnd,
    LurkAlignedEnd,
    LurkConstructsEnd,
    LurkUndeadEnd,
    ExternalPsionicFocus,
    LurkPowerCost,
    LurkStygianActivate,
    LurkStygianResistance,
    LurkStygianPrepare,
    LurkStygianEnd,
    LurkPowerDrainActivate,
    LurkPowerDrainEnd,
    LurkSynapticPrepare,
    LurkSynapticEnd,
    LurkStunningPrepare,
    LurkStunningEnd,
    LurkUnfocusingPrepare,
    LurkUnfocusingEnd,
    LurkPlanarEnd,
    LurkPlanarRoll,
    LurkExtraSneakEnd,
    LurkAugmentsActivate,
    LurkSolidMentalActivate,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
pub(super) struct PsionicReserveRecordForm {
    #[serde(deserialize_with = "from_str")]
    pub(super) available: u32,
    pub(super) source: String,
    #[serde(default, deserialize_with = "checkbox")]
    pub(super) actual_reserve: bool,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
pub(super) struct PsionicFocusGainForm {
    #[serde(deserialize_with = "from_str")]
    pub(super) die: u32,
    pub(super) source: String,
    #[serde(default, deserialize_with = "checkbox")]
    pub(super) actual_context: bool,
    #[serde(default, deserialize_with = "opt_serde_str")]
    pub(super) mantle_element: Option<MantleElement>,
    #[serde(default, deserialize_with = "opt_nonempty")]
    pub(super) fate_mantle_class: Option<String>,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
pub(super) struct DivineMindResistanceBaselineForm {
    pub(super) target: String,
    #[serde(deserialize_with = "from_str")]
    pub(super) fortitude: u32,
    #[serde(deserialize_with = "from_str")]
    pub(super) reflex: u32,
    #[serde(deserialize_with = "from_str")]
    pub(super) will: u32,
    pub(super) source: String,
    #[serde(default, deserialize_with = "checkbox")]
    pub(super) conditional_excluded: bool,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
pub(super) struct LurkPowerLearnForm {
    #[serde(deserialize_with = "from_str")]
    pub(super) lurk_learning_level: u32,
    pub(super) lurk_power: String,
    #[serde(deserialize_with = "from_str")]
    pub(super) lurk_learning_intelligence: i32,
    pub(super) lurk_learning_source: String,
    #[serde(default, deserialize_with = "checkbox")]
    pub(super) lurk_historical_confirmed: bool,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
pub(super) struct ExternalPsionicFocusForm {
    pub(super) target: String,
    #[serde(deserialize_with = "from_str")]
    pub(super) actual_pp: u32,
    #[serde(default, deserialize_with = "checkbox")]
    pub(super) actual_focus: bool,
    #[serde(default, deserialize_with = "checkbox")]
    pub(super) actual_acquisition: bool,
    pub(super) source: String,
}

pub(super) fn execute(
    op: PsionicsMantlesOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    use PsionicsMantlesOp as Op;
    match op {
        Op::CommunicationRushedDiplomacy
        | Op::PhysicalPowerMantle
        | Op::DivineMindSense
        | Op::ArdentSense
        | Op::DivineMindSenseVisibility
        | Op::EnergyMantleResistance
        | Op::DivineMindForce
        | Op::DivineMindAuraHealing
        | Op::DivineMindEnergy
        | Op::TimeMantleDelayWeapon
        | Op::TimeMantleDamageResolve
        | Op::LoyalDeathTime
        | Op::TimeKnightReconcile
        | Op::PsionicReserveRecord
        | Op::PsionicFocusGain => execute_mantle_activation_and_focus(op, engine, d, f),
        Op::DivineMindFall
        | Op::DivineMindAtonement
        | Op::DivineMindGraceBaseline
        | Op::FeintAcProvenance
        | Op::DivineMindDeceptionFeint
        | Op::PlanarAuraPinpoint
        | Op::DeathAuraObserve
        | Op::AuraMindlinkExchange
        | Op::DivineMindAuraMeditationAbandon
        | Op::DivineMindSourceAlignment
        | Op::DivineMindResistanceBaseline
        | Op::DivineMindTimeSaveBaseline
        | Op::DivineMindAuraSuppression
        | Op::DivineMindPowerCost
        | Op::PsionicDrainChoices => execute_divine_mind_state(op, engine, d, f),
        Op::DivineMindBasicAuras => execute_divine_mind_basic_auras(engine, d, f),
        Op::GrappleEscapeSkill => execute_grapple_escape_skill(engine, d, f),
        Op::PhysicalPowerCheck
        | Op::DivineMindKnowledge
        | Op::DivineMindAllyPerception
        | Op::DivineMindAllyWeaponAttack => execute_mantle_checks(op, engine, d, f),
        Op::LurkSolidActivate
        | Op::LurkPowerLearn
        | Op::LurkSolidEnd
        | Op::LurkMentalActivate
        | Op::LurkMentalEnd
        | Op::LurkGhostActivate
        | Op::LurkDeceptiveDefense
        | Op::LurkDeceptiveEnd
        | Op::LurkIgnoreConcealmentEnd
        | Op::LurkGhostEnd
        | Op::LurkAlignedEnd
        | Op::LurkConstructsEnd
        | Op::LurkUndeadEnd
        | Op::ExternalPsionicFocus
        | Op::LurkPowerCost => execute_lurk_core(op, engine, d, f),
        Op::LurkStygianActivate
        | Op::LurkStygianResistance
        | Op::LurkStygianPrepare
        | Op::LurkStygianEnd
        | Op::LurkPowerDrainActivate
        | Op::LurkPowerDrainEnd
        | Op::LurkSynapticPrepare
        | Op::LurkSynapticEnd
        | Op::LurkStunningPrepare
        | Op::LurkStunningEnd
        | Op::LurkUnfocusingPrepare
        | Op::LurkUnfocusingEnd
        | Op::LurkPlanarEnd
        | Op::LurkPlanarRoll
        | Op::LurkExtraSneakEnd
        | Op::LurkSolidMentalActivate => execute_lurk_augments(op, engine, d, f),
        Op::LurkAugmentsActivate => execute_lurk_augments_activate(engine, d, f),
    }
}

fn execute_mantle_activation_and_focus(
    op: PsionicsMantlesOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    use PsionicsMantlesOp as Op;
    match op {
        Op::CommunicationRushedDiplomacy => Ok(engine.rushed_communication_diplomacy(
            d,
            &pcgen_core::social::RushedDiplomacyRequest {
                event: value(f, "event")?.into(),
                target: value(f, "target")?.into(),
                die: number(f, "die")?,
                initial: parse_enum(f, "initial", "Invalid initial attitude")?,
                target_languages: value(f, "target_languages")?
                    .split(',')
                    .map(|language| language.trim().into())
                    .collect(),
                audible: f.contains_key("audible"),
                actual_context: f.contains_key("actual_context"),
                source: value(f, "source")?.into(),
            },
        )?),
        Op::PhysicalPowerMantle => Ok(engine.activate_physical_power_mantle(
            d,
            parse_enum(f, "physical_ability", "Invalid physical ability")?,
            value(f, "source")?,
            f.contains_key("actual_action"),
        )?),
        Op::DivineMindSense => Ok(engine.select_divine_mind_sense(
            d,
            parse_enum(f, "sense_choice", "Invalid mantle sense choice")?,
            value(f, "source")?,
        )?),
        Op::ArdentSense => Ok(engine.select_ardent_sense(
            d,
            parse_enum(f, "sense_choice", "Invalid mantle sense choice")?,
            value(f, "source")?,
        )?),
        Op::DivineMindSenseVisibility => Ok(engine.divine_mind_sense_visibility(
            d,
            pcgen_engine::mantle_senses::MantleSenseVisibilityRequest {
                target: value(f, "target")?,
                light_source: opt_str(f, "light_source"),
                bright: number(f, "bright")?,
                shadowy: number(f, "shadowy")?,
                magical_darkness: false,
                invisible: f.contains_key("invisible"),
                otherwise_visible: f.contains_key("otherwise_visible"),
                source: value(f, "source")?,
            },
        )?),
        Op::EnergyMantleResistance => Ok(engine.activate_energy_mantle_resistance_from_class(
            d,
            parse_enum(f, "energy_type", "Invalid energy type")?,
            value(f, "source")?,
            f.contains_key("actual_action"),
            opt_str(f, "energy_class"),
        )?),
        Op::DivineMindForce => Ok(engine.activate_divine_mind_force(
            d,
            value(f, "source")?,
            f.contains_key("actual_action"),
        )?),
        Op::DivineMindAuraHealing => Ok(engine.resolve_divine_mind_aura_healing(
            d,
            value(f, "target")?,
            parse_enum(f, "healing_aura", "Invalid healing aura")?,
            scalar(f, "started")?,
            value(f, "source")?,
            f.contains_key("actual_continuous"),
        )?),
        Op::DivineMindEnergy => Ok(engine.select_divine_mind_aura_energy(
            d,
            parse_enum(f, "energy_type", "Invalid energy type")?,
            value(f, "source")?,
            f.contains_key("actual_activation"),
        )?),
        Op::TimeMantleDelayWeapon => Ok(engine.delay_time_mantle_weapon_damage(
            d,
            value(f, "hit")?,
            value(f, "source")?,
            f.contains_key("actual_context"),
        )?),
        Op::TimeMantleDamageResolve => {
            Ok(engine.resolve_time_mantle_delayed_damage(d, value(f, "hit")?)?)
        }
        Op::LoyalDeathTime => Ok(engine.declare_loyal_death_time(
            d,
            value(f, "hit")?,
            value(f, "source")?,
            f.contains_key("body_intact"),
        )?),
        Op::TimeKnightReconcile => Ok(engine.reconcile_time_knight_resources(
            d,
            value(f, "hit")?,
            parse_enum(f, "choice", "Invalid impact/settlement context choice")?,
            value(f, "source")?,
            f.contains_key("actual_ruling"),
        )?),
        Op::PsionicReserveRecord => {
            let req: PsionicReserveRecordForm = deserialize_form(f)?;
            Ok(engine.record_actual_psionic_reserve(
                d,
                req.available,
                &req.source,
                req.actual_reserve,
            )?)
        }
        Op::PsionicFocusGain => {
            let req: PsionicFocusGainForm = deserialize_form(f)?;
            Ok(engine.gain_psionic_focus_with_fate(
                d,
                req.die,
                &req.source,
                req.actual_context,
                req.mantle_element,
                req.fate_mantle_class.as_deref(),
            )?)
        }
        _ => Err(FormError::invalid_field("Unknown operation")),
    }
}

fn execute_divine_mind_state(
    op: PsionicsMantlesOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    use PsionicsMantlesOp as Op;
    match op {
        Op::DivineMindFall => Ok(engine.record_divine_mind_fall(
            d,
            value(f, "source")?,
            f.contains_key("actual_gross_violation"),
        )?),
        Op::DivineMindAtonement => Ok(engine.record_divine_mind_atonement(
            d,
            value(f, "source")?,
            f.contains_key("actual_completed_atonement"),
        )?),
        Op::DivineMindGraceBaseline => Ok(engine.record_divine_mind_grace_baseline(
            d,
            scalar(f, "included")?,
            value(f, "source")?,
            f.contains_key("actual_total"),
        )?),
        Op::FeintAcProvenance => Ok(engine.record_feint_ac_provenance(
            d,
            value(f, "target")?,
            scalar(f, "included_dodge")?,
            value(f, "source")?,
            f.contains_key("actual_complete_ac"),
        )?),
        Op::DivineMindDeceptionFeint => Ok(engine.feint_with_deception_aura_action(
            d,
            pcgen_engine::divine_mind::DeceptionAuraFeintRequest {
                target: value(f, "target")?,
                die: number(f, "die")?,
                opposed_die: number(f, "opposed_die")?,
                spend_focus: f.contains_key("spend_focus"),
                source: value(f, "source")?,
                actual_context: f.contains_key("actual_context"),
            },
            opt_str(f, "feint_action"),
        )?),
        Op::PlanarAuraPinpoint => Ok(engine.pinpoint_planar_aura_creature(
            d,
            value(f, "event")?,
            value(f, "target")?,
            value(f, "source")?,
            f.contains_key("actual_creature"),
        )?),
        Op::DeathAuraObserve => Ok(engine.observe_death_aura(
            d,
            value(f, "event")?,
            value(f, "observer")?,
            value(f, "target")?,
            value(f, "source")?,
            f.contains_key("actual_target"),
        )?),
        Op::AuraMindlinkExchange => Ok(engine.record_aura_mindlink_exchange(
            d,
            pcgen_engine::divine_mind::AuraMindlinkExchangeRequest {
                event: value(f, "event")?,
                sender: value(f, "sender")?,
                recipient: value(f, "recipient")?,
                message: value(f, "message")?,
                source: value(f, "source")?,
                actual_exchange: f.contains_key("actual_exchange"),
            },
        )?),
        Op::DivineMindAuraMeditationAbandon => {
            Ok(engine.abandon_divine_mind_aura_meditation(d, value(f, "source")?)?)
        }
        Op::DivineMindSourceAlignment => Ok(engine.record_divine_mind_source_alignment(
            d,
            value(f, "actor")?,
            value(f, "alignment")?,
            value(f, "source")?,
            f.contains_key("actual"),
        )?),
        Op::DivineMindResistanceBaseline => {
            let req: DivineMindResistanceBaselineForm = deserialize_form(f)?;
            Ok(engine.record_divine_mind_resistance_baseline(
                d,
                &req.target,
                [req.fortitude, req.reflex, req.will],
                &req.source,
                req.conditional_excluded,
            )?)
        }
        Op::DivineMindTimeSaveBaseline => Ok(engine.record_divine_mind_time_save_baseline(
            d,
            value(f, "target")?,
            scalar(f, "included")?,
            value(f, "source")?,
            f.contains_key("actual_total"),
        )?),
        Op::DivineMindAuraSuppression => Ok(engine.record_divine_mind_aura_suppression(
            d,
            f.contains_key("suppressed"),
            value(f, "source")?,
        )?),
        Op::DivineMindPowerCost => Ok(engine.record_divine_mind_power_cost(
            d,
            value(f, "power_name")?,
            number(f, "base_pp_cost")?,
            value(f, "source")?,
        )?),
        Op::PsionicDrainChoices => Ok(engine.record_psionic_drain_choices(
            d,
            value(f, "target")?,
            if value(f, "target")? == "self" {
                value(f, "power_loss_resources")?
                    .split(';')
                    .map(str::trim)
                    .filter(|entry| !entry.is_empty())
                    .map(str::to_owned)
                    .collect()
            } else {
                value(f, "power_loss_resources")?
                    .split_whitespace()
                    .map(str::to_owned)
                    .collect()
            },
            value(f, "source")?,
        )?),
        _ => Err(FormError::invalid_field("Unknown operation")),
    }
}

fn execute_divine_mind_basic_auras(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    use pcgen_core::magic::DivineMindAura::*;
    let auras = [
        ("attack", Attack),
        ("defense", Defense),
        ("perception", Perception),
        ("conflict", Conflict),
        ("time", Time),
        ("good", Good),
        ("evil", Evil),
        ("magic", Magic),
        ("law", Law),
        ("chaos", Chaos),
        ("guardian", Guardian),
        ("knowledge", Knowledge),
        ("deception", Deception),
        ("pain_and_suffering", PainAndSuffering),
        ("physical_power", PhysicalPower),
        ("freedom", Freedom),
        ("life", Life),
        ("mental_power", MentalPower),
        ("communication", Communication),
        ("death", Death),
        ("the_planes", ThePlanes),
        ("justice", Justice),
        ("energy", Energy),
        ("creation", Creation),
        ("natural_world", NaturalWorld),
        ("repose", Repose),
        ("force", Force),
        ("elements", Elements),
        ("light_and_darkness", LightAndDarkness),
        ("corruption_and_madness", CorruptionAndMadness),
        ("destruction", Destruction),
        ("fate", Fate),
        ("consumption", Consumption),
    ]
    .into_iter()
    .filter_map(|(key, aura)| f.contains_key(key).then_some(aura))
    .collect::<Vec<_>>();
    let started = opt_scalar(f, "meditation_started", "Invalid meditation start second")?;
    if value(f, "method")? == "begin_meditation" {
        Ok(engine.begin_divine_mind_aura_meditation(
            d,
            &auras,
            value(f, "source")?,
            f.contains_key("actual_context"),
        )?)
    } else {
        let energy = if auras.contains(&Energy) {
            Some(parse_enum(
                f,
                "activation_energy",
                "Select cold, electricity or fire for Energy aura",
            )?)
        } else {
            None
        };
        let element = if auras.contains(&Elements) {
            Some(parse_enum(
                f,
                "activation_element",
                "Select air, earth, fire or water for Elements aura",
            )?)
        } else {
            None
        };
        Ok(engine.change_divine_mind_auras_with_options(
            d,
            pcgen_engine::divine_mind::DivineMindAuraChangeRequest {
                auras: &auras,
                method: value(f, "method")?,
                meditation_started: started,
                source: value(f, "source")?,
                actual_context: f.contains_key("actual_context"),
            },
            energy,
            element,
        )?)
    }
}

fn execute_grapple_escape_skill(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    let mut opponents = Vec::new();
    for index in 0..16 {
        let key = |suffix: &str| format!("opponent_{index}_{suffix}");
        let actor = f.get(&key("actor")).map(|value| value.trim()).unwrap_or("");
        if actor.is_empty() {
            continue;
        }
        let die = opt_scalar(f, &key("die"), "Invalid opponent grapple d20")?;
        let modifier = opt_scalar(f, &key("modifier"), "Invalid opponent grapple modifier")?;
        let mut rerolls = Vec::new();
        let pairs = f.get(&key("rerolls")).map(String::as_str).unwrap_or("");
        if pairs.len() > 2000 {
            return Err(FormError::invalid_field("Tie-break dice entry is too long"));
        }
        for pair in pairs.split_whitespace() {
            let (own, other) = pair.split_once('/').ok_or_else(|| {
                FormError::invalid_field(
                    "Enter tie-break dice as self/opponent pairs, separated by spaces",
                )
            })?;
            rerolls.push([
                own.parse()
                    .map_err(|_| FormError::invalid_field("Invalid self tie-break d20"))?,
                other
                    .parse()
                    .map_err(|_| FormError::invalid_field("Invalid opponent tie-break d20"))?,
            ]);
        }
        opponents.push(GrappleEscapeOpponent {
            rerolls,
            actor: actor.into(),
            holding: f.contains_key(&key("holding")),
            die,
            modifier,
        });
    }
    Ok(engine.escape_grapple_with_skill_from_mantle(
        d,
        &GrappleEscapeRequest {
            spend_freedom_focus: f.contains_key("spend_freedom_focus"),
            event: value(f, "event")?.into(),
            die: number(f, "die")?,
            opponents,
            x: scalar(f, "x")?,
            y: scalar(f, "y")?,
            destination_clear: f.contains_key("destination_clear"),
            actual_context: f.contains_key("actual_context"),
            source: value(f, "source")?.into(),
        },
        opt_str(f, "freedom_class"),
    )?)
}

fn execute_mantle_checks(
    op: PsionicsMantlesOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    use PsionicsMantlesOp as Op;
    match op {
        Op::PhysicalPowerCheck => Ok(engine.resolve_physical_power_check_from_mantle(
            d,
            &pcgen_core::magic::PhysicalPowerCheckRequest {
                resist_bull_rush: f.contains_key("resist_bull_rush"),
                included_earth: opt_scalar(f, "included_earth", "Invalid included earth bonus")?
                    .unwrap_or(0),
                spend_freedom_focus: f.contains_key("spend_freedom_focus"),
                execute_pin_escape: f.contains_key("execute_pin_escape"),
                escape_artist: f.contains_key("escape_artist"),
                resist_or_escape: f.contains_key("resist_or_escape"),
                included_freedom: opt_scalar(
                    f,
                    "included_freedom",
                    "Invalid included Freedom bonus",
                )?
                .unwrap_or(0),
                event: value(f, "event")?.into(),
                actor: value(f, "actor")?.into(),
                opponent: value(f, "opponent")?.into(),
                grapple: f.contains_key("grapple"),
                die: number(f, "die")?,
                opposed_die: number(f, "opposed_die")?,
                modifier: scalar(f, "modifier")?,
                opposing_modifier: scalar(f, "opposing_modifier")?,
                included_aura: number(f, "included_aura")?,
                strength: number(f, "strength")?,
                opposing_strength: number(f, "opposing_strength")?,
                source: value(f, "source")?.into(),
                actual_context: f.contains_key("actual_context"),
            },
            opt_str(f, "freedom_class"),
        )?),
        Op::DivineMindKnowledge => Ok(engine.resolve_mantle_knowledge_with_fate(
            d,
            &pcgen_core::magic::DivineMindKnowledgeRequest {
                spend_knowledge_focus: f.contains_key("spend_knowledge_focus"),
                question: value(f, "question")?.into(),
                actor: value(f, "actor")?.into(),
                skill: value(f, "skill")?.into(),
                die: number(f, "die")?,
                dc: scalar(f, "dc")?,
                actual_ranks: scalar(f, "actual_ranks")?,
                modifier: scalar(f, "modifier")?,
                included_aura: number(f, "included_aura")?,
                source: value(f, "source")?.into(),
                actual_context: f.contains_key("actual_context"),
            },
            opt_str(f, "fate_mantle_class"),
        )?),
        Op::DivineMindAllyPerception => {
            let dc = opt_scalar(f, "dc", "Invalid check DC")?;
            Ok(engine.resolve_divine_mind_ally_perception(
                d,
                &pcgen_core::magic::DivineMindAllyPerception {
                    included_time_bonus: opt_scalar(
                        f,
                        "included_time_bonus",
                        "Invalid included Time-aura initiative bonus",
                    )?
                    .unwrap_or(0),
                    event: value(f, "event")?.into(),
                    actor: value(f, "actor")?.into(),
                    kind: parse_enum(f, "check_kind", "Invalid allied perception check")?,
                    die: number(f, "die")?,
                    modifier: scalar(f, "modifier")?,
                    included_morale: number(f, "included_morale")?,
                    other_morale: number(f, "other_morale")?,
                    dc,
                    actual_context: f.contains_key("actual_context"),
                    source: value(f, "source")?.into(),
                },
            )?)
        }
        Op::DivineMindAllyWeaponAttack => {
            let mut traits = Vec::new();
            for (key, kind) in [
                ("bludgeoning", pcgen_core::combat::WeaponTrait::Bludgeoning),
                ("piercing", pcgen_core::combat::WeaponTrait::Piercing),
                ("slashing", pcgen_core::combat::WeaponTrait::Slashing),
            ] {
                if f.contains_key(key) {
                    traits.push(kind);
                }
            }
            Ok(engine.resolve_divine_mind_ally_weapon_attack(
                d,
                &pcgen_core::magic::DivineMindAllyWeaponAttack {
                    included_justice_bonus: opt_scalar(
                        f,
                        "included_justice_bonus",
                        "Invalid included Justice attack bonus",
                    )?
                    .unwrap_or(0),
                    wielded_weapon: f.contains_key("wielded_weapon"),
                    included_pain_bonus: opt_scalar(
                        f,
                        "included_pain_bonus",
                        "Invalid included Pain aura damage bonus",
                    )?
                    .unwrap_or(0),
                    event: value(f, "event")?.into(),
                    attacker: value(f, "attacker")?.into(),
                    target: value(f, "target")?.into(),
                    die: number(f, "die")?,
                    attack_bonus: scalar(f, "attack_bonus")?,
                    armor_class: scalar(f, "armor_class")?,
                    included_attack_morale: number(f, "included_attack_morale")?,
                    other_attack_morale: number(f, "other_attack_morale")?,
                    included_defense_morale: number(f, "included_defense_morale")?,
                    other_defense_morale: number(f, "other_defense_morale")?,
                    included_damage_morale: number(f, "included_damage_morale")?,
                    other_damage_morale: number(f, "other_damage_morale")?,
                    critical_multiplier: number(f, "critical_multiplier")?,
                    weapon_source: parse_enum(
                        f,
                        "weapon_source",
                        "Invalid physical weapon delivery",
                    )?,
                    traits,
                    actual_context: f.contains_key("actual_context"),
                    source: value(f, "source")?.into(),
                },
            )?)
        }
        _ => Err(FormError::invalid_field("Unknown operation")),
    }
}

fn execute_lurk_core(
    op: PsionicsMantlesOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    use PsionicsMantlesOp as Op;
    match op {
        Op::LurkSolidActivate => Ok(engine.activate_lurk_solid_strike(
            d,
            number(f, "lurk_points")?,
            value(f, "lurk_source")?,
        )?),
        Op::LurkPowerLearn => {
            let req: LurkPowerLearnForm = deserialize_form(f)?;
            Ok(engine.learn_lurk_power(
                d,
                req.lurk_learning_level,
                &req.lurk_power,
                req.lurk_learning_intelligence,
                &req.lurk_learning_source,
                req.lurk_historical_confirmed,
            )?)
        }
        Op::LurkSolidEnd => Ok(engine.end_lurk_solid_strike(d, value(f, "lurk_reason")?)?),
        Op::LurkMentalActivate => Ok(engine.activate_lurk_mental_assault(
            d,
            number(f, "lurk_points")?,
            value(f, "lurk_ability")?,
            value(f, "lurk_source")?,
        )?),
        Op::LurkMentalEnd => Ok(engine.end_lurk_mental_assault(d, value(f, "lurk_reason")?)?),
        Op::LurkGhostActivate => Ok(engine.activate_lurk_ghost_touch(d, value(f, "lurk_source")?)?),
        Op::LurkDeceptiveDefense => Ok(engine.record_lurk_deceptive_defense(
            d,
            value(f, "target")?,
            scalar(f, "included_dodge")?,
            f.contains_key("uncanny_dodge"),
            number(f, "effective_rogue_level")?,
            value(f, "source")?,
        )?),
        Op::LurkDeceptiveEnd => Ok(engine.end_lurk_deceptive(d, value(f, "lurk_reason")?)?),
        Op::LurkIgnoreConcealmentEnd => {
            Ok(engine.end_lurk_ignore_concealment(d, value(f, "lurk_reason")?)?)
        }
        Op::LurkGhostEnd => Ok(engine.end_lurk_ghost_touch(d, value(f, "lurk_reason")?)?),
        Op::LurkAlignedEnd => Ok(engine.end_lurk_aligned_attack(d, value(f, "lurk_reason")?)?),
        Op::LurkConstructsEnd => {
            Ok(engine.end_lurk_precision_exception(d, true, value(f, "lurk_reason")?)?)
        }
        Op::LurkUndeadEnd => {
            Ok(engine.end_lurk_precision_exception(d, false, value(f, "lurk_reason")?)?)
        }
        Op::ExternalPsionicFocus => {
            let req: ExternalPsionicFocusForm = deserialize_form(f)?;
            Ok(engine.record_external_psionic_focus(
                d,
                &req.target,
                req.actual_pp,
                req.actual_focus,
                req.actual_acquisition,
                &req.source,
            )?)
        }
        Op::LurkPowerCost => Ok(engine.record_lurk_power_cost(
            d,
            value(f, "power_name")?,
            number(f, "base_pp_cost")?,
            value(f, "source")?,
        )?),
        _ => Err(FormError::invalid_field("Unknown operation")),
    }
}

fn execute_lurk_augments(
    op: PsionicsMantlesOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    use PsionicsMantlesOp as Op;
    match op {
        Op::LurkStygianActivate => Ok(engine.activate_lurk_stygian(
            d,
            number(f, "stygian_points")?,
            value(f, "source")?,
        )?),
        Op::LurkStygianResistance => Ok(engine.prepare_lurk_stygian_resistance_check(
            d,
            pcgen_engine::lurk_drain::LurkStygianResistanceRequest {
                target: value(f, "target")?,
                negative_die: number(f, "stygian_die")?,
                resistance: number(f, "actual_pr")?,
                check_die: number(f, "pr_die")?,
                source: value(f, "source")?,
                reference_policy_confirmed: f.contains_key("stygian_reference_policy"),
            },
        )?),
        Op::LurkStygianPrepare => Ok(engine.prepare_lurk_stygian(
            d,
            value(f, "target")?,
            number(f, "stygian_die")?,
            f.contains_key("stygian_resistance_passed"),
            value(f, "source")?,
        )?),
        Op::LurkStygianEnd => Ok(engine.end_lurk_stygian(d, value(f, "source")?)?),
        Op::LurkPowerDrainActivate => Ok(engine.activate_lurk_power_drain(
            d,
            f.contains_key("greater_drain"),
            value(f, "source")?,
        )?),
        Op::LurkPowerDrainEnd => Ok(engine.end_lurk_power_drain(d, value(f, "source")?)?),
        Op::LurkSynapticPrepare => Ok(engine.prepare_lurk_synaptic(
            d,
            value(f, "target")?,
            number(f, "will_die")?,
            value(f, "source")?,
        )?),
        Op::LurkSynapticEnd => Ok(engine.end_lurk_synaptic(d, value(f, "lurk_reason")?)?),
        Op::LurkStunningPrepare => Ok(engine.prepare_lurk_stunning(
            d,
            value(f, "target")?,
            number(f, "fort_die")?,
            value(f, "source")?,
        )?),
        Op::LurkStunningEnd => Ok(engine.end_lurk_stunning(d, value(f, "lurk_reason")?)?),
        Op::LurkUnfocusingPrepare => Ok(engine.prepare_lurk_unfocusing(
            d,
            value(f, "target")?,
            number(f, "will_die")?,
            f.contains_key("target_focused"),
            value(f, "source")?,
        )?),
        Op::LurkUnfocusingEnd => Ok(engine.end_lurk_unfocusing(d, value(f, "lurk_reason")?)?),
        Op::LurkPlanarEnd => Ok(engine.end_lurk_planar(d, value(f, "lurk_reason")?)?),
        Op::LurkPlanarRoll => {
            let dice = f
                .get("planar_dice")
                .map(String::as_str)
                .unwrap_or("")
                .split_whitespace()
                .map(|die| {
                    die.parse()
                        .map_err(|_| FormError::invalid_field("Invalid Planar Attack d6"))
                })
                .collect::<Result<Vec<u32>, _>>()?;
            Ok(engine.record_lurk_planar_roll(
                d,
                value(f, "target")?,
                value(f, "target_alignment")?,
                dice,
                value(f, "source")?,
            )?)
        }
        Op::LurkExtraSneakEnd => Ok(engine.end_lurk_extra_sneak(d, value(f, "lurk_reason")?)?),
        Op::LurkSolidMentalActivate => Ok(engine.activate_lurk_solid_and_mental(
            d,
            number(f, "solid_points")?,
            number(f, "mental_points")?,
            value(f, "lurk_ability")?,
            value(f, "lurk_source")?,
        )?),
        _ => Err(FormError::invalid_field("Unknown operation")),
    }
}

fn execute_lurk_augments_activate(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    Ok(engine.activate_lurk_augments(
        d,
        &pcgen_core::lurk::AugmentSelection {
            stygian_points: if f.contains_key("select_stygian") {
                Some(number(f, "combined_stygian_points")?)
            } else {
                None
            },
            power_drain: if f.contains_key("select_power_drain") {
                Some(f.contains_key("select_greater_drain"))
            } else {
                None
            },
            synaptic_points: if f.contains_key("select_synaptic") {
                Some(number(f, "synaptic_points")?)
            } else {
                None
            },
            stunning_points: if f.contains_key("select_lurk_stunning") {
                Some(number(f, "stunning_points")?)
            } else {
                None
            },
            unfocusing_points: if f.contains_key("select_unfocusing") {
                Some(number(f, "unfocusing_points")?)
            } else {
                None
            },
            additional_sneak_points: if f.contains_key("select_extra_sneak") {
                Some(number(f, "extra_sneak_points")?)
            } else {
                None
            },
            solid_points: if f.contains_key("select_solid") {
                Some(number(f, "solid_points")?)
            } else {
                None
            },
            mental_assault: if f.contains_key("select_mental") {
                Some((
                    number(f, "mental_points")?,
                    value(f, "lurk_ability")?.into(),
                ))
            } else {
                None
            },
            ghost_touch: f.contains_key("select_ghost"),
            ignore_concealment: f.contains_key("select_ignore_concealment"),
            deceptive_strike: f.contains_key("select_deceptive"),
            planar_attack: if f.contains_key("select_planar") {
                Some((
                    number(f, "planar_points")?,
                    value(f, "planar_alignment")?.into(),
                ))
            } else {
                None
            },
            aligned_attack: f
                .get("aligned_attack")
                .filter(|value| !value.is_empty())
                .cloned(),
            sneak_attack_undead: f.contains_key("select_undead"),
            sneak_attack_constructs: f.contains_key("select_constructs"),
        },
        value(f, "lurk_source")?,
    )?)
}
