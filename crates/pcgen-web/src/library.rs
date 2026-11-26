//! Read the same compiled class model used by the editor and engine.
use super::ui::{escape, url};
use super::*;
use std::fmt::Write;

#[derive(Default, Deserialize)]
pub(super) struct LibraryQuery {
    #[serde(default)]
    id: String,
    #[serde(default)]
    class: String,
}

pub(super) async fn page(
    State(state): State<AppState>,
    Query(q): Query<LibraryQuery>,
) -> Html<String> {
    let path = state
        .config
        .cohort_root
        .join("data/rules/rainbow-warweaver.rules.json");
    let loaded = if q.id.is_empty() {
        cached_engine(&state, &path)
    } else {
        super::character_context::load(&state, &q.id).map(|(_, e)| e)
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
            return Html(out);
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
        "Core classes, fixed-list casters, and prestige classes. Every level uses the same rules model.",
        &[],
    );
    let id_param = if q.id.is_empty() {
        String::new()
    } else {
        format!("?id={}", url(&q.id))
    };
    let _ = write!(
        out,
        r#"<section id="class-filter"><h2>Class filter &amp; stress cases</h2><form class="library-filter" method="get" action="/classes"><input type="hidden" name="id" value="{}"><label>Class<select name="class"><option value="" {}>Class directory ({})</option><option value="all" {}>Full tables — all {} classes</option>"#,
        escape(&q.id),
        if q.class.is_empty() { "selected" } else { "" },
        classes.len(),
        if show_all_tables { "selected" } else { "" },
        classes.len()
    );
    for (group_label, group) in [
        (format!("Base classes ({})", base_classes.len()), &base_classes),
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
    // Preserve an invalid query in the control instead of silently showing
    // "All classes" while the result set is empty.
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
        r#"</select></label><button>Apply filter</button></form><details class="library-more"><summary>Browse all {} classes &amp; stress cases</summary><nav class="sub-nav library-class-links" aria-label="Filter by class"><a href="/classes{id_param}" {}>Class directory ({})</a>"#,
        classes.len(),
        if q.class.is_empty() {
            r#"aria-current="page""#
        } else {
            ""
        },
        classes.len()
    );
    for c in &classes {
        let href = if q.id.is_empty() {
            format!("/classes?class={}", url(&c.id))
        } else {
            format!("/classes?id={}&amp;class={}", url(&q.id), url(&c.id))
        };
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
        for (eyebrow, heading, group) in [
            ("FOUNDATION", format!("Base classes ({})", base_classes.len()), &base_classes),
            (
                "ADVANCED ENTRY",
                format!("Prestige classes ({})", prestige_classes.len()),
                &prestige_classes,
            ),
        ] {
            let _ = write!(
                out,
                r#"<section><div class="section-heading"><div><p class="eyebrow">{eyebrow}</p><h2>{}</h2></div></div><div class="directory-grid">"#,
                escape(&heading)
            );
            for c in group {
                let href = if q.id.is_empty() {
                    format!("/classes?class={}", url(&c.id))
                } else {
                    format!("/classes?id={}&amp;class={}", url(&q.id), url(&c.id))
                };
                let sub = if let Some(stat) = &c.spellcasting_ability {
                    format!("{:?} ({stat})", c.spell_power)
                } else if !c.level_spellcaster_advance.is_empty() {
                    "+Spellcasting".to_string()
                } else if c.is_psionic {
                    "Psionic".to_string()
                } else {
                    format!("{:?} BAB", c.attack_progression)
                };
                let _ = write!(
                    out,
                    r#"<a class="directory-card" href="{href}"><strong>{}</strong><small>L{} · {} · {} skill pts · {}</small></a>"#,
                    escape(&c.name),
                    c.max_level,
                    escape(&c.hit_die),
                    c.skill_points_per_level,
                    escape(&sub)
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
        let _ = write!(
            out,
            "<section id=\"{}\"><div class=\"section-heading\"><div><p class=\"eyebrow\">{}</p><h2>{}</h2></div><span class=\"badge\">Max L{} · {}</span></div><p>{} Hit Die · {} skill points per level · {:?} attack progression</p>",
            escape(&c.id.to_ascii_lowercase().replace(' ', "-")),
            if c.is_prestige {
                "PRESTIGE CLASS"
            } else {
                "BASE CLASS"
            },
            escape(&c.name),
            c.max_level,
            escape(&c.hit_die),
            escape(&c.hit_die),
            c.skill_points_per_level,
            c.attack_progression
        );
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
        out.push_str("<div class=\"table-scroll\"><table class=\"class-table\"><thead><tr><th>Level</th><th>Class abilities</th><th>Spellcasting</th>");
        if has_martial {
            out.push_str("<th>Martial progression</th>");
        }
        if has_incarnum {
            out.push_str("<th>Incarnum progression</th>");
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
                    out.push_str("—");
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
                    out.push_str("—");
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
    Html(out)
}
