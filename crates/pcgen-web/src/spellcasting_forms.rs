//! Casting-track-first ordinary forms with server-side pagination and domain-granular notices.
//! No browser-side rules or caller-owned resource balances.

use super::form_spec::{
    DetailsSpec, FieldBuilder, FormSpec, InputSpec, SectionSpec, SelectGroup, SelectOption,
    SubmitSpec, TableSpec,
};
use super::ui::{escape, url};
use super::*;
use axum::Form;
use pcgen_core::magic::*;
use pcgen_engine::magic::AccessibleSpell;
use pcgen_engine::snapshot::SnapshotDomain;
use std::{collections::BTreeMap, fmt::Write};

const DEFAULT_SPELLS_PER_PAGE: usize = 25;

#[derive(Default, Deserialize)]
pub(super) struct Selection {
    #[serde(default)]
    id: String,
    #[serde(default)]
    track: String,
    #[serde(default)]
    spell: String,
    #[serde(default)]
    q: String,
    #[serde(default)]
    page: Option<usize>,
    #[serde(default)]
    per_page: Option<usize>,
    #[serde(default)]
    flash: Option<u64>,
}

fn per_page_options(selected: usize) -> Vec<SelectOption> {
    let mut sizes = vec![10, 25, 50, 100];
    if !sizes.contains(&selected) {
        sizes.push(selected);
        sizes.sort_unstable();
    }
    sizes
        .into_iter()
        .map(|n| SelectOption::new(n.to_string(), format!("{n} / page")).selected(n == selected))
        .collect()
}

fn render_track_selector_section(
    out: &mut String,
    q: &Selection,
    d: &CharacterDraft,
    e: &Engine,
    s: &pcgen_engine::CharacterSnapshot,
    track: &str,
    list: &[AccessibleSpell],
) {
    let spell_ok = s.is_domain_available(SnapshotDomain::Spellcasting);
    let _ = write!(
        out,
        "<section id=\"track-select\"><h2>{}</h2><p><a href=\"/build?id={}\">Review acquisition qualifications</a>. This page validates the operation, not the complete build.</p>",
        escape(&d.name),
        url(&q.id),
    );
    if !spell_ok {
        ui::domain_warning_banner(
            out,
            SnapshotDomain::Spellcasting,
            &s.domain_validity(SnapshotDomain::Spellcasting),
        );
    } else if !s.is_available() {
        ui::partial_domain_summary(out, s);
    }

    let track_options: Vec<SelectOption> = d
        .class_levels()
        .into_iter()
        .filter(|c| {
            e.pack()
                .classes
                .get(&c.class_id)
                .is_some_and(|def| def.spellcasting_ability.is_some())
        })
        .map(|c| SelectOption::same(&c.class_id).selected(c.class_id == track))
        .collect();

    let mut by_level: BTreeMap<u32, Vec<&AccessibleSpell>> = BTreeMap::new();
    for sp in list.iter().filter(|sp| sp.known && !sp.prohibited) {
        by_level.entry(sp.level).or_default().push(sp);
    }
    let spell_groups: Vec<SelectGroup> = by_level
        .iter()
        .map(|(lvl, group)| {
            SelectGroup::new(
                format!("Level {lvl} ({})", group.len()),
                group.iter().map(|sp| {
                    SelectOption::new(&sp.spell, format!("{} · {:?}", sp.spell, sp.power))
                        .selected(sp.spell == q.spell)
                }),
            )
        })
        .collect();

    out.push_str("<div class=\"grid\">");
    FormSpec::plain_get("/spellcasting", "Open casting track")
        .hidden("id", &q.id)
        .select("Casting track", "track", track_options)
        .render_plain(out);
    FormSpec::plain_get("/spellcasting#cast-options", "Open spell")
        .hidden("id", &q.id)
        .hidden("track", track)
        .grouped_select(
            "Known spell",
            "spell",
            [SelectOption::new("", "Choose a spell")],
            spell_groups,
            [],
        )
        .render_plain(out);
    out.push_str("</div>");

    let cl = if spell_ok {
        s.caster_levels
            .get(track)
            .map(ToString::to_string)
            .unwrap_or_else(|| "—".into())
    } else {
        "Unavailable".into()
    };
    let known_count = list.iter().filter(|sp| sp.known && !sp.prohibited).count();
    let preps: Vec<_> = d
        .preparations
        .iter()
        .filter(|p| {
            p.class_id
                .as_deref()
                .is_some_and(|c| c.eq_ignore_ascii_case(track))
                && p.times_memorized > 0
        })
        .collect();
    let preps_note = if preps.is_empty() {
        "None recorded".to_string()
    } else {
        preps
            .iter()
            .map(|p| format!("{} ×{}", p.name, p.times_memorized))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let _ = write!(
        out,
        "<div class=\"combat-strip\"><div class=\"combat-cell\"><span>Active Track</span><strong>{}</strong><small class=\"muted\">Caster level {}</small></div><div class=\"combat-cell\"><span>Known &amp; Accessible</span><strong>{} spells</strong><small class=\"muted\">{} total on list</small></div><div class=\"combat-cell\"><span>Daily Preparations</span><strong>{} entries</strong><small class=\"muted\">{}</small></div></div>",
        escape(track),
        escape(&cl),
        known_count,
        list.len(),
        preps.len(),
        escape(&preps_note)
    );
    if let Some(spent) = d
        .class_play
        .scene
        .resources
        .slots_spent
        .get(track)
        .filter(|m| !m.is_empty())
    {
        let spent_summary = spent
            .iter()
            .map(|(lvl, cnt)| format!("L{lvl}: {cnt} spent"))
            .collect::<Vec<_>>()
            .join(" · ");
        let _ = write!(
            out,
            "<p class=\"muted\"><strong>Slots spent today ({}):</strong> {}</p>",
            escape(track),
            escape(&spent_summary)
        );
    }
    out.push_str("</section>");
}

fn render_cleric_domain_prep(
    out: &mut String,
    q: &Selection,
    d: &CharacterDraft,
    e: &Engine,
    track: &str,
) {
    if !track.eq_ignore_ascii_case("Cleric") {
        return;
    }
    match e.cleric_domain_preparation_options(d) {
        Ok(options) if !options.is_empty() => {
            let select_opts = options.into_iter().map(|opt| {
                SelectOption::new(
                    &opt.spell,
                    format!("{} · level {} · {}", opt.spell, opt.level, opt.source),
                )
            });
            SectionSpec::new("domain-prep", "Additional domain preparation")
                .intro("Preparation candidates only. Record ordinary preparations and their origins first. Selecting a domain-only spell here does not add it to ordinary spells known.")
                .render(out, |out| {
                    FormSpec::plain(
                        "/spellcasting",
                        vec![SubmitSpec::named(
                            "op",
                            "prepare_domain",
                            "Prepare one additional domain copy",
                        )],
                    )
                    .hidden("id", &q.id)
                    .hidden("track", track)
                    .hidden("revision", d.class_play.revision.to_string())
                    .select("Domain preparation", "spell", select_opts)
                    .text(
                        "Actual preparation and prayer source",
                        "domain_preparation_source",
                        "",
                    )
                    .check(
                        "Actual preparation conditions completed",
                        "actual_domain_preparation",
                    )
                    .render_plain(out);
                });
        }
        Err(error) => {
            let form_err = forms::FormError::from(error);
            let _ = write!(
                out,
                "<p>Domain preparation unavailable: {} {}</p>",
                ui::decision_badge_html(form_err.notice_badge()),
                escape(&form_err.to_string())
            );
        }
        _ => {}
    }
}

fn render_cast_plan_section(out: &mut String, p: &pcgen_engine::execution::CastPlan) {
    let r = &p.resolution;
    SectionSpec::new("result", "Operation result").render(out, |out| {
        out.push_str("<dl class=\"resolution-grid\">");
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
        out.push_str("</ol>");
    });
}

fn render_cast_options_section(
    out: &mut String,
    q: &Selection,
    d: &CharacterDraft,
    e: &Engine,
    track: &str,
    selected: &AccessibleSpell,
) {
    let is_prepared = e
        .pack()
        .classes
        .get(track)
        .is_some_and(|c| c.casting_type == pcgen_core::CastingType::Prepared);
    let is_cleric = track.eq_ignore_ascii_case("Cleric");
    let mut metamagic_checks: Vec<(String, String)> = Vec::new();
    let mut available_rules = Vec::new();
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
                && !available_rules.contains(&rule)
            {
                if let Some(meta_name) = serde_json::to_value(rule)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_owned))
                {
                    available_rules.push(rule);
                    metamagic_checks.push((entity.name.clone(), format!("meta:{meta_name}")));
                }
            }
        }
    }
    let has_sanctum = available_rules.contains(&SpellRule::Sanctum);
    let has_spellguard = d.level_in_class("Spellguard of Silverymoon") >= 4;
    let has_war_weaver = d.level_in_class("War Weaver") >= 1;
    let has_quiescent = d.level_in_class("War Weaver") >= 2;

    let selected_html = format!(
        "<p>Selected: <strong>{}</strong> (Base level {}, {:?}, source: {})</p>",
        escape(&selected.spell),
        selected.level,
        selected.power,
        escape(&selected.source_list)
    );

    SectionSpec::new("cast-options", "Cast & prepare").render(out, |out| {
        FormSpec::plain(
            "/spellcasting",
            vec![
                SubmitSpec::named("op", "preview", "Preview operation").class("btn-secondary"),
                SubmitSpec::named("op", "commit", "Cast & spend resources"),
            ],
        )
        .hidden("id", &q.id)
        .hidden("track", track)
        .hidden("spell", &selected.spell)
        .hidden("revision", d.class_play.revision.to_string())
        .raw_html(selected_html)
        .when(is_prepared, |f| {
            f.fieldset("Daily preparation", |fs| {
                fs.number(
                    "Ordinary prepared copies (before daily expenditure)",
                    "copies",
                    "1",
                )
                .raw_html(r#"<div><button class="btn-secondary" name="op" value="prepare">Record preparations</button></div>"#)
                .when(is_cleric, |fs| {
                    fs.text(
                        "Actual domain preparation and prayer source",
                        "domain_preparation_source",
                        "",
                    )
                    .check(
                        "Actual domain preparation conditions completed",
                        "actual_domain_preparation",
                    )
                    .paragraph("Record ordinary preparations and their slot origins first. This adds one extra domain copy at the selected spell's legal domain level; compatible cure/inflict alternatives require recorded original polarity.")
                    .raw_html(r#"<div><button class="btn-secondary" name="op" value="prepare_domain">Prepare one additional domain copy</button></div>"#)
                })
            })
        })
        .fieldset("Metamagic & delivery options", |fs| {
            fs.for_each(metamagic_checks.iter(), |fs, (label, name)| {
                fs.check(label, name)
            })
            .when(has_sanctum, |fs| fs.check("Inside the sanctum", "inside"))
            .when(has_spellguard, |fs| {
                fs.check(
                    "Apply Spellguard (defensive personal arcane spells only)",
                    "spellguard",
                )
            })
            .when(has_war_weaver, |fs| {
                fs.check("Cast through tapestry", "tapestry")
                    .text("Recipient IDs, comma separated", "recipients", "")
                    .text("Shared spell option, if required", "choice", "")
                    .when(has_quiescent, |fs| {
                        fs.check("Store in quiescent weaving", "quiescent")
                    })
            })
            .when(
                metamagic_checks.is_empty() && !has_spellguard && !has_war_weaver,
                |fs| {
                    fs.raw_html(
                        "<p class=\"muted\">No acquired metamagic or special delivery modifiers on this character.</p>",
                    )
                },
            )
        })
        .render_plain(out);

        DetailsSpec::new("Other casting tools").render(out, |out| {
            let _ = write!(
                out,
                "<p><a href=\"/workbench?id={}#casting\">Conditional entry proofs, Heighten, Earth Spell and advanced metamagic</a></p>",
                url(&q.id)
            );
        });
    });
}

fn matches_spell_query(sp: &AccessibleSpell, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    sp.spell.to_ascii_lowercase().contains(needle)
        || sp.source_list.to_ascii_lowercase().contains(needle)
        || sp.level.to_string() == needle
}

fn render_spell_access_section(
    out: &mut String,
    q: &Selection,
    track: &str,
    list: Vec<AccessibleSpell>,
) {
    let needle = q.q.trim().to_ascii_lowercase();
    let selected_per_page = q.per_page.unwrap_or(DEFAULT_SPELLS_PER_PAGE).clamp(1, 200);
    let (all_known, all_other): (Vec<_>, Vec<_>) =
        list.into_iter().partition(|sp| sp.known && !sp.prohibited);
    let known_entries: Vec<_> = all_known
        .iter()
        .filter(|sp| matches_spell_query(sp, &needle))
        .collect();
    let other_entries: Vec<_> = all_other
        .iter()
        .filter(|sp| matches_spell_query(sp, &needle))
        .collect();

    SectionSpec::new("access", "Spell access")
        .intro("List access is separate from knowledge and preparation. Click any known spell to configure or preview it above.")
        .render(out, |out| {
            FormSpec::plain_get("/spellcasting#access", "Filter spells")
                .class("library-filter")
                .hidden("id", &q.id)
                .hidden("track", track)
                .hidden("spell", &q.spell)
                .input(
                    InputSpec::new("Search spells", "q", &q.q, "search")
                        .placeholder("Spell name, source, or level"),
                )
                .select("Per page", "per_page", per_page_options(selected_per_page))
                .render_plain(out);

            let nav_params = [
                ("id", q.id.as_str()),
                ("track", track),
                ("spell", q.spell.as_str()),
                ("q", q.q.trim()),
            ];

            if all_known.is_empty() {
                let _ = write!(
                    out,
                    "<p class=\"muted\">No known spells are currently recorded on the <strong>{}</strong> track. Record learned spells on the <a href=\"/build?id={}\">Build page</a> (with history) or <a href=\"/editor?id={}\">Flat studio</a> (without history).</p>",
                    escape(track),
                    url(&q.id),
                    url(&q.id)
                );
            } else if known_entries.is_empty() {
                let _ = write!(
                    out,
                    "<p class=\"muted\">No known spells matched &ldquo;{}&rdquo;.</p>",
                    escape(q.q.trim())
                );
            } else {
                let known_window = ui::paginate(
                    known_entries.len(),
                    q.page,
                    q.per_page,
                    DEFAULT_SPELLS_PER_PAGE,
                );
                ui::pagination_nav(
                    out,
                    "Known spells pagination",
                    "/spellcasting",
                    "access",
                    &nav_params,
                    &known_window,
                );
                out.push_str("<div class=\"table-scroll\"><table><thead><tr><th>Spell</th><th>Level</th><th>Type</th><th>Known</th><th>Source list</th><th>Action</th></tr></thead><tbody>");
                for s in &known_entries[known_window.start..known_window.end] {
                    let action_cell = format!(
                        "<a href=\"/spellcasting?id={}&amp;track={}&amp;spell={}#cast-options\">Select →</a>",
                        url(&q.id),
                        url(track),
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

            if !all_other.is_empty() {
                let other_window = ui::paginate(
                    other_entries.len(),
                    q.page,
                    q.per_page,
                    DEFAULT_SPELLS_PER_PAGE,
                );
                let summary = if needle.is_empty() {
                    format!(
                        "Browse unlearned & prohibited class list entries ({})",
                        all_other.len()
                    )
                } else {
                    format!(
                        "Browse unlearned & prohibited class list entries ({} matching of {})",
                        other_entries.len(),
                        all_other.len()
                    )
                };
                DetailsSpec::new(summary)
                    .open(!needle.is_empty() && !other_entries.is_empty())
                    .render(out, |out| {
                        ui::pagination_nav(
                            out,
                            "Available spells pagination",
                            "/spellcasting",
                            "access",
                            &nav_params,
                            &other_window,
                        );
                        let mut table = TableSpec::new([
                            "Spell",
                            "Level",
                            "Type",
                            "Status",
                            "Source list",
                        ])
                        .empty_message("No unlearned or prohibited spells matched the search filter.");
                        for s in &other_entries[other_window.start..other_window.end] {
                            let status = if s.prohibited {
                                "Prohibited"
                            } else {
                                "Unlearned"
                            };
                            table = table.row([
                                s.spell.as_str(),
                                &s.level.to_string(),
                                &format!("{:?}", s.power),
                                status,
                                s.source_list.as_str(),
                            ]);
                        }
                        table.render(out);
                    });
            }
        });
}

fn render(state: &AppState, q: &Selection, flash: Option<&super::flash::FlashEntry>) -> String {
    let plan = flash.and_then(|fl| fl.cast_plan.as_ref());
    let preloaded = if q.id.is_empty() {
        None
    } else {
        Some((|| -> forms::FormResult<_> {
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
    if let Some(fl) = flash {
        ui::notice_flash(&mut out, fl);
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
    let result = (|| -> forms::FormResult<()> {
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
        render_track_selector_section(&mut out, q, d, &e, &s, &track, &list);
        render_cleric_domain_prep(&mut out, q, d, &e, &track);
        if let Some(p) = plan {
            render_cast_plan_section(&mut out, p);
        }
        if let Some(selected) = list
            .iter()
            .find(|sp| sp.spell == q.spell && sp.known && !sp.prohibited)
        {
            render_cast_options_section(&mut out, q, d, &e, &track, selected);
        }
        render_spell_access_section(&mut out, q, &track, list);
        Ok(())
    })();
    if let Err(e) = result {
        ui::notice_form_error(&mut out, &e);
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
        render(&state, &q, flash.as_ref())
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
        ..Default::default()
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
            move || -> forms::FormResult<(String, Option<pcgen_engine::execution::CastPlan>)> {
                let (mut env, e) = character_context::load_with_preloaded(
                    &state_for_save,
                    &q_id,
                    preloaded.as_ref(),
                )?;
                let revision = f
                    .get("revision")
                    .and_then(|s| s.parse::<u64>().ok())
                    .ok_or_else(|| forms::FormError::invalid_field("Missing revision"))?;
                if revision != env.character.class_play.revision {
                    return Err(forms::FormError::conflict(
                        "Character changed; reload this form",
                    ));
                }
                if f.get("op").is_some_and(|op| op == "prepare_domain") {
                    if !q_track.eq_ignore_ascii_case("Cleric") {
                        return Err(forms::FormError::invalid_field(
                            "Domain preparation uses the Cleric track",
                        ));
                    }
                    env.character = e.prepare_cleric_domain_spell(
                        &env.character,
                        &q_spell,
                        f.get("domain_preparation_source")
                            .map(String::as_str)
                            .unwrap_or(""),
                        f.contains_key("actual_domain_preparation"),
                    )?;
                    crate::save_with_history(&state_for_save.repository, &env)?;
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
                        .ok_or_else(|| forms::FormError::invalid_field("Invalid preparation count"))?;
                    env.character =
                        e.prepare_spell(&env.character, &q_track, &q_spell, copies)?;
                    crate::save_with_history(&state_for_save.repository, &env)?;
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
                                .map_err(|_| forms::FormError::invalid_field("Unknown metamagic"))?,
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
                    let facts = result.apply_to(&mut env.character);
                    crate::save_with_history(&state_for_save.repository, &env)?;
                    facts.join(" ")
                } else {
                    "Preview only. No resources spent.".into()
                };
                Ok((message, Some(plan)))
            },
        )
        .await
    };
    let entry = match joined {
        Ok(Ok((message, cast_plan))) => {
            let mut fl = super::flash::FlashEntry::ok(message);
            fl.cast_plan = cast_plan;
            fl
        }
        Ok(Err(e)) => super::flash::FlashEntry::from_form_error("Cannot execute", &e),
        Err(e) => super::flash::FlashEntry::blocking_failed("Cannot execute", &e),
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
