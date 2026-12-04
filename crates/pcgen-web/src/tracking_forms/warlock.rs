//! Warlock invocations, Imbue Item, suppression, resilience, and resistance forms.
use crate::form_spec::{FieldBuilder, FieldDef as F, FormCtx, FormSpec, SelectOption};
use pcgen_engine::CharacterDraft;

const BLAST_ESSENCES: &[(&str, &str)] = &[
    ("", "No essence"),
    ("sickening_blast", "Sickening Blast (must be known)"),
    ("frightful_blast", "Frightful Blast (must be known)"),
    ("repelling_blast", "Repelling Blast (must be known)"),
    ("utterdark_blast", "Utterdark Blast (must be known)"),
    ("vitriolic_blast", "Vitriolic Blast (must be known)"),
    ("noxious_blast", "Noxious Blast (must be known)"),
    ("bewitching_blast", "Bewitching Blast (must be known)"),
    ("brimstone_blast", "Brimstone Blast (must be known)"),
    ("beshadowed_blast", "Beshadowed Blast (must be known)"),
    ("hellrime_blast", "Hellrime Blast (must be known)"),
];
const BLAST_SHAPES: &[(&str, &str)] = &[
    ("", "Unmodified ray"),
    ("eldritch_spear", "Eldritch Spear (must be known)"),
];
const KNOWN_INVOCATIONS: &[&str] = &[
    "Entropic Warding",
    "Beguiling Influence",
    "Leaps and Bounds",
    "Dark One's Own Luck",
    "Devil's Sight",
    "See the Unseen",
    "Voidsense",
    "Fell Flight",
    "Spiderwalk",
    "Walk Unseen",
    "Eldritch Blast",
];
const LUCK_SAVES: &[(&str, &str)] = &[
    ("", "No save choice"),
    ("fortitude", "Fortitude"),
    ("reflex", "Reflex"),
    ("will", "Will"),
];
const ARMOR_WEIGHTS: &[&str] = &["none", "light", "medium", "heavy"];
const SHIELD_WEIGHTS: &[&str] = &["none", "light", "heavy", "tower"];
const CREATION_FEATS: &[&str] = &[
    "Brew Potion",
    "Craft Magic Arms and Armor",
    "Craft Rod",
    "Craft Staff",
    "Craft Wand",
    "Craft Wondrous Item",
    "Forge Ring",
    "Scribe Scroll",
];
const WARLOCK_ENERGIES: &[&str] = &["acid", "cold", "electricity", "fire", "sonic"];

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Warlock") == 0 {
        return;
    }
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    render_sustained_invocations(&mut ui, d);
    render_acquisition_and_imbue(&mut ui, d);
    render_suppression_and_defenses(&mut ui, d);
}

fn render_sustained_invocations(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details("Warlock sustained invocations", |ui| {
        render_blast_delivery(ui);
        render_sustained_controls(ui, d);
        render_skill_invocation_forms(ui, d);
    });
}

fn render_blast_delivery(ui: &mut FormCtx) {
    ui.form(
        FormSpec::new("warlock_blast_deliver", "Resolve one activated Eldritch Blast ray")
            .defs(&[
                F::NumVal("Visual concealment percent (0-50)", "blast_visual_chance", "0"),
                F::Note("The target concealment field below is nonvisual or unclassified. Blindsight removes only the separate visual component; one roll uses the highest remaining chance."),
                F::Text("Activated Eldritch Blast event ID", "blast_casting"),
                F::Text("Ray target ID", "target"),
                F::Num("Ranged touch attack d20", "blast_attack"),
                F::Num("Critical confirmation d20 if threatened", "blast_confirmation"),
                F::NumVal("Target concealment percent (0-50)", "blast_concealment", "0"),
                F::Num("Concealment percentile if needed", "blast_concealment_die"),
                F::Num("Spell resistance d20 if needed", "blast_sr"),
                F::Num("Damage total (double dice on confirmed critical)", "blast_damage"),
                F::Num("Massive-damage Fortitude d20 if needed", "blast_massive"),
                F::Check("Target is engaged in melee", "target_in_melee"),
                F::Check("Target has lowered spell resistance", "sr_lowered"),
                F::Num("Separate incorporeal damage-ignore percentile if required", "blast_incorporeal_die"),
                F::Num("Essence saving throw d20 if applicable", "blast_essence_save"),
                F::Check("Supply failed-save Repelling displacement facts", "repelling_facts"),
                F::Num("Knockback d6", "repelling_die"),
                F::Num("Distance travelled in feet", "repelling_feet"),
                F::Num("Destination grid X", "repelling_x"),
                F::Num("Destination grid Y", "repelling_y"),
                F::Check("Path goes directly away from the caster", "repelling_away"),
                F::Check("A solid object stops the target", "repelling_collision"),
                F::Text("Collision d6 results, separated by spaces", "repelling_dice"),
            ])
            .footer("Deliver in the activation second. The frozen event supplies the base or Eldritch Spear range; Sickening, Frightful, Hellrime, Beshadowed, Brimstone, Bewitching, Noxious, Vitriolic and Utterdark Blast are supported; objects and other blast modifiers remain unsupported."),
    );
}

fn render_sustained_controls(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.form_defs(
        "warlock_walk_unseen_attack",
        "End Walk Unseen for the recorded hostile action",
        &[
            F::Text("Actual external hostile action source", "source"),
            F::Check(
                "Direct creature attack or spell including a perceived foe",
                "direct_attack_or_foe_spell",
            ),
        ],
    );
    ui.form_defs(
        "ninja_observer",
        "Record invisible-melee opponent facts",
        &[
            F::Text("Opponent ID for invisible melee", "target"),
            F::Text("Current observer fact source", "source"),
            F::Check("Opponent sees the invisible attacker", "sees_ninja"),
            F::Check("Opponent is nonsighted", "nonsighted"),
            F::Check("Opponent has Blind-Fight", "blind_fight"),
            F::Check(
                "Opponent retains Dexterity via Uncanny Dodge",
                "uncanny_dodge",
            ),
            F::NumVal(
                "Dodge bonus already included in opponent AC",
                "dodge_bonus",
                "0",
            ),
        ],
    );
    ui.form_defs(
        "warlock_spiderwalk_profile",
        "Resolve Spiderwalk traversal and web immunity profile",
        &[F::Check(
            "Hands free for Spider Climb traversal",
            "hands_free",
        )],
    );
    ui.action(
        "warlock_fell_flight_profile",
        "Resolve current Fell Flight speed and maneuverability",
    );
    ui.form_defs(
        "warlock_voidsense_location",
        "Resolve active Voidsense location",
        &[
            F::Text("Target ID for blindsense location", "target"),
            F::Check(
                "Nonvisual sensory conditions permit detection",
                "nonvisual_conditions_allow",
            ),
        ],
    );
    ui.form_defs(
        "warlock_invocation_vision",
        "Resolve active invocation vision",
        &[
            F::Text("Observed target ID", "target"),
            F::Check(
                "Otherwise visible: hiding, geometry and other obstructions resolved",
                "otherwise_visible",
            ),
            F::Check("Unlit area", "unlit"),
            F::Check("Magical darkness", "magical_darkness"),
            F::Check("Target invisible", "invisible"),
        ],
    );
    ui.form(
        FormSpec::new(
            "warlock_luck_save_sync",
            "Initialize or synchronize invocation save provenance",
        )
        .check(
            "First sync: entered self saves exclude Dark One's Own Luck; all other Luck sources are in the character",
            "exclude_invocation",
        )
        .footer("Initialize provenance once. Supported spell and effective-save consumers refresh the contribution live. Re-entered manual saves require a new baseline confirmation."),
    );
    ui.form_defs(
        "warlock_invocation_suppression",
        "Record invocation suppression",
        &[F::CheckVal(
            "Spell-like invocations suppressed",
            "suppressed",
            d.class_play.combat.tactics.warlock_invocations_suppressed,
        )],
    );
}

fn render_skill_invocation_forms(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.form(
        FormSpec::new(
            "warlock_skill_invocation_start",
            "Attempt at-will invocation",
        )
        .defs(&[
            F::Sel(
                "Blast essence (only for Eldritch Blast)",
                "blast_essence",
                BLAST_ESSENCES,
            ),
            F::Sel(
                "Blast shape (only for Eldritch Blast)",
                "blast_shape",
                BLAST_SHAPES,
            ),
        ])
        .select_values("Known invocation", "invocation", KNOWN_INVOCATIONS, None)
        .defs(&[F::Sel(
            "Luck save (only for Dark One's Own Luck)",
            "luck_save",
            LUCK_SAVES,
        )])
        .select_values("armor_weight", "armor_weight", ARMOR_WEIGHTS, None)
        .select_values("shield_weight", "shield_weight", SHIELD_WEIGHTS, None)
        .defs(&[
            F::NumVal("Armor failure percent", "armor_failure", "0"),
            F::NumVal("Shield failure percent", "shield_failure", "0"),
            F::Num("Arcane failure percentile when needed", "failure_die"),
            F::Num("Defensive Concentration d20 if declared", "defensive_die"),
            F::Check("Standard action available", "standard_available"),
            F::Check("Somatic components available", "somatic_available"),
        ])
        .for_each(0..4, |f, index| {
            f.text(
                "Resolved invocation injury hit ID (optional)",
                format!("invocation_injury_{index}"),
                "",
            )
            .number(
                "Injury Concentration d20",
                format!("invocation_injury_die_{index}"),
                "",
            )
        }),
    );
    for (name, effect) in &d.class_play.combat.tactics.warlock_skill_invocations {
        ui.p(format!(
            "{name}: original CL {}, expires at second {}.",
            effect.caster_level, effect.expires
        ));
        ui.form(
            FormSpec::new("warlock_skill_invocation_dismiss", "Dismiss invocation")
                .text("Invocation to dismiss", "invocation", name)
                .check("Standard action available", "standard_available"),
        );
    }
}

fn render_acquisition_and_imbue(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details_intro(
        "Warlock invocation acquisition",
        "Record choices in acquisition order. An optional replacement must be the same or a lower grade than the old invocation. Learning does not activate an effect.",
        |ui| {
            let catalog_opts = pcgen_core::warlock::invocation_catalog()
                .into_iter()
                .map(|(name, grade)| SelectOption::new(name, format!("{name} ({grade:?})")));
            ui.form(
                FormSpec::new("warlock_invocation_learn", "Record next invocation acquisition")
                    .select("New invocation", "learned_invocation", catalog_opts)
                    .defs(&[
                        F::Text(
                            "Previously known invocation to replace (optional)",
                            "replace_old",
                        ),
                        F::Text("Replacement invocation (optional)", "replace_new"),
                    ]),
            );
            ui.status_items(
                d.warlock_invocations
                    .iter()
                    .map(|(level, choice)| format!("Warlock {level}: learned {}.", choice.learned)),
            );
        },
    );
    if d.level_in_class("Warlock") >= 12 {
        ui.details_intro(
            "Imbue Item spell prerequisite",
            "A failed check pauses crafting and locks this spell until a new character level. No gp or XP is spent by this check.",
            |ui| {
                ui.form(
                    FormSpec::new("warlock_imbue_spell", "Resolve spell prerequisite substitution")
                        .text("Crafting project ID", "project", "")
                        .select_values("Corresponding acquired feat", "creation_feat", CREATION_FEATS, None)
                        .defs(&[
                            F::Text("Required catalog spell", "required_spell"),
                            F::NumVal("Required spell level", "required_level", "0"),
                            F::Check("Divine spell prerequisite", "divine"),
                            F::Num(
                                "Use Magic Device d20 (blank to take 10 with Deceive Item)",
                                "imbue_die",
                            ),
                        ]),
                );
                ui.status_items(d.warlock_imbue_item.attempts.iter().map(|attempt| {
                    format!(
                        "{}: {} — {} vs DC {}, success {}, character level {}.",
                        attempt.project,
                        attempt.spell,
                        attempt.total,
                        attempt.dc,
                        attempt.succeeded,
                        attempt.character_level
                    )
                }));
            },
        );
    }
}

fn render_suppression_and_defenses(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details_form(
        "Warlock supernatural suppression",
        "",
        FormSpec::new("warlock_suppression", "Record Warlock suppression").checked(
            "Supernatural features suppressed",
            "suppressed",
            d.class_play.combat.tactics.warlock_supernatural_suppressed,
        ),
    );
    if d.level_in_class("Warlock") >= 8 {
        ui.details("Fiendish Resilience", |ui| {
            ui.action(
                "warlock_resilience_start",
                "Activate daily resilience as a free action",
            );
            if let Some(effect) = &d.class_play.combat.tactics.warlock_resilience {
                ui.p(format!(
                    "Fast healing {}; expires at second {}; last accounted own turn {}.",
                    effect.fast_healing, effect.expires, effect.last_turn
                ));
                ui.form_defs(
                    "warlock_resilience_turn",
                    "Resolve at actual own-turn start",
                    &[F::NumVal(
                        "Eligible missing HP (exclude starvation, thirst and suffocation)",
                        "eligible_wounds",
                        "0",
                    )],
                );
            }
        });
    }
    if d.level_in_class("Warlock") >= 10 {
        ui.details("Warlock permanent energy resistance", |ui| {
            if let Some(energies) = d.warlock_energy_resistance {
                ui.p(format!(
                    "Permanent types: {:?}, {:?}. Native resistance {} unless supernatural power is suppressed.",
                    energies[0],
                    energies[1],
                    if d.level_in_class("Warlock") >= 20 { 10 } else { 5 }
                ));
            } else {
                ui.form(
                    FormSpec::new("warlock_energy_select", "Record permanent energy types")
                        .select_values("First permanent energy type", "first_energy", WARLOCK_ENERGIES, None)
                        .select_values("Second permanent energy type", "second_energy", WARLOCK_ENERGIES, None)
                        .footer("Choose two different types. This choice cannot be changed."),
                );
            }
        });
    }
}
