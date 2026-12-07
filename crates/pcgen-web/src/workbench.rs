//! Server-rendered workbench: no scripts, background requests or duplicate rule engine.

use super::form_spec::{
    datalist, DetailsSpec, FieldBuilder, FormSpec, InputSpec, SectionSpec, SelectOption,
    StatusList, TableSpec,
};
use super::ui::{escape, url};
use super::*;
use axum::Form;
use pcgen_core::magic::*;
use pcgen_engine::snapshot::SnapshotDomain;
use std::fmt::Write;

const SUDDEN_OPTIONS: &[(&str, &str)] = &[
    ("", "None"),
    ("empower", "Empower"),
    ("enlarge", "Enlarge"),
    ("widen", "Widen"),
    ("maximize", "Maximize"),
    ("extend", "Extend"),
    ("silent", "Silent"),
    ("still", "Still"),
    ("quicken", "Quicken"),
];

const INSTANT_OPTIONS: &[(&str, &str)] = &[
    ("", "None"),
    ("empower", "Empower"),
    ("enlarge", "Enlarge"),
    ("widen", "Widen"),
    ("maximize", "Maximize"),
    ("persistent", "Persistent"),
    ("extend", "Extend"),
    ("quicken", "Quicken"),
];

const CAST_METAMAGIC_CHECKS: &[(&str, &str)] = &[
    ("Versatile Spellcaster", "versatile"),
    ("Earth Spell", "earth"),
    ("Standing on stone or unworked earth", "ground"),
    (
        "Accept Earth Spell's virtual-slot interpretation",
        "virtual_slot",
    ),
    ("Sanctum Spell", "sanctum"),
    ("Inside the sanctum", "inside"),
    ("Persistent Spell", "persistent"),
    ("Extend Spell (after Persistent)", "extend"),
    ("Enlarge Spell", "enlarge"),
    ("Empower Spell", "empower"),
    ("Maximize Spell", "maximize"),
    ("Widen Spell", "widen"),
    ("Quicken Spell", "quicken"),
    ("Still Spell", "still"),
    ("Silent Spell", "silent"),
    ("Divine Metamagic (Persistent Spell)", "dmm"),
    ("Eldritch Tapestry", "tapestry"),
    ("Quiescent Weaving", "quiescent"),
    (
        "Spellguard defensive personal arcane spell",
        "spellguard_touch",
    ),
];

const INCANTATRIX_EXISTING_CHECKS: &[(&str, &str)] = &[
    ("Silent Spell", "silent"),
    ("Still Spell", "still"),
    ("Quicken Spell", "quicken"),
    ("Empower Spell", "empower"),
    ("Maximize Spell", "maximize"),
    ("Persistent Spell", "persistent"),
    ("Extend Spell", "extend"),
    ("Enlarge Spell", "enlarge"),
    ("Sanctum Spell", "sanctum"),
];

const INCANTATRIX_SITUATION_CHECKS: &[(&str, &str)] = &[
    ("Adjacent to the caster or effect", "adjacent"),
    ("Within the effect", "within"),
    ("Willing allied caster", "willing"),
    ("Action readied for the ally's casting", "readied"),
    ("An ongoing effect is already in place", "ongoing"),
    ("Threatened", "threatened"),
    ("Distracted", "distracted"),
    ("Inside the sanctum", "inside"),
];

#[derive(Default, Deserialize)]
pub(super) struct PageQuery {
    #[serde(default)]
    id: String,
    #[serde(default)]
    pcc: String,
    #[serde(default)]
    flash: Option<u64>,
}

fn number(value: &str, name: &str) -> forms::FormResult<u32> {
    value.parse().map_err(|_| {
        forms::FormError::invalid_field(format!("{name} must be a nonnegative integer"))
    })
}

fn rule(value: &str) -> forms::FormResult<SpellRule> {
    serde_json::from_value(serde_json::Value::String(value.into()))
        .map_err(|_| forms::FormError::invalid_field(format!("Unknown metamagic feat: {value}")))
}

fn nonneg_num(label: &str, name: &str, value: &str) -> InputSpec {
    InputSpec::new(label, name, value, "number").min("0")
}

fn pairs_to_options(pairs: &[(&str, &str)]) -> Vec<SelectOption> {
    pairs
        .iter()
        .map(|&(v, l)| SelectOption::new(v, l))
        .collect()
}

fn render_character_snapshot_summary(
    out: &mut String,
    query: &PageQuery,
    envelope: &NativeSaveEnvelope,
    engine: &Engine,
    s: &pcgen_engine::CharacterSnapshot,
) {
    for class in envelope.character.class_levels() {
        if let Some(choice) = engine
            .pack()
            .entities
            .iter()
            .find(|e| e.name.eq_ignore_ascii_case(&class.class_id))
            .and_then(|e| e.metadata.class_magic.as_ref())
            .and_then(|m| m.school_choice.as_ref())
            .filter(|c| class.level >= c.at_level)
        {
            if envelope.character.build_history.is_some() {
                let _ = write!(
                    out,
                    "<p><a href=\"/build?id={}\">Record {} on the Build page</a></p>",
                    url(&query.id),
                    escape(&choice.choice_key)
                );
                continue;
            }
            let mut opts = vec![SelectOption::new("", "Choose a school")];
            for school in &choice.allowed {
                opts.push(
                    SelectOption::same(school).selected(
                        envelope.character.choices.get(&choice.choice_key) == Some(school),
                    ),
                );
            }
            FormSpec::plain_post("/workbench/school", "Save school")
                .hidden(
                    "revision",
                    envelope.character.class_play.revision.to_string(),
                )
                .hidden("id", &query.id)
                .hidden("choice_key", &choice.choice_key)
                .select(
                    "Focused Studies: additional prohibited school",
                    "school",
                    opts,
                )
                .footer("Saves this choice and records a revision in character history.")
                .render_plain(out);
        }
    }

    let _ = write!(out, "<h3>{}</h3>", escape(&envelope.character.name));
    if s.is_domain_available(SnapshotDomain::Combat) {
        StatusList::new()
            .labeled("Level", s.total_level.to_string())
            .labeled("HP", s.hit_points.to_string())
            .labeled("BAB", s.base_attack_bonus.to_string())
            .render_strip(out);
        if s.is_domain_available(SnapshotDomain::Spellcasting) {
            let _ = write!(
                out,
                "<p>Casting progression: {}</p>",
                s.caster_levels
                    .iter()
                    .map(|(c, l)| format!("{} {l}", escape(c)))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            if let Some(t) = &s.turning {
                let _ = write!(
                    out,
                    "<p>Turn undead: level {}, {} attempts per day.</p>",
                    t.level, t.times_per_day
                );
            }
            let _ = write!(
                out,
                "<p>Prohibited schools: {}</p>",
                escape(
                    &s.prohibited_spells
                        .iter()
                        .filter_map(|p| match &p.target {
                            pcgen_core::ProhibitionTarget::School(s) => Some(s.as_str()),
                            _ => None,
                        })
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            );
        } else {
            ui::domain_warning_banner(
                out,
                SnapshotDomain::Spellcasting,
                &s.domain_validity(SnapshotDomain::Spellcasting),
            );
        }
        if !s.is_available() {
            ui::partial_domain_summary(out, s);
        }
    } else if s.any_domain_available() {
        ui::partial_domain_summary(out, s);
    } else {
        ui::notice_form_error(out, &forms::FormError::rule_data(s.diagnostics.join("; ")));
    }
    if !s.rule_gaps.is_empty() {
        DetailsSpec::new("Other rules not yet implemented").render(out, |out| {
            let mut list = StatusList::new();
            for text in s.rule_gaps.values() {
                list = list.item(text);
            }
            list.render_list(out);
        });
    }
}

struct WorkbenchContext {
    engine: Option<Arc<Engine>>,
    pcc: String,
    default_track: String,
    snapshot: Option<pcgen_engine::CharacterSnapshot>,
}

fn render_character_section(
    out: &mut String,
    state: &AppState,
    query: &PageQuery,
) -> forms::FormResult<WorkbenchContext> {
    let list = state.repository.list()?;
    let mut char_options = vec![SelectOption::new("", "Choose a character")];
    for c in list {
        char_options.push(
            SelectOption::new(&c.id, format!("{} (level {})", c.name, c.total_level))
                .selected(c.id == query.id),
        );
    }
    let selected = if query.id.is_empty() {
        None
    } else {
        Some(super::character_context::load(state, &query.id))
    };
    let default_track = match &selected {
        Some(Ok((env, engine))) => {
            super::character_context::first_casting_track(engine, &env.character)
        }
        _ => String::new(),
    };
    let mut snapshot = None;
    let mut resolved_engine = None;
    let mut pcc = String::new();

    SectionSpec::new("character", "Character").render(out, |out| {
        FormSpec::plain_get("/workbench", "Open character")
            .select("Saved character", "id", char_options)
            .render_plain(out);
        out.push_str("<p class=\"muted\">Preview an action here. To spend resources and apply its results, open Encounter.</p>");
        match &selected {
            Some(Ok((envelope, engine))) => {
                let s = engine.evaluate(&envelope.character);
                render_character_snapshot_summary(out, query, envelope, engine, &s);
                snapshot = Some(s);
                resolved_engine = Some(engine.clone());
                pcc = envelope.pcc.clone().unwrap_or_default();
            }
            Some(Err(error)) => ui::notice_form_error(out, error),
            None => {
                let chosen = if query.pcc.is_empty() {
                    state
                        .config
                        .cohort_root
                        .join(super::DEFAULT_RULE_PROFILE_REL)
                        .canonicalize()
                        .map(|p| p.display().to_string())
                        .unwrap_or_default()
                } else {
                    query.pcc.clone()
                };
                match cached_engine(state, &super::resolve_rule_path(&state.config, &chosen)) {
                    Ok(e) => {
                        resolved_engine = Some(e);
                        pcc = chosen;
                    }
                    Err(e) => {
                        ui::notice_form_error(out, &e);
                        pcc = chosen;
                    }
                }
            }
        }
    });
    Ok(WorkbenchContext {
        engine: resolved_engine,
        pcc,
        default_track,
        snapshot,
    })
}

fn render_cast_form_section(
    out: &mut String,
    id: &str,
    snapshot: Option<&pcgen_engine::CharacterSnapshot>,
) {
    let tracks: Vec<SelectOption> = snapshot
        .map(|s| s.caster_levels.keys().map(SelectOption::same).collect())
        .unwrap_or_default();
    let known_spells: Vec<&str> = snapshot
        .map(|s| {
            s.spell_access
                .values()
                .flatten()
                .filter(|sp| sp.known && !sp.prohibited)
                .map(|sp| sp.spell.as_str())
                .collect()
        })
        .unwrap_or_default();

    SectionSpec::new("casting", "Cast or prove entry")
        .intro("For entry, use the character before acquiring the target class.")
        .render(out, |out| {
            FormSpec::plain_post("/workbench/cast", "Resolve cast or entry")
                .hidden("id", id)
                .select("Casting track", "class_id", tracks)
                .input(
                    InputSpec::new("Spell", "spell", "Magic Missile", "text")
                        .list("known-spells")
                        .required(true),
                )
                .div("grid", |g| {
                    g.input(nonneg_num(
                        "Heighten to (blank for none)",
                        "heighten_to",
                        "",
                    ))
                    .text("Entry class (blank for cast preview)", "entry_class", "")
                    .select(
                        "Sudden feat (also select the feat below)",
                        "sudden",
                        pairs_to_options(SUDDEN_OPTIONS),
                    )
                    .input(nonneg_num("Sudden uses spent today", "sudden_spent", "0"))
                    .select(
                        "Instant Metamagic (also select the feat below)",
                        "instant",
                        pairs_to_options(INSTANT_OPTIONS),
                    )
                    .input(nonneg_num(
                        "Instant uses spent today",
                        "instant_spent",
                        "0",
                    ))
                })
                .fieldset("Metamagic and conditions", |fs| {
                    fs.for_each(
                        CAST_METAMAGIC_CHECKS.iter().copied(),
                        |fs, (label, name)| fs.check_value(label, name, "yes", false),
                    )
                })
                .div("grid", |g| {
                    g.input(nonneg_num(
                        "Turning attempts already spent",
                        "turning_spent",
                        "0",
                    ))
                    .input(nonneg_num("Quiescent spells stored", "stored", "0"))
                    .input(nonneg_num(
                        "Payment slot level already spent",
                        "spent_level",
                        "1",
                    ))
                    .input(nonneg_num(
                        "Slots already spent at that level",
                        "slots_spent",
                        "0",
                    ))
                    .text(
                        "Recipient IDs, comma separated (excluding caster)",
                        "allies",
                        "",
                    )
                    .check_value(
                        "Include caster in tapestry targets",
                        "include_self",
                        "yes",
                        false,
                    )
                    .text("Shared spell choice", "spell_choice", "")
                    .check_value("Calculate armor failure", "armor_check", "yes", false)
                    .select(
                        "Armor",
                        "armor",
                        pairs_to_options(&[
                            ("none", "None"),
                            ("light", "Light"),
                            ("medium", "Medium"),
                            ("heavy", "Heavy"),
                        ]),
                    )
                    .select(
                        "Shield",
                        "shield",
                        pairs_to_options(&[
                            ("none", "None"),
                            ("light", "Light"),
                            ("heavy", "Heavy"),
                            ("tower", "Tower"),
                        ]),
                    )
                    .input(nonneg_num(
                        "Armor spell failure percent",
                        "armor_failure",
                        "0",
                    ))
                    .input(nonneg_num(
                        "Shield spell failure percent",
                        "shield_failure",
                        "0",
                    ))
                })
                .render_plain(out);
            datalist(out, "known-spells", known_spells);
        });
}

fn render_metamagic_section(out: &mut String, id: &str) {
    SectionSpec::new("metamagic", "Incantatrix metamagic")
        .intro("Modify an ally's spell or an existing spell effect. The original spell need not be on your own list. Cooperative and Effect uses are separate daily pools.")
        .render(out, |out| {
            FormSpec::plain_post("/workbench/metamagic", "Resolve metamagic attempt")
                .hidden("id", id)
                .select(
                    "Feature",
                    "mode",
                    pairs_to_options(&[
                        ("effect", "Metamagic Effect"),
                        ("cooperative", "Cooperative Metamagic"),
                    ]),
                )
                .text("Target spell", "spell", "Divine Power")
                .text("Original caster's spell list", "spell_list", "Cleric")
                .select(
                    "Feat to apply",
                    "apply",
                    pairs_to_options(&[
                        ("persistent", "Persistent Spell"),
                        ("extend", "Extend Spell"),
                        ("enlarge", "Enlarge Spell"),
                        ("empower", "Empower Spell"),
                        ("maximize", "Maximize Spell"),
                        ("sanctum", "Sanctum Spell"),
                    ]),
                )
                .fieldset("Metamagic already on the spell", |fs| {
                    fs.for_each(
                        INCANTATRIX_EXISTING_CHECKS.iter().copied(),
                        |fs, (label, name)| fs.check_value(label, name, "yes", false),
                    )
                })
                .fieldset("Situation", |fs| {
                    fs.for_each(
                        INCANTATRIX_SITUATION_CHECKS.iter().copied(),
                        |fs, (label, name)| fs.check_value(label, name, "yes", false),
                    )
                })
                .div("grid", |g| {
                    g.input(nonneg_num("D20 roll (blank to take 10)", "roll", ""))
                        .input(nonneg_num("Uses of this feature already spent", "spent", "0"))
                })
                .render_plain(out);
        });
}

fn render_spell_catalog_section(
    out: &mut String,
    engine: &Engine,
    snapshot: Option<&pcgen_engine::CharacterSnapshot>,
) {
    SectionSpec::new("catalog", "Spell catalog")
        .intro("Use your browser's Find command. The full catalog below is already in this page.")
        .render(out, |out| {
            if let Some(s) = snapshot {
                if s.is_domain_available(SnapshotDomain::Spellcasting) {
                    for (track, spells) in &s.spell_access {
                        DetailsSpec::new(format!("{track}: {} spells", spells.len())).render(
                            out,
                            |out| {
                                let mut table =
                                    TableSpec::new(["Spell", "Level", "Power", "Status"]);
                                for spell in spells {
                                    let status = if spell.prohibited {
                                        "Prohibited"
                                    } else if spell.known {
                                        "Known"
                                    } else {
                                        "Not yet known"
                                    };
                                    table = table.row([
                                        spell.spell.as_str(),
                                        &spell.level.to_string(),
                                        &format!("{:?}", spell.power),
                                        status,
                                    ]);
                                }
                                table.render(out);
                            },
                        );
                    }
                } else {
                    ui::domain_warning_banner(
                        out,
                        SnapshotDomain::Spellcasting,
                        &s.domain_validity(SnapshotDomain::Spellcasting),
                    );
                }
            } else {
                DetailsSpec::new(format!(
                    "All loaded spells ({})",
                    engine.pack().spells.len()
                ))
                .render(out, |out| {
                    let mut table = TableSpec::new(["Spell", "School", "Class levels"]);
                    for spell in engine.pack().spells.values() {
                        let levels = spell
                            .class_levels
                            .iter()
                            .map(|(c, l)| format!("{c} {l}"))
                            .collect::<Vec<_>>()
                            .join(", ");
                        table = table.row([
                            spell.name.as_str(),
                            spell.school.as_str(),
                            levels.as_str(),
                        ]);
                    }
                    table.render(out);
                });
            }
        });
}

fn render_rules_section(out: &mut String, state: &AppState, engine: &Engine, pcc: &str) {
    SectionSpec::new("rules", "Rules and sources").render(out, |out| {
        let _ = write!(
            out,
            "<p><a href=\"/editor?pcc={}\">Open character editor with this rule database</a></p>",
            url(pcc)
        );
        let path = super::ensure_confined_path(
            &state.config,
            super::resolve_rule_path(&state.config, pcc),
        )
        .ok();
        if let Some(path) = path.filter(|p| p.extension().is_some_and(|e| e == "json")) {
            match pcgen_import::native::read_database(&path) {
                Ok(db) => {
                    DetailsSpec::new("Source references").render(out, |out| {
                        out.push_str("<ul>");
                        for source in db.sources.values() {
                            let title = if source.reference.starts_with("https://") {
                                format!(
                                    "<a href=\"{}\">{}</a>",
                                    escape(&source.reference),
                                    escape(&source.title)
                                )
                            } else {
                                escape(&source.title)
                            };
                            let _ = write!(out, "<li>{title}: {}</li>", escape(&source.locator));
                        }
                        out.push_str("</ul>");
                    });
                    DetailsSpec::new("Native class features").render(out, |out| {
                        for e in &engine.pack().entities {
                            if let Some(m) = &e.metadata.class_magic {
                                let _ = write!(out, "<h3>{}</h3>", escape(&e.name));
                                if let Some(choice) = &m.school_choice {
                                    let _ = write!(
                                        out,
                                        "<p>At level {}, prohibit one additional school: {}.</p>",
                                        choice.at_level,
                                        escape(&choice.allowed.join(", "))
                                    );
                                }
                                for f in &m.metamagic_features {
                                    let _ = write!(
                                        out,
                                        "<p>{:?}, level {}: Spellcraft DC {} + {} * modified spell level. Daily uses: {} + {} modifier. {}.</p>",
                                        f.mode,
                                        f.at_level,
                                        f.dc_base,
                                        f.dc_per_spell_level,
                                        f.uses_base,
                                        escape(&f.uses_ability),
                                        escape(&f.action)
                                    );
                                }
                            }
                        }
                    });
                }
                Err(e) => ui::notice_form_error(out, &forms::FormError::rule_data(e)),
            }
        } else {
            out.push_str("<p>This character uses an imported PCC rule pack.</p>");
        }
    });
}

fn render(state: &AppState, query: &PageQuery, flash: Option<&super::flash::FlashEntry>) -> String {
    let mut out = super::ui::start(
        super::ui::Page::Secondary,
        &query.id,
        "Advanced operation tools",
        "Explore a character and preview an action before spending resources.",
        &[
            ("character", "Overview"),
            ("casting", "Spellcasting"),
            ("class-actions", "Class abilities"),
            ("quiescent", "Weaving"),
            ("metamagic", "Metamagic"),
            ("catalog", "Spell catalog"),
            ("rules", "Sources"),
        ],
    );
    if let Some(fl) = flash {
        ui::notice_flash(&mut out, fl);
        if !fl.raw_html.is_empty() {
            out.push_str(&fl.raw_html);
        }
    }
    let ctx = match render_character_section(&mut out, state, query) {
        Ok(loaded) => loaded,
        Err(e) => {
            ui::notice_form_error(&mut out, &e);
            super::ui::finish(&mut out, "Preview mode · Resources are unchanged");
            return out;
        }
    };
    if let Some(engine) = &ctx.engine {
        if !query.id.is_empty() {
            render_cast_form_section(&mut out, &query.id, ctx.snapshot.as_ref());
            action_forms(&mut out, &query.id, &ctx.default_track);
            render_metamagic_section(&mut out, &query.id);
        }
        render_spell_catalog_section(&mut out, engine, ctx.snapshot.as_ref());
        render_rules_section(&mut out, state, engine, &ctx.pcc);
    }
    super::ui::finish(&mut out, "Preview mode · Resources are unchanged");
    out
}

pub(super) async fn page(
    State(state): State<AppState>,
    Query(query): Query<PageQuery>,
) -> axum::response::Response {
    let flash = state.flash.take(query.flash);
    let id = query.id.clone();
    super::ui::render_blocking(
        super::ui::Page::Secondary,
        id,
        "Advanced operation tools",
        move || {
            let rendered = render(&state, &query, flash.as_ref());
            if let Some((action, values)) = flash.and_then(|fl| fl.restore_form) {
                restore_form(rendered, action, &values)
            } else {
                rendered
            }
        },
    )
    .await
}

#[derive(Default, Deserialize, Serialize)]
pub(super) struct CastForm {
    spellguard_touch: Option<String>,
    id: String,
    class_id: String,
    spell: String,
    heighten_to: String,
    entry_class: String,
    turning_spent: String,
    stored: String,
    spent_level: String,
    slots_spent: String,
    versatile: Option<String>,
    earth: Option<String>,
    ground: Option<String>,
    virtual_slot: Option<String>,
    sanctum: Option<String>,
    inside: Option<String>,
    persistent: Option<String>,
    extend: Option<String>,
    enlarge: Option<String>,
    dmm: Option<String>,
    empower: Option<String>,
    maximize: Option<String>,
    widen: Option<String>,
    quicken: Option<String>,
    #[serde(default)]
    sudden: String,
    #[serde(default)]
    sudden_spent: String,
    #[serde(default)]
    instant: String,
    #[serde(default)]
    instant_spent: String,
    still: Option<String>,
    silent: Option<String>,
    tapestry: Option<String>,
    quiescent: Option<String>,
    #[serde(default)]
    allies: String,
    include_self: Option<String>,
    #[serde(default)]
    spell_choice: String,
    armor_check: Option<String>,
    #[serde(default)]
    armor: String,
    #[serde(default)]
    shield: String,
    #[serde(default)]
    armor_failure: String,
    #[serde(default)]
    shield_failure: String,
}

fn build_cast_request(f: &CastForm) -> forms::FormResult<CastRequest> {
    Ok(CastRequest {
        spellguard_touch: f.spellguard_touch.is_some(),
        armor: if f.armor_check.is_some() {
            Some(ArmorContext {
                armor: serde_json::from_value(serde_json::Value::String(f.armor.clone()))
                    .map_err(|_| forms::FormError::invalid_field("Unknown armor weight"))?,
                shield: serde_json::from_value(serde_json::Value::String(f.shield.clone()))
                    .map_err(|_| forms::FormError::invalid_field("Unknown shield weight"))?,
                armor_failure: number(&f.armor_failure, "Armor failure")?,
                shield_failure: number(&f.shield_failure, "Shield failure")?,
            })
        } else {
            None
        },
        tapestry_targets: if f.tapestry.is_some() {
            Some(targets(
                &f.allies,
                f.include_self.is_some(),
                &f.spell_choice,
            ))
        } else {
            None
        },
        class_id: f.class_id.clone(),
        spell: f.spell.clone(),
        heighten_to: if f.heighten_to.is_empty() {
            None
        } else {
            Some(number(&f.heighten_to, "Heighten level")?)
        },
        sudden: if f.sudden.is_empty() {
            vec![]
        } else {
            vec![rule(&f.sudden)?]
        },
        sudden_spent: if f.sudden.is_empty() {
            Default::default()
        } else {
            std::collections::BTreeMap::from([(
                f.sudden.clone(),
                number(&f.sudden_spent, "Sudden uses spent")?,
            )])
        },
        instant_metamagic: if f.instant.is_empty() {
            None
        } else {
            Some(rule(&f.instant)?)
        },
        instant_spent: if f.instant_spent.is_empty() {
            0
        } else {
            number(&f.instant_spent, "Instant uses spent")?
        },
        metamagic: [
            (f.sanctum.is_some(), SpellRule::Sanctum),
            (f.persistent.is_some(), SpellRule::Persistent),
            (f.extend.is_some(), SpellRule::Extend),
            (f.enlarge.is_some(), SpellRule::Enlarge),
            (f.empower.is_some(), SpellRule::Empower),
            (f.maximize.is_some(), SpellRule::Maximize),
            (f.widen.is_some(), SpellRule::Widen),
            (f.quicken.is_some(), SpellRule::Quicken),
            (f.still.is_some(), SpellRule::Still),
            (f.silent.is_some(), SpellRule::Silent),
        ]
        .into_iter()
        .filter(|(on, _)| *on)
        .map(|(_, r)| r)
        .collect(),
        versatile: f.versatile.is_some(),
        earth: f.earth.is_some(),
        on_stone_or_unworked_earth: f.ground.is_some(),
        earth_uses_virtual_slot: f.virtual_slot.is_some(),
        inside_sanctum: f.inside.is_some(),
        divine_metamagic: f.dmm.as_ref().map(|_| SpellRule::Persistent),
        turning_spent: number(&f.turning_spent, "Turning attempts")?,
        stored_spells: number(&f.stored, "Stored spells")?,
        slots_spent: std::collections::BTreeMap::from([(
            number(&f.spent_level, "Payment level")?,
            number(&f.slots_spent, "Spent slots")?,
        )]),
        tapestry: f.tapestry.is_some(),
        quiescent: f.quiescent.is_some(),
        ..Default::default()
    })
}

fn resolve_cast(state: &AppState, f: &CastForm) -> forms::FormResult<String> {
    let (e, engine) = super::character_context::load(state, &f.id)?;
    let cast = build_cast_request(f)?;
    let mut out = format!(
        "<section id=\"result\" class=\"result\"><h2>Resolution {}</h2>",
        ui::decision_badge_html(forms::NoticeBadge::Preview)
    );
    let result = if f.entry_class.trim().is_empty() {
        engine.cast_preview(&e.character, &cast)?
    } else {
        let entry = engine.class_entry(&e.character, &f.entry_class, Some(&cast))?;
        let _ = write!(
            out,
            "<p><strong>{}: {}</strong>{}</p><ul>",
            escape(&entry.class_id),
            if entry.qualified {
                "RAW entry conditions met"
            } else if entry.requirements_met && entry.conditional {
                "Conditional entry; table ruling required"
            } else {
                "Entry conditions not met"
            },
            if entry.conditional {
                " (conditional on the stated interpretation)"
            } else {
                ""
            }
        );
        for c in entry.checks {
            let _ = write!(
                out,
                "<li>{}: {}</li>",
                if c.satisfied == Some(true) {
                    "Met"
                } else {
                    "Not met or unavailable"
                },
                escape(&c.requirement)
            );
        }
        out.push_str("</ul>");
        entry
            .casting_proof
            .ok_or_else(|| forms::FormError::rejected("No casting proof"))?
    };
    let _ = write!(
        out,
        "<h3>{}</h3><p>{:?}; base level {}, effective level {}. Pay {} level-{} slot(s). Caster level {}; save DC {}.</p><p>Turning cost: {}; remaining: {}. Duration: {}. Range: {:?}, multiplier {}.</p><p>{}</p>",
        escape(&result.spell),
        result.power,
        result.base_level,
        result.effective_level,
        result.paid_slots,
        result.paid_slot_level,
        result.caster_level,
        result.save_dc,
        result.turning_cost,
        result.turning_remaining,
        escape(result.duration.as_deref().unwrap_or("Unspecified")),
        result.range,
        result.range_multiplier,
        escape(&result.casting_time_note)
    );
    let _ = write!(
        out,
        "<p>Applied metamagic: {}.</p>",
        escape(
            &result
                .applied_metamagic
                .iter()
                .map(|r| format!("{r:?}"))
                .collect::<Vec<_>>()
                .join(", ")
        )
    );
    let _ = write!(
        out,
        "<p>Warmage Edge: {}. Apply once per casting (one chosen missile), to each affected creature for an area spell, and once each damaging round. This is the class bonus, not a total damage roll.</p><p>Armor failure: {}. Material cost: {} gp; XP cost: {}.</p><p>{}</p>",
        result
            .warmage_edge
            .map(|n| n.to_string())
            .unwrap_or_else(|| "Unavailable: damage applicability not established".into()),
        result
            .arcane_failure_percent
            .map(|n| format!("{n}%"))
            .unwrap_or_else(|| "Not requested".into()),
        result
            .material_cost_gp
            .map(|n| n.to_string())
            .unwrap_or_else(|| "Unavailable".into()),
        result
            .xp_cost
            .map(|n| n.to_string())
            .unwrap_or_else(|| "Unavailable".into()),
        escape(&result.effect_timing)
    );
    if let Some(feet) = result.range_feet {
        let _ = write!(out, "<p>Resolved range: {feet} feet.</p>");
    }
    if let Some(damage) = &result.damage {
        out.push_str("<h3>Damage range</h3><ol>");
        for packet in &damage.packets {
            let _ = write!(
                out,
                "<li>{}d{} + {} + Edge {}: {} to {} damage{}</li>",
                packet.dice,
                packet.die_sides,
                packet.flat,
                packet.edge,
                packet.minimum,
                packet.maximum,
                if damage.area {
                    " per affected creature"
                } else {
                    ""
                }
            );
        }
        let _ = write!(out, "</ol><p>{}</p>", escape(&damage.note));
    }
    for note in result.adjudications {
        let _ = write!(out, "<p>{}</p>", escape(&note));
    }
    out.push_str("</section>");
    Ok(out)
}

pub(super) async fn cast(
    State(state): State<AppState>,
    Form(form): Form<CastForm>,
) -> axum::response::Response {
    let state_for_flash = state.clone();
    let id_for_fallback = form.id.clone();
    let joined = tokio::task::spawn_blocking(move || {
        let result = resolve_cast(&state, &form);
        let values = serde_json::to_value(&form).unwrap_or(serde_json::Value::Null);
        (form.id, result, values)
    })
    .await;
    let (id, entry) = match joined {
        Ok((id, Ok(raw_html), values)) => (
            id,
            super::flash::FlashEntry {
                raw_html,
                restore_form: Some(("/workbench/cast", values)),
                ..Default::default()
            },
        ),
        Ok((id, Err(err), values)) => {
            let mut fl = super::flash::FlashEntry::from_form_error("", &err);
            fl.restore_form = Some(("/workbench/cast", values));
            (id, fl)
        }
        Err(e) => (
            id_for_fallback,
            super::flash::FlashEntry::blocking_failed("", &e),
        ),
    };
    let tok_s = state_for_flash.flash.put(entry).to_string();
    super::flash::see_other(super::flash::redirect_url(
        "/workbench",
        [("id", id.as_str()), ("flash", tok_s.as_str())],
    ))
}

#[derive(Deserialize, Serialize)]
pub(super) struct MetaForm {
    id: String,
    mode: String,
    spell: String,
    spell_list: String,
    apply: String,
    roll: String,
    spent: String,
    silent: Option<String>,
    still: Option<String>,
    quicken: Option<String>,
    empower: Option<String>,
    maximize: Option<String>,
    persistent: Option<String>,
    extend: Option<String>,
    enlarge: Option<String>,
    sanctum: Option<String>,
    adjacent: Option<String>,
    within: Option<String>,
    willing: Option<String>,
    readied: Option<String>,
    ongoing: Option<String>,
    threatened: Option<String>,
    distracted: Option<String>,
    inside: Option<String>,
}

fn resolve_meta(state: &AppState, f: &MetaForm) -> forms::FormResult<String> {
    let (e, engine) = super::character_context::load(state, &f.id)?;
    let request = MetamagicRequest {
        mode: match f.mode.as_str() {
            "effect" => MetamagicMode::Effect,
            "cooperative" => MetamagicMode::Cooperative,
            _ => return Err(forms::FormError::invalid_field("Unknown feature")),
        },
        spell: f.spell.clone(),
        spell_list: f.spell_list.clone(),
        existing: [
            (&f.silent, SpellRule::Silent),
            (&f.still, SpellRule::Still),
            (&f.quicken, SpellRule::Quicken),
            (&f.empower, SpellRule::Empower),
            (&f.maximize, SpellRule::Maximize),
            (&f.persistent, SpellRule::Persistent),
            (&f.extend, SpellRule::Extend),
            (&f.enlarge, SpellRule::Enlarge),
            (&f.sanctum, SpellRule::Sanctum),
        ]
        .into_iter()
        .filter(|(on, _)| on.is_some())
        .map(|(_, r)| r)
        .collect(),
        apply: rule(&f.apply)?,
        inside_sanctum: f.inside.is_some(),
        roll: if f.roll.is_empty() {
            None
        } else {
            Some(number(&f.roll, "D20 roll")?)
        },
        spent: number(&f.spent, "Uses spent")?,
        adjacent: f.adjacent.is_some(),
        within_effect: f.within.is_some(),
        willing_ally: f.willing.is_some(),
        readied_action: f.readied.is_some(),
        ongoing_effect: f.ongoing.is_some(),
        threatened: f.threatened.is_some(),
        distracted: f.distracted.is_some(),
    };
    let r = engine.metamagic_preview(&e.character, &request)?;
    let badge = if r.success {
        forms::NoticeBadge::Preview
    } else {
        forms::NoticeBadge::Rejected
    };
    Ok(format!(
        "<section id=\"result\" class=\"result\"><h2>{:?}: {} {}</h2><p>{}: modified spell level {}, Spellcraft DC {}.</p><p>{} {} + modifier {} = {}. A natural 20 is not an automatic skill success.</p><p>Uses: {} per day, {} spent by this attempt, {} remaining. Additional spell slots: {}.</p><p>Action: {}; provokes an attack of opportunity.</p><p>Duration: {}. Applied metamagic: {}.</p><p class=\"muted\">{}</p></section>",
        r.mode,
        if r.success { "Success" } else { "Check failed" },
        ui::decision_badge_html(badge),
        escape(&r.spell),
        r.modified_spell_level,
        r.spellcraft_dc,
        if r.take_ten { "Take" } else { "Roll" },
        r.die_result,
        r.spellcraft_modifier,
        r.check_total,
        r.uses_per_day,
        r.uses_spent_by_attempt,
        r.uses_remaining_after_attempt,
        r.additional_spell_slots,
        escape(&r.action),
        escape(r.resulting_duration.as_deref().unwrap_or("Unspecified")),
        escape(
            &r.applied
                .iter()
                .map(|f| format!("{f:?}"))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        escape(&r.source)
    ))
}

pub(super) async fn metamagic(
    State(state): State<AppState>,
    Form(form): Form<MetaForm>,
) -> axum::response::Response {
    let state_for_flash = state.clone();
    let id_for_fallback = form.id.clone();
    let joined = tokio::task::spawn_blocking(move || {
        let result = resolve_meta(&state, &form);
        let values = serde_json::to_value(&form).unwrap_or(serde_json::Value::Null);
        (form.id, result, values)
    })
    .await;
    let (id, entry) = match joined {
        Ok((id, Ok(raw_html), values)) => (
            id,
            super::flash::FlashEntry {
                raw_html,
                restore_form: Some(("/workbench/metamagic", values)),
                ..Default::default()
            },
        ),
        Ok((id, Err(err), values)) => {
            let mut fl = super::flash::FlashEntry::from_form_error("", &err);
            fl.restore_form = Some(("/workbench/metamagic", values));
            (id, fl)
        }
        Err(e) => (
            id_for_fallback,
            super::flash::FlashEntry::blocking_failed("", &e),
        ),
    };
    let tok_s = state_for_flash.flash.put(entry).to_string();
    super::flash::see_other(super::flash::redirect_url(
        "/workbench",
        [("id", id.as_str()), ("flash", tok_s.as_str())],
    ))
}

#[derive(Deserialize)]
pub(super) struct SchoolForm {
    revision: u64,
    id: String,
    choice_key: String,
    school: String,
}

pub(super) async fn school(
    State(state): State<AppState>,
    Form(form): Form<SchoolForm>,
) -> axum::response::Response {
    let id_for_fallback = form.id.clone();
    let preloaded = super::character_context::preload_engine(&state, &form.id)
        .await
        .ok();
    let lock = state.mutation_lock.clone();
    let _guard = lock.lock().await;
    let state_for_flash = state.clone();
    let joined = tokio::task::spawn_blocking(move || {
        let result = (|| -> forms::FormResult<String> {
            let (mut envelope, engine) = super::character_context::load_with_preloaded(
                &state,
                &form.id,
                preloaded.as_ref(),
            )?;
            if envelope.character.build_history.is_some() {
                return Err(forms::FormError::rejected(
                    "Record this class choice on the Build page at its acquisition level",
                ));
            }
            if envelope.character.class_play.revision != form.revision {
                return Err(forms::FormError::conflict(
                    "Character changed; reload before saving",
                ));
            }
            envelope.character.class_play.revision = envelope
                .character
                .class_play
                .revision
                .checked_add(1)
                .ok_or_else(|| {
                    forms::FormError::Engine(pcgen_engine::EngineError::overflow(
                        "Revision overflow",
                    ))
                })?;
            let choice = envelope
                .character
                .class_levels()
                .iter()
                .find_map(|level| {
                    engine
                        .pack()
                        .entities
                        .iter()
                        .find(|e| e.name.eq_ignore_ascii_case(&level.class_id))
                        .and_then(|e| e.metadata.class_magic.as_ref())
                        .and_then(|m| m.school_choice.as_ref())
                        .filter(|c| level.level >= c.at_level && c.choice_key == form.choice_key)
                })
                .ok_or_else(|| {
                    forms::FormError::invalid_field("This school choice is not available")
                })?;
            let school = choice
                .allowed
                .iter()
                .find(|s| s.eq_ignore_ascii_case(&form.school))
                .ok_or_else(|| {
                    forms::FormError::invalid_field("Choose one of the permitted schools")
                })?
                .clone();
            envelope
                .character
                .choices
                .insert(choice.choice_key.clone(), school.clone());
            let snapshot = engine.evaluate(&envelope.character);
            if !snapshot.is_available() {
                return Err(forms::FormError::rule_data(snapshot.diagnostics.join("; ")));
            }
            envelope.rules_fingerprint = engine.pack().header.rules_fingerprint.clone();
            crate::save_with_history(&state.repository, &envelope)?;
            Ok(format!("School saved. {school} is now prohibited."))
        })();
        (form.id, result)
    })
    .await;
    let (id, entry) = match joined {
        Ok((id, Ok(message))) => (id, super::flash::FlashEntry::ok(message)),
        Ok((id, Err(err))) => (
            id,
            super::flash::FlashEntry::from_form_error("Not saved", &err),
        ),
        Err(e) => (
            id_for_fallback,
            super::flash::FlashEntry::blocking_failed("Not saved", &e),
        ),
    };
    let tok_s = state_for_flash.flash.put(entry).to_string();
    super::flash::see_other(super::flash::redirect_url(
        "/workbench",
        [("id", id.as_str()), ("flash", tok_s.as_str())],
    ))
}

/// Restore only known form controls; every value is HTML-escaped before insertion.
pub(super) fn restore_form(mut html: String, action: &str, values: &serde_json::Value) -> String {
    let Some(action_at) = html.find(&format!("action=\"{action}\"")) else {
        return html;
    };
    let Some(end_relative) = html[action_at..].find("</form>") else {
        return html;
    };
    let end = action_at + end_relative;
    let mut form = html[action_at..end].to_string();
    if let Some(values) = values.as_object() {
        for (name, value) in values {
            let marker = format!("name=\"{name}\"");
            let Some(at) = form.find(&marker) else {
                continue;
            };
            let Some(close) = form[at..].find('>') else {
                continue;
            };
            let end_tag = at + close;
            let tag_start = form[..at].rfind('<').unwrap_or(at);
            let full_tag = &form[tag_start..end_tag];
            if full_tag.contains("type=\"checkbox\"") {
                if !value.is_null() && !full_tag.contains(" checked") {
                    form.insert_str(end_tag, " checked");
                }
            } else if let Some(value) = value.as_str() {
                if form[..at].ends_with("<textarea ") {
                    if let Some(end_text) = form[end_tag + 1..].find("</textarea>") {
                        form.replace_range(end_tag + 1..end_tag + 1 + end_text, &escape(value));
                    }
                    continue;
                }
                if let Some(start) = full_tag.find("value=\"") {
                    let from = tag_start + start + 7;
                    if let Some(len) = form[from..end_tag].find('"') {
                        form.replace_range(from..from + len, &escape(value));
                    }
                } else if form[..at].ends_with("<select ") {
                    if let Some(end_select) = form[end_tag..].find("</select>") {
                        let end_select = end_tag + end_select;
                        let option = format!("<option value=\"{}\">", escape(value));
                        let selected = option.replace('>', " selected>");
                        let choices = form[end_tag..end_select]
                            .replace(" selected", "")
                            .replace(&option, &selected)
                            .replace(
                                &format!("<option>{}", escape(value)),
                                &format!("<option selected>{}", escape(value)),
                            );
                        form.replace_range(end_tag..end_select, &choices);
                    }
                }
            }
        }
    }
    html.replace_range(action_at..end, &form);
    html
}

fn targets(ids: &str, include_self: bool, choice: &str) -> TapestryTargets {
    let mut recipients: Vec<_> = ids
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect();
    if include_self {
        recipients.push("self".into());
    }
    TapestryTargets {
        recipients,
        choice: (!choice.trim().is_empty()).then(|| choice.trim().into()),
    }
}

fn action_forms(out: &mut String, id: &str, track: &str) {
    SectionSpec::new("class-actions", "Class abilities")
        .intro("Situational previews use actual class levels. Spell metamagic does not modify supernatural or spell-like abilities.")
        .render(out, |out| {
            FormSpec::plain_post("/workbench/action", "Resolve class ability")
                .hidden("id", id)
                .select(
                    "Ability",
                    "ability",
                    pairs_to_options(&[
                        ("wings", "Grow Wings"),
                        ("exorcism", "Exorcism"),
                        ("detect", "Detection"),
                        ("weave", "Create Eldritch Tapestry"),
                        ("sacred_spell", "Sacred Exorcist spell-like ability"),
                    ]),
                )
                .div("grid", |g| {
                    g.input(nonneg_num("Spent uses (wings: seconds)", "spent", "0"))
                        .input(nonneg_num("Wing seconds to use", "duration", "60"))
                        .check_value(
                            "Wearing armor or restrictive clothing",
                            "restrictive",
                            "yes",
                            false,
                        )
                        .check_value("Grappling", "grappling", "yes", false)
                        .input(nonneg_num(
                            "D20 roll (blank: take 10 for Craft only)",
                            "roll",
                            "",
                        ))
                        .input(nonneg_num("Possessor hit dice", "hd", "1"))
                        .input(nonneg_num("Possessor Charisma score", "charisma", "10"))
                        .select(
                            "Detection spell",
                            "spell",
                            pairs_to_options(&[
                                ("Detect Evil", "Detect Evil"),
                                ("Detect Chaos", "Detect Chaos"),
                                ("Detect Thoughts", "Detect Thoughts"),
                                ("Dispel Evil", "Dispel Evil"),
                                ("Holy Aura", "Holy Aura"),
                            ]),
                        )
                        .text("Arcane casting track for tapestry", "track", track)
                        .text(
                            "Member IDs, comma separated (caster excluded)",
                            "allies",
                            "",
                        )
                        .check_value("Threatened", "threatened", "yes", false)
                        .check_value("Distracted", "distracted", "yes", false)
                })
                .render_plain(out);
        });

    SectionSpec::new("quiescent", "Quiescent Weaving")
        .intro("Plan a fresh set of stored spells and its release. Enter one spell per line in casting order. All spells release in one move action; target conditions refer to that moment. Existing stored spells are not included in this plan.")
        .render(out, |out| {
            FormSpec::plain_post("/workbench/quiescent", "Resolve storage and release")
                .hidden("id", id)
                .text("Casting track", "track", track)
                .textarea_rows(
                    "Spells in casting order",
                    "spells",
                    "Bull's Strength\nShield of Faith",
                    4,
                )
                .check_value(
                    "Apply Sanctum Spell to every spell (outside sanctum)",
                    "sanctum",
                    "yes",
                    false,
                )
                .text("Recipient IDs (excluding caster)", "allies", "")
                .check_value("Include caster", "include_self", "yes", false)
                .text("Shared spell choice", "choice", "")
                .footer("Slot availability starts from the daily allotment for this plan. Preparation costs are accumulated; release costs no extra slots.")
                .render_plain(out);
        });
}

#[derive(Deserialize, Serialize)]
pub(super) struct ActionForm {
    id: String,
    ability: String,
    spent: String,
    duration: String,
    roll: String,
    hd: String,
    charisma: String,
    spell: String,
    track: String,
    allies: String,
    restrictive: Option<String>,
    grappling: Option<String>,
    #[serde(default)]
    choice: String,
    threatened: Option<String>,
    distracted: Option<String>,
}

fn resolve_action(state: &AppState, f: &ActionForm) -> forms::FormResult<String> {
    let (e, engine) = super::character_context::load(state, &f.id)?;
    let request = match f.ability.as_str() {
        "wings" => ClassActionRequest::GrowWings {
            spent_seconds: number(&f.spent, "Spent seconds")?,
            use_seconds: number(&f.duration, "Use seconds")?,
            armor_or_restrictive_clothing: f.restrictive.is_some(),
            grappling: f.grappling.is_some(),
        },
        "exorcism" => ClassActionRequest::Exorcism {
            roll: number(&f.roll, "Exorcism d20")?,
            possessor_hit_dice: number(&f.hd, "Possessor HD")?,
            possessor_charisma: f
                .charisma
                .parse()
                .map_err(|_| forms::FormError::invalid_field("Charisma must be an integer"))?,
        },
        "sacred_spell" => ClassActionRequest::SacredSpell {
            spell: f.spell.clone(),
            spent: number(&f.spent, "Uses spent")?,
        },
        "detect" => ClassActionRequest::Detect {
            spell: f.spell.clone(),
        },
        "weave" => ClassActionRequest::WeaveTapestry {
            class_id: f.track.clone(),
            roll: if f.roll.is_empty() {
                None
            } else {
                Some(number(&f.roll, "Craft d20")?)
            },
            threatened: f.threatened.is_some(),
            distracted: f.distracted.is_some(),
            members: targets(&f.allies, false, "").recipients,
        },
        _ => return Err(forms::FormError::invalid_field("Unknown class ability")),
    };
    let r = engine.class_action(&e.character, &request)?;
    let badge = if r.success {
        forms::NoticeBadge::Preview
    } else {
        forms::NoticeBadge::Rejected
    };
    let mut out = String::new();
    SectionSpec::new(
        "result",
        format!(
            "{}: {}",
            r.feature,
            if r.success { "Success" } else { "Check failed" }
        ),
    )
    .class("result")
    .intro(&r.action)
    .render(&mut out, |out| {
        let _ = write!(out, "<p>{}</p>", ui::decision_badge_html(badge));
        StatusList::from_items(r.facts).render_list(out);
    });
    Ok(out)
}

pub(super) async fn action(
    State(state): State<AppState>,
    Form(form): Form<ActionForm>,
) -> axum::response::Response {
    let state_for_flash = state.clone();
    let id_for_fallback = form.id.clone();
    let joined = tokio::task::spawn_blocking(move || {
        let result = resolve_action(&state, &form);
        let values = serde_json::to_value(&form).unwrap_or(serde_json::Value::Null);
        (form.id, result, values)
    })
    .await;
    let (id, entry) = match joined {
        Ok((id, Ok(raw_html), values)) => (
            id,
            super::flash::FlashEntry {
                raw_html,
                restore_form: Some(("/workbench/action", values)),
                ..Default::default()
            },
        ),
        Ok((id, Err(err), values)) => {
            let mut fl = super::flash::FlashEntry::from_form_error("", &err);
            fl.restore_form = Some(("/workbench/action", values));
            (id, fl)
        }
        Err(e) => (
            id_for_fallback,
            super::flash::FlashEntry::blocking_failed("", &e),
        ),
    };
    let tok_s = state_for_flash.flash.put(entry).to_string();
    super::flash::see_other(super::flash::redirect_url(
        "/workbench",
        [("id", id.as_str()), ("flash", tok_s.as_str())],
    ))
}

#[derive(Deserialize, Serialize)]
pub(super) struct QuiescentForm {
    id: String,
    track: String,
    spells: String,
    allies: String,
    include_self: Option<String>,
    #[serde(default)]
    choice: String,
    sanctum: Option<String>,
}

fn resolve_quiescent(state: &AppState, f: &QuiescentForm) -> forms::FormResult<String> {
    let (e, engine) = super::character_context::load(state, &f.id)?;
    let target = targets(&f.allies, f.include_self.is_some(), &f.choice);
    let requests: Vec<_> = f
        .spells
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| CastRequest {
            class_id: f.track.clone(),
            spell: s.into(),
            tapestry: true,
            quiescent: true,
            tapestry_targets: Some(target.clone()),
            metamagic: if f.sanctum.is_some() {
                vec![SpellRule::Sanctum]
            } else {
                vec![]
            },
            ..Default::default()
        })
        .collect();
    let r = engine.quiescent_preview(&e.character, &requests)?;
    let mut out = format!(
        "<section id=\"result\" class=\"result\"><h2>Quiescent release {}</h2><p>{}</p><ol>",
        ui::decision_badge_html(forms::NoticeBadge::Preview),
        escape(&r.release_action)
    );
    for spell in r.release_order {
        let _ = write!(
            out,
            "<li>{}: effective level {}; {:?} range; duration {}; preparation uses {} level-{} slots, {} gp, {} XP.</li>",
            escape(&spell.spell),
            spell.effective_level,
            spell.range,
            escape(spell.duration.as_deref().unwrap_or("Unavailable")),
            spell.paid_slots,
            spell.paid_slot_level,
            spell
                .material_cost_gp
                .ok_or_else(|| forms::FormError::rule_data("Material cost unavailable"))?,
            spell
                .xp_cost
                .ok_or_else(|| forms::FormError::rule_data("XP cost unavailable"))?
        );
    }
    out.push_str("</ol></section>");
    Ok(out)
}

pub(super) async fn quiescent(
    State(state): State<AppState>,
    Form(form): Form<QuiescentForm>,
) -> axum::response::Response {
    let state_for_flash = state.clone();
    let id_for_fallback = form.id.clone();
    let joined = tokio::task::spawn_blocking(move || {
        let result = resolve_quiescent(&state, &form);
        let values = serde_json::to_value(&form).unwrap_or(serde_json::Value::Null);
        (form.id, result, values)
    })
    .await;
    let (id, entry) = match joined {
        Ok((id, Ok(raw_html), values)) => (
            id,
            super::flash::FlashEntry {
                raw_html,
                restore_form: Some(("/workbench/quiescent", values)),
                ..Default::default()
            },
        ),
        Ok((id, Err(err), values)) => {
            let mut fl = super::flash::FlashEntry::from_form_error("", &err);
            fl.restore_form = Some(("/workbench/quiescent", values));
            (id, fl)
        }
        Err(e) => (
            id_for_fallback,
            super::flash::FlashEntry::blocking_failed("", &e),
        ),
    };
    let tok_s = state_for_flash.flash.put(entry).to_string();
    super::flash::see_other(super::flash::redirect_url(
        "/workbench",
        [("id", id.as_str()), ("flash", tok_s.as_str())],
    ))
}
