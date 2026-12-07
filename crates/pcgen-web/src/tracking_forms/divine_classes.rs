//! Cleric and Favored Soul encounter tracking forms.
use crate::form_spec::{
    FieldBuilder, FieldDef as F, FormCtx, FormSpec, StatusList, ENERGY_OPTIONS,
};
use pcgen_engine::{CharacterDraft, Engine};

const WAR_RETIREMENT_REASONS: &[(&str, &str)] = &[
    ("deity_change", "Deity changed"),
    ("domain_loss", "War domain lost"),
    ("source_ended", "Other actual source ended"),
];
const DOMAIN_LOSS_REASONS: &[(&str, &str)] = &[
    ("alignment_change", "Alignment change"),
    ("deity_change", "Deity change"),
    ("dramatic_event", "Other dramatic event"),
];
const CONVERSION_POLARITIES: &[(&str, &str)] = &[("cure", "Cure"), ("inflict", "Inflict")];
const WING_APPEARANCES: &[(&str, &str)] = &[("feathered", "Feathered"), ("batlike", "Batlike")];
const DR_BYPASSES: &[(&str, &str)] = &[("silver", "Silver"), ("cold_iron", "Cold iron")];

pub(super) fn render_cleric(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Cleric") == 0 {
        return;
    }
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    render_cleric_war_weapon(&mut ui, d);
    render_cleric_faith(&mut ui, d);
    render_cleric_spontaneous_domain(&mut ui, d);
}

fn render_cleric_war_weapon(ui: &mut FormCtx, d: &CharacterDraft) {
    if !d
        .domains
        .iter()
        .any(|domain| domain.eq_ignore_ascii_case("War"))
        && d.class_play.divine.cleric_war_weapon.is_none()
        && d.class_play.divine.cleric_war_history.is_empty()
    {
        return;
    }
    ui.details("Cleric War-domain favored weapon", |ui| {
        if let Some(record) = &d.class_play.divine.cleric_war_weapon {
            ui.p(format!(
                "Recorded deity {}, weapon {}. Source: {}. Requires current faith, War domain and the same deity.",
                record.deity, record.weapon, record.source
            ));
            ui.form_defs(
                "cleric_war_retire",
                "Archive inactive source without granting another weapon",
                &[
                    F::Sel(
                        "Actual source-ending cause",
                        "retirement_reason",
                        WAR_RETIREMENT_REASONS,
                    ),
                    F::Text("Actual ending of the inactive source", "source"),
                    F::Check(
                        "Source actually ended; this is not temporary suppression",
                        "actual_retirement",
                    ),
                ],
            );
        } else {
            ui.form_defs(
                "cleric_war_weapon",
                "Bind catalog deity's favored-weapon grants",
                &[
                    F::Text("Actual Cleric War-domain acquisition source", "source"),
                    F::Check(
                        "Actual War-domain acquisition and deity established",
                        "actual_war_domain",
                    ),
                ],
            );
        }
        ui.status_items(
            d.class_play
                .divine
                .cleric_war_history
                .iter()
                .map(|event| {
                    format!(
                        "Retired {} ({}) at {}: {}. Source: {}",
                        event.grant.weapon,
                        event.grant.deity,
                        event.seconds,
                        event.reason,
                        event.source
                    )
                }),
        );
    });
}

fn render_cleric_faith(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details_intro(
        "Cleric faith loss and atonement — PHB/SRD",
        "Source-resolved events only; automatic code judgment and all domain-power consumers remain incomplete.",
        |ui| {
            ui.form_defs(
                "cleric_faith_event",
                "Record faith transition without resource recovery",
                &[
                    F::Text(
                        "Actual gross violation or completed atonement source",
                        "source",
                    ),
                    F::Check(
                        "Completed atonement restores faith (otherwise record loss)",
                        "faith_restored",
                    ),
                    F::Check("Actual external event fully resolved", "actual_faith_event"),
                ],
            );
            ui.status_items(
                d.class_play
                    .divine
                    .cleric_faith_events
                    .iter()
                    .map(|event| {
                        format!(
                            "At {}: restored {}. Source: {}",
                            event.seconds, event.restored, event.source
                        )
                    }),
            );
        },
    );
}

fn render_cleric_spontaneous_domain(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details_intro(
        "Spontaneous Domain Casting — PHB II p.37",
        "Ordinary-preparation conversion is available in the Cleric casting form. One additional domain copy can be prepared through the spellcasting page; cure/inflict alternatives require original polarity. Additional payment/delivery combinations remain unfinished.",
        |ui| {
            if let Some(choice) = &d.class_play.divine.spontaneous_domain_casting {
                ui.p(format!(
                    "Permanent selected domain: {}. Source: {}",
                    choice.domain, choice.source
                ));
                ui.p(format!(
                    "Current selected-domain access: {}. Original conversion polarity: {}. Polarity source: {}",
                    d.domains
                        .iter()
                        .any(|domain| domain.eq_ignore_ascii_case(&choice.domain)),
                    match choice.original_cure {
                        Some(true) => "cure",
                        Some(false) => "inflict",
                        None => "not recorded",
                    },
                    choice.polarity_source.as_deref().unwrap_or("not recorded")
                ));
                ui.form_defs(
                    "spontaneous_domain_replace",
                    "Record exception after domain-access loss",
                    &[
                        F::Text("Currently selected replacement domain", "domain"),
                        F::Sel(
                            "Actual access-loss cause",
                            "loss_reason",
                            DOMAIN_LOSS_REASONS,
                        ),
                        F::Text(
                            "Actual permanent-domain access-loss and replacement source",
                            "source",
                        ),
                        F::Check(
                            "Original domain access actually lost through this event",
                            "actual_domain_loss",
                        ),
                    ],
                );
            } else {
                ui.form_defs(
                    "spontaneous_domain_select",
                    "Record permanent replacement choice",
                    &[
                        F::Text("One actually selected Cleric domain", "domain"),
                        F::Text("Actual Cleric-1 replacement source", "source"),
                        F::Check(
                            "Historical selection actually occurred at Cleric 1",
                            "historical",
                        ),
                    ],
                );
            }
            ui.status_items(
                d.class_play
                    .divine
                    .spontaneous_domain_changes
                    .iter()
                    .map(|event| {
                        format!(
                            "Domain change at {}: {} to {}, cause {}. Source: {}",
                            event.seconds,
                            event.previous.domain,
                            event.replacement,
                            event.reason,
                            event.source
                        )
                    }),
            );
            ui.form_defs(
                "cleric_conversion_polarity",
                "Record original polarity once",
                &[
                    F::Sel(
                        "Original Cleric conversion polarity",
                        "conversion_polarity",
                        CONVERSION_POLARITIES,
                    ),
                    F::Text(
                        "Actual original polarity and deity-choice source",
                        "source",
                    ),
                    F::Check(
                        "Actual original conversion polarity established",
                        "actual_polarity",
                    ),
                ],
            );
            ui.form_defs(
                "cleric_preparation_kinds",
                "Record preparation origins without granting copies",
                &[
                    F::Text("Currently prepared Cleric spell", "prepared_spell"),
                    F::NumVal("Actual ordinary-slot copies", "ordinary_copies", "1"),
                    F::NumVal("Actual domain-slot copies", "domain_copies", "0"),
                    F::Text("Current preparation-slot source", "source"),
                    F::Check(
                        "Actual current preparation provenance established before spending",
                        "actual_preparation",
                    ),
                ],
            );
            ui.form_defs(
                "cleric_preparation_spending",
                "Classify existing expenditure without refund",
                &[
                    F::Text("Previously spent prepared Cleric spell", "prepared_spell"),
                    F::NumVal(
                        "Cumulative classified ordinary copies spent",
                        "ordinary_spent",
                        "0",
                    ),
                    F::NumVal(
                        "Cumulative classified domain copies spent",
                        "domain_spent",
                        "0",
                    ),
                    F::Text("Actual expenditure-origin source", "source"),
                    F::Check(
                        "Existing expenditure origins actually established",
                        "actual_spending",
                    ),
                ],
            );
            ui.status_items(
                d.class_play
                    .divine
                    .cleric_preparation_kinds
                    .values()
                    .map(|record| {
                        format!(
                            "{}: {} ordinary, {} domain, {} total. Source: {}",
                            record.spell,
                            record.ordinary,
                            record.domain,
                            record.copies,
                            record.source
                        )
                    }),
            );
        },
    );
}

pub(super) fn render_favored_soul(out: &mut String, id: &str, d: &CharacterDraft, engine: &Engine) {
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    render_favored_soul_deitys_favor(&mut ui, d);
    render_favored_soul_weapon_feats(&mut ui, d, engine);
    render_favored_soul_wings_dr_resist(&mut ui, d);
}

fn render_favored_soul_deitys_favor(ui: &mut FormCtx, d: &CharacterDraft) {
    if d.level_in_class("Favored Soul") < 3
        && d.class_play.divine.favored_soul_deitys_favor.is_none()
    {
        return;
    }
    ui.details_intro(
        "Favored Soul Deity's Favor replacement",
        "PHB II p.43: replaces deity weapon focus and specialization; favored-weapon proficiency remains. The benefit operation uses actual initial spell outcomes and records one recipient selection per casting. Unresolved temporary HP overlap requires a separate source-bound decision.",
        |ui| {
            if let Some(source) = &d.class_play.divine.favored_soul_deitys_favor {
                ui.p(format!("Selected. Source: {source}"));
                ui.form_defs(
                    "deitys_favor_apply",
                    "Apply Deity's Favor to resolved spell recipients",
                    &[
                        F::Text("Actual Favored Soul casting ID", "casting"),
                        F::Text(
                            "Actually affected ally IDs, space separated",
                            "favor_targets",
                        ),
                        F::Text("Current benefit source", "source"),
                        F::Text(
                            "Equal amounts with different durations only: spell or favor (optional table ruling)",
                            "favor_equal_duration",
                        ),
                        F::Text("Equal-value duration ruling source", "favor_duration_source"),
                    ],
                );
                let mut uses = StatusList::new();
                for (casting, record) in &d.class_play.divine.deity_favor_uses {
                    if let Some(ruling) = &record.equal_duration_ruling {
                        uses.push_item(format!(
                            "Equal-value duration ruling: {}. Source: {}",
                            ruling.selected, ruling.source
                        ));
                    }
                    uses.push_item(format!(
                        "{casting}: spell level {}, chosen allies {:?}, second {}. Source: {}",
                        record.spell_level, record.targets, record.seconds, record.source
                    ));
                }
                uses.render_paragraphs(ui.out);
            } else {
                ui.form_defs(
                    "favored_soul_deitys_favor",
                    "Select Deity's Favor replacement",
                    &[
                        F::Text("Replacement acquisition source", "source"),
                        F::Check(
                            "For an earlier acquisition, this replacement was actually selected at class level 3",
                            "historical_favor",
                        ),
                    ],
                );
            }
        },
    );
}

fn render_favored_soul_weapon_feats(ui: &mut FormCtx, d: &CharacterDraft, engine: &Engine) {
    let deity_weapon_levels = engine.favored_soul_deity_weapon_levels();
    let min_deity_weapon_level = deity_weapon_levels.first().copied();
    if !min_deity_weapon_level.is_some_and(|min| d.level_in_class("Favored Soul") >= min)
        && d.class_play.divine.favored_soul_weapon_feats.is_empty()
        && d.class_play
            .divine
            .favored_soul_alternative_feats
            .is_empty()
    {
        return;
    }
    let levels_and = pcgen_engine::bonus_feats::format_level_list(&deity_weapon_levels, "and");
    let levels_or = pcgen_engine::bonus_feats::format_level_list(&deity_weapon_levels, "or");
    let default_level = min_deity_weapon_level
        .map(|level| level.to_string())
        .unwrap_or_default();
    ui.details_intro(
        "Favored Soul deity weapon feats",
        format!(
            "Class levels {levels_and} grant Weapon Focus and Weapon Specialization for the actual deity favored weapon. Already possessing the matching feat permits the conditional alternative branch below. It supports the current acquisition frame, untargeted feats and Skill Focus with a catalog skill. Repeated native Skill Focus can select different skills. Mixed-source targeted acquisitions, other targets and historical alternatives remain incomplete."
        ),
        |ui| {
            ui.status_items(
                d.class_play
                    .divine
                    .favored_soul_weapon_feats
                    .iter()
                    .map(|(level, record)| {
                        format!(
                            "Class level {level}: {} ({}). Source: {}",
                            record.feat_name, record.weapon, record.source
                        )
                    }),
            );
            ui.form(
                FormSpec::new("favored_soul_weapon_feat", "Acquire original deity weapon feat")
                    .number(
                        format!("Acquisition class level ({levels_or})"),
                        "acquisition_level",
                        &default_level,
                    )
                    .defs(&[
                        F::Text("Actual acquisition/deity weapon source", "source"),
                        F::Check(
                            "For an earlier level, the current deity and weapon match the actual acquisition",
                            "historical_weapon",
                        ),
                    ]),
            );
            ui.status_items(
                d.class_play
                    .divine
                    .favored_soul_alternative_feats
                    .iter()
                    .map(|(level, record)| {
                        format!(
                            "Class level {level} alternative: {} {:?}, instead of {} ({}). Source: {}",
                            record.acquisition.feat_name,
                            record.acquisition.choice,
                            record.original_feat,
                            record.weapon,
                            record.source
                        )
                    }),
            );
            ui.form(
                FormSpec::new(
                    "favored_soul_alternative_feat",
                    "Acquire conditional alternative feat",
                )
                .number(
                    format!("Current acquisition class level ({levels_or})"),
                    "acquisition_level",
                    &default_level,
                )
                .defs(&[
                    F::Text(
                        "Different catalog feat (Skill Focus also supported)",
                        "alternative_feat",
                    ),
                    F::Text("Catalog skill for Skill Focus only", "alternative_skill"),
                    F::Text("Acquisition and prior ownership source", "source"),
                ]),
            );
        },
    );
}

fn render_favored_soul_wings_dr_resist(ui: &mut FormCtx, d: &CharacterDraft) {
    if d.level_in_class("Favored Soul") >= 17
        || d.class_play.divine.favored_soul_wing_choice.is_some()
    {
        ui.details_intro(
            "Favored Soul permanent wings",
            "Actual class level 17 grants extraordinary flight 60 feet with good maneuverability, while carrying no more than a light load. Record current carried load. Good alignment gives feathered wings; evil gives batlike wings. A character neither good nor evil chooses appearance. No timed activation or supernatural suppression applies.",
            |ui| {
                if let Some(choice) = &d.class_play.divine.favored_soul_wing_choice {
                    ui.p(format!(
                        "Recorded neutral appearance: {}. Source: {}",
                        choice.appearance, choice.source
                    ));
                } else {
                    ui.form_defs(
                        "favored_soul_wings",
                        "Record neutral wing appearance",
                        &[
                            F::Sel(
                                "Neutral moral-axis appearance",
                                "wing_appearance",
                                WING_APPEARANCES,
                            ),
                            F::Text("Wing appearance choice source", "source"),
                        ],
                    );
                }
            },
        );
    }
    if d.level_in_class("Favored Soul") >= 20
        || d.class_play.divine.favored_soul_dr_choice.is_some()
    {
        ui.details_intro(
            "Favored Soul capstone damage reduction",
            "Actual class level 20: lawful alignment gives 10/silver; chaotic gives 10/cold iron. A character neither lawful nor chaotic chooses one. Supernatural suppression removes this DR, not extraordinary energy resistance.",
            |ui| {
                if let Some(choice) = &d.class_play.divine.favored_soul_dr_choice {
                    ui.p(format!(
                        "Recorded neutral-axis choice: {}. Source: {}",
                        choice.bypass, choice.source
                    ));
                } else {
                    ui.form_defs(
                        "favored_soul_dr",
                        "Record neutral-axis DR choice",
                        &[
                            F::Sel("Neutral-axis DR bypass", "dr_bypass", DR_BYPASSES),
                            F::Text("Capstone choice source", "source"),
                        ],
                    );
                }
                ui.form_defs(
                    "favored_soul_suppression",
                    "Record current supernatural suppression",
                    &[
                        F::CheckVal(
                            "Supernatural DR is actually suppressed",
                            "suppressed",
                            d.encounter_ledger.favored_soul_suppression().is_some(),
                        ),
                        F::Text("Actual suppression or resumption source", "source"),
                    ],
                );
            },
        );
    }
    if d.level_in_class("Favored Soul") >= 5
        || !d.class_play.divine.favored_soul_resistances.is_empty()
    {
        ui.details_intro(
            "Favored Soul energy resistance choices",
            "Select a different energy at actual class levels 5, 10 and 15. Each selected type has resistance 10, combined by maximum with other resistance sources. This extraordinary benefit is not a spell-like activation.",
            |ui| {
                ui.status_items(
                    d.class_play
                        .divine
                        .favored_soul_resistances
                        .iter()
                        .map(|(at, choice)| {
                            format!(
                                "Class level {at}: {:?}, {}. Source: {}",
                                choice.energy,
                                if *at <= d.level_in_class("Favored Soul") {
                                    "acquired"
                                } else {
                                    "retained history; currently unavailable"
                                },
                                choice.source
                            )
                        }),
                );
                ui.form_defs(
                    "favored_soul_resistance",
                    "Record permanent resistance choice",
                    &[
                        F::NumVal(
                            "Acquisition class level (5, 10 or 15)",
                            "acquisition_level",
                            "5",
                        ),
                        F::Sel("Energy", "energy_type", ENERGY_OPTIONS),
                        F::Text("Acquisition source", "source"),
                        F::Check(
                            "An earlier acquisition's actual historical choice is confirmed by this source",
                            "historical_choice",
                        ),
                    ],
                );
            },
        );
    }
}
