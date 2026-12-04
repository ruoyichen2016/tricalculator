//! Psionic reserve, negative-level power losses, and Lurk augment forms.
use crate::form_spec::{FieldBuilder, FieldDef as F, FormCtx, FormSpec, SelectOption};
use pcgen_engine::CharacterDraft;

const TARGET_ALIGNMENTS: &[(&str, &str)] =
    &[("good", "Good"), ("evil", "Evil"), ("neutral", "Neutral")];
const PLANAR_ALIGNMENTS: &[(&str, &str)] =
    &[("good", "Good creatures"), ("evil", "Evil creatures")];
const ALIGNED_ATTACK_OPTIONS: &[(&str, &str)] =
    &[("", "Do not select"), ("good", "Good"), ("evil", "Evil")];
const LURK_ABILITIES: &[(&str, &str)] = &[("INT", "Intelligence"), ("WIS", "Wisdom")];
const MANTLE_ELEMENTS: &[(&str, &str)] = &[
    ("", "No Elements mantle"),
    ("air", "Air"),
    ("earth", "Earth"),
    ("fire", "Fire"),
    ("water", "Water"),
];
const FATE_MANTLE_CLASSES: &[(&str, &str)] = &[
    ("", "Do not expend"),
    ("Ardent", "Ardent Fate mantle"),
    ("Divine Mind", "Divine Mind Fate mantle"),
];
const PSIONIC_CLASSES: &[&str] = &[
    "Psion",
    "Psychic Warrior",
    "Wilder",
    "Soulknife",
    "Lurk",
    "Ardent",
    "Divine Mind",
    "Erudite",
];

pub(super) fn render_psionic_negative_levels(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.class_play.psionics.power_manifester_resources.is_empty()
        && d.class_play.psionics.lurk_powers.is_empty()
        && d.ardent_powers.is_empty()
        && d.divine_mind_powers.is_empty()
        && d.class_play.psionics.psionic_level_losses.is_empty()
    {
        return;
    }
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.details_intro(
        "Psionic negative-level power losses",
        "Current native timed drain consumes ordered highest-level accessible power choices. Expiry restores access without returning lost PP.",
        |ui| {
            if !d.class_play.psionics.lurk_powers.is_empty() {
                ui.form_defs(
                    "lurk_power_cost",
                    "Record learned power cost",
                    &[
                        F::Text("Actually learned Lurk power name", "power_name"),
                        F::Num("Printed base PP cost", "base_pp_cost"),
                        F::Text("Primary cost source", "source"),
                    ],
                );
            }
            if !d.divine_mind_powers.is_empty() {
                ui.form_defs(
                    "divine_mind_power_cost",
                    "Record learned mantle power cost",
                    &[
                        F::Text("Actually learned Divine Mind power ID", "power_name"),
                        F::Num("Printed base PP cost", "base_pp_cost"),
                        F::Text("Primary cost source", "source"),
                    ],
                );
            }
            ui.form_defs(
                "psionic_drain_choices",
                "Record power-loss choices",
                &[
                    F::Text(
                        "Target ID (self for a sole Lurk, Ardent or Divine Mind track)",
                        "target",
                    ),
                    F::Text(
                        "Ordered power resource IDs (space separated); self Lurk names or mantle power IDs (semicolon separated)",
                        "power_loss_resources",
                    ),
                    F::Text("Choice source", "source"),
                ],
            );
            ui.status_items(
                d.class_play
                    .psionics
                    .lurk_powers
                    .values()
                    .filter(|known| known.class_level <= d.level_in_class("Lurk"))
                    .map(|known| {
                        let unavailable =
                            d.class_play.psionics.psionic_level_losses.iter().any(|loss| {
                                loss.target == "self"
                                    && loss.resource == known.power
                                    && loss.ended.is_none()
                                    && loss.expires > d.class_play.scene.encounter.seconds
                            });
                        format!(
                            "Learned Lurk power {}: {}. Learning history retained.",
                            known.power,
                            if unavailable {
                                "temporarily inaccessible through recorded negative-level loss"
                            } else {
                                "no recorded negative-level access block; other manifestation prerequisites still apply"
                            }
                        )
                    }),
            );
            ui.status_items(d.class_play.psionics.psionic_level_losses.iter().map(|loss| {
                format!(
                    "{}: power resource {}, level {}, {} PP lost, expiration {}. Source: {}. Choice: {}. End reason: {}",
                    loss.target,
                    loss.resource,
                    loss.power_level,
                    loss.points_lost,
                    loss.expires,
                    loss.source,
                    loss.choice_source,
                    loss.ended
                        .as_deref()
                        .unwrap_or("Timed access block until expiration")
                )
            }));
        },
    );
}

pub(super) fn render_lurk_early(out: &mut String, id: &str, d: &CharacterDraft) {
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    render_lurk_stygian(&mut ui, d);
    render_lurk_power_drain(&mut ui, d);
}

fn render_lurk_stygian(ui: &mut FormCtx, d: &CharacterDraft) {
    if d.level_in_class("Lurk") < 12 && d.class_play.psionics.lurk_stygian.is_none() {
        return;
    }
    ui.details_intro(
        "Lurk Stygian Weapon",
        "Complete Psionic pp.15–16, 101–102. Standalone or combined augment; effective selection level 14. Resistance handling is externally resolved with a source.",
        |ui| {
            ui.form_defs(
                "lurk_stygian_activate",
                "Activate Stygian Weapon",
                &[
                    F::NumVal(
                        "Duration enhancement PP (complete groups of four)",
                        "stygian_points",
                        "0",
                    ),
                    F::Text("Activation source", "source"),
                ],
            );
            if let Some(pending) = &d.class_play.psionics.lurk_stygian {
                ui.p(format!(
                    "Pending through second {}; {} PP paid. Source: {}",
                    pending.expires, pending.power_points, pending.source
                ));
                ui.form_defs(
                    "lurk_stygian_resistance",
                    "Calculate and record resistance check",
                    &[
                        F::Text("Actual target ID", "target"),
                        F::Num("Actual negative-level d4", "stygian_die"),
                        F::NumVal("Actual current target power resistance", "actual_pr", "0"),
                        F::Num("Actual resistance d20", "pr_die"),
                        F::Check(
                            "Campaign ruling applies the referenced power resistance rule using native Lurk ML",
                            "stygian_reference_policy",
                        ),
                        F::Text("Actual PR and campaign ruling source", "source"),
                    ],
                );
                ui.form_defs(
                    "lurk_stygian_prepare",
                    "Record impact evidence",
                    &[
                        F::Text("Actual target ID", "target"),
                        F::Num("Actual negative-level d4", "stygian_die"),
                        F::Check(
                            "Actual source-resolved resistance permits this effect",
                            "stygian_resistance_passed",
                        ),
                        F::Text(
                            "Resistance and roll source (including any Ex/power cross-reference ruling)",
                            "source",
                        ),
                    ],
                );
                ui.form_defs(
                    "lurk_stygian_end",
                    "End without refund",
                    &[F::Text("Reason/source", "source")],
                );
            }
        },
    );
}

fn render_lurk_power_drain(ui: &mut FormCtx, d: &CharacterDraft) {
    if d.level_in_class("Lurk") < 9
        && d.class_play.psionics.lurk_power_drain.is_none()
        && d.class_play.psionics.lurk_drained_points.is_empty()
    {
        return;
    }
    ui.details_intro(
        "Lurk Power Drain",
        "Complete Psionic pp.15–16. Standalone or combined activation; melee weapon delivery. Record current target PP through the external psionic evidence form, including zero.",
        |ui| {
            ui.form_defs(
                "lurk_power_drain_activate",
                "Activate Power Drain",
                &[
                    F::Check(
                        "Greater Power Drain (effective selection level 20)",
                        "greater_drain",
                    ),
                    F::Text("Activation source", "source"),
                ],
            );
            if let Some(pending) = &d.class_play.psionics.lurk_power_drain {
                ui.p(format!(
                    "Pending greater {} through second {}. Source: {}",
                    pending.greater, pending.expires, pending.source
                ));
                ui.form_defs(
                    "lurk_power_drain_end",
                    "End pending Power Drain",
                    &[F::Text("Reason/source", "source")],
                );
            }
            ui.status_items(d.class_play.psionics.lurk_point_payments.iter().map(|payment| {
                format!(
                    "Second {}, turn {:?}: {} temporary PP and {} ordinary PP paid. Purpose/source: {}",
                    payment.seconds,
                    payment.turn,
                    payment.temporary_paid,
                    payment.ordinary_paid,
                    payment.purpose
                )
            }));
            ui.status_items(d.class_play.psionics.lurk_drained_points.iter().map(|pool| {
                format!(
                    "Target {}: drained {}, remaining {}, usable only during own turn {}; expires at its end. Source: {}",
                    pool.target, pool.drained, pool.remaining, pool.usable_turn, pool.source
                )
            }));
        },
    );
}

pub(super) fn render_lurk_augments(out: &mut String, id: &str, d: &CharacterDraft) {
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    render_lurk_weapon_augments(&mut ui, d);
    render_lurk_focus_and_status(&mut ui, d);
    render_lurk_combined_augments(&mut ui, d);
    render_lurk_mental_and_solid(&mut ui, d);
}

fn render_lurk_weapon_augments(ui: &mut FormCtx, d: &CharacterDraft) {
    if let Some(augment) = &d.class_play.psionics.lurk_aligned_attack {
        ui.details_form(
            "Pending Lurk Aligned Attack",
            &format!(
                "Aspect {}; owner alignment at activation {}; expires at second {}; activation turn {:?}. Source: {}",
                augment.alignment,
                augment.owner_alignment,
                augment.expires,
                augment.activated_turn,
                augment.source
            ),
            FormSpec::new("lurk_aligned_end", "End without refund")
                .text("Actual reason the pending effect ends", "lurk_reason", ""),
        );
    }
    if d.level_in_class("Lurk") >= 11 || d.class_play.psionics.lurk_ghost_touch.is_some() {
        ui.details_intro(
            "Lurk Ghost Touch augment",
            "One swift action and daily augment use, no PP. The next supported melee weapon attack gains ghost touch. Concealment and precision/critical immunity remain separate; no weapon enhancement or unrelated DR bypass is granted.",
            |ui| {
                if let Some(augment) = &d.class_play.psionics.lurk_ghost_touch {
                    ui.p(format!(
                        "Pending through second {}; activation turn {:?}. Source: {}",
                        augment.expires, augment.activated_turn, augment.source
                    ));
                    ui.form_defs(
                        "lurk_ghost_end",
                        "End without refund",
                        &[F::Text("Actual reason the pending augment ends", "lurk_reason")],
                    );
                }
                ui.form_defs(
                    "lurk_ghost_activate",
                    "Activate Ghost Touch",
                    &[F::Text("Actual Ghost Touch activation source", "lurk_source")],
                );
            },
        );
    }
    for (name, action, pending) in [
        (
            "Sneak Attack Undead",
            "lurk_undead_end",
            d.class_play
                .psionics
                .lurk_sneak_undead
                .as_ref()
                .map(|a| (a.expires, a.activated_turn, a.source.as_str())),
        ),
        (
            "Sneak Attack Constructs",
            "lurk_constructs_end",
            d.class_play
                .psionics
                .lurk_sneak_constructs
                .as_ref()
                .map(|a| (a.expires, a.activated_turn, a.source.as_str())),
        ),
    ] {
        if let Some((expires, turn, source)) = pending {
            ui.details_form(
                format!("Lurk {name}"),
                &format!(
                    "Recorded expiry {expires}, activation turn {turn:?}. Expired effects grant no benefit. Source: {source}"
                ),
                FormSpec::new(action, "End without refund").text(
                    "Actual reason this precision exception ends",
                    "lurk_reason",
                    "",
                ),
            );
        }
    }
    if let Some(augment) = &d.class_play.psionics.lurk_ignore_concealment {
        ui.details("Lurk Ignore Concealment", |ui| {
            ui.p(format!(
                "Expiry {}, activation turn {:?}; expired records provide no benefit. Source: {}",
                augment.expires, augment.activated_turn, augment.source
            ));
            ui.p("Native visual miss chance is ignored on the next melee weapon attack. Nonvisual wards, incorporeality and Sneak Attack concealment restrictions remain.");
            ui.form_defs(
                "lurk_ignore_concealment_end",
                "End without refund",
                &[F::Text("Actual reason this augment ends", "lurk_reason")],
            );
        });
    }
    if d.level_in_class("Lurk") >= 8 || d.class_play.psionics.lurk_deceptive_strike.is_some() {
        ui.details_intro(
            "Lurk Deceptive Strike",
            "Record current defenses before the attack. Uncanny Dodge requires Lurk level at least four higher than the target's effective Rogue level. This augment grants no automatic hit or precision dice.",
            |ui| {
                if let Some(a) = &d.class_play.psionics.lurk_deceptive_strike {
                    ui.p(format!(
                        "Expiry {}, activation turn {:?}. Source: {}",
                        a.expires, a.activated_turn, a.source
                    ));
                    ui.form_defs(
                        "lurk_deceptive_end",
                        "End without refund",
                        &[F::Text("Actual reason this augment ends", "lurk_reason")],
                    );
                }
                ui.form_defs(
                    "lurk_deceptive_defense",
                    "Record current defenses without attacking",
                    &[
                        F::Text("Target actor ID", "target"),
                        F::NumVal("Dodge bonus included in current normal AC", "included_dodge", "0"),
                        F::Check("Target has Uncanny Dodge", "uncanny_dodge"),
                        F::NumVal(
                            "Effective Rogue level (zero without Uncanny Dodge)",
                            "effective_rogue_level",
                            "0",
                        ),
                        F::Text("Current target defense source", "source"),
                    ],
                );
            },
        );
    }
    if let Some(a) = &d.class_play.psionics.lurk_planar_attack {
        ui.details("Lurk Planar Attack", |ui| {
            ui.p(format!(
                "Selected {} creatures; {} PP; expiry {}. Source: {}",
                a.alignment, a.power_points, a.expires, a.source
            ));
            ui.p("Record current target alignment and one result per extra d6 before delivery. A matching target requires two dice plus one per PP; a nonmatching target requires no dice. A miss consumes the effect.");
            ui.form_defs(
                "lurk_planar_roll",
                "Record Planar Attack target and dice",
                &[
                    F::Text("Target actor ID", "target"),
                    F::Sel(
                        "Actual target moral alignment",
                        "target_alignment",
                        TARGET_ALIGNMENTS,
                    ),
                    F::Text(
                        "Planar Attack d6 results, space separated (blank for nonmatching target)",
                        "planar_dice",
                    ),
                    F::Text("Current target alignment and roll source", "source"),
                ],
            );
            ui.form_defs(
                "lurk_planar_end",
                "End without refund",
                &[F::Text("Actual reason this augment ends", "lurk_reason")],
            );
        });
    }
}

fn render_lurk_focus_and_status(ui: &mut FormCtx, d: &CharacterDraft) {
    if let Some(a) = &d.class_play.psionics.lurk_unfocusing {
        ui.details("Lurk Unfocusing Strike", |ui| {
            ui.p(format!(
                "{} PP paid; expiry {}. Source: {}",
                a.power_points, a.expires, a.source
            ));
            ui.p("Prepare current target focus evidence and an actual Will d20. The next supported melee hit resolves DC 10 + current Intelligence modifier + one per two PP. Ranged Lurk Augment does not include this ability.");
            ui.form_defs(
                "lurk_unfocusing_prepare",
                "Prepare Unfocusing Strike evidence",
                &[
                    F::Text("Target actor ID", "target"),
                    F::Num("Actual target Will d20", "will_die"),
                    F::Check("Target actually has psionic focus", "target_focused"),
                    F::Text("Current focus evidence and die source", "source"),
                ],
            );
            ui.form_defs(
                "lurk_unfocusing_end",
                "End without refund",
                &[F::Text("Actual reason this augment ends", "lurk_reason")],
            );
        });
    }
    if d.level_in_class("Lurk") > 0 || !d.class_play.psionics.external_psionic_focus.is_empty() {
        ui.details_intro(
            "External psionic reserve and focus evidence",
            "Reconcile actual external state before Unfocusing Strike. This does not grant PP, a native meditation or an action. A recorded lost focus requires an actually resolved new acquisition.",
            |ui| {
                ui.status_items(
                    d.class_play
                        .psionics
                        .external_psionic_focus
                        .iter()
                        .map(|(target, record)| {
                            format!(
                                "{target}: focus {}, actual PP {:?}, second {}. Source: {}",
                                record.focused, record.available, record.seconds, record.source
                            )
                        }),
                );
                ui.form_defs(
                    "external_psionic_focus",
                    "Reconcile actual external psionic state",
                    &[
                        F::Text("External target actor ID", "target"),
                        F::NumVal("Actual current remaining PP", "actual_pp", "0"),
                        F::Check("Actor actually has psionic focus", "actual_focus"),
                        F::Check(
                            "A new actual focus acquisition after prior loss was resolved externally",
                            "actual_acquisition",
                        ),
                        F::Text(
                            "Current reserve/focus evidence and acquisition source",
                            "source",
                        ),
                    ],
                );
            },
        );
    }
    if let Some(a) = &d.class_play.psionics.lurk_stunning {
        ui.details("Lurk Stunning Attack", |ui| {
            ui.p(format!(
                "{} PP paid; expiry {}. Source: {}",
                a.power_points, a.expires, a.source
            ));
            ui.p("Next melee hit: Fortitude DC 10 + Intelligence modifier + one per two PP, or stunned for one round. Dire Stun, when acquired with its prerequisite, adds two to DC and one round to duration. This is distinct from Stunning Fist.");
            ui.form_defs(
                "lurk_stunning_prepare",
                "Prepare Stunning Attack save",
                &[
                    F::Text("Target actor ID", "target"),
                    F::Num("Actual target Fortitude d20", "fort_die"),
                    F::Text("Current save evidence source", "source"),
                ],
            );
            ui.form_defs(
                "lurk_stunning_end",
                "End without refund",
                &[F::Text("Actual reason this augment ends", "lurk_reason")],
            );
        });
    }
    if !d.class_play.psionics.synaptic_blocks.is_empty() {
        ui.details_intro(
            "Synaptic Disconnect target effects",
            "Active effects block hooked spell, power, spell-like and psi-like activations. They do not suppress existing effects or supernatural abilities. Expired source records remain as history.",
            |ui| {
                let current_turn = d
                    .class_play
                    .combat
                    .tactics
                    .reactive_actions
                    .as_ref()
                    .map(|turn| turn.turn);
                ui.status_items(d.class_play.psionics.synaptic_blocks.iter().map(|effect| {
                    let active =
                        effect.active(d.class_play.scene.encounter.seconds, current_turn);
                    format!(
                        "{}: {}; ends before own turn {:?}, fallback second {}. Source: {}",
                        effect.target,
                        if active { "Active" } else { "Expired" },
                        effect.ends_on_turn,
                        effect.expires,
                        effect.source
                    )
                }));
            },
        );
    }
    if let Some(a) = &d.class_play.psionics.lurk_synaptic {
        ui.details("Lurk Synaptic Disconnect", |ui| {
            ui.p(format!(
                "{} PP paid; expiry {}. Source: {}",
                a.power_points, a.expires, a.source
            ));
            ui.p("Failed Will blocks new spells, powers, spell-like and psi-like abilities for one round; supernatural abilities remain separate.");
            ui.form_defs(
                "lurk_synaptic_prepare",
                "Prepare Synaptic Disconnect save",
                &[
                    F::Text("Target actor ID", "target"),
                    F::Num("Actual target Will d20", "will_die"),
                    F::Text("Current save source", "source"),
                ],
            );
            ui.form_defs(
                "lurk_synaptic_end",
                "End pending activation without refund",
                &[F::Text("Actual reason the pending augment ends", "lurk_reason")],
            );
        });
    }
}

fn render_lurk_combined_augments(ui: &mut FormCtx, d: &CharacterDraft) {
    let lurk = d.level_in_class("Lurk");
    if lurk == 0 {
        return;
    }
    if let Some(augment) = &d.class_play.psionics.lurk_extra_sneak {
        ui.details("Lurk Additional Sneak Attack", |ui| {
            ui.p(format!(
                "Recorded +{}d6; {} PP paid; expires at second {}, activation turn {:?}. Expired records provide no dice. Source: {}",
                augment.dice,
                augment.power_points,
                augment.expires,
                augment.activated_turn,
                augment.source
            ));
            ui.p("Queue combined Sneak Attack dice after activation. Augment dice do not require focus; class Psionic Sneak Attack dice do. Native melee weapon delivery requires a qualifying precision attack.");
            ui.form_defs(
                "lurk_extra_sneak_end",
                "End without refund",
                &[F::Text("Actual reason the pending augment ends", "lurk_reason")],
            );
        });
    }
    ui.details_form(
        "Lurk combined augment activation",
        "Select distinct implemented augments: at most two from Lurk 10, three from Lurk 18. One swift action pays one daily use per selection and the combined PP cost. All share the next attack. Lurk Augment, Ranged supports the implemented weapon augments within 30 feet, including precision exceptions and Deceptive Strike. Ranged precision still requires denied Dexterity and normal precision eligibility; flanking alone does not qualify. Lurk Master raises only the selectable augment level by two; Lurk Augment, Extra adds three daily uses. Actual class level still controls simultaneous selections, PP spending and effect scaling. The native activation checks selected feat eligibility.",
        FormSpec::new("lurk_augments_activate", "Activate selected augments").defs(&[
            F::Check("Include Synaptic Disconnect (Lurk 17)", "select_synaptic"),
            F::NumVal("Synaptic Disconnect PP (complete pairs)", "synaptic_points", "0"),
            F::Check(
                "Include Stunning Attack (Lurk 3, melee only)",
                "select_lurk_stunning",
            ),
            F::NumVal("Stunning Attack PP (complete pairs)", "stunning_points", "0"),
            F::Check(
                "Include Stygian Weapon (effective selection level 14, melee only)",
                "select_stygian",
            ),
            F::NumVal(
                "Stygian Weapon enhancement PP (complete groups of four)",
                "combined_stygian_points",
                "0",
            ),
            F::Check(
                "Include Power Drain (effective selection level 11, melee only)",
                "select_power_drain",
            ),
            F::Check(
                "Use Greater Power Drain instead (effective selection level 20)",
                "select_greater_drain",
            ),
            F::Check(
                "Include Unfocusing Strike (Lurk 1, melee only)",
                "select_unfocusing",
            ),
            F::NumVal(
                "Unfocusing Strike PP (complete pairs)",
                "unfocusing_points",
                "0",
            ),
            F::CheckVal(
                "Include Additional Sneak Attack (Lurk 1)",
                "select_extra_sneak",
                lurk < 3,
            ),
            F::NumVal(
                "Additional Sneak Attack PP (complete pairs)",
                "extra_sneak_points",
                "0",
            ),
            F::CheckVal("Include Solid Strike (Lurk 3)", "select_solid", lurk >= 3),
            F::CheckVal("Include Mental Assault", "select_mental", lurk >= 10),
            F::Check("Include Sneak Attack Undead (Lurk 8)", "select_undead"),
            F::Check(
                "Include Sneak Attack Constructs (Lurk 14)",
                "select_constructs",
            ),
            F::Check("Include Ghost Touch (Lurk 11)", "select_ghost"),
            F::Check(
                "Include Ignore Concealment (Lurk 5)",
                "select_ignore_concealment",
            ),
            F::Check("Include Deceptive Strike (Lurk 8)", "select_deceptive"),
            F::Check("Include Planar Attack (Lurk 17)", "select_planar"),
            F::NumVal("Planar Attack PP", "planar_points", "0"),
            F::Sel(
                "Planar Attack affects",
                "planar_alignment",
                PLANAR_ALIGNMENTS,
            ),
            F::Sel(
                "Optional Aligned Attack (Lurk 11)",
                "aligned_attack",
                ALIGNED_ATTACK_OPTIONS,
            ),
            F::NumVal("Solid Strike PP", "solid_points", "0"),
            F::NumVal("Mental Assault PP (complete pairs)", "mental_points", "0"),
            F::Sel("Mental Assault ability", "lurk_ability", LURK_ABILITIES),
            F::Text("Actual combined activation source", "lurk_source"),
        ]),
    );
}

fn render_lurk_mental_and_solid(ui: &mut FormCtx, d: &CharacterDraft) {
    if d.level_in_class("Lurk") >= 5 || d.class_play.psionics.lurk_mental_assault.is_some() {
        ui.details_intro(
            "Lurk Mental Assault",
            "Choose Intelligence or Wisdom damage now. One swift action and daily augment use; two ability damage plus one per two actual PP. A miss or one-round expiration wastes the effect. Native melee weapon delivery is supported.",
            |ui| {
                if let Some(augment) = &d.class_play.psionics.lurk_mental_assault {
                    ui.p(format!(
                        "Pending {} {} damage; {} PP paid; expires at second {}. Source: {}",
                        augment.damage,
                        augment.ability,
                        augment.power_points,
                        augment.expires,
                        augment.source
                    ));
                    ui.form_defs(
                        "lurk_mental_end",
                        "End without refund",
                        &[F::Text("Actual reason this effect ends", "lurk_reason")],
                    );
                }
                ui.form_defs(
                    "lurk_mental_activate",
                    "Activate Mental Assault",
                    &[
                        F::Sel("Ability damaged", "lurk_ability", LURK_ABILITIES),
                        F::NumVal(
                            "Actual PP to spend (complete pairs, zero permitted)",
                            "lurk_points",
                            "0",
                        ),
                        F::Text("Actual activation source", "lurk_source"),
                    ],
                );
            },
        );
    }
    if d.level_in_class("Lurk") > 0 || !d.class_play.psionics.lurk_powers.is_empty() {
        ui.details_intro(
            "Lurk powers learned by level",
            "Choose one power at each acquired Lurk level. Earlier learning requires sourced Intelligence from that acquisition; listing a power does not execute its effect.",
            |ui| {
                ui.status_items(d.class_play.psionics.lurk_powers.iter().map(|(slot, record)| {
                    format!(
                        "Lurk {slot} / character {}: {} (level {}), Intelligence {}. Source: {}",
                        record.character_level,
                        record.power,
                        record.power_level,
                        record.intelligence,
                        record.source
                    )
                }));
                let power_opts = pcgen_core::lurk::power_catalog()
                    .map(|(name, level)| SelectOption::new(name, format!("{name} (level {level})")));
                ui.form(
                    FormSpec::new("lurk_power_learn", "Learn Lurk power")
                        .number("Acquired Lurk learning level", "lurk_learning_level", "")
                        .select("Printed Lurk power", "lurk_power", power_opts)
                        .defs(&[
                            F::Num("Intelligence at acquisition", "lurk_learning_intelligence"),
                            F::Text(
                                "Actual acquisition and Intelligence source",
                                "lurk_learning_source",
                            ),
                            F::Check(
                                "For an earlier level, I confirm this acquisition-time Intelligence",
                                "lurk_historical_confirmed",
                            ),
                        ]),
                );
            },
        );
    }
    if d.level_in_class("Lurk") >= 3 || d.class_play.psionics.lurk_solid_strike.is_some() {
        ui.details_intro(
            "Lurk Solid Strike",
            "One swift action and daily augment use; +2 flat melee damage, plus one per actual PP spent. The next attack or one-round expiration consumes the benefit. No focus is spent directly; spending the last PP can end focus.",
            |ui| {
                ui.p(format!(
                    "Augment uses spent today: {}.",
                    d.class_play
                        .scene
                        .resources
                        .daily
                        .get("lurk_augments")
                        .copied()
                        .unwrap_or(0)
                ));
                if let Some(augment) = &d.class_play.psionics.lurk_solid_strike {
                    ui.p(format!(
                        "Pending +{} damage; {} PP spent; expires at second {}. Source: {}",
                        augment.damage, augment.power_points, augment.expires, augment.source
                    ));
                    ui.form_defs(
                        "lurk_solid_end",
                        "End without refund",
                        &[F::Text(
                            "Actual reason for ending the pending effect",
                            "lurk_reason",
                        )],
                    );
                }
                ui.form_defs(
                    "lurk_solid_activate",
                    "Activate Solid Strike",
                    &[
                        F::NumVal("Actual PP to spend (zero permitted)", "lurk_points", "0"),
                        F::Text("Activation source", "lurk_source"),
                    ],
                );
            },
        );
    }
}

pub(super) fn render_psionic_reserve(out: &mut String, id: &str, d: &CharacterDraft) {
    let has_psionics = d.class_play.psionics.psionic_reserve.is_some()
        || d.class_play.psionics.psionic_focus.is_some()
        || d.class_levels().iter().any(|c| {
            PSIONIC_CLASSES
                .iter()
                .any(|p| c.class_id.eq_ignore_ascii_case(p))
        })
        || d.abilities
            .iter()
            .any(|(_, f)| f.contains("Talent") || f.contains("Psionic"));
    if !has_psionics {
        return;
    }
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.details("Actual psionic reserve and focus", |ui| {
        if let Some(reserve) = &d.class_play.psionics.psionic_reserve {
            ui.p(format!(
                "Actual shared reserve: {} power points, recorded at {}. {}",
                reserve.available, reserve.seconds, reserve.source
            ));
        }
        ui.p(format!(
            "Native psionic focus recorded: {}.",
            d.class_play.psionics.psionic_focus.is_some()
        ));
        if let Some(focus) = &d.class_play.psionics.psionic_focus {
            ui.p(format!(
                "Elements mantle choice for this focus: {:?}.",
                focus.element
            ));
        }
        ui.form_defs(
            "psionic_reserve_record",
            "Record actual remaining reserve",
            &[
                F::NumVal("Actual remaining shared power points", "available", "0"),
                F::Text(
                    "Actual reserve and prior spending/recovery evidence",
                    "source",
                ),
                F::Check(
                    "These power points actually remain; no recovery is requested",
                    "actual_reserve",
                ),
            ],
        );
        ui.form(
            FormSpec::new("psionic_focus_gain", "Attempt psionic focus")
                .defs(&[
                    F::Sel(
                        "Elements mantle alignment at focus gain",
                        "mantle_element",
                        MANTLE_ELEMENTS,
                    ),
                    F::Num("Concentration d20", "die"),
                    F::Text(
                        "Actual provoking meditation and distraction source",
                        "source",
                    ),
                    F::Check(
                        "Actual opportunity attacks and distractions are resolved and the full-round action is available",
                        "actual_context",
                    ),
                    F::Sel(
                        "Optional pre-roll Fate granted ability",
                        "fate_mantle_class",
                        FATE_MANTLE_CLASSES,
                    ),
                ])
                .footer("Requires an existing actual focus to spend and the current campaign day. Success creates a new focus; failure still spends the old focus and daily use. Clear any pending Repose declaration first."),
        );
    });
}
