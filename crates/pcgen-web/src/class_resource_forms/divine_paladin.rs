//! Cleric (spontaneous conversion, prepared origins, domains, War domain, faith),
//! Favored Soul (Deity's Favor, feats, wings, DR, resistance), Paladin (fall, atonement,
//! courage, special mount, Remove Disease, Devoted Inquisitor), and drain/ability recovery forms.

use super::super::forms::{number, value, FormError, FormResult};
use super::serde_form::{
    checkbox, deserialize_form, from_str, non_empty_lines, opt_nonempty, opt_scalar, opt_str,
    parse_enum, scalar,
};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use serde::de::{self, IntoDeserializer};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub(super) enum DivinePaladinOp {
    // Cleric
    ClericConversionPolarity,
    ClericPreparationSpending,
    ClericPreparationKinds,
    SpontaneousDomainReplace,
    ClericWarRetire,
    ClericWarWeapon,
    ClericFaithEvent,
    SpontaneousDomainSelect,
    // Favored Soul
    DeitysFavorApply,
    FavoredSoulDeitysFavor,
    FavoredSoulAlternativeFeat,
    FavoredSoulWeaponFeat,
    FavoredSoulWings,
    FavoredSoulDr,
    FavoredSoulSuppression,
    FavoredSoulResistance,
    // Paladin
    PaladinFall,
    PaladinCourageSuppression,
    PaladinAtonement,
    DevotedInquisitorSave,
    PaladinMountBind,
    PaladinMountCall,
    PaladinMountDismiss,
    PaladinMountDeath,
    PaladinMountRelease,
    PaladinMountSaves,
    PaladinRemoveDisease,
    DiseaseCureMinimum,
    // Recovery & drain choices
    AbilityRecoveryDay,
    TimedLevelRestoration,
    DrainRecoveryChoices,
    DrainPreparedChoices,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
pub(super) struct PaladinMountCallForm {
    #[serde(deserialize_with = "from_str")]
    pub(super) mount_x: i32,
    #[serde(deserialize_with = "from_str")]
    pub(super) mount_y: i32,
    #[serde(default, deserialize_with = "checkbox")]
    pub(super) mount_arrival_clear: bool,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
pub(super) struct PaladinMountBindForm {
    pub(super) mount_actor: String,
    pub(super) mount_source: String,
    #[serde(deserialize_with = "non_empty_lines")]
    pub(super) mount_gear: Vec<String>,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
pub(super) struct ClericPreparationKindsForm {
    pub(super) prepared_spell: String,
    #[serde(deserialize_with = "from_str")]
    pub(super) ordinary_copies: u32,
    #[serde(deserialize_with = "from_str")]
    pub(super) domain_copies: u32,
    pub(super) source: String,
    #[serde(default, deserialize_with = "checkbox")]
    pub(super) actual_preparation: bool,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
pub(super) struct FavoredSoulAlternativeFeatForm {
    #[serde(deserialize_with = "from_str")]
    pub(super) acquisition_level: u32,
    pub(super) alternative_feat: String,
    #[serde(default, deserialize_with = "opt_nonempty")]
    pub(super) alternative_skill: Option<String>,
    pub(super) source: String,
}

pub(super) fn execute(
    op: DivinePaladinOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    use DivinePaladinOp as Op;
    match op {
        Op::ClericConversionPolarity
        | Op::ClericPreparationSpending
        | Op::ClericPreparationKinds
        | Op::SpontaneousDomainReplace
        | Op::ClericWarRetire
        | Op::ClericWarWeapon
        | Op::ClericFaithEvent
        | Op::SpontaneousDomainSelect => execute_cleric(op, engine, d, f),
        Op::DeitysFavorApply
        | Op::FavoredSoulDeitysFavor
        | Op::FavoredSoulAlternativeFeat
        | Op::FavoredSoulWeaponFeat
        | Op::FavoredSoulWings
        | Op::FavoredSoulDr
        | Op::FavoredSoulSuppression
        | Op::FavoredSoulResistance => execute_favored_soul(op, engine, d, f),
        Op::PaladinRemoveDisease => execute_paladin_remove_disease(engine, d, f),
        Op::PaladinFall
        | Op::PaladinCourageSuppression
        | Op::PaladinAtonement
        | Op::DevotedInquisitorSave
        | Op::PaladinMountBind
        | Op::PaladinMountCall
        | Op::PaladinMountDismiss
        | Op::PaladinMountDeath
        | Op::PaladinMountRelease
        | Op::PaladinMountSaves
        | Op::DiseaseCureMinimum => execute_paladin(op, engine, d, f),
        Op::AbilityRecoveryDay
        | Op::TimedLevelRestoration
        | Op::DrainRecoveryChoices
        | Op::DrainPreparedChoices => execute_recovery(op, engine, d, f),
    }
}

fn execute_cleric(
    op: DivinePaladinOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    use DivinePaladinOp as Op;
    match op {
        Op::ClericConversionPolarity => Ok(engine.record_cleric_conversion_polarity(
            d,
            match value(f, "conversion_polarity")? {
                "cure" => true,
                "inflict" => false,
                _ => return Err(FormError::invalid_field("Choose cure or inflict")),
            },
            value(f, "source")?,
            f.contains_key("actual_polarity"),
        )?),
        Op::ClericPreparationSpending => Ok(engine.classify_cleric_preparation_spending(
            d,
            value(f, "prepared_spell")?,
            number(f, "ordinary_spent")?,
            number(f, "domain_spent")?,
            value(f, "source")?,
            f.contains_key("actual_spending"),
        )?),
        Op::ClericPreparationKinds => {
            let req: ClericPreparationKindsForm = deserialize_form(f)?;
            Ok(engine.record_cleric_preparation_kinds(
                d,
                &req.prepared_spell,
                req.ordinary_copies,
                req.domain_copies,
                &req.source,
                req.actual_preparation,
            )?)
        }
        Op::SpontaneousDomainReplace => Ok(engine.replace_spontaneous_domain_after_loss(
            d,
            value(f, "domain")?,
            value(f, "loss_reason")?,
            value(f, "source")?,
            f.contains_key("actual_domain_loss"),
        )?),
        Op::ClericWarRetire => Ok(engine.retire_cleric_war_weapon(
            d,
            value(f, "retirement_reason")?,
            value(f, "source")?,
            f.contains_key("actual_retirement"),
        )?),
        Op::ClericWarWeapon => Ok(engine.bind_cleric_war_weapon(
            d,
            value(f, "source")?,
            f.contains_key("actual_war_domain"),
        )?),
        Op::ClericFaithEvent => Ok(engine.record_cleric_faith_event(
            d,
            f.contains_key("faith_restored"),
            value(f, "source")?,
            f.contains_key("actual_faith_event"),
        )?),
        Op::SpontaneousDomainSelect => Ok(engine.select_spontaneous_domain_casting(
            d,
            value(f, "domain")?,
            value(f, "source")?,
            f.contains_key("historical"),
        )?),
        _ => Err(FormError::invalid_field("Unknown Cleric operation")),
    }
}

fn execute_favored_soul(
    op: DivinePaladinOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    use DivinePaladinOp as Op;
    match op {
        Op::DeitysFavorApply => {
            let ruling = match opt_str(f, "favor_equal_duration") {
                Some(selected) => Some((selected, value(f, "favor_duration_source")?)),
                None => None,
            };
            Ok(engine.apply_deitys_favor_with_duration_ruling(
                d,
                value(f, "casting")?,
                value(f, "favor_targets")?
                    .split_whitespace()
                    .map(str::to_owned)
                    .collect(),
                value(f, "source")?,
                ruling,
            )?)
        }
        Op::FavoredSoulDeitysFavor => Ok(engine.select_favored_soul_deitys_favor(
            d,
            value(f, "source")?,
            f.contains_key("historical_favor"),
        )?),
        Op::FavoredSoulAlternativeFeat => {
            let req: FavoredSoulAlternativeFeatForm = deserialize_form(f)?;
            Ok(engine.acquire_favored_soul_alternative_feat_with_skill(
                d,
                req.acquisition_level,
                &req.alternative_feat,
                req.alternative_skill.as_deref(),
                &req.source,
            )?)
        }
        Op::FavoredSoulWeaponFeat => Ok(engine.acquire_favored_soul_weapon_feat(
            d,
            number(f, "acquisition_level")?,
            value(f, "source")?,
            f.contains_key("historical_weapon"),
        )?),
        Op::FavoredSoulWings => Ok(engine.select_favored_soul_wings(
            d,
            value(f, "wing_appearance")?,
            value(f, "source")?,
        )?),
        Op::FavoredSoulDr => {
            Ok(engine.select_favored_soul_dr(d, value(f, "dr_bypass")?, value(f, "source")?)?)
        }
        Op::FavoredSoulSuppression => Ok(engine.record_favored_soul_suppression(
            d,
            f.contains_key("suppressed"),
            value(f, "source")?,
        )?),
        Op::FavoredSoulResistance => Ok(engine.select_favored_soul_resistance(
            d,
            number(f, "acquisition_level")?,
            parse_enum(f, "energy_type", "Invalid energy type")?,
            value(f, "source")?,
            f.contains_key("historical_choice"),
        )?),
        _ => Err(FormError::invalid_field("Unknown Favored Soul operation")),
    }
}

fn execute_paladin(
    op: DivinePaladinOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    use DivinePaladinOp as Op;
    match op {
        Op::PaladinFall => Ok(engine.record_paladin_fall(
            d,
            parse_enum(f, "reason", "Invalid fall reason")?,
            value(f, "note")?,
        )?),
        Op::PaladinCourageSuppression => Ok(engine.record_paladin_courage_suppression(
            d,
            f.contains_key("suppressed"),
            value(f, "source")?,
        )?),
        Op::PaladinAtonement => Ok(engine.record_paladin_atonement(
            d,
            value(f, "note")?,
            f.contains_key("completed"),
        )?),
        Op::DevotedInquisitorSave => {
            Ok(engine.record_devoted_inquisitor_save(d, number(f, "roll")?)?)
        }
        Op::PaladinMountBind => {
            let req: PaladinMountBindForm = deserialize_form(f)?;
            Ok(
                engine.bind_paladin_mount(
                    d,
                    &req.mount_actor,
                    &req.mount_source,
                    req.mount_gear,
                )?,
            )
        }
        Op::PaladinMountCall => {
            let req: PaladinMountCallForm = deserialize_form(f)?;
            Ok(engine.call_paladin_mount(d, req.mount_x, req.mount_y, req.mount_arrival_clear)?)
        }
        Op::PaladinMountDismiss => Ok(engine.dismiss_paladin_mount(d)?),
        Op::PaladinMountDeath => {
            Ok(engine.record_paladin_mount_death(d, value(f, "mount_death_source")?)?)
        }
        Op::PaladinMountRelease => Ok(engine.release_paladin_mount(d)?),
        Op::PaladinMountSaves => {
            let mut own = [0; 3];
            let mut included = [0; 3];
            for index in 0..3 {
                own[index] = value(f, &format!("mount_own_{index}"))?
                    .parse()
                    .map_err(|_| FormError::invalid_field("Invalid mount own base save"))?;
                included[index] = value(f, &format!("mount_included_{index}"))?
                    .parse()
                    .map_err(|_| FormError::invalid_field("Invalid included base save"))?;
            }
            Ok(engine.record_paladin_mount_saves(
                d,
                pcgen_core::class_play::PaladinMountSaveFacts {
                    source: value(f, "mount_save_source")?.into(),
                    own_base: own,
                    included_base: included,
                },
            )?)
        }
        Op::DiseaseCureMinimum => Ok(engine.record_disease_cure_minimum(
            d,
            scalar(f, "disease_index")?,
            number(f, "minimum_caster_level")?,
            value(f, "source")?,
            f.contains_key("actual_rule"),
        )?),
        _ => Err(FormError::invalid_field("Unknown Paladin operation")),
    }
}

fn execute_paladin_remove_disease(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    let defensive = opt_scalar(
        f,
        "paladin_disease_defensive_die",
        "Invalid defensive Concentration d20",
    )?;
    let mut injuries = Vec::new();
    for index in 0..4 {
        let hit = f
            .get(&format!("disease_injury_{index}_id"))
            .map(String::as_str)
            .unwrap_or("")
            .trim();
        let die = f
            .get(&format!("disease_injury_{index}_die"))
            .map(String::as_str)
            .unwrap_or("")
            .trim();
        if hit.is_empty() && die.is_empty() {
            continue;
        }
        if hit.is_empty() {
            return Err(FormError::invalid_field(
                "Select the actual injury for each Concentration roll",
            ));
        }
        injuries.push(pcgen_core::spelltheft::SpellLikeActivationInjury {
            hit_id: hit.into(),
            die: die.parse().map_err(|_| {
                FormError::invalid_field("Supply a Concentration d20 for each selected injury")
            })?,
        });
    }
    let sr = opt_scalar(f, "paladin_disease_sr_die", "Invalid Remove Disease SR d20")?;
    let fortitude = opt_scalar(
        f,
        "paladin_disease_fortitude_die",
        "Invalid recipient Fortitude d20",
    )?;
    let mut environment = Vec::new();
    for key in [
        "vigorous_motion",
        "violent_motion",
        "extraordinary_motion",
        "entangled",
        "blinding_wind_rain",
        "wind_driven_debris",
    ] {
        if !f.contains_key(&format!("disease_env_{key}")) {
            continue;
        }
        environment.push(pcgen_core::spelltheft::SpellLikeEnvironmentCheck {
            kind: pcgen_core::tactics::DetectionEnvironment::deserialize(key.into_deserializer())
                .map_err(|_: de::value::Error| {
                FormError::invalid_field("Invalid environment kind")
            })?,
            die: number(f, &format!("disease_env_{key}_die"))?,
            source: value(f, &format!("disease_env_{key}_source"))?.into(),
            actual_during_activation: true,
            spell: None,
        });
    }
    for index in 0..2 {
        if !f.contains_key(&format!("disease_spell_{index}_actual")) {
            continue;
        }
        environment.push(pcgen_core::spelltheft::SpellLikeEnvironmentCheck {
            kind: pcgen_core::tactics::DetectionEnvironment::NondamagingSpell,
            die: number(f, &format!("disease_spell_{index}_die"))?,
            source: value(f, &format!("disease_spell_{index}_source"))?.into(),
            actual_during_activation: true,
            spell: Some(pcgen_core::spelltheft::SpellLikeDistractionSource {
                casting: value(f, &format!("disease_spell_{index}_casting"))?.into(),
                round: number(f, &format!("disease_spell_{index}_round"))?,
            }),
        });
    }
    Ok(engine.paladin_remove_disease_with_environment(
        d,
        pcgen_engine::paladin::PaladinRemoveDiseaseRequest {
            target: value(f, "target")?,
            resistance_lowered: f.contains_key("resistance_lowered"),
            defensive_die: defensive,
            threats_resolved: f.contains_key("paladin_disease_threats_resolved"),
            suppressed: f.contains_key("paladin_disease_suppressed"),
            injuries: &injuries,
            sr_die: sr,
            save_waived: f.contains_key("paladin_disease_save_waived"),
            fortitude_die: fortitude,
            environment: &environment,
        },
    )?)
}

fn execute_recovery(
    op: DivinePaladinOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    use DivinePaladinOp as Op;
    match op {
        Op::AbilityRecoveryDay => {
            let targets = value(f, "recovery_target")?
                .lines()
                .map(str::trim)
                .filter(|target| !target.is_empty())
                .map(str::to_owned)
                .collect::<Vec<_>>();
            let care: Option<BTreeMap<String, u32>> = if f.contains_key("recovery_care") {
                Some(
                    serde_json::from_str(value(f, "recovery_care_rolls")?).map_err(|error| {
                        FormError::invalid_field(format!("Invalid per-patient Heal rolls: {error}"))
                    })?,
                )
            } else {
                None
            };
            Ok(engine.recover_ability_damage_group_day(
                d,
                pcgen_engine::ability_damage::AbilityRecoveryGroupDay {
                    targets: &targets,
                    complete_bed_rest: f.contains_key("recovery_bed_rest"),
                    ordinary_recovery_allowed: f.contains_key("recovery_allowed"),
                    care: care.as_ref(),
                    care_conditions: f.contains_key("recovery_care_conditions"),
                    source: value(f, "recovery_source")?,
                },
            )?)
        }
        Op::TimedLevelRestoration => Ok(engine.record_timed_level_restoration(
            d,
            value(f, "target")?,
            value(f, "restoration_source")?,
            f.contains_key("completed_restoration"),
        )?),
        Op::DrainRecoveryChoices => Ok(engine.queue_drain_recovery_choices(
            d,
            value(f, "recovery_loss_choices")?
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(str::to_owned)
                .collect(),
        )?),
        Op::DrainPreparedChoices => Ok(engine.queue_drain_prepared_choices(
            d,
            value(f, "target")?,
            value(f, "prepared_loss_choices")?
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(str::to_owned)
                .collect(),
        )?),
        _ => Err(FormError::invalid_field("Unknown recovery operation")),
    }
}
