//! Character overview page (`/`), domain-granular snapshot rendering, direct export links,
//! and zero-JS HTML Undo / Redo / History PRG form handlers.

use super::form_spec::{SectionSpec, TableSpec};
use super::ui::{escape, url};
use super::*;
use axum::Form;
use pcgen_engine::snapshot::SnapshotDomain;
use pcgen_engine::CharacterSnapshot;
use std::collections::BTreeMap;
use std::fmt::Write;

#[derive(Default, Deserialize)]
pub(super) struct HomeQuery {
    #[serde(flatten)]
    character: character_context::CharacterQuery,
    #[serde(default)]
    flash: Option<u64>,
}

fn render_empty_directory(out: &mut String, state: &AppState) {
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
            render_directory_cards(out, &regular);
            out.push_str("</div>");
        }
        if !probes.is_empty() {
            let _ = write!(
                out,
                "<details><summary>Engine &amp; regression probe fixtures ({})</summary><div class=\"directory-grid\">",
                probes.len()
            );
            render_directory_cards(out, &probes);
            out.push_str("</div></details>");
        }
    }
    out.push_str("</section>");
}

fn render_directory_cards(out: &mut String, items: &[pcgen_builder::CharacterSummary]) {
    for item in items {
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
}

fn render_overview_section(
    out: &mut String,
    id: &str,
    d: &CharacterDraft,
    s: &CharacterSnapshot,
    audit: &pcgen_engine::build::BuildAudit,
) {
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
    let snapshot_label = if s.is_available() {
        "Available"
    } else if s.any_domain_available() {
        "Partially available (scoped diagnostics)"
    } else {
        "Unavailable (blocked by diagnostics)"
    };
    let combat_ok = s.is_domain_available(SnapshotDomain::Combat);
    let spell_ok = s.is_domain_available(SnapshotDomain::Spellcasting);
    let track_label = if !spell_ok {
        "Unavailable".to_string()
    } else if s.caster_levels.len() == 1 {
        "1 track".to_string()
    } else {
        format!("{} tracks", s.caster_levels.len())
    };
    let encoded_id = url(id);
    let _ = write!(
        out,
        "<section id=\"summary\" class=\"overview\"><div class=\"section-heading\"><div><p class=\"eyebrow\">ACTIVE CHARACTER</p><h2>{}</h2></div><div class=\"heading-actions\"><a class=\"text-link\" href=\"/build?id={encoded_id}\">Edit build history →</a><a class=\"text-link\" href=\"/class-play?id={encoded_id}\">Open encounter desk →</a></div></div><p>{}{}</p><p class=\"status-summary\"><span class=\"status-item\">Acquisition status: <span class=\"decision {}\"><strong>{}</strong></span></span><span class=\"status-item\">Derived snapshot: <strong>{}</strong></span></p><nav class=\"export-links\" aria-label=\"Character exports\"><span class=\"muted\">Export:</span><a class=\"text-link\" href=\"/api/export?id={encoded_id}&amp;format=statblock\">Statblock (.txt)</a><a class=\"text-link\" href=\"/api/export?id={encoded_id}&amp;format=foundry-vtt\">Foundry VTT (.json)</a><a class=\"text-link\" href=\"/api/export?id={encoded_id}&amp;format=markdown\">Markdown (.md)</a><a class=\"text-link\" href=\"/api/export?id={encoded_id}&amp;format=html\">Print HTML</a><a class=\"text-link\" href=\"/characters/{encoded_id}/export/tex\">LaTeX (.tex)</a><a class=\"text-link\" href=\"/characters/{encoded_id}/export/pdf\">PDF Sheet (.pdf)</a><a class=\"text-link\" href=\"/characters/{encoded_id}/export/pdf?theme=ink-saver\">PDF Ink-Saver</a></nav>",
        escape(&d.name),
        identity_parts,
        tags_badge,
        escape(&status_class),
        primary_status.label(),
        snapshot_label
    );
    ui::partial_domain_summary(out, s);
    out.push_str("<div class=\"metrics\">");
    for (label, value, path) in [
        ("Build", format!("{} levels", d.total_level()), "/build"),
        (
            "Hit points",
            if combat_ok {
                s.hit_points.to_string()
            } else {
                "Unavailable".into()
            },
            "/class-play",
        ),
        (
            "Base attack",
            if combat_ok {
                format!("{:+}", s.base_attack_bonus)
            } else {
                "Unavailable".into()
            },
            "/class-play",
        ),
        ("Spellcasting", track_label, "/spellcasting"),
    ] {
        ui::metric(out, label, &value, &format!("{path}?id={encoded_id}"));
    }
    out.push_str("</div></section>");
}

fn render_attention_section(
    out: &mut String,
    id: &str,
    s: &CharacterSnapshot,
    audit: &pcgen_engine::build::BuildAudit,
) {
    SectionSpec::new("attention", "Needs attention").render(out, |out| {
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
            return;
        }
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
                url(id),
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
    });
}

fn render_sheet_section(out: &mut String, d: &CharacterDraft, s: &CharacterSnapshot) {
    SectionSpec::new("sheet", "Abilities & combat statistics").render(out, |out| {
        if !s.is_domain_available(SnapshotDomain::CoreStats) {
            out.push_str("<p class=\"error\">Derived combat and ability totals are currently unavailable because the engine reported unresolved diagnostics. Resolve the items in Needs attention above.</p>");
            return;
        }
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
        out.push_str("</div>");
        if !s.is_domain_available(SnapshotDomain::Combat) {
            ui::domain_warning_banner(
                out,
                SnapshotDomain::Combat,
                &s.domain_validity(SnapshotDomain::Combat),
            );
            return;
        }
        render_combat_strip(out, s);
    });
}

fn render_combat_strip(out: &mut String, s: &CharacterSnapshot) {
    out.push_str("<div class=\"combat-strip\">");
    let fort = s.saves.get("Fortitude").copied().unwrap_or(0);
    let reflex = s.saves.get("Reflex").copied().unwrap_or(0);
    let will = s.saves.get("Will").copied().unwrap_or(0);
    let budgets_primary = if s.is_domain_available(SnapshotDomain::Skills)
        && s.is_domain_available(SnapshotDomain::General)
    {
        format!("{} skill pts · {} feats", s.skill_points, s.feat_slots)
    } else if s.is_domain_available(SnapshotDomain::General) {
        format!("Skills unavailable · {} feats", s.feat_slots)
    } else {
        "Budgets unavailable".to_string()
    };
    let budgets_sub = if s.is_domain_available(SnapshotDomain::General) {
        format!("{} active abilities", s.active_abilities.len())
    } else {
        "General domain diagnostics present".to_string()
    };
    let attack_sub = match (s.stat_provenance.get("CMB"), s.stat_provenance.get("CMD")) {
        (Some(cmb), Some(cmd)) => format!(
            "BAB {:+} · CMB {:+} · CMD {}",
            s.base_attack_bonus, cmb.total, cmd.total
        ),
        _ => format!(
            "BAB {:+} · Grapple {:+}",
            s.base_attack_bonus, s.grapple_attack
        ),
    };
    let collect_prov = |keys: &[&str]| -> Vec<&pcgen_engine::snapshot::StatProvenance> {
        keys.iter()
            .filter_map(|key| s.stat_provenance.get(*key))
            .collect()
    };
    let ac_prov = collect_prov(&["AC", "Touch AC", "Flat-Footed AC"]);
    let save_prov = collect_prov(&["Fortitude", "Reflex", "Will"]);
    let init_prov = collect_prov(&["Initiative"]);
    let maneuver_prov = collect_prov(&["BAB", "CMB", "CMD", "Grapple"]);

    for (label, primary, sub, prov_entries) in [
        (
            "Armor Class",
            format!("{}", s.armor_class),
            format!("Touch {} · Flat-footed {}", s.touch_ac, s.flat_footed_ac),
            ac_prov,
        ),
        (
            "Saving Throws",
            format!("Fort {fort:+} · Ref {reflex:+} · Will {will:+}"),
            "Total save modifiers".to_string(),
            save_prov,
        ),
        (
            "Initiative",
            format!("{:+}", s.initiative),
            "DEX + misc modifiers".to_string(),
            init_prov,
        ),
        (
            "Attack Totals",
            format!("Melee {:+} · Ranged {:+}", s.melee_attack, s.ranged_attack),
            attack_sub,
            maneuver_prov,
        ),
        ("Budgets & Pools", budgets_primary, budgets_sub, Vec::new()),
    ] {
        let _ = write!(
            out,
            "<div class=\"combat-cell\"><span>{}</span><strong>{}</strong><small class=\"muted\">{}</small>",
            escape(label),
            escape(&primary),
            escape(&sub)
        );
        ui::render_stat_provenance_details(out, "Breakdown", &prov_entries);
        out.push_str("</div>");
    }
    if s.spell_resistance.is_some() || !s.damage_reduction.is_empty() || !s.vision.is_empty() {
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
}

fn render_classes_section(out: &mut String, id: &str, d: &CharacterDraft, s: &CharacterSnapshot) {
    SectionSpec::new("classes", "Class levels").render(out, |out| {
        let spell_ok = s.is_domain_available(SnapshotDomain::Spellcasting);
        if !spell_ok && s.is_domain_available(SnapshotDomain::CoreStats) {
            ui::domain_warning_banner(
                out,
                SnapshotDomain::Spellcasting,
                &s.domain_validity(SnapshotDomain::Spellcasting),
            );
        }
        out.push_str("<div class=\"table-scroll\"><table><thead><tr><th>Class</th><th>Actual level</th><th>Caster level (not class level)</th><th>Recorded HP rolls</th></tr></thead><tbody>");
        for c in d.class_levels() {
            let hp_rolls = c
                .hit_points_by_level
                .iter()
                .map(|r| r.map(|n| n.to_string()).unwrap_or_else(|| "—".into()))
                .collect::<Vec<_>>()
                .join(", ");
            let caster_level = if spell_ok {
                s.caster_levels
                    .get(&c.class_id)
                    .map(ToString::to_string)
                    .unwrap_or_else(|| "—".into())
            } else {
                "—".into()
            };
            let _ = write!(
                out,
                "<tr><td><a href=\"/classes?id={}&class={}\">{}</a></td><td>{}</td><td>{}</td><td>{}</td></tr>",
                url(id),
                url(&c.class_id),
                escape(&c.class_id),
                c.level,
                escape(&caster_level),
                escape(&hp_rolls)
            );
        }
        let _ = write!(
            out,
            "</tbody></table></div><p><a href=\"/classes?id={}\">Read class abilities and implementation coverage</a> · <a href=\"/workbench?id={}\">Advanced operation tools</a></p>",
            url(id),
            url(id)
        );
    });
}

fn render_feats_and_skills_section(out: &mut String, d: &CharacterDraft, s: &CharacterSnapshot) {
    SectionSpec::new("skills", "Feats, abilities & skills").render(out, |out| {
        out.push_str("<div class=\"grid\"><div><h3>Recorded feats &amp; choices</h3>");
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
        let skills_ok = s.is_domain_available(SnapshotDomain::Skills);
        if !skills_ok && s.is_domain_available(SnapshotDomain::CoreStats) {
            ui::domain_warning_banner(
                out,
                SnapshotDomain::Skills,
                &s.domain_validity(SnapshotDomain::Skills),
            );
        }
        let mut table = TableSpec::new(["Skill", "Ranks", "Total"])
            .class("skills-table")
            .empty_message("No skill ranks recorded.");
        for (skill, ranks) in &d.skills {
            let total = if skills_ok {
                s.skills
                    .get(skill)
                    .map(|t| format!("{t:+}"))
                    .unwrap_or_else(|| "—".into())
            } else {
                "—".into()
            };
            table = table.row([skill.as_str(), &ranks.to_string(), total.as_str()]);
        }
        table.render(out);
        out.push_str("</div></div>");
    });
}

fn render(state: &AppState, q: &HomeQuery, flash: Option<&flash::FlashEntry>) -> String {
    let id = &q.character.id;
    let loaded = if id.is_empty() {
        None
    } else {
        Some(character_context::load(state, id))
    };
    let evaluated = loaded
        .as_ref()
        .and_then(|res| res.as_ref().ok())
        .map(|(env, engine)| engine.evaluate(&env.character));
    let show_non_vancian = evaluated.as_ref().is_some_and(|s| {
        (s.is_domain_available(SnapshotDomain::NonVancian)
            && non_vancian_forms::has_snapshot_subsystems(s))
            || (s.is_domain_available(SnapshotDomain::CoreStats)
                && s.domain_diagnostics
                    .contains_key(&SnapshotDomain::NonVancian))
    });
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
        id,
        "Character",
        "Current values, acquisition status and the next useful action.",
        &anchors,
    );
    if let Some(fl) = flash {
        ui::notice_flash(&mut out, fl);
    }
    if id.is_empty() {
        render_empty_directory(&mut out, state);
    } else {
        ui::character_bar(
            &mut out,
            state,
            "/",
            id,
            &[],
            &[
                ("/build", "Create with history +"),
                ("/editor", "Flat studio +"),
                ("/cases", "Extreme cases"),
            ],
        );
        ui::history_bar(&mut out, state, id, "/", &[]);
    }
    if let Some(load_result) = loaded {
        let result = (|| -> forms::FormResult<()> {
            let (env, e) = load_result?;
            let d = &env.character;
            let s = evaluated.unwrap_or_else(|| e.evaluate(d));
            let audit = e.audit_build(d);
            render_overview_section(&mut out, id, d, &s, &audit);
            render_attention_section(&mut out, id, &s, &audit);
            render_sheet_section(&mut out, d, &s);
            if s.is_domain_available(SnapshotDomain::NonVancian) {
                render_non_vancian_summary(&mut out, id, &s);
            } else if s.is_domain_available(SnapshotDomain::CoreStats)
                && s.domain_diagnostics
                    .contains_key(&SnapshotDomain::NonVancian)
            {
                SectionSpec::new("non-vancian", "Non-Vancian subsystems").render(&mut out, |out| {
                    ui::domain_warning_banner(
                        out,
                        SnapshotDomain::NonVancian,
                        &s.domain_validity(SnapshotDomain::NonVancian),
                    );
                });
            }
            if s.is_domain_available(SnapshotDomain::CoreStats)
                && !s.is_domain_available(SnapshotDomain::Companions)
            {
                SectionSpec::new("companions-status", "Companions").render(&mut out, |out| {
                    ui::domain_warning_banner(
                        out,
                        SnapshotDomain::Companions,
                        &s.domain_validity(SnapshotDomain::Companions),
                    );
                });
            }
            render_classes_section(&mut out, id, d, &s);
            render_feats_and_skills_section(&mut out, d, &s);
            Ok(())
        })();
        if let Err(e) = result {
            ui::notice_form_error(&mut out, &e);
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
    Query(q): Query<HomeQuery>,
) -> axum::response::Response {
    let flash = state.flash.take(q.flash);
    let id = q.character.id.clone();
    ui::render_blocking(ui::Page::Workbench, id, "Character", move || {
        render(&state, &q, flash.as_ref())
    })
    .await
}

fn sanitize_return_path(raw: Option<&str>) -> &'static str {
    match raw.map(str::trim) {
        Some("/build") => "/build",
        Some("/class-play") => "/class-play",
        Some("/spellcasting") => "/spellcasting",
        Some("/editor") => "/editor",
        Some("/workbench") => "/workbench",
        _ => "/",
    }
}

fn history_redirect(
    state: &AppState,
    fields: &BTreeMap<String, String>,
    entry: flash::FlashEntry,
) -> axum::response::Response {
    let id = fields.get("id").map(String::as_str).unwrap_or("");
    let return_to = sanitize_return_path(fields.get("return_to").map(String::as_str));
    let level = fields.get("level").map(String::as_str).unwrap_or("");
    let view = fields.get("view").map(String::as_str).unwrap_or("");
    let tok_s = state.flash.put(entry).to_string();
    let mut params = vec![("id", id), ("flash", tok_s.as_str())];
    if return_to == "/build" && !level.is_empty() {
        params.push(("level", level));
    }
    if return_to == "/class-play" && !view.is_empty() {
        params.push(("view", view));
    }
    flash::see_other(flash::redirect_url(return_to, params))
}

pub(super) async fn undo_form(
    State(state): State<AppState>,
    Form(fields): Form<BTreeMap<String, String>>,
) -> axum::response::Response {
    let id = fields.get("id").cloned().unwrap_or_default();
    let res = {
        let lock = state.mutation_lock.clone();
        let _guard = lock.lock().await;
        let repo = state.repository.clone();
        let id_clone = id.clone();
        tokio::task::spawn_blocking(move || repo.undo(&id_clone)).await
    };
    let entry = match res {
        Ok(Ok(env)) => flash::FlashEntry::ok(format!(
            "Undid last change for {} (level {}).",
            env.character.name,
            env.character.total_level()
        )),
        Ok(Err(BuilderError::NotFound(_))) => flash::FlashEntry::from_form_error(
            "",
            &forms::FormError::not_found("Nothing to undo for this character."),
        ),
        Ok(Err(e)) => flash::FlashEntry::from_form_error("Undo failed", &forms::FormError::from(e)),
        Err(e) => flash::FlashEntry::blocking_failed("Undo failed", &e),
    };
    history_redirect(&state, &fields, entry)
}

pub(super) async fn redo_form(
    State(state): State<AppState>,
    Form(fields): Form<BTreeMap<String, String>>,
) -> axum::response::Response {
    let id = fields.get("id").cloned().unwrap_or_default();
    let res = {
        let lock = state.mutation_lock.clone();
        let _guard = lock.lock().await;
        let repo = state.repository.clone();
        let id_clone = id.clone();
        tokio::task::spawn_blocking(move || repo.redo(&id_clone)).await
    };
    let entry = match res {
        Ok(Ok(env)) => flash::FlashEntry::ok(format!(
            "Redid change for {} (level {}).",
            env.character.name,
            env.character.total_level()
        )),
        Ok(Err(BuilderError::NotFound(_))) => flash::FlashEntry::from_form_error(
            "",
            &forms::FormError::not_found("Nothing to redo for this character."),
        ),
        Ok(Err(e)) => flash::FlashEntry::from_form_error("Redo failed", &forms::FormError::from(e)),
        Err(e) => flash::FlashEntry::blocking_failed("Redo failed", &e),
    };
    history_redirect(&state, &fields, entry)
}

pub(super) async fn restore_history_form(
    State(state): State<AppState>,
    Form(fields): Form<BTreeMap<String, String>>,
) -> axum::response::Response {
    let id = fields.get("id").cloned().unwrap_or_default();
    let index = fields
        .get("index")
        .and_then(|raw| raw.trim().parse::<usize>().ok())
        .unwrap_or(0);
    if index == 0 {
        return history_redirect(
            &state,
            &fields,
            flash::FlashEntry::from_form_error(
                "",
                &forms::FormError::invalid_field("Invalid revision index."),
            ),
        );
    }
    let res = {
        let lock = state.mutation_lock.clone();
        let _guard = lock.lock().await;
        let repo = state.repository.clone();
        let id_clone = id.clone();
        tokio::task::spawn_blocking(move || repo.restore_version(&id_clone, index)).await
    };
    let entry = match res {
        Ok(Ok(env)) => flash::FlashEntry::ok(format!(
            "Restored revision #{index} for {} (level {}).",
            env.character.name,
            env.character.total_level()
        )),
        Ok(Err(BuilderError::NotFound(_))) => flash::FlashEntry::from_form_error(
            "",
            &forms::FormError::not_found(format!("Revision #{index} was not found.")),
        ),
        Ok(Err(e)) => {
            flash::FlashEntry::from_form_error("Restore failed", &forms::FormError::from(e))
        }
        Err(e) => flash::FlashEntry::blocking_failed("Restore failed", &e),
    };
    history_redirect(&state, &fields, entry)
}
