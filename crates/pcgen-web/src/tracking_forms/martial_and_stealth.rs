//! Monk, Knight, Swashbuckler, Rogue, Ninja, and Scout encounter forms.
use super::ops::parse_impairments;
use crate::form_spec::{DetailsSpec, FieldBuilder, FieldDef as F, FormCtx, FormSpec, StatusList};
use crate::forms::number;
use pcgen_core::tactics::{ClassFeatChoice, NinjaGhostMode};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

const TYPE_PRIORITIES: &[(&str, &str)] = &[
    ("", "Choose the recorded ruling"),
    ("perfect_self", "Perfect Self: outsider for magical effects"),
    (
        "spirit_who_walks",
        "Spirit Who Walks: fey for magical effects",
    ),
];
const LUCKY_PHASES: &[(&str, &str)] = &[
    ("attack", "Attack roll"),
    ("confirmation", "Critical confirmation"),
];
const LUCKY_SAVE_KINDS: &[(&str, &str)] = &[
    ("fortitude", "Fortitude"),
    ("reflex", "Reflex"),
    ("will", "Will"),
];
const LUCKY_CHECK_KINDS: &[(&str, &str)] = &[
    ("skill", "Skill check"),
    ("ability", "Ordinary ability check"),
];
const POISON_KINDS: &[(&str, &str)] = &[("injury", "Injury"), ("contact", "Contact")];
const NINJA_GHOST_MODES: &[(&str, &str)] = &[
    (
        "invisible_step",
        "Ghost Step: invisible (Ninja 2, one ki, swift, one round)",
    ),
    (
        "ethereal_step",
        "Ghost Step: ethereal (Ninja 10, one ki, swift, one round)",
    ),
    (
        "ghost_walk",
        "Ghost Walk (Ninja 20, two ki, standard, one round per Ninja level)",
    ),
];
const FREE_MOVEMENT_CASES: &[(&str, &str)] = &[
    ("magical_paralysis", "Magical paralysis"),
    ("magical_slow", "Magical slowing"),
    ("solid_fog", "Solid fog"),
    ("web", "Web"),
    ("resist_grapple", "Resist a grapple attempt"),
    ("escape_grapple", "Escape a grapple"),
    ("escape_pin", "Escape a pin"),
    (
        "underwater_hand_weapon",
        "Underwater weapon wielded in hand",
    ),
    ("underwater_thrown_weapon", "Underwater hurled weapon"),
    ("escape_ropes", "Escape ropes"),
    ("nonmagical_paralysis", "Nonmagical paralysis"),
];
const CROSSBOW_TYPES: &[(&str, &str)] = &[("hand", "Hand"), ("light", "Light"), ("heavy", "Heavy")];

pub(super) fn render_monk(out: &mut String, id: &str, d: &CharacterDraft) {
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    if d.level_in_class("Monk") >= 11
        || !d
            .class_play
            .martial_stealth
            .monk_diamond_body_suppressions
            .is_empty()
    {
        ui.details_intro(
            "Diamond Body poison-immunity suppression",
            "Record actual sources affecting this supernatural immunity. Independent poison immunity remains separate; prior resolved poison stages are not recreated.",
            |ui| {
                ui.status_items(
                    d.class_play
                        .martial_stealth
                        .monk_diamond_body_suppressions
                        .iter()
                        .cloned(),
                );
                ui.form_defs(
                    "monk_diamond_body_suppression",
                    "Record Diamond Body suppression",
                    &[
                        F::Text("Actual Diamond Body suppression source", "diamond_body_source"),
                        F::CheckVal(
                            "Source is present (clear to remove this exact source)",
                            "diamond_body_present",
                            true,
                        ),
                    ],
                );
            },
        );
    }
    if d.level_in_class("Monk") >= 4
        || !d
            .class_play
            .martial_stealth
            .monk_ki_strike_suppressions
            .is_empty()
    {
        ui.details_intro(
            "Ki Strike suppression",
            "Record the actual source affecting this supernatural ability. Removing one preserves other sources. Ki Strike's magic/lawful traits are DR bypass, not a weapon enhancement or an independent incorporeal-contact grant.",
            |ui| {
                ui.status_items(
                    d.class_play
                        .martial_stealth
                        .monk_ki_strike_suppressions
                        .iter()
                        .cloned(),
                );
                ui.form_defs(
                    "monk_ki_suppression",
                    "Record Ki Strike suppression",
                    &[
                        F::Text("Actual Ki Strike suppression source", "ki_source"),
                        F::CheckVal(
                            "Source is present (clear to remove this exact source)",
                            "ki_source_present",
                            true,
                        ),
                    ],
                );
            },
        );
    }
    if d.level_in_class("Monk") >= 20
        && d.level_in_class("Spirit Shaman") >= 20
        && d.class_play
            .scene
            .actors
            .get("self")
            .is_some_and(|actor| actor.creature_type.eq_ignore_ascii_case("humanoid"))
    {
        ui.details_intro(
            "Magical-type capstone precedence",
            "Perfect Self and Spirit Who Walks conflict for this original humanoid. Record an actual table ruling before a type-restricted effect; no automatic official priority is assumed.",
            |ui| {
                ui.status_items(d.class_play.scene.magical_type_precedence.iter().map(|ruling| {
                    format!(
                        "Second {}, {:?}, original type {}; source {}.",
                        ruling.seconds, ruling.priority, ruling.original_type, ruling.source
                    )
                }));
                ui.form_defs(
                    "magical_type_precedence",
                    "Record sourced type precedence",
                    &[
                        F::Sel("Actual ruling", "type_priority", TYPE_PRIORITIES),
                        F::Text("Actual table ruling source", "type_priority_source"),
                        F::Check(
                            "This precedence has actually been adjudicated",
                            "type_priority_confirmed",
                        ),
                    ],
                );
            },
        );
    }
}

pub(super) fn render_knight_defeats(out: &mut String, d: &CharacterDraft) {
    if d.class_play.combat.knight_defeats.is_empty() {
        return;
    }
    DetailsSpec::new("Knight: recorded HP defeat consequences").render(out, |out| {
        StatusList::from_items(
            d.class_play
                .combat
                .knight_defeats
                .iter()
                .map(|(event, defeat)| {
                    format!(
                        "{event}: source {}, HP {} to {}, second {}; challenge uses lost {}, daily Mettle reward {}. {}",
                        defeat.attacker,
                        defeat.before,
                        defeat.after,
                        defeat.seconds,
                        defeat.lost_uses,
                        defeat.gained_use,
                        defeat.source
                    )
                })
                .chain(d.class_play.combat.knight_defeats.iter().map(|(event, defeat)| {
                    format!(
                        "{event}: original attack target {}.",
                        defeat
                            .original_target
                            .as_deref()
                            .unwrap_or("Legacy record: original target was not captured")
                    )
                })),
        )
        .render_paragraphs(out);
    });
}

pub(super) fn render_swashbuckler(out: &mut String, id: &str, d: &CharacterDraft) {
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    render_swashbuckler_dodge(&mut ui, d);
    render_swashbuckler_lucky(&mut ui, d);
}

fn render_swashbuckler_dodge(ui: &mut FormCtx, d: &CharacterDraft) {
    if d.level_in_class("Swashbuckler") < 5 {
        return;
    }
    ui.details_intro(
        "Swashbuckler Dodge opponent",
        "This class designation is separate from the Dodge feat and applies only against the selected opponent's melee attacks.",
        |ui| {
            if let Some(target) = &d.class_play.combat.tactics.swashbuckler_dodge_target {
                ui.p(format!("Selected opponent: {target}"));
            }
            ui.form_defs(
                "swashbuckler_dodge_target",
                "Designate class Dodge opponent",
                &[
                    F::Text("Opponent actor ID", "target"),
                    F::Check(
                        "This designation occurs during an actual action",
                        "during_action",
                    ),
                ],
            );
            ui.form_defs(
                "swashbuckler_dodge_defense",
                "Resolve the conditional Dodge AC bonus",
                &[
                    F::Text("Attacker actor ID", "attacker"),
                    F::CheckVal(
                        "This is a melee attack (including melee touch)",
                        "melee_attack",
                        true,
                    ),
                    F::Check("This attack denies Dexterity to AC", "denied_dexterity"),
                ],
            );
            ui.form_defs(
                "swashbuckler_melee_defense",
                "Resolve melee hit or miss and record hit for reactions/damage",
                &[
                    F::Text("Unique incoming attack ID", "event"),
                    F::Text("Attacker actor ID", "attacker"),
                    F::Num("Actual attack d20", "die"),
                    F::Num("Complete attack bonus", "attack_bonus"),
                    F::Num("Current complete AC for this attack", "supplied_ac"),
                    F::NumVal(
                        "Class Dodge already included in supplied AC",
                        "included_class_bonus",
                        "0",
                    ),
                    F::Text("Actual attack and defense source evidence", "source"),
                    F::Check("This attack denies Dexterity to AC", "denied_dexterity"),
                    F::Check("Weapon deals bludgeoning damage", "bludgeoning"),
                    F::Check("Weapon deals piercing damage", "piercing"),
                    F::Check("Weapon deals slashing damage", "slashing"),
                    F::Check(
                        "Actual physical melee weapon attack, action, reach, concealment and other complete attack/AC facts are resolved",
                        "actual_attack_and_defenses",
                    ),
                ],
            );
            ui.status_items(
                d.class_play
                    .combat
                    .tactics
                    .swashbuckler_defenses
                    .iter()
                    .map(|(event, result)| {
                        format!(
                            "{event}: {} attacked at {}; d20 {} + {} vs AC {}, class dodge {}, hit {}. {}",
                            result.attacker,
                            result.seconds,
                            result.die,
                            result.attack_bonus,
                            result.resolved_ac,
                            result.actual_class_bonus,
                            result.hit,
                            result.source
                        )
                    }),
            );
        },
    );
}

fn render_swashbuckler_lucky(ui: &mut FormCtx, d: &CharacterDraft) {
    if d.level_in_class("Swashbuckler") < 11 {
        return;
    }
    ui.details_intro(
        "Swashbuckler Lucky: next supported native attack",
        "Commit a conditional reroll before resolving a native melee weapon/natural/touch, single ray or Eldritch Blast attack. Only a failed matching attack or confirmation roll spends the shared daily Lucky use; the replacement is mandatory, even if worse. This does not reroll concealment, incorporeal ignore chances or spell resistance.",
        |ui| {
            ui.form_defs(
                "swashbuckler_lucky_attack",
                "Queue conditional Lucky reroll",
                &[
                    F::Text("Attack target actor ID", "target"),
                    F::Sel("Failed roll to replace", "lucky_phase", LUCKY_PHASES),
                    F::Num("Replacement d20", "lucky_reroll"),
                ],
            );
            ui.action(
                "swashbuckler_lucky_attack_clear",
                "Clear unused Lucky attack queue",
            );
        },
    );
    ui.details_intro(
        "Swashbuckler Lucky: incoming spell save",
        "Select before the actual native spell save resolves. The final save drives damage, conditions and save-dependent abilities. It shares the daily Lucky use with attacks and other checks; SR, immunity or a waived save does not spend it.",
        |ui| {
            ui.form_defs(
                "swashbuckler_lucky_save",
                "Queue conditional Lucky spell save",
                &[
                    F::Text("Incoming casting event ID", "lucky_save_casting"),
                    F::Sel("Spell save", "lucky_save_kind", LUCKY_SAVE_KINDS),
                    F::Num("Mandatory replacement save d20", "lucky_save_reroll"),
                ],
            );
            ui.action(
                "swashbuckler_lucky_save_clear",
                "Clear unused Lucky save queue",
            );
        },
    );
    ui.details_form(
        "Swashbuckler Lucky: poison stage",
        "Choose an actual unresolved poison exposure on self. The secondary stage must already be due. This uses the same Lucky save queue and daily use as other checks; immunity or a successful original save spends nothing.",
        FormSpec::new("swashbuckler_lucky_poison", "Queue Lucky for this poison stage").defs(&[
            F::Num("Poison exposure index", "lucky_poison_index"),
            F::Check("Secondary stage (otherwise initial)", "lucky_poison_secondary"),
            F::Num("Mandatory replacement Fortitude d20", "lucky_poison_reroll"),
        ]),
    );
    ui.details_form(
        "Swashbuckler Lucky: failed skill or ability check",
        "This calculates the failed original and mandatory replacement before task consequences are committed. It shares the daily use with Lucky attacks. It does not retry an already resolved trap, movement or other task.",
        FormSpec::new(
            "swashbuckler_lucky_check",
            "Resolve Lucky check and spend the shared daily use",
        )
        .defs(&[
            F::Text("Unique actual check event ID", "lucky_check_event"),
            F::Sel("Check kind", "lucky_check_kind", LUCKY_CHECK_KINDS),
            F::Text(
                "Skill name or ability abbreviation (STR/DEX/CON/INT/WIS/CHA)",
                "lucky_check_subject",
            ),
            F::Num("Actual check DC", "lucky_check_dc"),
            F::Num("Original failed check d20", "lucky_check_original"),
            F::Num("Mandatory replacement d20", "lucky_check_reroll"),
        ]),
    );
}

pub(super) fn render_rogue(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Rogue") == 0
        && d.level_in_class("Spellthief") == 0
        && d.level_in_class("Lurk") == 0
    {
        return;
    }
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.details_form(
        "Rogue Opportunist",
        "Use immediately after another character damages an opponent in melee. Requires the acquired ability, a resolved incoming-hit event, a threatening weapon and a remaining opportunity attack. Combat Reflexes does not increase the once-per-round Opportunist limit.",
        FormSpec::new("rogue_opportunist", "Resolve Opportunist melee attack").defs(&[
            F::Text("Triggering resolved melee hit ID", "hit_id"),
            F::Text("Opponent actor ID", "target"),
            F::Num("Attack d20", "die"),
            F::Num("Weapon damage dice total", "damage_dice"),
            F::Num("Critical confirmation d20 if needed", "confirm"),
            F::Num("Full critical damage dice total if confirmed", "critical_dice"),
            F::Num("Target massive-damage Fortitude d20 if needed", "massive"),
            F::Check("Immediate response; no intervening combat event", "immediate"),
            F::Check("Opponent has cover from this attack", "cover"),
            F::Check("Opponent has total concealment", "concealment"),
        ]),
    );
    ui.details_intro(
        "Rogue / Spellthief / Lurk Sneak Attack: next weapon attack",
        "Native Rogue and Spellthief dice stack with Lurk Psionic Sneak Attack while focus is maintained. Supply ordinary dice first and Lurk dice last; spending focus before damage removes the Lurk tail. Explicitly nonlethal Sap/Unarmed equipment can deal nonlethal Sneak Attack; a lethal weapon converted to nonlethal cannot add Sneak Attack dice. Denied Dexterity or a qualifying flank permits Sneak Attack. Flank declarations must account for Improved Uncanny Dodge. Visible reachable vitals and no target concealment are required. Acquired Crippling Strike applies only when this attack actually deals damage.",
        |ui| {
            ui.form_defs(
                "rogue_sneak_queue",
                "Queue Rogue Sneak Attack",
                &[
                    F::Text("Target actor ID", "target"),
                    F::Check(
                        "Preview ranged delivery: target within 30 feet; flanking alone does not qualify",
                        "ranged_precision",
                    ),
                    F::Text(
                        "Combined Sneak Attack d6: Rogue/Spellthief and augment first, focused Lurk class dice last",
                        "dice",
                    ),
                    F::Check("Target denied Dexterity against this attack", "denied"),
                    F::Check("Qualifying flank after target defenses", "flank"),
                    F::Check("Target has discernible anatomy", "anatomy"),
                    F::Check("Vitals reachable and visible", "vitals"),
                    F::Check("Target retains concealment", "concealment"),
                ],
            );
            ui.action("rogue_sneak_clear", "Clear Rogue Sneak Attack queue");
        },
    );
}

pub(super) fn render_ninja(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Ninja") == 0 {
        return;
    }
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    render_ninja_poison_and_sudden_strike(&mut ui);
    render_ninja_ghost_abilities(&mut ui, d);
    render_ninja_ki_and_leap(&mut ui, d);
}

fn render_ninja_poison_and_sudden_strike(ui: &mut FormCtx) {
    ui.details_wrap(
        "Ninja weapon poison application",
        "Poison Use at Ninja 3 removes application accidents; Ninja 9 reduces application to a move action. Exposure records still need source-specific poison saves and damage resolved separately.",
        "Recorded exposures appear in Poison exposure stages for supported toxins.",
        |ui| {
            ui.form_defs(
                "ninja_poison_apply",
                "Apply one complete poison dose",
                &[
                    F::Text("Owned weapon ID", "weapon"),
                    F::Text("Unique full dose ID", "dose_id"),
                    F::Text("Poison name", "poison_name"),
                    F::Text("Poison source/rule locator", "poison_source"),
                    F::Sel("Weapon delivery", "poison_kind", POISON_KINDS),
                    F::Num("Application percentile (required without Ninja 3)", "percentile"),
                ],
            );
            ui.form_defs(
                "poison_attack_reflex",
                "Queue one attack's poison-accident Reflex roll",
                &[F::Num(
                    "Reflex d20 for the next poisoned attack if it rolls natural 1",
                    "die",
                )],
            );
        },
    );
    ui.details_intro(
        "Ninja Sudden Strike: next melee attack",
        "Denied Dexterity is required even if the target has no positive Dexterity bonus. Flanking alone does not qualify. Concealment and nonlethal attacks prevent this extra damage.",
        |ui| {
            ui.form_defs(
                "ninja_sudden_strike_queue",
                "Queue Sudden Strike for next melee attack",
                &[
                    F::Text("Target actor ID", "target"),
                    F::Text("Individual Sudden Strike damage d6 results", "dice"),
                    F::Check(
                        "Target is denied Dexterity against this attack",
                        "denied_dexterity",
                    ),
                    F::Check("Target has discernible anatomy", "anatomy"),
                    F::Check("Vitals are reachable", "vitals"),
                    F::Check(
                        "Target retains concealment against this attacker",
                        "concealment",
                    ),
                    F::Check("Attack deals lethal damage", "lethal"),
                ],
            );
            ui.action("ninja_sudden_strike_clear", "Clear Sudden Strike queue");
        },
    );
}

fn render_ninja_ghost_abilities(ui: &mut FormCtx, d: &CharacterDraft) {
    if d.level_in_class("Ninja") >= 16 {
        ui.details_form(
            "Ninja Ghost Sight",
            "See invisible and ethereal creatures under ordinary sight conditions. This is not True Seeing or permission to attack across planes.",
            FormSpec::new("ninja_ghost_sight", "Determine Ghost Sight perception").defs(&[
                F::Text("Observed target actor ID", "target"),
                F::Check(
                    "Ordinary range, light and hidden-target detection allow sight except for invisibility/etherealness",
                    "ordinary_visibility",
                ),
            ]),
        );
    }
    if d.level_in_class("Ninja") >= 14 {
        ui.details_form(
            "Ninja Ghost Mind",
            "Only scrying subschool spells qualify. Use the actual registered casting; its frozen caster level determines the check.",
            FormSpec::new(
                "ninja_ghost_mind",
                "Resolve this casting's Ghost Mind check once",
            )
            .defs(&[
                F::Text("Scrying casting ID", "casting"),
                F::Num("Caster-level check d20", "die"),
                F::Check(
                    "Spell specifically targets the ninja (otherwise an area scan)",
                    "targeted",
                ),
            ]),
        );
    }
    if d.level_in_class("Ninja") >= 7 {
        ui.details_form(
            "Ninja Speed Climb: final round traversal",
            "One move action at current speed, no accelerated-climb penalty. Begin the round on a horizontal surface; failing to finish on one causes a fall. Intermediate multi-action wall positions are outside this form.",
            FormSpec::new(
                "ninja_speed_climb",
                "Resolve Speed Climb and any hard-ground fall",
            )
            .defs(&[
                F::Num("Climb d20", "die"),
                F::NumVal("Climb DC with surface modifiers", "dc", "15"),
                F::Num("Requested climbing distance (feet)", "distance"),
                F::NumVal("Actual fall height if a fall occurs (feet)", "fall_height", "0"),
                F::Check("At least one hand is free", "free_hand"),
                F::Check("Round begins on a horizontal surface", "starts_horizontal"),
                F::Check(
                    "Successful traversal ends on a horizontal surface",
                    "ends_horizontal",
                ),
                F::Check("This is the final movement of the round", "completes_round"),
                F::Check("Wall or slope is actually climbable", "climbable"),
                F::Check("A resulting fall lands on hard ground", "hard_ground"),
                F::Check(
                    "Wall remains within reach during a resulting fall",
                    "fall_wall",
                ),
                F::Text(
                    "Individual falling damage d6 results (only if falling)",
                    "fall_dice",
                ),
                F::Num("Massive-damage Fortitude d20 if needed", "fall_massive"),
            ]),
        );
    }
}

fn render_ninja_ki_and_leap(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details("Ninja ki resource", |ui| {
        if d.level_in_class("Ninja") >= 2 {
            render_ninja_ghost_step(ui, d);
        }
        if d.level_in_class("Ninja") >= 8 {
            render_ninja_ghost_strike(ui, d);
        }
        ui.p(format!(
            "Daily ki uses spent: {}. Capacity is half Ninja level (minimum 1) plus the current positive Wisdom modifier. Unspent ki grants the native Will bonus.",
            d.class_play
                .scene
                .resources
                .daily
                .get("ninja_ki")
                .copied()
                .unwrap_or(0)
        ));
        ui.form_defs(
            "ninja_ki_suppression",
            "Record supernatural suppression",
            &[F::CheckVal(
                "Ninja supernatural powers currently suppressed",
                "suppressed",
                d.class_play.combat.tactics.ninja_ki_suppressed,
            )],
        );
        if d.level_in_class("Ninja") >= 6 {
            ui.form_defs(
                "ninja_ki_dodge_start",
                "Activate Ki Dodge (one ki use)",
                &[
                    F::Check("Currently during my own action", "own_action"),
                    F::Check(
                        "Swift action available in the initiative tracker",
                        "swift_available",
                    ),
                ],
            );
        }
    });
    ui.details_form(
        "Ninja Great Leap check",
        "Great Leap requires Ninja 4, no armor, light load and an available supernatural ability. Acrobatics is included in skill totals independently.",
        FormSpec::new("ninja_jump", "Resolve Ninja jump check").defs(&[
            F::Num("Jump d20", "die"),
            F::Num(
                "DC with a running start, including environmental modifiers",
                "jump_dc",
            ),
            F::Check("Actual running start of at least 20 feet", "running_start"),
            F::Check(
                "Supernatural ability is suppressed (such as antimagic)",
                "suppressed",
            ),
        ]),
    );
}

fn render_ninja_ghost_step(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.form_defs(
        "ninja_observer",
        "Record current invisible-melee opponent facts",
        &[
            F::Text("Opponent actor ID for invisible melee attacks", "target"),
            F::Text("Current perception and defense source", "source"),
            F::Check("Opponent sees the ninja despite invisibility", "sees_ninja"),
            F::Check("Opponent is blind or otherwise nonsighted", "nonsighted"),
            F::Check("Opponent has Blind-Fight for melee defense", "blind_fight"),
            F::Check(
                "Opponent retains Dexterity against invisible attackers (Uncanny Dodge)",
                "uncanny_dodge",
            ),
            F::NumVal(
                "Dodge bonuses included in opponent normal AC",
                "dodge_bonus",
                "0",
            ),
        ],
    );
    ui.form_defs(
        "ninja_ghost_start",
        "Activate ghost power",
        &[
            F::Sel("Ghost power", "mode", NINJA_GHOST_MODES),
            F::Check("Currently during my own action", "own_action"),
            F::Check(
                "Required swift or standard action is available",
                "action_available",
            ),
        ],
    );
    let Some(effect) = &d.class_play.combat.tactics.ninja_ghost_effect else {
        return;
    };
    ui.p(format!(
        "Ghost effect {:?}; expires at encounter second {}. Resolve any ethereal return before further actions. Ghost Walk can be dismissed early with a standard action.",
        effect.mode, effect.expires
    ));
    let actor = d.class_play.scene.actors.get("self");
    ui.form(
        FormSpec::new(
            "ninja_ghost_end",
            "Resolve ghost effect ending and return",
        )
        .number(
            "Return grid x (unchanged unless shunted)",
            "x",
            actor.map_or(0, |a| a.x).to_string(),
        )
        .number(
            "Return grid y (unchanged unless shunted)",
            "y",
            actor.map_or(0, |a| a.y).to_string(),
        )
        .defs(&[
            F::Check(
                "Return space is clear of Material terrain and obstacles",
                "open_space",
            ),
            F::Check(
                "If shunted, original space is obstructed and destination is nearest open space",
                "nearest",
            ),
            F::Check(
                "Standard action available for early Ghost Walk dismissal",
                "standard_available",
            ),
            F::Text("Individual shunting damage d6 results", "dice"),
            F::Num("Massive damage Fortitude d20 if required", "massive"),
        ]),
    );
    if effect.mode != NinjaGhostMode::InvisibleStep {
        ui.form_defs(
            "ninja_ethereal_move",
            "Move ethereally at half normal speed",
            &[
                F::Num("Destination grid x", "x"),
                F::Num("Destination grid y", "y"),
                F::Num("Actual horizontal path length (feet)", "path_feet"),
                F::Check("Move action available", "move_available"),
                F::Check(
                    "Path has no force/abjuration or other ethereal barrier",
                    "no_barrier",
                ),
            ],
        );
        ui.form_defs(
            "ninja_ethereal_perception",
            "Resolve ethereal perception",
            &[
                F::Text("Observed actor ID", "target"),
                F::Check(
                    "Ordinary sight conditions permit detection",
                    "ordinary_sight",
                ),
                F::Check(
                    "Ordinary hearing conditions permit detection",
                    "ordinary_hearing",
                ),
            ],
        );
    }
}

fn render_ninja_ghost_strike(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.p("Ghost Strike affects the next attack through the end of the next own turn. Record actual initiative boundaries; native melee consumes it even on a miss.");
    ui.form_defs(
        "ninja_turn_begin",
        "Begin Ninja turn",
        &[F::Text("Unique actual own-turn ID", "turn_id")],
    );
    ui.action("ninja_turn_end", "End Ninja turn");
    ui.form_defs(
        "ninja_ghost_strike_start",
        "Activate Ghost Strike (one ki use)",
        &[F::Check(
            "Move action available in the initiative tracker",
            "move_available",
        )],
    );
    ui.form_defs(
        "ninja_ghost_strike_external",
        "Consume Ghost Strike for external attack",
        &[F::Text(
            "Target of next attack resolved outside native melee",
            "target",
        )],
    );
    if let Some(effect) = &d.class_play.combat.tactics.ninja_ghost_strike {
        ui.p(format!(
            "Pending Ghost Strike ends with own turn {}; current own turn {}; turn open: {}.",
            effect.last_turn,
            d.class_play.combat.tactics.ninja_turn,
            d.class_play.combat.tactics.ninja_turn_open
        ));
    }
}

pub(super) fn render_scout(out: &mut String, id: &str, d: &CharacterDraft, engine: &Engine) {
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    render_scout_core(&mut ui, d, engine);
    render_scout_flawless_stride(&mut ui, d);
}

fn render_scout_core(ui: &mut FormCtx, d: &CharacterDraft, engine: &Engine) {
    if d.level_in_class("Scout") == 0
        && d.class_play
            .martial_stealth
            .scout_battle_save_baseline
            .is_none()
    {
        return;
    }
    ui.details_intro(
        "Scout Battle Fortitude save baseline",
        "Bind the entered self Fortitude total to its included Battle Fortitude and highest other competence bonus. Current armor/load changes adjust only the overlapping contribution. Rebind when the entered total or other competence sources change. Unbound saves retain their entered values.",
        |ui| {
            if let Some(baseline) = &d.class_play.martial_stealth.scout_battle_save_baseline {
                ui.p(format!(
                    "Entered Fortitude {:+}; included Battle Fortitude {}; other competence {}; bound at second {}. Source: {}",
                    baseline.entered_fortitude,
                    baseline.included_battle_fortitude,
                    baseline.other_competence,
                    baseline.seconds,
                    baseline.source
                ));
            }
            ui.form_defs(
                "scout_battle_save_bind",
                "Bind Fortitude baseline",
                &[
                    F::NumVal(
                        "Battle Fortitude included in entered total (0-3)",
                        "included",
                        "0",
                    ),
                    F::NumVal(
                        "Highest other included competence bonus (0-1000)",
                        "other_competence",
                        "0",
                    ),
                    F::Text("Actual save and competence source", "source"),
                    F::Check(
                        "I confirm these contributions to the entered self Fortitude total",
                        "actual_total",
                    ),
                ],
            );
        },
    );
    if d.level_in_class("Scout") >= 18 {
        ui.details_form(
            "Scout Free Movement",
            "Always active under the printed armor/load conditions. This query distinguishes covered effects from unrelated restraints; it does not erase conditions or grant actions.",
            FormSpec::new("scout_free_movement", "Determine Free Movement consequence")
                .defs(&[F::Sel("Situation", "freedom_case", FREE_MOVEMENT_CASES)]),
        );
    }
    if d.level_in_class("Scout") >= 10 {
        ui.details_form(
            "Scout nonvisual senses",
            "Blindsense locates creatures without removing concealment. Blindsight can negate visual concealment with line of effect. Record current sensory conditions to let native attacks apply Scout blindsight against blindness concealment.",
            FormSpec::new("scout_sense_target", "Record nonvisual perception context").defs(&[
                F::Text("Target actor ID", "target"),
                F::Check(
                    "Relevant nonvisual sensory channels are blocked",
                    "channels_blocked",
                ),
                F::Check("Environment is a vacuum", "vacuum"),
            ]),
        );
    }
    ui.details_form(
        "Scout Rapid Reload action",
        "",
        FormSpec::new("scout_crossbow_reload", "Determine reload action").defs(&[F::Sel(
            "Crossbow type",
            "crossbow",
            CROSSBOW_TYPES,
        )]),
    );
    render_scout_feats_and_skirmish(ui, d, engine);
}

fn render_scout_feats_and_skirmish(ui: &mut FormCtx, d: &CharacterDraft, engine: &Engine) {
    ui.details_intro(
        "Scout bonus feats",
        "Use one acquired class slot. Normal prerequisites apply. Skill Focus requires a skill target; Rapid Reload requires hand, light or heavy crossbow. Other unresolved choices are rejected.",
        |ui| {
            for &slot in engine.scout_bonus_feat_levels() {
                if d.level_in_class("Scout") < slot {
                    continue;
                }
                if let Some(choice) = d.scout_bonus_feats.get(&slot) {
                    let target = match &choice.choice {
                        Some(ClassFeatChoice::Skill { name })
                        | Some(ClassFeatChoice::School { name }) => format!(" ({name})"),
                        Some(ClassFeatChoice::Crossbow { kind }) => {
                            format!(" ({kind:?} crossbow)")
                        }
                        None => String::new(),
                    };
                    ui.p(format!(
                        "Scout {slot}: {}{target}, recorded at character level {}.",
                        choice.feat_name, choice.recorded_character_level
                    ));
                } else {
                    ui.form(
                        FormSpec::new("scout_bonus_feat", "Record Scout bonus feat")
                            .hidden("slot", slot.to_string())
                            .text(
                                format!("Scout {slot} feat name from the printed list"),
                                "feat",
                                "",
                            )
                            .text(
                                "Target: skill name for Skill Focus; hand/light/heavy for Rapid Reload",
                                "skill_target",
                                "",
                            ),
                    );
                }
            }
        },
    );
    ui.details_intro(
        "Scout Skirmish turn",
        "Record the actual turn start before moving. Update self's scene position after actual movement, then qualify the displacement. Mounted use is excluded. Melee extra damage must be queued separately for each attack.",
        |ui| {
            ui.form_defs(
                "scout_turn_start",
                "Record Scout turn start",
                &[F::Text("Unique actual turn ID", "turn_id")],
            );
            ui.form_defs(
                "scout_skirmish_movement",
                "Qualify Skirmish movement",
                &[F::Check(
                    "The changed position records actual movement during this turn",
                    "actual_movement",
                )],
            );
            ui.action("scout_turn_end", "Close Scout's own turn");
        },
    );
    ui.details("Skirmish extra damage for next melee attack", |ui| {
        ui.form_defs(
            "scout_skirmish_queue",
            "Queue Skirmish damage for next melee attack",
            &[
                F::Text("Target actor ID", "target"),
                F::Text(
                    "Individual extra damage d6 results, separated by spaces",
                    "dice",
                ),
                F::Check(
                    "Target's discernible anatomy and vital spot are visible",
                    "anatomy_visible",
                ),
                F::Check("This attack can reach that vital spot", "vital_reachable"),
            ],
        );
        ui.action("scout_skirmish_clear", "Clear queued Skirmish attack");
    });
}

fn render_scout_flawless_stride(ui: &mut FormCtx, d: &CharacterDraft) {
    if d.level_in_class("Scout") < 6 {
        return;
    }
    ui.details_form(
        "Scout Flawless Stride",
        "Negate qualifying terrain's slowing, damage and impairment. Independent traps, spells and hazards remain separate.",
        FormSpec::new(
            "scout_flawless_stride",
            "Determine Flawless Stride movement cost",
        )
        .defs(&[
            F::NumVal("Normal terrain movement-cost multiplier", "cost", "2"),
            F::NumVal("Damage caused by this terrain", "damage", "0"),
            F::Area("Impairments caused by this terrain, one per line", "impairments"),
            F::CheckVal("Terrain normally slows ordinary movement", "slowing", true),
            F::Check("Terrain requires a Climb or Swim check", "climb_swim"),
            F::Check(
                "Terrain was magically manipulated to impede movement",
                "magical",
            ),
        ]),
    );
}

pub(super) fn execute_scout_flawless_stride(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> crate::forms::FormResult<PlayResult> {
    let impairments = parse_impairments(f);
    Ok(e.scout_flawless_stride(
        d,
        pcgen_engine::scout::FlawlessStrideTerrain {
            ordinary_cost: number(f, "cost")?,
            slowing_terrain: f.contains_key("slowing"),
            requires_climb_or_swim: f.contains_key("climb_swim"),
            magically_impedes: f.contains_key("magical"),
            terrain_damage: number(f, "damage")?,
            impairments: &impairments,
        },
    )?)
}
