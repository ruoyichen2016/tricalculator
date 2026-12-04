use super::ui::{escape, url};
use super::*;
use std::fmt::Write;

fn render(state: &AppState, q: &character_context::CharacterQuery) -> String {
    let loaded = if q.id.is_empty() {
        None
    } else {
        Some(character_context::load(state, &q.id))
    };
    let evaluated = loaded
        .as_ref()
        .and_then(|res| res.as_ref().ok())
        .map(|(env, engine)| engine.evaluate(&env.character));
    let show_non_vancian = evaluated
        .as_ref()
        .is_some_and(|s| s.is_available() && non_vancian_forms::has_snapshot_subsystems(s));
    let mut anchors: Vec<(&str, &str)> = if matches!(&loaded, Some(Ok(_))) {
        vec![
            ("summary", "Overview"),
            ("attention", "Needs attention"),
            ("sheet", "Abilities & combat"),
            ("classes", "Class levels"),
            ("skills", "Feats & skills"),
        ]
    } else {
        Vec::new()
    };
    if show_non_vancian {
        anchors.insert(3, ("non-vancian", "Non-Vancian"));
    }
    let mut out = ui::start(
        ui::Page::Workbench,
        &q.id,
        "Character",
        "Current values, acquisition status and the next useful action.",
        &anchors,
    );
    if q.id.is_empty() {
        out.push_str("<section><h2>Start or open a character</h2><div class=\"directory-grid\"><a class=\"directory-card\" href=\"/build\"><strong>Create with build history →</strong><small>Recommended: level-by-level chronological feat, skill and class entry audit.</small></a><a class=\"directory-card\" href=\"/editor\"><strong>Quick flat studio →</strong><small>Configure a current-projection sheet directly without historical ordering.</small></a><a class=\"directory-card\" href=\"/cases\"><strong>Audit 81 extreme cases →</strong><small>Inspect stress probes and 20-level CharOp / MinMax builds.</small></a><a class=\"directory-card\" href=\"/classes\"><strong>Browse 200 class tables →</strong><small>Read base &amp; prestige progression tables and coverage limits.</small></a></div>");
        if let Ok(items) = state.repository.list() {
            let is_probe = |id: &str| {
                id.contains("-probe") || id.starts_with("wsl-") || id.starts_with("rainbow-")
            };
            let (probes, regular): (Vec<_>, Vec<_>) =
                items.into_iter().partition(|item| is_probe(&item.id));
            if !regular.is_empty() {
                let _ = write!(
                    out,
                    "<h3>Saved characters ({})</h3><div class=\"directory-grid\">",
                    regular.len()
                );
                for item in &regular {
                    let classes = if item.class_ids.is_empty() {
                        "No class levels".to_string()
                    } else {
                        item.class_ids.join(" / ")
                    };
                    let _ = write!(
                        out,
                        "<a class=\"directory-card\" href=\"/?id={}\"><strong>{}</strong><small>Level {} · {}</small></a>",
                        url(&item.id),
                        escape(&item.name),
                        item.total_level,
                        escape(&classes)
                    );
                }
                out.push_str("</div>");
            }
            if !probes.is_empty() {
                let _ = write!(
                    out,
                    "<details><summary>Engine &amp; regression probe fixtures ({})</summary><div class=\"directory-grid\">",
                    probes.len()
                );
                for item in &probes {
                    let classes = if item.class_ids.is_empty() {
                        "No class levels".to_string()
                    } else {
                        item.class_ids.join(" / ")
                    };
                    let _ = write!(
                        out,
                        "<a class=\"directory-card\" href=\"/?id={}\"><strong>{}</strong><small>Level {} · {}</small></a>",
                        url(&item.id),
                        escape(&item.name),
                        item.total_level,
                        escape(&classes)
                    );
                }
                out.push_str("</div></details>");
            }
        }
        out.push_str("</section>");
    } else {
        ui::character_bar(
            &mut out,
            state,
            "/",
            &q.id,
            &[],
            &[
                ("/build", "Create with history +"),
                ("/editor", "Flat studio +"),
                ("/cases", "Extreme cases"),
            ],
        );
    }
    if let Some(load_result) = loaded {
        let result = (|| -> Result<(), String> {
            let (env, e) = load_result?;
            let d = &env.character;
            let s = evaluated.unwrap_or_else(|| e.evaluate(d));
            let audit = e.audit_build(d);
            let tags_badge = if audit.tags.is_empty() {
                String::new()
            } else {
                format!(
                    " · {}",
                    audit
                        .tags
                        .iter()
                        .map(|t| format!(
                            "<span class=\"badge badge-{}\">{}</span>",
                            t.label().to_lowercase(),
                            escape(t.label())
                        ))
                        .collect::<Vec<_>>()
                        .join(" ")
                )
            };
            let primary_status = audit.verified_status();
            let status_class = format!("{primary_status:?}");
            let identity_parts = if d.alignment.trim().is_empty() {
                format!("{} · Level {}", escape(&d.race_id), s.total_level)
            } else {
                format!(
                    "{} · {} · Level {}",
                    escape(&d.race_id),
                    escape(&d.alignment),
                    s.total_level
                )
            };
            let track_count = s.caster_levels.len();
            let track_label = if track_count == 1 {
                "1 track".to_string()
            } else {
                format!("{track_count} tracks")
            };
            let _ = write!(
                out,
                "<section id=\"summary\" class=\"overview\"><div class=\"section-heading\"><div><p class=\"eyebrow\">ACTIVE CHARACTER</p><h2>{}</h2></div><div class=\"heading-actions\"><a class=\"text-link\" href=\"/build?id={}\">Edit build history →</a><a class=\"text-link\" href=\"/class-play?id={}\">Open encounter desk →</a></div></div><p>{}{}</p><p class=\"status-summary\"><span class=\"status-item\">Acquisition status: <span class=\"decision {}\"><strong>{}</strong></span></span><span class=\"status-item\">Derived snapshot: <strong>{}</strong></span></p><div class=\"metrics\">",
                escape(&d.name),
                url(&q.id),
                url(&q.id),
                identity_parts,
                tags_badge,
                escape(&status_class),
                primary_status.label(),
                if s.is_available() {
                    "Available"
                } else {
                    "Unavailable (blocked by diagnostics)"
                }
            );
            for (label, value, path) in [
                ("Build", format!("{} levels", d.total_level()), "/build"),
                (
                    "Hit points",
                    if s.is_available() {
                        s.hit_points.to_string()
                    } else {
                        "Unavailable".into()
                    },
                    "/class-play",
                ),
                (
                    "Base attack",
                    if s.is_available() {
                        format!("{:+}", s.base_attack_bonus)
                    } else {
                        "Unavailable".into()
                    },
                    "/class-play",
                ),
                ("Spellcasting", track_label, "/spellcasting"),
            ] {
                ui::metric(
                    &mut out,
                    label,
                    &value,
                    &format!("{path}?id={}", url(&q.id)),
                );
            }
            out.push_str("</div></section>");

            out.push_str("<section id=\"attention\"><h2>Needs attention</h2>");
            let non_satisfied: Vec<_> = audit
                .decisions
                .iter()
                .filter(|c| {
                    c.status != pcgen_core::build::DecisionStatus::Satisfied
                        && !(c.level == 0 && c.subject == "Coverage")
                })
                .take(12)
                .collect();
            if non_satisfied.is_empty() && s.diagnostics.is_empty() {
                out.push_str("<p class=\"muted\">All checked acquisition steps are satisfied and no engine diagnostics were reported.</p>");
            } else {
                out.push_str("<ul>");
                for check in non_satisfied {
                    let tag_prefix = if check.tags.is_empty() {
                        String::new()
                    } else {
                        format!(
                            " [{}]",
                            check
                                .tags
                                .iter()
                                .map(|t| t.label())
                                .collect::<Vec<_>>()
                                .join(", ")
                        )
                    };
                    let _ = write!(
                        out,
                        "<li><a href=\"/build?id={}&level={}\">Level {} · {}</a>: <span class=\"decision {:?}\">{}</span>{} <span class=\"decision-explanation\">{}</span></li>",
                        url(&q.id),
                        check.level.max(1),
                        check.level,
                        escape(&check.subject),
                        check.status,
                        check.status.label(),
                        escape(&tag_prefix),
                        escape(&check.explanation)
                    );
                }
                for error in &s.diagnostics {
                    let _ = write!(
                        out,
                        "<li><strong>Diagnostic</strong>: {}</li>",
                        escape(error)
                    );
                }
                out.push_str("</ul>");
            }
            out.push_str("</section>");

            out.push_str("<section id=\"sheet\"><h2>Abilities &amp; combat statistics</h2>");
            if s.is_available() {
                out.push_str("<div class=\"stat-grid\">");
                for stat in ["STR", "DEX", "CON", "INT", "WIS", "CHA"] {
                    let score = s
                        .stats
                        .get(stat)
                        .or_else(|| d.stats.get(stat))
                        .copied()
                        .unwrap_or(10);
                    let modifier = (score - 10).div_euclid(2);
                    let base_note = d
                        .build_history
                        .as_ref()
                        .and_then(|h| h.initial_stats.get(stat))
                        .filter(|&&init| init != score)
                        .map(|init| format!("<span class=\"stat-base\">Origin {init}</span>"))
                        .unwrap_or_default();
                    let _ = write!(
                        out,
                        "<div class=\"stat-card\"><span class=\"stat-label\">{stat}</span><strong class=\"stat-score\">{score}</strong><span class=\"stat-mod\">{modifier:+}</span>{base_note}</div>"
                    );
                }
                out.push_str("</div><div class=\"combat-strip\">");
                let fort = s.saves.get("Fortitude").copied().unwrap_or(0);
                let reflex = s.saves.get("Reflex").copied().unwrap_or(0);
                let will = s.saves.get("Will").copied().unwrap_or(0);
                for (label, primary, sub) in [
                    (
                        "Armor Class",
                        format!("{}", s.armor_class),
                        format!("Touch {} · Flat-footed {}", s.touch_ac, s.flat_footed_ac),
                    ),
                    (
                        "Saving Throws",
                        format!("Fort {fort:+} · Ref {reflex:+} · Will {will:+}"),
                        "Total save modifiers".to_string(),
                    ),
                    (
                        "Initiative",
                        format!("{:+}", s.initiative),
                        "DEX + misc modifiers".to_string(),
                    ),
                    (
                        "Attack Totals",
                        format!("Melee {:+} · Ranged {:+}", s.melee_attack, s.ranged_attack),
                        format!(
                            "BAB {:+} · Grapple {:+}",
                            s.base_attack_bonus, s.grapple_attack
                        ),
                    ),
                    (
                        "Budgets & Pools",
                        format!("{} skill pts · {} feats", s.skill_points, s.feat_slots),
                        format!("{} active abilities", s.active_abilities.len()),
                    ),
                ] {
                    let _ = write!(
                        out,
                        "<div class=\"combat-cell\"><span>{}</span><strong>{}</strong><small class=\"muted\">{}</small></div>",
                        escape(label),
                        escape(&primary),
                        escape(&sub)
                    );
                }
                if s.spell_resistance.is_some()
                    || !s.damage_reduction.is_empty()
                    || !s.vision.is_empty()
                {
                    let sr = s
                        .spell_resistance
                        .map(|v| format!("SR {v}"))
                        .unwrap_or_else(|| "SR —".into());
                    let dr = if s.damage_reduction.is_empty() {
                        "DR —".into()
                    } else {
                        format!("DR {}", s.damage_reduction.join(", "))
                    };
                    let vis = if s.vision.is_empty() {
                        "Normal vision".into()
                    } else {
                        s.vision.join(", ")
                    };
                    let _ = write!(
                        out,
                        "<div class=\"combat-cell\"><span>Traits &amp; Senses</span><strong>{} · {}</strong><small class=\"muted\">{}</small></div>",
                        escape(&sr),
                        escape(&dr),
                        escape(&vis)
                    );
                }
                out.push_str("</div>");
            } else {
                out.push_str("<p class=\"error\">Derived combat and ability totals are currently unavailable because the engine reported unresolved diagnostics. Resolve the items in Needs attention above.</p>");
            }
            out.push_str("</section>");
            if s.is_available() {
                render_non_vancian_summary(&mut out, &q.id, &s);
            }

            out.push_str("<section id=\"classes\"><h2>Class levels</h2><div class=\"table-scroll\"><table><thead><tr><th>Class</th><th>Actual level</th><th>Caster level (not class level)</th><th>Recorded HP rolls</th></tr></thead><tbody>");
            for c in d.class_levels() {
                let hp_rolls = c
                    .hit_points_by_level
                    .iter()
                    .map(|r| r.map(|n| n.to_string()).unwrap_or_else(|| "—".into()))
                    .collect::<Vec<_>>()
                    .join(", ");
                let _ = write!(
                    out,
                    "<tr><td><a href=\"/classes?id={}&class={}\">{}</a></td><td>{}</td><td>{}</td><td>{}</td></tr>",
                    url(&q.id),
                    url(&c.class_id),
                    escape(&c.class_id),
                    c.level,
                    s.caster_levels
                        .get(&c.class_id)
                        .map(ToString::to_string)
                        .unwrap_or("—".into()),
                    escape(&hp_rolls)
                );
            }
            let _ = write!(
                out,
                "</tbody></table></div><p><a href=\"/classes?id={}\">Read class abilities and implementation coverage</a> · <a href=\"/workbench?id={}\">Advanced operation tools</a></p></section>",
                url(&q.id),
                url(&q.id)
            );

            out.push_str("<section id=\"skills\"><h2>Feats, abilities &amp; skills</h2><div class=\"grid\"><div><h3>Recorded feats &amp; choices</h3>");
            if d.abilities.is_empty() {
                out.push_str("<p class=\"muted\">No feats recorded on this draft.</p>");
            } else {
                out.push_str("<ul class=\"pill-list\">");
                for (pool, feat) in &d.abilities {
                    let lvl_note = d
                        .feat_acquired_at
                        .get(feat.as_str())
                        .map(|l| format!(" (L{l})"))
                        .unwrap_or_default();
                    let _ = write!(
                        out,
                        "<li><strong>{}</strong><span class=\"muted\"> · {}{}</span></li>",
                        escape(feat),
                        escape(pool),
                        escape(&lvl_note)
                    );
                }
                out.push_str("</ul>");
            }
            if !d.choices.is_empty() {
                out.push_str("<h3>Recorded choices</h3><ul>");
                for (k, v) in &d.choices {
                    let pretty_key = k.replace('.', " · ");
                    let _ = write!(
                        out,
                        "<li><strong>{}</strong>: {}</li>",
                        escape(&pretty_key),
                        escape(v)
                    );
                }
                out.push_str("</ul>");
            }
            out.push_str("</div><div><h3>Trained skills</h3>");
            if d.skills.is_empty() {
                out.push_str("<p class=\"muted\">No skill ranks recorded.</p>");
            } else {
                out.push_str("<div class=\"table-scroll\"><table><thead><tr><th>Skill</th><th>Ranks</th><th>Total</th></tr></thead><tbody>");
                for (skill, ranks) in &d.skills {
                    let total = if s.is_available() {
                        s.skills
                            .get(skill)
                            .map(|t| format!("{t:+}"))
                            .unwrap_or_else(|| "—".into())
                    } else {
                        "—".into()
                    };
                    let _ = write!(
                        out,
                        "<tr><td>{}</td><td>{}</td><td>{}</td></tr>",
                        escape(skill),
                        ranks,
                        escape(&total)
                    );
                }
                out.push_str("</tbody></table></div>");
            }
            out.push_str("</div></div></section>");
            Ok(())
        })();
        if let Err(e) = result {
            ui::notice(&mut out, &e, true);
        }
    }
    ui::finish(
        &mut out,
        "Rules, build history and encounter resources are separate",
    );
    out
}

pub(super) fn render_non_vancian_summary(
    out: &mut String,
    id: &str,
    s: &pcgen_engine::CharacterSnapshot,
) {
    if !non_vancian_forms::has_snapshot_subsystems(s) {
        return;
    }
    let _ = write!(
        out,
        "<section id=\"non-vancian\"><div class=\"section-heading\"><div><h2>Non-Vancian subsystems</h2></div><div class=\"heading-actions\"><a class=\"text-link\" href=\"/class-play?id={}#non-vancian\">Manage in encounter desk →</a></div></div><div class=\"combat-strip\">",
        url(id)
    );
    if let Some(pact) = &s.pact_binding {
        let bound_names = if pact.bound_vestiges.is_empty() {
            String::new()
        } else {
            format!(
                " · {}",
                pact.bound_vestiges
                    .iter()
                    .map(|v| v.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        };
        let _ = write!(
            out,
            "<div class=\"combat-cell\"><span>Pact Binding</span><strong>EBL {} · Check {:+}</strong><small class=\"muted\">Max L{} · {}/{} bound{}</small></div>",
            pact.effective_binder_level,
            pact.binding_check_bonus,
            pact.max_vestige_level,
            pact.bound_vestiges.len(),
            pact.max_simultaneous_vestiges,
            escape(&bound_names)
        );
    }
    if let Some(shadow) = &s.shadow_magic {
        let cast_total: u32 = shadow.mysteries_cast_today.values().copied().sum();
        let _ = write!(
            out,
            "<div class=\"combat-cell\"><span>Shadow Magic</span><strong>SCL {} · Max L{} ({})</strong><small class=\"muted\">{} / DC {}+lvl ({}) · {} cast today</small></div>",
            shadow.effective_shadowcaster_level,
            shadow.max_mystery_level,
            escape(non_vancian_forms::mystery_grade_label(shadow.max_mystery_grade)),
            escape(&shadow.casting_ability),
            shadow.save_dc_base,
            escape(&shadow.save_dc_ability),
            cast_total
        );
    }
    if let Some(tn) = &s.truenaming {
        let spoken_total: u32 = tn.utterances_spoken_today.values().copied().sum();
        let _ = write!(
            out,
            "<div class=\"combat-cell\"><span>Truenaming</span><strong>ETL {} · Truespeak {:+}</strong><small class=\"muted\">DC {}+lvl ({}) · EM {} / CT {} / PM {} · {} spoken</small></div>",
            tn.effective_truenamer_level,
            tn.truespeak_bonus,
            tn.save_dc_base,
            escape(&tn.save_dc_ability),
            tn.evolving_mind_known_limit,
            tn.crafted_tool_known_limit,
            tn.perfected_map_known_limit,
            spoken_total
        );
    }
    if let Some(martial) = &s.martial_adept {
        let stance = martial.active_stance.as_deref().unwrap_or("None");
        let _ = write!(
            out,
            "<div class=\"combat-cell\"><span>Martial Adepts</span><strong>IL {} · Max L{}</strong><small class=\"muted\">{}/{} ready (cap {}) · Stance: {}</small></div>",
            martial.highest_initiator_level,
            martial.max_maneuver_level,
            martial.available_maneuvers.len(),
            martial.readied_maneuvers.len(),
            martial.total_readied_limit,
            escape(stance)
        );
    }
    if let Some(inc) = &s.incarnum {
        let _ = write!(
            out,
            "<div class=\"combat-cell\"><span>Magic of Incarnum</span><strong>ML {} · Essentia {}/{}</strong><small class=\"muted\">{}/{} soulmelds · {}/{} binds</small></div>",
            inc.meldshaper_level,
            inc.invested_essentia_total,
            inc.essentia_pool,
            inc.shaped_soulmelds.len(),
            inc.max_soulmelds,
            inc.chakra_binds.len(),
            inc.max_chakra_binds
        );
    }
    out.push_str("</div></section>");
}

pub(super) async fn page(
    State(state): State<AppState>,
    Query(q): Query<character_context::CharacterQuery>,
) -> axum::response::Response {
    let id = q.id.clone();
    ui::render_blocking(ui::Page::Workbench, id, "Character", move || {
        render(&state, &q)
    })
    .await
}
