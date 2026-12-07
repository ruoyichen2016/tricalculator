//! PHB II Knight defensive scene operations.
use super::{
    form_spec::{FieldBuilder, FieldDef as F, FormCtx, FormSpec, StatusList, SAVE_OPTIONS},
    forms::{number, value, FormError, FormResult},
};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

const CODE_VIOLATIONS: &[(&str, &str)] = &[
    (
        "claimed_flanking_bonus",
        "Claimed the flanking attack bonus",
    ),
    ("attacked_flat_footed", "Attacked a flat-footed opponent"),
    (
        "dealt_lethal_to_helpless",
        "Dealt lethal damage to a helpless opponent",
    ),
];
const KNIGHT_FEATS: &[(&str, &str)] = &[
    ("animal_affinity", "Animal Affinity"),
    ("diehard", "Diehard"),
    ("endurance", "Endurance"),
    ("great_fortitude", "Great Fortitude"),
    ("iron_will", "Iron Will"),
    ("quick_draw", "Quick Draw"),
    ("ride_by_attack", "Ride-By Attack"),
    ("spirited_charge", "Spirited Charge"),
    ("trample", "Trample"),
    ("weapon_focus_lance", "Weapon Focus (lance)"),
];
const KNIGHT_LOADS: &[(&str, &str)] = &[
    ("light", "Light"),
    ("medium", "Medium"),
    ("heavy", "Heavy"),
    (
        "overloaded",
        "Overloaded; stagger five feet as a full-round action",
    ),
];
const ARMOR_OVERRIDES: &[(&str, &str)] = &[
    ("", "Use worn equipment"),
    ("none", "No armor"),
    ("light", "Light"),
    ("medium", "Medium"),
    ("heavy", "Heavy"),
];
const PLAN_TUMBLE_SPEED: &[(&str, &str)] = &[
    ("", "Choose mode"),
    ("half", "Half speed"),
    ("full", "Full speed with -10 check"),
];
const PLAN_TUMBLE_TASK: &[(&str, &str)] = &[
    ("", "Choose task"),
    ("avoid_opportunity", "Avoid this knight's opportunity"),
    ("through_knight_space", "Pass through this knight's square"),
];
const VIGILANT_TUMBLE_SPEED: &[(&str, &str)] = &[
    ("", "Choose the actual movement mode"),
    ("half", "Half speed: ordinary check, doubled path budget"),
    ("full", "Full speed: -10 check, ordinary path budget"),
];
const VIGILANT_TUMBLE_TASK: &[(&str, &str)] = &[
    ("", "Choose the original task"),
    (
        "avoid_opportunity",
        "Avoid this knight's opportunity attack; base DC at least 15",
    ),
    (
        "through_knight_space",
        "Pass through this knight's occupied square; base DC at least 25",
    ),
];

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft, engine: &Engine) {
    let knight = d.level_in_class("Knight");
    if knight == 0 {
        return;
    }
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    if knight >= 8 {
        render_call_to_battle(&mut ui, d);
    }
    ui.p("Knight alignment rules: nonlawful ex-knights cannot use challenge-dependent abilities and receive no Knight's Code penalty. Other Knight features remain available. Returning to lawful alignment restores challenge eligibility without replenishing spent daily uses.");
    ui.details_form(
        "Knight's Code",
        "Each violation loses one available challenge use. If none is available, attack rolls and saves take a fixed -2 penalty for the rest of the day. Record actual events; this form does not grant a flanking bonus or perform an attack.",
        FormSpec::new("knight_code_violation", "Record violation and apply consequence").defs(&[
            F::Text("Unique violation event ID", "event_id"),
            F::Sel("Violation", "reason", CODE_VIOLATIONS),
        ]),
    );
    if knight < 2 {
        return;
    }
    if knight >= 16 {
        render_bond_of_loyalty(&mut ui, d);
    }
    render_bonus_feats_and_movement(&mut ui, d, engine, knight);
    if knight >= 3 {
        render_bulwark(&mut ui, d);
    }
    if knight >= 5 {
        render_vigilant(&mut ui, d);
    }
}

fn render_call_to_battle(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details_intro(
        "Call to Battle: fear ability records",
        "Register an ongoing fear ability whose original successful save negates it. Bound native fear conditions are removed on success; external consequences must be synchronized with their source tracker.",
        |ui| {
            ui.form_defs("knight_rally_record", "Register fear ability", &[
                F::Text("Unique fear effect ID", "effect_id"),
                F::Text("Recipient actor", "target"),
                F::Text("Ability and rule source", "source"),
                F::Num("Original save DC", "dc"),
                F::Num("Expiration time", "expires"),
                F::TextVal("Native condition-to-casting bindings (JSON object)", "bindings", "{}"),
                F::Sel("Original save", "save", SAVE_OPTIONS),
                F::Text("Exact encounter fear source (blank for spell bindings)", "encounter_source"),
                F::Check("Source confirms a fear effect with a negating successful save", "negating_fear"),
            ]);
            for (key, s) in d.class_play.scene.fear_save_sources.iter().filter(|(_, s)| {
                s.expires > d.class_play.scene.encounter.seconds
                    && !s.ambiguous
                    && d.class_play.scene.encounter.conditions.iter().any(|c| {
                        c.target == s.target && c.source == s.condition_source && c.remaining_seconds != Some(0)
                    })
            }) {
                ui.form(
                    FormSpec::new("knight_rally_presence", "Bind original presence data")
                        .hidden("source_key", key)
                        .note(format!("Original presence event {}: {} — Will DC {}, expires {}.", s.event, s.target, s.dc, s.expires))
                        .text("Unique Call to Battle binding ID", "effect_id", ""),
                );
            }
            for (key, fx) in &d.class_play.combat.tactics.rally_effects {
                if !fx.ended && fx.expires > d.class_play.scene.encounter.seconds {
                    ui.form_defs("knight_rally_retry", "Grant fear ability retry", &[
                        F::TextVal("Fear effect ID", "effect_id", key),
                        F::Num("Ally saving-throw d20", "roll"),
                    ]);
                }
            }
        },
    );
    ui.details_form(
        "Call to Battle: native fear spell",
        "Spend one swift action and challenge use to grant another ally a save against an ongoing fear spell. This entry supports negating saves and Fear's one-round shaken result; other partial-save results and external fear abilities require separate integration. The printed ability gives no numeric range.",
        FormSpec::new("knight_call_battle", "Grant fear save retry").defs(&[
            F::Text("Allied recipient actor ID", "target"),
            F::Text("Native fear casting ID", "effect_id"),
            F::Num("Ally saving-throw d20", "roll"),
        ]),
    );
}

fn render_bond_of_loyalty(ui: &mut FormCtx, d: &CharacterDraft) {
    if d.level_in_class("Swashbuckler") >= 11 {
        ui.form_defs(
            "knight_loyalty_lucky",
            "Queue Lucky for this loyalty retry",
            &[
                F::Text("Bond of Loyalty effect/casting ID", "effect_id"),
                F::CheckVal(
                    "Native spell (otherwise external recorded ability)",
                    "native_spell",
                    true,
                ),
                F::Num("Lucky replacement d20", "reroll"),
            ],
        );
    }
    ui.details_intro(
        "Bond of Loyalty",
        "Once per round as a free action, spend one Knight's Challenge use to retry an ongoing mind-affecting effect's original saving throw. Control by that effect does not prevent this ability. With turn tracking, use is limited to once per open own turn; untracked scenes use a six-second interval.",
        |ui| {
            ui.form_defs("knight_loyalty_native", "Retry native spell save with Bond of Loyalty", &[
                F::Text("Native casting ID affecting self", "effect_id"),
                F::Num("Additional saving-throw d20", "roll"),
            ]);
            for (effect_id, fx) in &d.class_play.combat.tactics.loyalty_effects {
                if fx.ended || fx.expires <= d.class_play.scene.encounter.seconds {
                    continue;
                }
                ui.p(format!("External effect {effect_id}: {}; {:?} DC {}; expires at {} seconds.", fx.source, fx.save, fx.dc, fx.expires));
                ui.form(
                    FormSpec::new("knight_loyalty_external", "Retry external effect save")
                        .hidden("effect_id", effect_id)
                        .number("Additional saving-throw d20", "roll", ""),
                );
            }
            ui.form(
                FormSpec::new("knight_loyalty_record", "Record external effect for a later retry")
                    .defs(&[
                        F::Text("Unique external effect ID", "effect_id"),
                        F::Text("Ability name and source", "source"),
                        F::Sel("Original saving throw", "save", SAVE_OPTIONS),
                        F::Num("Original save DC", "dc"),
                        F::Num("Effect expires at encounter seconds", "expires"),
                        F::Check("This ongoing mind-affecting ability currently affects self", "ongoing_mind_affecting"),
                    ])
                    .footer("External ability consequences remain in the external tracker. Successful retries mark this record ended; synchronize those consequences separately. Include source-specific conditional save bonuses in the scene defense facts."),
            );
        },
    );
}

fn render_bonus_feats_and_movement(
    ui: &mut FormCtx,
    d: &CharacterDraft,
    engine: &Engine,
    knight: u32,
) {
    let slots = engine.knight_bonus_feat_levels();
    if slots.iter().any(|&slot| knight >= slot) {
        ui.details_intro(
            "Knight bonus feats",
            "Class slots have a restricted list and retain normal feat prerequisites.",
            |ui| {
                for &slot in slots.iter().filter(|&&s| knight >= s) {
                    if let Some(c) = d.knight_bonus_feats.get(&slot) {
                        let suffix =
                            if c.feat == pcgen_core::tactics::KnightBonusFeat::WeaponFocusLance {
                                " (lance)"
                            } else {
                                ""
                            };
                        ui.p(format!(
                            "Knight {slot}: {}{suffix}, recorded at character level {}.",
                            c.feat.name(),
                            c.recorded_character_level
                        ));
                    } else {
                        ui.form(
                            FormSpec::new("knight_bonus_feat", "Record Knight bonus feat")
                                .hidden("slot", slot.to_string())
                                .defs(&[F::Sel(
                                    &format!("Knight level {slot} bonus feat"),
                                    "feat",
                                    KNIGHT_FEATS,
                                )]),
                        );
                    }
                }
            },
        );
    }
    let ctx = d.class_play.combat.land_movement.as_ref();
    let load = ctx.map(|c| match c.load {
        pcgen_core::movement::LoadCategory::Light => "light",
        pcgen_core::movement::LoadCategory::Medium => "medium",
        pcgen_core::movement::LoadCategory::Heavy => "heavy",
        pcgen_core::movement::LoadCategory::Overloaded => "overloaded",
    });
    let armor = match ctx.and_then(|c| c.effective_armor_override) {
        None => "",
        Some(pcgen_core::movement::ArmorWeight::None) => "none",
        Some(pcgen_core::movement::ArmorWeight::Light) => "light",
        Some(pcgen_core::movement::ArmorWeight::Medium) => "medium",
        Some(pcgen_core::movement::ArmorWeight::Heavy) => "heavy",
    };
    let reduced = ctx
        .and_then(|v| v.standard_reduced_speed)
        .map(|v| v.to_string())
        .unwrap_or_default();
    let cap = ctx
        .and_then(|v| v.other_speed_cap)
        .map(|v| v.to_string())
        .unwrap_or_default();
    ui.details_intro(
        "Land speed and Armor Mastery",
        "Record carried load separately from worn armor. Special material classifications and racial movement exceptions may be supplied explicitly.",
        |ui| {
            ui.form_defs("knight_land_movement", "Record land-speed conditions", &[
                F::SelAt("Carried load", "load", KNIGHT_LOADS, load),
                F::SelAt("Effective armor category override", "armor_override", ARMOR_OVERRIDES, Some(armor)),
                F::NumVal("Standard reduced speed for unlisted base speeds (optional)", "reduced_speed", &reduced),
                F::NumVal("Other effect's maximum land speed (optional)", "other_speed_cap", &cap),
                F::CheckVal("Another rule ignores armor speed reduction", "ignore_armor", ctx.is_some_and(|v| v.ignores_armor_slowing)),
                F::CheckVal("Another rule ignores medium/heavy load speed reduction", "ignore_load", ctx.is_some_and(|v| v.ignores_load_slowing)),
            ]);
            if ctx.is_some() {
                ui.action("knight_land_movement_clear", "Clear land-speed conditions");
            }
        },
    );
    ui.details("Shield Block", |ui| {
        ui.form_defs(
            "knight_shield_block",
            "Designate Shield Block opponent",
            &[
                F::TextVal(
                    "Designated opponent ID",
                    "opponent",
                    d.class_play
                        .combat
                        .tactics
                        .shield_block_target
                        .as_deref()
                        .unwrap_or(""),
                ),
                F::Check(
                    "Designation occurs during the knight's own action",
                    "own_action",
                ),
            ],
        );
        ui.form_defs(
            "knight_ac",
            "Determine knight AC against attacker",
            &[
                F::Text("Attacker ID", "opponent"),
                F::Check("Ordinary touch attack", "touch"),
            ],
        );
    });
}

fn render_bulwark(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details("Bulwark of Defense", |ui| {
        ui.form_defs("knight_foe_turn", "Record opponent turn start", &[
            F::Text("Opponent ID", "opponent"),
            F::Text("Unique opponent turn ID", "turn_id"),
            F::Check("Opponent starts this turn in the knight's threatened area", "started_threatened"),
        ]);
        ui.form_defs("knight_foe_turn_end", "End this opponent's actual turn", &[
            F::Text("Opponent ID", "opponent"),
            F::Text("Current actual opponent turn ID", "turn_id"),
        ]);
        ui.p("End an existing turn before recording its next one. Earlier turn IDs cannot be reused to replace start-of-turn threat evidence.");
        ui.form_defs("knight_terrain", "Determine movement cost", &[
            F::Text("Opponent ID", "opponent"),
            F::Text("Current opponent turn ID", "turn_id"),
            F::NumVal("Ordinary movement cost for the square in feet", "base_feet", "5"),
            F::Check("This square is currently threatened by the knight", "threatened"),
            F::Check("Square is already difficult terrain", "difficult"),
        ]);
        ui.form_defs("hinder_land_profile", "Record actual actor land-speed profile", &[
            F::Text("Moving actor ID", "target"),
            F::NumVal("Actual unhindered base land speed", "base_land_speed", "30"),
            F::Text("Actual actor land-speed evidence", "source"),
        ]);
        ui.form(
            FormSpec::new("knight_land_path", "Execute actual Knight-opponent land route")
                .defs(&[
                    F::Text("Moving opponent ID", "opponent"),
                    F::Text("Current actual opponent turn ID", "turn_id"),
                    F::Text("Unique actual move-action event ID", "event"),
                    F::TextVal("Intended adjacent grid steps with actual threatened/difficult facts (JSON array)", "steps", "[]"),
                    F::Text("Actual route, ordinary land conditions, action and reaction evidence", "source"),
                    F::Check("The moving actor actually has this move action available", "move_available"),
                    F::Check("Ordinary land conditions except explicitly checked passage through this knight; no independent armor/load, restricted-speed or exceptional movement regime", "ordinary_land"),
                    F::Check("All actual opportunity reactions are resolved or absent", "opportunities_resolved"),
                ])
                .footer("Each step supplies x, y, threatened and difficult. Costs use actual terrain and the current land-speed profile, including Hinder. This is a move action, not a free five-foot step, run or charge. Use the exact recorded Tumble event ID to apply its half/full-speed budget. Only an explicitly recorded occupied-space Tumble task permits passing through this knight. Failure stops before entry; movement cannot end in that square. Other occupied actors remain separate work. Mixed segments require the original pre-roll plan and explicit tumble true/false on every step."),
        );
    });
    let mut moves = StatusList::new();
    for (event, r) in &d.class_play.combat.knight_land_moves {
        moves.push_item(format!(
            "Captured Tumble speed {:?}; pre-Tumble terrain cost {:?}.",
            r.tumble_speed, r.terrain_cost
        ));
        moves.push_item(format!("Entered steps {:?}; stopped before occupied square {:?}. Unentered planned steps are not executed.", r.executed_steps, r.stopped_before_occupied));
        moves.push_item(format!(
            "Route {event}: {} / turn {}, {:?} to {:?}; base cost {}, actual cost {}, diagonal steps {} after {} previous. {}",
            r.opponent, r.turn_id, r.from, r.to, r.base_cost, r.movement_cost, r.diagonal_steps, r.diagonal_before, r.source
        ));
    }
    moves.render_paragraphs(ui.out);
}

fn render_vigilant(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details("Vigilant Defender", |ui| {
        ui.form(
            FormSpec::new("knight_path_plan", "Record original pre-roll mixed path")
                .defs(&[
                    F::Text("Unique movement/check event ID", "event"),
                    F::Text("Moving opponent ID", "opponent"),
                    F::Text("Current opponent turn ID", "turn_id"),
                    F::TextVal("Original intended adjacent steps; every step includes tumble true or false (JSON array)", "steps", "[]"),
                    F::ReqSel("Pre-roll Tumble speed", "tumble_speed", PLAN_TUMBLE_SPEED),
                    F::ReqSel("Pre-roll Tumble task", "tumble_task", PLAN_TUMBLE_TASK),
                    F::Check("The route's current starting square is threatened by this knight", "start_threatened"),
                    F::Text("Original segment, current-threat, task and mode evidence", "source"),
                    F::Check("All original segment choices are fixed before the actual Tumble roll", "before_roll"),
                ])
                .footer("Optional for whole-route Tumble; required for mixed walking/Tumble. Planning spends no action or die. Walking out of this knight's threat needs a separately ordered unprotected opportunity and is outside this mixed-route entry."),
        );
        for (event, p) in &d.class_play.combat.knight_path_plans {
            ui.p(format!(
                "Original plan {event}: {} / {}, speed {:?}, task {:?}, planned cost {}/{}. {}",
                p.opponent, p.turn_id, p.speed, p.task, p.movement_cost_at_declaration, p.speed_at_declaration, p.source
            ));
            ui.pre(&serde_json::to_string(&p.steps).unwrap_or_default());
        }
        ui.form_defs("knight_vigilant", "Resolve Tumble against Vigilant Defender", &[
            F::Text("Unique actual movement opportunity event ID (use this same ID for any resulting AoO)", "event"),
            F::Text("Actual moving opponent ID", "opponent"),
            F::Text("Current opponent turn ID", "turn_id"),
            F::NumVal("Tumble DC before Vigilant Defender", "base_dc", "15"),
            F::Num("Opponent Tumble d20", "roll"),
            F::Num("Complete opponent Tumble modifier before accelerated-tumbling penalty", "bonus"),
            F::ReqSel("Actual pre-roll Tumble speed", "tumble_speed", VIGILANT_TUMBLE_SPEED),
            F::ReqSel("Actual pre-roll Tumble task", "tumble_task", VIGILANT_TUMBLE_TASK),
            F::Num("Actual Tumble ranks (at least one)", "ranks"),
            F::Text("Actual movement, training, complete modifier and base-DC source", "source"),
            F::Check("This actual trained Tumble avoids this knight's AoO; threat, armor/load, speed and movement-action circumstances are resolved", "actual_context"),
        ]);
    });
    ui.status_items(d.class_play.combat.knight_tumble_checks.iter().map(|(ev, c)| {
        format!(
            "Tumble {ev}: opponent {}, turn {}, {} + {} - {} = {} vs base {} + Knight {} = {}; passed {}, speed {:?}, task {:?}. {}",
            c.opponent, c.turn_id, c.die, c.modifier, c.speed_penalty, c.total, c.base_dc, c.knight_level, c.dc, c.passed, c.speed, c.task, c.source
        )
    }));
}

fn execute_rally_and_loyalty(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
    op: &str,
) -> FormResult<PlayResult> {
    match op {
        "knight_loyalty_lucky" => Ok(e.queue_loyalty_lucky(
            d,
            value(f, "effect_id")?,
            f.contains_key("native_spell"),
            number(f, "reroll")?,
        )?),
        "knight_rally_retry" => {
            Ok(e.call_to_battle_ability(d, value(f, "effect_id")?, number(f, "roll")?)?)
        }
        "knight_rally_presence" => {
            Ok(e.record_rally_from_presence(d, value(f, "effect_id")?, value(f, "source_key")?)?)
        }
        "knight_rally_record" => {
            let save = match value(f, "save")? {
                "will" => pcgen_core::magic::SaveKind::Will,
                "fortitude" => pcgen_core::magic::SaveKind::Fortitude,
                "reflex" => pcgen_core::magic::SaveKind::Reflex,
                _ => return Err(FormError::invalid_field("Invalid original save")),
            };
            Ok(e.record_rally_fear(
                d,
                value(f, "effect_id")?,
                pcgen_core::tactics::RallyFearEffect {
                    target: value(f, "target")?.into(),
                    source: value(f, "source")?.into(),
                    save,
                    dc: value(f, "dc")?
                        .parse()
                        .map_err(|_| FormError::invalid_field("Invalid DC"))?,
                    expires: value(f, "expires")?
                        .parse()
                        .map_err(|_| FormError::invalid_field("Invalid expiration"))?,
                    ended: false,
                    conditions: serde_json::from_str(value(f, "bindings")?).map_err(|_| {
                        FormError::invalid_field("Invalid native condition bindings")
                    })?,
                    encounter_sources: f
                        .get("encounter_source")
                        .map(|source| source.trim())
                        .filter(|source| !source.is_empty())
                        .map(|source| vec![source.to_owned()])
                        .unwrap_or_default(),
                },
                f.contains_key("negating_fear"),
            )?)
        }
        "knight_call_battle" => Ok(e.call_to_battle_spell(
            d,
            value(f, "target")?,
            value(f, "effect_id")?,
            number(f, "roll")?,
        )?),
        "knight_loyalty_native" | "knight_loyalty_external" => Ok(e.bond_of_loyalty(
            d,
            value(f, "effect_id")?,
            op == "knight_loyalty_native",
            number(f, "roll")?,
        )?),
        "knight_loyalty_record" => {
            let save = match value(f, "save")? {
                "fortitude" => pcgen_core::magic::SaveKind::Fortitude,
                "reflex" => pcgen_core::magic::SaveKind::Reflex,
                "will" => pcgen_core::magic::SaveKind::Will,
                _ => return Err(FormError::invalid_field("Choose the original saving throw")),
            };
            Ok(e.record_loyalty_effect(
                d,
                value(f, "effect_id")?,
                pcgen_core::tactics::LoyaltyEffect {
                    source: value(f, "source")?.into(),
                    save,
                    dc: value(f, "dc")?
                        .parse()
                        .map_err(|_| FormError::invalid_field("Invalid save DC"))?,
                    expires: value(f, "expires")?
                        .parse()
                        .map_err(|_| FormError::invalid_field("Invalid expiration"))?,
                    ended: false,
                },
                f.contains_key("ongoing_mind_affecting"),
            )?)
        }
        _ => Err(FormError::invalid_field("Unknown Knight defense operation")),
    }
}

fn execute_knight_movement_and_tumble(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
    op: &str,
) -> FormResult<PlayResult> {
    let query = |success: bool, facts: Vec<String>| {
        Ok(PlayResult {
            state: d.class_play.clone(),
            ledger: None,
            success,
            facts,
        })
    };
    match op {
        "knight_land_movement_clear" => Ok(e.clear_land_movement(d)?),
        "knight_land_movement" => {
            let optional = |key: &str| -> FormResult<Option<u32>> {
                f.get(key)
                    .filter(|value| !value.trim().is_empty())
                    .map(|value| {
                        value
                            .parse()
                            .map_err(|_| FormError::invalid_field("Invalid speed"))
                    })
                    .transpose()
            };
            Ok(e.record_land_movement(
                d,
                pcgen_core::movement::LandMovementContext {
                    load: serde_json::from_value(serde_json::Value::String(
                        value(f, "load")?.into(),
                    ))
                    .map_err(|_| FormError::invalid_field("Invalid load category"))?,
                    standard_reduced_speed: optional("reduced_speed")?,
                    other_speed_cap: optional("other_speed_cap")?,
                    effective_armor_override: f
                        .get("armor_override")
                        .filter(|value| !value.is_empty())
                        .map(|value| {
                            serde_json::from_value(serde_json::Value::String(value.clone()))
                                .map_err(|_| FormError::invalid_field("Invalid armor category"))
                        })
                        .transpose()?,
                    ignores_armor_slowing: f.contains_key("ignore_armor"),
                    ignores_load_slowing: f.contains_key("ignore_load"),
                },
            )?)
        }
        "knight_shield_block" => {
            Ok(e.designate_shield_block(d, value(f, "opponent")?, f.contains_key("own_action"))?)
        }
        "knight_foe_turn" => Ok(e.begin_knight_foe_turn(
            d,
            value(f, "opponent")?,
            value(f, "turn_id")?,
            f.contains_key("started_threatened"),
        )?),
        "knight_ac" => {
            let opponent = value(f, "opponent")?;
            let ac = e.knight_ac_against(d, opponent, f.contains_key("touch"))?;
            query(
                true,
                vec![format!(
                    "Knight AC against {opponent}: {ac}. This query uses normal, not flat-footed, defenses."
                )],
            )
        }
        "knight_terrain" => {
            let cost = e.knight_terrain_cost(
                d,
                value(f, "opponent")?,
                value(f, "turn_id")?,
                number(f, "base_feet")?,
                f.contains_key("threatened"),
                f.contains_key("difficult"),
            )?;
            query(
                true,
                vec![format!(
                    "Movement cost {} feet; difficult terrain {}; permits five-foot step {}; permits charge/run {}. This query does not move the actor.",
                    cost.movement_feet,
                    cost.difficult_terrain,
                    cost.permits_five_foot_step,
                    cost.permits_charge_or_run
                )],
            )
        }
        "knight_foe_turn_end" => {
            Ok(e.end_knight_foe_turn(d, value(f, "opponent")?, value(f, "turn_id")?)?)
        }
        "knight_path_plan" => {
            let steps: Vec<pcgen_core::knight_tumble::KnightPathStep> =
                serde_json::from_str(value(f, "steps")?).map_err(|error| {
                    FormError::invalid_field(format!("Invalid original path plan: {error}"))
                })?;
            Ok(e.plan_knight_mixed_path(
                d,
                pcgen_engine::knight_defense::KnightMixedPathPlanRequest {
                    event: value(f, "event")?,
                    opponent: value(f, "opponent")?,
                    turn_id: value(f, "turn_id")?,
                    steps: &steps,
                    speed: parse_tumble_speed(f)?,
                    task: parse_tumble_task(f)?,
                    start_threatened: f.contains_key("start_threatened"),
                    source: value(f, "source")?,
                    before_roll: f.contains_key("before_roll"),
                },
            )?)
        }
        "knight_land_path" => {
            let steps: Vec<pcgen_core::knight_tumble::KnightPathStep> =
                serde_json::from_str(value(f, "steps")?).map_err(|error| {
                    FormError::invalid_field(format!("Invalid actual land route: {error}"))
                })?;
            Ok(e.move_knight_foe_path(
                d,
                pcgen_engine::knight_defense::KnightFoePathRequest {
                    opponent: value(f, "opponent")?,
                    turn_id: value(f, "turn_id")?,
                    event: value(f, "event")?,
                    steps: &steps,
                    source: value(f, "source")?,
                    move_available: f.contains_key("move_available"),
                    ordinary_land: f.contains_key("ordinary_land"),
                    opportunities_resolved: f.contains_key("opportunities_resolved"),
                },
            )?)
        }
        "knight_vigilant" => execute_knight_vigilant(e, d, f),
        _ => Err(FormError::invalid_field("Unknown Knight defense operation")),
    }
}

fn execute_knight_vigilant(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    let roll: u32 = number(f, "roll")?;
    let bonus: i32 = value(f, "bonus")?
        .parse()
        .map_err(|_| FormError::invalid_field("Invalid Tumble modifier"))?;
    if !(1..=20).contains(&roll) || !(-1000..=1000).contains(&bonus) {
        return Err(FormError::invalid_field(
            "Supply a d20 and a bounded Tumble modifier",
        ));
    }
    let speed = match value(f, "tumble_speed")? {
        "half" => pcgen_core::knight_tumble::KnightTumbleSpeed::Half,
        "full" => pcgen_core::knight_tumble::KnightTumbleSpeed::Full,
        _ => {
            return Err(FormError::invalid_field(
                "Choose the actual pre-roll Tumble speed",
            ))
        }
    };
    let task = match value(f, "tumble_task")? {
        "avoid_opportunity" => pcgen_core::knight_tumble::KnightTumbleTask::AvoidOpportunity,
        "through_knight_space" => pcgen_core::knight_tumble::KnightTumbleTask::ThroughKnightSpace,
        _ => {
            return Err(FormError::invalid_field(
                "Choose the original pre-roll Tumble task",
            ))
        }
    };
    Ok(e.resolve_knight_tumble_for_task(
        d,
        pcgen_engine::knight_defense::KnightTumbleRequest {
            event: value(f, "event")?,
            opponent: value(f, "opponent")?,
            turn_id: value(f, "turn_id")?,
            base_dc: number(f, "base_dc")?,
            die: roll,
            modifier: bonus,
            ranks: value(f, "ranks")?
                .parse()
                .map_err(|_| FormError::invalid_field("Invalid actual Tumble ranks"))?,
            source: value(f, "source")?,
            actual_context: f.contains_key("actual_context"),
        },
        speed,
        task,
    )?)
}

pub(super) fn execute(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    let op = value(f, "op")?;
    match op {
        "knight_code_violation" => Ok(e.record_knight_code_violation(
            d,
            value(f, "event_id")?,
            serde_json::from_value(serde_json::Value::String(value(f, "reason")?.into()))
                .map_err(|_| FormError::invalid_field("Invalid code violation"))?,
        )?),
        "knight_loyalty_lucky"
        | "knight_rally_retry"
        | "knight_rally_presence"
        | "knight_rally_record"
        | "knight_call_battle"
        | "knight_loyalty_native"
        | "knight_loyalty_external"
        | "knight_loyalty_record" => execute_rally_and_loyalty(e, d, f, op),
        _ => execute_knight_movement_and_tumble(e, d, f, op),
    }
}

fn parse_tumble_speed(
    f: &BTreeMap<String, String>,
) -> FormResult<pcgen_core::knight_tumble::KnightTumbleSpeed> {
    match value(f, "tumble_speed")? {
        "half" => Ok(pcgen_core::knight_tumble::KnightTumbleSpeed::Half),
        "full" => Ok(pcgen_core::knight_tumble::KnightTumbleSpeed::Full),
        _ => Err(FormError::invalid_field("Choose the original Tumble speed")),
    }
}
fn parse_tumble_task(
    f: &BTreeMap<String, String>,
) -> FormResult<pcgen_core::knight_tumble::KnightTumbleTask> {
    match value(f, "tumble_task")? {
        "avoid_opportunity" => Ok(pcgen_core::knight_tumble::KnightTumbleTask::AvoidOpportunity),
        "through_knight_space" => {
            Ok(pcgen_core::knight_tumble::KnightTumbleTask::ThroughKnightSpace)
        }
        _ => Err(FormError::invalid_field("Choose the original Tumble task")),
    }
}
