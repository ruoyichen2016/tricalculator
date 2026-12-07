//! Native object registration and one standard-action sunder attack.
use super::form_spec::{FieldBuilder, FieldDef as F, FormCtx, FormSpec};
use super::forms::{number, value, FormError, FormResult};
use pcgen_core::sunder::*;
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

const DEFENDING_GRIPS: &[(&str, &str)] = &[
    ("light", "Light"),
    ("one_handed", "One-handed"),
    ("two_handed", "Two-handed"),
];

const OBJECT_KINDS: &[(&str, &str)] = &[
    ("held_weapon", "Held weapon"),
    ("held_shield", "Held shield"),
    ("carried_or_worn_item", "Other carried or worn item"),
    ("worn_armor", "Worn armor (cannot be sundered)"),
];

const OBJECT_SIZES: &[&str] = &[
    "fine",
    "diminutive",
    "tiny",
    "small",
    "medium",
    "large",
    "huge",
    "gargantuan",
    "colossal",
];

const DESTRUCTION_FOCUS_TIMINGS: &[(&str, &str)] = &[
    ("", "Do not expend focus"),
    ("before_attack", "Expend before attack evaluation"),
    (
        "after_attack_roll",
        "Expend after attack roll, before damage",
    ),
];

const DEFENDING_WEAPON_FIELDS: &[F<'static>] = &[
    F::Text(
        "Native defending weapon equipment ID (held weapon/shield only)",
        "defending_equipment",
    ),
    F::SelAt(
        "Defending weapon category",
        "grip",
        DEFENDING_GRIPS,
        Some("one_handed"),
    ),
    F::NumVal(
        "Complete ordinary defending attack modifier, excluding sunder grip and relative size",
        "defending_modifier",
        "0",
    ),
    F::Text(
        "Actual defending weapon and modifier source",
        "defending_source",
    ),
];

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.details_intro(
        "Sunder: weapon attack against a held or carried object",
        "Resolve one manufactured melee weapon attack using the saved weapon setup and tracked standard action. Held weapons and shields use opposed weapon attack rolls. Other carried or worn items use object AC; worn armor cannot be sundered. The active Destruction psychic aura halves normal hardness for this attack, rounded down. The recorded object's normal hardness remains unchanged.",
        |ui| {
            render_register_and_defense(ui, d);
            render_sunder_attack(ui, d);
        },
    );
}

fn render_register_and_defense(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.form(
        FormSpec::new("sunder_register", "Register original object once")
            .defs(&[
                F::Text("New physical object ID", "object"),
                F::Text("Object name", "name"),
                F::Text("Native object equipment ID, if available", "equipment"),
                F::Text("Registered holder actor ID", "holder"),
                F::Text(
                    "Actual object material, enhancement, hardness and HP source",
                    "source",
                ),
                F::Sel("Object kind", "kind", OBJECT_KINDS),
            ])
            .select_values("Object size", "size", OBJECT_SIZES, Some("medium"))
            .defs(&[
                F::NumVal("Actual normal hardness", "hardness", "5"),
                F::NumVal("Actual maximum object HP", "maximum_hp", "10"),
                F::NumVal("Actual current object HP", "current_hp", "10"),
            ])
            .defs(DEFENDING_WEAPON_FIELDS),
    );
    ui.status_items(
        d.class_play
            .combat
            .sunder_objects
            .iter()
            .map(|(object, item)| {
                format!(
                    "{object}: {} held by {}, {:?}; normal hardness {}, HP {}/{}. {}",
                    item.name,
                    item.holder,
                    item.kind,
                    item.hardness,
                    item.current_hp,
                    item.maximum_hp,
                    item.source
                )
            }),
    );
    ui.form(
        FormSpec::new(
            "sunder_defending_weapon",
            "Update actual opposed defense without resetting object HP",
        )
        .text("Existing held weapon/shield object ID", "object", "")
        .defs(DEFENDING_WEAPON_FIELDS),
    );
}

fn render_sunder_attack(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.form(
        FormSpec::new("sunder_attack", "Spend standard action and resolve sunder")
            .defs(&[
                F::Text("Unique actual sunder attempt ID", "event"),
                F::Text("Registered target object ID", "object"),
                F::Num("Attacker d20", "die"),
                F::Num("Opposing weapon d20, held weapon/shield only", "opposed_die"),
                F::Text(
                    "Exact-tie reroll pairs, attacker/defender (for example 8/8 12/7)",
                    "tie_rerolls",
                ),
                F::Text(
                    "Individual unmultiplied weapon damage dice, separated by spaces",
                    "damage_dice",
                ),
                F::NumVal("Actual concealment percentage, 0 through 50", "concealment", "0"),
                F::Num("Concealment percentile, only if applicable", "concealment_die"),
                F::Num(
                    "Blind-Fight retry percentile after failed concealment, if applicable",
                    "concealment_retry",
                ),
                F::Text(
                    "Actual object, weapon suitability, concealment and resolved reactions source",
                    "source",
                ),
                F::Check(
                    "All required opportunity attacks and reactions have resolved",
                    "opportunities_resolved",
                ),
                F::Check(
                    "This physical weapon is effective against the actual object material",
                    "weapon_effective",
                ),
                F::Check(
                    "All supplied circumstances and dice belong to this actual attack",
                    "actual_context",
                ),
            ])
            .details("Destruction mantle: optional focus expenditure", |g| {
                g.defs(&[
                    F::Note("Complete Psionic p.68 permits expending focus as part of a sunder to treat hardness as 4 lower. The precise timing relative to the attack roll and ordering with other hardness effects require a sourced ruling. The declared expenditure occurs on a hit or a miss."),
                    F::Sel("Declared focus timing", "destruction_focus_timing", DESTRUCTION_FOCUS_TIMINGS),
                    F::Text("Focus timing ruling and actual declaration source", "destruction_focus_source"),
                    F::Check("Focus expenditure and timing were declared before rolling this attack", "destruction_focus_declared"),
                ])
            })
            .details("Combined hardness effects", |g| {
                g.defs(&[
                    F::Note("When two or more effects apply, record each once in the adjudicated order. Available operation names are destruction_aura, destruction_focus and adamantine. A single active operation needs no ordering entry."),
                    F::Text("Hardness operations in order, separated by spaces", "hardness_operations"),
                    F::Text("Source for the combined hardness order", "hardness_order_source"),
                ])
            })
            .footer("Self's ordinary attack and damage modifiers are derived from the character and weapon. The holder's opposed modifier and the object's material statistics remain sourced scene facts. This entry does not yet replace an attack inside a full attack or resolve mixed energy damage against objects."),
    );
    for (event, result) in &d.class_play.combat.sunder_results {
        ui.p(format!(
            "{event}: object {}, attack total {}, opposed total {:?}, object AC {:?}, hit {}; damage {}, effective hardness {} (normal {}), HP lost {}, remaining {}, destroyed {}. Destruction aura applied {}. {}",
            result.request.object,
            result.attack_total,
            result.opposed_total,
            result.armor_class,
            result.hit,
            result.damage_before_hardness,
            result.effective_hardness,
            result.normal_hardness,
            result.hp_lost,
            result.remaining_hp,
            result.destroyed,
            result.destruction_aura.is_some(),
            result.request.source
        ));
        if let Some(focus) = &result.spent_destruction_focus {
            ui.p(format!("Destruction focus expended from {}.", focus.source));
        }
        ui.status_items(result.destruction_mantle_sources.iter().map(|source| {
            format!(
                "Destruction mantle available at declaration: {}. Acquisition: {}",
                source.class_id, source.acquisition_source
            )
        }));
        ui.status_items(result.hardness_steps.iter().map(|step| {
            format!(
                "{:?}: hardness {} → {}.",
                step.operation, step.before, step.after
            )
        }));
    }
}

fn defending_weapon(f: &BTreeMap<String, String>) -> FormResult<SunderDefendingWeapon> {
    Ok(SunderDefendingWeapon {
        equipment: value(f, "defending_equipment")?.into(),
        grip: serde_json::from_value(serde_json::Value::String(value(f, "grip")?.into()))
            .map_err(|_| FormError::invalid_field("Invalid defending weapon grip"))?,
        attack_modifier: value(f, "defending_modifier")?
            .parse()
            .map_err(|_| FormError::invalid_field("Invalid defending attack modifier"))?,
        source: value(f, "defending_source")?.into(),
    })
}

pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    match value(f, "op")? {
        "sunder_register" => {
            let kind: SunderObjectKind =
                serde_json::from_value(serde_json::Value::String(value(f, "kind")?.into()))
                    .map_err(|_| FormError::invalid_field("Invalid object kind"))?;
            Ok(engine.register_sunder_object(
                d,
                value(f, "object")?,
                SunderObject {
                    name: value(f, "name")?.into(),
                    equipment: f
                        .get("equipment")
                        .filter(|value| !value.trim().is_empty())
                        .cloned(),
                    holder: value(f, "holder")?.into(),
                    kind,
                    size: serde_json::from_value(serde_json::Value::String(
                        value(f, "size")?.into(),
                    ))
                    .map_err(|_| FormError::invalid_field("Invalid object size"))?,
                    hardness: number(f, "hardness")?,
                    maximum_hp: number(f, "maximum_hp")?,
                    current_hp: number(f, "current_hp")?,
                    defending_weapon: if matches!(
                        kind,
                        SunderObjectKind::HeldWeapon | SunderObjectKind::HeldShield
                    ) {
                        Some(defending_weapon(f)?)
                    } else {
                        None
                    },
                    source: value(f, "source")?.into(),
                },
            )?)
        }
        "sunder_defending_weapon" => Ok(engine.update_sunder_defending_weapon(
            d,
            value(f, "object")?,
            defending_weapon(f)?,
        )?),
        "sunder_attack" => {
            let optional = |key: &str| -> FormResult<Option<u32>> {
                f.get(key)
                    .filter(|value| !value.trim().is_empty())
                    .map(|value| {
                        value
                            .parse()
                            .map_err(|_| FormError::invalid_field(format!("Invalid {key}")))
                    })
                    .transpose()
            };
            let ties = f
                .get("tie_rerolls")
                .map(String::as_str)
                .unwrap_or("")
                .split_whitespace()
                .map(|pair| {
                    let (own, other) = pair.split_once('/').ok_or_else(|| {
                        FormError::invalid_field("Supply tie-break dice as attacker/defender pairs")
                    })?;
                    Ok([
                        own.parse().map_err(|_| {
                            FormError::invalid_field("Invalid attacker tie-break d20")
                        })?,
                        other.parse().map_err(|_| {
                            FormError::invalid_field("Invalid defender tie-break d20")
                        })?,
                    ])
                })
                .collect::<FormResult<Vec<[u32; 2]>>>()?;
            let damage = f
                .get("damage_dice")
                .map(String::as_str)
                .unwrap_or("")
                .split_whitespace()
                .map(|die| {
                    die.parse()
                        .map_err(|_| FormError::invalid_field("Invalid weapon damage die"))
                })
                .collect::<FormResult<Vec<u32>>>()?;
            let destruction_focus = f
                .get("destruction_focus_timing")
                .filter(|value| !value.trim().is_empty())
                .map(|timing| -> FormResult<SunderDestructionFocus> {
                    Ok(SunderDestructionFocus {
                        timing: serde_json::from_value(serde_json::Value::String(timing.clone()))
                            .map_err(|_| {
                            FormError::invalid_field("Invalid Destruction focus timing")
                        })?,
                        declared_before_roll: f.contains_key("destruction_focus_declared"),
                        source: value(f, "destruction_focus_source")?.into(),
                    })
                })
                .transpose()?;
            let hardness_order = f
                .get("hardness_operations")
                .filter(|value| !value.trim().is_empty())
                .map(|operations| -> FormResult<SunderHardnessOrder> {
                    Ok(SunderHardnessOrder {
                        operations: operations
                            .split_whitespace()
                            .map(|operation| {
                                serde_json::from_value(serde_json::Value::String(operation.into()))
                                    .map_err(|_| {
                                        FormError::invalid_field("Invalid hardness operation")
                                    })
                            })
                            .collect::<FormResult<Vec<SunderHardnessOperation>>>()?,
                        source: value(f, "hardness_order_source")?.into(),
                    })
                })
                .transpose()?;
            Ok(engine.resolve_native_sunder(
                d,
                &NativeSunderRequest {
                    event: value(f, "event")?.into(),
                    object: value(f, "object")?.into(),
                    die: number(f, "die")?,
                    opposed_die: optional("opposed_die")?,
                    tie_rerolls: ties,
                    damage_dice: damage,
                    concealment: number(f, "concealment")?,
                    concealment_die: optional("concealment_die")?,
                    concealment_retry: optional("concealment_retry")?,
                    opportunities_resolved: f.contains_key("opportunities_resolved"),
                    weapon_effective: f.contains_key("weapon_effective"),
                    actual_context: f.contains_key("actual_context"),
                    source: value(f, "source")?.into(),
                    destruction_focus,
                    hardness_order,
                },
            )?)
        }
        _ => Err(FormError::invalid_field("Unknown sunder action")),
    }
}
