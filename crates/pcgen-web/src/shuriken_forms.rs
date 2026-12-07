//! Sourced ammunition quantities; external throw records are not native attacks.
use super::form_spec::{FieldBuilder, FieldDef as F, FormCtx, FormSpec};
use super::forms::{value, FormError, FormResult};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    render_five_foot_step(&mut ui);
    render_attack_wards(&mut ui, d);
    render_shuriken_attacks(&mut ui, d);
}

fn render_five_foot_step(ui: &mut FormCtx) {
    ui.details_form(
        "Five-foot land step",
        "",
        FormSpec::new("five_foot_step", "Take five-foot step (no action)").defs(&[
            F::Text("Unique movement event", "event"),
            F::Text("Adjacent destination grid x", "x"),
            F::Text("Adjacent destination grid y", "y"),
            F::Text("Actual route and terrain source", "source"),
            F::Check("No other movement this turn", "no_other"),
            F::Check(
                "Ordinary unhampered land route, including visibility",
                "unhampered",
            ),
            F::Check("Destination actually clear", "clear"),
        ]),
    );
}

fn render_attack_wards(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details_intro(
        "Source-bound attack wards on other actors",
        "Record an already active external Entropic Shield or Aura of Unluck. This records its remaining duration and source; it does not cast or activate an ability.",
        |ui| {
            ui.form_defs(
                "attack_ward_record",
                "Record active ward",
                &[
                    F::Text("Unique effect ID", "ward"),
                    F::Text("External recipient actor", "target"),
                    F::Text("Effect: entropic_shield or aura_of_unluck", "kind"),
                    F::Text("Actual remaining seconds", "seconds"),
                    F::Text("Original effect source", "source"),
                    F::Check("Actual effect already active on this actor", "actual"),
                ],
            );
            ui.form_defs(
                "attack_ward_end",
                "End recorded ward",
                &[
                    F::Text("Effect ID", "ward"),
                    F::Text("Actual ending or suppression source", "source"),
                ],
            );
            ui.status_items(
                d.class_play
                    .combat
                    .external_attack_wards
                    .iter()
                    .map(|ward| {
                        format!(
                            "Ward {}: {:?} on {}, expires {}, ended {:?}; source {}.",
                            ward.id, ward.kind, ward.target, ward.expires, ward.ended, ward.source
                        )
                    }),
            );
        },
    );
}

fn render_shuriken_attacks(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details_intro(
        "Shuriken attacks and ammunition",
        "Record actual quantities. A native throw resolves one standard attack and its projectile. Flurry of Throws uses one full-round action with sourced penalty and Rapid Shot rulings. External recording only imports an already resolved throw.",
        |ui| {
            ui.form(
                FormSpec::new("flurry_of_throws", "Execute Flurry of Throws (full-round action)")
                    .defs(&[F::TextVal(
                        "Full attack, individual throws/ordinary melee attacks and sourced rulings (JSON)",
                        "request",
                        "{}",
                    )])
                    .footer("Declare before the first attack of the turn: ordinary iterative attacks first, then Rapid Shot, then the extra feat attacks. Use {\"kind\":\"forfeit\"} to leave a slot unused. Each extra target needs actual vulnerability facts and complete Sudden Strike dice. Actual own-turn tracking is required."),
            );
            ui.form_defs(
                "shuriken_attack",
                "Throw one shuriken (standard action)",
                &[
                    F::Text("Stock ID", "stock"),
                    F::Text("Unique attack event ID", "event"),
                    F::Text("Shuriken equipment ID", "equipment"),
                    F::Text("Target actor", "target"),
                    F::Text("Attack d20", "die"),
                    F::Text("Weapon damage dice total", "damage"),
                    F::Text("Critical confirmation d20 (if needed)", "confirmation"),
                    F::Text("Multiplied weapon dice total (if critical)", "critical_damage"),
                    F::TextVal("Enhancement bonus", "enhancement", "0"),
                    F::TextVal(
                        "Material: ordinary, silver, cold_iron, adamantine",
                        "material",
                        "ordinary",
                    ),
                    F::TextVal("Cover AC bonus", "cover", "0"),
                    F::TextVal("Visual concealment percent", "visual", "0"),
                    F::TextVal("Other concealment percent", "nonvisual", "0"),
                    F::Text("Concealment d100 (if needed)", "concealment_die"),
                    F::Text("Separate incorporeal d100 (if needed)", "incorporeal_die"),
                    F::Text("Miss loss d100 (1-50 lost)", "loss_die"),
                    F::Text(
                        "Target massive-damage Fortitude d20 (if needed)",
                        "massive_die",
                    ),
                    F::Text("Actual projectile setup and scene source", "source"),
                    F::Check("Masterwork projectile", "masterwork"),
                    F::Check("Target engaged in melee", "in_melee"),
                    F::Check("Throwing opportunity attacks resolved", "opportunities"),
                ],
            );
            ui.form_defs(
                "shuriken_stock",
                "Register actual stock",
                &[
                    F::Text("Unique stock ID", "stock"),
                    F::Text("Owned shuriken equipment ID", "equipment"),
                    F::Text("Actual projectile quantity", "quantity"),
                    F::Text("Quantity source", "source"),
                ],
            );
            ui.form_defs(
                "shuriken_external_throw",
                "Record external throw quantity",
                &[
                    F::Text("Stock ID", "stock"),
                    F::Text("Unique resolved attack event ID", "event"),
                    F::Text("Actual target actor", "target"),
                    F::Text("Miss loss d100 (blank for hit; 1-50 lost)", "loss_die"),
                    F::Text(
                        "Resolved attack and projectile disposition source",
                        "source",
                    ),
                    F::Check("Attack actually hit", "hit"),
                    F::Check(
                        "Attack, action payment and consequences already resolved externally",
                        "resolved",
                    ),
                ],
            );
            ui.form_defs(
                "shuriken_recover",
                "Retrieve surviving projectile (move action)",
                &[
                    F::Text("Stock ID", "stock"),
                    F::Text("Surviving missed throw event ID", "event"),
                    F::Text("Actual retrieval source", "source"),
                    F::Check("Surviving projectile reached and reachable", "reachable"),
                    F::Check("Retrieval opportunity attacks resolved", "opportunities"),
                ],
            );
            ui.status_items(
                d.class_play
                    .martial_stealth
                    .throws_rounds
                    .iter()
                    .map(|round| {
                        let forfeited = round
                            .forfeited_slots
                            .iter()
                            .map(|index| index + 1)
                            .collect::<Vec<_>>();
                        format!(
                            "Flurry of Throws {}: own turn {}, attack penalty -{}, forfeited attack slots {:?}, sacrificed dice {:?}, penalty reading {:?}, Rapid Shot precision {:?}, Rapid Shot distinct {:?}; source {}.",
                            round.sequence,
                            round.turn,
                            round.penalty,
                            forfeited,
                            round.sacrificed,
                            round.penalty_reading,
                            round.rapid_shot_precision,
                            round.rapid_shot_distinct,
                            round.source
                        )
                    }),
            );
            for (stock, record) in &d.class_play.martial_stealth.shuriken_stocks {
                ui.p(format!(
                    "Stock {stock}: {} available; equipment {}; source {}.",
                    record.available, record.equipment, record.source
                ));
                ui.status_items(record.uses.iter().map(|event| {
                    format!(
                        "Event {}: target {}, hit {}, destroyed/lost {}, recovered {}, second {}; source {}.",
                        event.event,
                        event.target,
                        event.hit,
                        event.destroyed_or_lost,
                        event.recovered,
                        event.seconds,
                        event.source
                    )
                }));
            }
        },
    );
}

pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    match value(f, "op")? {
        "five_foot_step" => Ok(engine.five_foot_step(
            d,
            &pcgen_core::movement::FiveFootStepRequest {
                event: value(f, "event")?.into(),
                x: value(f, "x")?
                    .parse()
                    .map_err(|_| FormError::invalid_field("Invalid grid x"))?,
                y: value(f, "y")?
                    .parse()
                    .map_err(|_| FormError::invalid_field("Invalid grid y"))?,
                no_other_movement: f.contains_key("no_other"),
                unhampered_land: f.contains_key("unhampered"),
                destination_clear: f.contains_key("clear"),
                source: value(f, "source")?.into(),
            },
        )?),
        "attack_ward_record" => Ok(engine.record_external_attack_ward(
            d,
            pcgen_engine::attack_wards::ExternalAttackWardRequest {
                id: value(f, "ward")?,
                target: value(f, "target")?,
                kind: serde_json::from_value(serde_json::Value::String(value(f, "kind")?.into()))
                    .map_err(|_| FormError::invalid_field("Invalid attack ward kind"))?,
                remaining_seconds: value(f, "seconds")?
                    .parse()
                    .map_err(|_| FormError::invalid_field("Invalid remaining duration"))?,
                source: value(f, "source")?,
                actual_effect: f.contains_key("actual"),
            },
        )?),
        "attack_ward_end" => {
            Ok(engine.end_external_attack_ward(d, value(f, "ward")?, value(f, "source")?)?)
        }
        "flurry_of_throws" => Ok(engine.flurry_of_throws(
            d,
            &serde_json::from_str::<pcgen_core::ambush::FlurryThrowsRequest>(value(f, "request")?)
                .map_err(|error| {
                    FormError::invalid_field(format!("Invalid Flurry of Throws request: {error}"))
                })?,
        )?),
        "shuriken_attack" => {
            let number = |key: &str| -> FormResult<u32> {
                value(f, key)?
                    .parse()
                    .map_err(|_| FormError::invalid_field(format!("Invalid {key}")))
            };
            let optional = |key: &str| -> FormResult<Option<u32>> {
                f.get(key)
                    .filter(|text| !text.trim().is_empty())
                    .map(|text| {
                        text.parse()
                            .map_err(|_| FormError::invalid_field(format!("Invalid {key}")))
                    })
                    .transpose()
            };
            let target = value(f, "target")?.to_string();
            Ok(engine.throw_shuriken(
                d,
                &pcgen_core::ambush::ShurikenAttack {
                    stock: value(f, "stock")?.into(),
                    event: value(f, "event")?.into(),
                    setup: pcgen_core::combat::WeaponSetup {
                        equipment: value(f, "equipment")?.into(),
                        enhancement: number("enhancement")?,
                        material: serde_json::from_value(serde_json::Value::String(
                            value(f, "material")?.into(),
                        ))
                        .map_err(|_| FormError::invalid_field("Invalid projectile material"))?,
                        masterwork: f.contains_key("masterwork"),
                        two_handed: false,
                        alignments: Vec::new(),
                    },
                    strike: pcgen_core::tactics::MeleeStrike {
                        target: target.clone(),
                        roll: number("die")?,
                        weapon_dice_roll: value(f, "damage")?
                            .parse()
                            .map_err(|_| FormError::invalid_field("Invalid weapon dice total"))?,
                        confirmation_roll: optional("confirmation")?,
                        critical_dice_roll: f
                            .get("critical_damage")
                            .filter(|text| !text.trim().is_empty())
                            .map(|text| {
                                text.parse().map_err(|_| {
                                    FormError::invalid_field("Invalid critical dice total")
                                })
                            })
                            .transpose()?,
                        spell: pcgen_core::class_play::DefenseRequest {
                            target,
                            massive_roll: optional("massive_die")?,
                            ..Default::default()
                        },
                    },
                    terms: pcgen_core::combat::RangedWeaponTerms {
                        sudden_strike_cost: 0,
                        range_increment: 10,
                        maximum_increments: 5,
                        target_in_melee: f.contains_key("in_melee"),
                        cover_bonus: number("cover")?,
                        visual_concealment: number("visual")?,
                        nonvisual_concealment: number("nonvisual")?,
                        concealment_die: optional("concealment_die")?,
                        incorporeal_die: optional("incorporeal_die")?,
                    },
                    loss_die: optional("loss_die")?,
                    opportunities_resolved: f.contains_key("opportunities"),
                    source: value(f, "source")?.into(),
                },
            )?)
        }
        "shuriken_stock" => Ok(engine.register_shuriken_stock(
            d,
            value(f, "stock")?,
            value(f, "equipment")?,
            value(f, "quantity")?
                .parse()
                .map_err(|_| FormError::invalid_field("Invalid projectile quantity"))?,
            value(f, "source")?,
        )?),
        "shuriken_external_throw" => {
            let hit = f.contains_key("hit");
            let loss_die = f
                .get("loss_die")
                .filter(|text| !text.trim().is_empty())
                .map(|text| {
                    text.parse::<u32>()
                        .map_err(|_| FormError::invalid_field("Invalid miss loss d100"))
                })
                .transpose()?;
            Ok(engine.record_external_shuriken_throw(
                d,
                value(f, "stock")?,
                pcgen_core::ambush::ShurikenUse {
                    event: value(f, "event")?.into(),
                    target: value(f, "target")?.into(),
                    hit,
                    loss_die,
                    destroyed_or_lost: hit || loss_die.is_some_and(|die| die <= 50),
                    recovered: false,
                    seconds: d.class_play.scene.encounter.seconds,
                    source: value(f, "source")?.into(),
                },
                f.contains_key("resolved"),
            )?)
        }
        "shuriken_recover" => Ok(engine.recover_shuriken_miss(
            d,
            value(f, "stock")?,
            value(f, "event")?,
            f.contains_key("reachable"),
            f.contains_key("opportunities"),
            value(f, "source")?,
        )?),
        _ => Err(FormError::invalid_field(
            "Unknown shuriken ammunition operation",
        )),
    }
}
