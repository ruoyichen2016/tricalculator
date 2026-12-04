//! Spellthief core spelltheft, Arcane Sight, Detect Magic, and Spellgrace forms.
use crate::form_spec::{
    FieldBuilder, FieldDef as F, FormCtx, FormSpec, SelectOption, ENERGY_OPTIONS,
};
use pcgen_core::{spelltheft::SpellthiefSubstitution, tactics::SpellthiefDetectMagic};
use pcgen_engine::CharacterDraft;

const ARMOR_WEIGHT_OPTIONS: &[(&str, &str)] = &[
    ("none", "None"),
    ("light", "Light"),
    ("medium", "Medium"),
    ("heavy", "Heavy"),
];
const SHIELD_WEIGHT_OPTIONS: &[(&str, &str)] = &[
    ("none", "None"),
    ("light", "Light"),
    ("heavy", "Heavy"),
    ("tower", "Tower"),
];

pub(super) fn render_core(out: &mut String, id: &str, d: &CharacterDraft) {
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    if d.level_in_class("Spellthief") > 0 {
        render_steal_effect(&mut ui, d);
        render_steal_sla(&mut ui, d);
        render_steal_resistances(&mut ui, d);
        render_own_spells(&mut ui, d);
        render_steal_spell(&mut ui, d);
    }
    render_arcane_sight(&mut ui, d);
    render_detect_magic(&mut ui, d);
    render_spellgrace(&mut ui, d);
}

fn render_steal_effect(ui: &mut FormCtx, d: &CharacterDraft) {
    if d.level_in_class("Spellthief") < 2 {
        return;
    }
    ui.details_intro(
        "Steal Spell Effect: willing touch",
        "This entry transfers native source-bound ongoing spell conditions. Original caster level must not exceed Spellthief level plus Charisma modifier. Effects immune to Dispel Magic cannot be stolen. If the original caster could not legally affect the thief, the original target still loses the effect temporarily.",
        |ui| {
            ui.form_defs(
                "spelltheft_effect_touch",
                "Transfer or suppress one source spell effect",
                &[
                    F::Text("Willing target actor ID", "target"),
                    F::Text(
                        "Requested active source casting ID (blank for random)",
                        "casting",
                    ),
                    F::Num("Uniform GM random selection roll if needed", "random"),
                    F::Check("Original spell is vulnerable to Dispel Magic", "dispelable"),
                    F::Check(
                        "Original caster could legally affect self, including body/type/immunity restrictions",
                        "can_affect_self",
                    ),
                    F::Check("Standard action available", "standard_available"),
                ],
            );
            ui.form_defs(
                "spelltheft_effect_queue",
                "Declare next-attack spell-effect theft: forgo one distinct d6",
                &[
                    F::Text("Target of already queued Sneak Attack", "target"),
                    F::Text("Requested source casting ID (blank for random)", "casting"),
                    F::Num("GM random roll if needed", "random"),
                    F::Check("Original spell vulnerable to Dispel Magic", "dispelable"),
                    F::Check(
                        "Original caster could legally affect self",
                        "can_affect_self",
                    ),
                ],
            );
            ui.action(
                "spelltheft_effect_clear",
                "Clear spell-effect theft declaration",
            );
            ui.status_items(
                d.class_play
                    .combat
                    .tactics
                    .stolen_spell_effects
                    .iter()
                    .map(|(key, effect)| {
                        format!(
                            "Effect theft {key}; source {}; original target {}; gained {}; returns by second {}.",
                            effect.casting, effect.target, effect.gained, effect.returns_at
                        )
                    }),
            );
        },
    );
}

fn render_steal_sla(ui: &mut FormCtx, d: &CharacterDraft) {
    if d.level_in_class("Spellthief") < 5 {
        return;
    }
    ui.details_intro(
        "Steal Spell-Like Ability",
        "Spell-backed SLAs use separate original-owner resources. Maximum level is one-third Spellthief level. Transfer one currently usable charge; use it within one minute. The donor is blocked until that use is attempted or expires.",
        |ui| {
            crate::source_resource_forms::sla_registration(ui.out, ui.id, d);
            ui.form(with_spelleater_controls(
                FormSpec::new("spelltheft_sla_touch", "Steal one SLA use by willing touch").defs(
                    &[
                        F::Text("Willing owner actor ID", "target"),
                        F::Text(
                            "Requested source ability ID (blank for random)",
                            "ability_id",
                        ),
                        F::Num("GM random roll if needed", "random"),
                        F::Check("Standard action available", "standard_available"),
                    ],
                ),
                d,
                true,
            ));
            ui.form(with_spelleater_controls(
                FormSpec::new(
                    "spelltheft_sla_queue",
                    "Declare next-attack SLA theft: forgo one distinct Sneak Attack d6",
                )
                .defs(&[
                    F::Text("Target of already queued Sneak Attack", "target"),
                    F::Text("Requested source SLA ID (blank for random)", "ability_id"),
                    F::Num("Uniform GM random roll if needed", "random"),
                ]),
                d,
                true,
            ));
            ui.action("spelltheft_sla_clear", "Clear SLA-theft attack declaration");
            ui.form(
                FormSpec::new("spelltheft_sla_use", "Attempt one stolen SLA use")
                    .defs(&[
                        F::Text("Stored stolen SLA ID", "stored_id"),
                        F::Num(
                            "Defensive activation Concentration d20 if declared",
                            "defensive_die",
                        ),
                    ])
                    .for_each(0..4, |f, index| {
                        f.text(
                            "Resolved weapon hit ID or damage:index (optional)",
                            format!("sla_injury_{index}"),
                            "",
                        )
                        .number(
                            "Injury Concentration d20",
                            format!("sla_injury_die_{index}"),
                            "",
                        )
                    })
                    .defs(&[
                        F::Check("Original activation action available", "action_available"),
                        F::Check("SLA currently suppressed", "suppressed"),
                        F::TextVal(
                            "Actual environmental Concentration checks (JSON array)",
                            "sla_environment",
                            "[]",
                        ),
                    ]),
            );
            crate::source_resource_forms::sla_attempt(ui.out, ui.id, d);
            for (key, ability) in &d.class_play.combat.tactics.stolen_spell_like {
                ui.p(format!(
                    "Stored {key}: {}; original owner {}; expires {}.",
                    ability.ability.spell, ability.owner, ability.expires
                ));
                if let Some(snapshot) = &ability.owner_snapshot {
                    ui.p(format!(
                        "Original source captured at {}: type {}; body {:?}; incorporeal {}; spirit {:?}. Later source-state changes require adjudication before activation.",
                        snapshot.seconds,
                        snapshot.creature_type,
                        snapshot.body,
                        snapshot.incorporeal,
                        snapshot.spirit
                    ));
                } else {
                    ui.p("Legacy stolen SLA: original spirit/corporeality snapshot unavailable. The thief's body is not used as replacement evidence.");
                }
            }
        },
    );
}

fn render_steal_resistances(ui: &mut FormCtx, d: &CharacterDraft) {
    if d.level_in_class("Spellthief") >= 15 {
        ui.details_intro(
            "Steal Spell Resistance: willing touch",
            "Target SR decreases by five; gained SR is the lesser of target's original SR and five plus Spellthief level. Duration equals Charisma modifier rounds, minimum one, capped by a temporary source's lifetime.",
            |ui| {
                ui.form_defs(
                    "spelltheft_sr_touch",
                    "Steal spell resistance by willing touch",
                    &[
                        F::Text("Willing target with registered spell defenses", "target"),
                        F::Text("Actual spell-resistance source", "source"),
                        F::Num(
                            "Temporary SR source expiration second (blank for permanent)",
                            "source_expires",
                        ),
                        F::Check("Standard action available", "standard_available"),
                    ],
                );
                ui.form_defs(
                    "spelltheft_sr_queue",
                    "Declare next-attack SR theft: forgo three distinct Sneak Attack d6",
                    &[
                        F::Text("Target of already queued Sneak Attack", "target"),
                        F::Text("Actual SR source", "source"),
                        F::Num("Temporary source expiration second, if any", "source_expires"),
                    ],
                );
                ui.action("spelltheft_sr_clear", "Clear SR-theft attack declaration");
                ui.status_items(
                    d.class_play
                        .combat
                        .tactics
                        .stolen_spell_resistance
                        .iter()
                        .map(|effect| {
                            format!(
                                "Target {}; original SR {}; gained SR {}; returns/expires at second {}.",
                                effect.target, effect.original, effect.gained, effect.expires
                            )
                        }),
                );
            },
        );
    }
    if d.level_in_class("Spellthief") >= 3 {
        let energy_opts = |blank_label: &str| {
            std::iter::once(SelectOption::new("", blank_label))
                .chain(ENERGY_OPTIONS.iter().map(|&(v, l)| SelectOption::new(v, l)))
                .collect::<Vec<_>>()
        };
        ui.details_intro(
            "Steal Energy Resistance: willing touch",
            "Gain resistance 10/20/30 at Spellthief 3/11/19 for one minute, capped by a temporary source's lifetime. Target resistance decreases, but target energy immunity remains. Same-energy benefits do not stack.",
            |ui| {
                ui.form(
                    FormSpec::new(
                        "spelltheft_energy_touch",
                        "Steal energy resistance by willing touch",
                    )
                    .defs(&[
                        F::Text("Willing target actor ID", "target"),
                        F::Text("Actual resistance/immunity source", "source"),
                    ])
                    .select("Energy", "energy", energy_opts("Random eligible type"))
                    .defs(&[
                        F::Num(
                            "GM random roll 1 through eligible type count, if needed",
                            "random",
                        ),
                        F::Num(
                            "Temporary source expires at encounter second (blank for permanent source)",
                            "source_expires",
                        ),
                        F::Check("Standard action available", "standard_available"),
                    ]),
                );
                ui.form(
                    FormSpec::new(
                        "spelltheft_energy_queue",
                        "Declare next-attack energy theft: forgo one distinct Sneak Attack d6",
                    )
                    .defs(&[
                        F::Text("Target of already queued Sneak Attack", "target"),
                        F::Text("Resistance/immunity source", "source"),
                    ])
                    .select("Energy", "energy", energy_opts("Random"))
                    .defs(&[
                        F::Num("GM random roll if needed", "random"),
                        F::Num("Temporary source expiration second, if any", "source_expires"),
                    ]),
                );
                ui.action(
                    "spelltheft_energy_clear",
                    "Clear next-attack energy theft",
                );
                ui.status_items(
                    d.class_play
                        .combat
                        .tactics
                        .stolen_energy_resistance
                        .iter()
                        .map(|effect| {
                            format!(
                                "{:?} resistance {} from {}; expires at second {}.",
                                effect.energy, effect.amount, effect.target, effect.expires
                            )
                        }),
                );
            },
        );
    }
}

fn render_own_spells(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details_intro(
        "Spellthief own spells known",
        "Select during class-level acquisition. Printed known-spell limits, eligible lists and Charisma/bonus-slot entry conditions apply. Trickster uses Bard known-spell capacity from class level 1, including cantrips through sixth-level spells as unlocked. Optional Spellthief replacement remains once at class levels 12, 15 and 18, at the same spell level and at least two levels below the highest currently castable level.",
        |ui| {
            ui.form(
                FormSpec::new("spellthief_learn", "Record own-spell choice")
                    .text("New accessible Spellthief spell name", "spell", "")
                    .when(
                        d.spellthief_substitutions
                            .contains(&SpellthiefSubstitution::Trickster),
                        |f| {
                            f.number(
                                "Combined-list spell level (optional; must occur on the Spellthief or Bard list)",
                                "list_level",
                                "",
                            )
                        },
                    )
                    .defs(&[
                        F::Text(
                            "Known Spellthief spell to replace (blank for a new acquisition)",
                            "replace",
                        ),
                        F::Check(
                            "Selecting while acquiring this class level's new spells known",
                            "at_acquisition",
                        ),
                    ]),
            );
            ui.status_items(d.spellthief_replacements.iter().map(|(level, record)| {
                format!(
                    "Level {level} replacement: {} → {}, spell level {}.",
                    record.old_spell, record.new_spell, record.level
                )
            }));
        },
    );
}

fn render_steal_spell(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details_intro(
        "Spellthief: source spell resources and willing touch",
        "Register actual prepared copies or known spontaneous spells once. These records are separate from spell-like abilities and powers. Storage uses half-level units for cantrips; stolen energy lasts one hour.",
        |ui| {
            crate::source_resource_forms::spells(ui.out, ui.id, d);
            ui.form(with_spelleater_controls(
                FormSpec::new(
                    "spelltheft_willing",
                    "Steal one spell resource by willing touch",
                )
                .defs(&[
                    F::Text("Willing target actor ID", "target"),
                    F::Text(
                        "Requested exact resource ID (blank for random selection)",
                        "resource",
                    ),
                    F::Num(
                        "GM uniform random roll 1 through eligible resource count, if needed",
                        "random",
                    ),
                    F::Area("Stored spell IDs to lose, one per line", "discard"),
                    F::Check(
                        "Standard action available for willing touch",
                        "standard_available",
                    ),
                ]),
                d,
                false,
            ));
            ui.form(with_spelleater_controls(
                FormSpec::new(
                    "spelltheft_attack_queue",
                    "Declare Steal Spell: forgo first Sneak Attack d6",
                )
                .defs(&[
                    F::Text("Target of already queued Sneak Attack", "target"),
                    F::Text("Requested exact spell resource ID", "resource"),
                    F::Num(
                        "Uniform GM random roll if requested resource is unavailable",
                        "random",
                    ),
                    F::Area(
                        "Stored spell IDs to lose if capacity requires, one per line",
                        "discard",
                    ),
                ]),
                d,
                false,
            ));
            ui.action(
                "spelltheft_attack_clear",
                "Clear next-attack theft declaration",
            );
            ui.form(
                FormSpec::new(
                    "spelltheft_cast",
                    "Attempt stored spell casting; consume energy even on casting failure",
                )
                .text("Stored stolen spell ID", "stored_id", "")
                .when(d.level_in_class("Spellthief") >= 20, |f| {
                    f.check(
                        "Immediately reuse just-absorbed energy (requires unchanged reaction window and available immediate action)",
                        "immediate_absorption",
                    )
                    .when_some(
                        d.class_play.combat.tactics.immediate_absorption.as_ref(),
                        |f, window| {
                            f.paragraph(format!(
                                "Absorption reaction: {}, valid only at revision {} (current {}).",
                                window.spell_id, window.available_revision, d.class_play.revision
                            ))
                        },
                    )
                })
                .defs(&[
                    F::Text(
                        "Optional own known Spellthief spell to cast using this energy (blank casts stolen spell)",
                        "own_spell",
                    ),
                    F::Sel(
                        "Actual armor for own-spell conversion",
                        "armor_weight",
                        ARMOR_WEIGHT_OPTIONS,
                    ),
                    F::Sel(
                        "Actual shield for own-spell conversion",
                        "shield_weight",
                        SHIELD_WEIGHT_OPTIONS,
                    ),
                    F::Check("This is a subsequent turn after the theft", "subsequent_turn"),
                    F::Check("Original required casting action is available", "action_available"),
                    F::Check(
                        "All original verbal/somatic/material/XP/focus requirements can be supplied",
                        "components_available",
                    ),
                    F::NumVal("Actual armor arcane failure percent", "armor_failure", "0"),
                    F::NumVal("Actual shield arcane failure percent", "shield_failure", "0"),
                    F::Num("Arcane failure percentile if required", "failure_die"),
                    F::Num("Deaf verbal casting percentile if required", "deaf_die"),
                    F::Num(
                        "Defensive casting Concentration d20, if declared",
                        "defensive_die",
                    ),
                ]),
            );
            ui.status_items(
                d.class_play
                    .combat
                    .tactics
                    .stolen_spells
                    .iter()
                    .map(|(stored_id, spell)| {
                        format!(
                            "Stored {stored_id}: {}; level {}; owner {}; expires at {}.",
                            spell.spell.spell, spell.spell.level, spell.owner, spell.expires
                        )
                    }),
            );
        },
    );
}

fn render_arcane_sight(ui: &mut FormCtx, d: &CharacterDraft) {
    if d.level_in_class("Spellthief") < 9 {
        return;
    }
    ui.details_intro(
        "Spellthief Arcane Sight",
        "Swift spell-like activation; separate Charisma-based daily uses, minimum one. No continuing concentration. Visible aura location and power are revealed immediately within 120 feet. This does not identify exact spell names.",
        |ui| {
            ui.form_defs(
                "spellthief_arcane_start",
                "Activate Arcane Sight (one daily use)",
                &[
                    F::Check("Currently during my own action", "own_action"),
                    F::Check("Swift action available", "swift_available"),
                    F::Check("Spell-like ability suppressed", "sla_suppressed"),
                ],
            );
            if let Some(effect) = &d.class_play.combat.tactics.spellthief_arcane_sight {
                ui.p(format!(
                    "Caster level {}; expires at encounter second {}.",
                    effect.caster_level, effect.expires
                ));
                ui.form(with_magic_aura_inputs(
                    FormSpec::new(
                        "spellthief_arcane_scan",
                        "Read visible aura facts immediately",
                    )
                    .check("Arcane Sight currently suppressed", "sla_suppressed"),
                ));
                ui.form_defs(
                    "spellthief_arcane_focus",
                    "Focus on one creature and reveal permitted capability information",
                    &[
                        F::Text("Observed creature ID", "target"),
                        F::Text("GM capability and remaining-use source", "source"),
                        F::Check("Standard action available", "standard_available"),
                        F::Check("Creature actually visible to current senses", "visible"),
                        F::Check("Arcane Sight suppressed", "sla_suppressed"),
                        F::Check("Creature has arcane spellcasting", "has_arcane"),
                        F::Check("Creature has divine spellcasting", "has_divine"),
                        F::Check("Creature has spell-like abilities", "has_sla"),
                        F::Num(
                            "Highest currently available arcane spell level (blank if none)",
                            "arcane_level",
                        ),
                        F::Num(
                            "Highest currently available divine spell level (blank if none)",
                            "divine_level",
                        ),
                        F::Num(
                            "Highest currently available SLA spell level (blank if none)",
                            "sla_level",
                        ),
                    ],
                );
                ui.form_defs(
                    "spellthief_arcane_end",
                    "End Arcane Sight",
                    &[F::Check(
                        "Standard action available for early dismissal",
                        "standard_available",
                    )],
                );
            }
        },
    );
}

fn render_detect_magic(ui: &mut FormCtx, d: &CharacterDraft) {
    if d.level_in_class("Spellthief") < 2
        && d.level_in_class("Warlock") < 2
        && d.level_in_class("Duskblade") < 1
    {
        return;
    }
    ui.details_form(
        "GM: residual magic aura",
        "Record an ended spell or destroyed item's aura once. Reuse the same aura identity in Detect Magic studies; the engine reports dim while the residual remains and ignores it after expiration. This does not restore an ended effect.",
        FormSpec::new("lingering_magic_aura", "Record frozen residual duration").defs(&[
            F::Text("Unique ended-aura identity", "aura_id"),
            F::Text("Original spell/item source", "aura_source"),
            F::Num("Original spell level (blank for item)", "spell_level"),
            F::Num("Original magic item caster level (blank for spell)", "item_level"),
            F::Num("Actual effect ending time, encounter seconds", "ended_at"),
            F::Num("Single lingering-duration d6 result", "duration_die"),
        ]),
    );
    ui.details_intro(
        "Class Detect Magic",
        "Warlock uses are at will; Spellthief uses equal positive Charisma modifier, minimum one. Duskblade Detect Magic spends its shared Arcane Attunement allowance, 3 plus Intelligence modifier. Caster level equals the selected source class level. Advance six seconds between concentration studies; changing area resets depth.",
        |ui| {
            for (class, op) in [
                ("Warlock", "warlock_detect_start"),
                ("Spellthief", "spellthief_detect_start"),
                ("Duskblade", "duskblade_detect_start"),
            ] {
                if d.level_in_class(class) < if class == "Duskblade" { 1 } else { 2 } {
                    continue;
                }
                ui.p(format!("Activate using {class}."));
                ui.form(with_magic_aura_inputs(
                    FormSpec::new(op, "Attempt class Detect Magic").defs(&[
                        F::Text("Study area identity", "area"),
                        F::Check(
                            "Standard action available for this activation attempt",
                            "standard_available",
                        ),
                        F::Num(
                            "Defensive activation Concentration d20 (blank for ordinary activation)",
                            "defensive_die",
                        ),
                        F::Area(
                            "Activation injuries: one resolved weapon hit ID or damage:index | Concentration d20 per line",
                            "activation_injuries",
                        ),
                        F::TextVal(
                            "Actual environmental Concentration checks (JSON array)",
                            "activation_environment",
                            "[]",
                        ),
                        F::Check("Spell-like ability suppressed", "sla_suppressed"),
                        F::Note("Supply first-round aura facts below; leave Spellcraft dice blank. Activation reports only presence and spends one action."),
                    ]),
                ));
            }
            if let Some(session) = &d.class_play.combat.tactics.spellthief_detect_magic {
                render_detect_magic_session(ui, d, session);
            }
        },
    );
}

fn render_detect_magic_session(
    ui: &mut FormCtx,
    d: &CharacterDraft,
    session: &SpellthiefDetectMagic,
) {
    if session.guide_source.is_some() {
        ui.p("Guide Magic maintains Detect Magic. Study reports use no shaman standard action or grapple/injury check; original maximum duration and staged information apply. Ownership handover is in the Spirit Shaman controls.");
    }
    if session.rounds == 0
        && session.next_study.checked_sub(6) == Some(d.class_play.scene.encounter.seconds)
    {
        ui.form(with_magic_aura_inputs(
            FormSpec::new(
                "spellthief_detect_initial",
                "Report activation's first-round information (no extra action)",
            )
            .defs(&[
                F::Check("Spell-like ability suppressed", "sla_suppressed"),
                F::Note("Supply current first-round aura facts without Spellcraft dice. This reports presence only and uses the activation action already spent."),
            ]),
        ));
    }
    ui.p(format!(
        "Source {}; caster level {}; completed study rounds {}; expires at second {}; next study at {}.",
        session.source_class.as_deref().unwrap_or("Spellthief"),
        session.caster_level,
        session.rounds,
        session.expires,
        session.next_study
    ));
    for (index, injury) in session
        .injuries
        .iter()
        .enumerate()
        .filter(|(_, injury)| injury.passed.is_none())
    {
        ui.form(
            FormSpec::new(
                "spellthief_detect_injury",
                "Resolve concentration injury without applying damage again",
            )
            .number("Pending injury index", "injury_index", index.to_string())
            .paragraph(format!(
                "Recorded damage {}; continuous: {}; Concentration DC 10 + {}. A failed check ends detection.",
                injury.damage,
                injury.continuous,
                if injury.continuous {
                    injury.damage / 2
                } else {
                    injury.damage
                }
            ))
            .number("Concentration d20", "die", ""),
        );
    }
    ui.form(with_magic_aura_inputs(
        FormSpec::new(
            "spellthief_detect_study",
            "Resolve one concentration study round",
        )
        .text("Current area identity", "area", &session.area)
        .number(
            "Grappled/pinned maintenance Concentration d20 (only when applicable)",
            "grapple_die",
            "",
        )
        .when(session.guide_source.is_none(), |f| {
            f.text(
                "Actual maintenance environmental checks (JSON array)",
                "maintenance_environment",
                "[]",
            )
        })
        .defs(&[
            F::Check(
                "Concentration standard action available",
                "standard_available",
            ),
            F::Check("Spell-like ability suppressed", "sla_suppressed"),
        ]),
    ));
    ui.action("spellthief_detect_end", "End Detect Magic");
}

fn render_spellgrace(ui: &mut FormCtx, d: &CharacterDraft) {
    if d.level_in_class("Spellthief") < 2 {
        return;
    }
    ui.details_intro(
        "Spellthief Spellgrace",
        "Competence bonus against spells only: +1 at level 2, +2 at 11, +3 at 20. Native spell defenses include only the increase above existing competence save bonuses. Ordinary saves and spell-like sources receive no unconditional bonus.",
        |ui| {
            ui.form_defs(
                "spellthief_suppression",
                "Record supernatural suppression",
                &[F::CheckVal(
                    "Spellthief supernatural abilities suppressed",
                    "suppressed",
                    d.class_play
                        .combat
                        .tactics
                        .spellthief_supernatural_suppressed,
                )],
            );
            ui.form_defs(
                "spellthief_spellgrace",
                "Show source-bound Spellgrace save increments",
                &[F::Text("Registered casting ID", "casting")],
            );
        },
    );
}

fn with_spelleater_controls(f: FormSpec, d: &CharacterDraft, spell_like: bool) -> FormSpec {
    if !d
        .spellthief_substitutions
        .contains(&SpellthiefSubstitution::Spelleater)
    {
        return f;
    }
    let level_12 = !spell_like && d.level_in_class("Spellthief") >= 12;
    let mut opts = vec![
        SelectOption::new("store", "Store for later use"),
        SelectOption::new("healing", "Consume immediately for healing (swift action)"),
    ];
    if level_12 {
        opts.extend([
            SelectOption::new(
                "neutralize_poison",
                "Consume a level 5+ spell for Neutralize Poison",
            ),
            SelectOption::new(
                "remove_disease",
                "Consume a level 5+ spell for Remove Disease",
            ),
            SelectOption::new("restoration", "Consume a level 5+ spell for Restoration"),
        ]);
    }
    f.select("Stolen energy", "consume_mode", opts)
        .paragraph("Immediate consumption requires an available swift action on your own turn. Leave storage discards blank when consuming.")
        .when(level_12, |f| {
            f.defs(&[
                F::Text(
                    "Restoration: drained ability to restore, if any (STR, DEX, CON, INT, WIS or CHA)",
                    "consume_drained_ability",
                ),
                F::Check(
                    "Restoration: unsupported components have been resolved",
                    "consume_other_components_resolved",
                ),
            ])
        })
}

fn with_magic_aura_inputs<B: FieldBuilder>(builder: B) -> B {
    builder.for_each(0..8, |f, index| {
        let pfx = format!("a{index}_");
        f.details(
            format!(
                "GM aura slot {} (leave identity blank if unused)",
                index + 1
            ),
            |g| {
                g.prefixed(
                    &pfx,
                    &[
                        F::Text("Aura identity", "id"),
                        F::Text("Aura source and actual location", "source"),
                        F::Text("Actual school of magic", "school"),
                        F::Num("Functioning spell level (blank for item)", "spell_level"),
                        F::Num("Magic item caster level (blank for spell)", "item_level"),
                        F::NumVal("Distance in feet", "distance", "0"),
                        F::NumVal("Stone barrier thickness in inches", "stone", "0"),
                        F::NumVal("Common metal thickness in inches", "metal", "0"),
                        F::NumVal("Wood/dirt thickness in inches", "wood", "0"),
                        F::Num(
                            "Spellcraft d20 for school identification in round three",
                            "die",
                        ),
                        F::Check("Within selected cone", "cone"),
                        F::Check("Thin lead sheet blocks path", "lead"),
                        F::Check("Aura-bearing creature/item is in line of sight", "sight"),
                    ],
                )
            },
        )
    })
}
