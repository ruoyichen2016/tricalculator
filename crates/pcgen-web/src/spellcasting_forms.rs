//! Casting-track-first ordinary forms. No browser-side rules or caller-owned resource balances.
use super::ui::{escape, url};
use super::*;
use axum::Form;
use pcgen_core::magic::*;
use std::{collections::BTreeMap, fmt::Write};

#[derive(Default, Deserialize)]
pub(super) struct Selection {
    #[serde(default)]
    id: String,
    #[serde(default)]
    track: String,
    #[serde(default)]
    spell: String,
    #[serde(default)]
    flash: Option<u64>,
}

fn render(
    state: &AppState,
    q: &Selection,
    message: &str,
    is_error: bool,
    plan: Option<&pcgen_engine::execution::CastPlan>,
) -> String {
    let preloaded = if q.id.is_empty() {
        None
    } else {
        Some((|| -> Result<_, String> {
            let (env, e) = character_context::load(state, &q.id)?;
            let track = if q.track.is_empty() {
                character_context::first_casting_track(&e, &env.character)
            } else {
                q.track.clone()
            };
            let list = if track.is_empty() {
                Vec::new()
            } else {
                e.spell_catalog(&env.character, &track).unwrap_or_default()
            };
            let has_selected = list
                .iter()
                .any(|s| s.spell == q.spell && s.known && !s.prohibited);
            Ok((env, e, track, list, has_selected))
        })())
    };
    let mut anchors: Vec<(&str, &str)> = Vec::new();
    if let Some(Ok((_, _, _, _, has_selected))) = &preloaded {
        anchors.push(("track-select", "Track & spell"));
        if plan.is_some() {
            anchors.push(("result", "Operation result"));
        }
        if *has_selected {
            anchors.push(("cast-options", "Cast & prepare"));
        }
        anchors.push(("access", "Spell access"));
    }
    let mut out = ui::start(
        ui::Page::Spellcasting,
        &q.id,
        "Spellcasting",
        "Choose a casting track, then a spell. Preview uses saved remaining resources.",
        &anchors,
    );
    if !message.is_empty() {
        ui::notice(&mut out, message, is_error);
    }
    let context_links: Vec<(String, &str)> = if q.id.is_empty() {
        vec![
            ("/".into(), "Character overview"),
            ("/build".into(), "Build history"),
            ("/class-play".into(), "Encounter desk"),
            ("/workbench#casting".into(), "Advanced proofs"),
        ]
    } else {
        vec![
            (format!("/?id={}", url(&q.id)), "Character overview"),
            (format!("/build?id={}", url(&q.id)), "Build history"),
            (format!("/class-play?id={}", url(&q.id)), "Encounter desk"),
            (
                format!("/workbench?id={}#casting", url(&q.id)),
                "Advanced proofs",
            ),
        ]
    };
    let link_refs: Vec<(&str, &str)> = context_links
        .iter()
        .map(|(h, l)| (h.as_str(), *l))
        .collect();
    ui::character_bar(
        &mut out,
        state,
        "/spellcasting",
        &q.id,
        &[("track", &q.track)],
        &link_refs,
    );
    let result = (|| -> Result<(), String> {
        let Some(preloaded) = preloaded else {
            out.push_str(
                "<section><p>Select a character above or on the <a href=\"/\">Character page</a> first.</p></section>",
            );
            return Ok(());
        };
        let (env, e, track, mut list, _) = preloaded?;
        let d = &env.character;
        if track.is_empty() {
            let _ = write!(
                out,
                "<section id=\"track-select\"><h2>{}</h2><p class=\"muted\">This character currently has no spellcasting classes. Add a spellcasting class on the <a href=\"/build?id={}\">Build page</a> to preview or cast spells.</p></section>",
                escape(&d.name),
                url(&q.id)
            );
            return Ok(());
        }
        let s = e.evaluate(d);
        list.sort_by(|a, b| a.level.cmp(&b.level).then_with(|| a.spell.cmp(&b.spell)));
        let _ = write!(
            out,
            "<section id=\"track-select\"><h2>{}</h2><p><a href=\"/build?id={}\">Review acquisition qualifications</a>. This page validates the operation, not the complete build.</p><div class=\"grid\"><form method=\"get\" action=\"/spellcasting\"><input type=\"hidden\" name=\"id\" value=\"{}\"><label>Casting track<select name=\"track\">",
            escape(&d.name),
            url(&q.id),
            escape(&q.id)
        );
        for c in d.class_levels() {
            if e.pack()
                .classes
                .get(&c.class_id)
                .is_some_and(|c| c.spellcasting_ability.is_some())
            {
                let _ = write!(
                    out,
                    "<option {}>{}</option>",
                    if c.class_id == track { "selected" } else { "" },
                    escape(&c.class_id)
                );
            }
        }
        out.push_str("</select></label><button>Open casting track</button></form>");
        let _ = write!(
            out,
            "<form method=\"get\" action=\"/spellcasting#cast-options\"><input type=\"hidden\" name=\"id\" value=\"{}\"><input type=\"hidden\" name=\"track\" value=\"{}\"><label>Known spell<select name=\"spell\"><option value=\"\">Choose a spell</option>",
            escape(&q.id),
            escape(&track)
        );
        let mut by_level: BTreeMap<u32, Vec<_>> = BTreeMap::new();
        for sp in list.iter().filter(|sp| sp.known && !sp.prohibited) {
            by_level.entry(sp.level).or_default().push(sp);
        }
        for (lvl, group) in &by_level {
            let _ = write!(out, "<optgroup label=\"Level {lvl} ({})\">", group.len());
            for sp in group {
                let _ = write!(
                    out,
                    "<option value=\"{}\" {}>{} · {:?}</option>",
                    escape(&sp.spell),
                    if sp.spell == q.spell { "selected" } else { "" },
                    escape(&sp.spell),
                    sp.power
                );
            }
            out.push_str("</optgroup>");
        }
        out.push_str("</select></label><button>Open spell</button></form></div>");

        // Track summary & prepared copies ledger
        let cl = s
            .caster_levels
            .get(&track)
            .map(ToString::to_string)
            .unwrap_or_else(|| "—".into());
        let known_count = list.iter().filter(|sp| sp.known && !sp.prohibited).count();
        let preps: Vec<_> = d
            .preparations
            .iter()
            .filter(|p| {
                p.class_id
                    .as_deref()
                    .is_some_and(|c| c.eq_ignore_ascii_case(&track))
                    && p.times_memorized > 0
            })
            .collect();
        let spent_map = d.class_play.scene.resources.slots_spent.get(&track);
        let _ = write!(
            out,
            "<div class=\"combat-strip\"><div class=\"combat-cell\"><span>Active Track</span><strong>{}</strong><small class=\"muted\">Caster level {}</small></div><div class=\"combat-cell\"><span>Known &amp; Accessible</span><strong>{} spells</strong><small class=\"muted\">{} total on list</small></div><div class=\"combat-cell\"><span>Daily Preparations</span><strong>{} entries</strong><small class=\"muted\">{}</small></div></div>",
            escape(&track),
            escape(&cl),
            known_count,
            list.len(),
            preps.len(),
            if preps.is_empty() {
                "None recorded".to_string()
            } else {
                preps
                    .iter()
                    .map(|p| format!("{} ×{}", p.name, p.times_memorized))
                    .collect::<Vec<_>>()
                    .join(", ")
            }
        );
        if let Some(spent) = spent_map.filter(|m| !m.is_empty()) {
            let spent_summary = spent
                .iter()
                .map(|(lvl, cnt)| format!("L{lvl}: {cnt} spent"))
                .collect::<Vec<_>>()
                .join(" · ");
            let _ = write!(
                out,
                "<p class=\"muted\"><strong>Slots spent today ({}):</strong> {}</p>",
                escape(&track),
                escape(&spent_summary)
            );
        }
        out.push_str("</section>");

        if track.eq_ignore_ascii_case("Cleric") {
            match e.cleric_domain_preparation_options(d) {
                Ok(options) if !options.is_empty() => {
                    out.push_str("<section><h2>Additional domain preparation</h2><p>Preparation candidates only. Record ordinary preparations and their origins first. Selecting a domain-only spell here does not add it to ordinary spells known.</p><form method=post action=/spellcasting>");
                    for (key, value) in [
                        ("id", q.id.clone()),
                        ("track", track.clone()),
                        ("revision", d.class_play.revision.to_string()),
                    ] {
                        let _ = write!(
                            out,
                            "<input type=hidden name=\"{key}\" value=\"{}\">",
                            escape(&value)
                        );
                    }
                    out.push_str("<label>Domain preparation<select name=spell>");
                    for option in options {
                        let _ = write!(
                            out,
                            "<option value=\"{}\">{} · level {} · {}</option>",
                            escape(&option.spell),
                            escape(&option.spell),
                            option.level,
                            escape(&option.source)
                        );
                    }
                    out.push_str("</select></label>");
                    super::forms::input(
                        &mut out,
                        "Actual preparation and prayer source",
                        "domain_preparation_source",
                        "",
                        "text",
                    );
                    super::forms::checked(
                        &mut out,
                        "Actual preparation conditions completed",
                        "actual_domain_preparation",
                        false,
                    );
                    out.push_str("<button name=op value=prepare_domain>Prepare one additional domain copy</button></form></section>");
                }
                Err(error) => {
                    let _ = write!(
                        out,
                        "<p>Domain preparation unavailable: {}</p>",
                        escape(&error)
                    );
                }
                _ => {}
            }
        }

        if let Some(p) = plan {
            let r = &p.resolution;
            out.push_str(
                "<section id=\"result\"><h2>Operation result</h2><dl class=\"resolution-grid\">",
            );
            for (label, value) in [
                ("Spell type", format!("{:?}", r.power)),
                ("Effective level", r.effective_level.to_string()),
                (
                    "Slot paid",
                    format!("{} × level {}", r.paid_slots, r.paid_slot_level),
                ),
                ("Caster level", r.caster_level.to_string()),
                ("Save DC", r.save_dc.to_string()),
                ("Range", format!("{:?}", r.range)),
                ("Action", r.casting_time_note.clone()),
                ("Turning", r.turning_cost.to_string()),
            ] {
                let _ = write!(
                    out,
                    "<div><dt>{label}</dt><dd>{}</dd></div>",
                    escape(&value)
                );
            }
            out.push_str("</dl><ol>");
            for step in &p.steps {
                let _ = write!(
                    out,
                    "<li><strong>{}</strong>: <span class=\"decision {:?}\">{}</span> {}</li>",
                    escape(&step.subject),
                    step.status,
                    step.status.label(),
                    escape(&step.explanation)
                );
            }
            out.push_str("</ol></section>");
        }

        if let Some(s) = list
            .iter()
            .find(|s| s.spell == q.spell && s.known && !s.prohibited)
        {
            out.push_str(
                "<section id=\"cast-options\"><h2>Cast &amp; prepare</h2><form method=\"post\" action=\"/spellcasting\">",
            );
            for (key, value) in [
                ("id", q.id.clone()),
                ("track", track.clone()),
                ("spell", s.spell.clone()),
                ("revision", d.class_play.revision.to_string()),
            ] {
                let _ = write!(
                    out,
                    "<input type=\"hidden\" name=\"{key}\" value=\"{}\">",
                    escape(&value)
                );
            }
            let _ = write!(
                out,
                "<p>Selected: <strong>{}</strong> (Base level {}, {:?}, source: {})</p>",
                escape(&s.spell),
                s.level,
                s.power,
                escape(&s.source_list)
            );
            if e.pack()
                .classes
                .get(&track)
                .is_some_and(|c| c.casting_type == pcgen_core::CastingType::Prepared)
            {
                out.push_str("<fieldset><legend>Daily preparation</legend>");
                super::forms::input(
                    &mut out,
                    "Ordinary prepared copies (before daily expenditure)",
                    "copies",
                    "1",
                    "number",
                );
                out.push_str("<div><button class=\"btn-secondary\" name=\"op\" value=\"prepare\">Record preparations</button></div>");
                if track.eq_ignore_ascii_case("Cleric") {
                    super::forms::input(
                        &mut out,
                        "Actual domain preparation and prayer source",
                        "domain_preparation_source",
                        "",
                        "text",
                    );
                    super::forms::checked(
                        &mut out,
                        "Actual domain preparation conditions completed",
                        "actual_domain_preparation",
                        false,
                    );
                    out.push_str("<p>Record ordinary preparations and their slot origins first. This adds one extra domain copy at the selected spell's legal domain level; compatible cure/inflict alternatives require recorded original polarity.</p><div><button class=\"btn-secondary\" name=\"op\" value=\"prepare_domain\">Prepare one additional domain copy</button></div>");
                }
                out.push_str("</fieldset>");
            }
            out.push_str("<fieldset><legend>Metamagic &amp; delivery options</legend>");
            let mut available = Vec::new();
            let state_eff = e.apply_effects(d);
            for entity in &e.pack().entities {
                if let Some(rule) = entity.metadata.spell_rule {
                    if (pcgen_engine::effects::ability_matches_draft(e.pack(), d, entity)
                        || state_eff.active_abilities.contains(&entity.id.key))
                        && !matches!(
                            rule,
                            SpellRule::Heighten
                                | SpellRule::Earth
                                | SpellRule::Versatile
                                | SpellRule::DivineMetamagic
                        )
                        && !available.contains(&rule)
                    {
                        if let Some(meta_name) = serde_json::to_value(rule)
                            .ok()
                            .and_then(|v| v.as_str().map(str::to_owned))
                        {
                            available.push(rule);
                            super::forms::check(
                                &mut out,
                                &entity.name,
                                &format!("meta:{meta_name}"),
                            );
                        }
                    }
                }
            }
            if available.contains(&SpellRule::Sanctum) {
                super::forms::check(&mut out, "Inside the sanctum", "inside");
            }
            if d.level_in_class("Spellguard of Silverymoon") >= 4 {
                super::forms::check(
                    &mut out,
                    "Apply Spellguard (defensive personal arcane spells only)",
                    "spellguard",
                );
            }
            if d.level_in_class("War Weaver") >= 1 {
                super::forms::check(&mut out, "Cast through tapestry", "tapestry");
                super::forms::input(
                    &mut out,
                    "Recipient IDs, comma separated",
                    "recipients",
                    "",
                    "text",
                );
                super::forms::input(
                    &mut out,
                    "Shared spell option, if required",
                    "choice",
                    "",
                    "text",
                );
                if d.level_in_class("War Weaver") >= 2 {
                    super::forms::check(&mut out, "Store in quiescent weaving", "quiescent");
                }
            }
            if available.is_empty()
                && d.level_in_class("Spellguard of Silverymoon") < 4
                && d.level_in_class("War Weaver") < 1
            {
                out.push_str("<p class=\"muted\">No acquired metamagic or special delivery modifiers on this character.</p>");
            }
            out.push_str("</fieldset><button class=\"btn-secondary\" name=\"op\" value=\"preview\">Preview operation</button> <button name=\"op\" value=\"commit\">Cast &amp; spend resources</button></form><details><summary>Other casting tools</summary>");
            let _ = write!(
                out,
                "<p><a href=\"/workbench?id={}#casting\">Conditional entry proofs, Heighten, Earth Spell and advanced metamagic</a></p>",
                url(&q.id)
            );
            out.push_str("</details></section>");
        }
        out.push_str("<section id=\"access\"><h2>Spell access</h2><p>List access is separate from knowledge and preparation. Click any known spell to configure or preview it above.</p>");
        let (known_entries, other_entries): (Vec<_>, Vec<_>) =
            list.into_iter().partition(|sp| sp.known && !sp.prohibited);
        if known_entries.is_empty() {
            let _ = write!(
                out,
                "<p class=\"muted\">No known spells are currently recorded on the <strong>{}</strong> track. Record learned spells on the <a href=\"/build?id={}\">Build page</a> (with history) or <a href=\"/editor?id={}\">Flat studio</a> (without history).</p>",
                escape(&track),
                url(&q.id),
                url(&q.id)
            );
        } else {
            out.push_str("<div class=\"table-scroll\"><table><thead><tr><th>Spell</th><th>Level</th><th>Type</th><th>Known</th><th>Source list</th><th>Action</th></tr></thead><tbody>");
            for s in &known_entries {
                let action_cell = format!(
                    "<a href=\"/spellcasting?id={}&track={}&spell={}#cast-options\">Select →</a>",
                    url(&q.id),
                    url(&track),
                    url(&s.spell)
                );
                let _ = write!(
                    out,
                    "<tr><td>{}</td><td>{}</td><td>{:?}</td><td>Yes</td><td>{}</td><td>{}</td></tr>",
                    escape(&s.spell),
                    s.level,
                    s.power,
                    escape(&s.source_list),
                    action_cell
                );
            }
            out.push_str("</tbody></table></div>");
        }
        if !other_entries.is_empty() {
            let _ = write!(
                out,
                "<details><summary>Browse unlearned &amp; prohibited class list entries ({})</summary><div class=\"table-scroll\"><table><thead><tr><th>Spell</th><th>Level</th><th>Type</th><th>Status</th><th>Source list</th></tr></thead><tbody>",
                other_entries.len()
            );
            for s in &other_entries {
                let _ = write!(
                    out,
                    "<tr><td>{}</td><td>{}</td><td>{:?}</td><td>{}</td><td>{}</td></tr>",
                    escape(&s.spell),
                    s.level,
                    s.power,
                    if s.prohibited {
                        "Prohibited"
                    } else {
                        "Unlearned"
                    },
                    escape(&s.source_list)
                );
            }
            out.push_str("</tbody></table></div></details>");
        }
        out.push_str("</section>");
        Ok(())
    })();
    if let Err(e) = result {
        ui::notice(&mut out, &e, true);
    }
    ui::finish(
        &mut out,
        "Preview does not spend resources. A failed commit leaves resources unchanged.",
    );
    out
}

pub(super) async fn page(
    State(state): State<AppState>,
    Query(q): Query<Selection>,
) -> axum::response::Response {
    let flash = state.flash.take(q.flash);
    let id = q.id.clone();
    ui::render_blocking(ui::Page::Spellcasting, id, "Spellcasting", move || {
        let (msg, is_err, plan) = match &flash {
            Some(fl) => (fl.message.as_str(), fl.is_error, fl.cast_plan.as_ref()),
            None => ("", false, None),
        };
        render(&state, &q, msg, is_err, plan)
    })
    .await
}

pub(super) async fn action(
    State(state): State<AppState>,
    Form(f): Form<BTreeMap<String, String>>,
) -> axum::response::Response {
    let q = Selection {
        id: f.get("id").cloned().unwrap_or_default(),
        track: f.get("track").cloned().unwrap_or_default(),
        spell: f.get("spell").cloned().unwrap_or_default(),
        flash: None,
    };
    let preloaded = character_context::preload_engine(&state, &q.id).await.ok();
    let joined = {
        let lock = state.mutation_lock.clone();
        let _lock = lock.lock().await;
        let state_for_save = state.clone();
        let q_id = q.id.clone();
        let q_track = q.track.clone();
        let q_spell = q.spell.clone();
        tokio::task::spawn_blocking(
            move || -> Result<(String, Option<pcgen_engine::execution::CastPlan>), String> {
                let (mut env, e) = character_context::load_with_preloaded(
                    &state_for_save,
                    &q_id,
                    preloaded.as_ref(),
                )?;
                let revision = f
                    .get("revision")
                    .and_then(|s| s.parse::<u64>().ok())
                    .ok_or("Missing revision")?;
                if revision != env.character.class_play.revision {
                    return Err("Character changed; reload this form".into());
                }
                if f.get("op").is_some_and(|op| op == "prepare_domain") {
                    if !q_track.eq_ignore_ascii_case("Cleric") {
                        return Err("Domain preparation uses the Cleric track".into());
                    }
                    env.character = e.prepare_cleric_domain_spell(
                        &env.character,
                        &q_spell,
                        f.get("domain_preparation_source")
                            .map(String::as_str)
                            .unwrap_or(""),
                        f.contains_key("actual_domain_preparation"),
                    )?;
                    state_for_save
                        .repository
                        .replace_current(&env)
                        .map_err(|error| error.to_string())?;
                    return Ok((
                        "One additional domain copy prepared with its slot origin. No spell was cast."
                            .into(),
                        None,
                    ));
                }
                if f.get("op").is_some_and(|s| s == "prepare") {
                    let copies = f
                        .get("copies")
                        .and_then(|s| s.parse().ok())
                        .ok_or("Invalid preparation count")?;
                    env.character =
                        e.prepare_spell(&env.character, &q_track, &q_spell, copies)?;
                    state_for_save
                        .repository
                        .replace_current(&env)
                        .map_err(|e| e.to_string())?;
                    return Ok(("Preparations recorded. No spell was cast.".into(), None));
                }
                let mut r = CastRequest {
                    class_id: q_track.clone(),
                    spell: q_spell.clone(),
                    inside_sanctum: f.contains_key("inside"),
                    spellguard_touch: f.contains_key("spellguard"),
                    tapestry: f.contains_key("tapestry"),
                    quiescent: f.contains_key("quiescent"),
                    ..Default::default()
                };
                for key in f.keys() {
                    if let Some(rule) = key.strip_prefix("meta:") {
                        r.metamagic.push(
                            serde_json::from_value(serde_json::Value::String(rule.into()))
                                .map_err(|_| "Unknown metamagic")?,
                        );
                    }
                }
                if r.tapestry {
                    r.tapestry_targets = Some(TapestryTargets {
                        recipients: f
                            .get("recipients")
                            .map(|s| {
                                s.split(',')
                                    .map(str::trim)
                                    .filter(|s| !s.is_empty())
                                    .map(str::to_owned)
                                    .collect()
                            })
                            .unwrap_or_default(),
                        choice: f.get("choice").filter(|s| !s.trim().is_empty()).cloned(),
                    });
                }
                let plan = e.plan_cast(&env.character, &r)?;
                let message = if f.get("op").is_some_and(|s| s == "commit") {
                    let result = e.execute_cast(&env.character, &r, revision)?;
                    env.character.class_play = result.state;
                    state_for_save
                        .repository
                        .replace_current(&env)
                        .map_err(|e| e.to_string())?;
                    result.facts.join(" ")
                } else {
                    "Preview only. No resources spent.".into()
                };
                Ok((message, Some(plan)))
            },
        )
        .await
    };
    let entry = match joined {
        Ok(Ok((message, cast_plan))) => super::flash::FlashEntry {
            message,
            is_error: false,
            cast_plan,
            ..Default::default()
        },
        Ok(Err(e)) => super::flash::FlashEntry {
            message: format!("Cannot execute: {e}"),
            is_error: true,
            ..Default::default()
        },
        Err(e) => super::flash::FlashEntry {
            message: format!("Cannot execute: blocking task failed: {e}"),
            is_error: true,
            ..Default::default()
        },
    };
    let tok_s = state.flash.put(entry).to_string();
    super::flash::see_other(super::flash::redirect_url(
        "/spellcasting",
        [
            ("id", q.id.as_str()),
            ("track", q.track.as_str()),
            ("spell", q.spell.as_str()),
            ("flash", tok_s.as_str()),
        ],
    ))
}
