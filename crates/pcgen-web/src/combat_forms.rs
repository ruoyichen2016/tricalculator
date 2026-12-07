//! Saved weapon and DR facts in plain static forms; all arithmetic stays in the engine.
use super::{
    form_spec::{FieldBuilder, FieldDef as F, FormCtx, FormSpec, SelectOption},
    forms::{number, value, FormError, FormResult},
};
use pcgen_core::{class_play::BodyImmunity, combat::*};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

const TRAITS: &[(&str, &str)] = &[
    ("bludgeoning", "Bludgeoning"),
    ("piercing", "Piercing"),
    ("slashing", "Slashing"),
    ("magic", "Magic (+1 or higher)"),
    ("epic", "Epic (+6 or higher)"),
    ("silver", "Alchemical silver"),
    ("cold_iron", "Cold iron"),
    ("adamantine", "Adamantine"),
    ("good", "Good"),
    ("evil", "Evil"),
    ("lawful", "Lawful"),
    ("chaotic", "Chaotic"),
];

const WEAPON_MATERIALS: &[(&str, &str)] = &[
    ("ordinary", "Ordinary"),
    ("silver", "Alchemical silver"),
    ("cold_iron", "Cold iron"),
    ("adamantine", "Adamantine"),
];

const IMMUNITIES: &[(&str, &str)] = &[
    ("poison", "Poison immunity"),
    ("sickened", "Sickened-condition immunity"),
    ("nauseated", "Nauseated-condition immunity"),
    ("paralysis", "Paralysis immunity"),
    ("fatigue", "Fatigue immunity"),
    ("mind_affecting", "Mind-affecting immunity"),
    ("critical_hits", "Critical-hit immunity"),
    (
        "precision_damage",
        "Precision-damage immunity (confirmed source; ordinary criticals remain possible)",
    ),
];

fn matches_json_str<T: serde::Serialize>(value: &T, wire: &str) -> bool {
    serde_json::to_value(value).ok() == Some(serde_json::Value::String(wire.into()))
}

fn trait_options(selected: Option<WeaponTrait>) -> Vec<SelectOption> {
    std::iter::once(SelectOption::new("", "None"))
        .chain(TRAITS.iter().map(|&(v, label)| {
            SelectOption::new(v, label).selected(selected.is_some_and(|s| matches_json_str(&s, v)))
        }))
        .collect()
}

fn parse<T: serde::de::DeserializeOwned>(v: &str) -> FormResult<T> {
    serde_json::from_value(serde_json::Value::String(v.into()))
        .map_err(|_| FormError::invalid_field(format!("Invalid rule property {v}")))
}

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft, e: &Engine) {
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.section(
        "weapon-and-effects",
        "Weapons, reduction & ongoing spells",
        "",
        |ui| {
            if d.class_levels().iter().any(|c| c.class_id == "Duskblade") {
                render_channeling_weapon(ui, d, e);
            }
            render_dr_and_immunities(ui, d);
            render_power_attack(ui);
            render_stench_and_effects(ui, d);
        },
    );
}

fn render_channeling_weapon(ui: &mut FormCtx<'_>, d: &CharacterDraft, e: &Engine) {
    let setup = d.class_play.combat.combat_state.weapon.as_ref();
    let weapons = e
        .pack()
        .equipment
        .iter()
        .filter(|(_, w)| {
            w.damage.is_some() && w.type_tags.iter().any(|t| t.eq_ignore_ascii_case("Melee"))
        })
        .map(|(name, w)| {
            SelectOption::new(
                name,
                format!("{} ({})", name, w.damage.as_deref().unwrap_or("")),
            )
            .selected(setup.is_some_and(|s| s.equipment == *name))
        });
    let materials = WEAPON_MATERIALS.iter().map(|&(v, label)| {
        SelectOption::new(v, label)
            .selected(setup.is_some_and(|s| matches_json_str(&s.material, v)))
    });
    ui.details_form(
        "Channeling weapon",
        "",
        FormSpec::new("combat_weapon", "Save channeling weapon")
            .select("RAW melee weapon", "equipment", weapons)
            .number(
                "Actual magical enhancement (not equivalent item price bonus)",
                "enhancement",
                setup
                    .map(|s| s.enhancement.to_string())
                    .unwrap_or_else(|| "0".into()),
            )
            .select("Material", "material", materials)
            .checked(
                "Masterwork",
                "masterwork",
                setup.is_some_and(|s| s.masterwork),
            )
            .checked(
                "Wielded in two hands",
                "two_handed",
                setup.is_some_and(|s| s.two_handed),
            )
            .for_each(&TRAITS[8..], |f, &(v, label)| {
                f.checked(
                    label,
                    v,
                    setup.is_some_and(|s| s.alignments.iter().any(|t| matches_json_str(t, v))),
                )
            }),
    );
}

fn render_dr_and_immunities(ui: &mut FormCtx<'_>, d: &CharacterDraft) {
    for target in d.class_play.scene.actors.keys() {
        let existing = d.class_play.combat.combat_state.reductions.get(target);
        let count = existing.map_or(3, |r| r.len().max(3));
        let immunities = d.class_play.combat.combat_state.immunities.get(target);
        ui.details_form(
            format!("{target}: physical DR and immunities"),
            "",
            FormSpec::new("combat_dr", "Save DR and immunity facts")
                .hidden("target", target)
                .note("Each row is one DR source. Requirements in a row may be AND or OR. Sources do not add together. Leave amounts at 0 to record no DR.")
                .for_each(0..count, |f, i| {
                    let r = existing.and_then(|r| r.get(i));
                    let all = r.is_some_and(|r| r.bypass.len() == 1 && r.bypass[0].len() > 1);
                    let atoms: Vec<_> = r
                        .map(|r| r.bypass.iter().flatten().copied().collect())
                        .unwrap_or_default();
                    f.fieldset(format!("DR source {}", i + 1), |g| {
                        g.number(
                            "Reduction amount",
                            format!("amount_{i}"),
                            r.map(|r| r.amount.to_string())
                                .unwrap_or_else(|| "0".into()),
                        )
                        .select(
                            "Bypass logic",
                            format!("logic_{i}"),
                            [
                                SelectOption::new("any", "Any selected property (OR)")
                                    .selected(!all),
                                SelectOption::new("all", "All selected properties (AND)")
                                    .selected(all),
                            ],
                        )
                        .for_each(0..3, |g, j| {
                            g.select(
                                "Bypass property",
                                format!("trait_{i}_{j}"),
                                trait_options(atoms.get(j).copied()),
                            )
                        })
                    })
                })
                .for_each(IMMUNITIES, |f, &(v, label)| {
                    f.checked(
                        label,
                        v,
                        immunities.is_some_and(|xs| xs.iter().any(|x| matches_json_str(x, v))),
                    )
                }),
        );
    }
}

fn render_power_attack(ui: &mut FormCtx<'_>) {
    ui.details_form(
        "Power Attack declaration",
        "",
        FormSpec::new("combat_power_attack", "Record round Power Attack choice").defs(&[
            F::NumVal(
                "Power Attack penalty (0 through actual BAB)",
                "penalty",
                "0",
            ),
            F::Text("Actual before-attack choice evidence", "source"),
            F::Check(
                "Chosen before this turn's first attack roll",
                "before_attacks",
            ),
        ]),
    );
}

fn render_stench_and_effects(ui: &mut FormCtx<'_>, d: &CharacterDraft) {
    for (key, exposure) in d
        .class_play
        .combat
        .combat_state
        .exposures
        .iter()
        .filter(|(_, e)| e.saved.is_none() || e.class_poison_immune)
    {
        if exposure.class_poison_immune {
            ui.p(format!(
                "{}: stench exposure previously closed by class poison immunity. Recheck after immunity changes while exposed.",
                exposure.target
            ));
        } else {
            ui.err(format!(
                "{}: Ghoul Touch stench save pending; affected combat values are unavailable.",
                exposure.target
            ));
        }
        ui.form(
            FormSpec::new("combat_stench", "Resolve stench exposure")
                .hidden("exposure", key)
                .defs(&[F::Num(
                    "Stench Fortitude d20 (omit when class poison immunity applies)",
                    "roll",
                )]),
        );
        if exposure.saved.is_none() {
            ui.form(
                FormSpec::new("combat_stench_sr", "Resolve stench spell resistance")
                    .hidden("exposure", key)
                    .defs(&[F::Num(
                        "Original caster SR-check d20 (omit for SR-style immunity)",
                        "roll",
                    )]),
            );
        }
    }
    ui.status_items(d.class_play.combat.combat_state.effects.values().map(|e| {
        format!(
            "{}: {} · {:?}; expires at {} seconds (CL {}).",
            e.target, e.name, e.condition, e.expires, e.caster_level
        )
    }));
}

pub(super) fn execute(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    match value(f, "op")? {
        "combat_weapon" => Ok(e.save_weapon_setup(
            d,
            WeaponSetup {
                equipment: value(f, "equipment")?.into(),
                enhancement: number(f, "enhancement")?,
                material: parse(value(f, "material")?)?,
                masterwork: f.contains_key("masterwork"),
                two_handed: f.contains_key("two_handed"),
                alignments: TRAITS[8..]
                    .iter()
                    .filter(|(k, _)| f.contains_key(*k))
                    .map(|(k, _)| parse(k))
                    .collect::<FormResult<_>>()?,
            },
        )?),
        "combat_dr" => {
            let mut rules = vec![];
            for (k, v) in f.iter().filter(|(k, _)| k.starts_with("amount_")) {
                let n = v
                    .parse::<u32>()
                    .map_err(|_| FormError::invalid_field("Invalid DR amount"))?;
                if n == 0 {
                    continue;
                }
                let i = &k[7..];
                let mut atoms = vec![];
                for j in 0..3 {
                    if let Some(v) = f.get(&format!("trait_{i}_{j}")).filter(|v| !v.is_empty()) {
                        atoms.push(parse::<WeaponTrait>(v)?);
                    }
                }
                let bypass = if atoms.is_empty() {
                    vec![]
                } else if value(f, &format!("logic_{i}"))? == "all" {
                    vec![atoms]
                } else {
                    atoms.into_iter().map(|x| vec![x]).collect()
                };
                rules.push(PhysicalReduction { amount: n, bypass });
            }
            let mut result = e.save_physical_reduction(d, value(f, "target")?, rules)?;
            let immunities = IMMUNITIES
                .iter()
                .filter(|(k, _)| f.contains_key(*k))
                .map(|(k, _)| parse::<BodyImmunity>(k))
                .collect::<FormResult<_>>()?;
            result
                .state
                .combat
                .combat_state
                .immunities
                .insert(value(f, "target")?.into(), immunities);
            Ok(result)
        }
        "combat_power_attack" => Ok(e.declare_power_attack(
            d,
            number(f, "penalty")?,
            value(f, "source")?,
            f.contains_key("before_attacks"),
        )?),
        "combat_stench_sr" => {
            let roll = f
                .get("roll")
                .filter(|v| !v.trim().is_empty())
                .map(|v| {
                    v.parse::<u32>()
                        .map_err(|_| FormError::invalid_field("Invalid stench SR d20"))
                })
                .transpose()?;
            Ok(e.resolve_stench_spell_resistance(d, value(f, "exposure")?, roll)?)
        }
        "combat_stench" => {
            let roll = f
                .get("roll")
                .filter(|v| !v.trim().is_empty())
                .map(|v| {
                    v.parse::<u32>()
                        .map_err(|_| FormError::invalid_field("Invalid stench Fortitude d20"))
                })
                .transpose()?;
            Ok(e.resolve_stench_exposure_optional(d, value(f, "exposure")?, roll)?)
        }
        _ => Err(FormError::invalid_field("Unknown combat action")),
    }
}
