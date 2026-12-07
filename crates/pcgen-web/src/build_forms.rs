//! Acquisition editing through declarative forms. Audit and projection belong to the engine.

use super::form_spec::{
    datalist, DetailsSpec, FieldBuilder, FormSpec, InputSpec, SectionSpec, SelectGroup,
    SelectOption, ABILITIES,
};
use super::ui::{escape, url};
use super::*;
use axum::Form;
use pcgen_core::{build::*, DraftSpell};
use pcgen_engine::snapshot::SnapshotDomain;
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
};

const ALIGNMENT_CODES: [&str; 9] = ["LG", "NG", "CG", "LN", "TN", "CN", "LE", "NE", "CE"];

#[derive(Default, Deserialize)]
pub(super) struct QueryForm {
    #[serde(default)]
    id: String,
    #[serde(default)]
    level: u32,
    #[serde(default)]
    profile: String,
    #[serde(default)]
    species_family: String,
    #[serde(default)]
    include_monsters: Option<String>,
    #[serde(default)]
    flash: Option<u64>,
}

pub(super) fn decisions(out: &mut String, a: &pcgen_engine::build::BuildAudit, level: Option<u32>) {
    let tags_html = if a.tags.is_empty() {
        String::new()
    } else {
        format!(
            " · Tags: {}",
            a.tags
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
    let primary_status = a.verified_status();
    let _ = write!(
        out,
        "<p class=\"audit-status\">Build status: <span class=\"decision {:?}\"><strong>{}</strong></span>{}. Derived numbers do not certify legality.</p><div class=\"table-scroll\"><table class=\"audit-table\"><thead><tr><th>Level</th><th>Subject</th><th>Tag</th><th>Status</th><th>Evidence</th></tr></thead><tbody>",
        primary_status,
        primary_status.label(),
        tags_html
    );
    for d in a
        .decisions
        .iter()
        .filter(|d| level.is_none_or(|n| d.level == n || d.level == 0))
    {
        let decision_tags = if d.tags.is_empty() {
            "—".to_string()
        } else {
            d.tags
                .iter()
                .map(|t| {
                    format!(
                        "<span class=\"badge badge-{}\">{}</span>",
                        t.label().to_lowercase(),
                        escape(t.label())
                    )
                })
                .collect::<Vec<_>>()
                .join(" ")
        };
        let _ = write!(
            out,
            "<tr><td>{}</td><td>{}</td><td>{}</td><td><span class=\"decision {:?}\">{}</span></td><td>{}",
            d.level,
            escape(&d.subject),
            decision_tags,
            d.status,
            d.status.label(),
            escape(&d.explanation)
        );
        if let Some(source) = &d.source {
            let _ = write!(
                out,
                "<details><summary>RAW source</summary><p>{}</p></details>",
                escape(source)
            );
        }
        out.push_str("</td></tr>");
    }
    out.push_str("</tbody></table></div>");
}

fn grouped_class_select_groups(
    engine: &Engine,
    selected_id: Option<&str>,
    with_details: bool,
) -> Vec<SelectGroup> {
    let all = character_context::classes(engine);
    let (base, prestige) = character_context::split_base_and_prestige(&all);
    [
        (format!("Base classes ({})", base.len()), base),
        (format!("Prestige classes ({})", prestige.len()), prestige),
    ]
    .into_iter()
    .map(|(label, group)| {
        SelectGroup::new(
            label,
            group.into_iter().map(|c| {
                let selected = selected_id.is_some_and(|sel| sel.eq_ignore_ascii_case(&c.id));
                let opt_label = if with_details {
                    format!(
                        "{} ({}, {} skill pts/lvl)",
                        c.name, c.hit_die, c.skill_points_per_level
                    )
                } else {
                    c.name.clone()
                };
                SelectOption::new(&c.id, opt_label).selected(selected)
            }),
        )
    })
    .collect()
}

fn build_form(op: &str, level: u32, submit: &str) -> FormSpec {
    FormSpec::new(op, submit)
        .action("/build")
        .hidden("level", level.to_string())
}

fn render_create_form(out: &mut String, state: &AppState, q: &QueryForm, open_by_default: bool) {
    let selected_profile = q.profile.as_str();
    let include_monsters =
        crate::lens_build_forms::parse_truthy_flag(q.include_monsters.as_deref());
    let profiles = super::available_rule_profiles(&state.config);
    let active_rel = if selected_profile.is_empty() {
        super::DEFAULT_RULE_PROFILE_REL
    } else {
        profiles
            .iter()
            .find(|(slug, rel, _)| {
                slug.eq_ignore_ascii_case(selected_profile)
                    || rel.eq_ignore_ascii_case(selected_profile)
            })
            .map(|(_, rel, _)| rel.as_str())
            .unwrap_or(selected_profile)
    };
    let pcc_path = super::resolve_rule_path(&state.config, active_rel);
    let engine = cached_engine(state, &pcc_path).ok();

    let profile_options: Vec<SelectOption> = profiles
        .iter()
        .map(|(slug, rel, label)| {
            let sel = rel.eq_ignore_ascii_case(active_rel)
                || (!selected_profile.is_empty() && slug.eq_ignore_ascii_case(selected_profile));
            SelectOption::new(rel, label).selected(sel)
        })
        .collect();
    let class_groups = engine
        .as_ref()
        .map(|e| grouped_class_select_groups(e, Some("Fighter"), false))
        .unwrap_or_default();
    let class_fallback = if engine.is_none() {
        vec![SelectOption::new("Fighter", "Fighter").selected(true)]
    } else {
        Vec::new()
    };
    let race_picker = engine.as_ref().map(|e| {
        crate::lens_build_forms::build_race_family_select_groups(
            e.pack(),
            "Human",
            &q.species_family,
            include_monsters,
        )
    });

    DetailsSpec::new("Create a new character with acquisition history")
        .open(open_by_default)
        .intro("Start a character directly with level-1 origin scores and chronological acquisition tracking.")
        .render(out, |out| {
            if let Some((_, _, ref tree)) = race_picker {
                crate::lens_build_forms::render_species_family_filter_bar(
                    out,
                    "/build",
                    &[("profile", selected_profile)],
                    tree,
                    &q.species_family,
                    include_monsters,
                );
            }
            FormSpec::plain_post("/build", "Create character & start history")
                .hidden("op", "create")
                .hidden("level", "1")
                .hidden("revision", "0")
                .div("grid", |g| {
                    let g = g
                        .select("Rule profile", "pcc", profile_options)
                        .text("Character ID (slug)", "id", "")
                        .text("Character name", "name", "");
                    let g = match race_picker {
                        Some((leading, groups, _)) => g.grouped_select(
                            "Species Family → Subrace / Branch",
                            "race_id",
                            leading,
                            groups,
                            [],
                        ),
                        None => g.datalist_input("Race", "race_id", "Human", "text", "create-races"),
                    };
                    g.datalist_input(
                            "Initial alignment",
                            "alignment",
                            "NG",
                            "text",
                            "create-alignments",
                        )
                        .select(
                            "Character type",
                            "character_type",
                            [
                                SelectOption::new("PC", "PC (Player Character)").selected(true),
                                SelectOption::new("NPC", "NPC"),
                            ],
                        )
                        .grouped_select("Level 1 class", "class", class_fallback, class_groups, [])
                        .number("Level 1 Hit Die roll", "hp", "6")
                })
                .div("ability-score-grid", |g| {
                    g.for_each(ABILITIES, |g, ability| g.number(ability, ability, "10"))
                })
                .render_plain(out);

            datalist(out, "create-alignments", ALIGNMENT_CODES);
        });
}

fn render_import_foundry_form(out: &mut String, state: &AppState) {
    let profiles = super::available_rule_profiles(&state.config);
    let mut profile_options = Vec::with_capacity(profiles.len() + 1);
    profile_options.push(
        SelectOption::new(
            "",
            "Auto-detect from Foundry actor (PF1 -> pf1_core, D35E -> wotc_official)",
        )
        .selected(true),
    );
    for (_, rel, label) in profiles {
        profile_options.push(SelectOption::new(rel, label));
    }

    DetailsSpec::new("Import FoundryVTT Actor JSON")
        .intro("Paste a FoundryVTT D35E or PF1 character Actor JSON document to create a persisted SAVE_SCHEMA = 3 character with automatic RuleLens detection.")
        .render(out, |out| {
            FormSpec::plain_post("/build", "Import FoundryVTT actor")
                .hidden("op", "import_foundry")
                .hidden("level", "1")
                .hidden("revision", "0")
                .div("grid", |g| {
                    g.text("Character ID override (optional)", "id", "").select(
                        "Rule profile override (optional)",
                        "pcc",
                        profile_options,
                    )
                })
                .textarea_rows("FoundryVTT Actor JSON (D35E or PF1)", "foundry_json", "", 10)
                .render_plain(out);
        });
}

fn render_empty_landing(out: &mut String, state: &AppState, q: &QueryForm) {
    out.push_str("<section><h2>Start or select a character</h2>");
    render_create_form(out, state, q, true);
    render_import_foundry_form(out, state);
    if let Ok(items) = state.repository.list() {
        if !items.is_empty() {
            let _ = write!(
                out,
                "<h3>Open an existing character ({})</h3><div class=\"directory-grid\">",
                items.len()
            );
            for item in items {
                let classes = if item.class_ids.is_empty() {
                    "No class levels".to_string()
                } else {
                    item.class_ids.join(" / ")
                };
                let _ = write!(
                    out,
                    "<a class=\"directory-card\" href=\"/build?id={}\"><strong>{}</strong><small>Level {} · {}</small></a>",
                    url(&item.id),
                    escape(&item.name),
                    item.total_level,
                    escape(&classes)
                );
            }
            out.push_str("</div>");
        }
    }
    out.push_str("<p class=\"muted\">Need a current-projection sheet without chronological history? <a href=\"/editor\">Open the flat character studio</a>.</p></section>");
}

fn render_level_nav(
    out: &mut String,
    id: &str,
    d: &CharacterDraft,
    audit: &pcgen_engine::build::BuildAudit,
    n: u32,
) {
    let primary_status = audit.verified_status();
    let _ = write!(
        out,
        "<section id=\"levels\"><div class=\"section-heading\"><h2>{}</h2><span class=\"decision {:?}\">{}</span></div>",
        escape(&d.name),
        primary_status,
        primary_status.label()
    );
    if d.build_history.is_some() {
        out.push_str("<nav aria-label=\"Build levels\">");
        for f in &d.advancement {
            let label = f
                .lanes
                .iter()
                .map(|l| format!("{} {}", l.class_id, l.class_level))
                .collect::<Vec<_>>()
                .join(" / ");
            let _ = write!(
                out,
                "<a href=\"/build?id={}&level={}#history\" {}>Level {} · {}</a>",
                url(id),
                f.character_level,
                if f.character_level == n {
                    "aria-current=\"step\""
                } else {
                    ""
                },
                f.character_level,
                escape(&label)
            );
        }
        let _ = write!(
            out,
            "<a href=\"/build?id={}&level={}#history\" {}>Add level +</a></nav>",
            url(id),
            d.total_level() + 1,
            if n == d.total_level() + 1 {
                "aria-current=\"step\""
            } else {
                ""
            }
        );
    } else {
        out.push_str("<p class=\"muted\">Existing class progression (initialize history below before editing per-level acquisitions):</p><ul class=\"pill-list\">");
        for f in &d.advancement {
            let label = f
                .lanes
                .iter()
                .map(|l| format!("{} {}", l.class_id, l.class_level))
                .collect::<Vec<_>>()
                .join(" / ");
            let _ = write!(
                out,
                "<li><strong>Level {}</strong> · {}</li>",
                f.character_level,
                escape(&label)
            );
        }
        out.push_str("</ul>");
    }
    out.push_str("</section>");
}

fn render_build_datalists(out: &mut String, e: &Engine, d: &CharacterDraft, h: &BuildHistory) {
    let mut skills: Vec<&str> = e.pack().skills.values().map(|s| s.name.as_str()).collect();
    skills.sort_unstable();
    skills.dedup();
    datalist(out, "build-skills", skills);

    let mut feats: Vec<&str> = e
        .pack()
        .abilities
        .values()
        .filter(|a| matches!(a.category.as_deref(), Some("FEAT" | "Flaw")))
        .map(|a| a.name.as_str())
        .collect();
    feats.sort_unstable();
    feats.dedup();
    datalist(out, "build-feats", feats);

    let mut owned_feats: Vec<&str> = h
        .events
        .iter()
        .filter_map(|ev| match &ev.action {
            Acquisition::Feat { name } | Acquisition::RetrainFeat { new: name, .. } => {
                Some(name.as_str())
            }
            _ => None,
        })
        .chain(d.abilities.iter().map(|(_, name)| name.as_str()))
        .collect();
    owned_feats.sort_unstable();
    owned_feats.dedup();
    datalist(out, "build-owned-feats", owned_feats);

    let mut spells: Vec<&str> = e.pack().spells.values().map(|s| s.name.as_str()).collect();
    spells.sort_unstable();
    spells.dedup();
    datalist(out, "build-spells", spells);

    let mut tracks: Vec<String> = d.class_levels().into_iter().map(|c| c.class_id).collect();
    for c in character_context::classes(e) {
        if c.spellcasting_ability.is_some() {
            tracks.push(c.id.clone());
        }
    }
    tracks.sort_unstable();
    tracks.dedup();
    datalist(out, "build-tracks", tracks.iter().map(String::as_str));

    let mut choice_keys = BTreeSet::new();
    for entity in &e.pack().entities {
        if let Some(m) = &entity.metadata.class_magic {
            for rule in &m.choices {
                choice_keys.insert(rule.key.clone());
            }
            if let Some(sc) = &m.school_choice {
                choice_keys.insert(sc.choice_key.clone());
            }
            if let Some(al) = &m.advanced_learning {
                for lvl in &al.levels {
                    choice_keys.insert(format!("{}.AdvancedLearning.{lvl}", entity.name));
                }
            }
        }
    }
    choice_keys.insert("Sacred Exorcist.ChosenFoe".to_string());
    datalist(out, "build-choices", choice_keys.iter().map(String::as_str));
    datalist(out, "build-abilities", ABILITIES);
    datalist(out, "build-alignments", ALIGNMENT_CODES);
}

struct AcquisitionField {
    label: &'static str,
    key: &'static str,
    kind: &'static str,
    list_id: Option<&'static str>,
}

struct AcquisitionFormDef {
    kind: &'static str,
    title: &'static str,
    fields: &'static [AcquisitionField],
}

const ACQUISITION_FORMS: &[AcquisitionFormDef] = &[
    AcquisitionFormDef {
        kind: "skill",
        title: "Add skill ranks",
        fields: &[
            AcquisitionField {
                label: "Skill",
                key: "name",
                kind: "text",
                list_id: Some("build-skills"),
            },
            AcquisitionField {
                label: "Ranks gained",
                key: "amount",
                kind: "number",
                list_id: None,
            },
        ],
    },
    AcquisitionFormDef {
        kind: "feat",
        title: "Acquire feat",
        fields: &[AcquisitionField {
            label: "Feat",
            key: "name",
            kind: "text",
            list_id: Some("build-feats"),
        }],
    },
    AcquisitionFormDef {
        kind: "retrain",
        title: "Retrain feat",
        fields: &[
            AcquisitionField {
                label: "Old feat",
                key: "old",
                kind: "text",
                list_id: Some("build-owned-feats"),
            },
            AcquisitionField {
                label: "New feat",
                key: "name",
                kind: "text",
                list_id: Some("build-feats"),
            },
        ],
    },
    AcquisitionFormDef {
        kind: "spell",
        title: "Learn spell",
        fields: &[
            AcquisitionField {
                label: "Spell",
                key: "name",
                kind: "text",
                list_id: Some("build-spells"),
            },
            AcquisitionField {
                label: "Casting class",
                key: "track",
                kind: "text",
                list_id: Some("build-tracks"),
            },
            AcquisitionField {
                label: "Spell level",
                key: "amount",
                kind: "number",
                list_id: None,
            },
        ],
    },
    AcquisitionFormDef {
        kind: "choice",
        title: "Record class choice",
        fields: &[
            AcquisitionField {
                label: "Choice key",
                key: "name",
                kind: "text",
                list_id: Some("build-choices"),
            },
            AcquisitionField {
                label: "Selected value",
                key: "value",
                kind: "text",
                list_id: None,
            },
        ],
    },
    AcquisitionFormDef {
        kind: "evidence",
        title: "Record prerequisite evidence",
        fields: &[AcquisitionField {
            label: "Evidence statement / rule key",
            key: "name",
            kind: "text",
            list_id: None,
        }],
    },
    AcquisitionFormDef {
        kind: "ability",
        title: "Level-up ability increase",
        fields: &[AcquisitionField {
            label: "Ability (STR, DEX, CON, INT, WIS, CHA)",
            key: "name",
            kind: "text",
            list_id: Some("build-abilities"),
        }],
    },
];

fn render_acquisition_forms(out: &mut String, id: &str, rev: u64, n: u32) {
    for spec in ACQUISITION_FORMS {
        let form = build_form(spec.kind, n, "Add acquisition at this level").div("grid", |g| {
            g.for_each(spec.fields.iter(), |g, field| {
                if spec.kind == "skill" && field.key == "amount" {
                    g.input(
                        InputSpec::new(field.label, field.key, "", "number")
                            .step("0.5")
                            .min("0.5")
                            .required(true),
                    )
                } else if let Some(list) = field.list_id {
                    g.datalist_input(field.label, field.key, "", field.kind, list)
                } else if field.kind == "number" {
                    g.number(field.label, field.key, "")
                } else {
                    g.text(field.label, field.key, "")
                }
            })
        });
        DetailsSpec::new(spec.title).render_form(out, id, rev, &form);
    }
}

fn render_level_events_list(out: &mut String, id: &str, h: &BuildHistory, rev: u64, n: u32) {
    out.push_str("<ol class=\"acquisitions\">");
    for (i, event) in h
        .events
        .iter()
        .enumerate()
        .filter(|(_, event)| event.level == n)
    {
        let _ = write!(
            out,
            "<li><div class=\"event-row\"><span>{}</span><div class=\"event-actions\">",
            escape(&event.action.label())
        );
        for (operation, btn_label, neighbor) in [
            ("earlier", "Move earlier", i.checked_sub(1)),
            ("later", "Move later", i.checked_add(1)),
        ] {
            if neighbor
                .and_then(|j| h.events.get(j))
                .is_some_and(|ev| ev.level == n)
            {
                build_form(operation, n, btn_label)
                    .hidden("index", i.to_string())
                    .render(out, id, rev);
            }
        }
        build_form("remove", n, "Remove acquisition")
            .hidden("index", i.to_string())
            .render(out, id, rev);
        out.push_str("</div></div></li>");
    }
    out.push_str("</ol>");
}

fn render_history_section(
    out: &mut String,
    id: &str,
    d: &CharacterDraft,
    e: &Engine,
    h: &BuildHistory,
    rev: u64,
    n: u32,
) {
    SectionSpec::new("history", "Acquisition history").render(out, |out| {
        DetailsSpec::new("Edit starting identity and scores").render_form(
            out,
            id,
            rev,
            &build_form("origin", n, "Save origin and re-evaluate history")
                .div("grid", |g| {
                    g.text("Name", "name", &d.name).datalist_input(
                        "Initial alignment",
                        "alignment",
                        &h.initial_alignment,
                        "text",
                        "build-alignments",
                    )
                })
                .div("ability-score-grid", |g| {
                    g.for_each(ABILITIES, |g, ability| {
                        g.number(
                            ability,
                            ability,
                            h.initial_stats.get(ability).unwrap_or(&10).to_string(),
                        )
                    })
                }),
        );

        build_form("completeness", n, "Update completeness")
            .number(
                "Inputs recorded through level (not a legality claim)",
                "through",
                h.recorded_through.to_string(),
            )
            .render(out, id, rev);

        let _ = write!(out, "<h3>Level {n}</h3>");
        let mut milestones = Vec::new();
        if n == 1 || n.is_multiple_of(3) {
            milestones.push("General feat slot (levels 1, 3, 6, 9, 12, 15, 18)");
        }
        if n > 0 && n.is_multiple_of(4) {
            milestones.push("+1 ability score increase (every 4 character levels)");
        }
        if n == 1 {
            milestones.push("First-level skill points ×4");
        }
        let _ = write!(
            out,
            "<div class=\"milestone-banner\"><span><strong>Completeness:</strong> recorded through level {} of {}</span>{}</div>",
            h.recorded_through,
            d.total_level(),
            if milestones.is_empty() {
                String::new()
            } else {
                format!(
                    "<span><strong>Level {n} milestones:</strong> {}</span>",
                    escape(&milestones.join(" · "))
                )
            }
        );

        let frame_at_n = d.advancement.iter().find(|f| f.character_level == n);
        let lane = frame_at_n.and_then(|f| f.lanes.first());
        let selected_class = lane.map(|l| l.class_id.as_str()).or(Some("Fighter"));
        let lane2 = frame_at_n.and_then(|f| f.lanes.get(1));
        let has_gestalt = d.advancement.iter().any(|f| f.lanes.len() > 1);
        build_form("class", n, "Save level")
            .div("grid", |g| {
                g.grouped_select(
                    "Class",
                    "class",
                    [],
                    grouped_class_select_groups(e, selected_class, true),
                    [],
                )
                .number(
                    "Hit die roll",
                    "hp",
                    lane.and_then(|l| l.hit_points_gained)
                        .unwrap_or(1)
                        .to_string(),
                )
                .datalist_input(
                    "Casting track advanced (leave empty if none)",
                    "track",
                    lane.and_then(|l| l.advances.first())
                        .map(String::as_str)
                        .unwrap_or(""),
                    "text",
                    "build-tracks",
                )
            })
            .when(has_gestalt, |f| {
                f.details_open(format!("Secondary gestalt lane (Level {n})"), |g| {
                    g.div("grid", |grid| {
                        grid.grouped_select(
                            "Secondary class",
                            "lane2_class",
                            [SelectOption::new("", "None (single lane)")],
                            grouped_class_select_groups(
                                e,
                                lane2.map(|l| l.class_id.as_str()),
                                false,
                            ),
                            [],
                        )
                        .number(
                            "Secondary Hit Die roll",
                            "lane2_hp",
                            lane2
                                .and_then(|l| l.hit_points_gained)
                                .unwrap_or(1)
                                .to_string(),
                        )
                        .datalist_input(
                            "Secondary casting track advanced",
                            "lane2_track",
                            lane2
                                .and_then(|l| l.advances.first())
                                .map(String::as_str)
                                .unwrap_or(""),
                            "text",
                            "build-tracks",
                        )
                    })
                })
            })
            .render(out, id, rev);

        render_level_events_list(out, id, h, rev, n);

        if n <= d.total_level() {
            render_acquisition_forms(out, id, rev, n);
            render_build_datalists(out, e, d, h);
        }
    });
}

fn render_missing_history(out: &mut String, id: &str, d: &CharacterDraft, rev: u64, n: u32) {
    SectionSpec::new("history", "History missing")
        .intro("Current totals are retained until you start a history. Enter original level-1 scores. Starting a history replaces final skill, feat, spell and choice inputs with the acquisitions you record; existing class levels remain. No earlier acquisitions will be inferred.")
        .render(out, |out| {
            build_form("start", n, "Start explicit acquisition history")
                .div("ability-score-grid", |g| {
                    g.for_each(ABILITIES, |g, ability| {
                        g.number(
                            ability,
                            ability,
                            d.stats.get(ability).unwrap_or(&10).to_string(),
                        )
                    })
                })
                .div("grid", |g| g.text("Initial alignment", "alignment", &d.alignment))
                .render(out, id, rev);
        });
}

fn render_audit_section(
    out: &mut String,
    audit: &pcgen_engine::build::BuildAudit,
    snapshot: &pcgen_engine::CharacterSnapshot,
    validation_diagnostics: &[String],
    n: u32,
) {
    SectionSpec::new("audit", "Qualification at acquisition").render(out, |out| {
        if !snapshot.is_available() {
            if snapshot.any_domain_available() {
                ui::partial_domain_summary(out, snapshot);
            } else {
                ui::domain_warning_banner(
                    out,
                    SnapshotDomain::CoreStats,
                    &snapshot.domain_validity(SnapshotDomain::CoreStats),
                );
            }
        }
        if !validation_diagnostics.is_empty() {
            out.push_str("<div class=\"notice error\" role=\"alert\" aria-live=\"polite\"><strong>Validation diagnostics</strong><ul>");
            for diag in validation_diagnostics {
                let _ = write!(out, "<li>{}</li>", escape(diag));
            }
            out.push_str("</ul></div>");
        }
        decisions(out, audit, Some(n));
    });
}

fn render(state: &AppState, q: &QueryForm, flash: Option<&super::flash::FlashEntry>) -> String {
    let anchors: &[(&str, &str)] = if q.id.is_empty() {
        &[]
    } else {
        &[
            ("levels", "Levels"),
            ("ancestry", "Ancestry & templates"),
            ("history", "Acquisitions"),
            ("lenses", "Lenses & extensions"),
            ("fcb", "Favored class bonuses"),
            ("archetypes", "Archetype stack"),
            ("decisions", "Decision slots"),
            ("audit", "Qualification audit"),
        ]
    };
    let mut out = ui::start(
        ui::Page::Studio,
        &q.id,
        "Build",
        "Record acquisitions in order. Class entry is checked before that level's choices.",
        anchors,
    );
    if let Some(fl) = flash {
        ui::notice_flash(&mut out, fl);
        if !fl.raw_html.is_empty() {
            out.push_str(&fl.raw_html);
        }
    }
    if q.id.is_empty() {
        render_empty_landing(&mut out, state, q);
        ui::finish(&mut out, "No history is invented for imported characters");
        return if let Some((action, values)) = flash.and_then(|fl| fl.restore_form.as_ref()) {
            super::workbench::restore_form(out, action, values)
        } else {
            out
        };
    }

    let level_s = q.level.max(1).to_string();
    ui::character_bar(
        &mut out,
        state,
        "/build",
        &q.id,
        &[],
        &[
            (&format!("/?id={}", url(&q.id)), "Character overview"),
            (
                &format!("/spellcasting?id={}", url(&q.id)),
                "Spellcasting tracks",
            ),
            (&format!("/class-play?id={}", url(&q.id)), "Encounter desk"),
            ("/build", "New character +"),
            (
                &format!("/editor?id={}", url(&q.id)),
                "Flat character studio",
            ),
        ],
    );
    ui::history_bar(&mut out, state, &q.id, "/build", &[("level", &level_s)]);

    let result = (|| -> forms::FormResult<()> {
        let (env, e) = character_context::load(state, &q.id)?;
        let d = &env.character;
        let snapshot = e.evaluate(d);
        let audit = e.audit_build(d);
        let validation_diagnostics = e.validate(d);
        let rev = d.class_play.revision;
        let n = if q.level == 0 {
            d.total_level().max(1)
        } else {
            q.level
        };
        render_level_nav(&mut out, &q.id, d, &audit, n);
        let include_monsters =
            crate::lens_build_forms::parse_truthy_flag(q.include_monsters.as_deref());
        crate::lens_build_forms::render_ancestry_section(
            &mut out,
            &q.id,
            d,
            &e,
            n,
            &q.species_family,
            include_monsters,
        );
        if let Some(h) = &d.build_history {
            render_history_section(&mut out, &q.id, d, &e, h, rev, n);
        } else {
            render_missing_history(&mut out, &q.id, d, rev, n);
        }
        crate::lens_build_forms::render_lens_and_decisions_sections(
            &mut out, state, &q.id, d, &e, n,
        );
        render_audit_section(&mut out, &audit, &snapshot, &validation_diagnostics, n);
        Ok(())
    })();
    if let Err(err) = result {
        ui::notice_form_error(&mut out, &err);
    }
    ui::finish(
        &mut out,
        "Invalid drafts may be saved. Qualification and implementation coverage remain visible.",
    );
    out
}

pub(super) async fn page(
    State(state): State<AppState>,
    Query(q): Query<QueryForm>,
) -> axum::response::Response {
    let flash = state.flash.take(q.flash);
    let id = q.id.clone();
    ui::render_blocking(ui::Page::Studio, id, "Build", move || {
        render(&state, &q, flash.as_ref())
    })
    .await
}

fn form_required<'a>(f: &'a BTreeMap<String, String>, key: &str) -> forms::FormResult<&'a str> {
    f.get(key)
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| forms::FormError::invalid_field(format!("Missing {key}")))
}

fn parse_starting_stats(f: &BTreeMap<String, String>) -> forms::FormResult<BTreeMap<String, i32>> {
    let mut stats = BTreeMap::new();
    for key in ABILITIES {
        let score = form_required(f, key)?
            .parse::<i32>()
            .map_err(|_| forms::FormError::invalid_field("Invalid starting score"))?;
        if !(1..=100).contains(&score) {
            return Err(forms::FormError::invalid_field(
                "Starting score must be 1 through 100",
            ));
        }
        stats.insert(key.into(), score);
    }
    Ok(stats)
}

fn create_build_draft(
    state: &AppState,
    f: &BTreeMap<String, String>,
    preloaded: Option<&(PathBuf, Arc<Engine>)>,
) -> forms::FormResult<()> {
    let id = form_required(f, "id")?;
    if !id
        .bytes()
        .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
    {
        return Err(forms::FormError::invalid_field(
            "Use letters, digits, hyphens or underscores for the character ID",
        ));
    }
    if state.repository.load(id).is_ok() {
        return Err(forms::FormError::conflict(format!(
            "Character '{id}' already exists"
        )));
    }
    let requested_pcc = f
        .get("pcc")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or(super::DEFAULT_RULE_PROFILE_REL);
    let resolved = super::resolve_rule_path(&state.config, requested_pcc);
    let pcc_path =
        std::path::absolute(&resolved).map_err(|e| forms::FormError::rule_data(e.to_string()))?;
    let engine = match preloaded {
        Some((preloaded_path, preloaded_engine)) if *preloaded_path == resolved => {
            preloaded_engine.clone()
        }
        _ => cached_engine(state, &pcc_path)?,
    };
    let stats = parse_starting_stats(f)?;
    let class = form_required(f, "class")?;
    let def = engine
        .pack()
        .classes
        .get(class)
        .ok_or_else(|| forms::FormError::invalid_field("Unknown class"))?;
    let hp = form_required(f, "hp")?
        .parse::<i32>()
        .map_err(|_| forms::FormError::invalid_field("Invalid HP roll"))?;
    let die = def
        .hit_die
        .trim_start_matches('d')
        .parse::<i32>()
        .map_err(|_| forms::FormError::rule_data("Unknown hit die"))?;
    if hp < 1 || hp > die {
        return Err(forms::FormError::invalid_field(
            "HP roll is outside the hit die",
        ));
    }
    let alignment = form_required(f, "alignment")?.to_string();
    let character_type = f
        .get("character_type")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or("PC")
        .to_string();
    let race_id = form_required(f, "race_id")?;
    let race_def =
        engine.pack().races.get(race_id).or_else(|| {
            engine.pack().races.values().find(|r| {
                r.id.eq_ignore_ascii_case(race_id) || r.name.eq_ignore_ascii_case(race_id)
            })
        });
    if character_type.eq_ignore_ascii_case("PC") {
        if let Some(race) = race_def {
            match race.playability {
                pcgen_core::RacePlayability::NonPlayable => {
                    return Err(forms::FormError::rejected(format!(
                        "Race '{}' is non-playable (LA: —) and cannot be used for a PC",
                        race.name
                    )));
                }
                pcgen_core::RacePlayability::CohortOnly => {
                    return Err(forms::FormError::rejected(format!(
                        "Race '{}' is cohort-only and cannot be used for a PC",
                        race.name
                    )));
                }
                pcgen_core::RacePlayability::Playable => {}
            }
        }
    }
    let mut draft = CharacterDraft {
        id: id.into(),
        name: form_required(f, "name")?.into(),
        race_id: race_id.into(),
        alignment: alignment.clone(),
        character_type,
        stats: stats.clone(),
        advancement: vec![pcgen_core::AdvancementFrame::single(1, class, 1, hp, 0)],
        build_history: Some(BuildHistory {
            initial_stats: stats,
            initial_alignment: alignment,
            recorded_through: 1,
            events: vec![],
        }),
        ..CharacterDraft::default()
    };
    draft.refresh_build_projection()?;
    draft.class_play.revision = 1;
    let pcc_str = super::relativize_rule_path(&state.config, &pcc_path);
    let env = NativeSaveEnvelope::new(
        draft,
        engine.pack().header.rules_fingerprint.clone(),
        engine.pack().header.data_ref.clone(),
    )
    .with_pcc(Some(pcc_str));
    state.repository.save(&env).map_err(forms::FormError::from)
}

async fn save_create(
    state: AppState,
    f: BTreeMap<String, String>,
    q: QueryForm,
) -> axum::response::Response {
    let requested_pcc = f
        .get("pcc")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or(super::DEFAULT_RULE_PROFILE_REL)
        .to_string();
    let preloaded = super::load_rule_engine(&state, requested_pcc).await.ok();
    let joined = {
        let lock = state.mutation_lock.clone();
        let _lock = lock.lock().await;
        let state_for_save = state.clone();
        tokio::task::spawn_blocking(move || {
            let create_res = create_build_draft(&state_for_save, &f, preloaded.as_ref());
            (create_res, f)
        })
        .await
    };
    match joined {
        Ok((Ok(()), _)) => {
            let tok_s = state
                .flash
                .put(super::flash::FlashEntry::ok(
                    "Created character with explicit acquisition history.",
                ))
                .to_string();
            super::flash::see_other(super::flash::redirect_url(
                "/build",
                [
                    ("id", q.id.as_str()),
                    ("level", "1"),
                    ("flash", tok_s.as_str()),
                ],
            ))
        }
        Ok((Err(e), f)) => {
            let mut entry = super::flash::FlashEntry::from_form_error("Not saved", &e);
            entry.restore_form = serde_json::to_value(&f).ok().map(|v| ("/build", v));
            let tok_s = state.flash.put(entry).to_string();
            super::flash::see_other(super::flash::redirect_url(
                "/build",
                [("flash", tok_s.as_str())],
            ))
        }
        Err(e) => {
            let tok_s = state
                .flash
                .put(super::flash::FlashEntry::blocking_failed("Not saved", &e))
                .to_string();
            super::flash::see_other(super::flash::redirect_url(
                "/build",
                [("flash", tok_s.as_str())],
            ))
        }
    }
}

fn apply_class_level(
    d: &mut CharacterDraft,
    engine: &Engine,
    f: &BTreeMap<String, String>,
    q_level: u32,
) -> forms::FormResult<()> {
    if q_level == 0 || q_level > d.total_level() + 1 {
        return Err(forms::FormError::invalid_field(
            "Add consecutive levels only",
        ));
    }
    let lane2_class = f
        .get("lane2_class")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty());
    if d.advancement.iter().any(|fr| fr.lanes.len() != 1) && lane2_class.is_none() {
        return Err(forms::FormError::invalid_field(
            "This form edits single-lane builds; gestalt history requires a separate lane editor",
        ));
    }
    let class = form_required(f, "class")?;
    if q_level > d.total_level() {
        engine.require_class_advancement(d, class)?;
        if let Some(secondary) = lane2_class {
            engine.require_class_advancement(d, secondary)?;
        }
    }
    let def = engine
        .pack()
        .classes
        .get(class)
        .ok_or_else(|| forms::FormError::invalid_field("Unknown class"))?;
    let hp = form_required(f, "hp")?
        .parse::<i32>()
        .map_err(|_| forms::FormError::invalid_field("Invalid HP roll"))?;
    let die = def
        .hit_die
        .trim_start_matches('d')
        .parse::<i32>()
        .map_err(|_| forms::FormError::rule_data("Unknown hit die"))?;
    if hp < 1 || hp > die {
        return Err(forms::FormError::invalid_field(
            "HP roll is outside the hit die",
        ));
    }
    let mut frame = pcgen_core::AdvancementFrame::single(q_level, class, 1, hp, 0);
    if let Some(track) = f.get("track").filter(|s| !s.trim().is_empty()) {
        frame.lanes[0].advances.push(track.trim().into());
    }
    if let Some(c2) = lane2_class {
        let def2 = engine
            .pack()
            .classes
            .get(c2)
            .ok_or_else(|| forms::FormError::invalid_field("Unknown secondary class"))?;
        let hp2 = f
            .get("lane2_hp")
            .and_then(|s| s.trim().parse::<i32>().ok())
            .unwrap_or(1);
        let die2 = def2
            .hit_die
            .trim_start_matches('d')
            .parse::<i32>()
            .map_err(|_| forms::FormError::rule_data("Unknown secondary hit die"))?;
        if hp2 < 1 || hp2 > die2 {
            return Err(forms::FormError::invalid_field(
                "Secondary HP roll is outside the hit die",
            ));
        }
        let mut lane2 = pcgen_core::AdvancementLane::new("secondary", c2, 1, hp2, 0);
        if let Some(t2) = f.get("lane2_track").filter(|s| !s.trim().is_empty()) {
            lane2.advances.push(t2.trim().into());
        }
        frame.lanes.push(lane2);
    }
    if let Some(old) = d
        .advancement
        .iter_mut()
        .find(|fr| fr.character_level == q_level)
    {
        *old = frame;
    } else {
        d.advancement.push(frame);
    }
    let mut counts = BTreeMap::new();
    for frame in &mut d.advancement {
        for lane in &mut frame.lanes {
            let count = counts.entry(lane.class_id.clone()).or_insert(0);
            *count += 1;
            lane.class_level = *count;
        }
    }
    Ok(())
}

fn apply_build_op(
    d: &mut CharacterDraft,
    engine: &Engine,
    f: &BTreeMap<String, String>,
    q_level: u32,
) -> forms::FormResult<()> {
    match form_required(f, "op")? {
        "origin" => {
            let stats = parse_starting_stats(f)?;
            d.name = form_required(f, "name")?.into();
            let history = d
                .build_history
                .as_mut()
                .ok_or_else(|| forms::FormError::rejected("Start a history first"))?;
            history.initial_stats = stats;
            history.initial_alignment = form_required(f, "alignment")?.into();
        }
        "start" => {
            if d.build_history.is_some() {
                return Err(forms::FormError::conflict("History already exists"));
            }
            let stats = parse_starting_stats(f)?;
            d.build_history = Some(BuildHistory {
                initial_stats: stats,
                initial_alignment: form_required(f, "alignment")?.into(),
                recorded_through: 0,
                events: vec![],
            });
        }
        "class" => apply_class_level(d, engine, f, q_level)?,
        "completeness" => {
            let n = form_required(f, "through")?
                .parse::<u32>()
                .map_err(|_| forms::FormError::invalid_field("Invalid completeness level"))?;
            if n > d.total_level() {
                return Err(forms::FormError::invalid_field(
                    "Completeness exceeds recorded levels",
                ));
            }
            d.build_history
                .as_mut()
                .ok_or_else(|| forms::FormError::rejected("Start a history first"))?
                .recorded_through = n;
        }
        "earlier" | "later" => {
            let i = form_required(f, "index")?
                .parse::<usize>()
                .map_err(|_| forms::FormError::invalid_field("Invalid acquisition index"))?;
            let neighbor = if form_required(f, "op")? == "earlier" {
                i.checked_sub(1)
            } else {
                i.checked_add(1)
            }
            .ok_or_else(|| forms::FormError::invalid_field("No neighboring acquisition"))?;
            let h = d
                .build_history
                .as_mut()
                .ok_or_else(|| forms::FormError::rejected("Start a history first"))?;
            if [i, neighbor]
                .iter()
                .any(|j| h.events.get(*j).is_none_or(|e| e.level != q_level))
            {
                return Err(forms::FormError::invalid_field(
                    "Reorder acquisitions within the same level only",
                ));
            }
            h.events.swap(i, neighbor);
        }
        "remove" => {
            let i = form_required(f, "index")?
                .parse::<usize>()
                .map_err(|_| forms::FormError::invalid_field("Invalid event index"))?;
            let h = d
                .build_history
                .as_mut()
                .ok_or_else(|| forms::FormError::rejected("Start a history first"))?;
            if h.events.get(i).is_none_or(|e| e.level != q_level) {
                return Err(forms::FormError::not_found(
                    "Acquisition no longer exists at this level",
                ));
            }
            h.events.remove(i);
        }
        "lens_settings" => crate::lens_build_forms::apply_lens_settings(d, engine, f)?,
        "bind_decision" => crate::lens_build_forms::apply_bind_decision_typed(d, f)?,
        "add_fcb" => crate::lens_build_forms::apply_add_fcb(d, engine, f, q_level)?,
        "remove_fcb" => crate::lens_build_forms::apply_remove_fcb(d, f)?,
        ancestry_op @ ("set_race"
        | "add_inherited_template"
        | "remove_inherited_template"
        | "add_acquired_template"
        | "remove_acquired_template") => {
            let _ = crate::lens_build_forms::apply_ancestry_op(d, engine, ancestry_op, f)?;
        }
        op => {
            if q_level == 0 || q_level > d.total_level() {
                return Err(forms::FormError::rejected(
                    "Record the class level before acquisitions",
                ));
            }
            let name = form_required(f, "name")?.to_string();
            let action = match op {
                "skill" => Acquisition::Skill {
                    name,
                    ranks: form_required(f, "amount")?
                        .parse()
                        .map_err(|_| forms::FormError::invalid_field("Invalid rank increment"))?,
                },
                "feat" => Acquisition::Feat { name },
                "retrain" => Acquisition::RetrainFeat {
                    old: form_required(f, "old")?.into(),
                    new: name,
                },
                "spell" => Acquisition::Spell {
                    spell: DraftSpell {
                        name,
                        class_id: Some(form_required(f, "track")?.into()),
                        level: form_required(f, "amount")?
                            .parse()
                            .map_err(|_| forms::FormError::invalid_field("Invalid spell level"))?,
                        times_memorized: 0,
                        book: None,
                    },
                },
                "choice" => Acquisition::Choice {
                    key: name,
                    value: form_required(f, "value")?.into(),
                },
                "evidence" => Acquisition::Evidence { statement: name },
                "ability" => Acquisition::AbilityIncrease { ability: name },
                _ => {
                    return Err(forms::FormError::invalid_field(
                        "Unknown acquisition action",
                    ))
                }
            };
            let h = d
                .build_history
                .as_mut()
                .ok_or_else(|| forms::FormError::rejected("Start a history first"))?;
            let index = h.events.partition_point(|e| e.level <= q_level);
            h.events.insert(
                index,
                BuildEvent {
                    level: q_level,
                    action,
                },
            );
        }
    }
    Ok(())
}

fn validate_build_edits(
    engine: &Engine,
    previous: &CharacterDraft,
    draft: &CharacterDraft,
) -> forms::FormResult<()> {
    engine.require_beguiler_learning_choice_edit(previous, draft)?;
    engine.require_warmage_learning_choice_edit(previous, draft)?;
    engine.require_warlock_energy_choice_edit(previous, draft)?;
    engine.require_favored_soul_choice_edit(previous, draft)?;
    engine.require_warlock_imbue_history_edit(previous, draft)?;
    engine.require_scout_battle_baseline_edit(previous, draft)?;
    engine.require_lurk_augment_edit(previous, draft)?;
    engine.require_warmage_sudden_choice_edit(previous, draft)?;
    engine.require_wu_jen_secret_choice_edit(previous, draft)?;
    engine.require_divine_mind_patron_edit(previous, draft)?;
    engine.require_cleric_faith_edit(previous, draft)?;
    engine.require_ardent_acquisition_edit(previous, draft)?;
    engine.require_magic_skill_reconciliation_edit(previous, draft)?;
    engine.require_pain_mantle_edit(previous, draft)?;
    engine.require_fate_mantle_edit(previous, draft)?;
    engine.require_loyal_death_edit(previous, draft)?;
    engine.require_draconic_adaptation_history_edit(previous, draft)?;
    engine.require_trap_weapon_history_edit(previous, draft)?;
    engine.require_woodland_movement_edit(previous, draft)?;
    engine.require_core_ranger_style_edit(previous, draft)?;
    engine.require_skill_mastery_edit(previous, draft)?;
    engine.require_literacy_skill_edit(previous, draft)?;
    engine.require_wild_empathy_history_edit(previous, draft)?;
    engine.require_turning_focus_history_edit(previous, draft)?;
    engine.require_core_spontaneous_history_edit(previous, draft)?;
    engine.require_wizard_book_history_edit(previous, draft)?;
    engine.require_ability_recovery_edit(previous, draft)?;
    engine.require_magical_type_precedence_edit(previous, draft)?;
    engine.require_bard_suggestion_history_edit(previous, draft)?;
    Ok(())
}

async fn save_archetype_stack(
    state: AppState,
    f: BTreeMap<String, String>,
    q: QueryForm,
) -> axum::response::Response {
    let preloaded = character_context::preload_engine(&state, &q.id).await.ok();
    let joined = {
        let lock = state.mutation_lock.clone();
        let _lock = lock.lock().await;
        let state_for_save = state.clone();
        let q_id = q.id.clone();
        tokio::task::spawn_blocking(move || -> forms::FormResult<(String, String, bool)> {
            let (mut env, engine) =
                character_context::load_with_preloaded(&state_for_save, &q_id, preloaded.as_ref())?;
            let mode = f.get("arch_mode").map(|s| s.trim()).unwrap_or("preview");
            if mode == "apply" {
                let revision = form_required(&f, "revision")?
                    .parse::<u64>()
                    .map_err(|_| forms::FormError::invalid_field("Invalid revision"))?;
                if revision != env.character.class_play.revision {
                    return Err(forms::FormError::conflict(
                        "Character changed; reload before saving",
                    ));
                }
            }
            let (msg, card_html, mutated) =
                crate::lens_build_forms::run_archetype_stack_op(&mut env.character, &engine, &f)?;
            if mutated {
                pcgen_builder::validate_draft_archetypes(engine.pack(), &env.character)?;
                env.character.refresh_build_projection()?;
                env.character.class_play.revision = env
                    .character
                    .class_play
                    .revision
                    .checked_add(1)
                    .ok_or_else(|| {
                        forms::FormError::Engine(pcgen_engine::EngineError::overflow(
                            "Revision overflow",
                        ))
                    })?;
                let env =
                    env.with_computed_extensions(&state_for_save.mounted_extension_manifests());
                crate::save_with_history(&state_for_save.repository, &env)?;
            }
            Ok((msg, card_html, mutated))
        })
        .await
    };
    let entry = match joined {
        Ok(Ok((message, raw_html, _))) => {
            let mut fl = super::flash::FlashEntry::ok(message);
            fl.raw_html = raw_html;
            fl
        }
        Ok(Err(err)) => super::flash::FlashEntry::from_form_error("Not saved", &err),
        Err(err) => super::flash::FlashEntry::blocking_failed("Not saved", &err),
    };
    let tok_s = state.flash.put(entry).to_string();
    let level_s = q.level.to_string();
    super::flash::see_other(super::flash::redirect_url(
        "/build",
        [
            ("id", q.id.as_str()),
            ("level", level_s.as_str()),
            ("flash", tok_s.as_str()),
        ],
    ))
}

async fn save_racial_art_stack(
    state: AppState,
    f: BTreeMap<String, String>,
    q: QueryForm,
) -> axum::response::Response {
    let preloaded = character_context::preload_engine(&state, &q.id).await.ok();
    let joined = {
        let lock = state.mutation_lock.clone();
        let _lock = lock.lock().await;
        let state_for_save = state.clone();
        let q_id = q.id.clone();
        tokio::task::spawn_blocking(move || -> forms::FormResult<(String, String, bool)> {
            let (mut env, engine) =
                character_context::load_with_preloaded(&state_for_save, &q_id, preloaded.as_ref())?;
            let mode = f.get("art_mode").map(|s| s.trim()).unwrap_or("preview");
            if mode == "apply" {
                let revision = form_required(&f, "revision")?
                    .parse::<u64>()
                    .map_err(|_| forms::FormError::invalid_field("Invalid revision"))?;
                if revision != env.character.class_play.revision {
                    return Err(forms::FormError::conflict(
                        "Character changed; reload before saving",
                    ));
                }
            }
            let (msg, card_html, mutated) =
                crate::lens_build_forms::run_racial_art_stack_op(&mut env.character, &engine, &f)?;
            if mutated {
                env.character.refresh_build_projection()?;
                env.character.class_play.revision = env
                    .character
                    .class_play
                    .revision
                    .checked_add(1)
                    .ok_or_else(|| {
                        forms::FormError::Engine(pcgen_engine::EngineError::overflow(
                            "Revision overflow",
                        ))
                    })?;
                let env =
                    env.with_computed_extensions(&state_for_save.mounted_extension_manifests());
                crate::save_with_history(&state_for_save.repository, &env)?;
            }
            Ok((msg, card_html, mutated))
        })
        .await
    };
    let entry = match joined {
        Ok(Ok((message, raw_html, _))) => {
            let mut fl = super::flash::FlashEntry::ok(message);
            fl.raw_html = raw_html;
            fl
        }
        Ok(Err(err)) => super::flash::FlashEntry::from_form_error("Not saved", &err),
        Err(err) => super::flash::FlashEntry::blocking_failed("Not saved", &err),
    };
    let tok_s = state.flash.put(entry).to_string();
    let level_s = q.level.to_string();
    super::flash::see_other(super::flash::redirect_url(
        "/build",
        [
            ("id", q.id.as_str()),
            ("level", level_s.as_str()),
            ("flash", tok_s.as_str()),
        ],
    ))
}

async fn save_import_foundry(
    state: AppState,
    f: BTreeMap<String, String>,
) -> axum::response::Response {
    let joined = {
        let lock = state.mutation_lock.clone();
        let _guard = lock.lock().await;
        let state_for_save = state.clone();
        tokio::task::spawn_blocking(move || -> forms::FormResult<(String, u32, String, String)> {
            let raw_json = form_required(&f, "foundry_json")?;
            let mut report = pcgen_import::import_foundry_actor_json(raw_json.as_bytes())
                .map_err(|err| forms::FormError::invalid_field(err.to_string()))?;

            if let Some(override_id) = f.get("id").map(|s| s.trim()).filter(|s| !s.is_empty()) {
                if !override_id
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
                {
                    return Err(forms::FormError::invalid_field(
                        "Use letters, digits, hyphens or underscores for the character ID",
                    ));
                }
                report.draft.id = override_id.to_string();
            }

            let requested_pcc = f
                .get("pcc")
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| {
                    super::api::characters::default_foundry_profile_rel(
                        report.detected_system,
                        report.draft.active_lens_id.as_ref().map(|l| l.as_str()),
                    )
                });
            let pcc_path = super::resolve_rule_path(&state_for_save.config, requested_pcc);
            let engine = cached_engine(&state_for_save, &pcc_path)?;
            let pcc_relative = super::relativize_rule_path(&state_for_save.config, &pcc_path);

            let imported_id = report.draft.id.clone();
            let imported_name = report.draft.name.clone();
            let total_level = report.draft.total_level().max(1);
            let detected_label = report.detected_system.label();
            let envelope = NativeSaveEnvelope::new(
                report.draft,
                engine.pack().header.rules_fingerprint.clone(),
                engine.pack().header.data_ref.clone(),
            )
            .with_pcc(Some(pcc_relative))
            .with_computed_extensions(&state_for_save.mounted_extension_manifests());

            state_for_save
                .repository
                .save(&envelope)
                .map_err(forms::FormError::from)?;

            let mut warnings_html = String::new();
            if !report.warnings.is_empty() {
                warnings_html.push_str("<div class=\"notice\" role=\"status\"><strong>Import warnings</strong><ul>");
                for warning in &report.warnings {
                    let _ = write!(warnings_html, "<li>{}</li>", escape(warning));
                }
                warnings_html.push_str("</ul></div>");
            }
            let message = format!(
                "Imported {imported_name} from {detected_label} (schema {}).",
                envelope.schema
            );
            Ok((imported_id, total_level, message, warnings_html))
        })
        .await
    };

    match joined {
        Ok(Ok((imported_id, total_level, message, raw_html))) => {
            let mut entry = super::flash::FlashEntry::ok(message);
            entry.raw_html = raw_html;
            let tok = state.flash.put(entry).to_string();
            let level_s = total_level.to_string();
            super::flash::see_other(super::flash::redirect_url(
                "/build",
                [
                    ("id", imported_id.as_str()),
                    ("level", level_s.as_str()),
                    ("flash", tok.as_str()),
                ],
            ))
        }
        Ok(Err(err)) => {
            let entry = super::flash::FlashEntry::from_form_error("FoundryVTT import failed", &err);
            let tok = state.flash.put(entry).to_string();
            super::flash::see_other(super::flash::redirect_url(
                "/build",
                [("flash", tok.as_str())],
            ))
        }
        Err(err) => {
            let entry = super::flash::FlashEntry::blocking_failed("FoundryVTT import failed", &err);
            let tok = state.flash.put(entry).to_string();
            super::flash::see_other(super::flash::redirect_url(
                "/build",
                [("flash", tok.as_str())],
            ))
        }
    }
}

pub(super) async fn save(
    State(state): State<AppState>,
    Form(f): Form<BTreeMap<String, String>>,
) -> axum::response::Response {
    let q = QueryForm {
        id: f.get("id").cloned().unwrap_or_default(),
        level: f.get("level").and_then(|x| x.parse().ok()).unwrap_or(1),
        profile: f.get("pcc").cloned().unwrap_or_default(),
        species_family: String::new(),
        include_monsters: None,
        flash: None,
    };
    if f.get("op").is_some_and(|op| op == "create") {
        return save_create(state, f, q).await;
    }
    if f.get("op").is_some_and(|op| op == "import_foundry") {
        return save_import_foundry(state, f).await;
    }
    if f.get("op").is_some_and(|op| op == "archetype_stack") {
        return save_archetype_stack(state, f, q).await;
    }
    if f.get("op").is_some_and(|op| op == "racial_art_stack") {
        return save_racial_art_stack(state, f, q).await;
    }
    if let Some(ext_op) = f
        .get("op")
        .map(String::as_str)
        .filter(|op| matches!(*op, "mount_extension" | "unmount_extension"))
    {
        let op_owned = ext_op.to_string();
        let state_for_ext = state.clone();
        let joined = tokio::task::spawn_blocking(move || {
            crate::lens_build_forms::apply_extension_mount_op(&state_for_ext, &op_owned, &f)
        })
        .await;
        let entry = match joined {
            Ok(Ok(msg)) => super::flash::FlashEntry::ok(msg),
            Ok(Err(err)) => {
                super::flash::FlashEntry::from_form_error("Extension update failed", &err)
            }
            Err(err) => super::flash::FlashEntry::blocking_failed("Extension update failed", &err),
        };
        let tok_s = state.flash.put(entry).to_string();
        let level_s = q.level.to_string();
        return super::flash::see_other(super::flash::redirect_url(
            "/build",
            [
                ("id", q.id.as_str()),
                ("level", level_s.as_str()),
                ("flash", tok_s.as_str()),
            ],
        ));
    }

    let preloaded = character_context::preload_engine(&state, &q.id).await.ok();
    let joined = {
        let lock = state.mutation_lock.clone();
        let _lock = lock.lock().await;
        let state_for_save = state.clone();
        let q_id = q.id.clone();
        let q_level = q.level;
        tokio::task::spawn_blocking(move || -> forms::FormResult<()> {
            let (mut env, engine) =
                character_context::load_with_preloaded(&state_for_save, &q_id, preloaded.as_ref())?;
            let previous_character = env.character.clone();
            let d = &mut env.character;
            let revision = form_required(&f, "revision")?
                .parse::<u64>()
                .map_err(|_| forms::FormError::invalid_field("Invalid revision"))?;
            if revision != d.class_play.revision {
                return Err(forms::FormError::conflict(
                    "Character changed; reload before saving",
                ));
            }
            apply_build_op(d, &engine, &f, q_level)?;
            d.refresh_build_projection()?;
            validate_build_edits(&engine, &previous_character, d)?;
            d.class_play.revision = d.class_play.revision.checked_add(1).ok_or_else(|| {
                forms::FormError::Engine(pcgen_engine::EngineError::overflow("Revision overflow"))
            })?;
            let env = env.with_computed_extensions(&state_for_save.mounted_extension_manifests());
            crate::save_with_history(&state_for_save.repository, &env)?;
            Ok(())
        })
        .await
    };
    let entry = match joined {
        Ok(Ok(())) => {
            super::flash::FlashEntry::ok("Saved acquisition inputs. Review the audit below.")
        }
        Ok(Err(e)) => super::flash::FlashEntry::from_form_error("Not saved", &e),
        Err(e) => super::flash::FlashEntry::blocking_failed("Not saved", &e),
    };
    let tok_s = state.flash.put(entry).to_string();
    let level_s = q.level.to_string();
    super::flash::see_other(super::flash::redirect_url(
        "/build",
        [
            ("id", q.id.as_str()),
            (
                "level",
                if q.id.is_empty() {
                    ""
                } else {
                    level_s.as_str()
                },
            ),
            ("flash", tok_s.as_str()),
        ],
    ))
}
