//! Native Samurai actions and source-bound encounter facts.
use super::{
    form_spec::{FieldBuilder, FieldDef as F, FieldGroup, FormCtx, FormSpec, ALIGNMENTS},
    forms::{number, value, FormError, FormResult},
};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

fn daisho_weapon(g: FieldGroup, prefix: &str) -> FieldGroup {
    g.prefixed(
        &format!("{prefix}_"),
        &[
            F::Text("Native equipment ID", "equipment"),
            F::NumVal("Enhancement bonus", "enhancement", "0"),
            F::TextVal(
                "Material: ordinary, silver, cold_iron, adamantine",
                "material",
                "ordinary",
            ),
            F::Check("Masterwork weapon", "masterwork"),
        ],
    )
    .for_each(ALIGNMENTS, |g, a| {
        g.check(format!("Weapon is {a}"), format!("{prefix}_{a}"))
    })
}

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    let level = d.level_in_class("Samurai");
    if level == 0 {
        return;
    }
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.details("Complete Warrior: Samurai", |ui| {
        render_blades(ui, d, level);
        render_standing(ui, d);
        if level >= 2 {
            render_daisho(ui);
        }
        if level >= 3 {
            render_kiai(ui, d, level);
        }
        if level >= 6 {
            render_staredown(ui, d, level);
        }
        if level >= 20 {
            render_frightful_presence(ui, d);
        }
    });
}

fn render_blades(ui: &mut FormCtx, d: &CharacterDraft, level: u32) {
    ui.details_intro(
        "Blade readiness and Iaijutsu Master",
        "Initialize actual scene readiness once. This does not create a draw event. Confirm actual daisho identity from its source; a renamed ordinary sword does not qualify. Native drawing tracks this blade, while complete hand occupancy remains a separate fact.",
        |ui| {
            ui.form_defs(
                "samurai_blade_initialize",
                "Initialize blade readiness",
                &[
                    F::Text("Current equipment weapon ID", "equipment"),
                    F::Text("Source for actual readiness and daisho identity", "source"),
                    F::Check("Blade already drawn in the initial scene", "drawn"),
                    F::Check("Actual masterwork katana or wakizashi identity confirmed", "daisho_confirmed"),
                ],
            );
            for (equipment, blade) in &d.class_play.combat.samurai_blade_readiness {
                ui.p(format!(
                    "{equipment}: {}; daisho identity confirmed {}. Source: {}",
                    if blade.drawn { "drawn" } else { "sheathed" },
                    blade.daisho_confirmed,
                    blade.source
                ));
                if blade.drawn {
                    ui.action_hidden("samurai_sheathe", "Sheathe blade: move action", &[("equipment", equipment)]);
                } else {
                    ui.form(
                        FormSpec::new("samurai_draw", "Draw blade and spend its action")
                            .hidden("equipment", equipment)
                            .defs(&[
                                F::Text("Unique native draw event", "event"),
                                F::Text("Actual free-hand and blade source", "source"),
                                F::Check("Actual free hand available", "free_hand"),
                            ])
                            .when(level >= 5, |f| {
                                f.check("Use Iaijutsu Master free draw for confirmed daisho", "free_draw")
                            }),
                    );
                }
            }
        },
    );
}

fn render_standing(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.p("Charisma-dependent powers require lawful alignment and honorable standing. Historical advancement reconstruction, full feat prerequisite identity and native atonement ritual casting remain incomplete.");
    if let Some(source) = &d.class_play.combat.samurai_dishonor {
        ui.p(format!("Unresolved grave dishonor: {source}"));
        ui.form_defs(
            "samurai_atonement",
            "Record completed Samurai atonement",
            &[
                F::Text("Source for completed appropriate atonement", "source"),
                F::Check("Appropriate atonement actually completed", "completed"),
                F::Check(
                    "Feudal lord offered this chance of redemption",
                    "lord_redemption",
                ),
            ],
        );
    } else {
        ui.form_defs(
            "samurai_dishonor",
            "Record grave dishonor",
            &[F::Text(
                "Actual grave breach of bushido and source",
                "source",
            )],
        );
    }
    if let Some(source) = d.encounter_ledger.samurai_advancement_lock() {
        ui.p(format!(
            "Permanent Samurai multiclass advancement lock: {source}. Atonement does not remove this restriction."
        ));
    }
    ui.form_defs(
        "samurai_prestige_permission",
        "Record future prestige-class exception",
        &[
            F::Text("Additional DM-approved prestige class ID", "prestige_class"),
            F::Text("Source for the DM's approval", "source"),
            F::Check(
                "DM explicitly approved this prestige class for Samurai advancement",
                "dm_approved",
            ),
        ],
    );
    ui.status_items(d.class_play.combat.samurai_prestige_permissions.iter().map(|(c, p)| {
        format!("Approved prestige exception: {c} — {}. Existing locks and class prerequisites remain.", p.source)
    }));
}

fn render_daisho(ui: &mut FormCtx) {
    ui.details_form(
        "Daisho full attack",
        "Use a masterwork katana and wakizashi, already drawn with one in each hand. Only trailing attacks may be omitted. Extra attacks from other effects and separate per-strike precision declarations remain incomplete.",
        FormSpec::new("samurai_daisho", "Resolve daisho full attack")
            .fieldset("Main-hand katana", |g| daisho_weapon(g, "katana"))
            .fieldset("Off-hand wakizashi", |g| daisho_weapon(g, "wakizashi"))
            .check("Both blades already drawn and actual hand availability resolved", "draws_and_hands")
            .for_each(0..7, |f, i| {
                f.details(format!("Attack {}", i + 1), |g| {
                    g.prefixed(
                        &format!("daisho_{i}_"),
                        &[
                            F::Text("Target actor ID (blank to omit remaining attacks)", "target"),
                            F::Check("Use off-hand wakizashi", "off"),
                            F::Num("Attack d20", "roll"),
                            F::Num("Weapon dice total", "damage"),
                            F::Num("Critical confirmation d20, if needed", "confirm"),
                            F::Num("Full multiplied weapon dice total, if confirmed", "critical"),
                            F::Num("Target massive-damage Fortitude d20, if needed", "massive"),
                        ],
                    )
                })
            }),
    );
}

fn render_kiai(ui: &mut FormCtx, d: &CharacterDraft, level: u32) {
    ui.p("Kiai Smite spends a daily use when shouting, at most once per round under Complete Warrior errata. Its next-attack benefit supports native melee, touch, ray and shuriken delivery; other physical ranged weapons remain incomplete.");
    let capacity = [17, 12, 7].iter().filter(|&&t| level >= t).count() as u32 + 1;
    let used = d
        .class_play
        .scene
        .resources
        .daily
        .get("samurai_kiai_smite")
        .copied()
        .unwrap_or(0);
    let turn = d.class_play.combat.tactics.reactive_actions.as_ref();
    let round_used = turn.is_some_and(|t| d.encounter_ledger.samurai_kiai_turn() == Some(t.turn));
    let available = turn.is_some_and(|t| t.own_turn_open)
        && !round_used
        && used < capacity
        && d.encounter_ledger.samurai_kiai_bonus().is_none();
    ui.p(format!(
        "Kiai uses spent today: {used}/{capacity}; already used in the current recorded round: {round_used}. An open actual own turn is required. Consuming the pending attack benefit does not refresh the round limit."
    ));
    if let Some(bonus) = d.encounter_ledger.samurai_kiai_bonus() {
        ui.p(format!(
            "Pending Kiai next attack: +{bonus} attack and HP damage; a miss consumes it."
        ));
    }
    ui.form(
        FormSpec::new("samurai_kiai", "Shout Kiai Smite as a free action")
            .submit_disabled(!available),
    );
}

fn render_staredown(ui: &mut FormCtx, d: &CharacterDraft, level: u32) {
    let opponents = d
        .class_play
        .scene
        .actors
        .iter()
        .filter(|(t, a)| t.as_str() != "self" && !a.allied && !a.dead)
        .enumerate();
    ui.form(
        FormSpec::new("samurai_staredown", "Resolve Staredown and spend its action")
            .number("Shared Intimidate d20", "intimidate_die", "")
            .when(level >= 10, |f| f.check("Mass Staredown: include all opponents within 30 feet", "mass"))
            .when(level >= 14, |f| f.check("Use Improved Staredown as a move action", "use_move"))
            .paragraph("Ordinary use requires one threatened opponent who can see the Samurai. Record HD, Wisdom and actual size through scene controls. Enter fear-specific modifiers only, excluding ordinary Will base bonuses. Different recorded fear sources use native cumulative escalation; identical sources do not add stages.")
            .for_each(opponents, |f, (i, (target, _))| {
                f.fieldset(target, |g| {
                    g.prefixed(
                        &format!("samurai_{i}_"),
                        &[
                            F::Hidden("target", target),
                            F::Check("Include opponent", "include"),
                            F::Check("Can currently see the Samurai", "sees"),
                            F::Check("Actually threatened in melee", "threatened"),
                            F::NumVal("Opposed level-check d20", "die", "10"),
                            F::NumVal("Fear-specific save modifiers", "fear", "0"),
                            F::Text("Source for visibility, threat and fear modifiers", "source"),
                        ],
                    )
                })
            }),
    );
}

fn render_frightful_presence(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.p("Frightful Presence: record an actual completed blade draw, then resolve its frozen recipients consecutively. This control does not draw equipment or grant an action.");
    ui.form_defs(
        "samurai_blade_draw",
        "Record completed blade draw",
        &[
            F::Text("Unique completed draw event", "event"),
            F::Text("Native equipment ID of drawn blade", "equipment"),
            F::Text(
                "Source for blade identity, hands and completed draw action",
                "source",
            ),
            F::Check(
                "Actual blade draw and its action cost already resolved",
                "draw_completed",
            ),
        ],
    );
    let rev = ui.rev;
    for (event, draw) in d
        .class_play
        .combat
        .samurai_blade_draws
        .iter()
        .filter(|(_, draw)| {
            draw.seconds == d.class_play.scene.encounter.seconds
                && draw.next_resolution_revision == Some(rev)
        })
    {
        for (target, hd) in &draw.recipients {
            if d.class_play
                .scene
                .frightful_presence_events
                .get(event)
                .is_some_and(|e| e.recipients.contains(target))
            {
                continue;
            }
            ui.form(
                FormSpec::new("samurai_presence", "Resolve this recipient")
                    .hiddens(&[("event", event), ("target", target)])
                    .note(format!("{target}: frozen {hd} HD, DC {}.", draw.dc))
                    .number("Will d20 (blank if immune)", "save_die", "")
                    .for_each(0..4, |f, i| {
                        f.number(
                            format!("Duration d6 {}", i + 1),
                            format!("duration_{i}"),
                            "1",
                        )
                    }),
            );
        }
    }
}

fn execute_samurai_daisho(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    let weapon = |prefix: &str| -> FormResult<pcgen_core::combat::WeaponSetup> {
        let alignments = [
            ("good", pcgen_core::combat::WeaponTrait::Good),
            ("evil", pcgen_core::combat::WeaponTrait::Evil),
            ("lawful", pcgen_core::combat::WeaponTrait::Lawful),
            ("chaotic", pcgen_core::combat::WeaponTrait::Chaotic),
        ]
        .into_iter()
        .filter(|(name, _)| f.contains_key(&format!("{prefix}_{name}")))
        .map(|(_, kind)| kind)
        .collect();
        Ok(pcgen_core::combat::WeaponSetup {
            equipment: value(f, &format!("{prefix}_equipment"))?.into(),
            enhancement: number(f, &format!("{prefix}_enhancement"))?,
            material: serde_json::from_value(serde_json::Value::String(
                value(f, &format!("{prefix}_material"))?.into(),
            ))
            .map_err(|_| FormError::invalid_field("Invalid daisho material"))?,
            masterwork: f.contains_key(&format!("{prefix}_masterwork")),
            two_handed: false,
            alignments,
        })
    };
    let mut strikes = vec![];
    let mut gap = false;
    for index in 0..7 {
        let key = |suffix: &str| format!("daisho_{index}_{suffix}");
        let target = f
            .get(&key("target"))
            .map(|value| value.trim())
            .unwrap_or("");
        if target.is_empty() {
            gap = true;
            continue;
        }
        if gap {
            return Err(FormError::invalid_field(
                "Only trailing daisho attacks may be omitted",
            ));
        }
        let optional = |suffix: &str| -> FormResult<Option<u32>> {
            f.get(&key(suffix))
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    value
                        .parse()
                        .map_err(|_| FormError::invalid_field(format!("Invalid {suffix} d20")))
                })
                .transpose()
        };
        let critical = f
            .get(&key("critical"))
            .filter(|value| !value.trim().is_empty())
            .map(|value| {
                value
                    .parse()
                    .map_err(|_| FormError::invalid_field("Invalid critical dice total"))
            })
            .transpose()?;
        let defense = pcgen_core::class_play::DefenseRequest {
            massive_roll: optional("massive")?,
            ..pcgen_core::class_play::DefenseRequest::default()
        };
        strikes.push(pcgen_core::samurai::DaishoStrike {
            off_hand: f.contains_key(&key("off")),
            strike: pcgen_core::tactics::MeleeStrike {
                target: target.into(),
                roll: number(f, &key("roll"))?,
                weapon_dice_roll: value(f, &key("damage"))?
                    .parse()
                    .map_err(|_| FormError::invalid_field("Invalid daisho damage dice"))?,
                confirmation_roll: optional("confirm")?,
                critical_dice_roll: critical,
                spell: defense,
            },
        });
    }
    Ok(engine.samurai_daisho_full_attack(
        d,
        &weapon("katana")?,
        &weapon("wakizashi")?,
        &strikes,
        f.contains_key("draws_and_hands"),
    )?)
}

pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    match value(f, "op")? {
        "samurai_kiai" => Ok(engine.activate_samurai_kiai(d)?),
        "samurai_blade_initialize" => Ok(engine.initialize_samurai_blade(
            d,
            value(f, "equipment")?,
            f.contains_key("drawn"),
            f.contains_key("daisho_confirmed"),
            value(f, "source")?,
        )?),
        "samurai_draw" => Ok(engine.draw_samurai_blade(
            d,
            value(f, "event")?,
            value(f, "equipment")?,
            f.contains_key("free_draw"),
            f.contains_key("free_hand"),
            value(f, "source")?,
        )?),
        "samurai_sheathe" => Ok(engine.sheathe_samurai_blade(d, value(f, "equipment")?)?),
        "samurai_daisho" => execute_samurai_daisho(engine, d, f),
        "samurai_dishonor" => Ok(engine.record_samurai_dishonor(d, value(f, "source")?)?),
        "samurai_atonement" => Ok(engine.record_samurai_atonement(
            d,
            value(f, "source")?,
            f.contains_key("completed"),
            f.contains_key("lord_redemption"),
        )?),
        "samurai_prestige_permission" => Ok(engine.record_samurai_prestige_permission(
            d,
            value(f, "prestige_class")?,
            value(f, "source")?,
            f.contains_key("dm_approved"),
        )?),
        "samurai_blade_draw" => Ok(engine.record_samurai_blade_draw(
            d,
            value(f, "event")?,
            value(f, "equipment")?,
            value(f, "source")?,
            f.contains_key("draw_completed"),
        )?),
        "samurai_presence" => {
            let save_die = f
                .get("save_die")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    value
                        .parse()
                        .map_err(|_| FormError::invalid_field("Invalid Will d20"))
                })
                .transpose()?;
            let dice = [
                number(f, "duration_0")?,
                number(f, "duration_1")?,
                number(f, "duration_2")?,
                number(f, "duration_3")?,
            ];
            Ok(engine.resolve_samurai_frightful_presence(
                d,
                value(f, "event")?,
                value(f, "target")?,
                save_die,
                dice,
            )?)
        }
        "samurai_staredown" => {
            let mut opponents = vec![];
            for index in 0..d.class_play.scene.actors.len() {
                let key = |suffix: &str| format!("samurai_{index}_{suffix}");
                if !f.contains_key(&key("include")) {
                    continue;
                }
                opponents.push(pcgen_core::samurai::StaredownOpponent {
                    target: value(f, &key("target"))?.into(),
                    level_die: number(f, &key("die"))?,
                    fear_save_modifier: value(f, &key("fear"))?
                        .parse()
                        .map_err(|_| FormError::invalid_field("Invalid fear-specific modifier"))?,
                    can_see_samurai: f.contains_key(&key("sees")),
                    threatened_in_melee: f.contains_key(&key("threatened")),
                    source: value(f, &key("source"))?.into(),
                });
            }
            Ok(engine.resolve_samurai_staredown(
                d,
                number(f, "intimidate_die")?,
                f.contains_key("mass"),
                f.contains_key("use_move"),
                &opponents,
            )?)
        }
        _ => Err(FormError::invalid_field("Unknown Samurai action")),
    }
}
