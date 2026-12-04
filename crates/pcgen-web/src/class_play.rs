//! Static class action forms; committed transitions use a revision check and rolling save.
use super::forms::{begin, check, input, number, value};
use super::ui::{escape, url};
use super::*;
use axum::Form;
use pcgen_core::class_play::*;
use pcgen_engine::class_play::PlayResult;
use std::{collections::BTreeMap, fmt::Write};
#[derive(Default, serde::Deserialize)]
pub(super) struct EncounterQuery {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub view: String,
    #[serde(default)]
    pub flash: Option<u64>,
}

fn render(state: &AppState, id: &str, view: &str, message: &str, is_error: bool) -> String {
    let active_view = if view.is_empty() { "all" } else { view };
    let show_all = active_view == "all";
    let show_scene = show_all || active_view == "scene";
    let show_casting = show_all || active_view == "casting";
    let show_defenses = show_all || active_view == "defenses";

    let loaded = if id.is_empty() {
        None
    } else {
        Some(super::character_context::load(state, id))
    };

    let mut anchors: Vec<(&str, &str)> = Vec::new();
    let mut show_air_section = false;
    let mut show_control_section = false;
    if let Some(Ok((env, engine))) = &loaded {
        let d = &env.character;
        anchors.push(("overview", "Overview"));
        if show_scene {
            anchors.extend([
                ("scene", "Scene"),
                ("skills-and-field", "Skills & field"),
                ("necromancy", "Afflictions & undead"),
                ("weapon-and-effects", "Weapon & DR"),
                ("tactical-actions", "Tactical actions"),
                ("class-abilities", "Class abilities"),
            ]);
        }
        if show_casting {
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
                || !show_all;
            if has_cast {
                anchors.push(("cast", "Cast a spell"));
            }
            anchors.push(("items", "Items"));
        }
        if show_defenses {
            anchors.push(("defenses", "Damage & defenses"));
            show_air_section = !show_all
                || engine.air_pool(d).is_ok()
                || !d.class_play.divine.air_commands.is_empty()
                || !d.class_play.divine.air_effects.is_empty();
            show_control_section = !show_all
                || !d.class_play.arcane.spells.is_empty()
                || d.level_in_class("Incantatrix") > 0;
            if show_air_section {
                anchors.push(("air", "Air domain"));
            }
            if show_control_section {
                anchors.push(("control", "Spell control"));
            }
        }
    }

    let mut out = super::ui::start(
        super::ui::Page::Encounter,
        id,
        "The encounter desk",
        "Track the scene, spend resources, and resolve what happens next.",
        &anchors,
    );
    super::ui::notice(&mut out, message, is_error);
    let hidden_view = if active_view == "all" {
        ""
    } else {
        active_view
    };
    super::ui::character_bar(
        &mut out,
        state,
        "/class-play",
        id,
        &[("view", hidden_view)],
        &[],
    );
    let Some(loaded) = loaded else {
        out.push_str("<section><p>Select a character above or on the <a href=\"/\">Character page</a> to open the encounter desk.</p></section>");
        super::ui::finish(&mut out, "Encounter actions update the current character");
        return out;
    };
    let (env, engine) = match loaded {
        Ok(v) => v,
        Err(error) => {
            let _ = write!(out, "<section class=\"error\">{}</section>", escape(&error));
            super::ui::finish(&mut out, "Encounter actions update the current character");
            return out;
        }
    };
    let d = &env.character;
    let rev = d.class_play.revision;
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
    let scene_href = if show_scene {
        "#scene".to_string()
    } else {
        format!("/class-play?id={}&view=scene#scene", url(id))
    };
    let defenses_href = if show_defenses {
        "#defenses".to_string()
    } else {
        format!("/class-play?id={}&view=defenses#defenses", url(id))
    };
    super::ui::metric(
        &mut out,
        "Character level",
        &d.total_level().to_string(),
        &format!("/?id={}", url(id)),
    );
    super::ui::metric(
        &mut out,
        "Scene actors",
        &d.class_play.scene.actors.len().to_string(),
        &scene_href,
    );
    super::ui::metric(
        &mut out,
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
    super::ui::metric(
        &mut out,
        "Pending checks",
        &pending.to_string(),
        &defenses_href,
    );
    out.push_str("</div><p class=\"muted\">Set up the scene, record an action, then resolve its targets. Changes are saved with each submission.</p></section>");
    super::class_resource_forms::render(&mut out, id, d, &engine, active_view);
    if show_defenses && show_air_section {
        out.push_str("<section id=\"air\"><h2>Air domain</h2>");
        match engine.air_pool(d) {
            Ok(pool) => {
                let _=write!(out,"<div class=\"facts\"><p><strong>{}</strong>uses remaining</p><p><strong>{}</strong>daily allowance</p><p><strong>{}</strong>effective Cleric level</p></div><p>{}</p>",pool.remaining,pool.total,pool.effective_level.map(|n|n.to_string()).unwrap_or("Unavailable".into()),escape(&pool.basis));
                begin(&mut out, id, rev, "air");
                out.push_str("<label>Action<select name=\"mode\"><option value=\"turn_earth\">Turn or destroy earth creatures</option><option value=\"rebuke_air\">Rebuke or command air creatures</option><option value=\"bolster_air\">Bolster air creatures</option><option value=\"dispel_turning\">Dispel turning on air creatures</option></select></label><div class=\"grid\">");
                input(&mut out, "Turning d20 roll", "roll", "10", "number");
                input(&mut out, "Turning damage d6 #1", "die1", "3", "number");
                input(&mut out, "Turning damage d6 #2", "die2", "4", "number");
                input(
                    &mut out,
                    "Original turning check total (dispel only)",
                    "original_check",
                    "",
                    "number",
                );
                out.push_str("</div><details><summary>Targets · blank rows are ignored</summary>");
                for i in 0..8 {
                    let _ = write!(out, "<fieldset><legend>Target {}</legend>", i + 1);
                    input(&mut out, "Target ID", &format!("target_{i}"), "", "text");
                    input(&mut out, "Hit Dice", &format!("hd_{i}"), "1", "number");
                    input(
                        &mut out,
                        "Turning resistance",
                        &format!("resistance_{i}"),
                        "0",
                        "number",
                    );
                    input(
                        &mut out,
                        "Distance in feet",
                        &format!("distance_{i}"),
                        "30",
                        "number",
                    );
                    check(&mut out, "Air subtype", &format!("air_{i}"));
                    check(&mut out, "Earth subtype", &format!("earth_{i}"));
                    check(
                        &mut out,
                        "Total cover / no line of effect",
                        &format!("cover_{i}"),
                    );
                    out.push_str("</fieldset>");
                }
                out.push_str("</details><button>Resolve &amp; spend one Air use</button></form>");
                begin(&mut out, id, rev, "air_manage");
                out.push_str("<fieldset><legend>Resource and effect management</legend><label>Operation<select name=\"operation\"><option value=\"advance\">Advance timed Air effects</option><option value=\"order\">Give a mental order (standard action)</option><option value=\"release\">Relinquish a commanded creature</option><option value=\"approach\">Approach a turned creature within 10 feet</option><option value=\"new_day\">Start a new day</option></select></label>");
                input(&mut out, "Target ID (when relevant)", "target", "", "text");
                input(&mut out, "Rounds elapsed", "rounds", "1", "number");
                out.push_str("</fieldset><button>Apply operation</button></form><h3>Commanded creatures</h3><ul>");
                for (id, hd) in &d.class_play.divine.air_commands {
                    let _ = write!(out, "<li>{}: {} HD</li>", escape(id), hd);
                }
                out.push_str("</ul><h3>Timed effects</h3><ul>");
                for (id, effect) in &d.class_play.divine.air_effects {
                    let _ = write!(
                        out,
                        "<li>{}: {}, {} rounds remain</li>",
                        escape(id),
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
    if show_defenses && show_control_section {
        out.push_str("<section id=\"control\"><h2>Spell control</h2><p>Seize Concentration and Snatch Spell preserve the original caster's variables and remaining duration. A divine caster receives +2 on opposed caster-level checks.</p>");
        for (effect_id, spell) in &d.class_play.arcane.spells {
            let _=write!(out,"<article class=\"effect-card\"><h3>{} · {}</h3><p>Controller: {:?} · Status: {} · Remaining rounds: {}</p><p>Original caster: {}, CL {}, spell level {}. Reassertion pending: {}.</p>",escape(effect_id),escape(&spell.spell),spell.controller,escape(spell.ended.as_deref().unwrap_or("Active")),spell.remaining_rounds.map(|n|n.to_string()).unwrap_or("Concentration / no fixed limit".into()),escape(&spell.original_caster),spell.original_caster_level,spell.spell_level,spell.awaiting_reassertion);
            for (key, value) in &spell.variables {
                let _ = write!(out, "<p>{}: {}</p>", escape(key), escape(value));
            }
            if spell.ended.is_none() {
                begin(&mut out, id, rev, "control");
                let _ = write!(
                    out,
                    "<input type=\"hidden\" name=\"effect\" value=\"{}\">",
                    escape(effect_id)
                );
                out.push_str("<div class=\"grid\"><label>Event<select name=\"event\">");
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
                for (value, label) in events {
                    let _ = write!(out, "<option value=\"{value}\">{label}</option>");
                }
                out.push_str("</select></label>");
                input(&mut out, "Your casting track", "track", "Warmage", "text");
                input(
                    &mut out,
                    "Your d20 (or original caster's reassertion roll)",
                    "roll",
                    "10",
                    "number",
                );
                input(
                    &mut out,
                    "Original caster's opposed d20",
                    "original_roll",
                    "10",
                    "number",
                );
                input(
                    &mut out,
                    "Distance: to caster for Seize, to effect for Snatch",
                    "distance",
                    "30",
                    "number",
                );
                input(&mut out, "Rounds elapsed", "rounds", "1", "number");
                check(
                    &mut out,
                    "Original caster willingly transfers concentration",
                    "willing",
                );
                out.push_str("</div><button>Resolve &amp; record transition</button></form>");
            }
            out.push_str("</article>");
        }
        out.push_str("<details><summary>Register an existing spell effect</summary><p>Enter the original casting facts. Registration does not spend your spell slots or change control.</p>");
        begin(&mut out, id, rev, "register");
        out.push_str("<div class=\"grid\">");
        for (label, name, value, kind) in [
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
            input(&mut out, label, name, value, kind);
        }
        check(&mut out, "Original spell is divine", "divine");
        check(&mut out, "Requires concentration", "concentration");
        check(&mut out, "Responds to caster control", "controllable");
        check(&mut out, "Dismissible", "dismissible");
        out.push_str("</div><details><summary>Variables fixed at original casting</summary>");
        for i in 0..4 {
            out.push_str("<div class=\"grid\">");
            input(
                &mut out,
                "Variable (e.g. save DC)",
                &format!("variable_{i}"),
                "",
                "text",
            );
            input(
                &mut out,
                "Original value",
                &format!("value_{i}"),
                "",
                "text",
            );
            out.push_str("</div>");
        }
        out.push_str("</details><button>Register effect</button></form></details><p class=\"muted\"><a href=\"https://arkalseif.info/classes/players-guide-to-faerun--22/incantatrix/index.html\">Player's Guide to Faerun, pp.61–62</a></p></section>");
    }
    super::ui::finish(&mut out, "Encounter actions update the current character");
    out
}
pub(super) async fn page(
    State(state): State<AppState>,
    Query(q): Query<EncounterQuery>,
) -> axum::response::Response {
    let flash = state.flash.take(q.flash);
    let id = q.id.clone();
    super::ui::render_blocking(
        super::ui::Page::Encounter,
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

fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    match value(f, "op")? {
        "air" => {
            let mode = serde_json::from_value(serde_json::Value::String(value(f, "mode")?.into()))
                .map_err(|_| "Unknown Air action")?;
            let mut targets = vec![];
            for i in 0..8 {
                let id = value(f, &format!("target_{i}"))?;
                if id.is_empty() {
                    continue;
                }
                targets.push(AirTarget {
                    id: id.into(),
                    hit_dice: number(f, &format!("hd_{i}"))?,
                    turning_resistance: number(f, &format!("resistance_{i}"))?,
                    distance_feet: number(f, &format!("distance_{i}"))?,
                    total_cover: f.contains_key(&format!("cover_{i}")),
                    air: f.contains_key(&format!("air_{i}")),
                    earth: f.contains_key(&format!("earth_{i}")),
                });
            }
            let raw = value(f, "original_check")?;
            engine.air_attempt(
                d,
                &AirRequest {
                    mode,
                    roll: number(f, "roll")?,
                    damage_die_1: number(f, "die1")?,
                    damage_die_2: number(f, "die2")?,
                    targets,
                    original_turning_check: if raw.is_empty() {
                        None
                    } else {
                        Some(raw.parse().map_err(|_| "Invalid original turning check")?)
                    },
                },
            )
        }
        "air_manage" => engine.air_manage(
            d,
            value(f, "operation")?,
            value(f, "target")?,
            number(f, "rounds")?,
        ),
        "register" => {
            let remaining = value(f, "remaining")?;
            let mut variables = BTreeMap::new();
            for i in 0..4 {
                let key = value(f, &format!("variable_{i}"))?;
                if !key.is_empty() {
                    if variables
                        .insert(key.into(), value(f, &format!("value_{i}"))?.into())
                        .is_some()
                    {
                        return Err("Duplicate casting variable".into());
                    }
                }
            }
            engine.register_spell_effect(
                d,
                value(f, "effect")?,
                ControlledSpell {
                    spell: value(f, "spell")?.into(),
                    original_caster: value(f, "original_caster")?.into(),
                    original_caster_level: number(f, "original_cl")?,
                    spell_level: number(f, "spell_level")?,
                    original_divine: f.contains_key("divine"),
                    concentration: f.contains_key("concentration"),
                    controllable: f.contains_key("controllable"),
                    dismissible: f.contains_key("dismissible"),
                    remaining_rounds: if remaining.is_empty() {
                        None
                    } else {
                        Some(
                            remaining
                                .parse()
                                .map_err(|_| "Invalid remaining duration")?,
                        )
                    },
                    concentration_tail_rounds: number(f, "tail")?,
                    tail_remaining: None,
                    variables,
                    controller: SpellController::Original,
                    control_mode: None,
                    awaiting_reassertion: false,
                    ended: None,
                },
            )
        }
        "control" => {
            let event = match value(f, "event")? {
                "seize" | "snatch" => ControlEvent::Acquire {
                    mode: if value(f, "event")? == "seize" {
                        ControlMode::Seize
                    } else {
                        ControlMode::Snatch
                    },
                    track: value(f, "track")?.into(),
                    distance_feet: number(f, "distance")?,
                    willing: f.contains_key("willing"),
                    roll: number(f, "roll")?,
                    original_roll: number(f, "original_roll")?,
                },
                "maintain" => ControlEvent::Maintain,
                "lapse" => ControlEvent::Lapse,
                "reassert" => ControlEvent::Reassert {
                    roll: number(f, "roll")?,
                },
                "decline" => ControlEvent::DeclineReassertion,
                "dismiss" => ControlEvent::Dismiss {
                    track: value(f, "track")?.into(),
                    roll: number(f, "roll")?,
                    original_roll: number(f, "original_roll")?,
                },
                "advance" => ControlEvent::AdvanceTime {
                    rounds: number(f, "rounds")?,
                },
                "dispel" => ControlEvent::Dispel,
                _ => return Err("Unknown control event".into()),
            };
            engine.spell_control(d, value(f, "effect")?, &event)
        }
        _ => super::class_resource_forms::execute(engine, d, f),
    }
}
pub(super) async fn commit(
    State(state): State<AppState>,
    Form(fields): Form<BTreeMap<String, String>>,
) -> axum::response::Response {
    let id = fields.get("id").cloned().unwrap_or_default();
    let view = fields
        .get("view")
        .filter(|v| !v.is_empty() && v.as_str() != "all")
        .cloned()
        .unwrap_or_default();
    // Pre-resolve and load the rule engine off the async executor and before acquiring
    // `mutation_lock` so cold compilations never stall concurrent handlers.
    let preloaded = super::character_context::preload_engine(&state, &id)
        .await
        .ok();
    let joined = {
        let lock = state.mutation_lock.clone();
        let _guard = lock.lock().await;
        let state_for_save = state.clone();
        let id_for_save = id.clone();
        tokio::task::spawn_blocking(move || -> Result<String, String> {
            let (mut env, engine) = super::character_context::load_with_preloaded(
                &state_for_save,
                &id_for_save,
                preloaded.as_ref(),
            )?;
            let revision = value(&fields, "revision")?
                .parse::<u64>()
                .map_err(|_| "Invalid revision")?;
            if revision != env.character.class_play.revision {
                return Err(
                    "Stale or already submitted form. Reload before performing another action."
                        .into(),
                );
            }
        let facts = if value(&fields, "op")? == "magic_mantle_umd_reconcile" {
            env.character = engine.reconcile_magic_mantle_umd(
                &env.character,
                super::forms::number(&fields, "prior_points")?,
                value(&fields, "source")?,
                fields.contains_key("complete_actual_purchases"),
            )?;
            vec!["Original Magic-mantle UMD purchase evidence and one-time additional ranks recorded. No skill points were refunded or created; historical purchases were not reconstructed from current ranks.".into()]
        } else if matches!(
            value(&fields, "op")?,
            "ardent_learning_level"
                | "ardent_mantle_select"
                | "ardent_power_select"
                | "ardent_priority_decide"
        ) {
            env.character = super::ardent_forms::execute(&engine, &env.character, &fields)?;
            vec!["Ardent acquisition recorded with its actual learning context and source. Known powers and mantle priorities retain their original acquisition history; no power was manifested and no power points were recovered.".into()]
        } else if value(&fields, "op")? == "divine_mind_patron" {
            env.character = engine.select_divine_mind_patron(
                &env.character,
                value(&fields, "deity")?,
                value(&fields, "source")?,
            )?;
            vec!["Divine Mind patron and alignment qualification recorded; no mantle, power or power points granted by this choice.".into()]
        } else if value(&fields, "op")? == "divine_mind_power" {
            env.character = engine.select_divine_mind_power(
                &env.character,
                super::forms::number(&fields, "slot")?,
                value(&fields, "mantle")?,
                value(&fields, "power")?,
                value(&fields, "source")?,
            )?;
            vec!["Divine Mind known power recorded with its native definition, mantle, acquisition slot and source; no manifestation or power-point recovery occurred.".into()]
        } else if value(&fields, "op")? == "divine_mind_mantle" {
            env.character = engine.select_divine_mind_mantle(
                &env.character,
                super::forms::number(&fields, "slot")?,
                value(&fields, "mantle")?,
                value(&fields, "source")?,
            )?;
            vec!["Divine Mind mantle selection recorded against its deity assignment and acquired slot; no aura activated and no power learned.".into()]
        } else if value(&fields, "op")? == "writing_inscription_complete" {
            env.character = engine.complete_wu_jen_inscription(
                &env.character,
                value(&fields, "writing_id")?,
                value(&fields, "source")?,
                fields.contains_key("actual_writing_and_access"),
            )?;
            vec!["Inscription completed: copied spell recorded without prepared copies; reserved materials consumed once; the corresponding source scroll spell consumed when applicable. Source spellbooks remain intact.".into()]
        } else if value(&fields, "op")? == "writing_borrowed_prepare" {
            env.character = engine.prepare_wu_jen_from_borrowed_book_check(
                &env.character,
                value(&fields, "writing_id")?,
                if fields.contains_key("take_ten") {
                    None
                } else {
                    Some(super::forms::number(&fields, "die")?)
                },
                !fields.contains_key("actual_quiet"),
                fields
                    .get("school_modifier")
                    .filter(|value| !value.trim().is_empty())
                    .map(|value| {
                        value
                            .parse::<i32>()
                            .map_err(|_| "Invalid specialist modifier")
                    })
                    .transpose()?
                    .unwrap_or(0),
                fields.contains_key("included_school_modifier"),
                value(&fields, "source")?,
                fields.contains_key("actual_preparation"),
            )?;
            vec!["Borrowed-book preparation attempt recorded. Success adds one ordinary prepared copy; failure adds none and prevents another attempt from the same physical source until the next actual day. The book's ownership and access are unchanged.".into()]
        } else if value(&fields, "op")? == "writing_reconstruction_complete" {
            env.character = engine.complete_wu_jen_book_reconstruction(
                &env.character,
                value(&fields, "writing_id")?,
                value(&fields, "source")?,
                fields.contains_key("actual_work_and_access"),
            )?;
            vec!["Book reconstruction completed: receiving-book entry recorded, actual reserved materials consumed once, and one prepared copy expended without casting.".into()]
        } else if value(&fields, "op")? == "scout_bonus_feat" {
            env.character = engine.select_scout_bonus_feat_with_target(
                &env.character,
                super::forms::number(&fields, "slot")?,
                value(&fields, "feat")?,
                fields
                    .get("skill_target")
                    .map(|value| value.trim())
                    .filter(|value| !value.is_empty()),
            )?;
            vec!["Scout class bonus feat and recording-time prerequisites stored".into()]
        } else if value(&fields, "op")? == "knight_bonus_feat" {
            let feat =
                serde_json::from_value(serde_json::Value::String(value(&fields, "feat")?.into()))
                    .map_err(|_| "Invalid Knight bonus feat")?;
            env.character = engine.select_knight_bonus_feat(
                &env.character,
                super::forms::number(&fields, "slot")?,
                feat,
            )?;
            vec!["Knight class bonus feat and recording-time prerequisites stored".into()]
        } else if value(&fields, "op")? == "animal_companion_feat" {
            env.character = engine.select_companion_feat(
                &env.character,
                super::forms::number(&fields, "hit_dice")?,
                value(&fields, "feat")?,
            )?;
            vec!["Companion feat and acquisition prerequisites recorded".into()]
        } else if value(&fields, "op")? == "animal_companion_skills" {
            let mut purchases = std::collections::BTreeMap::new();
            for line in value(&fields, "purchases")?
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
            {
                let (name, points) = line
                    .split_once('=')
                    .ok_or("Use Skill=points for each purchase")?;
                let points = points
                    .trim()
                    .parse()
                    .map_err(|_| "Invalid skill point amount")?;
                if purchases.insert(name.trim().to_string(), points).is_some() {
                    return Err("Duplicate skill purchase".into());
                }
            }
            env.character = engine.allocate_companion_skills(
                &env.character,
                super::forms::number(&fields, "hit_dice")?,
                purchases,
            )?;
            vec!["Companion skill-point history recorded".into()]
        } else if value(&fields, "op")? == "animal_companion_ability_increase" {
            let ability = serde_json::from_value(serde_json::Value::String(
                value(&fields, "ability")?.into(),
            ))
            .map_err(|_| "Invalid companion ability")?;
            env.character = engine.select_companion_ability_increase(
                &env.character,
                super::forms::number(&fields, "hit_dice")?,
                ability,
            )?;
            vec!["Acquired companion ability increase recorded".into()]
        } else if value(&fields, "op")? == "animal_companion_base_profile" {
            env.character = super::druid_forms::configure_base(&engine, &env.character, &fields)?;
            vec!["Companion base profile and bonus Hit Dice recorded".into()]
        } else if value(&fields, "op")? == "animal_companion_trick" {
            let trick =
                serde_json::from_value(serde_json::Value::String(value(&fields, "trick")?.into()))
                    .map_err(|_| "Invalid companion trick")?;
            env.character = engine.learn_companion_bonus_trick(
                &env.character,
                trick,
                fields.contains_key("scent"),
            )?;
            vec!["Permanent animal companion bonus trick selected".into()]
        } else if value(&fields, "op")? == "animal_companion_ceremony_complete" {
            env.character = engine.complete_companion_ceremony(
                &env.character,
                fields.contains_key("uninterrupted"),
            )?;
            vec!["Animal companion replacement ceremony completed".into()]
        } else if value(&fields, "op")? == "animal_companion_configure" {
            let race_id = fields
                .get("companion_race")
                .filter(|text| !text.trim().is_empty())
                .map(|text| text.trim().to_string());
            let selection = pcgen_core::druid::AnimalCompanionSelection {
                base_profile: None,
                bonus_tricks: vec![],
                actor_id: fields
                    .get("companion_actor")
                    .filter(|text| !text.trim().is_empty())
                    .map(|text| text.trim().into()),
                species: value(&fields, "species")?.into(),
                race_id,
                aquatic_campaign: fields.contains_key("aquatic_campaign"),
            };
            if fields
                .get("companion_mode")
                .is_some_and(|mode| mode == "ceremony")
            {
                let result = engine.begin_companion_ceremony(&env.character, selection)?;
                env.character.class_play = result.state;
                result.facts
            } else {
                env.character = engine.configure_animal_companion(&env.character, selection)?;
                vec!["Animal companion configuration saved".into()]
            }
        } else if value(&fields, "op")? == "monk_bonus_feat" {
            let feat =
                serde_json::from_value(serde_json::Value::String(value(&fields, "feat")?.into()))
                    .map_err(|_| "Invalid Monk bonus feat")?;
            env.character = engine.select_monk_bonus_feat(&env.character, feat)?;
            vec!["Monk bonus feat recorded; ordinary prerequisites waived".into()]
        } else if value(&fields, "op")? == "skill_mastery_select" {
            env.character = super::rogue_forms::mastery(&engine, &env.character, &fields)?;
            vec!["Skill Mastery selection recorded".into()]
        } else if value(&fields, "op")? == "warlock_invocation_learn" {
            let old = fields
                .get("replace_old")
                .map(|value| value.trim())
                .filter(|value| !value.is_empty());
            let new = fields
                .get("replace_new")
                .map(|value| value.trim())
                .filter(|value| !value.is_empty());
            let replacement = match (old, new) {
                (None, None) => None,
                (Some(old), Some(new)) => Some(pcgen_core::warlock::InvocationReplacement {
                    old: old.into(),
                    new: new.into(),
                }),
                _ => {
                    return Err(
                        "Supply both old and new invocations for an optional replacement".into(),
                    )
                }
            };
            env.character = engine.learn_warlock_invocation(
                &env.character,
                value(&fields, "learned_invocation")?,
                replacement,
            )?;
            vec!["Warlock invocation learning and optional replacement recorded at the next acquisition level; selection does not activate an effect".into()]
        } else if value(&fields, "op")? == "warlock_imbue_spell" {
            let die = fields
                .get("imbue_die")
                .filter(|value| !value.trim().is_empty())
                .map(|value| value.parse().map_err(|_| "Invalid Imbue Item d20"))
                .transpose()?;
            let request = pcgen_core::warlock::ImbueSpellRequest {
                project: value(&fields, "project")?.into(),
                creation_feat: value(&fields, "creation_feat")?.into(),
                spell: value(&fields, "required_spell")?.into(),
                spell_level: value(&fields, "required_level")?
                    .parse()
                    .map_err(|_| "Invalid crafting spell level")?,
                divine: fields.contains_key("divine"),
                die,
            };
            env.character = engine.attempt_warlock_imbue_spell(&env.character, &request)?;
            let attempt = env
                .character
                .warlock_imbue_item
                .attempts
                .last()
                .ok_or("Imbue Item attempt unavailable")?;
            vec![format!("Imbue Item {} vs DC {}; success {}. Only the spell prerequisite is adjudicated; no item, gp or XP transaction is created.",attempt.total,attempt.dc,attempt.succeeded)]
        } else if value(&fields, "op")? == "warlock_energy_select" {
            let energy = |key: &str| -> Result<pcgen_core::magic::Energy, String> {
                serde_json::from_value(serde_json::Value::String(value(&fields, key)?.into()))
                    .map_err(|_| "Invalid Warlock energy type".into())
            };
            env.character = engine.select_warlock_energy_resistance(
                &env.character,
                [energy("first_energy")?, energy("second_energy")?],
            )?;
            vec!["Permanent Warlock energy resistance types recorded".into()]
        } else if value(&fields, "op")? == "dragon_totem_begin" {
            env.character = engine.begin_dragon_totem_ritual(
                &env.character,
                value(&fields, "new_totem")?,
                value(&fields, "mentor")?,
                value(&fields, "mentor_level")?
                    .parse()
                    .map_err(|_| "Invalid mentor class level")?,
                value(&fields, "mentor_totem")?,
                value(&fields, "mentor_source")?,
            )?;
            vec!["Totem-change ritual begun. Record seven distinct daily mentor expenditures; current totem is unchanged until completion.".into()]
        } else if value(&fields, "op")? == "dragon_totem_day" {
            env.character = engine.record_dragon_totem_ritual_day(
                &env.character,
                fields.contains_key("all_vitality_expended"),
                value(&fields, "expenditure_source")?,
            )?;
            vec!["Completed mentor expenditure recorded for this ritual day. No self resource or duplicate healing was applied.".into()]
        } else if value(&fields, "op")? == "dragon_totem_end" {
            env.character =
                engine.end_dragon_totem_ritual(&env.character, value(&fields, "end_reason")?)?;
            vec!["Ritual ended; expenditure history retained without refund.".into()]
        } else if value(&fields, "op")? == "dragon_totem_complete" {
            let mut focus = std::collections::BTreeMap::new();
            for &slot in engine.dragon_shaman_skill_focus_levels() {
                if env.character.level_in_class("Dragon Shaman") >= slot {
                    focus.insert(slot, value(&fields, &format!("focus_{slot}"))?.into());
                }
            }
            env.character = engine.complete_dragon_totem_ritual(&env.character, &focus)?;
            vec!["Week-long totem ritual completed. New totem and class Skill Focus choices applied together; existing spell durations and resource expenditure remain.".into()]
        } else if value(&fields, "op")? == "ranger_style_select" {
            env.character = engine.select_core_ranger_combat_style(
                &env.character,
                value(&fields, "style")?,
                fields.contains_key("at_acquisition"),
            )?;
            vec!["Core Ranger combat style acquired at level 2. Existing native tier/equipment predicates control its virtual feat benefits; no ordinary feat slot was spent.".into()]
        } else if value(&fields, "op")? == "dragon_skill_focus_select" {
            let slot = value(&fields, "slot")?
                .parse()
                .map_err(|_| "Invalid Dragon Shaman Skill Focus slot")?;
            env.character = engine.select_dragon_skill_focus(
                &env.character,
                slot,
                value(&fields, "skill")?,
                fields.contains_key("at_acquisition"),
            )?;
            vec![
                "Dragon Shaman Skill Focus acquired without spending an ordinary feat slot.".into(),
            ]
        } else if value(&fields, "op")? == "draconic_aura_learn" {
            let aura =
                serde_json::from_value(serde_json::Value::String(value(&fields, "aura")?.into()))
                    .map_err(|_| "Invalid Draconic Aura")?;
            env.character = engine.learn_draconic_aura(
                &env.character,
                aura,
                fields.contains_key("at_acquisition"),
            )?;
            vec!["Draconic Aura acquired. Known-aura capacity is enforced.".into()]
        } else if value(&fields, "op")? == "hamper_magic_select" {
            env.character = engine.select_spellthief_hamper_magic(
                &env.character,
                fields.contains_key("replace_at_three"),
            )?;
            vec!["Hamper Magic selected; energy-resistance and SLA theft are replaced.".into()]
        } else if value(&fields, "op")? == "trickster_select" {
            env.character = engine.select_spellthief_trickster(
                &env.character,
                fields.contains_key("replace_trickster_features"),
            )?;
            vec!["Trickster selected at character creation: reduced skill budget/list, no Spellthief Trapfinding, initial Sneak Attack die only, Bard daily/known casting progression and combined spell lists. Historical acquisition remains unsupported.".into()]
        } else if value(&fields, "op")? == "spellskill_select" {
            env.character = engine.select_spellthief_spellskill(
                &env.character,
                fields.contains_key("replace_casting_at_four"),
            )?;
            vec!["Spellskill selected in place of native Spellthief spells known and daily casting; stolen-spell casting is retained.".into()]
        } else if value(&fields, "op")? == "spelleater_select" {
            env.character = engine.select_spellthief_spelleater(
                &env.character,
                fields.contains_key("replace_absorb"),
            )?;
            vec!["Spelleater selected in place of Absorb Spell. Stored-energy healing and level-12 remedies are available, including supported Restoration recovery components. Historical experience-level restoration remains incomplete.".into()]
        } else if value(&fields, "op")? == "cursed_blow_select" {
            env.character = engine.select_spellthief_cursed_blow(
                &env.character,
                fields.contains_key("replace_sneak_at_five"),
            )?;
            vec!["Cursed Blow selected: the level-5 Sneak Attack increase is surrendered. Curse execution and the printed save/duration ambiguities remain unresolved.".into()]
        } else if value(&fields, "op")? == "hexblade_bonus_feat" {
            env.character = engine.select_hexblade_bonus_feat_with_school(
                &env.character,
                super::forms::number(&fields, "slot")?,
                value(&fields, "feat")?,
                fields
                    .get("school")
                    .map(String::as_str)
                    .filter(|school| !school.trim().is_empty()),
            )?;
            vec!["Hexblade bonus feat acquired in its dedicated class slot; normal prerequisites apply. The grant is retained after loss of spells and supernatural powers.".into()]
        } else if value(&fields, "op")? == "hexblade_familiar_departure" {
            env.character = engine.record_hexblade_familiar_departure(
                &env.character,
                value(&fields, "departure_source")?,
                fields.contains_key("actually_departed"),
            )?;
            vec!["The ex-Hexblade's ordinary animal has actually departed. This is not a familiar death or voluntary dismissal and does not apply their XP loss.".into()]
        } else if value(&fields, "op")? == "hexblade_familiar_loss" {
            let died = match value(&fields, "loss_kind")? {
                "death" => true,
                "dismissal" => false,
                _ => return Err("Choose death or dismissal".into()),
            };
            env.character = engine.lose_hexblade_familiar(
                &env.character,
                died,
                number(&fields, "fortitude_die")?,
                value(&fields, "event_source")?,
                number(&fields, "days_per_year")?,
                value(&fields, "calendar_source")?,
            )?;
            vec!["Familiar loss resolved against DC 15 Fortitude; native advancement XP reduced with a zero floor. Familiar removed and calendar-specific year-and-day replacement waiting period recorded. Any resulting character-level loss still requires advancement reconciliation.".into()]
        } else if value(&fields, "op")? == "hexblade_familiar_restore" {
            env.character = engine.restore_hexblade_familiar(
                &env.character,
                value(&fields, "resurrection_source")?,
                fields.contains_key("completed_resurrection"),
            )?;
            vec!["The same slain familiar returned from a recorded completed resurrection. No familiar level or Constitution penalty and no reimbursement of the master's XP. This does not cast or pay for resurrection.".into()]
        } else if value(&fields, "op")? == "hexblade_familiar_begin" {
            env.character = engine.begin_hexblade_familiar_ritual(
                &env.character,
                value(&fields, "species")?,
                value(&fields, "payment_source")?,
                fields.contains_key("materials_paid"),
            )?;
            vec!["Hexblade familiar ritual begun; external 100 gp material expenditure recorded. Complete 24 uninterrupted hours before acquisition.".into()]
        } else if value(&fields, "op")? == "hexblade_familiar_interrupt" {
            env.character = engine.interrupt_hexblade_familiar_ritual(&env.character)?;
            vec!["Familiar ritual interrupted; no familiar acquired or automatic material refund applied.".into()]
        } else if value(&fields, "op")? == "hexblade_familiar_complete" {
            env.character = engine.complete_hexblade_familiar_ritual(
                &env.character,
                fields.contains_key("uninterrupted"),
            )?;
            vec!["Hexblade familiar acquired after the timed ritual. Native loss and recorded resurrection are available; actor-body synchronization and resulting character-level loss remain incomplete.".into()]
        } else if value(&fields, "op")? == "spirit_retrieval_commit" {
            let choices = super::spirit_shaman_forms::retrieval_choices(&fields)?;
            env.character = engine.commit_spirit_retrieval_variants(&env.character, &choices)?;
            vec!["Daily Spirit Shaman variants committed once; apply the separate recent-cast-aware recovery at this completion time.".into()]
        } else if value(&fields, "op")? == "wizard_specialization" {
            let school = fields
                .get("school")
                .map(String::as_str)
                .filter(|name| !name.trim().is_empty());
            let prohibited = value(&fields, "prohibited")?
                .split(';')
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .map(str::to_string)
                .collect::<Vec<_>>();
            env.character = engine.select_wizard_specialization(
                &env.character,
                school,
                &prohibited,
                value(&fields, "source")?,
                fields.contains_key("actual_acquisition"),
            )?;
            vec!["Permanent actual Wizard-1 school choice recorded.".into()]
        } else if value(&fields, "op")? == "wizard_level_book" {
            let selected = value(&fields, "spells")?
                .split(';')
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .map(str::to_string)
                .collect::<Vec<_>>();
            env.character = engine.acquire_wizard_level_book_spells(
                &env.character,
                value(&fields, "book")?,
                &selected,
                value(&fields, "source")?,
                fields.contains_key("actual_acquisition"),
            )?;
            vec![
                "Two actual Wizard-level book spells recorded unprepared; no slots refreshed."
                    .into(),
            ]
        } else if value(&fields, "op")? == "wizard_initial_book" {
            let selected = value(&fields, "spells")?
                .split(';')
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .map(str::to_string)
                .collect::<Vec<_>>();
            env.character = engine.acquire_wizard_initial_book(
                &env.character,
                value(&fields, "book")?,
                &selected,
                value(&fields, "source")?,
                fields.contains_key("actual_acquisition"),
            )?;
            vec![
                "Initial Wizard book recorded with unprepared native spells; no slots refreshed."
                    .into(),
            ]
        } else if value(&fields, "op")? == "core_spontaneous_learn" {
            let old = fields
                .get("replace")
                .map(String::as_str)
                .filter(|value| !value.trim().is_empty());
            env.character = engine.learn_core_spontaneous_spell(
                &env.character,
                value(&fields, "track")?,
                value(&fields, "spell")?,
                old,
                value(&fields, "source")?,
                fields.contains_key("at_acquisition"),
            )?;
            vec![
                "Actual core spontaneous spell acquisition recorded; no daily slots refreshed."
                    .into(),
            ]
        } else if value(&fields, "op")? == "hexblade_learn" {
            let old = fields
                .get("replace")
                .map(String::as_str)
                .filter(|value| !value.trim().is_empty());
            env.character = engine.learn_hexblade_spell(
                &env.character,
                value(&fields, "spell")?,
                old,
                fields.contains_key("at_acquisition"),
            )?;
            vec!["Hexblade spell acquisition or class-level exchange recorded. Spell-effect execution and historical acquisition remain incomplete.".into()]
        } else if value(&fields, "op")? == "spellthief_learn" {
            let old = fields
                .get("replace")
                .map(String::as_str)
                .filter(|value| !value.trim().is_empty());
            let list_level = fields
                .get("list_level")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    value
                        .parse::<u32>()
                        .map_err(|_| "Invalid combined-list spell level")
                })
                .transpose()?;
            env.character = engine.learn_spellthief_spell_at_list_level(
                &env.character,
                value(&fields, "spell")?,
                old,
                fields.contains_key("at_acquisition"),
                list_level,
            )?;
            vec!["Spellthief own-spell acquisition/replacement recorded".into()]
        } else if value(&fields, "op")? == "favored_enemy_select" {
            env.character = super::favored_enemy_forms::select(&engine, &env.character, &fields)?;
            vec!["Favored enemy acquired".into()]
        } else if ["necro_lich", "necro_negative_day"].contains(&value(&fields, "op")?) {
            let (character, facts) =
                super::necromancy_forms::character_change(&engine, &env.character, &fields)?;
            env.character = character;
            facts
        } else {
            let result = execute(&engine, &env.character, &fields)?;
            env.character.class_play = result.state;
            result.facts
        };
        state_for_save
            .repository
            .replace_current(&env)
            .map_err(|e| e.to_string())?;
        Ok(format!("Recorded. {}", facts.join(" · ")))
        })
        .await
    };
    let (message, is_error) = match joined {
        Ok(Ok(msg)) => (msg, false),
        Ok(Err(e)) => (format!("Not recorded: {e}"), true),
        Err(e) => (format!("Not recorded: blocking task failed: {e}"), true),
    };
    let tok_s = state
        .flash
        .put(super::flash::FlashEntry {
            message,
            is_error,
            ..Default::default()
        })
        .to_string();
    super::flash::see_other(super::flash::redirect_url(
        "/class-play",
        [
            ("id", id.as_str()),
            ("view", view.as_str()),
            ("flash", tok_s.as_str()),
        ],
    ))
}
