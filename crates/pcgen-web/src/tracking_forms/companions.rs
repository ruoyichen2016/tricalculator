//! Dark Companion and familiar encounter forms.
use crate::form_spec::{FieldBuilder, FieldDef as F, FormCtx, FormSpec, StatusList};
use pcgen_engine::CharacterDraft;

const DARK_COMPANION_MAGIC_KINDS: &[(&str, &str)] = &[
    ("suppress", "Suppress"),
    ("resume", "End recorded suppression"),
    ("dispel", "Dispel; return due in 24 hours"),
];
const FAMILIAR_PATHS: &[(&str, &str)] = &[
    ("clear", "Clear"),
    ("obscured", "Obscured but physically clear"),
    ("blocked", "Blocked"),
];
const AUGMENT_ENVIRONMENTS: &[(&str, &str)] = &[
    ("vigorous_motion", "Vigorous motion"),
    ("violent_motion", "Violent motion"),
    ("extraordinary_motion", "Extraordinarily violent motion"),
    ("entangled", "Entangled"),
    ("blinding_wind_rain", "Blinding wind and rain/sleet"),
    ("wind_driven_debris", "Wind-driven hail, dust or debris"),
];

pub(super) fn render_dark_companion(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Hexblade") < 4 && d.class_play.companions.dark_companion.is_none() {
        return;
    }
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.details_intro(
        "Dark Companion — PHB II p.47",
        "Replaces the Hexblade familiar at level 4. Creation requires 24 hours and 100 gp magical materials. Additional movement budgets, elevation and automatic return-square selection remain unfinished. Magical interactions require their actual externally resolved outcome.",
        |ui| {
            if d.class_play.companions.dark_companion.is_none() {
                ui.form_defs(
                    "dark_companion_select",
                    "Select familiar replacement",
                    &[
                        F::Text("Actual level-4 replacement source", "source"),
                        F::Check(
                            "Historical selection actually occurred at Hexblade 4",
                            "historical",
                        ),
                    ],
                );
            } else {
                render_dark_companion_movement_and_magic(ui);
                render_dark_companion_rituals(ui, d);
            }
        },
    );
}

fn render_dark_companion_movement_and_magic(ui: &mut FormCtx) {
    ui.form(
        FormSpec::new("dark_companion_move", "Move Dark Companion")
            .defs(&[
                F::NumVal("Actual destination x", "companion_x", "0"),
                F::NumVal("Actual destination y", "companion_y", "0"),
                F::TextVal(
                    "Current owner movement mode (walk, fly, swim, climb, etc.)",
                    "movement_mode",
                    "walk",
                ),
                F::NumVal("Actual path length in feet", "path_feet", "5"),
                F::Text("Actual route, terrain and line-of-effect source", "source"),
                F::Check(
                    "Route resolved with continuous line of effect; no unresolved elevation",
                    "actual_route",
                ),
            ])
            .footer(
                "One ordinary speed allowance during the owner's turn; additional moves and mixed-mode budgets remain unsupported. No owner move action is spent.",
            ),
    );
    ui.form(
        FormSpec::new("dark_companion_recall", "Resolve mandatory recall")
            .defs(&[
                F::NumVal("Actual adjacent recall square x", "companion_x", "0"),
                F::NumVal("Actual adjacent recall square y", "companion_y", "0"),
                F::Text("Recall trigger and adjacent square source", "source"),
                F::Check(
                    "Actual line of effect lost (immediate recall)",
                    "line_of_effect_lost",
                ),
            ])
            .footer(
                "Otherwise requires the recorded native start-turn distance trigger; moving beyond 120 feet during a turn is insufficient.",
            ),
    );
    ui.form_defs(
        "dark_companion_magic",
        "Record magical outcome",
        &[
            F::Sel(
                "Actual magical outcome",
                "magic_kind",
                DARK_COMPANION_MAGIC_KINDS,
            ),
            F::TextVal(
                "Stable magical cause ID (legacy for an older single cause)",
                "suppression_cause",
                "legacy",
            ),
            F::Text("Actual resolved outcome and cause source", "source"),
            F::Check(
                "Actual magical interaction resolved externally",
                "actual_magic",
            ),
        ],
    );
    ui.form_defs(
        "dark_companion_reform",
        "Resolve mandatory return when timer is due",
        &[
            F::NumVal("Actual adjacent return square x", "companion_x", "0"),
            F::NumVal("Actual adjacent return square y", "companion_y", "0"),
            F::Text("Return-square source", "source"),
            F::Check(
                "Actual mandatory return square established",
                "actual_return",
            ),
        ],
    );
}

fn render_dark_companion_rituals(ui: &mut FormCtx, d: &CharacterDraft) {
    if let Some(companion) = &d.class_play.companions.dark_companion {
        let mut status = StatusList::new();
        for (cause, source) in &companion.suppression_causes {
            status.push_item(format!("Active suppression {cause}: {source}"));
        }
        if companion.suppression_causes.is_empty() {
            if let Some(source) = &companion.suppressed {
                status.push_item(format!("Legacy suppression: {source}"));
            }
        }
        for (index, ritual) in companion
            .prior_rituals
            .iter()
            .chain(companion.ritual.iter())
            .enumerate()
        {
            status.push_item(format!(
                "Creation {}: started {}, ready {}, completed {}, interrupted {}. Material source: {}",
                index + 1,
                ritual.started,
                ritual.ready,
                ritual.completed,
                ritual.interrupted.as_deref().unwrap_or("none"),
                ritual.payment_source
            ));
        }
        status.render_paragraphs(ui.out);
    }
    ui.form_defs(
        "dark_companion_interrupt",
        "Record creation interruption",
        &[
            F::Text("Actual interruption source", "source"),
            F::Check("Creation actually interrupted", "actual_interruption"),
        ],
    );
    ui.form_defs(
        "dark_companion_begin",
        "Begin 24-hour creation",
        &[
            F::Text("Actual material expenditure and creation source", "source"),
            F::Check(
                "100 gp magical materials actually paid externally",
                "materials_paid",
            ),
        ],
    );
    ui.form_defs(
        "dark_companion_complete",
        "Complete creation after elapsed time",
        &[
            F::NumVal("Adjacent square x", "companion_x", "0"),
            F::NumVal("Adjacent square y", "companion_y", "0"),
            F::Text("Actual completion source", "source"),
            F::Check("Original creation completed uninterrupted", "uninterrupted"),
        ],
    );
}

pub(super) fn render_familiar_augment(out: &mut String, id: &str, d: &CharacterDraft) {
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    render_familiar_touch_designation(&mut ui, d);
    render_augment_familiar_sessions(&mut ui, d);
}

fn render_familiar_touch_designation(ui: &mut FormCtx, d: &CharacterDraft) {
    let Some(designation) = &d.class_play.companions.familiar_touch_designation else {
        return;
    };
    ui.p(format!(
        "Touch casting {} was assigned to familiar {} at {}. The master cannot also deliver it. Willing and ordinary corporeal unwilling delivery use the held-touch form with actual external action evidence; exceptional defenses and full turn tracking remain incomplete.",
        designation.casting, designation.familiar, designation.seconds
    ));
    if let Some(reason) = &designation.unavailable {
        ui.p(format!(
            "Current delivery unavailable: {reason}. Held spell data is retained; no transfer back to the master is inferred."
        ));
    }
    ui.form(
        FormSpec::new(
            "familiar_touch_object_contact",
            "Record familiar incidental object contact",
        )
        .defs(&[
            F::Text("Registered ineligible object actor ID", "object"),
            F::Text("Unique actual contact event ID", "event"),
            F::Text("Physical contact source", "source"),
            F::Check(
                "The designated familiar actually contacted this object incidentally",
                "actual_contact",
            ),
            F::Sel(
                "Familiar-to-object physical path",
                "physical_path",
                FAMILIAR_PATHS,
            ),
        ])
        .footer(
            "Only spells verified not to affect objects use this path. One touch is consumed; no object effect, movement or action is granted.",
        ),
    );
}

fn render_augment_familiar_sessions(ui: &mut FormCtx, d: &CharacterDraft) {
    for (casting, session) in &d.class_play.companions.augment_familiar_sessions {
        ui.details_intro(
            format!("Augment Familiar: {casting}"),
            format!(
                "Target: {}. Concentration through {}; tail length {} seconds; tail expiry {:?}. DR 5/magic, typed enhancement/resistance bonuses and native injury checks are connected. Familiar attacks/HP and other distractions still require integration.",
                session.target,
                session.concentration_until,
                session.tail_seconds,
                session.tail_until
            ),
            |ui| {
                if let Some(source) = session
                    .guide_source
                    .as_ref()
                    .filter(|_| session.tail_until.is_none())
                {
                    ui.p(format!(
                        "Guide Magic maintains this concentration without standard actions or shaman injury checks; source {source}. Standard-action maintenance below returns ownership to the shaman."
                    ));
                } else if d.level_in_class("Spirit Shaman") >= 10 && session.tail_until.is_none() {
                    ui.form(
                        FormSpec::new(
                            "augment_familiar_guide",
                            "Assign spirit guide to this spell (free action)",
                        )
                        .hidden("casting", casting)
                        .defs(&[
                            F::Text("Actual free-action guide assignment evidence", "source"),
                            F::Check("Guide Magic is suppressed", "suppressed"),
                        ]),
                    );
                }
                render_augment_familiar_baselines(ui, &session.target);
                for (index, injury) in session.injuries.iter().enumerate() {
                    ui.p(format!(
                        "Injury {index} at {}: damage {}, continuous {}, maintained {:?}.",
                        injury.seconds, injury.damage, injury.continuous, injury.passed
                    ));
                    if injury.passed.is_none() && session.tail_until.is_none() {
                        ui.form(
                            FormSpec::new(
                                "augment_familiar_injury",
                                "Resolve current native injury",
                            )
                            .hidden("casting", casting)
                            .hidden("injury", index.to_string())
                            .number("Concentration d20", "die", ""),
                        );
                    }
                }
                if session.caster == "self" && session.tail_until.is_none() {
                    render_augment_familiar_maintenance(ui, casting, session.guide_source.is_some());
                }
                ui.status_items(session.grapple_maintenance.iter().map(|check| {
                    format!(
                        "Grappled maintenance turn {}, second {}, pinned {}: d20 {}, total {} vs DC {}; maintained {}.",
                        check.turn,
                        check.seconds,
                        check.pinned,
                        check.die,
                        check.total,
                        check.dc,
                        check.passed
                    )
                }));
            },
        );
    }
}

fn render_augment_familiar_baselines(ui: &mut FormCtx, target: &str) {
    ui.form(
        FormSpec::new(
            "familiar_enhancement_baseline",
            "Record enhancement components",
        )
        .hidden("target", target)
        .defs(&[
            F::NumVal(
                "Strength enhancement already included",
                "strength_enhancement",
                "0",
            ),
            F::NumVal(
                "Dexterity enhancement already included",
                "dexterity_enhancement",
                "0",
            ),
            F::NumVal(
                "Constitution enhancement already included",
                "constitution_enhancement",
                "0",
            ),
            F::Text("Source of physical score components", "source"),
            F::Check(
                "Recorded physical scores exclude native Augment Familiar bonuses",
                "native_bonus_excluded",
            ),
        ])
        .footer(
            "Enhancement bonuses take the higher value. Damage and drain remain separate from these recorded scores.",
        ),
    );
    ui.form(
        FormSpec::new("familiar_resistance_baseline", "Record resistance components")
            .hidden("target", target)
            .defs(&[
                F::NumVal(
                    "Fortitude resistance already included",
                    "fortitude_resistance",
                    "0",
                ),
                F::NumVal(
                    "Reflex resistance already included",
                    "reflex_resistance",
                    "0",
                ),
                F::NumVal("Will resistance already included", "will_resistance", "0"),
                F::Text("Source of current save components", "source"),
                F::Check(
                    "Recorded save totals exclude the native Augment Familiar contribution",
                    "native_bonus_excluded",
                ),
            ])
            .footer(
                "Resistance bonuses take the higher value. Re-record after changing save totals or the underlying resistance source; zero must be an actual fact.",
            ),
    );
}

fn render_augment_familiar_maintenance(ui: &mut FormCtx, casting: &str, guide_assigned: bool) {
    if !guide_assigned {
        ui.form(
            FormSpec::new(
                "augment_familiar_environment",
                "Resolve environmental distraction",
            )
            .hidden("casting", casting)
            .defs(&[
                F::Sel(
                    "Actual environmental distraction",
                    "environment",
                    AUGMENT_ENVIRONMENTS,
                ),
                F::Text("Unique actual event ID", "event"),
                F::Text("Scene evidence", "source"),
                F::Num("Concentration d20", "die"),
            ]),
        );
        ui.form(
            FormSpec::new(
                "augment_familiar_spell_distraction",
                "Resolve spell distraction",
            )
            .hidden("casting", casting)
            .defs(&[
                F::Text("Resolved distracting spell casting ID", "source_casting"),
                F::NumVal("Resolved spell round", "round", "0"),
                F::Num("Concentration d20", "die"),
            ])
            .footer(
                "The source must be a current nondamaging spell that actually affected self. Its resolved save DC sets the distraction DC; an event cannot be rerolled.",
            ),
        );
    }
    ui.action_hidden(
        "augment_familiar_maintain",
        if guide_assigned {
            "Return own concentration (standard action)"
        } else {
            "Maintain concentration with a standard action"
        },
        &[("casting", casting)],
    );
    ui.form(
        FormSpec::new(
            "augment_familiar_grapple_maintain",
            "Attempt grappled concentration maintenance",
        )
        .hidden("casting", casting)
        .number("Grappling/pinned Concentration d20", "die", "")
        .footer(
            "Only while actually grappling, grappled or pinned. DC 20 plus the maintained spell's effective level. This maintains an existing spell; it does not cast it again. The standard action is spent on success or failure.",
        ),
    );
    ui.action_hidden(
        "augment_familiar_stop",
        "Stop concentration and start duration tail",
        &[("casting", casting)],
    );
}

pub(super) fn render_encounter_familiar(out: &mut String, id: &str, d: &CharacterDraft) {
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.details(
        "Encounter familiar synchronization & touch delivery",
        |ui| {
            render_encounter_familiar_identity_and_touch(ui);
            render_encounter_familiar_saves_and_hp(ui);
        },
    );
}

fn render_encounter_familiar_identity_and_touch(ui: &mut FormCtx) {
    ui.form_defs(
        "encounter_familiar",
        "Record encounter familiar relationship",
        &[
            F::TextVal("Master actor ID", "master", "self"),
            F::Text("Familiar actor ID", "familiar"),
            F::Text(
                "Existing familiar relationship source",
                "relationship_source",
            ),
        ],
    );
    ui.form(
        FormSpec::new(
            "familiar_growth_sync",
            "Synchronize familiar Intelligence and natural armor",
        )
        .defs(&[
            F::Text("Ordinary encounter familiar actor ID", "familiar"),
            F::Num(
                "Intelligence base already included (blank to reuse binding)",
                "included_intelligence",
            ),
            F::Num(
                "Familiar natural-armor adjustment already included (exclude species armor)",
                "included_familiar_armor",
            ),
            F::Text("Current growth component source", "source"),
            F::Check(
                "Registered raw scores/normal AC exclude native ability and condition adjustments",
                "native_adjustments_excluded",
            ),
        ])
        .footer(
            "Uses the printed familiar level 1–20 table. Supply both actual components initially; leave both blank to reuse a current binding. Species armor, other bonuses and ability damage/drain remain separate; touch AC is unchanged.",
        ),
    );
    ui.form(
        FormSpec::new("familiar_finesse_fact", "Record familiar Weapon Finesse fact")
            .defs(&[
                F::Text("Ordinary familiar actor ID", "familiar"),
                F::Text("Actual feat possession source", "source"),
                F::Check("The familiar actually has Weapon Finesse", "has_finesse"),
            ])
            .footer(
                "Record the familiar's own feat, including a supported animal bonus feat. This does not copy the master's feat or grant a new one.",
            ),
    );
    ui.form(
        FormSpec::new(
            "familiar_touch_attack_terms",
            "Calculate familiar spell touch terms",
        )
        .defs(&[
            F::Text("Familiar actor ID", "familiar"),
            F::Check(
                "Choose Dexterity through actual Weapon Finesse",
                "use_finesse",
            ),
        ])
        .footer(
            "Spell melee touch uses Strength by default. The familiar's natural-weapon higher-ability rule does not automatically apply. This calculates base terms; unwilling attack resolution remains incomplete.",
        ),
    );
    ui.form(
        FormSpec::new(
            "familiar_master_level",
            "Record external familiar progression",
        )
        .defs(&[
            F::Text("External master actor ID", "master"),
            F::Num(
                "Effective familiar progression level",
                "effective_familiar_level",
            ),
            F::Text("Familiar progression source", "source"),
        ])
        .footer(
            "Self uses its current derived familiar progression, including supported class stacking. External masters need the effective familiar level, not total character level or caster level. Ordinary familiars gain SR level + 5 beginning at effective level 11; stronger SR sources do not stack.",
        ),
    );
}

fn render_encounter_familiar_saves_and_hp(ui: &mut FormCtx) {
    ui.form(
        FormSpec::new(
            "familiar_master_base_saves",
            "Record external master base saves",
        )
        .defs(&[
            F::Text("External master actor ID", "master"),
            F::Num("Master base Fortitude", "fortitude_base"),
            F::Num("Master base Reflex", "reflex_base"),
            F::Num("Master base Will", "will_base"),
            F::Text("Base-save source", "source"),
            F::Check(
                "These are base saves only, excluding ability, items, feats and other bonuses",
                "base_only",
            ),
        ])
        .footer(
            "Self uses native class progression. Another actor's final save total is not its base save.",
        ),
    );
    ui.form(
        FormSpec::new("familiar_save_terms", "Calculate familiar save terms")
            .text("Ordinary familiar actor ID", "familiar", "")
            .footer(
                "Requires a sourced ordinary familiar profile. Compares master base saves with normal familiar bases 2/2/0, then uses the familiar's own CON/DEX/WIS. This explains terms without overwriting registered defense totals or duplicating native typed bonuses.",
            ),
    );
    ui.form(
        FormSpec::new("familiar_save_sync", "Synchronize familiar base saves")
            .defs(&[
                F::Text("Ordinary familiar actor ID", "familiar"),
                F::Num(
                    "Fortitude base already included (blank to reuse binding)",
                    "fortitude_included_base",
                ),
                F::Num("Reflex base already included", "reflex_included_base"),
                F::Num("Will base already included", "will_included_base"),
                F::Text("Current included-base source", "source"),
                F::Check(
                    "Registered totals exclude native ability/condition and Augment Familiar adjustments",
                    "native_modifiers_excluded",
                ),
            ])
            .footer(
                "Replaces only base save components. Supply all three components for initial or changed totals; leave all blank to reuse a current binding. Other registered bonuses and spell resistance remain unchanged.",
            ),
    );
    ui.form(
        FormSpec::new(
            "familiar_attack_terms",
            "Calculate familiar natural attack terms",
        )
        .text("Familiar actor ID", "familiar", "")
        .footer(
            "Uses the master's total base attack bonus, the familiar's higher current Strength/Dexterity modifier and its actual size. This calculates natural melee base terms; it does not execute an attack or replace the animal's damage.",
        ),
    );
    ui.form(
        FormSpec::new("ordinary_familiar_hp", "Synchronize ordinary familiar HP")
            .defs(&[
                F::Text("Ordinary familiar actor ID", "familiar"),
                F::Text("Ordinary familiar HP-rule source", "source"),
                F::Check(
                    "This is an ordinary familiar without a guardian/improved-familiar HP exception",
                    "ordinary_confirmed",
                ),
            ])
            .footer(
                "Record actual master/familiar HP and protections first. Maximum becomes floor(master non-temporary maximum / 2); existing missing HP and familiar temporary HP are preserved. This does not resurrect a dead actor or grant extra Constitution-based HP.",
            ),
    );
}
