//! Familiar management (Augment Familiar, encounter/ordinary/Hexblade familiars,
//! save/growth synchronization) and general external spell effect forms
//! (Confusion, Magic Missile, Shield, External Spell Effect).

use super::super::forms::{number, value, FormError, FormResult};
use super::serde_form::{checkbox, deserialize_form, from_str, parse_enum, scalar};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use serde::de::{self, IntoDeserializer};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub(super) enum FamiliarsSpellsOp {
    // Augment Familiar & Familiars
    AugmentFamiliarGuide,
    AugmentFamiliarMaintain,
    AugmentFamiliarGrappleMaintain,
    AugmentFamiliarEnvironment,
    AugmentFamiliarSpellDistraction,
    FamiliarResistanceBaseline,
    FamiliarEnhancementBaseline,
    AugmentFamiliarInjury,
    AugmentFamiliarStop,
    EncounterFamiliar,
    OrdinaryFamiliarHp,
    FamiliarAttackTerms,
    FamiliarTouchAttackTerms,
    FamiliarFinesseFact,
    FamiliarTouchObjectContact,
    FamiliarSaveTerms,
    FamiliarGrowthSync,
    FamiliarMasterLevel,
    FamiliarSaveSync,
    FamiliarMasterBaseSaves,
    HexbladeFamiliarBind,
    // Confusion, Magic Missile, Shield & External Spell Effects
    ConfusionCannotAct,
    ConfusionTurn,
    MagicMissileAllocate,
    ShieldDismiss,
    ConfusionApproach,
    ConfusionFlee,
    ConfusionBehavior,
    ExternalSpellEffect,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
pub(super) struct FamiliarMasterBaseSavesForm {
    pub(super) master: String,
    #[serde(deserialize_with = "from_str")]
    pub(super) fortitude_base: i32,
    #[serde(deserialize_with = "from_str")]
    pub(super) reflex_base: i32,
    #[serde(deserialize_with = "from_str")]
    pub(super) will_base: i32,
    pub(super) source: String,
    #[serde(default, deserialize_with = "checkbox")]
    pub(super) base_only: bool,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
pub(super) struct ConfusionApproachForm {
    #[serde(deserialize_with = "from_str")]
    pub(super) approach_x: i32,
    #[serde(deserialize_with = "from_str")]
    pub(super) approach_y: i32,
    #[serde(deserialize_with = "from_str")]
    pub(super) approach_feet: u32,
    #[serde(default, deserialize_with = "checkbox")]
    pub(super) weapon_attack_impossible: bool,
    #[serde(default, deserialize_with = "checkbox")]
    pub(super) move_available: bool,
    #[serde(default, deserialize_with = "checkbox")]
    pub(super) clear_land_path: bool,
    #[serde(default, deserialize_with = "checkbox")]
    pub(super) opportunities_resolved: bool,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
pub(super) struct ConfusionFleeForm {
    #[serde(deserialize_with = "from_str")]
    pub(super) flee_x: i32,
    #[serde(deserialize_with = "from_str")]
    pub(super) flee_y: i32,
    #[serde(default, deserialize_with = "checkbox")]
    pub(super) full_round_available: bool,
    #[serde(default, deserialize_with = "checkbox")]
    pub(super) clear_visible_land_path: bool,
    #[serde(default, deserialize_with = "checkbox")]
    pub(super) maximum_escape_route: bool,
    #[serde(default, deserialize_with = "checkbox")]
    pub(super) endurance_resolved: bool,
    #[serde(default, deserialize_with = "checkbox")]
    pub(super) opportunities_resolved: bool,
}

pub(super) fn execute(
    op: FamiliarsSpellsOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    use FamiliarsSpellsOp as Op;
    match op {
        Op::AugmentFamiliarGuide
        | Op::AugmentFamiliarMaintain
        | Op::AugmentFamiliarGrappleMaintain
        | Op::AugmentFamiliarEnvironment
        | Op::AugmentFamiliarSpellDistraction
        | Op::FamiliarResistanceBaseline
        | Op::FamiliarEnhancementBaseline
        | Op::AugmentFamiliarInjury
        | Op::AugmentFamiliarStop => execute_augment_familiar(op, engine, d, f),
        Op::EncounterFamiliar
        | Op::OrdinaryFamiliarHp
        | Op::FamiliarAttackTerms
        | Op::FamiliarTouchAttackTerms
        | Op::FamiliarFinesseFact
        | Op::FamiliarTouchObjectContact
        | Op::FamiliarSaveTerms
        | Op::FamiliarGrowthSync
        | Op::FamiliarMasterLevel
        | Op::FamiliarSaveSync
        | Op::FamiliarMasterBaseSaves
        | Op::HexbladeFamiliarBind => execute_familiar_management(op, engine, d, f),
        Op::ConfusionCannotAct
        | Op::ConfusionTurn
        | Op::MagicMissileAllocate
        | Op::ShieldDismiss
        | Op::ConfusionApproach
        | Op::ConfusionFlee
        | Op::ConfusionBehavior
        | Op::ExternalSpellEffect => execute_confusion_and_spells(op, engine, d, f),
    }
}

fn execute_augment_familiar(
    op: FamiliarsSpellsOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    use FamiliarsSpellsOp as Op;
    match op {
        Op::AugmentFamiliarGuide => Ok(engine.guide_augment_familiar(
            d,
            value(f, "casting")?,
            value(f, "source")?,
            f.contains_key("suppressed"),
        )?),
        Op::AugmentFamiliarMaintain => {
            Ok(engine.maintain_augment_familiar(d, value(f, "casting")?)?)
        }
        Op::AugmentFamiliarGrappleMaintain => Ok(engine.maintain_grappled_augment_familiar(
            d,
            value(f, "casting")?,
            number(f, "die")?,
        )?),
        Op::AugmentFamiliarEnvironment => Ok(engine.resolve_augment_familiar_environment(
            d,
            value(f, "casting")?,
            value(f, "event")?,
            parse_enum(f, "environment", "Invalid distraction kind")?,
            value(f, "source")?,
            number(f, "die")?,
        )?),
        Op::AugmentFamiliarSpellDistraction => Ok(engine
            .resolve_augment_familiar_spell_distraction(
                d,
                value(f, "casting")?,
                value(f, "source_casting")?,
                number(f, "round")?,
                number(f, "die")?,
            )?),
        Op::FamiliarResistanceBaseline => Ok(engine.record_familiar_resistance_baseline(
            d,
            value(f, "target")?,
            [
                number(f, "fortitude_resistance")?,
                number(f, "reflex_resistance")?,
                number(f, "will_resistance")?,
            ],
            value(f, "source")?,
            f.contains_key("native_bonus_excluded"),
        )?),
        Op::FamiliarEnhancementBaseline => Ok(engine.record_familiar_enhancement_baseline(
            d,
            value(f, "target")?,
            [
                number(f, "strength_enhancement")?,
                number(f, "dexterity_enhancement")?,
                number(f, "constitution_enhancement")?,
            ],
            value(f, "source")?,
            f.contains_key("native_bonus_excluded"),
        )?),
        Op::AugmentFamiliarInjury => Ok(engine.resolve_augment_familiar_injury(
            d,
            value(f, "casting")?,
            scalar(f, "injury")?,
            number(f, "die")?,
        )?),
        Op::AugmentFamiliarStop => {
            Ok(engine.stop_augment_familiar_concentration(d, value(f, "casting")?)?)
        }
        _ => Err(FormError::invalid_field(
            "Unknown Augment Familiar operation",
        )),
    }
}

fn execute_familiar_management(
    op: FamiliarsSpellsOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    use FamiliarsSpellsOp as Op;
    match op {
        Op::EncounterFamiliar => Ok(engine.record_encounter_familiar(
            d,
            value(f, "master")?,
            value(f, "familiar")?,
            value(f, "relationship_source")?,
        )?),
        Op::OrdinaryFamiliarHp => Ok(engine.synchronize_ordinary_familiar_health(
            d,
            value(f, "familiar")?,
            value(f, "source")?,
            f.contains_key("ordinary_confirmed"),
        )?),
        Op::FamiliarAttackTerms => {
            Ok(engine.explain_familiar_natural_attack(d, value(f, "familiar")?)?)
        }
        Op::FamiliarTouchAttackTerms => Ok(engine.explain_familiar_touch_attack(
            d,
            value(f, "familiar")?,
            f.contains_key("use_finesse"),
        )?),
        Op::FamiliarFinesseFact => Ok(engine.record_familiar_finesse(
            d,
            value(f, "familiar")?,
            f.contains_key("has_finesse"),
            value(f, "source")?,
        )?),
        Op::FamiliarTouchObjectContact => Ok(engine.record_familiar_ineligible_object_contact(
            d,
            value(f, "object")?,
            value(f, "event")?,
            value(f, "source")?,
            f.contains_key("actual_contact"),
            parse_enum(f, "physical_path", "Invalid familiar contact path")?,
        )?),
        Op::FamiliarSaveTerms => Ok(engine.explain_familiar_saves(d, value(f, "familiar")?)?),
        Op::FamiliarGrowthSync => {
            let intelligence = f
                .get("included_intelligence")
                .filter(|text| !text.trim().is_empty());
            let armor = f
                .get("included_familiar_armor")
                .filter(|text| !text.trim().is_empty());
            let included = match (intelligence, armor) {
                (None, None) => None,
                (Some(intelligence), Some(armor)) => Some((
                    intelligence.parse().map_err(|_| {
                        FormError::invalid_field("Invalid included Intelligence base")
                    })?,
                    armor.parse().map_err(|_| {
                        FormError::invalid_field("Invalid included familiar armor adjustment")
                    })?,
                )),
                _ => {
                    return Err(FormError::invalid_field(
                        "Supply both included growth components or leave both blank to reuse a current binding",
                    ));
                }
            };
            Ok(engine.synchronize_familiar_growth(
                d,
                value(f, "familiar")?,
                included,
                value(f, "source")?,
                f.contains_key("native_adjustments_excluded"),
            )?)
        }
        Op::FamiliarMasterLevel => Ok(engine.record_external_familiar_master_level(
            d,
            value(f, "master")?,
            number(f, "effective_familiar_level")?,
            value(f, "source")?,
        )?),
        Op::FamiliarSaveSync => {
            let fields = [
                f.get("fortitude_included_base"),
                f.get("reflex_included_base"),
                f.get("will_included_base"),
            ];
            let blank = fields
                .iter()
                .filter(|value| value.is_none_or(|text| text.trim().is_empty()))
                .count();
            let included = if blank == 3 {
                None
            } else if blank == 0 {
                Some([
                    scalar(f, "fortitude_included_base")?,
                    scalar(f, "reflex_included_base")?,
                    scalar(f, "will_included_base")?,
                ])
            } else {
                return Err(FormError::invalid_field(
                    "Supply all three included base saves or leave all three blank to use a current stored binding",
                ));
            };
            Ok(engine.synchronize_familiar_saves(
                d,
                value(f, "familiar")?,
                included,
                value(f, "source")?,
                f.contains_key("native_modifiers_excluded"),
            )?)
        }
        Op::FamiliarMasterBaseSaves => {
            let req: FamiliarMasterBaseSavesForm = deserialize_form(f)?;
            Ok(engine.record_familiar_master_base_saves(
                d,
                &req.master,
                [req.fortitude_base, req.reflex_base, req.will_base],
                &req.source,
                req.base_only,
            )?)
        }
        Op::HexbladeFamiliarBind => Ok(engine.bind_hexblade_familiar_actor(
            d,
            value(f, "familiar")?,
            value(f, "source")?,
        )?),
        _ => Err(FormError::invalid_field(
            "Unknown familiar management operation",
        )),
    }
}

fn execute_confusion_and_spells(
    op: FamiliarsSpellsOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    use FamiliarsSpellsOp as Op;
    match op {
        Op::ConfusionCannotAct => {
            Ok(engine.confusion_cannot_act(d, f.contains_key("required_action_impossible"))?)
        }
        Op::ConfusionTurn => {
            Ok(engine.record_confusion_turn(d, number(f, "confusion_percentile")?)?)
        }
        Op::MagicMissileAllocate => {
            let mut source_paths = BTreeMap::new();
            for line in f
                .get("missile_source_paths")
                .map(String::as_str)
                .unwrap_or("")
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
            {
                let (target, path) = line.split_once('|').ok_or_else(|| {
                    FormError::invalid_field("Each external missile path must be target ID | path")
                })?;
                if target.trim().is_empty() {
                    return Err(FormError::invalid_field(
                        "External missile path needs a target ID",
                    ));
                }
                let path = pcgen_core::class_play::TargetPath::deserialize(
                    path.trim().into_deserializer(),
                )
                .map_err(|_: de::value::Error| {
                    FormError::invalid_field("Invalid external missile path")
                })?;
                if source_paths
                    .insert(target.trim().to_string(), path)
                    .is_some()
                {
                    return Err(FormError::invalid_field(
                        "Supply each external missile target path only once",
                    ));
                }
            }
            Ok(engine.allocate_magic_missiles(
                d,
                value(f, "missile_casting")?,
                pcgen_core::combat::MagicMissileAllocation {
                    targets: value(f, "missile_targets")?
                        .lines()
                        .map(str::trim)
                        .filter(|line| !line.is_empty())
                        .map(str::to_owned)
                        .collect(),
                    shielded_targets: value(f, "missile_shielded")?
                        .lines()
                        .map(str::trim)
                        .filter(|line| !line.is_empty())
                        .map(str::to_owned)
                        .collect(),
                    source_paths,
                },
                f.contains_key("visible_targets"),
                f.contains_key("shield_status_resolved"),
            )?)
        }
        Op::ShieldDismiss => Ok(engine.dismiss_native_shield(
            d,
            value(f, "shield_casting")?,
            f.contains_key("standard_available"),
            f.contains_key("gesture_available"),
        )?),
        Op::ConfusionApproach => {
            let req: ConfusionApproachForm = deserialize_form(f)?;
            Ok(engine.approach_confusion_caster(
                d,
                &pcgen_core::combat::ConfusionApproach {
                    x: req.approach_x,
                    y: req.approach_y,
                    path_feet: req.approach_feet,
                    weapon_attack_impossible: req.weapon_attack_impossible,
                    move_available: req.move_available,
                    clear_land_path: req.clear_land_path,
                    opportunities_resolved: req.opportunities_resolved,
                },
            )?)
        }
        Op::ConfusionFlee => {
            let req: ConfusionFleeForm = deserialize_form(f)?;
            Ok(engine.flee_confusion_caster(
                d,
                &pcgen_core::combat::ConfusionFlight {
                    x: req.flee_x,
                    y: req.flee_y,
                    full_round_available: req.full_round_available,
                    clear_visible_land_path: req.clear_visible_land_path,
                    maximum_escape_route: req.maximum_escape_route,
                    endurance_resolved: req.endurance_resolved,
                    opportunities_resolved: req.opportunities_resolved,
                },
            )?)
        }
        Op::ConfusionBehavior => {
            let behavior = engine.confusion_behavior(
                d,
                value(f, "target")?,
                number(f, "confusion_percentile")?,
            )?;
            Ok(PlayResult {
                state: d.class_play.clone(),
                ledger: None,
                success: true,
                facts: vec![format!(
                    "Confusion behavior {behavior:?}. If the indicated action is impossible, babble instead. Being attacked overrides the next-turn roll with attacking the attackers while still confused. This query does not execute movement or attacks."
                )],
            })
        }
        Op::ExternalSpellEffect => {
            let delivery = if f.contains_key("external_ranged_attack") {
                Some(pcgen_core::spelltheft::ExternalRangedDelivery {
                    target: value(f, "external_target")?.into(),
                    hit: f.contains_key("external_attack_hit"),
                    path: parse_enum(f, "external_attack_path", "Invalid source-to-target path")?,
                })
            } else {
                None
            };
            Ok(engine.materialize_external_spell_attempt(
                d,
                value(f, "external_attempt")?,
                delivery.as_ref(),
            )?)
        }
        _ => Err(FormError::invalid_field("Unknown spell effect operation")),
    }
}
