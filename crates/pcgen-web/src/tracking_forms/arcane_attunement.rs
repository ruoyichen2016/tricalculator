//! Bardic Knack and Duskblade Arcane Attunement forms.
use crate::form_spec::{FieldBuilder, FieldDef as F, FormCtx, FormSpec, StatusList};
use pcgen_engine::CharacterDraft;

pub(super) fn render_bard(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Bard") == 0 {
        return;
    }
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.details_intro(
        "Bardic Knack — PHB II p.35",
        "Replaces Bardic Knowledge at Bard 1. Shared rolled skill checks can use rounded-up half Bard level instead of actual ranks. Training still requires actual ranks; take 10 uses actual ranks.",
        |ui| {
            if let Some(source) = &d.class_play.bard.bardic_knack_source {
                ui.p(format!("Selected. Acquisition source: {source}"));
            } else {
                ui.form_defs(
                    "bardic_knack_select",
                    "Select Bardic Knack",
                    &[
                        F::Text("Actual Bard-1 replacement source", "source"),
                        F::Check(
                            "Historical selection actually occurred at Bard 1",
                            "historical",
                        ),
                    ],
                );
            }
        },
    );
}

pub(super) fn render_duskblade(out: &mut String, id: &str, d: &CharacterDraft) {
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    render_duskblade_ghost_sound(&mut ui, d);
    render_duskblade_dancing_lights(&mut ui, d);
    render_duskblade_read_magic(&mut ui, d);
    render_duskblade_flare(&mut ui, d);
}

fn render_duskblade_ghost_sound(ui: &mut FormCtx, d: &CharacterDraft) {
    if d.level_in_class("Duskblade") < 1 && d.class_play.arcane.ghost_sounds.is_empty() {
        return;
    }
    ui.details("Arcane Attunement: Ghost Sound", |ui| {
        render_ghost_sound_create_and_listen(ui, d);
        render_ghost_sound_disbelief_and_dismiss(ui, d);
    });
}

fn render_ghost_sound_create_and_listen(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.form_defs(
        "duskblade_ghost_sound",
        "Create sound and spend one shared use",
        &[
            F::NumVal("Actual sound origin x", "sound_x", "0"),
            F::NumVal("Actual sound origin y", "sound_y", "0"),
            F::Text("Fixed basic sound character", "sound_character"),
            F::NumVal("Volume equivalent in normal humans", "human_volume", "4"),
            F::Text("Actual creation-path and activation source", "source"),
            F::Num("Defensive Concentration d20, optional", "defensive_die"),
            F::Check("SLA suppressed", "sla_suppressed"),
            F::Check(
                "Actual context established; no unresolved injuries/environment checks",
                "actual_context",
            ),
        ],
    );
    ui.status_items(
        d.class_play
            .arcane
            .ghost_sounds
            .iter()
            .map(|(casting, sound)| {
                format!(
                    "{casting}: {}, volume {}, expires {}, ended {}. Source: {}",
                    sound.character,
                    sound.human_volume,
                    sound.expires,
                    sound.ended.is_some(),
                    sound.source
                )
            }),
    );
    ui.form_defs(
        "ghost_sound_listen",
        "Resolve native Listen discovery",
        &[
            F::Text("Unique actual Listen event", "listen_event"),
            F::Text("Casting ID", "casting"),
            F::Text("Actual listener ID", "listener"),
            F::Text("Sound DC, obstacles and action source", "source"),
            F::Num("Actual Listen d20", "listen_die"),
            F::NumVal("Sourced base sound DC", "base_listen_dc", "0"),
            F::NumVal("Closed doors on actual auditory path", "doors", "0"),
            F::NumVal("Stone walls on actual auditory path", "walls", "0"),
            F::Num(
                "External complete Listen modifier; blank for self",
                "external_listen_bonus",
            ),
            F::Check("Listener distracted (+5 DC)", "listen_distracted"),
            F::Note(
                "A changed recorded listener position can establish a new reactive opportunity from actual movement. Repeated checks at the same position require a move-action retry; elapsed time alone does not grant another free roll.",
            ),
            F::Check("Retry hearing with a move action", "listen_retry"),
            F::Check(
                "Actual auditory context established; external retry action resolved",
                "actual_context",
            ),
        ],
    );
    ui.status_items(
        d.class_play
            .arcane
            .ghost_sound_listen_checks
            .iter()
            .map(|(event, check)| {
                format!(
                    "{event}: listener {}, Listen {} vs {}, heard {}, retry {}. Source: {}",
                    check.listener, check.total, check.dc, check.passed, check.retry, check.source
                )
            }),
    );
}

fn render_ghost_sound_disbelief_and_dismiss(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.form_defs(
        "ghost_sound_hear",
        "Record hearing or resolve ordinary disbelief",
        &[
            F::Text("Casting ID", "casting"),
            F::Text("Actual listener ID", "listener"),
            F::Num(
                "Will d20 only after interaction, otherwise blank",
                "will_die",
            ),
            F::Check("Actual qualifying interaction occurred", "interaction"),
            F::Check(
                "Use the recorded communicated-warning save (+4)",
                "use_warning",
            ),
            F::Text("Actual hearing/path and interaction source", "source"),
            F::Check("Actual auditory access established", "actual_context"),
        ],
    );
    ui.form_defs(
        "ghost_sound_proof",
        "Record recognition from proof without a save",
        &[
            F::Text("Casting ID", "casting"),
            F::Text("Actual listener ID", "listener"),
            F::Text("Conclusive proof source", "source"),
            F::Check(
                "Conclusive proof actually perceived, beyond suspicion",
                "actual_context",
            ),
        ],
    );
    ui.form_defs(
        "ghost_sound_warning",
        "Record one +4 warning-save entitlement",
        &[
            F::Text("Casting ID", "casting"),
            F::Text("Recognizing source listener ID", "warning_from"),
            F::Text("Actually warned listener ID", "listener"),
            F::Text("Actual communication/action source", "source"),
            F::Check(
                "Warning actually communicated; capability and action resolved",
                "actual_context",
            ),
        ],
    );
    let mut records = StatusList::new();
    for (casting, sound) in &d.class_play.arcane.ghost_sounds {
        for (listener, save) in &sound.disbelief {
            records.push_item(format!(
                "{casting}: {listener} ordinary disbelief d20 {}, bonus {}, passed {}. Source: {}",
                save.die, save.bonus, save.passed, save.source
            ));
        }
        for (listener, save) in &sound.warning_disbelief {
            records.push_item(format!(
                "{casting}: {listener} warning disbelief d20 {}, bonus {}, passed {}. Source: {}",
                save.die, save.bonus, save.passed, save.source
            ));
        }
        for (listener, source) in &sound.proofs {
            records.push_item(format!(
                "{casting}: {listener} recognized from proof. Source: {source}"
            ));
        }
    }
    records.render_paragraphs(ui.out);
    ui.form_defs(
        "ghost_sound_dismiss",
        "Dismiss sound with one standard action",
        &[
            F::Text("Casting ID", "casting"),
            F::Text("Actual dismissal source", "source"),
            F::Check(
                "Original caster mental SLA dismissal resolved",
                "actual_context",
            ),
        ],
    );
}

fn render_duskblade_dancing_lights(ui: &mut FormCtx, d: &CharacterDraft) {
    if d.level_in_class("Duskblade") < 1 && d.class_play.arcane.dancing_lights.is_empty() {
        return;
    }
    ui.details("Arcane Attunement: Dancing Lights (torch mode)", |ui| {
        ui.form_defs(
            "duskblade_dancing_lights",
            "Create torch lights and spend one shared use",
            &[
                F::NumVal("Ten-foot-radius cluster center x", "center_x", "0"),
                F::NumVal("Cluster center y", "center_y", "0"),
                F::Text("One to four light positions: x,y x,y", "light_positions"),
                F::Text("Actual clear creation-path and activation source", "source"),
                F::Num("Defensive Concentration d20, optional", "defensive_die"),
                F::Check("Spell-like ability suppressed", "sla_suppressed"),
                F::Check(
                    "Actual context established; no unresolved injuries/environment checks",
                    "actual_context",
                ),
            ],
        );
        ui.form_defs(
            "dancing_lights_move",
            "Redirect lights with one move action",
            &[
                F::Text("Original casting ID", "casting"),
                F::NumVal("Destination cluster center x", "center_x", "0"),
                F::NumVal("Destination cluster center y", "center_y", "0"),
                F::Text(
                    "Destinations in original light-index order: x,y x,y",
                    "light_positions",
                ),
                F::Text(
                    "Actual path feet for each original light (zero for extinguished)",
                    "light_path_feet",
                ),
                F::Text("Actual route source", "source"),
                F::Check(
                    "Clear routes, intermediate cluster and range continuity resolved",
                    "actual_context",
                ),
            ],
        );
        ui.form_defs(
            "dancing_lights_dismiss",
            "Dismiss lights with one standard action",
            &[
                F::Text("Original casting ID", "casting"),
                F::Text("Actual dismissal source", "source"),
                F::Check(
                    "Original caster's mental SLA dismissal resolved",
                    "actual_context",
                ),
            ],
        );
        let mut status = StatusList::new();
        for (casting_id, lights) in &d.class_play.arcane.dancing_lights {
            status.push_item(format!(
                "{casting_id}: expires {}, range {}, ended {}. Source: {}",
                lights.expires,
                lights.range_feet,
                lights.ended.is_some(),
                lights.source
            ));
            for (index, point) in lights.points.iter().enumerate() {
                status.push_item(format!(
                    "Light {index} at {},{}; extinguished {}",
                    point.position[0],
                    point.position[1],
                    point.ended.is_some()
                ));
            }
        }
        status.render_paragraphs(ui.out);
    });
}

fn render_duskblade_read_magic(ui: &mut FormCtx, d: &CharacterDraft) {
    if d.level_in_class("Duskblade") < 1 && d.class_play.arcane.read_magic_sessions.is_empty() {
        return;
    }
    ui.details("Arcane Attunement: Read Magic", |ui| {
        ui.form_defs(
            "duskblade_read_magic",
            "Activate Read Magic and spend one shared use",
            &[
                F::Text("Actual activation source", "source"),
                F::Num("Defensive Concentration d20, optional", "defensive_die"),
                F::Check("Spell-like ability suppressed", "sla_suppressed"),
                F::Check(
                    "Actual context established; no unresolved injuries/environmental checks",
                    "actual_context",
                ),
            ],
        );
        ui.status_items(
            d.class_play
                .arcane
                .read_magic_sessions
                .iter()
                .map(|(session, record)| {
                    format!(
                        "Session {session}: seconds {}–{}, CL {}, ended {}. Source: {}",
                        record.started,
                        record.expires,
                        record.caster_level,
                        record.ended.is_some(),
                        record.source
                    )
                }),
        );
        ui.form_defs(
            "magical_inscription_register",
            "Register magical inscription without deciphering",
            &[
                F::Text("New inscription ID", "writing"),
                F::Text(
                    "Exact physical inscription/folio/section identity",
                    "document",
                ),
                F::Text("Actual source", "source"),
                F::NumVal("Actual pages in this inscription", "pages", "1"),
            ],
        );
        ui.status_items(d.class_play.arcane.magical_inscriptions.iter().map(
            |(writing, inscription)| {
                format!(
                    "{writing}: {} pages, deciphered {}. Physical identity: {}. Source: {}",
                    inscription.pages,
                    inscription.deciphered,
                    inscription.document,
                    inscription.source
                )
            },
        ));
        ui.form_defs(
            "native_read_magic_decipher",
            "Complete reading after elapsed time",
            &[
                F::Text("Unique actual reading event", "reading_event"),
                F::Text("Active Read Magic session ID", "session"),
                F::Text(
                    "Registered inscription or Wu Jen magical-writing ID",
                    "writing",
                ),
                F::Text("Actual reading/access source", "source"),
                F::Num("Actual reading start, encounter seconds", "reading_started"),
                F::NumVal("Actual pages read", "pages", "1"),
                F::Check(
                    "Actual access, sight and uninterrupted reading interval established",
                    "actual_context",
                ),
            ],
        );
        ui.form_defs(
            "read_magic_ward_identify",
            "Identify ward without disarming it",
            &[
                F::Text("Unique identification event", "reading_event"),
                F::Text("Active Read Magic session", "session"),
                F::Text("Registered ward inscription ID", "writing"),
                F::Text(
                    "Actual ward kind: glyph, greater_glyph or symbol",
                    "ward_kind",
                ),
                F::Text("Actual ward/hazard/retry context source", "source"),
                F::Num(
                    "Symbol spell level only, otherwise blank",
                    "ward_spell_level",
                ),
                F::Num("Actual Spellcraft d20", "spellcraft_die"),
                F::Check(
                    "Actual visual access and check/hazard context established",
                    "actual_context",
                ),
            ],
        );
        ui.status_items(
            d.class_play
                .arcane
                .read_magic_ward_checks
                .iter()
                .map(|(event, check)| {
                    format!(
                        "{event}: {} Spellcraft {} vs DC {}, identified {}. Source: {}",
                        check.kind, check.total, check.dc, check.passed, check.source
                    )
                }),
        );
        ui.form_defs(
            "native_read_magic_end",
            "End Read Magic without refund",
            &[
                F::Text("Session ID", "session"),
                F::Text("Ending/suppression source", "source"),
            ],
        );
    });
}

fn render_duskblade_flare(ui: &mut FormCtx, d: &CharacterDraft) {
    if d.level_in_class("Duskblade") < 1 {
        return;
    }
    ui.details_form(
        "Arcane Attunement: Flare",
        "Shares the Arcane Attunement daily pool with Detect Magic. Activation creates a target-bound spell-like event; resolve its Fortitude save and SR through the spell-defense controls.",
        FormSpec::new("duskblade_flare", "Activate Flare and spend one shared use").defs(&[
            F::Text("Actual target ID", "target"),
            F::Check("Target is actually sightless", "sightless"),
            F::Num("Defensive Concentration d20, optional", "defensive_die"),
            F::Check("Spell-like ability is suppressed", "sla_suppressed"),
            F::Text(
                "Actual anatomy, opportunity and activation context source",
                "source",
            ),
            F::Check(
                "Actual context is established; no unresolved activation injuries or environmental checks",
                "actual_context",
            ),
        ]),
    );
}
