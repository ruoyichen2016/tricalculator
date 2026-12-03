//! Read the same compiled class, variant, and sourcebook governance model used by the editor and engine.
use super::ui::{escape, url};
use super::*;
use pcgen_core::{RewriteStage, SourceTier};
use std::fmt::Write;

#[derive(Default, Deserialize)]
pub(super) struct LibraryQuery {
    #[serde(default)]
    id: String,
    #[serde(default)]
    profile: String,
    #[serde(default)]
    class: String,
}

fn build_class_href(id: &str, profile: &str, class: Option<&str>) -> String {
    let mut parts = Vec::new();
    if !id.is_empty() {
        parts.push(format!("id={}", url(id)));
    } else if !profile.is_empty() {
        parts.push(format!("profile={}", url(profile)));
    }
    if let Some(cls) = class {
        parts.push(format!("class={}", url(cls)));
    }
    if parts.is_empty() {
        "/classes".to_string()
    } else {
        format!("/classes?{}", parts.join("&amp;"))
    }
}

fn render_book_governance(out: &mut String, engine: &Engine) {
    let books = &engine.pack().books;
    if books.is_empty() {
        return;
    }
    let active_books: Vec<_> = books
        .iter()
        .filter(|b| b.active_in_profile && !b.umbrella)
        .collect();
    let rewritten_books: Vec<_> = books
        .iter()
        .filter(|b| b.stage == RewriteStage::Rewritten && b.active_in_profile)
        .collect();
    let in_progress_books: Vec<_> = books
        .iter()
        .filter(|b| b.stage == RewriteStage::InProgress && b.active_in_profile)
        .collect();
    let quarantined_count = books
        .iter()
        .filter(|b| !b.umbrella && !b.active_in_profile)
        .count();

    let policy_label = match engine.pack().header.legacy_policy {
        pcgen_core::LegacyPolicy::SupersedeToVariant => {
            "3.5e Canonical + Errata primary; superseded 3.0e printings preserved as variants"
        }
        pcgen_core::LegacyPolicy::StrictCanonical => {
            "Strict 3.5e Canonical only (superseded 3.0e printings hidden)"
        }
        pcgen_core::LegacyPolicy::LegacyPrimary => "3.0e Original Printing primary",
    };

    let _ = write!(
        out,
        "<section id=\"source-governance\"><div class=\"section-heading\"><div><p class=\"eyebrow\">SOURCE GOVERNANCE</p><h2>{}</h2></div><span class=\"badge\">{} active books · {} RAW TOML ready · {} in progress · {} isolated</span></div><p>{}</p>",
        escape(
            engine
                .pack()
                .header
                .profile_title
                .as_deref()
                .unwrap_or("Active Campaign Profile")
        ),
        active_books.len(),
        rewritten_books.len(),
        in_progress_books.len(),
        quarantined_count,
        escape(policy_label),
    );

    let tiers = [
        SourceTier::WotcCore,
        SourceTier::WotcSupplement,
        SourceTier::WotcSetting,
        SourceTier::WotcLegacy,
        SourceTier::DragonMagazine,
        SourceTier::LicensedSetting,
        SourceTier::ThirdParty,
        SourceTier::Homebrew,
    ];
    out.push_str("<div class=\"directory-grid\">");
    for tier in tiers {
        let total_in_tier = books
            .iter()
            .filter(|b| !b.umbrella && b.tier == tier)
            .count();
        if total_in_tier == 0 {
            continue;
        }
        let active_in_tier = books
            .iter()
            .filter(|b| !b.umbrella && b.tier == tier && b.active_in_profile)
            .count();
        let ready_in_tier = books
            .iter()
            .filter(|b| !b.umbrella && b.tier == tier && b.stage == RewriteStage::Rewritten)
            .count();
        let in_progress_in_tier = books
            .iter()
            .filter(|b| !b.umbrella && b.tier == tier && b.stage == RewriteStage::InProgress)
            .count();
        let status_note = if active_in_tier == 0 {
            "Isolated (opt-in via inclusive profile)".to_string()
        } else {
            format!(
                "{active_in_tier}/{total_in_tier} enabled · {ready_in_tier} ready · {in_progress_in_tier} in progress"
            )
        };
        let _ = write!(
            out,
            "<div class=\"directory-card\"><strong>{}</strong><small>{}</small></div>",
            escape(tier.label()),
            escape(&status_note),
        );
    }
    out.push_str("</div>");

    if !rewritten_books.is_empty() {
        let _ = write!(
            out,
            "<details open><summary>Active RAW TOML rulebooks ({})</summary><ul>",
            rewritten_books.len()
        );
        for b in &rewritten_books {
            let _ = write!(
                out,
                "<li><strong>{}</strong> <span class=\"badge\">{}</span> — {} · {} authored records</li>",
                escape(&b.title),
                escape(b.tier.short_badge()),
                escape(&b.publisher),
                b.authored_entities
            );
        }
        out.push_str("</ul></details>");
    }

    if !in_progress_books.is_empty() {
        let _ = write!(
            out,
            "<details open><summary>In-progress RAW TOML rulebooks ({})</summary><ul>",
            in_progress_books.len()
        );
        for b in &in_progress_books {
            let _ = write!(
                out,
                "<li><strong>{}</strong> <span class=\"badge\">{}</span> — {} · {} authored records</li>",
                escape(&b.title),
                escape(b.tier.short_badge()),
                escape(&b.publisher),
                b.authored_entities
            );
        }
        out.push_str("</ul></details>");
    }

    if !engine.pack().edition_variants.is_empty() {
        let _ = write!(
            out,
            "<details><summary>Preserved 3.0e &amp; earlier-printing variants ({})</summary><ul>",
            engine.pack().edition_variants.len()
        );
        for ev in &engine.pack().edition_variants {
            let _ = write!(
                out,
                "<li><strong>{}</strong> [{}] — superseded by <code>{}</code> · {} ({})</li>",
                escape(&ev.name),
                escape(&ev.kind),
                escape(&ev.canonical_id),
                escape(&ev.summary),
                escape(&ev.citation)
            );
        }
        out.push_str("</ul></details>");
    }

    let _ = write!(
        out,
        "<details><summary>Complete source catalog ({} manifests)</summary><ul>",
        books.len()
    );
    for b in books {
        let state_badge = if !b.active_in_profile {
            "Isolated"
        } else {
            b.stage.label()
        };
        let _ = write!(
            out,
            "<li>[{}] <strong>{}</strong> ({}, {}) — {}</li>",
            escape(b.tier.short_badge()),
            escape(&b.title),
            escape(&b.publisher),
            escape(&b.edition),
            escape(state_badge)
        );
    }
    out.push_str("</ul></details></section>");
}

fn render(state: &AppState, q: &LibraryQuery) -> String {
    let profiles = super::available_rule_profiles(&state.config);
    let loaded = if !q.id.is_empty() {
        super::character_context::load(state, &q.id).map(|(_, e)| e)
    } else if !q.profile.is_empty() {
        cached_engine(state, &super::resolve_rule_path(&state.config, &q.profile))
    } else {
        let path = state
            .config
            .cohort_root
            .join(super::DEFAULT_RULE_PROFILE_REL);
        cached_engine(state, &path)
    };
    let engine = match loaded {
        Ok(e) => e,
        Err(e) => {
            let mut out = super::ui::start(
                super::ui::Page::Library,
                &q.id,
                "The rule library",
                "Read class progression and sources.",
                &[],
            );
            super::ui::notice(&mut out, &e, true);
            super::ui::finish(&mut out, "Rules unavailable");
            return out;
        }
    };
    let classes = super::character_context::classes(&engine);
    let (base_classes, prestige_classes) =
        super::character_context::split_base_and_prestige(&classes);
    let show_all_tables = q.class.eq_ignore_ascii_case("all");
    let visible_classes: Vec<_> = if q.class.is_empty() {
        Vec::new()
    } else if show_all_tables {
        classes.clone()
    } else {
        classes
            .iter()
            .copied()
            .filter(|c| c.id.eq_ignore_ascii_case(&q.class))
            .collect()
    };
    let mut out = super::ui::start(
        super::ui::Page::Library,
        &q.id,
        "The rule library",
        "Core classes, supplements, edition variants, and prestige classes. Every level uses the same rules model.",
        &[],
    );
    let id_param = if q.id.is_empty() {
        String::new()
    } else {
        format!("?id={}", url(&q.id))
    };
    let dir_href = build_class_href(&q.id, &q.profile, None);
    let _ = write!(
        out,
        r#"<section id="class-filter"><h2>Class filter &amp; campaign profile</h2><form class="library-filter" method="get" action="/classes"><input type="hidden" name="id" value="{}">"#,
        escape(&q.id),
    );
    if q.id.is_empty() {
        out.push_str(r#"<label>Rule profile<select name="profile">"#);
        for (index, (slug, rel, label)) in profiles.iter().enumerate() {
            let is_sel = if q.profile.is_empty() {
                index == 0
            } else {
                slug.eq_ignore_ascii_case(&q.profile) || rel.eq_ignore_ascii_case(&q.profile)
            };
            let _ = write!(
                out,
                r#"<option value="{}" {}>{}</option>"#,
                escape(slug),
                if is_sel { "selected" } else { "" },
                escape(label)
            );
        }
        out.push_str("</select></label>");
    }
    let _ = write!(
        out,
        r#"<label>Class<select name="class"><option value="" {}>Class directory ({})</option><option value="all" {}>Full tables — all {} classes</option>"#,
        if q.class.is_empty() { "selected" } else { "" },
        classes.len(),
        if show_all_tables { "selected" } else { "" },
        classes.len()
    );
    for (group_label, group) in [
        (
            format!("Base classes ({})", base_classes.len()),
            &base_classes,
        ),
        (
            format!("Prestige classes ({})", prestige_classes.len()),
            &prestige_classes,
        ),
    ] {
        let _ = write!(out, r#"<optgroup label="{}">"#, escape(&group_label));
        for c in group {
            let _ = write!(
                out,
                r#"<option value="{}" {}>{}</option>"#,
                escape(&c.id),
                if !show_all_tables && c.id.eq_ignore_ascii_case(&q.class) {
                    "selected"
                } else {
                    ""
                },
                escape(&c.name)
            );
        }
        out.push_str("</optgroup>");
    }
    if !q.class.is_empty() && !show_all_tables && visible_classes.is_empty() {
        let _ = write!(
            out,
            r#"<option value="{}" selected>Unknown class: {}</option>"#,
            escape(&q.class),
            escape(&q.class)
        );
    }
    let _ = write!(
        out,
        r#"</select></label><button>Apply filter</button></form><details class="library-more"><summary>Browse all {} classes &amp; stress cases</summary><nav class="sub-nav library-class-links" aria-label="Filter by class"><a href="{dir_href}" {}>Class directory ({})</a>"#,
        classes.len(),
        if q.class.is_empty() {
            r#"aria-current="page""#
        } else {
            ""
        },
        classes.len()
    );
    for c in &classes {
        let href = build_class_href(&q.id, &q.profile, Some(&c.id));
        let _ = write!(
            out,
            r#"<a href="{}" {}>{}</a>"#,
            href,
            if !show_all_tables && c.id.eq_ignore_ascii_case(&q.class) {
                r#"aria-current="page""#
            } else {
                ""
            },
            escape(&c.name)
        );
    }
    let _ = write!(
        out,
        r#"</nav><h3>Stress cases</h3><ul class="library-case-links"><li><a href="/martial{id_param}">Run the Shadow Pounce stress case</a></li><li><a href="/incarnum{id_param}">Run the Warforged incarnum case</a></li><li><a href="/joker{id_param}">Run the Joker case</a></li></ul></details></section>"#
    );

    if q.class.is_empty() {
        render_book_governance(&mut out, &engine);
        for (eyebrow, heading, group) in [
            (
                "FOUNDATION",
                format!("Base classes ({})", base_classes.len()),
                &base_classes,
            ),
            (
                "ADVANCED ENTRY",
                format!("Prestige classes ({})", prestige_classes.len()),
                &prestige_classes,
            ),
        ] {
            if group.is_empty() {
                continue;
            }
            let _ = write!(
                out,
                r#"<section><div class="section-heading"><div><p class="eyebrow">{eyebrow}</p><h2>{}</h2></div></div><div class="directory-grid">"#,
                escape(&heading)
            );
            for c in group {
                let href = build_class_href(&q.id, &q.profile, Some(&c.id));
                let magic_opt = engine
                    .class_magic_entity(&c.id)
                    .and_then(|e| e.metadata.class_magic.as_ref());
                let sub = if let Some(stat) = &c.spellcasting_ability {
                    if c.is_psionic || magic_opt.is_some_and(|m| m.psionic.is_some()) {
                        format!("Psionic ({stat})")
                    } else {
                        format!("{:?} ({stat})", c.spell_power)
                    }
                } else if !c.level_spellcaster_advance.is_empty() {
                    "+Spellcasting".to_string()
                } else if c.is_psionic || magic_opt.is_some_and(|m| m.psionic.is_some()) {
                    "Psionic".to_string()
                } else if magic_opt.is_some_and(|m| m.invocations.is_some()) {
                    "Invocations".to_string()
                } else if magic_opt.is_some_and(|m| m.pact_binding.is_some()) {
                    "Pact Binding".to_string()
                } else if magic_opt.is_some_and(|m| m.shadow_magic.is_some()) {
                    "Shadow Magic".to_string()
                } else if magic_opt.is_some_and(|m| m.truenaming.is_some()) {
                    "Truenaming".to_string()
                } else {
                    format!("{:?} BAB", c.attack_progression)
                };
                let tier_suffix = engine
                    .class_magic_entity(&c.id)
                    .and_then(|e| e.facts.get("SourceTier"))
                    .map(|t| format!(" · [{t}]"))
                    .unwrap_or_default();
                let _ = write!(
                    out,
                    r#"<a class="directory-card" href="{href}"><strong>{}</strong><small>L{} · {} · {} skill pts · {}{}</small></a>"#,
                    escape(&c.name),
                    c.max_level,
                    escape(&c.hit_die),
                    c.skill_points_per_level,
                    escape(&sub),
                    escape(&tier_suffix)
                );
            }
            out.push_str("</div></section>");
        }
    } else if !show_all_tables && visible_classes.is_empty() {
        out.push_str("<section><h2>No matching class</h2><p>Choose another class or Class directory above.</p></section>");
    }

    for c in visible_classes {
        let Some(e) = engine.class_magic_entity(&c.id) else {
            continue;
        };
        let Some(m) = e.metadata.class_magic.as_ref() else {
            continue;
        };
        let has_martial = m.martial.is_some();
        let has_incarnum = m.incarnum.is_some();
        let has_psionic = m.psionic.is_some();
        let has_invocations = m.invocations.is_some();
        let has_pact = m.pact_binding.is_some();
        let has_shadow = m.shadow_magic.is_some();
        let has_truenaming = m.truenaming.is_some();
        let tier_badge = e
            .facts
            .get("SourceTier")
            .map(|t| format!(" · {t}"))
            .unwrap_or_default();
        let _ = write!(
            out,
            "<section id=\"{}\"><div class=\"section-heading\"><div><p class=\"eyebrow\">{}</p><h2>{}</h2></div><span class=\"badge\">Max L{} · {}{}</span></div><p>{} Hit Die · {} skill points per level · {:?} attack progression</p>",
            escape(&c.id.to_ascii_lowercase().replace(' ', "-")),
            if c.is_prestige {
                "PRESTIGE CLASS"
            } else {
                "BASE CLASS"
            },
            escape(&c.name),
            c.max_level,
            escape(&c.hit_die),
            escape(&tier_badge),
            escape(&c.hit_die),
            c.skill_points_per_level,
            c.attack_progression
        );
        if !c.description.is_empty() {
            let _ = write!(out, "<p>{}</p>", escape(&c.description));
        }
        if let Some(stat) = &c.spellcasting_ability {
            let _ = write!(
                out,
                "<p>{:?} {:?} · {} · {}</p>",
                c.casting_type,
                c.spell_power,
                escape(stat),
                if m.knows_entire_list {
                    "Automatically knows the complete class list at acquired spell levels"
                } else if m.prepared_entire_list {
                    "Prepares from the complete class list"
                } else if c.requires_spellbook {
                    "Spellbook; recorded preparations"
                } else {
                    "Selected spells known"
                }
            );
        }
        let class_variants: Vec<_> = engine
            .pack()
            .variants
            .values()
            .filter(|v| {
                v.applies_to
                    .as_deref()
                    .is_some_and(|t| t.eq_ignore_ascii_case(&c.id))
            })
            .collect();
        if !class_variants.is_empty() {
            let _ = write!(
                out,
                "<details open><summary>Available ACFs, Class Variants &amp; Edition Printings ({})</summary><ul>",
                class_variants.len()
            );
            for v in class_variants {
                let cite = engine
                    .pack()
                    .entity_citations
                    .get(&format!("variant:{}", v.id))
                    .map(|s| format!(" ({s})"))
                    .unwrap_or_default();
                let replaces = if v.replaces.is_empty() {
                    "none".to_string()
                } else {
                    v.replaces.join(", ")
                };
                let _ = write!(
                    out,
                    "<li><strong>{}</strong>{} — replaces: <em>{}</em>; grants: {}</li>",
                    escape(&v.name),
                    escape(&cite),
                    escape(&replaces),
                    escape(&v.grants.join(", "))
                );
            }
            out.push_str("</ul></details>");
        }
        out.push_str("<div class=\"table-scroll\"><table class=\"class-table\"><thead><tr><th>Level</th><th>Class abilities</th><th>Spellcasting</th>");
        if has_martial {
            out.push_str("<th>Martial progression</th>");
        }
        if has_incarnum {
            out.push_str("<th>Incarnum progression</th>");
        }
        if has_psionic {
            out.push_str("<th>Psionics</th>");
        }
        if has_invocations {
            out.push_str("<th>Invocations</th>");
        }
        if has_pact {
            out.push_str("<th>Pact Binding</th>");
        }
        if has_shadow {
            out.push_str("<th>Shadow Magic</th>");
        }
        if has_truenaming {
            out.push_str("<th>Truenaming</th>");
        }
        out.push_str("</tr></thead><tbody>");
        for level in 1..=c.max_level {
            let _ = write!(out, "<tr><td>{level}</td><td>");
            for f in m.progression.iter().filter(|f| f.level == level) {
                let _ = write!(
                    out,
                    "<p class=\"coverage\">Data: {} · Qualification: {} · Execution: {}</p>",
                    f.coverage.data.label(),
                    f.coverage.qualification.label(),
                    f.coverage.execution.label()
                );
                if !f.coverage.note.is_empty() {
                    let _ = write!(out, "<p>{}</p>", escape(&f.coverage.note));
                }
                let _ = write!(
                    out,
                    "<strong>{}</strong><p>{}</p>",
                    escape(&f.name),
                    escape(&f.summary)
                );
            }
            let casting = if c.spell_slots.contains_key(&level) {
                "Class spell slots"
            } else if c.level_spellcaster_advance.contains_key(&level) {
                "+1 selected casting class"
            } else {
                "—"
            };
            let _ = write!(out, "</td><td>{casting}</td>");
            if let Some(martial) = &m.martial {
                out.push_str("<td>");
                if let Some(row) = martial.at_level(level) {
                    let _ = write!(
                        out,
                        "{} known, {} readied, {} stances{}",
                        row.known,
                        row.readied,
                        row.stances,
                        if martial.prestige {
                            " (awards at this level)"
                        } else {
                            " (cumulative)"
                        }
                    );
                    if row.granted > 0 {
                        let _ = write!(out, "; {} randomly granted", row.granted);
                    }
                } else {
                    out.push('—');
                }
                out.push_str("</td>");
            }
            if let Some(incarnum) = &m.incarnum {
                out.push_str("<td>");
                if let Some(row) = incarnum.at_level(level) {
                    let _ = write!(
                        out,
                        "{} essentia; {} soulmelds; {} binds",
                        row.essentia, row.soulmelds, row.binds
                    );
                    if !row.chakras.is_empty() {
                        let _ = write!(
                            out,
                            "; open: {}; Totem capacity +{}",
                            escape(&row.chakras.join(", ")),
                            row.totem_capacity_bonus
                        );
                    }
                } else {
                    out.push('—');
                }
                out.push_str("</td>");
            }
            if let Some(psionic) = &m.psionic {
                let key = level.to_string();
                let pp = psionic.power_points_by_level.get(&key).copied();
                let known = psionic.powers_known_by_level.get(&key).copied();
                let max_p = psionic.max_power_level_by_level.get(&key).copied();
                out.push_str("<td>");
                if pp.is_some() || known.is_some() || max_p.is_some() {
                    let _ = write!(
                        out,
                        "{} PP; {} known; max L{}",
                        pp.unwrap_or(0),
                        known.unwrap_or(0),
                        max_p.unwrap_or(0)
                    );
                } else {
                    out.push('—');
                }
                out.push_str("</td>");
            }
            if let Some(inv) = &m.invocations {
                let key = level.to_string();
                out.push_str("<td>");
                if let Some(known) = inv.known_by_level.get(&key) {
                    let grade = inv
                        .max_grade_by_level
                        .get(&key)
                        .map(|g| format!("{g:?}"))
                        .unwrap_or_else(|| "Least".into());
                    let _ = write!(out, "{known} known ({grade})");
                } else {
                    out.push('—');
                }
                out.push_str("</td>");
            }
            if let Some(pact) = &m.pact_binding {
                let key = level.to_string();
                out.push_str("<td>");
                if let Some(max_v) = pact.max_vestige_level_by_level.get(&key) {
                    let sim = pact
                        .simultaneous_vestiges_by_level
                        .get(&key)
                        .copied()
                        .unwrap_or(1);
                    let _ = write!(out, "Max L{max_v}; {sim} bound");
                } else {
                    out.push('—');
                }
                out.push_str("</td>");
            }
            if let Some(shadow) = &m.shadow_magic {
                let key = level.to_string();
                out.push_str("<td>");
                if let Some(known) = shadow.mysteries_known_by_level.get(&key) {
                    let max_m = shadow
                        .max_mystery_level_by_level
                        .get(&key)
                        .copied()
                        .unwrap_or(1);
                    let _ = write!(out, "{known} mysteries (max L{max_m})");
                } else {
                    out.push('—');
                }
                out.push_str("</td>");
            }
            if let Some(tn) = &m.truenaming {
                let key = level.to_string();
                let em = tn
                    .evolving_mind_known_by_level
                    .get(&key)
                    .copied()
                    .unwrap_or(0);
                let ct = tn
                    .crafted_tool_known_by_level
                    .get(&key)
                    .copied()
                    .unwrap_or(0);
                let pm = tn
                    .perfected_map_known_by_level
                    .get(&key)
                    .copied()
                    .unwrap_or(0);
                out.push_str("<td>");
                if em + ct + pm > 0 {
                    let _ = write!(out, "EM {em} / CT {ct} / PM {pm}");
                } else {
                    out.push('—');
                }
                out.push_str("</td>");
            }
            out.push_str("</tr>");
        }
        out.push_str(
            "</tbody></table></div><details><summary>Source and implementation coverage</summary>",
        );
        let _ = write!(out, "<p>{}</p>", escape(&e.source));
        if let Some(gap) = e.facts.get("NativeRulePending") {
            let _ = write!(out, "<p>{}</p>", escape(gap));
        }
        out.push_str("<p>Progression and access are data. Target-specific actions require their own supported resolver; a feature listed here does not imply every encounter interaction is automated.</p></details></section>");
    }
    super::ui::finish(
        &mut out,
        "Compiled rules shared by the library, editor and calculations",
    );
    out
}

pub(super) async fn page(
    State(state): State<AppState>,
    Query(q): Query<LibraryQuery>,
) -> axum::response::Response {
    let id = q.id.clone();
    super::ui::render_blocking(ui::Page::Library, id, "The rule library", move || {
        render(&state, &q)
    })
    .await
}
