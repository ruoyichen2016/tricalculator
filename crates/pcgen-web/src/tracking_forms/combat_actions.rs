//! General encounter combat, maneuver, status, and turn-action forms.
use crate::form_spec::{FieldBuilder, FieldDef as F, FormCtx, FormSpec, StatusList};
use pcgen_engine::CharacterDraft;

const FATE_INITIATIVE_CLASSES: &[(&str, &str)] = &[
    ("", "Do not spend focus"),
    ("Ardent", "Ardent"),
    ("Divine Mind", "Divine Mind"),
];
const FREEDOM_CLASSES: &[(&str, &str)] = &[
    ("", "Use the sole acquired source"),
    ("Ardent", "Ardent"),
    ("Divine Mind", "Divine Mind"),
];
const DAMAGE_MODES: &[(&str, &str)] = &[("lethal", "Lethal"), ("nonlethal", "Nonlethal")];

pub(super) fn render_initiative(out: &mut String, id: &str, d: &CharacterDraft) {
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.details_intro(
        "Actual initiative check",
        "Use the current derived initiative modifier, including qualified Scout Battle Fortitude. Record each actual event once; encounter order and ties are resolved separately.",
        |ui| {
            ui.form_defs(
                "native_initiative",
                "Record initiative",
                &[
                    F::Text("Initiative event ID", "initiative_event"),
                    F::Num("Actual initiative d20", "initiative_die"),
                    F::Text("Actual roll and timing source", "initiative_source"),
                    F::Sel(
                        "Optional Fate mantle granted ability",
                        "initiative_fate_class",
                        FATE_INITIATIVE_CLASSES,
                    ),
                    F::Check(
                        "Fate mantle use was chosen before this initiative roll",
                        "initiative_fate_prior",
                    ),
                ],
            );
            ui.status_items(
                d.class_play
                    .scene
                    .native_initiative_checks
                    .iter()
                    .map(|(event, check)| {
                        format!(
                            "{event}: d20 {} {:+} = {}; second {}; {}",
                            check.die, check.modifier, check.total, check.seconds, check.source
                        )
                    }),
            );
        },
    );
}

pub(super) fn render_grapple_and_feint(out: &mut String, id: &str, d: &CharacterDraft) {
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    render_grapple_escape(&mut ui, d);
    render_feint_ac(&mut ui);
}

fn render_grapple_escape(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details("Escape Artist: escape an entire grapple", |ui| {
        ui.form(
            FormSpec::new("grapple_escape_skill", "Spend standard action to escape grapple")
                .defs(&[
                    F::Text("Unique actual attempt ID", "event"),
                    F::Num("Escape Artist d20", "die"),
                    F::NumVal("Adjacent destination grid x", "x", "0"),
                    F::NumVal("Adjacent destination grid y", "y", "0"),
                    F::Text(
                        "Actual grapplers, complete opposing modifiers, terrain and reactions",
                        "source",
                    ),
                    F::Note(
                        "Self's skill modifier is derived from the character. Include every current grappler exactly once. A nonholding opponent needs no roll. First break any pin on self and release any opponent self is pinning.",
                    ),
                ])
                .for_each(0..16, |f, index| {
                    f.details(format!("Grappler {}", index + 1), |g| {
                        g.prefixed(
                            &format!("opponent_{index}_"),
                            &[
                                F::Text("Registered opponent actor ID", "actor"),
                                F::Check("This opponent tries to hold self", "holding"),
                                F::Num("Actual holding grapple d20", "die"),
                                F::Num("Complete holding grapple modifier", "modifier"),
                                F::Text(
                                    "Actual tie-break d20 pairs, self/opponent (for example 8/8 12/7); leave blank unless exactly tied",
                                    "rerolls",
                                ),
                            ],
                        )
                    })
                })
                .defs(&[
                    F::Check(
                        "The adjacent destination is clear and terrain/reactions are resolved",
                        "destination_clear",
                    ),
                    F::Check(
                        "The complete current grappler roster and all holding decisions are actual sourced facts",
                        "actual_context",
                    ),
                    F::Check(
                        "Spend Freedom mantle focus to add its source class manifester level to this escape check",
                        "spend_freedom_focus",
                    ),
                    F::Sel(
                        "Freedom source (focus expenditure only)",
                        "freedom_class",
                        FREEDOM_CLASSES,
                    ),
                ]),
        );
        let mut escapes = StatusList::new();
        for (event, result) in &d.class_play.combat.grapple_escapes {
            if result.request.spend_freedom_focus {
                escapes.push_item(format!(
                    "Freedom mantle focus spent: +{} to this check.",
                    result.freedom_mantle
                ));
            }
            if let Some(source) = &result.freedom_source {
                escapes.push_item(format!(
                    "Freedom source: {}, baseline ML {}. {}",
                    source.class_id, source.manifester_level, source.acquisition_source
                ));
            }
            escapes.push_item(format!(
                "{event}: Escape Artist {} (modifier {}), escaped {}, released {} condition records at second {}. {}",
                result.total,
                result.modifier,
                result.passed,
                result.released.len(),
                result.seconds,
                result.request.source
            ));
            for (actor, total) in &result.opposed {
                escapes.push_item(format!(
                    "Holding opponent {actor}: final Escape Artist {} vs grapple total {total}.",
                    result
                        .own_totals
                        .get(actor)
                        .copied()
                        .unwrap_or(result.total),
                ));
            }
            for entry in &result.request.opponents {
                if !entry.rerolls.is_empty() {
                    escapes.push_item(format!(
                        "{}: actual tie-break dice {:?} (self/opponent).",
                        entry.actor, entry.rerolls
                    ));
                }
            }
        }
        escapes.render_paragraphs(ui.out);
    });
}

fn render_feint_ac(ui: &mut FormCtx) {
    ui.details_form(
        "Feint target AC provenance",
        "",
        FormSpec::new("feint_ac_provenance", "Record feint AC components").defs(&[
            F::Text("Registered feint target actor ID", "target"),
            F::NumVal(
                "Dodge AC already included in both normal/touch totals",
                "included_dodge",
                "0",
            ),
            F::Text("Actual complete AC component source", "source"),
            F::Check(
                "Registered normal/touch totals contain this dodge contribution; separately derived temporary dodge effects are excluded",
                "actual_complete_ac",
            ),
        ]),
    );
}

pub(super) fn render_incorporeal_melee(out: &mut String, id: &str, d: &CharacterDraft) {
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.details_intro(
        "Melee against an incorporeal target",
        "Queue a separate percentile for an ordinary magical melee weapon. Incorporeal damage-ignore is separate from concealment and Blind-Fight. Ghost Strike, active Ghost Warrior ghost touch and Weaken Spirits remove the relevant defense without requiring an unnecessary roll.",
        |ui| {
            ui.form_defs(
                "incorporeal_melee_queue",
                "Queue for next melee attack",
                &[
                    F::Text("Registered incorporeal target", "target"),
                    F::Num("Damage-ignore percentile (1–100)", "die"),
                ],
            );
            ui.action("incorporeal_melee_clear", "Clear pending percentile");
        },
    );
}

pub(super) fn render_flanking(out: &mut String, id: &str, d: &CharacterDraft) {
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.details_intro(
        "Next native melee attack: flanking",
        "One attack only, including melee touch and a miss. Declare a qualifying flank after resolving the partner's threat, opposite-side geometry and Improved Uncanny Dodge or other anti-flanking rules. This does not queue Sneak Attack damage.",
        |ui| {
            ui.form_defs(
                "native_melee_flank",
                "Queue one melee flank",
                &[
                    F::Text("Flanked target actor ID", "target"),
                    F::Check(
                        "Current flank qualifies after all geometry, threat and defensive restrictions",
                        "qualifying_flank",
                    ),
                    F::NumVal(
                        "Flanking bonus already included in attack totals (0, 2 or 4)",
                        "included_flank_bonus",
                        "0",
                    ),
                ],
            );
            ui.form(
                FormSpec::new("phantom_threat_flank", "Queue Phantom Threat melee flank")
                    .defs(&[
                        F::Text("Target with an active native Phantom Threat", "target"),
                        F::Check(
                            "Improved Uncanny Dodge and other anti-flanking defenses allow this flank",
                            "anti_flanking_resolved",
                        ),
                        F::NumVal(
                            "Flanking bonus already included (0, 2 or 4)",
                            "included_flank_bonus",
                            "0",
                        ),
                    ])
                    .footer(
                        "Phantom Threat replaces partner threat and opposite-side geometry. It does not remove immunity to flanking. Queue Sneak Attack separately if eligible; its other requirements still apply.",
                    ),
            );
            ui.action("native_melee_flank_clear", "Clear pending melee flank");
        },
    );
}

pub(super) fn render_melee_modes(out: &mut String, id: &str, d: &CharacterDraft) {
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.details("Melee modes, Weapon Finesse & nonlethal wounds", |ui| {
        ui.form_defs(
            "nonlethal_wounds",
            "Record current nonlethal wounds",
            &[
                F::TextVal("Nonlethal recipient actor ID", "target", "self"),
                F::NumVal("Current nonlethal damage total", "nonlethal_total", "0"),
                F::NumVal(
                    "Subset eligible for fast healing (exclude starvation etc.)",
                    "nonlethal_eligible",
                    "0",
                ),
                F::NumVal(
                    "Magically healable total (including fast-healable wounds)",
                    "nonlethal_magical",
                    "0",
                ),
                F::Text("Nonlethal damage source / scene record", "nonlethal_source"),
            ],
        );
        ui.form_defs(
            "weapon_finesse_choice",
            "Record next-attack Weapon Finesse choice",
            &[
                F::Text("Actual weapon equipment ID", "equipment"),
                F::CheckVal(
                    "Use Weapon Finesse on the next attack with this weapon (uncheck to clear)",
                    "use_finesse",
                    true,
                ),
                F::NumVal(
                    "Actual shield armor-check penalty magnitude",
                    "shield_check_penalty",
                    "0",
                ),
                F::Text("Source of weapon sizing and current shield penalty", "source"),
                F::Check(
                    "This eligible weapon is appropriately sized and the shield penalty is current",
                    "actual_context",
                ),
            ],
        );
        ui.status_items(
            d.class_play
                .combat
                .tactics
                .next_weapon_finesse
                .iter()
                .map(|(weapon, choice)| {
                    format!(
                        "Pending Weapon Finesse: {weapon}, shield penalty -{}. {}",
                        choice.shield_check_penalty, choice.source
                    )
                }),
        );
        ui.form_defs(
            "weapon_finesse_sequence",
            "Record ordered attack ability choices",
            &[
                F::Text("Actual weapon equipment ID", "equipment"),
                F::TextVal(
                    "Ordered choices for upcoming attacks (DEX, STR, DEX)",
                    "ability_sequence",
                    "DEX",
                ),
                F::NumVal(
                    "Actual shield armor-check penalty magnitude",
                    "shield_check_penalty",
                    "0",
                ),
                F::Text(
                    "Actual weapon sizing, shield and attack-sequence source",
                    "source",
                ),
                F::Check(
                    "This appropriately sized weapon and shield context apply to the intended attacks",
                    "actual_context",
                ),
            ],
        );
        ui.status_items(
            d.class_play
                .combat
                .tactics
                .weapon_finesse_sequences
                .iter()
                .map(|(weapon, sequence)| {
                    let modes = sequence
                        .iter()
                        .map(|choice| if choice.is_some() { "DEX" } else { "STR" })
                        .collect::<Vec<_>>()
                        .join(", ");
                    format!(
                        "Pending ordered choices for {weapon}: {modes}. Supported routine endings and the tracked own-turn end clear unused sequence entries. The single-attack form with its finesse box unchecked also clears them."
                    )
                }),
        );
        ui.form(
            FormSpec::new("melee_damage_mode", "Select mode for equipped melee weapon")
                .defs(&[F::Sel(
                    "Selected melee weapon damage mode",
                    "damage_mode",
                    DAMAGE_MODES,
                )])
                .footer(
                    "Changing the weapon's normal damage type gives -4 on the attack; Monk unarmed attacks choose either without that penalty. Lethal weapons converted to nonlethal do not gain nonlethal Sneak Attack.",
                ),
        );
    });
}

pub(super) fn render_confusion_and_brimstone(out: &mut String, id: &str, d: &CharacterDraft) {
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.details("Confusion, Brimstone & blind-melee resolution", |ui| {
        render_confusion(ui);
        render_brimstone_and_blind_melee(ui);
    });
}

fn render_confusion(ui: &mut FormCtx) {
    ui.form_defs(
        "confusion_cannot_act",
        "Resolve impossible confusion behavior as babbling",
        &[F::Check(
            "Current forced confusion behavior cannot be carried out",
            "required_action_impossible",
        )],
    );
    ui.form_defs(
        "confusion_turn",
        "Record own-turn confusion behavior",
        &[F::Num(
            "Own-turn confusion percentile (record once)",
            "confusion_percentile",
        )],
    );
    ui.form_defs(
        "confusion_approach",
        "Close with confusion caster",
        &[
            F::Num("Closing destination grid X", "approach_x"),
            F::Num("Closing destination grid Y", "approach_y"),
            F::Num("Actual land path length in feet", "approach_feet"),
            F::Check(
                "No melee or ranged weapon attack against the caster is currently possible",
                "weapon_attack_impossible",
            ),
            F::Check(
                "A move action is available (including replacing an unused standard action)",
                "move_available",
            ),
            F::Check(
                "The land path and destination are clear, with ordinary movement cost",
                "clear_land_path",
            ),
            F::Check(
                "Movement opportunity attacks were resolved or none apply",
                "opportunities_resolved",
            ),
        ],
    );
    ui.form_defs(
        "confusion_flee",
        "Flee confusion caster by full-speed land run",
        &[
            F::Num("Running escape destination grid X", "flee_x"),
            F::Num("Running escape destination grid Y", "flee_y"),
            F::Check(
                "A full round is available and no five-foot step was taken",
                "full_round_available",
            ),
            F::Check(
                "The entire straight land path is visible, clear and at ordinary movement cost",
                "clear_visible_land_path",
            ),
            F::Check(
                "This is the fastest currently available escape route",
                "maximum_escape_route",
            ),
            F::Check(
                "Running endurance permits this round, with any required checks/rest resolved",
                "endurance_resolved",
            ),
            F::Check(
                "Movement opportunity attacks were resolved or none apply",
                "opportunities_resolved",
            ),
        ],
    );
    ui.form_defs(
        "confusion_behavior",
        "Determine rolled confusion behavior",
        &[
            F::Text("Confused actor ID", "target"),
            F::Num("Start-of-turn confusion percentile", "confusion_percentile"),
        ],
    );
}

fn render_brimstone_and_blind_melee(ui: &mut FormCtx) {
    ui.form_defs(
        "warlock_blast_dismiss",
        "Dismiss own ongoing blast invocation",
        &[
            F::Text(
                "Ongoing essence source event ID (condition, Brimstone or Vitriolic acid)",
                "blast_casting",
            ),
            F::Check("Standard action available", "standard_available"),
            F::Check("Dismissal gesture available", "gesture_available"),
        ],
    );
    ui.form_defs(
        "brimstone_burning",
        "Resolve due Brimstone burning",
        &[
            F::Text("Burning target actor ID", "target"),
            F::Num("First burning d6", "burn_die_one"),
            F::Num("Second burning d6", "burn_die_two"),
            F::Num("Massive-damage Fortitude d20 if needed", "burn_massive"),
        ],
    );
    ui.form_defs(
        "brimstone_extinguish",
        "Extinguish actor Brimstone flames",
        &[
            F::TextVal("Acting burning target ID", "target", "self"),
            F::Check(
                "Actor has a full-round action available",
                "full_round_available",
            ),
        ],
    );
    ui.form_defs(
        "brimstone_suppression",
        "Record Brimstone suppression",
        &[
            F::Text("Brimstone burning source event ID", "burn_casting"),
            F::Check(
                "Source is suppressed by antimagic at the victim",
                "suppressed",
            ),
        ],
    );
    ui.form_defs(
        "blind_melee",
        "Queue next blind melee concealment rolls",
        &[
            F::Text("Next blind melee target ID", "target"),
            F::Num("Blindness concealment percentile (1-100)", "blind_die"),
            F::Num("Blind-Fight reroll percentile if needed", "blind_retry"),
        ],
    );
}

pub(super) fn render_reactive_actions(out: &mut String, id: &str, d: &CharacterDraft) {
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.details_intro(
        "Actual turns and recorded actions",
        "Initialize before reactions occur. Off-turn immediate use prevents swift/immediate actions until after the next own turn. Immediate actions cannot be used while flat-footed. Record actual turn boundaries; advancing seconds does not repay this debt. Supported class casting, willing theft and stolen spell/SLA activation record standard/full-round expenditure and constrain subsequent supported actions. The encounter-wide action budget remains incomplete.",
        |ui| {
            if let Some(ledger) = &d.class_play.combat.tactics.reactive_actions {
                ui.p(format!(
                    "Own turn {}; open {}; swift spent {}; blocked through own turn {:?}.",
                    ledger.turn, ledger.own_turn_open, ledger.swift_used, ledger.blocked_through_turn
                ));
                ui.p(format!(
                    "Native Dimension Door/Abundant Step post-use action lock: {}. Stored own-turn identity {:?}; beginning the next actual own turn releases a tracked lock, advancing seconds alone does not.",
                    d.class_play.martial_stealth.dimension_door_action_turn == Some(ledger.turn),
                    d.class_play.martial_stealth.dimension_door_action_turn
                ));
                let moves = d
                    .class_play
                    .combat
                    .tactics
                    .own_move_actions
                    .filter(|(turn, _)| *turn == ledger.turn)
                    .map_or(0, |(_, count)| count);
                ui.p(format!(
                    "Standard action recorded this turn: {}. Recorded move-action portions: {}. Charge recorded this turn: {}. SR-lowering standard action recorded this turn: {}.",
                    d.class_play.combat.tactics.own_standard_action_turn == Some(ledger.turn),
                    moves,
                    d.class_play.combat.tactics.native_charge_turn == Some(ledger.turn),
                    d.class_play.combat.tactics.lowered_spell_resistance_turn == Some(ledger.turn)
                ));
                ui.form_defs(
                    "reactive_begin",
                    "Begin own action turn",
                    &[
                        F::Text("New actual own-turn ID", "turn_id"),
                        F::Check(
                            "Keep previously lowered SR down across this turn boundary",
                            "keep_sr_lowered",
                        ),
                        F::Check(
                            "Spend this new turn's available standard action to keep SR down",
                            "sr_standard_available",
                        ),
                    ],
                );
                ui.action("reactive_end", "End own action turn");
            } else {
                ui.action(
                    "reactive_init",
                    "Initialize actual swift/immediate tracking outside own turn",
                );
            }
        },
    );
}
