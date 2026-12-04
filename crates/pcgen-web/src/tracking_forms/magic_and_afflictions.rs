//! Detection concentration, spell resolution, SR, casting checks, and poison exposure forms.
use crate::form_spec::{FieldBuilder, FieldDef as F, FormCtx, FormSpec, SelectOption, StatusList};
use pcgen_engine::CharacterDraft;

const DETECTION_ENVIRONMENTS: &[(&str, &str)] = &[
    ("vigorous_motion", "Vigorous motion"),
    ("violent_motion", "Violent motion"),
    ("extraordinary_motion", "Extraordinarily violent motion"),
    ("entangled", "Entangled"),
    ("blinding_wind_rain", "Blinding wind with rain/sleet"),
    ("wind_driven_debris", "Wind-driven hail/dust/debris"),
];
const EXTERNAL_ATTACK_PATHS: &[(&str, &str)] = &[
    ("clear", "Clear"),
    ("obscured", "Obscured, line of effect remains"),
    ("solid", "Solid barrier"),
    ("transparent_solid", "Transparent solid barrier"),
];
const CREATURE_SIZES: &[(&str, &str)] = &[
    ("fine", "Fine"),
    ("diminutive", "Diminutive"),
    ("tiny", "Tiny"),
    ("small", "Small"),
    ("medium", "Medium"),
    ("large", "Large"),
    ("huge", "Huge"),
    ("gargantuan", "Gargantuan"),
    ("colossal", "Colossal"),
];
const POISON_CONDITIONS: &[&str] = &[
    "blinded",
    "deafened",
    "confused",
    "dazed",
    "dazzled",
    "exhausted",
    "fatigued",
    "nauseated",
    "sickened",
    "stunned",
    "paralyzed",
];

fn active_detection_options(d: &CharacterDraft) -> Vec<SelectOption> {
    let mut opts = Vec::new();
    if d.class_play
        .combat
        .tactics
        .spellthief_detect_magic
        .is_some()
    {
        opts.push(SelectOption::new("detect_magic", "Detect Magic"));
    }
    if d.class_play.combat.tactics.paladin_evil_detection.is_some() {
        opts.push(SelectOption::new("detect_evil", "Detect Evil"));
    }
    if d.class_play.spirit.spirit_detection.is_some() {
        opts.push(SelectOption::new("detect_spirits", "Detect Spirits"));
    }
    opts
}

pub(super) fn render_detection_concentration(out: &mut String, id: &str, d: &CharacterDraft) {
    let detections = active_detection_options(d);
    if detections.is_empty() {
        return;
    }
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.details_form(
        "Detection concentration: environmental distraction",
        "",
        FormSpec::new(
            "detection_environment",
            "Resolve environmental interruption",
        )
        .select("Active detection", "detection", detections.clone())
        .defs(&[
            F::Sel("Distraction", "environment", DETECTION_ENVIRONMENTS),
            F::Text("Unique distraction event", "event"),
            F::Text("Actual scene evidence", "source"),
            F::Num("Concentration d20", "die"),
        ]),
    );
    ui.details_form(
        "Detection concentration: distracting spell",
        "",
        FormSpec::new(
            "detection_spell_distraction",
            "Resolve source-spell distraction",
        )
        .select("Active detection", "detection", detections)
        .defs(&[
            F::Text("Resolved distracting casting identity", "source_casting"),
            F::NumVal("Source effect round", "source_round", "0"),
            F::Num("Concentration d20", "die"),
            F::Check(
                "This non-damaging spell actually distracted the observer",
                "actual_distraction",
            ),
        ]),
    );
}

pub(super) fn render_spells_and_sr(out: &mut String, id: &str, d: &CharacterDraft) {
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.details("Rays, Magic Missile, Shield & spell resistance", |ui| {
        render_rays_and_entropic(ui);
        render_movement_acid_and_sr(ui, d);
    });
}

fn render_rays_and_entropic(ui: &mut FormCtx) {
    ui.form_defs(
        "single_ray_deliver",
        "Deliver one native single ray",
        &[
            F::NumVal("Visual concealment percent (0-50)", "ray_visual_chance", "0"),
            F::Note("The separate concealment field below is the nonvisual or unclassified chance. Blindsight can remove the visual component only; use the highest remaining chance once."),
            F::Text("Native single-ray casting event ID", "blast_casting"),
            F::Text("Target actor ID", "target"),
            F::Num("Attack d20", "blast_attack"),
            F::Num("Critical confirmation d20", "blast_confirmation"),
            F::NumVal("Concealment percent", "blast_concealment", "0"),
            F::Num("Concealment percentile", "blast_concealment_die"),
            F::Num("Incorporeal percentile", "blast_incorporeal_die"),
            F::Num("SR d20", "blast_sr"),
            F::Num("Damage total", "blast_damage"),
            F::Check("Target is engaged in melee", "target_in_melee"),
            F::Check("Target lowered spell resistance", "sr_lowered"),
            F::Num(
                "Ordinary ray effect roll: d6 penalty, d4 drain or critical 2d4 total",
                "ray_effect_die",
            ),
        ],
    );
    ui.form_defs(
        "drain_recovery_choices",
        "Queue recovery capacity choices",
        &[F::Area(
            "Victim's spell-recovery loss tracks, one class|level per line",
            "recovery_loss_choices",
        )],
    );
    ui.form_defs(
        "drain_prepared_choices",
        "Queue prepared spell losses for energy drain",
        &[
            F::Text(
                "Drained caster ID (self or registered external caster)",
                "target",
            ),
            F::Area(
                "Victim's loss choices, one per line: self class|spell or class|level; external prepared copy ID",
                "prepared_loss_choices",
            ),
        ],
    );
    ui.form_defs(
        "external_spell_effect",
        "Create native effect from spent external spell",
        &[
            F::Text(
                "Successful committed external spell attempt ID",
                "external_attempt",
            ),
            F::Check(
                "This spell requires a single ranged attack roll",
                "external_ranged_attack",
            ),
            F::TextVal("Ranged attack target actor ID", "external_target", "self"),
            F::Check(
                "Externally resolved attack roll hit before miss chances",
                "external_attack_hit",
            ),
            F::Sel(
                "Path from the actual external caster to the target",
                "external_attack_path",
                EXTERNAL_ATTACK_PATHS,
            ),
        ],
    );
    ui.form_defs(
        "entropic_ranged_spell",
        "Resolve incoming ranged spell deflection",
        &[
            F::Text("Incoming registered spell event ID", "incoming_casting"),
            F::Check(
                "Effect requires a ranged attack roll against self",
                "requires_ranged_attack",
            ),
            F::Check("Ranged attack would otherwise hit", "otherwise_hit"),
            F::Num("Entropic Warding percentile", "ward_percentile"),
        ],
    );
    ui.form_defs(
        "entropic_trail_segment",
        "Record segment traversed under Entropic Warding",
        &[F::Text("New journey segment identity", "trail_segment")],
    );
    ui.form_defs(
        "entropic_scent",
        "Apply Entropic Warding scent interaction",
        &[
            F::Check(
                "Follow a scent trail rather than detect a nearby creature",
                "scent_tracking",
            ),
            F::Text("Journey segment identity when tracking", "trail_segment"),
            F::Check("Ordinary scent rules succeeded", "ordinary_scent_success"),
        ],
    );
}

fn render_movement_acid_and_sr(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.form_defs(
        "stand_up_prone",
        "Stand up from prone",
        &[
            F::TextVal("Standing actor ID", "target", "self"),
            F::Check("Move action available", "move_available"),
            F::Check(
                "Provoked standing-up reactions already resolved while prone, or none apply",
                "opportunities_resolved",
            ),
        ],
    );
    ui.form_defs(
        "actor_size_category",
        "Record actual actor size",
        &[
            F::Text("External actor ID", "target"),
            F::Sel("Current creature size", "creature_size", CREATURE_SIZES),
        ],
    );
    ui.form_defs(
        "timed_level_restoration",
        "Record completed restoration of negative levels",
        &[
            F::Text("Restoration target actor ID", "target"),
            F::Text(
                "Completed Restoration/Greater Restoration source event",
                "restoration_source",
            ),
            F::Check(
                "Restoration costs and delivery were already resolved externally",
                "completed_restoration",
            ),
        ],
    );
    ui.form_defs(
        "vitriolic_acid",
        "Resolve due Vitriolic acid tick",
        &[
            F::Text("Vitriolic acid source event ID", "acid_casting"),
            F::Num("First subsequent acid d6", "acid_die_one"),
            F::Num("Second subsequent acid d6", "acid_die_two"),
        ],
    );
    ui.form_defs(
        "magic_missile_allocate",
        "Allocate every missile before defenses or damage",
        &[
            F::Text("Magic Missile casting event ID", "missile_casting"),
            F::Area(
                "One target actor ID per missile, in order; first missile receives Edge",
                "missile_targets",
            ),
            F::Area(
                "Additional externally resolved Shield protection, one target actor ID per line (native active Shield is detected automatically)",
                "missile_shielded",
            ),
            F::Area(
                "External caster paths: one target ID | path per line (clear, obscured, solid or transparent_solid). Required for every distinct target of an external caster; self-cast spells use current scene paths.",
                "missile_source_paths",
            ),
            F::Check(
                "All targets are visible and can be designated; none has total concealment",
                "visible_targets",
            ),
            F::Check(
                "Applicable Shield effects were resolved for every target",
                "shield_status_resolved",
            ),
        ],
    );
    ui.form_defs(
        "shield_dismiss",
        "Dismiss this Shield source",
        &[
            F::Text("Own active Shield casting event ID", "shield_casting"),
            F::Check("Standard action available", "standard_available"),
            F::Check("Dismissal gesture available", "gesture_available"),
        ],
    );
    ui.form_defs(
        "record_move_action",
        "Record spent move action",
        &[F::Check(
            "One move action was resolved outside a native movement operation",
            "actual_move_action",
        )],
    );
    ui.form_defs(
        "lower_spell_resistance",
        "Lower own spell resistance",
        &[F::Check(
            "Standard action available to lower own spell resistance until next own turn",
            "standard_available",
        )],
    );
    if !d.class_play.combat.tactics.pending_restored_sr.is_empty() {
        ui.p("Pending restored-SR checks from actual turn start:");
        StatusList::from_items(
            d.class_play
                .combat
                .tactics
                .pending_restored_sr
                .iter()
                .map(|(casting, target)| format!("{casting} on {target}")),
        )
        .render_list(ui.out);
    }
    ui.form_defs(
        "restored_spell_resistance",
        "Resolve the single later SR chance",
        &[
            F::Text(
                "Ongoing casting first encountered while SR was lowered",
                "sr_casting",
            ),
            F::TextVal("Recipient actor ID", "target", "self"),
            F::Num(
                "Original caster's later SR-check d20 (not needed for SR-style immunity)",
                "restored_sr_die",
            ),
            F::Check(
                "External recipient's SR returned on its actual next turn (self uses native turn record)",
                "external_resistance_up",
            ),
        ],
    );
}

pub(super) fn render_casting_checks(out: &mut String, id: &str, d: &CharacterDraft) {
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    if d.class_play
        .scene
        .encounter
        .conditions
        .iter()
        .any(|condition| condition.target == "self" && condition.name == "deafened")
        || d.class_play
            .combat
            .tactics
            .next_cast_deafness_roll
            .is_some()
    {
        ui.details_intro(
            "Ordinary casting while deafened",
            "Verbal casting fails on percentile 1–20. A failed attempt spends its action, slots and preparation without creating an effect. Preview retains the roll; the next committed ordinary casting consumes it.",
            |ui| {
                if let Some(die) = d.class_play.combat.tactics.next_cast_deafness_roll {
                    ui.p(format!("Queued percentile: {die}."));
                } else {
                    ui.form_defs(
                        "cast_deafness_roll",
                        "Queue casting deafness roll",
                        &[F::Num("Deafness percentile (1–100)", "die")],
                    );
                }
            },
        );
    }
    ui.details_intro(
        "Grappled ordinary casting",
        "Only spells without somatic components and requiring at most one standard action are eligible. Required components must already be in hand. Concentration DC is 20 + effective spell level; Combat Casting applies.",
        |ui| {
            if let Some(check) = &d.class_play.combat.tactics.next_grappled_casting_check {
                ui.p(format!(
                    "Queued Concentration d20: {}; expend Repose focus on resolution: {}.",
                    check.die, check.spend_repose_focus
                ));
            } else {
                ui.form_defs(
                    "grappled_casting_check",
                    "Queue grapple casting check",
                    &[
                        F::Num("Grapple casting Concentration d20", "die"),
                        F::Check(
                            "Expend Repose mantle focus for +5 to this check; the focused passive +2 is not retained",
                            "spend_repose_focus",
                        ),
                        F::Check(
                            "Any required components are already in hand (or none are required)",
                            "components_in_hand",
                        ),
                    ],
                );
            }
        },
    );
    ui.details_intro(
        "Ordinary casting arcane failure roll",
        "Queue a percentile when the casting preview reports a positive armor/shield failure chance. A failed attempt spends casting resources and creates no effect. One-round casting uses its own completion roll.",
        |ui| {
            if let Some(die) = d.class_play.combat.tactics.next_cast_arcane_failure_roll {
                ui.p(format!("Queued percentile: {die}."));
            } else {
                ui.form_defs(
                    "cast_arcane_failure_roll",
                    "Queue ordinary arcane failure roll",
                    &[F::Num("Arcane failure percentile (1–100)", "die")],
                );
            }
        },
    );
}

pub(super) fn render_poison_exposures(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.class_play.combat.tactics.poison_exposures.is_empty() {
        return;
    }
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.details_intro(
        "Poison exposure stages",
        "Resolve initial Fortitude saves, then secondary saves one minute after exposure even when the initial save succeeded. Native profiles cover named contact or injury ability-damage poisons and Blue Whinnis / Drow Poison unconsciousness. For Bloodroot secondary damage, enter the Constitution d4 followed by the Wisdom d3; both components share one save. For a failed Blue Whinnis secondary save, enter one d3 for hours of unconsciousness. Drow Poison uses DC 13: initial failure causes unconsciousness until the one-minute secondary save; secondary failure uses two d4 for hours. Enter no effect dice for its initial stage. Temporary durations run from their actual stage onset, so late recording does not restart them. This temporary condition expires or ends when its poison is neutralized; unrelated unconsciousness remains independent.",
        |ui| {
            for (index, exposure) in d
                .class_play
                .combat
                .tactics
                .poison_exposures
                .iter()
                .enumerate()
            {
                let progress = d
                    .class_play
                    .combat
                    .tactics
                    .poison_progress
                    .get(&index)
                    .cloned()
                    .unwrap_or_default();
                ui.p(format!(
                    "Exposure {index}: {} on {}; initial resolved: {}; secondary resolved: {}; secondary due at encounter second {}.",
                    exposure.poison.name,
                    exposure.target,
                    progress.initial_resolved,
                    progress.secondary_resolved,
                    exposure.seconds.saturating_add(60)
                ));
                ui.details_form(
                    "Record a source-resolved temporary poison effect",
                    "Use only for an actual condition that remains now after resolving the toxin's saves, immunity and any earlier cures. This records the outcome; it does not resolve a poison stage. Do not enter HP damage, ability damage, drain or permanent effects here. Heal and Spelleater's Neutralize Poison can remove this linked temporary effect.",
                    FormSpec::new(
                        "poison_temporary_condition",
                        "Record linked temporary condition",
                    )
                    .hidden("exposure", index.to_string())
                    .select_values("Actual condition", "condition", POISON_CONDITIONS, None)
                    .defs(&[
                        F::Num("Actual remaining duration in seconds", "remaining_seconds"),
                        F::Text("Toxin rule locator and resolved outcome source", "source"),
                        F::Check(
                            "This condition actually remains now; saves, immunity and prior cures have been resolved",
                            "actual_effect",
                        ),
                    ]),
                );
                if !progress.secondary_resolved {
                    ui.form(
                        FormSpec::new("poison_ability_stage", "Resolve poison stage")
                            .number("Exposure index", "exposure", index.to_string())
                            .checked(
                                "Resolve secondary stage",
                                "secondary",
                                progress.initial_resolved,
                            )
                            .defs(&[
                                F::Num("Fortitude d20 (blank for immune targets)", "die"),
                                F::Text(
                                    "Individual damage or duration dice in printed effect order, separated by spaces (only on failed save)",
                                    "dice",
                                ),
                                F::NumVal(
                                    "Additional poison-only save modifier, not already included",
                                    "other_bonus",
                                    "0",
                                ),
                            ]),
                    );
                }
            }
        },
    );
}
