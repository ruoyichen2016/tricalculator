//! Native object registration and one standard-action sunder attack.
use super::forms::{begin, checked, input, number, value};
use super::ui::escape;
use pcgen_core::sunder::*;
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

fn defending_weapon_fields(out: &mut String) {
    input(
        out,
        "Native defending weapon equipment ID (held weapon/shield only)",
        "defending_equipment",
        "",
        "text",
    );
    out.push_str("<label>Defending weapon category<select name=grip><option value=light>Light</option><option value=one_handed selected>One-handed</option><option value=two_handed>Two-handed</option></select></label>");
    input(
        out,
        "Complete ordinary defending attack modifier, excluding sunder grip and relative size",
        "defending_modifier",
        "0",
        "number",
    );
    input(
        out,
        "Actual defending weapon and modifier source",
        "defending_source",
        "",
        "text",
    );
}

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    out.push_str("<details><summary>Sunder: weapon attack against a held or carried object</summary><p>Resolve one manufactured melee weapon attack using the saved weapon setup and tracked standard action. Held weapons and shields use opposed weapon attack rolls. Other carried or worn items use object AC; worn armor cannot be sundered. The active Destruction psychic aura halves normal hardness for this attack, rounded down. The recorded object's normal hardness remains unchanged.</p>");
    begin(out, id, d.class_play.revision, "sunder_register");
    for (label, key) in [
        ("New physical object ID", "object"),
        ("Object name", "name"),
        ("Native object equipment ID, if available", "equipment"),
        ("Registered holder actor ID", "holder"),
        (
            "Actual object material, enhancement, hardness and HP source",
            "source",
        ),
    ] {
        input(out, label, key, "", "text");
    }
    out.push_str("<label>Object kind<select name=kind><option value=held_weapon>Held weapon</option><option value=held_shield>Held shield</option><option value=carried_or_worn_item>Other carried or worn item</option><option value=worn_armor>Worn armor (cannot be sundered)</option></select></label><label>Object size<select name=size>");
    for size in [
        "fine",
        "diminutive",
        "tiny",
        "small",
        "medium",
        "large",
        "huge",
        "gargantuan",
        "colossal",
    ] {
        out.push_str(&format!(
            "<option value={size}{}>{size}</option>",
            if size == "medium" { " selected" } else { "" }
        ));
    }
    out.push_str("</select></label>");
    for (label, key, default) in [
        ("Actual normal hardness", "hardness", "5"),
        ("Actual maximum object HP", "maximum_hp", "10"),
        ("Actual current object HP", "current_hp", "10"),
    ] {
        input(out, label, key, default, "number");
    }
    defending_weapon_fields(out);
    out.push_str("<button>Register original object once</button></form>");
    for (object, item) in &d.class_play.combat.sunder_objects {
        out.push_str(&format!(
            "<p>{}: {} held by {}, {:?}; normal hardness {}, HP {}/{}. {}</p>",
            escape(object),
            escape(&item.name),
            escape(&item.holder),
            item.kind,
            item.hardness,
            item.current_hp,
            item.maximum_hp,
            escape(&item.source)
        ));
    }
    begin(out, id, d.class_play.revision, "sunder_defending_weapon");
    input(
        out,
        "Existing held weapon/shield object ID",
        "object",
        "",
        "text",
    );
    defending_weapon_fields(out);
    out.push_str(
        "<button>Update actual opposed defense without resetting object HP</button></form>",
    );
    begin(out, id, d.class_play.revision, "sunder_attack");
    for (label, key, default, kind) in [
        ("Unique actual sunder attempt ID", "event", "", "text"),
        ("Registered target object ID", "object", "", "text"),
        ("Attacker d20", "die", "", "number"),
        (
            "Opposing weapon d20, held weapon/shield only",
            "opposed_die",
            "",
            "number",
        ),
        (
            "Exact-tie reroll pairs, attacker/defender (for example 8/8 12/7)",
            "tie_rerolls",
            "",
            "text",
        ),
        (
            "Individual unmultiplied weapon damage dice, separated by spaces",
            "damage_dice",
            "",
            "text",
        ),
        (
            "Actual concealment percentage, 0 through 50",
            "concealment",
            "0",
            "number",
        ),
        (
            "Concealment percentile, only if applicable",
            "concealment_die",
            "",
            "number",
        ),
        (
            "Blind-Fight retry percentile after failed concealment, if applicable",
            "concealment_retry",
            "",
            "number",
        ),
        (
            "Actual object, weapon suitability, concealment and resolved reactions source",
            "source",
            "",
            "text",
        ),
    ] {
        input(out, label, key, default, kind);
    }
    checked(
        out,
        "All required opportunity attacks and reactions have resolved",
        "opportunities_resolved",
        false,
    );
    checked(
        out,
        "This physical weapon is effective against the actual object material",
        "weapon_effective",
        false,
    );
    checked(
        out,
        "All supplied circumstances and dice belong to this actual attack",
        "actual_context",
        false,
    );
    out.push_str("<details><summary>Destruction mantle: optional focus expenditure</summary><p>Complete Psionic p.68 permits expending focus as part of a sunder to treat hardness as 4 lower. The precise timing relative to the attack roll and ordering with other hardness effects require a sourced ruling. The declared expenditure occurs on a hit or a miss.</p><label>Declared focus timing<select name=destruction_focus_timing><option value=''>Do not expend focus</option><option value=before_attack>Expend before attack evaluation</option><option value=after_attack_roll>Expend after attack roll, before damage</option></select></label>");
    input(
        out,
        "Focus timing ruling and actual declaration source",
        "destruction_focus_source",
        "",
        "text",
    );
    checked(
        out,
        "Focus expenditure and timing were declared before rolling this attack",
        "destruction_focus_declared",
        false,
    );
    out.push_str("</details><details><summary>Combined hardness effects</summary><p>When two or more effects apply, record each once in the adjudicated order. Available operation names are destruction_aura, destruction_focus and adamantine. A single active operation needs no ordering entry.</p>");
    input(
        out,
        "Hardness operations in order, separated by spaces",
        "hardness_operations",
        "",
        "text",
    );
    input(
        out,
        "Source for the combined hardness order",
        "hardness_order_source",
        "",
        "text",
    );
    out.push_str("</details>");
    out.push_str("<p>Self's ordinary attack and damage modifiers are derived from the character and weapon. The holder's opposed modifier and the object's material statistics remain sourced scene facts. This entry does not yet replace an attack inside a full attack or resolve mixed energy damage against objects.</p><button>Spend standard action and resolve sunder</button></form>");
    for (event, result) in &d.class_play.combat.sunder_results {
        out.push_str(&format!("<p>{}: object {}, attack total {}, opposed total {:?}, object AC {:?}, hit {}; damage {}, effective hardness {} (normal {}), HP lost {}, remaining {}, destroyed {}. Destruction aura applied {}. {}</p>",escape(event),escape(&result.request.object),result.attack_total,result.opposed_total,result.armor_class,result.hit,result.damage_before_hardness,result.effective_hardness,result.normal_hardness,result.hp_lost,result.remaining_hp,result.destroyed,result.destruction_aura.is_some(),escape(&result.request.source)));
        if let Some(focus) = &result.spent_destruction_focus {
            out.push_str(&format!(
                "<p>Destruction focus expended from {}.</p>",
                escape(&focus.source)
            ));
        }
        for source in &result.destruction_mantle_sources {
            out.push_str(&format!(
                "<p>Destruction mantle available at declaration: {}. Acquisition: {}</p>",
                escape(&source.class_id),
                escape(&source.acquisition_source)
            ));
        }
        for step in &result.hardness_steps {
            out.push_str(&format!(
                "<p>{:?}: hardness {} → {}.</p>",
                step.operation, step.before, step.after
            ));
        }
    }
    out.push_str("</details>");
}

fn defending_weapon(f: &BTreeMap<String, String>) -> Result<SunderDefendingWeapon, String> {
    Ok(SunderDefendingWeapon {
        equipment: value(f, "defending_equipment")?.into(),
        grip: serde_json::from_value(serde_json::Value::String(value(f, "grip")?.into()))
            .map_err(|_| "Invalid defending weapon grip")?,
        attack_modifier: value(f, "defending_modifier")?
            .parse()
            .map_err(|_| "Invalid defending attack modifier")?,
        source: value(f, "defending_source")?.into(),
    })
}

pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    match value(f, "op")? {
        "sunder_register" => {
            let kind: SunderObjectKind =
                serde_json::from_value(serde_json::Value::String(value(f, "kind")?.into()))
                    .map_err(|_| "Invalid object kind")?;
            engine.register_sunder_object(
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
                    .map_err(|_| "Invalid object size")?,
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
            )
        }
        "sunder_defending_weapon" => {
            engine.update_sunder_defending_weapon(d, value(f, "object")?, defending_weapon(f)?)
        }
        "sunder_attack" => {
            let optional = |key: &str| -> Result<Option<u32>, String> {
                f.get(key)
                    .filter(|value| !value.trim().is_empty())
                    .map(|value| value.parse().map_err(|_| format!("Invalid {key}")))
                    .transpose()
            };
            let ties = f
                .get("tie_rerolls")
                .map(String::as_str)
                .unwrap_or("")
                .split_whitespace()
                .map(|pair| {
                    let (own, other) = pair
                        .split_once('/')
                        .ok_or("Supply tie-break dice as attacker/defender pairs")?;
                    Ok([
                        own.parse().map_err(|_| "Invalid attacker tie-break d20")?,
                        other
                            .parse()
                            .map_err(|_| "Invalid defender tie-break d20")?,
                    ])
                })
                .collect::<Result<Vec<[u32; 2]>, String>>()?;
            let damage = f
                .get("damage_dice")
                .map(String::as_str)
                .unwrap_or("")
                .split_whitespace()
                .map(|die| {
                    die.parse()
                        .map_err(|_| "Invalid weapon damage die".to_string())
                })
                .collect::<Result<Vec<u32>, String>>()?;
            let destruction_focus = f
                .get("destruction_focus_timing")
                .filter(|value| !value.trim().is_empty())
                .map(|timing| -> Result<SunderDestructionFocus, String> {
                    Ok(SunderDestructionFocus {
                        timing: serde_json::from_value(serde_json::Value::String(timing.clone()))
                            .map_err(|_| "Invalid Destruction focus timing")?,
                        declared_before_roll: f.contains_key("destruction_focus_declared"),
                        source: value(f, "destruction_focus_source")?.into(),
                    })
                })
                .transpose()?;
            let hardness_order = f
                .get("hardness_operations")
                .filter(|value| !value.trim().is_empty())
                .map(|operations| -> Result<SunderHardnessOrder, String> {
                    Ok(SunderHardnessOrder {
                        operations: operations
                            .split_whitespace()
                            .map(|operation| {
                                serde_json::from_value(serde_json::Value::String(operation.into()))
                                    .map_err(|_| "Invalid hardness operation".to_string())
                            })
                            .collect::<Result<Vec<SunderHardnessOperation>, String>>()?,
                        source: value(f, "hardness_order_source")?.into(),
                    })
                })
                .transpose()?;
            engine.resolve_native_sunder(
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
            )
        }
        _ => Err("Unknown sunder action".into()),
    }
}
