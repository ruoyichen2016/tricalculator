//! Spellthief Dragon 344/353 substitution and transferred spell energy forms.
use crate::form_spec::{
    FieldBuilder, FieldDef as F, FormCtx, FormSpec, SelectOption, StatusList, ABILITIES,
};
use crate::ui::escape;
use pcgen_core::spelltheft::{SpellskillPair, SpellthiefSubstitution};
use pcgen_engine::CharacterDraft;
use std::fmt::Write;

const PRECISION_SOURCES: &[(&str, &str)] = &[
    ("sneak_attack", "Sneak Attack"),
    ("sudden_strike", "Sudden Strike"),
    ("skirmish", "Skirmish"),
];
const SPELLSKILL_PAIRS: &[(SpellskillPair, &str)] = &[
    (SpellskillPair::Stealth, "stealth"),
    (SpellskillPair::Mechanisms, "mechanisms"),
    (SpellskillPair::Observation, "observation"),
    (SpellskillPair::Acrobatics, "acrobatics"),
];
const SPELLSKILL_ACTIONS: &[(&str, &str)] = &[
    ("externally_resolved", "Already resolved separately"),
    ("free", "Free action"),
    ("swift", "Swift action"),
    ("immediate", "Immediate action"),
    ("move", "Move action"),
    ("standard", "Standard action"),
    ("full_round", "Full-round action"),
];
const SPELLEATER_REMEDIES: &[(&str, &str)] = &[
    ("neutralize_poison", "Neutralize current poison"),
    ("remove_disease", "Remove diseases"),
];

pub(super) fn render_variants(out: &mut String, id: &str, d: &CharacterDraft) {
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    render_eldritch_erosion_and_transfers(&mut ui, d);
    render_trickster_and_hamper(&mut ui, d);
    render_spellskill(&mut ui, d);
    render_cursed_blow(&mut ui, d);
    render_spelleater(&mut ui, d);
}

fn render_eldritch_erosion_and_transfers(ui: &mut FormCtx, d: &CharacterDraft) {
    if d.level_in_class("Spellthief") > 0
        || d.level_in_class("Rogue") > 0
        || d.level_in_class("Ninja") > 0
        || d.level_in_class("Scout") > 0
        || !d
            .class_play
            .martial_stealth
            .eldritch_erosion_effects
            .is_empty()
    {
        ui.details_wrap(
            "Dragon 344: Eldritch Erosion",
            "Requires the acquired Dragon 344 feat and a queued qualifying precision attack. Sacrifice two remaining damage dice from the chosen ability and retain at least one. A successful attack reduces spell resistance by 5, minimum 1, for one minute. Further applications refresh the duration. This is separate from the Complete Scoundrel version.",
            "Payments mixing different precision abilities, ranged delivery and overlapping SR theft still require separate resolution.",
            |ui| {
                if let Some(declaration) = &d.class_play.martial_stealth.eldritch_erosion_attack {
                    ui.p(format!(
                        "Declared against {} at second {}, using {:?}. {}",
                        declaration.target,
                        declaration.declared,
                        declaration.precision,
                        declaration.source
                    ));
                    ui.action("eldritch_erosion_clear", "Clear pending Eldritch Erosion");
                } else {
                    ui.form_defs(
                        "eldritch_erosion_queue",
                        "Declare Eldritch Erosion",
                        &[
                            F::Text("Precision attack target actor ID", "target"),
                            F::Sel("Damage dice to sacrifice", "precision", PRECISION_SOURCES),
                            F::Text("Actual attack declaration source", "source"),
                            F::Check("Declare before rolling the actual attack", "before_attack_roll"),
                        ],
                    );
                }
                ui.status_items(
                    d.class_play
                        .martial_stealth
                        .eldritch_erosion_effects
                        .iter()
                        .filter(|(_, effect)| effect.expires > d.class_play.scene.encounter.seconds)
                        .map(|(target, effect)| {
                            format!(
                                "{target}: spell resistance -5, minimum 1; {} seconds remain. Forgone {:?} dice {:?}. {}",
                                effect.expires - d.class_play.scene.encounter.seconds,
                                effect.precision,
                                effect.forgone_dice,
                                effect.source
                            )
                        }),
                );
            },
        );
    }
    if !d
        .class_play
        .combat
        .tactics
        .transferred_casting_levels
        .is_empty()
    {
        ui.details("Transferred spell energy: casting levels", |ui| {
            for (casting, record) in &d.class_play.combat.tactics.transferred_casting_levels {
                ui.p(format!(
                    "{casting}: {} from {}, original caster level {}. {} used {} at second {}: casting baseline {}, final caster level {}. Converted to an own spell: {}.",
                    record.donor_spell,
                    record.owner,
                    record.donor_caster_level,
                    record.actor,
                    record.resource,
                    record.seconds,
                    record.base_caster_level,
                    record.effective_caster_level,
                    record.converted_own_spell
                ));
                if let Some(hamper) = &record.hamper_magic {
                    ui.p(format!(
                        "Hamper Magic at casting: caster level -{}, expires at {}. {}",
                        hamper.caster_level_reduction, hamper.expires, hamper.adjudication
                    ));
                }
            }
        });
    }
}

fn render_trickster_and_hamper(ui: &mut FormCtx, d: &CharacterDraft) {
    if d.level_in_class("Spellthief") > 0 {
        ui.details_intro(
            "Spellthief magazine sources and implementation boundaries",
            "Magazine substitutions are optional replacements, not automatic errata. Source inclusion does not establish complete execution. Dragon 344 ambush feats remain separately selected feats with their own prerequisites and costs.",
            |ui| {
                for definition in pcgen_core::spelltheft::dragon_353_substitutions() {
                    let pages = definition
                        .printed_pages
                        .iter()
                        .map(u32::to_string)
                        .collect::<Vec<_>>()
                        .join(", ");
                    let selected = d.spellthief_substitutions.contains(&definition.option);
                    ui.details(
                        format!(
                            "{}: {}",
                            definition.option.name(),
                            if selected { "Selected" } else { "Not selected" }
                        ),
                        |ui| {
                            let _ = write!(
                                ui.out,
                                r#"<p><a href="{}">Dragon #{}, {} — {}, printed pages {}</a></p>"#,
                                escape(&definition.source_url),
                                definition.source_issue,
                                escape(&definition.source_title),
                                escape(&definition.source_author),
                                escape(&pages),
                            );
                            ui.p(format!(
                                "Replacement level: {}. {}",
                                definition.selection_level,
                                if selected {
                                    "This selection remains subject to its acquisition and compatibility rules."
                                } else {
                                    "Reaching this level does not select the substitution."
                                }
                            ));
                            ui.p(&definition.rule_summary);
                            ui.p("Replaced features:");
                            StatusList::from_items(definition.replaced_rules.iter().cloned())
                                .render_list(ui.out);
                            ui.p("Implementation boundaries and unresolved source wording:");
                            StatusList::from_items(definition.unresolved_rules.iter().cloned())
                                .render_list(ui.out);
                        },
                    );
                }
            },
        );
        ui.details("Dragon 353: Trickster", |ui| {
            if d.spellthief_substitutions
                .contains(&SpellthiefSubstitution::Trickster)
            {
                ui.p("Trickster selected: two fewer base skill points per Spellthief level, reduced class skills, no Spellthief Trapfinding, initial 1d6 Sneak Attack only, Bard daily/known spell capacities and combined lists. Other classes retain their own contributions.");
            } else if d.total_level() == 1 && d.build_history.is_none() {
                ui.form_defs(
                    "trickster_select",
                    "Select Trickster at creation",
                    &[F::Check(
                        "Replace skill points, listed class skills, Trapfinding, later Sneak Attack increases and casting progression before allocating skills or spells",
                        "replace_trickster_features",
                    )],
                );
            } else {
                ui.p("Historical or later multiclass Trickster acquisition requires advancement integration.");
            }
        });
    }
    if d.level_in_class("Spellthief") >= 3 {
        ui.details("Dragon 353: Hamper Magic", |ui| {
            if !d
                .spellthief_substitutions
                .contains(&SpellthiefSubstitution::HamperMagic)
            {
                ui.form_defs(
                    "hamper_magic_select",
                    "Select Hamper Magic",
                    &[F::Check(
                        "Selected at Spellthief 3, replacing Steal Energy Resistance and level-5 Steal Spell-Like Ability",
                        "replace_at_three",
                    )],
                );
            } else {
                ui.p("Queue Sneak Attack first. Forgo distinct dice on the next qualifying weapon hit. Spell/SLA caster level reduction lasts one round per Spellthief level; a separate Will save governs supernatural use. Overlapping applications require external resolution.");
                ui.form_defs(
                    "hamper_magic_queue",
                    "Declare Hamper Magic",
                    &[
                        F::Text("Target actor ID", "target"),
                        F::NumVal("Sneak Attack dice forgone", "dice_forgone", "1"),
                        F::NumVal("Target Will d20", "will_die", "10"),
                        F::Note("The target's registered Will defenses and current native modifiers are resolved on the hit; no separate save bonus is entered here."),
                        F::Text("External ability-type and SR adjudication", "adjudication"),
                    ],
                );
            }
        });
    }
}

fn render_spellskill(ui: &mut FormCtx, d: &CharacterDraft) {
    if d.level_in_class("Spellthief") < 4 {
        return;
    }
    ui.details("Dragon 353: Spellskill", |ui| {
        if !d
            .spellthief_substitutions
            .contains(&SpellthiefSubstitution::Spellskill)
        {
            if d.spellthief_substitutions
                .contains(&SpellthiefSubstitution::Trickster)
            {
                ui.p("Spellskill conflicts with Trickster.");
            } else {
                ui.form_defs(
                    "spellskill_select",
                    "Select Spellskill",
                    &[F::Check(
                        "This character replaced native Spellthief casting with Spellskill at Spellthief level 4",
                        "replace_casting_at_four",
                    )],
                );
            }
            return;
        }
        let used = d
            .class_play
            .scene
            .resources
            .daily
            .get("spellskill")
            .copied()
            .unwrap_or(0);
        let level = d.level_in_class("Spellthief");
        ui.p(format!(
            "Daily uses: {used}/{}. Enhancement +{}; duration {level} minutes. Only one skill pair can be active. Stolen-spell casting remains available.",
            level / 2,
            level / 3
        ));
        if let Some(effect) = d
            .class_play
            .martial_stealth
            .spellskill
            .as_ref()
            .filter(|effect| effect.expires > d.class_play.scene.encounter.seconds)
        {
            ui.p(format!(
                "{}: {}; enhancement +{}; {} seconds remaining. Action ruling: {:?}. {}",
                if effect.suppressed() { "Suppressed" } else { "Active" },
                effect.pair.skills().join(" / "),
                effect.bonus,
                effect.expires - d.class_play.scene.encounter.seconds,
                effect.activation_action,
                effect.activation_source
            ));
            ui.form_defs(
                "spellskill_suppression",
                "Record Spellskill suppression change",
                &[
                    F::CheckVal(
                        "The current Spellskill effect is suppressed",
                        "spellskill_suppressed",
                        effect.suppressed(),
                    ),
                    F::Text(
                        "Ruling and current cause of suppression or resumption",
                        "suppression_source",
                    ),
                    F::Check(
                        "This change has actually occurred; the original duration continues",
                        "actual_spellskill_suppression",
                    ),
                ],
            );
            ui.status_items(effect.suppression_changes.iter().map(|change| {
                format!(
                    "Second {}: {}. {}",
                    change.seconds,
                    if change.suppressed { "Suppressed" } else { "Resumed" },
                    change.source
                )
            }));
        }
        let pairs = SPELLSKILL_PAIRS
            .iter()
            .filter(|(pair, _)| level >= pair.minimum_level())
            .map(|(pair, key)| SelectOption::new(*key, pair.skills().join(" / ")));
        ui.form(
            FormSpec::new("spellskill_activate", "Activate Spellskill")
                .select("Skill pair", "pair", pairs)
                .defs(&[
                    F::Sel(
                        "Action from your table's ruling",
                        "activation_action",
                        SPELLSKILL_ACTIONS,
                    ),
                    F::Note("The article does not specify the activation action or ability type. Choosing an action spends it now; choose already resolved only if it has been handled separately."),
                    F::Text("Activation ruling and source", "activation_source"),
                    F::Check(
                        "The actual activation circumstances, including interruptions and any required components, are resolved",
                        "actual_spellskill_context",
                    ),
                ]),
        );
    });
}

fn render_cursed_blow(ui: &mut FormCtx, d: &CharacterDraft) {
    if d.level_in_class("Spellthief") < 5 {
        return;
    }
    ui.details("Dragon 353: Cursed Blow", |ui| {
        if !d
            .spellthief_substitutions
            .contains(&SpellthiefSubstitution::CursedBlow)
        {
            ui.form_defs(
                "cursed_blow_select",
                "Select Cursed Blow",
                &[F::Check(
                    "Replace the level-5 Sneak Attack increase; later Spellthief Sneak Attack remains one die lower",
                    "replace_sneak_at_five",
                )],
            );
        }
        ui.p("The printed successful-save penalty equals the failed-save penalty, and the level-7 duration example conflicts with the level-round rule. The native path uses the literal equal penalty and level-round duration with explicit adjudication. Domain-only/prepared metamagic payment and complete ability-type interactions remain incomplete.");
        if d.class_play
            .martial_stealth
            .cursed_blow_opportunity
            .as_ref()
            .is_some_and(|event| {
                event.available_revision == d.class_play.revision
                    && event.seconds == d.class_play.scene.encounter.seconds
            })
        {
            ui.form_defs(
                "cursed_blow_complete",
                "Spend slot and complete Cursed Blow",
                &[
                    F::TextVal("Casting class paying the slot", "payment_class", "Spellthief"),
                    F::Text(
                        "Prepared spell to sacrifice (blank for spontaneous payment)",
                        "prepared_spell",
                    ),
                    F::NumVal("Unspent slot level (1–4)", "slot_level", "1"),
                    F::Num("Target Will d20", "will_die"),
                    F::Text(
                        "Adjudication: printed save/duration policy, ability classification and free-action timing",
                        "adjudication",
                    ),
                ],
            );
        }
    });
}

fn render_spelleater(ui: &mut FormCtx, d: &CharacterDraft) {
    if d.level_in_class("Spellthief") < 7 {
        return;
    }
    let selected = d
        .spellthief_substitutions
        .contains(&SpellthiefSubstitution::Spelleater);
    ui.details("Dragon 353: Spelleater", |ui| {
        if !selected {
            ui.form_defs(
                "spelleater_select",
                "Select Spelleater",
                &[F::Check(
                    "Replace Absorb Spell with Spelleater for this character configuration",
                    "replace_absorb",
                )],
            );
            return;
        }
        ui.p("Absorb Spell is replaced. Consume stored spell/SLA energy to heal twice its level as a swift action. At level 12, level-5+ stolen spells can instead neutralize poison, remove diseases or resolve the supported Restoration recovery components below. Experience-level restoration remains incomplete.");
        let drain_opts: Vec<_> = std::iter::once(SelectOption::new("", "No permanent ability drain"))
            .chain(ABILITIES.iter().map(|&a| SelectOption::same(a)))
            .collect();
        for (key, level, spell_like) in d
            .class_play
            .combat
            .tactics
            .stolen_spells
            .iter()
            .filter(|(_, stored)| stored.expires > d.class_play.scene.encounter.seconds)
            .map(|(key, stored)| (key, stored.spell.level, false))
            .chain(
                d.class_play
                    .combat
                    .tactics
                    .stolen_spell_like
                    .iter()
                    .filter(|(_, stored)| stored.expires > d.class_play.scene.encounter.seconds)
                    .map(|(key, stored)| (key, stored.ability.spell_level, true)),
            )
        {
            ui.form(
                FormSpec::new(
                    "spelleater_heal",
                    format!("Consume {key} for {} HP (swift action)", u64::from(level) * 2),
                )
                .hidden("stored_id", key)
                .when(spell_like, |f| f.hidden("spell_like", "1")),
            );
            if !spell_like && level >= 5 && d.level_in_class("Spellthief") >= 12 {
                ui.form(
                    FormSpec::new(
                        "spelleater_remedy",
                        "Consume spell for remedy (swift action)",
                    )
                    .hidden("stored_id", key)
                    .defs(&[F::Sel("Self remedy", "remedy", SPELLEATER_REMEDIES)]),
                );
                ui.form(
                    FormSpec::new(
                        "spelleater_restoration",
                        "Consume spell for Restoration recovery components (swift action)",
                    )
                    .hidden("stored_id", key)
                    .note("Restoration recovery components: registered spell/SLA ability penalties, all temporary ability damage, all drain from one selected ability, negative levels, fatigue and exhaustion. Historical experience-level recovery and unrecognized magical penalty sources are not automated.")
                    .select("Ability drain to restore", "drained_ability", drain_opts.clone())
                    .check(
                        "Unrecognized magical ability penalties and experience-level recovery resolved separately or absent",
                        "other_components_resolved",
                    ),
                );
            }
        }
    });
}
