//! HTML rendering and GET handler for the `/class-play` encounter desk.

use crate::forms::{begin, check, input};
use crate::ui::{escape, url};
use crate::{AppState, CharacterDraft, Engine};
use axum::extract::{Query, State};
use pcgen_core::class_play::{ControlMode, ControlledSpell, SpellController};
use std::fmt::Write;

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
        show_non_vancian = crate::non_vancian_forms::has_active_subsystems(snap, d);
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

fn render_overview(out: &mut String, id: &str, d: &CharacterDraft, vis: &SectionVisibility) {
    let classes_summary = d
        .class_levels()
        .into_iter()
        .map(|c| format!("{} {}", c.class_id, c.level))
        .collect::<Vec<_>>()
        .join(" / ");
    let _ = write!(
        out,
        "<section id=\"overview\" class=\"overview\"><div class=\"section-heading\"><div><p class=\"eyebrow\">CURRENT CHARACTER · {}</p><h2>{}</h2></div><div class=\"context-links\"><a class=\"text-link\" href=\"/build?id={}\">Build studio →</a><a class=\"text-link\" href=\"/spellcasting?id={}\">Spellcasting →</a><a class=\"text-link\" href=\"/editor?id={}\">Edit character →</a></div></div><div class=\"metrics\">",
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
    out.push_str("<section id=\"air\"><h2>Air domain</h2>");
    match engine.air_pool(d) {
        Ok(pool) => {
            let effective_level = pool
                .effective_level
                .map_or_else(|| "Unavailable".to_string(), |n| n.to_string());
            let _ = write!(
                out,
                "<div class=\"facts\"><p><strong>{}</strong>uses remaining</p><p><strong>{}</strong>daily allowance</p><p><strong>{}</strong>effective Cleric level</p></div><p>{}</p>",
                pool.remaining,
                pool.total,
                effective_level,
                escape(&pool.basis)
            );
            begin(out, id, rev, "air");
            out.push_str("<label>Action<select name=\"mode\"><option value=\"turn_earth\">Turn or destroy earth creatures</option><option value=\"rebuke_air\">Rebuke or command air creatures</option><option value=\"bolster_air\">Bolster air creatures</option><option value=\"dispel_turning\">Dispel turning on air creatures</option></select></label><div class=\"grid\">");
            input(out, "Turning d20 roll", "roll", "10", "number");
            input(out, "Turning damage d6 #1", "die1", "3", "number");
            input(out, "Turning damage d6 #2", "die2", "4", "number");
            input(
                out,
                "Original turning check total (dispel only)",
                "original_check",
                "",
                "number",
            );
            out.push_str("</div><details><summary>Targets · blank rows are ignored</summary>");
            for i in 0..8 {
                let _ = write!(out, "<fieldset><legend>Target {}</legend>", i + 1);
                input(out, "Target ID", &format!("target_{i}"), "", "text");
                input(out, "Hit Dice", &format!("hd_{i}"), "1", "number");
                input(
                    out,
                    "Turning resistance",
                    &format!("resistance_{i}"),
                    "0",
                    "number",
                );
                input(
                    out,
                    "Distance in feet",
                    &format!("distance_{i}"),
                    "30",
                    "number",
                );
                check(out, "Air subtype", &format!("air_{i}"));
                check(out, "Earth subtype", &format!("earth_{i}"));
                check(
                    out,
                    "Total cover / no line of effect",
                    &format!("cover_{i}"),
                );
                out.push_str("</fieldset>");
            }
            out.push_str("</details><button>Resolve &amp; spend one Air use</button></form>");
            begin(out, id, rev, "air_manage");
            out.push_str("<fieldset><legend>Resource and effect management</legend><label>Operation<select name=\"operation\"><option value=\"advance\">Advance timed Air effects</option><option value=\"order\">Give a mental order (standard action)</option><option value=\"release\">Relinquish a commanded creature</option><option value=\"approach\">Approach a turned creature within 10 feet</option><option value=\"new_day\">Start a new day</option></select></label>");
            input(out, "Target ID (when relevant)", "target", "", "text");
            input(out, "Rounds elapsed", "rounds", "1", "number");
            out.push_str("</fieldset><button>Apply operation</button></form><h3>Commanded creatures</h3><ul>");
            for (target_id, hd) in &d.class_play.divine.air_commands {
                let _ = write!(out, "<li>{}: {} HD</li>", escape(target_id), hd);
            }
            out.push_str("</ul><h3>Timed effects</h3><ul>");
            for (target_id, effect) in &d.class_play.divine.air_effects {
                let _ = write!(
                    out,
                    "<li>{}: {}, {} rounds remain</li>",
                    escape(target_id),
                    escape(&effect.outcome),
                    effect.rounds
                );
            }
            out.push_str("</ul>");
        }
        Err(error) => {
            let _ = write!(out, "<p class=\"muted\">{}</p>", escape(&error));
        }
    }
    out.push_str("<p class=\"muted\">Air uses are independent of undead turning and Divine Metamagic. <a href=\"https://www.d20srd.org/srd/spellLists/clericDomains.htm#airDomain\">Air domain</a> · <a href=\"https://www.d20srd.org/srd/combat/specialAttacks.htm#turnOrRebukeUndead\">Turning rules</a></p></section>");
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
    out.push_str("<section id=\"control\"><h2>Spell control</h2><p>Seize Concentration and Snatch Spell preserve the original caster's variables and remaining duration. A divine caster receives +2 on opposed caster-level checks.</p>");
    for (effect_id, spell) in &d.class_play.arcane.spells {
        let remaining_rounds = spell.remaining_rounds.map_or_else(
            || "Concentration / no fixed limit".to_string(),
            |n| n.to_string(),
        );
        let _ = write!(
            out,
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
            let _ = write!(out, "<p>{}: {}</p>", escape(key), escape(val));
        }
        if spell.ended.is_none() {
            begin(out, id, rev, "control");
            let _ = write!(
                out,
                "<input type=\"hidden\" name=\"effect\" value=\"{}\">",
                escape(effect_id)
            );
            out.push_str("<div class=\"grid\"><label>Event<select name=\"event\">");
            for (val, label) in control_events_for_spell(spell) {
                let _ = write!(out, "<option value=\"{val}\">{label}</option>");
            }
            out.push_str("</select></label>");
            input(out, "Your casting track", "track", "Warmage", "text");
            input(
                out,
                "Your d20 (or original caster's reassertion roll)",
                "roll",
                "10",
                "number",
            );
            input(
                out,
                "Original caster's opposed d20",
                "original_roll",
                "10",
                "number",
            );
            input(
                out,
                "Distance: to caster for Seize, to effect for Snatch",
                "distance",
                "30",
                "number",
            );
            input(out, "Rounds elapsed", "rounds", "1", "number");
            check(
                out,
                "Original caster willingly transfers concentration",
                "willing",
            );
            out.push_str("</div><button>Resolve &amp; record transition</button></form>");
        }
        out.push_str("</article>");
    }
    out.push_str("<details><summary>Register an existing spell effect</summary><p>Enter the original casting facts. Registration does not spend your spell slots or change control.</p>");
    begin(out, id, rev, "register");
    out.push_str("<div class=\"grid\">");
    for (label, name, val, kind) in [
        ("Effect ID", "effect", "", "text"),
        ("Spell", "spell", "", "text"),
        ("Original caster", "original_caster", "", "text"),
        ("Original caster level", "original_cl", "1", "number"),
        ("Spell level", "spell_level", "1", "number"),
        (
            "Remaining rounds (blank: no fixed limit)",
            "remaining",
            "",
            "number",
        ),
        (
            "Rounds persisting after concentration ends",
            "tail",
            "0",
            "number",
        ),
    ] {
        input(out, label, name, val, kind);
    }
    check(out, "Original spell is divine", "divine");
    check(out, "Requires concentration", "concentration");
    check(out, "Responds to caster control", "controllable");
    check(out, "Dismissible", "dismissible");
    out.push_str("</div><details><summary>Variables fixed at original casting</summary>");
    for i in 0..4 {
        out.push_str("<div class=\"grid\">");
        input(
            out,
            "Variable (e.g. save DC)",
            &format!("variable_{i}"),
            "",
            "text",
        );
        input(out, "Original value", &format!("value_{i}"), "", "text");
        out.push_str("</div>");
    }
    out.push_str("</details><button>Register effect</button></form></details><p class=\"muted\"><a href=\"https://arkalseif.info/classes/players-guide-to-faerun--22/incantatrix/index.html\">Player's Guide to Faerun, pp.61–62</a></p></section>");
}

pub(super) fn render(
    state: &AppState,
    id: &str,
    view: &str,
    message: &str,
    is_error: bool,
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
    crate::ui::notice(&mut out, message, is_error);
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
    render_sub_nav(&mut out, id, &vis.active_view);
    render_overview(&mut out, id, d, &vis);
    crate::class_resource_forms::render(&mut out, id, d, &engine, &vis.active_view);
    if vis.show_casting && show_non_vancian {
        if let Some(snap) = &snap {
            crate::non_vancian_forms::render(&mut out, id, d, &engine, snap, vis.hidden_view());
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
            let (msg, is_err) = match &flash {
                Some(fl) => (fl.message.as_str(), fl.is_error),
                None => ("", false),
            };
            render(&state, &q.id, &q.view, msg, is_err)
        },
    )
    .await
}
