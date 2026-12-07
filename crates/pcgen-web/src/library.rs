//! Read the same compiled class, variant, and sourcebook governance model used by the editor and engine.

use super::form_spec::{
    DetailsSpec, FieldBuilder, FormSpec, InputSpec, SectionSpec, SelectGroup, SelectOption,
};
use super::ui::{escape, url};
use super::*;
use pcgen_core::{ClassDefinition, RewriteStage, SourceTier};
use std::fmt::Write;

const DEFAULT_CLASSES_PER_PAGE: usize = 48;

#[derive(Default, Deserialize)]
pub(super) struct LibraryQuery {
    #[serde(default)]
    id: String,
    #[serde(default)]
    profile: String,
    #[serde(default)]
    class: String,
    #[serde(default)]
    q: String,
    #[serde(default)]
    page: Option<usize>,
    #[serde(default)]
    per_page: Option<usize>,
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

fn render_governance_tiers(out: &mut String, books: &[pcgen_core::BookSummary]) {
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
}

fn render_book_stage_details(out: &mut String, summary: String, list: &[&pcgen_core::BookSummary]) {
    if list.is_empty() {
        return;
    }
    DetailsSpec::new(summary).open(true).render(out, |out| {
        out.push_str("<ul>");
        for b in list {
            let _ = write!(
                out,
                "<li><strong>{}</strong> <span class=\"badge\">{}</span> — {} · {} authored records</li>",
                escape(&b.title),
                escape(b.tier.short_badge()),
                escape(&b.publisher),
                b.authored_entities
            );
        }
        out.push_str("</ul>");
    });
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
    render_governance_tiers(out, books);
    render_book_stage_details(
        out,
        format!("Active RAW TOML rulebooks ({})", rewritten_books.len()),
        &rewritten_books,
    );
    render_book_stage_details(
        out,
        format!(
            "In-progress RAW TOML rulebooks ({})",
            in_progress_books.len()
        ),
        &in_progress_books,
    );

    if !engine.pack().edition_variants.is_empty() {
        DetailsSpec::new(format!(
            "Preserved 3.0e & earlier-printing variants ({})",
            engine.pack().edition_variants.len()
        ))
        .render(out, |out| {
            out.push_str("<ul>");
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
            out.push_str("</ul>");
        });
    }

    DetailsSpec::new(format!(
        "Complete source catalog ({} manifests)",
        books.len()
    ))
    .render(out, |out| {
        out.push_str("<ul>");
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
        out.push_str("</ul>");
    });
    out.push_str("</section>");
}

fn per_page_options(selected: usize) -> Vec<SelectOption> {
    let mut sizes = vec![12, 24, 48, 100];
    if !sizes.contains(&selected) {
        sizes.push(selected);
        sizes.sort_unstable();
    }
    sizes
        .into_iter()
        .map(|n| SelectOption::new(n.to_string(), format!("{n} / page")).selected(n == selected))
        .collect()
}

fn render_filter_section(
    out: &mut String,
    q: &LibraryQuery,
    profiles: &[(String, String, String)],
    classes: &[&ClassDefinition],
    base_classes: &[&ClassDefinition],
    prestige_classes: &[&ClassDefinition],
    visible_classes: &[&ClassDefinition],
) {
    let show_all_tables = q.class.eq_ignore_ascii_case("all");
    let id_param = ui::id_query(&q.id);
    let dir_href = build_class_href(&q.id, &q.profile, None);
    let selected_per_page = q.per_page.unwrap_or(DEFAULT_CLASSES_PER_PAGE).clamp(1, 200);

    let profile_options: Vec<SelectOption> = profiles
        .iter()
        .enumerate()
        .map(|(index, (slug, rel, label))| {
            let is_sel = if q.profile.is_empty() {
                index == 0
            } else {
                slug.eq_ignore_ascii_case(&q.profile) || rel.eq_ignore_ascii_case(&q.profile)
            };
            SelectOption::new(slug, label).selected(is_sel)
        })
        .collect();

    let leading = vec![
        SelectOption::new("", format!("Class directory ({})", classes.len()))
            .selected(q.class.is_empty()),
        SelectOption::new(
            "all",
            format!("Full tables — all {} classes", classes.len()),
        )
        .selected(show_all_tables),
    ];
    let groups = vec![
        SelectGroup::new(
            format!("Base classes ({})", base_classes.len()),
            base_classes.iter().map(|c| {
                SelectOption::new(&c.id, &c.name)
                    .selected(!show_all_tables && c.id.eq_ignore_ascii_case(&q.class))
            }),
        ),
        SelectGroup::new(
            format!("Prestige classes ({})", prestige_classes.len()),
            prestige_classes.iter().map(|c| {
                SelectOption::new(&c.id, &c.name)
                    .selected(!show_all_tables && c.id.eq_ignore_ascii_case(&q.class))
            }),
        ),
    ];
    let trailing = if !q.class.is_empty() && !show_all_tables && visible_classes.is_empty() {
        vec![SelectOption::new(&q.class, format!("Unknown class: {}", q.class)).selected(true)]
    } else {
        Vec::new()
    };

    SectionSpec::new("class-filter", "Class filter & campaign profile").render(out, |out| {
        FormSpec::plain_get("/classes", "Apply filter")
            .class("library-filter")
            .hidden("id", &q.id)
            .when(q.id.is_empty(), |f| {
                f.select("Rule profile", "profile", profile_options)
            })
            .grouped_select("Class", "class", leading, groups, trailing)
            .input(
                InputSpec::new("Search classes", "q", &q.q, "search")
                    .placeholder("Name, hit die, or tier"),
            )
            .select("Per page", "per_page", per_page_options(selected_per_page))
            .render_plain(out);

        DetailsSpec::new(format!("Browse all {} classes & stress cases", classes.len()))
            .class("library-more")
            .render(out, |out| {
                let _ = write!(
                    out,
                    r#"<nav class="sub-nav library-class-links" aria-label="Filter by class"><a href="{dir_href}" {}>Class directory ({})</a>"#,
                    if q.class.is_empty() {
                        r#"aria-current="page""#
                    } else {
                        ""
                    },
                    classes.len()
                );
                for c in classes {
                    let href = build_class_href(&q.id, &q.profile, Some(&c.id));
                    let _ = write!(
                        out,
                        r#"<a href="{href}" {}>{}</a>"#,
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
                    r#"</nav><h3>Stress cases</h3><ul class="library-case-links"><li><a href="/martial{id_param}">Run the Shadow Pounce stress case</a></li><li><a href="/incarnum{id_param}">Run the Warforged incarnum case</a></li><li><a href="/joker{id_param}">Run the Joker case</a></li></ul>"#
                );
            });
    });
}

fn class_card_subtitle(engine: &Engine, c: &ClassDefinition) -> String {
    let magic_opt = engine
        .class_magic_entity(&c.id)
        .and_then(|e| e.metadata.class_magic.as_ref());
    if let Some(stat) = &c.spellcasting_ability {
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
    }
}

fn matches_class_query(engine: &Engine, c: &ClassDefinition, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    let tier_matches = engine
        .class_magic_entity(&c.id)
        .and_then(|e| e.facts.get("SourceTier"))
        .is_some_and(|t| t.to_ascii_lowercase().contains(needle));
    c.name.to_ascii_lowercase().contains(needle)
        || c.id.to_ascii_lowercase().contains(needle)
        || c.hit_die.to_ascii_lowercase().contains(needle)
        || c.description.to_ascii_lowercase().contains(needle)
        || tier_matches
}

fn render_class_card_group(
    out: &mut String,
    engine: &Engine,
    q: &LibraryQuery,
    eyebrow: &str,
    heading: &str,
    group: &[&ClassDefinition],
) {
    if group.is_empty() {
        return;
    }
    let _ = write!(
        out,
        r#"<section><div class="section-heading"><div><p class="eyebrow">{eyebrow}</p><h2>{}</h2></div></div><div class="directory-grid">"#,
        escape(heading)
    );
    for c in group {
        let href = build_class_href(&q.id, &q.profile, Some(&c.id));
        let sub = class_card_subtitle(engine, c);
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

fn render_class_directory(
    out: &mut String,
    engine: &Engine,
    q: &LibraryQuery,
    base_classes: &[&ClassDefinition],
    prestige_classes: &[&ClassDefinition],
) {
    render_book_governance(out, engine);
    let needle = q.q.trim().to_ascii_lowercase();
    let filtered_base: Vec<&ClassDefinition> = base_classes
        .iter()
        .copied()
        .filter(|c| matches_class_query(engine, c, &needle))
        .collect();
    let filtered_prestige: Vec<&ClassDefinition> = prestige_classes
        .iter()
        .copied()
        .filter(|c| matches_class_query(engine, c, &needle))
        .collect();
    let mut combined: Vec<(bool, &ClassDefinition)> =
        Vec::with_capacity(filtered_base.len() + filtered_prestige.len());
    combined.extend(filtered_base.iter().copied().map(|c| (false, c)));
    combined.extend(filtered_prestige.iter().copied().map(|c| (true, c)));

    let window = ui::paginate(combined.len(), q.page, q.per_page, DEFAULT_CLASSES_PER_PAGE);
    if combined.is_empty() {
        let _ = write!(
            out,
            "<section><h2>No matching classes</h2><p class=\"muted\">No classes matched query &ldquo;{}&rdquo;. Clear the search box to browse all classes.</p></section>",
            escape(q.q.trim())
        );
        return;
    }
    let nav_params = [
        ("id", q.id.as_str()),
        (
            "profile",
            if q.id.is_empty() {
                q.profile.as_str()
            } else {
                ""
            },
        ),
        ("q", q.q.trim()),
    ];
    ui::pagination_nav(
        out,
        "Class catalog pagination",
        "/classes",
        "",
        &nav_params,
        &window,
    );
    let slice = &combined[window.start..window.end];
    let page_base: Vec<&ClassDefinition> = slice
        .iter()
        .filter(|(is_prestige, _)| !is_prestige)
        .map(|(_, c)| *c)
        .collect();
    let page_prestige: Vec<&ClassDefinition> = slice
        .iter()
        .filter(|(is_prestige, _)| *is_prestige)
        .map(|(_, c)| *c)
        .collect();
    render_class_card_group(
        out,
        engine,
        q,
        "FOUNDATION",
        &format!("Base classes ({})", filtered_base.len()),
        &page_base,
    );
    render_class_card_group(
        out,
        engine,
        q,
        "ADVANCED ENTRY",
        &format!("Prestige classes ({})", filtered_prestige.len()),
        &page_prestige,
    );
    ui::pagination_nav(
        out,
        "Class catalog pagination (bottom)",
        "/classes",
        "",
        &nav_params,
        &window,
    );
}

fn render_class_table_row(
    out: &mut String,
    c: &ClassDefinition,
    m: &pcgen_core::magic::ClassMagic,
    level: u32,
) {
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
    render_subsystem_cells(out, m, level);
    out.push_str("</tr>");
}

fn render_subsystem_cells(out: &mut String, m: &pcgen_core::magic::ClassMagic, level: u32) {
    let key = level.to_string();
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
}

fn render_class_detail_section(out: &mut String, engine: &Engine, c: &ClassDefinition) {
    let Some(e) = engine.class_magic_entity(&c.id) else {
        return;
    };
    let Some(m) = e.metadata.class_magic.as_ref() else {
        return;
    };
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
        DetailsSpec::new(format!(
            "Available ACFs, Class Variants & Edition Printings ({})",
            class_variants.len()
        ))
        .open(true)
        .render(out, |out| {
            out.push_str("<ul>");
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
            out.push_str("</ul>");
        });
    }
    out.push_str("<div class=\"table-scroll\"><table class=\"class-table\"><thead><tr><th>Level</th><th>Class abilities</th><th>Spellcasting</th>");
    for (present, heading) in [
        (m.martial.is_some(), "Martial progression"),
        (m.incarnum.is_some(), "Incarnum progression"),
        (m.psionic.is_some(), "Psionics"),
        (m.invocations.is_some(), "Invocations"),
        (m.pact_binding.is_some(), "Pact Binding"),
        (m.shadow_magic.is_some(), "Shadow Magic"),
        (m.truenaming.is_some(), "Truenaming"),
    ] {
        if present {
            let _ = write!(out, "<th>{heading}</th>");
        }
    }
    out.push_str("</tr></thead><tbody>");
    for level in 1..=c.max_level {
        render_class_table_row(out, c, m, level);
    }
    out.push_str("</tbody></table></div>");
    DetailsSpec::new("Source and implementation coverage").render(out, |out| {
        let _ = write!(out, "<p>{}</p>", escape(&e.source));
        if let Some(gap) = e.facts.get("NativeRulePending") {
            let _ = write!(out, "<p>{}</p>", escape(gap));
        }
        out.push_str("<p>Progression and access are data. Target-specific actions require their own supported resolver; a feature listed here does not imply every encounter interaction is automated.</p>");
    });
    out.push_str("</section>");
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
            super::ui::notice_form_error(&mut out, &e);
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
    render_filter_section(
        &mut out,
        q,
        &profiles,
        &classes,
        &base_classes,
        &prestige_classes,
        &visible_classes,
    );
    if q.class.is_empty() {
        render_class_directory(&mut out, &engine, q, &base_classes, &prestige_classes);
    } else if !show_all_tables && visible_classes.is_empty() {
        out.push_str("<section><h2>No matching class</h2><p>Choose another class or Class directory above.</p></section>");
    } else {
        for c in visible_classes {
            render_class_detail_section(&mut out, &engine, c);
        }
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
