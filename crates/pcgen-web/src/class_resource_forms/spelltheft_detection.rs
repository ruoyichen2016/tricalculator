//! Spellthief (stealing spells/energy/SR/SLAs/effects, Spelleater, Spellskill, Spellgrace),
//! Detect Magic / Arcane Sight / Lingering Auras, Read Magic, and Duskblade cantrip forms.

use super::super::forms::{number, value};
use super::serde_form::{
    checkbox, deserialize_form, from_str, magic_aura_facts, non_empty_lines, opt_from_str,
    opt_json, opt_nonempty, opt_parse_enum, opt_scalar, opt_str, parse_enum, scalar,
    spelleater_consumption,
};
use pcgen_engine::{
    class_play::PlayResult,
    duskblade_attunement::{
        DancingLightsRedirect, DuskbladeAttunementContext, GhostSoundHearing,
        GhostSoundListenRequest, NativeReadMagicDecipher, ReadMagicWardIdentification,
    },
    spellthief_detection::{
        DetectMagicInitialAurasRequest, DetectMagicStudyRequest, LingeringMagicAuraRecord,
    },
    spellthief_effect::StealWillingSpellEffect,
    spellthief_resistance::StealWillingEnergyResistance,
    spellthief_sla::StolenSpellLikeUse,
    spellthief_theft::StealWillingSpell,
    CharacterDraft, Engine,
};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub(super) enum SpelltheftDetectionOp {
    // Spellskill, Spelleater, Suppression & Spellgrace
    SpellskillActivate,
    SpellskillSuppression,
    SpelleaterRemedy,
    SpelleaterRestoration,
    SpelleaterHeal,
    SpellthiefSuppression,
    SpellthiefSpellgrace,
    // Spelltheft core
    SpelltheftRegister,
    SpelltheftWilling,
    SpelltheftExternalAttempt,
    SpelltheftEnergyTouch,
    SpelltheftEnergyQueue,
    SpelltheftEnergyClear,
    SpelltheftSrTouch,
    SpelltheftSrQueue,
    SpelltheftSrClear,
    SpelltheftSlaRegister,
    SpelltheftSlaTouch,
    SpelltheftSlaQueue,
    SpelltheftSlaClear,
    SpelltheftEffectTouch,
    SpelltheftEffectQueue,
    SpelltheftEffectClear,
    SpelltheftSlaUse,
    SpelltheftSlaSourceUse,
    SpelltheftAttackClear,
    SpelltheftCast,
    SpelltheftAttackQueue,
    // Read Magic, Inscriptions & Duskblade Cantrips
    ReadMagicWardIdentify,
    MagicalInscriptionRegister,
    NativeReadMagicEnd,
    NativeReadMagicDecipher,
    GhostSoundListen,
    GhostSoundProof,
    GhostSoundWarning,
    GhostSoundHear,
    GhostSoundDismiss,
    DuskbladeGhostSound,
    DancingLightsDismiss,
    DancingLightsMove,
    DuskbladeDancingLights,
    DuskbladeReadMagic,
    DuskbladeFlare,
    // Detect Magic / Arcane Sight / Detection Environment
    DetectionEnvironment,
    DetectionSpellDistraction,
    SpellthiefDetectStart,
    WarlockDetectStart,
    DuskbladeDetectStart,
    SpellthiefDetectEnd,
    SpellthiefArcaneStart,
    SpellthiefArcaneEnd,
    SpellthiefArcaneFocus,
    SpellthiefDetectInjury,
    LingeringMagicAura,
    SpellthiefDetectStudy,
    SpellthiefArcaneScan,
    SpellthiefDetectInitial,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
pub(super) struct LingeringMagicAuraForm {
    pub(super) aura_id: String,
    pub(super) aura_source: String,
    #[serde(default, deserialize_with = "opt_from_str")]
    pub(super) spell_level: Option<u32>,
    #[serde(default, deserialize_with = "opt_from_str")]
    pub(super) item_level: Option<u32>,
    #[serde(deserialize_with = "from_str")]
    pub(super) ended_at: u64,
    #[serde(deserialize_with = "from_str")]
    pub(super) duration_die: u32,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
pub(super) struct SpelltheftWillingForm {
    pub(super) target: String,
    #[serde(default)]
    pub(super) resource: String,
    #[serde(default, deserialize_with = "opt_from_str")]
    pub(super) random: Option<u32>,
    #[serde(default, deserialize_with = "non_empty_lines")]
    pub(super) discard: Vec<String>,
    #[serde(default, deserialize_with = "checkbox")]
    pub(super) standard_available: bool,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
pub(super) struct SpelleaterRestorationForm {
    pub(super) stored_id: String,
    #[serde(default, deserialize_with = "opt_nonempty")]
    pub(super) drained_ability: Option<String>,
    #[serde(default, deserialize_with = "checkbox")]
    pub(super) other_components_resolved: bool,
}

#[derive(Debug, Deserialize)]
pub(super) struct SpellthiefDetectStudyForm {
    pub(super) area: String,
    #[serde(default, deserialize_with = "checkbox")]
    pub(super) standard_available: bool,
    #[serde(default, deserialize_with = "checkbox")]
    pub(super) sla_suppressed: bool,
    #[serde(default, deserialize_with = "opt_from_str")]
    pub(super) grapple_die: Option<u32>,
    #[serde(default, deserialize_with = "opt_json")]
    pub(super) maintenance_environment: Vec<pcgen_core::spelltheft::SpellLikeEnvironmentCheck>,
}

fn parse_grid_positions(raw: &str, pair_err: &str) -> Result<Vec<[i32; 2]>, String> {
    raw.split_whitespace()
        .map(|entry| {
            let (x, y) = entry.split_once(',').ok_or(pair_err)?;
            Ok([
                x.parse::<i32>().map_err(|_| "Invalid light x")?,
                y.parse::<i32>().map_err(|_| "Invalid light y")?,
            ])
        })
        .collect()
}

fn simple_sla_activation(
    f: &BTreeMap<String, String>,
) -> Result<pcgen_core::tactics::DetectMagicActivation, String> {
    let defensive_die = opt_scalar(f, "defensive_die", "Invalid defensive Concentration d20")?;
    Ok(pcgen_core::tactics::DetectMagicActivation {
        defensive_die,
        injuries: Vec::new(),
        environment: Vec::new(),
    })
}

fn execute_detect_start(
    class: &str,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    let defensive_die = opt_scalar(f, "defensive_die", "Invalid defensive Concentration d20")?;
    let injuries = f
        .get("activation_injuries")
        .map(String::as_str)
        .unwrap_or("")
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| {
            let (id, die) = line
                .rsplit_once('|')
                .ok_or("Use one hit ID | Concentration d20 per line")?;
            Ok(pcgen_core::tactics::DetectionInjuryCheck {
                hit_id: id.trim().into(),
                die: die
                    .trim()
                    .parse()
                    .map_err(|_| "Invalid injury Concentration d20")?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let environment = f
        .get("activation_environment")
        .filter(|value| !value.trim().is_empty())
        .map(|value| {
            serde_json::from_str(value)
                .map_err(|error| format!("Invalid detection environment checks: {error}"))
        })
        .transpose()?
        .unwrap_or_default();
    let activation = pcgen_core::tactics::DetectMagicActivation {
        defensive_die,
        injuries,
        environment,
    };
    engine.activate_detect_magic_with_initial_auras(
        d,
        DetectMagicInitialAurasRequest {
            class,
            area: value(f, "area")?,
            standard_available: f.contains_key("standard_available"),
            suppressed: f.contains_key("sla_suppressed"),
            activation: &activation,
            auras: &magic_aura_facts(f)?,
        },
    )
}

pub(super) fn execute(
    op: SpelltheftDetectionOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    use SpelltheftDetectionOp as Op;
    match op {
        Op::SpellskillActivate
        | Op::SpellskillSuppression
        | Op::SpelleaterRemedy
        | Op::SpelleaterRestoration
        | Op::SpelleaterHeal
        | Op::SpellthiefSuppression
        | Op::SpellthiefSpellgrace => execute_spellskill_and_spelleater(op, engine, d, f),
        Op::SpelltheftRegister => execute_spelltheft_register(engine, d, f),
        Op::SpelltheftWilling
        | Op::SpelltheftExternalAttempt
        | Op::SpelltheftEnergyTouch
        | Op::SpelltheftEnergyQueue
        | Op::SpelltheftEnergyClear
        | Op::SpelltheftSrTouch
        | Op::SpelltheftSrQueue
        | Op::SpelltheftSrClear => execute_spelltheft_steal(op, engine, d, f),
        Op::SpelltheftSlaRegister
        | Op::SpelltheftSlaTouch
        | Op::SpelltheftSlaQueue
        | Op::SpelltheftSlaClear
        | Op::SpelltheftEffectTouch
        | Op::SpelltheftEffectQueue
        | Op::SpelltheftEffectClear => execute_spelltheft_sla_and_effects(op, engine, d, f),
        Op::SpelltheftSlaUse
        | Op::SpelltheftSlaSourceUse
        | Op::SpelltheftAttackClear
        | Op::SpelltheftCast
        | Op::SpelltheftAttackQueue => execute_spelltheft_cast_and_use(op, engine, d, f),
        Op::ReadMagicWardIdentify
        | Op::MagicalInscriptionRegister
        | Op::NativeReadMagicEnd
        | Op::NativeReadMagicDecipher
        | Op::GhostSoundListen
        | Op::GhostSoundProof
        | Op::GhostSoundWarning
        | Op::GhostSoundHear
        | Op::GhostSoundDismiss
        | Op::DuskbladeGhostSound => execute_read_magic_and_ghost_sound(op, engine, d, f),
        Op::DancingLightsDismiss
        | Op::DancingLightsMove
        | Op::DuskbladeDancingLights
        | Op::DuskbladeReadMagic
        | Op::DuskbladeFlare => execute_duskblade_cantrips(op, engine, d, f),
        Op::DetectionEnvironment
        | Op::DetectionSpellDistraction
        | Op::SpellthiefDetectStart
        | Op::WarlockDetectStart
        | Op::DuskbladeDetectStart
        | Op::SpellthiefDetectEnd
        | Op::SpellthiefArcaneStart
        | Op::SpellthiefArcaneEnd
        | Op::SpellthiefArcaneFocus
        | Op::SpellthiefDetectInjury
        | Op::LingeringMagicAura
        | Op::SpellthiefArcaneScan
        | Op::SpellthiefDetectInitial
        | Op::SpellthiefDetectStudy => execute_detection(op, engine, d, f),
    }
}

fn execute_spellskill_and_spelleater(
    op: SpelltheftDetectionOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    use SpelltheftDetectionOp as Op;
    match op {
        Op::SpellskillActivate => engine.record_spellskill_activation_with_action(
            d,
            parse_enum(f, "pair", "Invalid Spellskill pair")?,
            parse_enum(f, "activation_action", "Invalid Spellskill action ruling")?,
            value(f, "activation_source")?,
            f.contains_key("actual_spellskill_context"),
        ),
        Op::SpellskillSuppression => engine.record_spellskill_suppression(
            d,
            f.contains_key("spellskill_suppressed"),
            value(f, "suppression_source")?,
            f.contains_key("actual_spellskill_suppression"),
        ),
        Op::SpelleaterRemedy => engine.consume_spelleater_remedy(
            d,
            value(f, "stored_id")?,
            parse_enum(f, "remedy", "Invalid Spelleater remedy")?,
        ),
        Op::SpelleaterRestoration => {
            let req: SpelleaterRestorationForm = deserialize_form(f)?;
            engine.consume_spelleater_restoration(
                d,
                &req.stored_id,
                req.drained_ability.as_deref(),
                req.other_components_resolved,
            )
        }
        Op::SpelleaterHeal => engine.consume_spelleater_healing(
            d,
            value(f, "stored_id")?,
            f.contains_key("spell_like"),
        ),
        Op::SpellthiefSuppression => {
            engine.record_spellthief_supernatural_suppression(d, f.contains_key("suppressed"))
        }
        Op::SpellthiefSpellgrace => engine.spellgrace_casting_context(d, value(f, "casting")?),
        _ => Err("Unknown operation".into()),
    }
}

fn execute_spelltheft_register(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    use pcgen_core::spelltheft::*;
    let mut spells = BTreeMap::new();
    for index in 0..8 {
        let key = |suffix: &str| format!("s{index}_{suffix}");
        let id = f.get(&key("id")).map(String::as_str).unwrap_or("").trim();
        if id.is_empty() {
            continue;
        }
        let spell = TheftSpell {
            source_class: opt_str(f, &key("class")).map(str::to_owned),
            spell: value(f, &key("spell"))?.into(),
            level: number(f, &key("level"))?,
            caster_level: number(f, &key("cl"))?,
            save_dc: scalar(f, &key("dc"))?,
            arcane: f.contains_key(&key("arcane")),
            prepared_metamagic: f
                .get(&key("metamagic"))
                .map(String::as_str)
                .unwrap_or("")
                .split(',')
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_owned)
                .collect(),
        };
        if spells.insert(id.into(), spell).is_some() {
            return Err("Duplicate spell resource ID".into());
        }
    }
    let resources = if f.contains_key("spontaneous") {
        let mut slots = BTreeMap::new();
        for level in 0..=9 {
            slots.insert(level, number(f, &format!("slots_{level}"))?);
        }
        SpellResources::Spontaneous {
            known: spells,
            slots,
            blocked_until: BTreeMap::new(),
        }
    } else {
        SpellResources::Prepared { spells }
    };
    let ledger = CasterLedger {
        source: value(f, "source")?.into(),
        resources,
    };
    if f.contains_key("external_recovery") {
        engine.recover_external_caster_spells(
            d,
            value(f, "target")?,
            value(f, "recovery_id")?,
            ledger,
            f.contains_key("completed_recovery"),
            value(f, "external_recovery_choices")?
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(str::to_owned)
                .collect(),
        )
    } else {
        engine.register_spelltheft_caster(d, value(f, "target")?, ledger)
    }
}

fn execute_spelltheft_steal(
    op: SpelltheftDetectionOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    use SpelltheftDetectionOp as Op;
    match op {
        Op::SpelltheftWilling => {
            let req: SpelltheftWillingForm = deserialize_form(f)?;
            engine.steal_willing_spell_with_consumption(
                d,
                StealWillingSpell {
                    target: &req.target,
                    requested: &req.resource,
                    random_roll: req.random,
                    discard: &req.discard,
                    standard_available: req.standard_available,
                    consume: spelleater_consumption(f)?.as_ref(),
                },
            )
        }
        Op::SpelltheftExternalAttempt => engine.record_spelltheft_caster_attempt(
            d,
            value(f, "target")?,
            value(f, "attempt_id")?,
            value(f, "resource")?,
            f.contains_key("committed"),
            f.contains_key("succeeded"),
        ),
        Op::SpelltheftEnergyTouch | Op::SpelltheftEnergyQueue => {
            let requested = opt_parse_enum(f, "energy", "Invalid energy type")?;
            let random = opt_scalar(f, "random", "Invalid resistance random roll")?;
            let expires = opt_scalar(f, "source_expires", "Invalid temporary resistance expiry")?;
            if op == Op::SpelltheftEnergyQueue {
                engine.queue_steal_energy_attack(
                    d,
                    pcgen_core::spelltheft::StealEnergyAttack {
                        target: value(f, "target")?.into(),
                        energy: requested,
                        random_roll: random,
                        source: value(f, "source")?.into(),
                        source_expires: expires,
                    },
                )
            } else {
                engine.steal_willing_energy_resistance(
                    d,
                    StealWillingEnergyResistance {
                        target: value(f, "target")?,
                        requested,
                        random_roll: random,
                        source: value(f, "source")?,
                        source_expires: expires,
                        standard_available: f.contains_key("standard_available"),
                    },
                )
            }
        }
        Op::SpelltheftEnergyClear => engine.clear_steal_energy_attack(d),
        Op::SpelltheftSrTouch | Op::SpelltheftSrQueue => {
            let expires = opt_scalar(f, "source_expires", "Invalid temporary SR expiration")?;
            if op == Op::SpelltheftSrQueue {
                engine.queue_steal_sr_attack(
                    d,
                    pcgen_core::spelltheft::StealSpellResistanceAttack {
                        target: value(f, "target")?.into(),
                        source: value(f, "source")?.into(),
                        source_expires: expires,
                    },
                )
            } else {
                engine.steal_willing_spell_resistance(
                    d,
                    value(f, "target")?,
                    value(f, "source")?,
                    expires,
                    f.contains_key("standard_available"),
                )
            }
        }
        Op::SpelltheftSrClear => engine.clear_steal_sr_attack(d),
        _ => Err("Unknown operation".into()),
    }
}

fn execute_spelltheft_sla_and_effects(
    op: SpelltheftDetectionOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    use SpelltheftDetectionOp as Op;
    match op {
        Op::SpelltheftSlaRegister => engine.register_spell_like_source(
            d,
            value(f, "target")?,
            value(f, "ability_id")?,
            pcgen_core::spelltheft::SpellLikeSource {
                source: value(f, "source")?.into(),
                spell: value(f, "spell")?.into(),
                spell_level: number(f, "level")?,
                caster_level: number(f, "cl")?,
                save_dc: scalar(f, "dc")?,
                remaining: if f.contains_key("at_will") {
                    None
                } else {
                    Some(number(f, "remaining")?)
                },
                currently_available: f.contains_key("usable"),
                action: parse_enum(f, "action", "Invalid original SLA action")?,
            },
        ),
        Op::SpelltheftSlaTouch | Op::SpelltheftSlaQueue => {
            let random = opt_scalar(f, "random", "Invalid SLA random roll")?;
            let consume = spelleater_consumption(f)?;
            if op == Op::SpelltheftSlaQueue {
                engine.queue_steal_sla_attack(
                    d,
                    pcgen_core::spelltheft::StealSpellLikeAttack {
                        target: value(f, "target")?.into(),
                        ability_id: f.get("ability_id").map(String::as_str).unwrap_or("").into(),
                        random_roll: random,
                        consume,
                    },
                )
            } else {
                engine.steal_willing_spell_like_with_consumption(
                    d,
                    value(f, "target")?,
                    f.get("ability_id").map(String::as_str).unwrap_or(""),
                    random,
                    f.contains_key("standard_available"),
                    consume.as_ref(),
                )
            }
        }
        Op::SpelltheftSlaClear => engine.clear_steal_sla_attack(d),
        Op::SpelltheftEffectTouch | Op::SpelltheftEffectQueue => {
            let random = opt_scalar(f, "random", "Invalid effect selection roll")?;
            if op == Op::SpelltheftEffectQueue {
                engine.queue_steal_effect_attack(
                    d,
                    pcgen_core::spelltheft::StealSpellEffectAttack {
                        target: value(f, "target")?.into(),
                        casting: f.get("casting").map(String::as_str).unwrap_or("").into(),
                        random_roll: random,
                        can_affect_self: f.contains_key("can_affect_self"),
                        dispelable: f.contains_key("dispelable"),
                    },
                )
            } else {
                engine.steal_willing_spell_effect(
                    d,
                    StealWillingSpellEffect {
                        target: value(f, "target")?,
                        requested: f.get("casting").map(String::as_str).unwrap_or(""),
                        random_roll: random,
                        can_affect_self: f.contains_key("can_affect_self"),
                        dispelable: f.contains_key("dispelable"),
                        standard_available: f.contains_key("standard_available"),
                    },
                )
            }
        }
        Op::SpelltheftEffectClear => engine.clear_steal_effect_attack(d),
        _ => Err("Unknown operation".into()),
    }
}

fn execute_spelltheft_cast_and_use(
    op: SpelltheftDetectionOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    use SpelltheftDetectionOp as Op;
    match op {
        Op::SpelltheftSlaUse => {
            let die = opt_scalar(f, "defensive_die", "Invalid SLA Concentration d20")?;
            let mut injuries = vec![];
            for index in 0..4 {
                let hit_key = format!("sla_injury_{index}");
                let die_key = format!("sla_injury_die_{index}");
                let hit = f.get(&hit_key).map(|value| value.trim()).unwrap_or("");
                let roll = f.get(&die_key).map(|value| value.trim()).unwrap_or("");
                if hit.is_empty() && roll.is_empty() {
                    continue;
                }
                if hit.is_empty() {
                    return Err("Supply the SLA activation injury hit ID".into());
                }
                injuries.push(pcgen_core::spelltheft::SpellLikeActivationInjury {
                    hit_id: hit.into(),
                    die: roll
                        .parse()
                        .map_err(|_| "Invalid SLA injury Concentration d20")?,
                });
            }
            let environment: Vec<pcgen_core::spelltheft::SpellLikeEnvironmentCheck> = f
                .get("sla_environment")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    serde_json::from_str(value)
                        .map_err(|error| format!("Invalid SLA environment checks: {error}"))
                })
                .transpose()?
                .unwrap_or_default();
            engine.use_stolen_spell_like_with_context(
                d,
                StolenSpellLikeUse {
                    id: value(f, "stored_id")?,
                    action_available: f.contains_key("action_available"),
                    suppressed: f.contains_key("suppressed"),
                    defensive_die: die,
                    injuries: &injuries,
                    environment: &environment,
                },
            )
        }
        Op::SpelltheftSlaSourceUse => engine.consume_source_spell_like(
            d,
            value(f, "target")?,
            value(f, "ability_id")?,
            value(f, "attempt_id")?,
            f.contains_key("committed"),
        ),
        Op::SpelltheftAttackClear => engine.clear_steal_spell_attack(d),
        Op::SpelltheftCast => {
            let optional = |key: &str| opt_scalar::<u32>(f, key, &format!("Invalid {key}"));
            let request = pcgen_core::spelltheft::StolenSpellCast {
                immediate_absorption: f.contains_key("immediate_absorption"),
                subsequent_turn: f.contains_key("subsequent_turn"),
                action_available: f.contains_key("action_available"),
                components_available: f.contains_key("components_available"),
                armor_failure: number(f, "armor_failure")?,
                shield_failure: number(f, "shield_failure")?,
                failure_die: optional("failure_die")?,
                deaf_die: optional("deaf_die")?,
                defensive_die: optional("defensive_die")?,
            };
            let own = f.get("own_spell").map(String::as_str).unwrap_or("").trim();
            if own.is_empty() {
                engine.cast_stolen_spell(d, value(f, "stored_id")?, &request)
            } else {
                let armor = pcgen_core::magic::ArmorContext {
                    armor: parse_enum(f, "armor_weight", "Invalid actual armor weight")?,
                    shield: parse_enum(f, "shield_weight", "Invalid actual shield weight")?,
                    armor_failure: request.armor_failure,
                    shield_failure: request.shield_failure,
                };
                engine.cast_spellthief_with_stolen_energy(
                    d,
                    value(f, "stored_id")?,
                    own,
                    armor,
                    &request,
                )
            }
        }
        Op::SpelltheftAttackQueue => {
            let random_roll = opt_scalar(f, "random", "Invalid random selection roll")?;
            let discard = f
                .get("discard")
                .map(String::as_str)
                .unwrap_or("")
                .lines()
                .map(str::trim)
                .filter(|id| !id.is_empty())
                .map(str::to_owned)
                .collect();
            engine.queue_steal_spell_attack(
                d,
                pcgen_core::spelltheft::StealSpellAttack {
                    target: value(f, "target")?.into(),
                    requested: f.get("resource").map(String::as_str).unwrap_or("").into(),
                    random_roll,
                    discard,
                    consume: spelleater_consumption(f)?,
                },
            )
        }
        _ => Err("Unknown operation".into()),
    }
}

fn execute_read_magic_and_ghost_sound(
    op: SpelltheftDetectionOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    use SpelltheftDetectionOp as Op;
    match op {
        Op::ReadMagicWardIdentify => {
            let level = opt_scalar(f, "ward_spell_level", "Invalid symbol spell level")?;
            engine.identify_ward_with_read_magic(
                d,
                ReadMagicWardIdentification {
                    event: value(f, "reading_event")?,
                    session: value(f, "session")?,
                    inscription: value(f, "writing")?,
                    kind: value(f, "ward_kind")?,
                    spell_level: level,
                    die: number(f, "spellcraft_die")?,
                    source: value(f, "source")?,
                    actual_context: f.contains_key("actual_context"),
                },
            )
        }
        Op::MagicalInscriptionRegister => engine.register_magical_inscription(
            d,
            value(f, "writing")?,
            value(f, "document")?,
            number(f, "pages")?,
            value(f, "source")?,
        ),
        Op::NativeReadMagicEnd => {
            engine.end_native_read_magic(d, value(f, "session")?, value(f, "source")?)
        }
        Op::NativeReadMagicDecipher => engine.decipher_with_native_read_magic(
            d,
            NativeReadMagicDecipher {
                event: value(f, "reading_event")?,
                session: value(f, "session")?,
                writing: value(f, "writing")?,
                started: scalar(f, "reading_started")?,
                pages: number(f, "pages")?,
                source: value(f, "source")?,
                actual_reading: f.contains_key("actual_context"),
            },
        ),
        Op::GhostSoundListen => {
            let bonus = opt_scalar(
                f,
                "external_listen_bonus",
                "Invalid external Listen modifier",
            )?;
            engine.listen_for_native_ghost_sound(
                d,
                GhostSoundListenRequest {
                    event: value(f, "listen_event")?,
                    casting: value(f, "casting")?,
                    listener: value(f, "listener")?,
                    die: number(f, "listen_die")?,
                    external_bonus: bonus,
                    base_dc: scalar(f, "base_listen_dc")?,
                    doors: number(f, "doors")?,
                    walls: number(f, "walls")?,
                    distracted: f.contains_key("listen_distracted"),
                    retry: f.contains_key("listen_retry"),
                    source: value(f, "source")?,
                    actual_context: f.contains_key("actual_context"),
                },
            )
        }
        Op::GhostSoundProof => engine.prove_native_ghost_sound(
            d,
            value(f, "casting")?,
            value(f, "listener")?,
            value(f, "source")?,
            f.contains_key("actual_context"),
        ),
        Op::GhostSoundWarning => engine.warn_native_ghost_sound(
            d,
            value(f, "casting")?,
            value(f, "warning_from")?,
            value(f, "listener")?,
            value(f, "source")?,
            f.contains_key("actual_context"),
        ),
        Op::GhostSoundHear => {
            let die = opt_scalar(f, "will_die", "Invalid Will d20")?;
            engine.hear_native_ghost_sound_with_warning(
                d,
                GhostSoundHearing {
                    casting: value(f, "casting")?,
                    listener: value(f, "listener")?,
                    die,
                    interaction: f.contains_key("interaction"),
                    source: value(f, "source")?,
                    actual_hearing: f.contains_key("actual_context"),
                },
                f.contains_key("use_warning"),
            )
        }
        Op::GhostSoundDismiss => engine.dismiss_native_ghost_sound(
            d,
            value(f, "casting")?,
            value(f, "source")?,
            f.contains_key("actual_context"),
        ),
        Op::DuskbladeGhostSound => {
            let activation = simple_sla_activation(f)?;
            engine.activate_duskblade_ghost_sound(
                d,
                [scalar(f, "sound_x")?, scalar(f, "sound_y")?],
                value(f, "sound_character")?,
                number(f, "human_volume")?,
                DuskbladeAttunementContext {
                    source: value(f, "source")?,
                    activation: &activation,
                    suppressed: f.contains_key("sla_suppressed"),
                    actual_context: f.contains_key("actual_context"),
                },
            )
        }
        _ => Err("Unknown operation".into()),
    }
}

fn execute_duskblade_cantrips(
    op: SpelltheftDetectionOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    use SpelltheftDetectionOp as Op;
    match op {
        Op::DancingLightsDismiss => engine.dismiss_dancing_lights(
            d,
            value(f, "casting")?,
            value(f, "source")?,
            f.contains_key("actual_context"),
        ),
        Op::DancingLightsMove => {
            let positions =
                parse_grid_positions(value(f, "light_positions")?, "Use x,y grid pairs")?;
            let feet = value(f, "light_path_feet")?
                .split_whitespace()
                .map(|value| {
                    value
                        .parse::<u32>()
                        .map_err(|_| "Invalid light path distance")
                })
                .collect::<Result<Vec<_>, _>>()?;
            engine.redirect_dancing_lights(
                d,
                DancingLightsRedirect {
                    casting: value(f, "casting")?,
                    center: [scalar(f, "center_x")?, scalar(f, "center_y")?],
                    positions,
                    path_feet: feet,
                    source: value(f, "source")?,
                    actual_routes: f.contains_key("actual_context"),
                },
            )
        }
        Op::DuskbladeDancingLights => {
            let positions = parse_grid_positions(
                value(f, "light_positions")?,
                "Use x,y grid coordinates separated by spaces",
            )?;
            let activation = simple_sla_activation(f)?;
            engine.activate_duskblade_dancing_lights(
                d,
                [scalar(f, "center_x")?, scalar(f, "center_y")?],
                positions,
                DuskbladeAttunementContext {
                    source: value(f, "source")?,
                    activation: &activation,
                    suppressed: f.contains_key("sla_suppressed"),
                    actual_context: f.contains_key("actual_context"),
                },
            )
        }
        Op::DuskbladeReadMagic => {
            let activation = simple_sla_activation(f)?;
            engine.activate_duskblade_read_magic(
                d,
                value(f, "source")?,
                &activation,
                f.contains_key("sla_suppressed"),
                f.contains_key("actual_context"),
            )
        }
        Op::DuskbladeFlare => {
            let activation = simple_sla_activation(f)?;
            engine.activate_duskblade_flare(
                d,
                value(f, "target")?,
                f.contains_key("sightless"),
                DuskbladeAttunementContext {
                    source: value(f, "source")?,
                    activation: &activation,
                    suppressed: f.contains_key("sla_suppressed"),
                    actual_context: f.contains_key("actual_context"),
                },
            )
        }
        _ => Err("Unknown operation".into()),
    }
}

fn execute_detection(
    op: SpelltheftDetectionOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    use SpelltheftDetectionOp as Op;
    match op {
        Op::DetectionEnvironment => engine.resolve_detection_environment(
            d,
            value(f, "detection")?,
            value(f, "event")?,
            parse_enum(f, "environment", "Invalid detection environment")?,
            value(f, "source")?,
            number(f, "die")?,
        ),
        Op::DetectionSpellDistraction => engine.resolve_detection_spell_distraction(
            d,
            value(f, "detection")?,
            value(f, "source_casting")?,
            number(f, "source_round")?,
            number(f, "die")?,
            f.contains_key("actual_distraction"),
        ),
        Op::SpellthiefDetectStart => execute_detect_start("Spellthief", engine, d, f),
        Op::WarlockDetectStart => execute_detect_start("Warlock", engine, d, f),
        Op::DuskbladeDetectStart => execute_detect_start("Duskblade", engine, d, f),
        Op::SpellthiefDetectEnd => engine.end_spellthief_detect_magic(d),
        Op::SpellthiefArcaneStart => engine.start_spellthief_arcane_sight(
            d,
            f.contains_key("own_action"),
            f.contains_key("swift_available"),
            f.contains_key("sla_suppressed"),
        ),
        Op::SpellthiefArcaneEnd => {
            engine.end_spellthief_arcane_sight(d, f.contains_key("standard_available"))
        }
        Op::SpellthiefArcaneFocus => {
            let optional = |key: &str| opt_scalar::<u32>(f, key, &format!("Invalid {key}"));
            engine.focus_spellthief_arcane_sight(
                d,
                value(f, "target")?,
                f.contains_key("standard_available"),
                f.contains_key("visible"),
                f.contains_key("sla_suppressed"),
                &pcgen_core::tactics::ArcaneSightCreatureFacts {
                    source: value(f, "source")?.into(),
                    has_arcane_casting: f.contains_key("has_arcane"),
                    has_divine_casting: f.contains_key("has_divine"),
                    has_spell_like_abilities: f.contains_key("has_sla"),
                    available_arcane_level: optional("arcane_level")?,
                    available_divine_level: optional("divine_level")?,
                    available_spell_like_level: optional("sla_level")?,
                },
            )
        }
        Op::SpellthiefDetectInjury => {
            engine.resolve_detect_magic_injury(d, scalar(f, "injury_index")?, number(f, "die")?)
        }
        Op::LingeringMagicAura => {
            let req: LingeringMagicAuraForm = deserialize_form(f)?;
            engine.record_lingering_magic_aura(
                d,
                LingeringMagicAuraRecord {
                    id: &req.aura_id,
                    source: &req.aura_source,
                    spell_level: req.spell_level,
                    item_level: req.item_level,
                    ended_at: req.ended_at,
                    die: req.duration_die,
                },
            )
        }
        Op::SpellthiefArcaneScan => engine.scan_spellthief_arcane_sight(
            d,
            &magic_aura_facts(f)?,
            f.contains_key("sla_suppressed"),
        ),
        Op::SpellthiefDetectInitial => engine.report_detect_magic_initial_round(
            d,
            &magic_aura_facts(f)?,
            f.contains_key("sla_suppressed"),
        ),
        Op::SpellthiefDetectStudy => {
            let auras = magic_aura_facts(f)?;
            let req: SpellthiefDetectStudyForm = deserialize_form(f)?;
            engine.study_spellthief_detect_magic_with_context(
                d,
                DetectMagicStudyRequest {
                    area: &req.area,
                    auras: &auras,
                    standard_available: req.standard_available,
                    sla_suppressed: req.sla_suppressed,
                    grapple_die: req.grapple_die,
                    environment: &req.maintenance_environment,
                },
            )
        }
        _ => Err("Unknown operation".into()),
    }
}
