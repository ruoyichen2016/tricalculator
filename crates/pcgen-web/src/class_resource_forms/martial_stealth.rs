//! Martial, stealth, skirmish, rogue traps, ninja ki/ghost/poison, swashbuckler,
//! monk suppression, and general tactical/combat utility forms.

use super::super::forms::{number, value, FormError, FormResult};
use super::serde_form::{
    checkbox, deserialize_form, from_str, opt_nonempty, opt_scalar, parse_enum, scalar,
};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub(super) enum MartialStealthOp {
    // Scout
    ScoutTurnStart,
    ScoutBattleSaveBind,
    ScoutSkirmishMovement,
    ScoutTurnEnd,
    ScoutFreeMovement,
    ScoutSenseTarget,
    ScoutCrossbowReload,
    ScoutSkirmishClear,
    ScoutSkirmishQueue,
    // Ninja
    NinjaJump,
    NinjaGhostMind,
    NinjaGhostSight,
    NinjaObserver,
    NinjaGhostStart,
    NinjaEtherealMove,
    NinjaEtherealPerception,
    NinjaGhostEnd,
    NinjaTurnBegin,
    NinjaTurnEnd,
    NinjaGhostStrikeStart,
    NinjaGhostStrikeExternal,
    NinjaPoisonApply,
    NinjaSuddenStrikeClear,
    NinjaSuddenStrikeQueue,
    NinjaSpeedClimb,
    NinjaKiSuppression,
    NinjaKiDodgeStart,
    NinjaKiDodgeCheck,
    // Rogue & Traps
    RogueSneakClear,
    RogueOpportunist,
    RogueSneakQueue,
    RegisterTrap,
    CoreUncannyFlanking,
    TrapWeaponAttack,
    TrapSenseDefense,
    TrapSkill,
    SlipperyMind,
    SlipperyMindForgo,
    // Swashbuckler
    SwashbucklerDodgeTarget,
    SwashbucklerLuckyAttack,
    SwashbucklerLuckyAttackClear,
    SwashbucklerLuckySave,
    SwashbucklerLuckySaveClear,
    SwashbucklerLuckySlippery,
    SwashbucklerLuckyPoison,
    SwashbucklerLuckyCheck,
    SwashbucklerMeleeDefense,
    SwashbucklerDodgeDefense,
    // Monk suppression & capstone precedence
    MonkKiSuppression,
    MonkDiamondBodySuppression,
    MagicalTypePrecedence,
    // Poison & General Combat / Action / Utility
    PoisonAttackReflex,
    PoisonTemporaryCondition,
    PoisonAbilityStage,
    NativeInitiative,
    StandUpProne,
    ActorSizeCategory,
    RecordMoveAction,
    LowerSpellResistance,
    RestoredSpellResistance,
    NativeMeleeFlank,
    PhantomThreatFlank,
    NativeMeleeFlankClear,
    BlindMelee,
    IncorporealMeleeQueue,
    IncorporealMeleeClear,
    ReactiveInit,
    ReactiveBegin,
    ReactiveEnd,
    WeaponFinesseSequence,
    WeaponFinesseChoice,
    MeleeDamageMode,
    NonlethalWounds,
    BarbarianLiteracy,
    BardicKnackSelect,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
pub(super) struct RegisterTrapForm {
    pub(super) trap: String,
    #[serde(deserialize_with = "from_str")]
    pub(super) search_dc: u32,
    #[serde(deserialize_with = "from_str")]
    pub(super) disable_dc: u32,
    #[serde(default, deserialize_with = "checkbox")]
    pub(super) magical: bool,
    #[serde(default, deserialize_with = "checkbox")]
    pub(super) disarmable: bool,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
pub(super) struct NativeInitiativeForm {
    pub(super) initiative_event: String,
    #[serde(deserialize_with = "from_str")]
    pub(super) initiative_die: u32,
    pub(super) initiative_source: String,
    #[serde(default, deserialize_with = "opt_nonempty")]
    pub(super) initiative_fate_class: Option<String>,
    #[serde(default, deserialize_with = "checkbox")]
    pub(super) initiative_fate_prior: bool,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
pub(super) struct ScoutBattleSaveBindForm {
    #[serde(deserialize_with = "from_str")]
    pub(super) included: i32,
    #[serde(deserialize_with = "from_str")]
    pub(super) other_competence: i32,
    pub(super) source: String,
    #[serde(default, deserialize_with = "checkbox")]
    pub(super) actual_total: bool,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
pub(super) struct SwashbucklerDodgeDefenseForm {
    pub(super) attacker: String,
    #[serde(default, deserialize_with = "checkbox")]
    pub(super) melee_attack: bool,
    #[serde(default, deserialize_with = "checkbox")]
    pub(super) denied_dexterity: bool,
}

pub(super) fn execute(
    op: MartialStealthOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    use MartialStealthOp as Op;
    match op {
        Op::ScoutTurnStart
        | Op::ScoutBattleSaveBind
        | Op::ScoutSkirmishMovement
        | Op::ScoutTurnEnd
        | Op::ScoutFreeMovement
        | Op::ScoutSenseTarget
        | Op::ScoutCrossbowReload
        | Op::ScoutSkirmishClear
        | Op::ScoutSkirmishQueue => execute_scout(op, engine, d, f),
        Op::NinjaJump
        | Op::NinjaGhostMind
        | Op::NinjaGhostSight
        | Op::NinjaObserver
        | Op::NinjaGhostStart
        | Op::NinjaEtherealMove
        | Op::NinjaEtherealPerception
        | Op::NinjaGhostEnd
        | Op::NinjaTurnBegin
        | Op::NinjaTurnEnd => execute_ninja_ghost_and_stealth(op, engine, d, f),
        Op::NinjaGhostStrikeStart
        | Op::NinjaGhostStrikeExternal
        | Op::NinjaPoisonApply
        | Op::NinjaSuddenStrikeClear
        | Op::NinjaSuddenStrikeQueue
        | Op::NinjaSpeedClimb
        | Op::NinjaKiSuppression
        | Op::NinjaKiDodgeStart
        | Op::NinjaKiDodgeCheck => execute_ninja_combat_and_ki(op, engine, d, f),
        Op::RogueSneakClear
        | Op::RogueOpportunist
        | Op::RogueSneakQueue
        | Op::CoreUncannyFlanking
        | Op::SlipperyMind
        | Op::SlipperyMindForgo => execute_rogue_combat(op, engine, d, f),
        Op::RegisterTrap | Op::TrapWeaponAttack | Op::TrapSenseDefense | Op::TrapSkill => {
            execute_traps(op, engine, d, f)
        }
        Op::SwashbucklerDodgeTarget
        | Op::SwashbucklerLuckyAttack
        | Op::SwashbucklerLuckyAttackClear
        | Op::SwashbucklerLuckySave
        | Op::SwashbucklerLuckySaveClear
        | Op::SwashbucklerLuckySlippery
        | Op::SwashbucklerLuckyPoison
        | Op::SwashbucklerLuckyCheck
        | Op::SwashbucklerMeleeDefense
        | Op::SwashbucklerDodgeDefense => execute_swashbuckler(op, engine, d, f),
        Op::MonkKiSuppression
        | Op::MonkDiamondBodySuppression
        | Op::MagicalTypePrecedence
        | Op::PoisonAttackReflex
        | Op::PoisonTemporaryCondition
        | Op::PoisonAbilityStage => execute_monk_and_poison(op, engine, d, f),
        Op::NativeInitiative
        | Op::StandUpProne
        | Op::ActorSizeCategory
        | Op::RecordMoveAction
        | Op::LowerSpellResistance
        | Op::RestoredSpellResistance
        | Op::NativeMeleeFlank
        | Op::PhantomThreatFlank
        | Op::NativeMeleeFlankClear
        | Op::BlindMelee
        | Op::IncorporealMeleeQueue
        | Op::IncorporealMeleeClear
        | Op::ReactiveInit
        | Op::ReactiveBegin
        | Op::ReactiveEnd
        | Op::WeaponFinesseSequence
        | Op::WeaponFinesseChoice
        | Op::MeleeDamageMode
        | Op::NonlethalWounds
        | Op::BarbarianLiteracy
        | Op::BardicKnackSelect => execute_general_combat_and_utility(op, engine, d, f),
    }
}

fn execute_scout(
    op: MartialStealthOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    use MartialStealthOp as Op;
    match op {
        Op::ScoutTurnStart => Ok(engine.begin_scout_turn(d, value(f, "turn_id")?)?),
        Op::ScoutBattleSaveBind => {
            let req: ScoutBattleSaveBindForm = deserialize_form(f)?;
            Ok(engine.bind_scout_battle_save(
                d,
                req.included,
                req.other_competence,
                &req.source,
                req.actual_total,
            )?)
        }
        Op::ScoutSkirmishMovement => {
            Ok(engine.record_scout_skirmish_movement(d, f.contains_key("actual_movement"))?)
        }
        Op::ScoutTurnEnd => Ok(engine.end_scout_own_turn(d)?),
        Op::ScoutFreeMovement => Ok(engine.scout_free_movement(
            d,
            parse_enum(f, "freedom_case", "Invalid Free Movement case")?,
        )?),
        Op::ScoutSenseTarget => Ok(engine.record_scout_sensory_context(
            d,
            value(f, "target")?,
            f.contains_key("channels_blocked"),
            f.contains_key("vacuum"),
        )?),
        Op::ScoutCrossbowReload => {
            Ok(engine
                .scout_crossbow_reload(d, parse_enum(f, "crossbow", "Invalid crossbow type")?)?)
        }
        Op::ScoutSkirmishClear => Ok(engine.clear_scout_skirmish(d)?),
        Op::ScoutSkirmishQueue => {
            let dice = value(f, "dice")?
                .split_whitespace()
                .map(|die| {
                    die.parse()
                        .map_err(|_| FormError::invalid_field("Invalid Skirmish d6"))
                })
                .collect::<Result<Vec<u32>, _>>()?;
            Ok(engine.queue_scout_skirmish(
                d,
                pcgen_core::tactics::SkirmishStrike {
                    target: value(f, "target")?.into(),
                    dice,
                    anatomy_visible: f.contains_key("anatomy_visible"),
                    vital_spot_reachable: f.contains_key("vital_reachable"),
                },
            )?)
        }
        _ => Err(FormError::invalid_field("Unknown operation")),
    }
}

fn execute_ninja_ghost_and_stealth(
    op: MartialStealthOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    use MartialStealthOp as Op;
    match op {
        Op::NinjaJump => Ok(engine.ninja_jump_check(
            d,
            number(f, "die")?,
            number(f, "jump_dc")?,
            f.contains_key("running_start"),
            f.contains_key("suppressed"),
        )?),
        Op::NinjaGhostMind => Ok(engine.ninja_ghost_mind(
            d,
            value(f, "casting")?,
            number(f, "die")?,
            f.contains_key("targeted"),
        )?),
        Op::NinjaGhostSight => Ok(engine.ninja_ghost_sight(
            d,
            value(f, "target")?,
            f.contains_key("ordinary_visibility"),
        )?),
        Op::NinjaObserver => Ok(engine.record_ninja_observer(
            d,
            pcgen_engine::ninja_ghost::NinjaObserverRequest {
                target: value(f, "target")?,
                source: value(f, "source")?,
                sees_ninja: f.contains_key("sees_ninja"),
                nonsighted: f.contains_key("nonsighted"),
                blind_fight: f.contains_key("blind_fight"),
                uncanny_dodge: f.contains_key("uncanny_dodge"),
                dodge_bonus: scalar(f, "dodge_bonus")?,
            },
        )?),
        Op::NinjaGhostStart => {
            let mode = parse_enum(f, "mode", "Invalid Ninja ghost mode")?;
            Ok(engine.activate_ninja_ghost(
                d,
                mode,
                f.contains_key("own_action"),
                f.contains_key("action_available"),
            )?)
        }
        Op::NinjaEtherealMove => Ok(engine.ninja_ethereal_move(
            d,
            scalar(f, "x")?,
            scalar(f, "y")?,
            number(f, "path_feet")?,
            f.contains_key("move_available"),
            f.contains_key("no_barrier"),
        )?),
        Op::NinjaEtherealPerception => Ok(engine.ninja_ethereal_perception(
            d,
            value(f, "target")?,
            f.contains_key("ordinary_sight"),
            f.contains_key("ordinary_hearing"),
        )?),
        Op::NinjaGhostEnd => {
            let dice = f
                .get("dice")
                .map(String::as_str)
                .unwrap_or("")
                .split_whitespace()
                .map(|value| {
                    value
                        .parse()
                        .map_err(|_| FormError::invalid_field("Invalid shunting d6"))
                })
                .collect::<Result<Vec<u32>, _>>()?;
            let massive = opt_scalar(f, "massive", "Invalid massive damage save")?;
            Ok(engine.end_ninja_ghost(
                d,
                pcgen_engine::ninja_ghost::EndNinjaGhostRequest {
                    standard_available: f.contains_key("standard_available"),
                    x: scalar(f, "x")?,
                    y: scalar(f, "y")?,
                    open_space: f.contains_key("open_space"),
                    nearest_if_shunted: f.contains_key("nearest"),
                    dice: &dice,
                    massive_roll: massive,
                },
            )?)
        }
        Op::NinjaTurnBegin => Ok(engine.begin_ninja_turn(d, value(f, "turn_id")?)?),
        Op::NinjaTurnEnd => Ok(engine.end_ninja_turn(d)?),
        _ => Err(FormError::invalid_field("Unknown operation")),
    }
}

fn execute_ninja_combat_and_ki(
    op: MartialStealthOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    use MartialStealthOp as Op;
    match op {
        Op::NinjaGhostStrikeStart => {
            Ok(engine.activate_ninja_ghost_strike(d, f.contains_key("move_available"))?)
        }
        Op::NinjaGhostStrikeExternal => {
            Ok(engine.consume_external_ninja_ghost_strike(d, value(f, "target")?)?)
        }
        Op::NinjaPoisonApply => {
            let percentile = opt_scalar(f, "percentile", "Invalid application percentile")?;
            Ok(engine.apply_weapon_poison(
                d,
                value(f, "weapon")?,
                pcgen_core::tactics::WeaponPoison {
                    dose_id: value(f, "dose_id")?.into(),
                    name: value(f, "poison_name")?.into(),
                    source: value(f, "poison_source")?.into(),
                    kind: parse_enum(f, "poison_kind", "Invalid weapon poison kind")?,
                },
                percentile,
            )?)
        }
        Op::NinjaSuddenStrikeClear => Ok(engine.clear_ninja_sudden_strike(d)?),
        Op::NinjaSuddenStrikeQueue => {
            let dice = value(f, "dice")?
                .split_whitespace()
                .map(|die| {
                    die.parse()
                        .map_err(|_| FormError::invalid_field("Invalid Sudden Strike d6"))
                })
                .collect::<Result<Vec<u32>, _>>()?;
            Ok(engine.queue_ninja_sudden_strike(
                d,
                pcgen_core::tactics::NinjaSuddenStrike {
                    target: value(f, "target")?.into(),
                    dice,
                    denied_dexterity: f.contains_key("denied_dexterity"),
                    discernible_anatomy: f.contains_key("anatomy"),
                    vitals_reachable: f.contains_key("vitals"),
                    target_has_concealment: f.contains_key("concealment"),
                    lethal_attack: f.contains_key("lethal"),
                },
            )?)
        }
        Op::NinjaSpeedClimb => {
            let dice = value(f, "fall_dice")?
                .split_whitespace()
                .map(|die| {
                    die.parse()
                        .map_err(|_| FormError::invalid_field("Invalid falling d6"))
                })
                .collect::<Result<Vec<u32>, _>>()?;
            let massive = opt_scalar(f, "fall_massive", "Invalid massive-damage d20")?;
            Ok(engine.ninja_speed_climb(
                d,
                &pcgen_core::tactics::NinjaSpeedClimb {
                    die: number(f, "die")?,
                    dc: number(f, "dc")?,
                    distance_feet: number(f, "distance")?,
                    free_hand: f.contains_key("free_hand"),
                    starts_horizontal: f.contains_key("starts_horizontal"),
                    ends_horizontal: f.contains_key("ends_horizontal"),
                    completes_round_movement: f.contains_key("completes_round"),
                    surface_climbable: f.contains_key("climbable"),
                    fall_height_feet: number(f, "fall_height")?,
                    fall_onto_hard_ground: f.contains_key("hard_ground"),
                    fall_wall_within_reach: f.contains_key("fall_wall"),
                    fall_dice: dice,
                    massive_roll: massive,
                },
            )?)
        }
        Op::NinjaKiSuppression => {
            Ok(engine.record_ninja_ki_suppression(d, f.contains_key("suppressed"))?)
        }
        Op::NinjaKiDodgeStart => Ok(engine.activate_ninja_ki_dodge(
            d,
            f.contains_key("own_action"),
            f.contains_key("swift_available"),
        )?),
        Op::NinjaKiDodgeCheck => {
            let reroll = opt_scalar(f, "reroll", "Invalid Blind-Fight percentile")?;
            Ok(engine.ninja_concealment_reaction(
                d,
                pcgen_engine::ninja_ki::NinjaConcealmentRequest {
                    hit_id: value(f, "hit_id")?,
                    percentile: number(f, "percentile")?,
                    attacker_true_seeing: f.contains_key("true_seeing"),
                    bypasses_invisibility: f.contains_key("bypass_invisible"),
                    other_concealment: number(f, "other_concealment")?,
                    blind_fight: f.contains_key("blind_fight"),
                    reroll,
                },
            )?)
        }
        _ => Err(FormError::invalid_field("Unknown operation")),
    }
}

fn execute_rogue_combat(
    op: MartialStealthOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    use MartialStealthOp as Op;
    match op {
        Op::RogueSneakClear => Ok(engine.clear_rogue_sneak_attack(d)?),
        Op::RogueOpportunist => {
            let optional = |key: &str| opt_scalar::<u32>(f, key, &format!("Invalid {key}"));
            let critical = opt_scalar(f, "critical_dice", "Invalid critical dice total")?;
            let strike = pcgen_core::tactics::MeleeStrike {
                target: value(f, "target")?.into(),
                roll: number(f, "die")?,
                weapon_dice_roll: scalar(f, "damage_dice")?,
                confirmation_roll: optional("confirm")?,
                critical_dice_roll: critical,
                spell: pcgen_core::class_play::DefenseRequest {
                    massive_roll: optional("massive")?,
                    ..Default::default()
                },
            };
            Ok(engine.rogue_opportunist(
                d,
                value(f, "hit_id")?,
                &strike,
                f.contains_key("immediate"),
                f.contains_key("cover"),
                f.contains_key("concealment"),
            )?)
        }
        Op::RogueSneakQueue => {
            let dice = value(f, "dice")?
                .split_whitespace()
                .map(|die| {
                    die.parse()
                        .map_err(|_| FormError::invalid_field("Invalid Rogue Sneak Attack d6"))
                })
                .collect::<Result<Vec<u32>, _>>()?;
            Ok(engine.queue_rogue_sneak_attack_for_delivery(
                d,
                pcgen_core::tactics::RogueSneakAttack {
                    target: value(f, "target")?.into(),
                    dice,
                    denied_dexterity: f.contains_key("denied"),
                    qualifying_flank: f.contains_key("flank"),
                    discernible_anatomy: f.contains_key("anatomy"),
                    vitals_reachable: f.contains_key("vitals"),
                    target_has_concealment: f.contains_key("concealment"),
                },
                f.contains_key("ranged_precision"),
            )?)
        }
        Op::CoreUncannyFlanking => Ok(engine.core_uncanny_flanking(d, number(f, "rogue_levels")?)?),
        Op::SlipperyMind => {
            Ok(engine.retry_slippery_mind(d, value(f, "retry")?, number(f, "roll")?)?)
        }
        Op::SlipperyMindForgo => Ok(engine.forgo_slippery_mind(d, value(f, "retry")?)?),
        _ => Err(FormError::invalid_field("Unknown operation")),
    }
}

fn execute_traps(
    op: MartialStealthOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    use MartialStealthOp as Op;
    match op {
        Op::RegisterTrap => {
            let req: RegisterTrapForm = deserialize_form(f)?;
            Ok(engine.register_trap(
                d,
                &req.trap,
                req.search_dc,
                req.disable_dc,
                req.magical,
                req.disarmable,
            )?)
        }
        Op::TrapWeaponAttack => {
            let traits: Vec<pcgen_core::combat::WeaponTrait> =
                serde_json::from_str(value(f, "trap_weapon_traits")?).map_err(|error| {
                    FormError::invalid_field(format!("Invalid trap weapon traits: {error}"))
                })?;
            Ok(engine.resolve_mechanical_trap_weapon_attack(
                d,
                &pcgen_core::rogue::TrapWeaponAttackRequest {
                    event: value(f, "trap_attack_event")?.into(),
                    trap: value(f, "trap")?.into(),
                    source_actor: value(f, "trap_source_actor")?.into(),
                    source: value(f, "trap_attack_source")?.into(),
                    die: number(f, "trap_attack_die")?,
                    attack_modifier: scalar(f, "trap_attack_modifier")?,
                    baseline_ac: scalar(f, "trap_baseline_ac")?,
                    denied_dexterity: f.contains_key("denied_dexterity"),
                    delivery: if f.contains_key("trap_attack_ranged") {
                        pcgen_core::tactics::PhysicalWeaponSource::Ranged
                    } else {
                        pcgen_core::tactics::PhysicalWeaponSource::Melee
                    },
                    traits,
                },
            )?)
        }
        Op::TrapSenseDefense => {
            let roll = f.get("roll").filter(|value| !value.trim().is_empty());
            let dc = f.get("dc").filter(|value| !value.trim().is_empty());
            let reflex = match (roll, dc) {
                (Some(roll), Some(dc)) => Some((
                    roll.parse()
                        .map_err(|_| FormError::invalid_field("Invalid Reflex d20"))?,
                    dc.parse()
                        .map_err(|_| FormError::invalid_field("Invalid trap DC"))?,
                )),
                (None, None) => None,
                _ => {
                    return Err(FormError::invalid_field(
                        "Supply both the Reflex die and DC, or leave both blank",
                    ))
                }
            };
            Ok(engine.trap_sense_defense(
                d,
                value(f, "trap")?,
                f.contains_key("denied_dexterity"),
                reflex,
            )?)
        }
        Op::TrapSkill => {
            let action = parse_enum(f, "trap_action", "Invalid trap action")?;
            let roll = opt_scalar(f, "roll", "Invalid trap skill d20")?;
            if f.contains_key("resolve_work") {
                let work = pcgen_core::rogue::TrapWork {
                    tools: parse_enum(f, "tools", "Invalid trap tools")?,
                    included_tool_modifier: scalar(f, "included_tools")?,
                    complexity: parse_enum(f, "complexity", "Invalid device complexity")?,
                    time_dice: f
                        .get("time_dice")
                        .map(String::as_str)
                        .unwrap_or("")
                        .split_whitespace()
                        .map(|die| {
                            die.parse()
                                .map_err(|_| FormError::invalid_field("Invalid duration d4"))
                        })
                        .collect::<Result<Vec<u32>, _>>()?,
                    leave_no_trace: f.contains_key("no_trace"),
                    uninterrupted: f.contains_key("uninterrupted"),
                };
                Ok(engine.resolve_trap_work(
                    d,
                    value(f, "trap")?,
                    action,
                    roll,
                    f.contains_key("distracted"),
                    &work,
                )?)
            } else {
                Ok(engine.resolve_trap_skill_with_take_ten(
                    d,
                    value(f, "trap")?,
                    action,
                    roll,
                    f.contains_key("distracted"),
                )?)
            }
        }
        _ => Err(FormError::invalid_field("Unknown operation")),
    }
}

fn execute_swashbuckler(
    op: MartialStealthOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    use MartialStealthOp as Op;
    match op {
        Op::SwashbucklerDodgeTarget => Ok(engine.designate_swashbuckler_dodge(
            d,
            value(f, "target")?,
            f.contains_key("during_action"),
        )?),
        Op::SwashbucklerLuckyAttack => Ok(engine.queue_swashbuckler_lucky_attack(
            d,
            value(f, "target")?,
            parse_enum(f, "lucky_phase", "Invalid Lucky attack-roll phase")?,
            number(f, "lucky_reroll")?,
        )?),
        Op::SwashbucklerLuckyAttackClear => Ok(engine.clear_swashbuckler_lucky_attack(d)?),
        Op::SwashbucklerLuckySave => Ok(engine.queue_swashbuckler_lucky_save(
            d,
            value(f, "lucky_save_casting")?,
            parse_enum(f, "lucky_save_kind", "Invalid Lucky save kind")?,
            number(f, "lucky_save_reroll")?,
        )?),
        Op::SwashbucklerLuckySaveClear => Ok(engine.clear_swashbuckler_lucky_save(d)?),
        Op::SwashbucklerLuckySlippery => Ok(engine.queue_swashbuckler_lucky_slippery(
            d,
            value(f, "retry")?,
            number(f, "lucky_reroll")?,
        )?),
        Op::SwashbucklerLuckyPoison => Ok(engine.queue_swashbuckler_lucky_poison(
            d,
            scalar(f, "lucky_poison_index")?,
            f.contains_key("lucky_poison_secondary"),
            number(f, "lucky_poison_reroll")?,
        )?),
        Op::SwashbucklerLuckyCheck => Ok(engine.resolve_swashbuckler_lucky_check(
            d,
            &pcgen_core::tactics::LuckyCheckRequest {
                event: value(f, "lucky_check_event")?.into(),
                kind: parse_enum(f, "lucky_check_kind", "Invalid Lucky check kind")?,
                subject: value(f, "lucky_check_subject")?.into(),
                dc: scalar(f, "lucky_check_dc")?,
                original: number(f, "lucky_check_original")?,
                reroll: number(f, "lucky_check_reroll")?,
            },
        )?),
        Op::SwashbucklerMeleeDefense => {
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
            Ok(engine.resolve_swashbuckler_melee_defense(
                d,
                &pcgen_core::tactics::SwashbucklerDefenseRequest {
                    event: value(f, "event")?.into(),
                    attacker: value(f, "attacker")?.into(),
                    die: number(f, "die")?,
                    attack_bonus: scalar(f, "attack_bonus")?,
                    supplied_ac: scalar(f, "supplied_ac")?,
                    included_class_bonus: scalar(f, "included_class_bonus")?,
                    denied_dexterity: f.contains_key("denied_dexterity"),
                    traits,
                    source: value(f, "source")?.into(),
                    actual_attack_and_defenses: f.contains_key("actual_attack_and_defenses"),
                },
            )?)
        }
        Op::SwashbucklerDodgeDefense => {
            let req: SwashbucklerDodgeDefenseForm = deserialize_form(f)?;
            Ok(engine.resolve_swashbuckler_dodge_defense(
                d,
                &req.attacker,
                req.melee_attack,
                req.denied_dexterity,
            )?)
        }
        _ => Err(FormError::invalid_field("Unknown operation")),
    }
}

fn execute_monk_and_poison(
    op: MartialStealthOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    use MartialStealthOp as Op;
    match op {
        Op::MonkKiSuppression => Ok(engine.record_monk_ki_strike_suppression(
            d,
            value(f, "ki_source")?,
            f.contains_key("ki_source_present"),
        )?),
        Op::MonkDiamondBodySuppression => Ok(engine.record_monk_diamond_body_suppression(
            d,
            value(f, "diamond_body_source")?,
            f.contains_key("diamond_body_present"),
        )?),
        Op::MagicalTypePrecedence => Ok(engine.record_magical_type_precedence(
            d,
            parse_enum(f, "type_priority", "Choose an actual capstone precedence")?,
            value(f, "type_priority_source")?,
            f.contains_key("type_priority_confirmed"),
        )?),
        Op::PoisonAttackReflex => Ok(engine.queue_poison_attack_reflex(d, number(f, "die")?)?),
        Op::PoisonTemporaryCondition => Ok(engine.record_poison_temporary_condition(
            d,
            scalar(f, "exposure")?,
            value(f, "condition")?,
            number(f, "remaining_seconds")?,
            value(f, "source")?,
            f.contains_key("actual_effect"),
        )?),
        Op::PoisonAbilityStage => {
            let roll = opt_scalar(f, "die", "Invalid poison save d20")?;
            let dice = f
                .get("dice")
                .map(String::as_str)
                .unwrap_or("")
                .split_whitespace()
                .map(|value| {
                    value
                        .parse()
                        .map_err(|_| FormError::invalid_field("Invalid poison damage die"))
                })
                .collect::<Result<Vec<u32>, _>>()?;
            Ok(engine.resolve_poison_ability_stage(
                d,
                scalar(f, "exposure")?,
                f.contains_key("secondary"),
                roll,
                &dice,
                scalar(f, "other_bonus")?,
            )?)
        }
        _ => Err(FormError::invalid_field("Unknown operation")),
    }
}

fn execute_general_combat_and_utility(
    op: MartialStealthOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    use MartialStealthOp as Op;
    match op {
        Op::NativeInitiative => {
            let req: NativeInitiativeForm = deserialize_form(f)?;
            Ok(engine.record_native_initiative_with_fate(
                d,
                &req.initiative_event,
                req.initiative_die,
                &req.initiative_source,
                req.initiative_fate_class.as_deref(),
                req.initiative_fate_prior,
            )?)
        }
        Op::StandUpProne => Ok(engine.stand_actor_from_prone(
            d,
            value(f, "target")?,
            f.contains_key("move_available"),
            f.contains_key("opportunities_resolved"),
        )?),
        Op::ActorSizeCategory => Ok(engine.record_actor_size_category(
            d,
            value(f, "target")?,
            parse_enum(f, "creature_size", "Invalid creature size category")?,
        )?),
        Op::RecordMoveAction => {
            Ok(engine.record_spent_move_action(d, f.contains_key("actual_move_action"))?)
        }
        Op::LowerSpellResistance => {
            Ok(engine.lower_own_spell_resistance(d, f.contains_key("standard_available"))?)
        }
        Op::RestoredSpellResistance => Ok(engine.resolve_restored_spell_resistance(
            d,
            value(f, "sr_casting")?,
            value(f, "target")?,
            opt_scalar(f, "restored_sr_die", "Invalid restored SR d20")?,
            f.contains_key("external_resistance_up"),
        )?),
        Op::NativeMeleeFlank => Ok(engine.queue_native_melee_flank(
            d,
            value(f, "target")?,
            f.contains_key("qualifying_flank"),
            number(f, "included_flank_bonus")?,
        )?),
        Op::PhantomThreatFlank => Ok(engine.queue_phantom_threat_flank(
            d,
            value(f, "target")?,
            f.contains_key("anti_flanking_resolved"),
            number(f, "included_flank_bonus")?,
        )?),
        Op::NativeMeleeFlankClear => Ok(engine.clear_native_melee_flank(d)?),
        Op::BlindMelee => Ok(engine.queue_blind_melee(
            d,
            value(f, "target")?,
            scalar(f, "blind_die")?,
            opt_scalar(f, "blind_retry", "Invalid Blind-Fight percentile")?,
        )?),
        Op::IncorporealMeleeQueue => {
            Ok(engine.queue_incorporeal_melee(d, value(f, "target")?, number(f, "die")?)?)
        }
        Op::IncorporealMeleeClear => Ok(engine.clear_incorporeal_melee(d)?),
        Op::ReactiveInit => Ok(engine.initialize_reactive_actions(d)?),
        Op::ReactiveBegin => Ok(engine.begin_reactive_turn_with_sr_choice(
            d,
            value(f, "turn_id")?,
            f.contains_key("keep_sr_lowered"),
            f.contains_key("sr_standard_available"),
        )?),
        Op::ReactiveEnd => Ok(engine.end_reactive_turn(d)?),
        Op::WeaponFinesseSequence => {
            let modes = value(f, "ability_sequence")?
                .split(',')
                .map(|mode| match mode.trim().to_ascii_lowercase().as_str() {
                    "dex" => Ok(true),
                    "str" => Ok(false),
                    _ => Err(FormError::invalid_field(
                        "Use comma-separated DEX or STR for each actual attack",
                    )),
                })
                .collect::<Result<Vec<_>, _>>()?;
            Ok(engine.queue_weapon_finesse_sequence(
                d,
                value(f, "equipment")?,
                &modes,
                number(f, "shield_check_penalty")?,
                value(f, "source")?,
                f.contains_key("actual_context"),
            )?)
        }
        Op::WeaponFinesseChoice => Ok(engine.queue_weapon_finesse(
            d,
            value(f, "equipment")?,
            f.contains_key("use_finesse"),
            opt_scalar(f, "shield_check_penalty", "Invalid shield check penalty")?.unwrap_or(0),
            f.get("source").map(String::as_str).unwrap_or(""),
            f.contains_key("actual_context"),
        )?),
        Op::MeleeDamageMode => Ok(engine.select_melee_nonlethal_mode(
            d,
            match value(f, "damage_mode")? {
                "nonlethal" => true,
                "lethal" => false,
                _ => return Err(FormError::invalid_field("Invalid melee damage mode")),
            },
        )?),
        Op::NonlethalWounds => {
            let fast = number(f, "nonlethal_eligible")?;
            let magical = if f.contains_key("nonlethal_magical") {
                number(f, "nonlethal_magical")?
            } else {
                fast
            };
            Ok(engine.record_nonlethal_healing_eligibility(
                d,
                value(f, "target")?,
                number(f, "nonlethal_total")?,
                fast,
                magical,
                value(f, "nonlethal_source")?,
            )?)
        }
        Op::BarbarianLiteracy => Ok(engine.record_barbarian_literacy(
            d,
            value(f, "source")?,
            f.contains_key("actual_payment"),
        )?),
        Op::BardicKnackSelect => {
            Ok(engine.select_bardic_knack(d, value(f, "source")?, f.contains_key("historical"))?)
        }
        _ => Err(FormError::invalid_field("Unknown operation")),
    }
}
