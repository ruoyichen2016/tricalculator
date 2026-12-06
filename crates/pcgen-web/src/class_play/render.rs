//! HTML rendering and GET handler for the `/class-play` encounter desk.

use crate::form_spec::{
    FieldBuilder, FieldDef as F, FormCtx, FormSpec, SectionSpec, SelectOption, StatusList,
};
use crate::ui::{escape, url};
use crate::{AppState, CharacterDraft, Engine};
use axum::extract::{Query, State};
use pcgen_core::class_play::{ControlMode, ControlledSpell, SpellController};
use pcgen_engine::snapshot::SnapshotDomain;
use std::fmt::Write;

const AIR_MODES: &[(&str, &str)] = &[
    ("turn_earth", "Turn or destroy earth creatures"),
    ("rebuke_air", "Rebuke or command air creatures"),
    ("bolster_air", "Bolster air creatures"),
    ("dispel_turning", "Dispel turning on air creatures"),
];

const AIR_OPERATIONS: &[(&str, &str)] = &[
    ("advance", "Advance timed Air effects"),
    ("order", "Give a mental order (standard action)"),
    ("release", "Relinquish a commanded creature"),
    ("approach", "Approach a turned creature within 10 feet"),
    ("new_day", "Start a new day"),
];

#[derive(Default, serde::Deserialize)]
pub(crate) struct EncounterQuery {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub view: String,
    #[serde(default)]
    pub flash: Option<u64>,
}

struct SectionVisibility {
    active_view: String,
    show_all: bool,
    show_scene: bool,
    show_casting: bool,
    show_defenses: bool,
}

impl SectionVisibility {
    fn from_view(view: &str) -> Self {
        let active_view = if view.is_empty() { "all" } else { view };
        let show_all = active_view == "all";
        Self {
            active_view: active_view.to_string(),
            show_all,
            show_scene: show_all || active_view == "scene",
            show_casting: show_all || active_view == "casting",
            show_defenses: show_all || active_view == "defenses",
        }
    }

    fn hidden_view(&self) -> &str {
        if self.active_view == "all" {
            ""
        } else {
            &self.active_view
        }
    }
}

fn compute_anchors(
    vis: &SectionVisibility,
    d: &CharacterDraft,
    engine: &Engine,
    snap: &pcgen_engine::CharacterSnapshot,
) -> (Vec<(&'static str, &'static str)>, bool, bool, bool) {
    let mut anchors: Vec<(&'static str, &'static str)> = vec![("overview", "Overview")];
    if vis.show_scene {
        anchors.extend([
            ("scene", "Scene"),
            ("skills-and-field", "Skills & field"),
            ("necromancy", "Afflictions & undead"),
            ("weapon-and-effects", "Weapon & DR"),
            ("tactical-actions", "Tactical actions"),
            ("class-abilities", "Class abilities"),
        ]);
    }
    let mut show_non_vancian = false;
    if vis.show_casting {
        anchors.push(("resources", "Resources"));
        let has_cast = d
            .advancement
            .iter()
            .flat_map(|f| f.lanes.iter().map(|l| l.class_id.as_str()))
            .any(|track| engine.spell_catalog(d, track).is_ok())
            || !d.class_play.scene.native_illumination.is_empty()
            || !d.class_play.scene.resources.slots_spent.is_empty()
            || !d.class_play.scene.resources.sudden_spent.is_empty()
            || d.class_play.scene.resources.instant_spent > 0
            || !vis.show_all;
        if has_cast {
            anchors.push(("cast", "Cast a spell"));
        }
        show_non_vancian = crate::non_vancian_forms::has_active_subsystems(snap, d)
            || snap
                .domain_diagnostics
                .contains_key(&SnapshotDomain::NonVancian);
        if show_non_vancian {
            anchors.push(("non-vancian", "Non-Vancian"));
        }
        anchors.push(("items", "Items"));
    }
    let mut show_air_section = false;
    let mut show_control_section = false;
    if vis.show_defenses {
        anchors.push(("defenses", "Damage & defenses"));
        show_air_section = !vis.show_all
            || engine.air_pool(d).is_ok()
            || !d.class_play.divine.air_commands.is_empty()
            || !d.class_play.divine.air_effects.is_empty();
        show_control_section = !vis.show_all
            || !d.class_play.arcane.spells.is_empty()
            || d.level_in_class("Incantatrix") > 0;
        if show_air_section {
            anchors.push(("air", "Air domain"));
        }
        if show_control_section {
            anchors.push(("control", "Spell control"));
        }
    }
    (
        anchors,
        show_non_vancian,
        show_air_section,
        show_control_section,
    )
}

fn render_sub_nav(out: &mut String, id: &str, active_view: &str) {
    out.push_str("<nav class=\"sub-nav\" aria-label=\"Encounter desk view\">");
    for (v, label) in [
        ("all", "All sections"),
        ("scene", "Scene & tactical"),
        ("casting", "Resources & casting"),
        ("defenses", "Defenses, Air & control"),
    ] {
        let href = if v == "all" {
            format!("/class-play?id={}", url(id))
        } else {
            format!("/class-play?id={}&view={v}", url(id))
        };
        let _ = write!(
            out,
            "<a href=\"{href}\" {}>{label}</a>",
            if active_view == v {
                "aria-current=\"page\""
            } else {
                ""
            }
        );
    }
    out.push_str("</nav>");
}

fn render_overview(
    out: &mut String,
    id: &str,
    d: &CharacterDraft,
    vis: &SectionVisibility,
    snap: Option<&pcgen_engine::CharacterSnapshot>,
) {
    let classes_summary = d
        .class_levels()
        .into_iter()
        .map(|c| format!("{} {}", c.class_id, c.level))
        .collect::<Vec<_>>()
        .join(" / ");
    let _ = write!(
        out,
        "<section id=\"overview\" class=\"overview\"><div class=\"section-heading\"><div><p class=\"eyebrow\">CURRENT CHARACTER · {}</p><h2>{}</h2></div><div class=\"context-links\"><a class=\"text-link\" href=\"/build?id={}\">Build studio →</a><a class=\"text-link\" href=\"/spellcasting?id={}\">Spellcasting →</a><a class=\"text-link\" href=\"/editor?id={}\">Edit character →</a></div></div>",
        escape(if classes_summary.is_empty() {
            "No class levels"
        } else {
            &classes_summary
        }),
        escape(&d.name),
        url(id),
        url(id),
        url(id)
    );
    if let Some(s) = snap {
        if !s.is_available() {
            if s.any_domain_available() {
                crate::ui::partial_domain_summary(out, s);
            } else {
                crate::ui::domain_warning_banner(
                    out,
                    SnapshotDomain::CoreStats,
                    &s.domain_validity(SnapshotDomain::CoreStats),
                );
            }
        }
    }
    out.push_str("<div class=\"metrics\">");
    let scene_href = if vis.show_scene {
        "#scene".to_string()
    } else {
        format!("/class-play?id={}&view=scene#scene", url(id))
    };
    let defenses_href = if vis.show_defenses {
        "#defenses".to_string()
    } else {
        format!("/class-play?id={}&view=defenses#defenses", url(id))
    };
    crate::ui::metric(
        out,
        "Character level",
        &d.total_level().to_string(),
        &format!("/?id={}", url(id)),
    );
    crate::ui::metric(
        out,
        "Scene actors",
        &d.class_play.scene.actors.len().to_string(),
        &scene_href,
    );
    crate::ui::metric(
        out,
        "HP records",
        &d.class_play.scene.health.len().to_string(),
        &defenses_href,
    );
    let pending = d
        .class_play
        .scene
        .concentration_checks
        .values()
        .filter(|c| {
            c.success.is_none()
                && d.class_play.arcane.spells.get(&c.spell).is_some_and(|s| {
                    s.ended.is_none() && s.controller == SpellController::Incantatrix
                })
        })
        .count();
    crate::ui::metric(out, "Pending checks", &pending.to_string(), &defenses_href);
    out.push_str("</div><p class=\"muted\">Set up the scene, record an action, then resolve its targets. Changes are saved with each submission.</p></section>");
}

pub(super) fn render_air_section(
    out: &mut String,
    id: &str,
    d: &CharacterDraft,
    engine: &Engine,
    rev: u64,
) {
    SectionSpec::new("air", "Air domain").render(out, |out| {
        match engine.air_pool(d) {
            Ok(pool) => {
                let effective_level = pool
                    .effective_level
                    .map_or_else(|| "Unavailable".to_string(), |n| n.to_string());
                StatusList::new()
                    .labeled("uses remaining", pool.remaining.to_string())
                    .labeled("daily allowance", pool.total.to_string())
                    .labeled("effective Cleric level", effective_level)
                    .render_strip(out);
                let mut ui = FormCtx::new(out, id, rev);
                ui.p(&pool.basis);
                ui.form(
                    FormSpec::new("air", "Resolve & spend one Air use")
                        .defs(&[F::Sel("Action", "mode", AIR_MODES)])
                        .div("grid", |g| {
                            g.defs(&[
                                F::NumVal("Turning d20 roll", "roll", "10"),
                                F::NumVal("Turning damage d6 #1", "die1", "3"),
                                F::NumVal("Turning damage d6 #2", "die2", "4"),
                                F::Num(
                                    "Original turning check total (dispel only)",
                                    "original_check",
                                ),
                            ])
                        })
                        .details("Targets · blank rows are ignored", |targets| {
                            targets.for_each(0..8, |g, i| {
                                let suffix = format!("_{i}");
                                g.fieldset(format!("Target {}", i + 1), |fs| {
                                    fs.suffixed(
                                        &suffix,
                                        &[
                                            F::Text("Target ID", "target"),
                                            F::NumVal("Hit Dice", "hd", "1"),
                                            F::NumVal("Turning resistance", "resistance", "0"),
                                            F::NumVal("Distance in feet", "distance", "30"),
                                            F::Check("Air subtype", "air"),
                                            F::Check("Earth subtype", "earth"),
                                            F::Check("Total cover / no line of effect", "cover"),
                                        ],
                                    )
                                })
                            })
                        }),
                );
                ui.form(FormSpec::new("air_manage", "Apply operation").fieldset(
                    "Resource and effect management",
                    |fs| {
                        fs.defs(&[
                            F::Sel("Operation", "operation", AIR_OPERATIONS),
                            F::Text("Target ID (when relevant)", "target"),
                            F::NumVal("Rounds elapsed", "rounds", "1"),
                        ])
                    },
                ));
                out.push_str("<h3>Commanded creatures</h3>");
                let mut commanded = StatusList::new();
                for (target_id, hd) in &d.class_play.divine.air_commands {
                    commanded.push_item(format!("{target_id}: {hd} HD"));
                }
                commanded.render_list(out);
                out.push_str("<h3>Timed effects</h3>");
                let mut timed = StatusList::new();
                for (target_id, effect) in &d.class_play.divine.air_effects {
                    timed.push_item(format!(
                        "{target_id}: {}, {} rounds remain",
                        effect.outcome, effect.rounds
                    ));
                }
                timed.render_list(out);
            }
            Err(error) => {
                let _ = write!(out, "<p class=\"muted\">{}</p>", escape(&error.to_string()));
            }
        }
        out.push_str("<p class=\"muted\">Air uses are independent of undead turning and Divine Metamagic. <a href=\"https://www.d20srd.org/srd/spellLists/clericDomains.htm#airDomain\">Air domain</a> · <a href=\"https://www.d20srd.org/srd/combat/specialAttacks.htm#turnOrRebukeUndead\">Turning rules</a></p>");
    });
}

pub(super) fn control_events_for_spell(
    spell: &ControlledSpell,
) -> Vec<(&'static str, &'static str)> {
    let mut events = vec![];
    if spell.awaiting_reassertion {
        events.extend([
            ("reassert", "Original caster attempts reassertion"),
            ("decline", "Original caster declines reassertion"),
        ]);
    } else {
        match spell.controller {
            SpellController::Original => {
                if spell.concentration {
                    events.push(("seize", "Seize Concentration"));
                } else if spell.controllable {
                    events.push(("snatch", "Snatch Spell"));
                }
            }
            SpellController::Incantatrix => {
                if spell.control_mode == Some(ControlMode::Seize) {
                    events.extend([
                        ("maintain", "Maintain concentration"),
                        ("lapse", "Let concentration lapse"),
                    ]);
                }
                if spell.dismissible {
                    events.push(("dismiss", "Dismiss spell"));
                }
            }
            SpellController::None => {}
        }
        events.push(("advance", "Advance duration"));
    }
    events.push(("dispel", "Record a successful external dispel"));
    events
}

pub(super) fn render_control_section(out: &mut String, id: &str, d: &CharacterDraft, rev: u64) {
    SectionSpec::new("control", "Spell control")
        .intro("Seize Concentration and Snatch Spell preserve the original caster's variables and remaining duration. A divine caster receives +2 on opposed caster-level checks.")
        .render(out, |out| {
            let mut ui = FormCtx::new(out, id, rev);
            for (effect_id, spell) in &d.class_play.arcane.spells {
                let remaining_rounds = spell.remaining_rounds.map_or_else(
                    || "Concentration / no fixed limit".to_string(),
                    |n| n.to_string(),
                );
                let _ = write!(
                    ui.out,
                    "<article class=\"effect-card\"><h3>{} · {}</h3><p>Controller: {:?} · Status: {} · Remaining rounds: {}</p><p>Original caster: {}, CL {}, spell level {}. Reassertion pending: {}.</p>",
                    escape(effect_id),
                    escape(&spell.spell),
                    spell.controller,
                    escape(spell.ended.as_deref().unwrap_or("Active")),
                    remaining_rounds,
                    escape(&spell.original_caster),
                    spell.original_caster_level,
                    spell.spell_level,
                    spell.awaiting_reassertion
                );
                for (key, val) in &spell.variables {
                    ui.p(format!("{key}: {val}"));
                }
                if spell.ended.is_none() {
                    let event_opts = control_events_for_spell(spell)
                        .into_iter()
                        .map(|(v, l)| SelectOption::new(v, l));
                    ui.form(
                        FormSpec::new("control", "Resolve & record transition")
                            .hidden("effect", effect_id)
                            .div("grid", |g| {
                                g.select("Event", "event", event_opts).defs(&[
                                    F::TextVal("Your casting track", "track", "Warmage"),
                                    F::NumVal(
                                        "Your d20 (or original caster's reassertion roll)",
                                        "roll",
                                        "10",
                                    ),
                                    F::NumVal("Original caster's opposed d20", "original_roll", "10"),
                                    F::NumVal(
                                        "Distance: to caster for Seize, to effect for Snatch",
                                        "distance",
                                        "30",
                                    ),
                                    F::NumVal("Rounds elapsed", "rounds", "1"),
                                    F::Check(
                                        "Original caster willingly transfers concentration",
                                        "willing",
                                    ),
                                ])
                            }),
                    );
                }
                ui.out.push_str("</article>");
            }
            ui.details_form(
                "Register an existing spell effect",
                "Enter the original casting facts. Registration does not spend your spell slots or change control.",
                FormSpec::new("register", "Register effect")
                    .div("grid", |g| {
                        g.defs(&[
                            F::Text("Effect ID", "effect"),
                            F::Text("Spell", "spell"),
                            F::Text("Original caster", "original_caster"),
                            F::NumVal("Original caster level", "original_cl", "1"),
                            F::NumVal("Spell level", "spell_level", "1"),
                            F::Num("Remaining rounds (blank: no fixed limit)", "remaining"),
                            F::NumVal("Rounds persisting after concentration ends", "tail", "0"),
                            F::Check("Original spell is divine", "divine"),
                            F::Check("Requires concentration", "concentration"),
                            F::Check("Responds to caster control", "controllable"),
                            F::Check("Dismissible", "dismissible"),
                        ])
                    })
                    .details("Variables fixed at original casting", |vars| {
                        vars.for_each(0..4, |g, i| {
                            g.div("grid", |row| {
                                row.text("Variable (e.g. save DC)", format!("variable_{i}"), "")
                                    .text("Original value", format!("value_{i}"), "")
                            })
                        })
                    }),
            );
            ui.out.push_str("<p class=\"muted\"><a href=\"https://arkalseif.info/classes/players-guide-to-faerun--22/incantatrix/index.html\">Player's Guide to Faerun, pp.61–62</a></p>");
        });
}

pub(super) fn render(
    state: &AppState,
    id: &str,
    view: &str,
    message: &str,
    is_error: bool,
    decision_status: Option<pcgen_core::build::DecisionStatus>,
) -> String {
    let vis = SectionVisibility::from_view(view);
    let loaded = if id.is_empty() {
        None
    } else {
        Some(crate::character_context::load(state, id))
    };

    let snap = match &loaded {
        Some(Ok((env, engine))) => Some(engine.evaluate(&env.character)),
        _ => None,
    };
    let (anchors, show_non_vancian, show_air_section, show_control_section) = match (&loaded, &snap)
    {
        (Some(Ok((env, engine))), Some(snap)) => {
            compute_anchors(&vis, &env.character, engine, snap)
        }
        _ => (Vec::new(), false, false, false),
    };

    let mut out = crate::ui::start(
        crate::ui::Page::Encounter,
        id,
        "The encounter desk",
        "Track the scene, spend resources, and resolve what happens next.",
        &anchors,
    );
    crate::ui::notice_with_status(&mut out, message, is_error, decision_status);
    crate::ui::character_bar(
        &mut out,
        state,
        "/class-play",
        id,
        &[("view", vis.hidden_view())],
        &[],
    );
    let Some(loaded) = loaded else {
        out.push_str("<section><p>Select a character above or on the <a href=\"/\">Character page</a> to open the encounter desk.</p></section>");
        crate::ui::finish(&mut out, "Encounter actions update the current character");
        return out;
    };
    let (env, engine) = match loaded {
        Ok(v) => v,
        Err(error) => {
            let _ = write!(out, "<section class=\"error\">{}</section>", escape(&error));
            crate::ui::finish(&mut out, "Encounter actions update the current character");
            return out;
        }
    };
    let d = &env.character;
    let rev = d.class_play.revision;
    crate::ui::history_bar(
        &mut out,
        state,
        id,
        "/class-play",
        &[("view", vis.hidden_view())],
    );
    render_sub_nav(&mut out, id, &vis.active_view);
    render_overview(&mut out, id, d, &vis, snap.as_ref());
    if vis.show_scene {
        crate::lens_build_forms::render_inline_play_cards(&mut out, id, d);
    }
    crate::class_resource_forms::render(&mut out, id, d, &engine, &vis.active_view);
    if vis.show_casting && show_non_vancian {
        if let Some(snap) = &snap {
            if !snap.is_domain_available(SnapshotDomain::NonVancian)
                && snap.is_domain_available(SnapshotDomain::CoreStats)
            {
                SectionSpec::new("non-vancian", "Non-Vancian subsystems").render(&mut out, |out| {
                    crate::ui::domain_warning_banner(
                        out,
                        SnapshotDomain::NonVancian,
                        &snap.domain_validity(SnapshotDomain::NonVancian),
                    );
                });
            }
            if snap.is_domain_available(SnapshotDomain::NonVancian) {
                crate::non_vancian_forms::render(&mut out, id, d, &engine, snap, vis.hidden_view());
            }
        }
    }
    if vis.show_defenses && show_air_section {
        render_air_section(&mut out, id, d, &engine, rev);
    }
    if vis.show_defenses && show_control_section {
        render_control_section(&mut out, id, d, rev);
    }
    crate::ui::finish(&mut out, "Encounter actions update the current character");
    out
}

pub(crate) async fn page(
    State(state): State<AppState>,
    Query(q): Query<EncounterQuery>,
) -> axum::response::Response {
    let flash = state.flash.take(q.flash);
    let id = q.id.clone();
    crate::ui::render_blocking(
        crate::ui::Page::Encounter,
        id,
        "The encounter desk",
        move || {
            let (msg, is_err, status) = match &flash {
                Some(fl) => (fl.message.as_str(), fl.is_error, fl.decision_status),
                None => ("", false, None),
            };
            render(&state, &q.id, &q.view, msg, is_err, status)
        },
    )
    .await
}
