//! Ordinary HTML forms for the flat character studio; all rule evaluation remains on the server.

use super::form_spec::{
    DetailsSpec, FieldBuilder, FieldGroup, FormSpec, InputSpec, SectionSpec, SelectOption,
    ABILITIES,
};
use super::ui::{escape, url};
use super::*;
use axum::Form;
use std::collections::BTreeMap;
use std::fmt::Write;

const WU_JEN_MODS: &[(&str, &str)] = &[
    ("enlarge", "Enlarge Spell"),
    ("extend", "Extend Spell"),
    ("still", "Still Spell"),
    ("silent", "Silent Spell"),
];

const WU_JEN_ELEMENTS: &[(&str, &str)] = &[
    ("", "Leave unselected"),
    ("earth", "Earth"),
    ("fire", "Fire"),
    ("metal", "Metal"),
    ("water", "Water"),
    ("wood", "Wood"),
];

#[derive(Default, Deserialize)]
pub(super) struct EditorQuery {
    #[serde(default)]
    id: String,
    #[serde(default)]
    pcc: String,
    #[serde(default)]
    species_family: String,
    #[serde(default)]
    include_monsters: Option<String>,
    #[serde(default)]
    flash: Option<u64>,
}

fn render_group(out: &mut String, group: FieldGroup) {
    for field in group.fields {
        field.render(out);
    }
}

fn render_saved_character_nav(out: &mut String, state: &AppState) {
    out.push_str("<section id=\"characters\"><div class=\"section-heading\"><h2>Your characters</h2><a class=\"text-link\" href=\"/editor\">New character +</a></div><nav aria-label=\"Saved characters\">");
    match state.repository.list() {
        Ok(items) => {
            for item in items {
                let _ = write!(
                    out,
                    "<a href=\"/editor?id={}\">{}</a>",
                    url(&item.id),
                    escape(&item.name)
                );
            }
        }
        Err(e) => {
            let _ = write!(out, "<p>{}</p>", escape(&e.to_string()));
        }
    }
    out.push_str("</nav></section>");
}

fn build_editor_values(
    state: &AppState,
    id: &str,
    pcc_hint: &str,
    env: Option<&NativeSaveEnvelope>,
    draft: &CharacterDraft,
    submitted: Option<&BTreeMap<String, String>>,
) -> BTreeMap<String, String> {
    let mut values = BTreeMap::new();
    values.insert(
        "id".into(),
        if id.is_empty() {
            String::new()
        } else {
            id.into()
        },
    );
    values.insert(
        "pcc".into(),
        env.and_then(|e| e.pcc.clone()).unwrap_or_else(|| {
            if !pcc_hint.is_empty() {
                return pcc_hint.to_string();
            }
            let default_path = state
                .config
                .cohort_root
                .join(super::DEFAULT_RULE_PROFILE_REL);
            std::path::absolute(&default_path)
                .unwrap_or(default_path)
                .to_string_lossy()
                .into_owned()
        }),
    );
    for (key, value) in [
        ("name", &draft.name),
        ("race_id", &draft.race_id),
        ("alignment", &draft.alignment),
    ] {
        values.insert(key.into(), value.clone());
    }
    for key in ABILITIES {
        values.insert(key.into(), draft.stats.get(key).unwrap_or(&10).to_string());
    }
    if let Ok(json) = serde_json::to_value(draft) {
        if let Some(obj) = json.as_object() {
            for (key, value) in obj {
                if !values.contains_key(key) {
                    if let Ok(pretty) = serde_json::to_string_pretty(value) {
                        values.insert(key.clone(), pretty);
                    }
                }
            }
        }
    }
    if let Some(submitted) = submitted {
        values.extend(submitted.clone());
    }
    values
}

fn render_identity_section(
    out: &mut String,
    state: &AppState,
    values: &BTreeMap<String, String>,
    engine: Option<&Engine>,
    family_filter: &str,
    include_monsters: bool,
) {
    SectionSpec::new("identity", "Identity & abilities").render(out, |out| {
        let get_val = |k: &str| values.get(k).map(String::as_str).unwrap_or("");
        let selected_race = get_val("race_id");
        let race_picker = engine.map(|e| {
            crate::lens_build_forms::build_race_family_select_groups(
                e.pack(),
                selected_race,
                family_filter,
                include_monsters,
            )
        });
        if let Some((_, _, ref tree)) = race_picker {
            let id_val = get_val("id");
            let pcc_val = get_val("pcc");
            crate::lens_build_forms::render_species_family_filter_bar(
                out,
                "/editor",
                &[("id", id_val), ("pcc", pcc_val)],
                tree,
                family_filter,
                include_monsters,
            );
        }
        let identity_fields = FieldGroup::new().div("grid", |g| {
            let g = g
                .input(InputSpec::new("Character ID", "id", get_val("id"), "text").required(true))
                .input(InputSpec::new("Name", "name", get_val("name"), "text").required(true));
            let g = match race_picker {
                Some((leading, groups, _)) => g.grouped_select(
                    "Species Family → Subrace / Branch",
                    "race_id",
                    leading,
                    groups,
                    [],
                ),
                None => g.input(
                    InputSpec::new("Race", "race_id", selected_race, "text").required(true),
                ),
            };
            g.input(
                InputSpec::new("Alignment", "alignment", get_val("alignment"), "text")
                    .required(true),
            )
            .input(
                InputSpec::new("Rule database", "pcc", get_val("pcc"), "text")
                    .list("rule_databases")
                    .required(true),
            )
        });
        render_group(out, identity_fields);

        out.push_str("<datalist id=\"rule_databases\">");
        for (_, rel, label) in super::available_rule_profiles(&state.config) {
            let _ = write!(
                out,
                "<option value=\"{}\">{}</option>",
                escape(&rel),
                escape(&label)
            );
        }
        if state.config.data_root.join("data/_all_35e3e.pcc").exists() {
            out.push_str("<option value=\"data/_all_35e3e.pcc\">Bahamut Raw PCC (Unfiltered Compatibility)</option>");
        }
        out.push_str("</datalist>");

        let stat_fields = FieldGroup::new().div("ability-score-grid", |g| {
            g.for_each(ABILITIES, |g, key| {
                g.input(
                    InputSpec::new(key, key, get_val(key), "number")
                        .min("1")
                        .required(true),
                )
            })
        });
        render_group(out, stat_fields);
    });
}

fn render_next_class_fieldset(out: &mut String, engine: Option<&Engine>) {
    let mut class_opts = vec![SelectOption::new("", "Do not add a level")];
    if let Some(e) = engine {
        for class in super::character_context::classes(e) {
            class_opts.push(SelectOption::new(&class.id, &class.name));
        }
    }
    let group = FieldGroup::new().fieldset("Add one class level", |fs| {
        fs.select("Class", "next_class", class_opts)
            .input(
                InputSpec::new(
                    "Hit die roll (before Constitution)",
                    "next_hp",
                    "3",
                    "number",
                )
                .min("1"),
            )
            .text(
                "Advance casting class (only for advancing levels)",
                "next_track",
                "",
            )
    });
    render_group(out, group);
}

fn render_creation_bonus_languages(out: &mut String, draft: &CharacterDraft, e: &Engine) {
    if draft.total_level() != 1 && draft.creation_bonus_languages.is_empty() {
        return;
    }
    DetailsSpec::new("Starting bonus languages").render(out, |out| {
        out.push_str("<ul>");
        for (slot, record) in &draft.creation_bonus_languages {
            let _ = write!(
                out,
                "<li>Slot {slot}/{}: {}{}.</li>",
                record.capacity,
                escape(&record.language),
                if record.wu_jen_substitution {
                    " (Wu Jen substitution)"
                } else {
                    ""
                }
            );
        }
        out.push_str("</ul>");
        if draft.total_level() == 1 {
            let capacity = draft
                .creation_bonus_languages
                .values()
                .next()
                .map(|record| record.capacity)
                .unwrap_or_else(|| {
                    (e.evaluate(draft).stats.get("INT").copied().unwrap_or(10) - 10)
                        .div_euclid(2)
                        .max(0) as u32
                });
            if let Some(slot) =
                (1..=capacity).find(|slot| !draft.creation_bonus_languages.contains_key(slot))
            {
                let mut languages = e
                    .pack()
                    .entities
                    .iter()
                    .filter(|entity| {
                        ["lang", "language"]
                            .iter()
                            .any(|kind| entity.id.entity_type.eq_ignore_ascii_case(kind))
                    })
                    .collect::<Vec<_>>();
                languages.sort_by(|a, b| a.name.cmp(&b.name));
                languages.dedup_by(|a, b| a.name.eq_ignore_ascii_case(&b.name));
                let mut opts = vec![SelectOption::new("", "Leave unselected")];
                for language in languages {
                    opts.push(SelectOption::new(&language.id.key, &language.name));
                }
                let group = FieldGroup::new()
                    .hidden("creation_language_slot", slot.to_string())
                    .select(
                        format!("Bonus language for slot {slot}/{capacity}"),
                        "creation_bonus_language",
                        opts,
                    )
                    .check(
                        "For a race outside the core seven: confirm this language is on its racial bonus-language list",
                        "creation_language_racial",
                    )
                    .input(
                        InputSpec::new("Eligibility source", "creation_language_source", "", "text")
                            .maxlength(1000),
                    )
                    .paragraph("Core racial and Cleric/Druid/Wizard language options are checked automatically. A first-level Wu Jen may substitute Draconic or Giant for one existing bonus-language slot. Secret languages are excluded.");
                render_group(out, group);
            }
        }
    });
}

fn render_wu_jen_details(out: &mut String, draft: &CharacterDraft, e: &Engine) {
    let level = draft.level_in_class("Wu Jen");
    if level == 0 {
        return;
    }
    DetailsSpec::new("Wu Jen Spell Secrets")
        .intro("Each spell and modification pair is permanent. Different secrets can modify the same spell. Spell Secrets do not increase spell level or slot cost.")
        .render(out, |out| {
            out.push_str("<ul>");
            for (lvl, secret) in &draft.wu_jen_spell_secrets {
                let _ = write!(
                    out,
                    "<li>Class level {lvl}: {} · {:?}</li>",
                    escape(&secret.spell),
                    secret.modification
                );
            }
            out.push_str("</ul>");

            DetailsSpec::new("Wu Jen spellbook acquisitions").render(out, |out| {
                out.push_str("<ul>");
                for (acquired, record) in &draft.wu_jen_book_acquisitions {
                    let _ = write!(
                        out,
                        "<li>Class level {acquired}, book {}: {}</li>",
                        escape(&record.book),
                        escape(&record.spells.join(", "))
                    );
                }
                out.push_str("</ul>");
                let book_levels: Vec<u32> = (1..=level)
                    .filter(|slot| {
                        !draft.wu_jen_book_acquisitions.contains_key(slot)
                            && (draft.build_history.is_some() || *slot == level)
                            && (*slot == 1 || draft.wu_jen_book_acquisitions.contains_key(&1))
                    })
                    .collect();
                if !book_levels.is_empty() {
                    let opts = book_levels
                        .into_iter()
                        .map(|slot| SelectOption::new(slot.to_string(), format!("Wu Jen {slot}")));
                    let group = FieldGroup::new()
                        .select("Free-book acquisition class level", "wu_jen_book_level", opts)
                        .paragraph("Historical choices use the actual acquisition frame's Intelligence and spell access. Record the initial book first. Existing current book availability is preserved.")
                        .input(
                            InputSpec::new("Receiving spellbook", "wu_jen_acquisition_book", "", "text")
                                .maxlength(200),
                        )
                        .textarea_rows("New spell names, one per line", "wu_jen_acquisition_spells", "", 6)
                        .paragraph("At first level choose three first-level spells plus your positive Intelligence bonus; cantrips are added automatically. At later levels choose two new spells you can cast. Leave blank to defer acquisition. Saving book entries does not prepare spells.");
                    render_group(out, group);
                }
            });

            render_wu_jen_secrets_and_taboos(out, draft, e, level);
        });
}

fn render_wu_jen_secrets_and_taboos(
    out: &mut String,
    draft: &CharacterDraft,
    e: &Engine,
    level: u32,
) {
    let mut group = FieldGroup::new();
    for (slot, record) in &draft.extra_wu_jen_spell_secrets {
        group = group.paragraph(format!(
            "Extra secret {slot}: {} · {:?}. Taboo: {}",
            record.secret.spell, record.secret.modification, record.taboo
        ));
    }
    let extra_count = e.extra_spell_secret_count(draft).min(1000) as u32;
    if let Some(slot) =
        (1..=extra_count).find(|slot| !draft.extra_wu_jen_spell_secrets.contains_key(slot))
    {
        let mut spell_opts = vec![SelectOption::new("", "Leave unselected")];
        if let Ok(spells) = e.spell_catalog(draft, "Wu Jen") {
            for spell in spells.iter().filter(|s| s.known && !s.prohibited) {
                spell_opts.push(SelectOption::same(&spell.spell));
            }
        }
        let mod_opts = WU_JEN_MODS.iter().map(|&(v, l)| SelectOption::new(v, l));
        group = group.fieldset(format!("Extra Spell Secret {slot}"), |fs| {
            fs.paragraph("History-backed choices use the actual supporting feat acquisition. Only spells known and second-level spellcasting available at that time qualify.")
                .hidden("wu_jen_extra_slot", slot.to_string())
                .select("Known Wu Jen spell", "wu_jen_extra_spell", spell_opts)
                .select("Permanent modification", "wu_jen_extra_modification", mod_opts)
                .input(InputSpec::new("Additional taboo", "wu_jen_extra_taboo", "", "text").maxlength(1000))
        });
    }

    let bonus = draft
        .abilities
        .iter()
        .find(|(pool, _)| pool.eq_ignore_ascii_case("wu_jen_bonus_metamagic_1"));
    if let Some((_, feat)) = bonus {
        group = group.paragraph(format!("First-level bonus metamagic feat: {feat}."));
    } else if level == 1 || draft.build_history.is_some() {
        let mut feats: Vec<_> = e
            .pack()
            .entities
            .iter()
            .filter(|feat| {
                feat.type_tags
                    .iter()
                    .any(|tag| tag.eq_ignore_ascii_case("Metamagic"))
            })
            .collect();
        feats.sort_by(|a, b| a.name.cmp(&b.name));
        feats.dedup_by(|a, b| a.name.eq_ignore_ascii_case(&b.name));
        let mut opts = vec![SelectOption::new("", "Leave unselected")];
        for feat in feats {
            opts.push(SelectOption::new(&feat.id.key, &feat.name));
        }
        group = group
            .select("First-level Wu Jen bonus metamagic feat", "wu_jen_bonus_metamagic", opts)
            .paragraph("Prerequisites are checked at the actual first Wu Jen acquisition frame for history-backed characters. This choice uses the Wu Jen class bonus, not an ordinary feat slot.");
    }

    if let Some(element) = draft.wu_jen_elemental_mastery {
        group = group.paragraph(format!("Elemental Mastery: {element:?}."));
    } else if level >= 6 {
        let elem_opts = WU_JEN_ELEMENTS
            .iter()
            .map(|&(v, l)| SelectOption::new(v, l));
        group = group
            .paragraph("For a character with acquisition history, this permanent choice is recorded in the actual Wu Jen level-6 frame. Record history through that frame first.")
            .select("Wu Jen Elemental Mastery", "wu_jen_elemental_mastery", elem_opts);
    }

    if (level == 1 || draft.build_history.is_some()) && !draft.wu_jen_taboos.contains_key(&1) {
        group = group
            .input(InputSpec::new("Initial Wu Jen taboo", "wu_jen_initial_taboo", "", "text").maxlength(1000))
            .paragraph("Choose one taboo at Wu Jen level 1. With acquisition history, this records the choice in the actual first Wu Jen frame, including multiclass entry. Save it before advancing further.");
    }
    render_group(out, group);

    if !draft.wu_jen_taboos.is_empty() {
        out.push_str("<p>Acquired taboos:</p><ul>");
        for (lvl, taboo) in &draft.wu_jen_taboos {
            let _ = write!(out, "<li>Class level {lvl}: {}</li>", escape(taboo));
        }
        out.push_str("</ul>");
    }

    let secret_slots: Vec<u32> = [3, 9, 12, 15, 18]
        .into_iter()
        .filter(|slot| {
            *slot <= level
                && !draft.wu_jen_spell_secrets.contains_key(slot)
                && (draft.build_history.is_some() || *slot == level)
        })
        .collect();
    if !secret_slots.is_empty() {
        let slot_opts = secret_slots
            .into_iter()
            .map(|slot| SelectOption::new(slot.to_string(), format!("Wu Jen {slot}")));
        let mut spell_opts = vec![SelectOption::new("", "Leave unselected")];
        let mut catalog_err = None;
        match e.spell_catalog(draft, "Wu Jen") {
            Ok(spells) => {
                for spell in spells.iter().filter(|s| s.known && !s.prohibited) {
                    spell_opts.push(SelectOption::same(&spell.spell));
                }
            }
            Err(error) => catalog_err = Some(error),
        }
        let mod_opts = WU_JEN_MODS.iter().map(|&(v, l)| SelectOption::new(v, l));
        let secret_group = FieldGroup::new()
            .select("Spell Secret acquisition class level", "wu_jen_secret_level", slot_opts)
            .paragraph("History-backed choices are checked against spells known in that acquisition frame. Later spell knowledge does not qualify an earlier secret.")
            .paragraph("Choose the spell and modification for the selected acquisition slot.")
            .select("Known Wu Jen spell", "wu_jen_secret_spell", spell_opts)
            .when_some(catalog_err, |g, err| g.error_note(err.to_string()))
            .select("Permanent modification", "wu_jen_secret_modification", mod_opts)
            .input(
                InputSpec::new(
                    "Additional taboo required by this Spell Secret",
                    "wu_jen_secret_taboo",
                    "",
                    "text",
                )
                .maxlength(1000),
            );
        render_group(out, secret_group);
    }
}

fn render_advanced_learning_details(out: &mut String, draft: &CharacterDraft, e: &Engine) {
    for entry in draft.class_levels() {
        let Some(learning) = e
            .pack()
            .entities
            .iter()
            .find(|c| c.name.eq_ignore_ascii_case(&entry.class_id))
            .and_then(|c| c.metadata.class_magic.as_ref())
            .and_then(|m| m.advanced_learning.as_ref())
        else {
            continue;
        };
        DetailsSpec::new(format!("{} Advanced Learning", entry.class_id))
            .intro(format!(
                "Choose from {}. Eligible schools: {}.",
                learning.lists.join(", "),
                learning.schools.join(", ")
            ))
            .render(out, |out| {
                let mut group = FieldGroup::new();
                for level in learning.levels.iter().filter(|l| **l <= entry.level) {
                    let key = format!("{}.AdvancedLearning.{level}", entry.class_id);
                    let value = draft.choices.get(&key).map(String::as_str).unwrap_or("");
                    let permanent = entry.class_id.eq_ignore_ascii_case("Warmage")
                        && e.warmage_learning_choice_is_permanent(draft, *level);
                    group = group.input(
                        InputSpec::new(
                            format!("Class level {level}"),
                            format!("choice:{key}"),
                            value,
                            "text",
                        )
                        .readonly(permanent),
                    );
                    if permanent {
                        group = group.raw_html("<p class=\"muted\">This Advanced Learning spell is permanently added to the Warmage list.</p>");
                    }
                }
                render_group(out, group);
            });
    }
}

fn render(state: &AppState, q: &EditorQuery, flash: Option<&super::flash::FlashEntry>) -> String {
    let id = q.id.as_str();
    let pcc_hint = q.pcc.as_str();
    let include_monsters =
        crate::lens_build_forms::parse_truthy_flag(q.include_monsters.as_deref());
    let (raw_html, submitted) = match flash {
        Some(fl) => (fl.raw_html.as_str(), fl.form_fields.as_ref()),
        None => ("", None),
    };
    let mut out = super::ui::start(
        super::ui::Page::Secondary,
        id,
        "Character setup",
        "Shape the character. Keep every level and choice visible.",
        &[
            ("characters", "Your characters"),
            ("identity", "Identity & abilities"),
            ("choices", "Levels & choices"),
        ],
    );
    if let Some(fl) = flash {
        super::ui::notice_flash(&mut out, fl);
    }
    if !raw_html.is_empty() {
        out.push_str(raw_html);
    }
    render_saved_character_nav(&mut out, state);
    let env = if id.is_empty() {
        None
    } else {
        match state.repository.load(id) {
            Ok(e) => Some(e),
            Err(_) if submitted.is_some() => None,
            Err(e) => {
                super::ui::notice_form_error(&mut out, &super::forms::FormError::from(e));
                super::ui::finish(&mut out, "Open a character to continue");
                return out;
            }
        }
    };
    let draft = env
        .as_ref()
        .map(|e| e.character.clone())
        .unwrap_or_default();
    if draft.build_history.is_some() {
        let _ = write!(
            out,
            "<section><h2>Acquisition history is active</h2><p><a href=\"/build?id={}\">Edit this character on the Build page</a>. Final choices are projected from recorded acquisitions.</p></section>",
            url(id)
        );
        super::ui::finish(&mut out, "Acquisition inputs are edited in one place");
        return out;
    }
    let values = build_editor_values(state, id, pcc_hint, env.as_ref(), &draft, submitted);
    let pcc_val = values.get("pcc").map(String::as_str).unwrap_or("");
    let engine = cached_engine(state, &super::resolve_rule_path(&state.config, pcc_val));

    FormSpec::plain("/editor", vec![])
        .custom(|buf| {
            render_identity_section(
                buf,
                state,
                &values,
                engine.as_deref().ok(),
                &q.species_family,
                include_monsters,
            );
            SectionSpec::new("choices", "Character choices").render(buf, |buf| {
                buf.push_str("<p class=\"muted\">Edit your levels, feats and resources using ordinary forms. Rules are evaluated when you save.</p>");
                if let Err(error) = &engine {
                    super::ui::notice_form_error(buf, error);
                }
                super::editor_fields::render(buf, &draft, engine.as_deref().ok());
                render_group(
                    buf,
                    FieldGroup::new().hidden("revision", draft.class_play.revision.to_string()),
                );
                render_next_class_fieldset(buf, engine.as_deref().ok());
                if let Ok(e) = &engine {
                    render_creation_bonus_languages(buf, &draft, e);
                    render_wu_jen_details(buf, &draft, e);
                    render_advanced_learning_details(buf, &draft, e);
                }
                buf.push_str("<div class=\"save-bar\"><span>Save your choices and update derived values.</span><button type=\"submit\">Save &amp; evaluate</button></div>");
            });
        })
        .render_plain(&mut out);

    super::ui::finish(&mut out, "Your choices are saved when you submit");
    if let Some(fields) = submitted {
        if let Ok(restored) = serde_json::to_value(fields) {
            return super::workbench::restore_form(out, "/editor", &restored);
        }
    }
    out
}

pub(super) async fn page(
    State(state): State<AppState>,
    Query(q): Query<EditorQuery>,
) -> axum::response::Response {
    let flash = state.flash.take(q.flash);
    let id = q.id.clone();
    super::ui::render_blocking(
        super::ui::Page::Secondary,
        id,
        "Character setup",
        move || render(&state, &q, flash.as_ref()),
    )
    .await
}

fn apply_identity_and_stats(
    fields: &BTreeMap<String, String>,
    draft: &mut CharacterDraft,
) -> forms::FormResult<()> {
    let mut value =
        serde_json::to_value(&*draft).map_err(|e| forms::FormError::rule_data(e.to_string()))?;
    for key in ["id", "name", "race_id", "alignment"] {
        value[key] = serde_json::Value::String(
            fields
                .get(key)
                .ok_or_else(|| forms::FormError::invalid_field(format!("Missing {key}")))?
                .clone(),
        );
    }
    for key in ABILITIES {
        let n: i32 = fields
            .get(key)
            .ok_or_else(|| forms::FormError::invalid_field(format!("Missing {key}")))?
            .parse()
            .map_err(|_| forms::FormError::invalid_field(format!("{key} requires an integer")))?;
        if n < 1 {
            return Err(forms::FormError::invalid_field(format!(
                "{key} must be positive"
            )));
        }
        value["stats"][key] = n.into();
    }
    *draft =
        serde_json::from_value(value).map_err(|e| forms::FormError::rule_data(e.to_string()))?;
    Ok(())
}

fn apply_next_class_level(
    fields: &BTreeMap<String, String>,
    draft: &mut CharacterDraft,
    engine: &Engine,
) -> forms::FormResult<()> {
    let Some(class) = fields.get("next_class").filter(|c| !c.is_empty()) else {
        return Ok(());
    };
    engine.require_class_advancement(draft, class)?;
    let definition = engine
        .pack()
        .classes
        .get(class)
        .ok_or_else(|| forms::FormError::invalid_field("Unknown class"))?;
    let level = draft
        .advancement
        .iter()
        .flat_map(|f| &f.lanes)
        .filter(|l| l.class_id == *class)
        .map(|l| l.class_level)
        .max()
        .unwrap_or(0)
        + 1;
    if level > definition.max_level {
        return Err(forms::FormError::rejected(format!(
            "{} has only {} class levels",
            class, definition.max_level
        )));
    }
    let hp: i32 = fields
        .get("next_hp")
        .ok_or_else(|| forms::FormError::invalid_field("Missing hit die roll"))?
        .parse()
        .map_err(|_| forms::FormError::invalid_field("Invalid hit die roll"))?;
    let die: i32 = definition
        .hit_die
        .trim_start_matches('d')
        .parse()
        .map_err(|_| forms::FormError::rule_data("Hit die unavailable"))?;
    if hp < 1 || hp > die {
        return Err(forms::FormError::invalid_field(format!(
            "Hit die roll must be 1 through {die}"
        )));
    }
    let mut frame =
        pcgen_core::AdvancementFrame::single(draft.total_level() + 1, class, level, hp, 0);
    if definition.level_spellcaster_advance.contains_key(&level) {
        let track = fields
            .get("next_track")
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                forms::FormError::invalid_field(
                    "Select the casting class to advance for this prestige level",
                )
            })?;
        frame.lanes[0].advances.push(track.clone());
    }
    draft.advancement.push(frame);
    Ok(())
}

fn validate_editor_edits(
    engine: &Engine,
    previous: &CharacterDraft,
    draft: &mut CharacterDraft,
) -> forms::FormResult<()> {
    engine.require_dragon_totem_choice_edit(previous, draft)?;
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
    engine.require_spellthief_substitution_edit(previous, draft)?;
    *draft = engine.reconcile_samurai_edit(previous, draft)?;
    *draft = engine.reconcile_hexblade_edit(previous, draft)?;
    Ok(())
}

fn apply_wu_jen_and_language_choices(
    fields: &BTreeMap<String, String>,
    draft: &mut CharacterDraft,
    engine: &Engine,
) -> forms::FormResult<()> {
    let advancing = fields
        .get("next_class")
        .is_some_and(|class| !class.is_empty());
    if let Some(language) = fields
        .get("creation_bonus_language")
        .filter(|language| !language.trim().is_empty())
    {
        if advancing {
            return Err(forms::FormError::rejected(
                "Save starting bonus languages before advancing another level",
            ));
        }
        let slot = fields
            .get("creation_language_slot")
            .ok_or_else(|| forms::FormError::invalid_field("Missing bonus-language slot"))?
            .parse()
            .map_err(|_| forms::FormError::invalid_field("Invalid bonus-language slot"))?;
        let revision = draft.class_play.revision;
        *draft = engine.select_creation_bonus_language(
            draft,
            slot,
            language,
            fields.contains_key("creation_language_racial"),
            fields
                .get("creation_language_source")
                .map(String::as_str)
                .unwrap_or(""),
        )?;
        draft.class_play.revision = revision;
    }
    if let Some(spells) = fields
        .get("wu_jen_acquisition_spells")
        .filter(|spells| !spells.trim().is_empty())
    {
        if advancing {
            return Err(forms::FormError::rejected(
                "Save Wu Jen book acquisitions before advancing another level",
            ));
        }
        let selected: Vec<String> = spells
            .lines()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .collect();
        let revision = draft.class_play.revision;
        let book_level = fields
            .get("wu_jen_book_level")
            .map(|v| {
                v.parse::<u32>().map_err(|_| {
                    forms::FormError::invalid_field("Invalid Wu Jen book acquisition level")
                })
            })
            .transpose()?
            .unwrap_or(draft.level_in_class("Wu Jen"));
        *draft = engine.acquire_wu_jen_level_spells_at(
            draft,
            book_level,
            fields
                .get("wu_jen_acquisition_book")
                .map(String::as_str)
                .unwrap_or(""),
            &selected,
        )?;
        draft.class_play.revision = revision;
    }
    apply_wu_jen_secret_and_mastery_choices(fields, draft, engine, advancing)
}

fn apply_wu_jen_secret_and_mastery_choices(
    fields: &BTreeMap<String, String>,
    draft: &mut CharacterDraft,
    engine: &Engine,
    advancing: bool,
) -> forms::FormResult<()> {
    if let Some(spell) = fields
        .get("wu_jen_extra_spell")
        .filter(|spell| !spell.trim().is_empty())
    {
        if advancing {
            return Err(forms::FormError::rejected(
                "Save the extra spell secret before advancing another level",
            ));
        }
        let slot = fields
            .get("wu_jen_extra_slot")
            .ok_or_else(|| forms::FormError::invalid_field("Missing extra secret slot"))?
            .parse()
            .map_err(|_| forms::FormError::invalid_field("Invalid extra secret slot"))?;
        let modification = serde_json::from_value(serde_json::Value::String(
            fields
                .get("wu_jen_extra_modification")
                .ok_or_else(|| forms::FormError::invalid_field("Choose extra secret modification"))?
                .clone(),
        ))
        .map_err(|_| forms::FormError::invalid_field("Invalid extra secret modification"))?;
        let revision = draft.class_play.revision;
        *draft = engine.select_extra_wu_jen_spell_secret(
            draft,
            slot,
            spell,
            modification,
            fields
                .get("wu_jen_extra_taboo")
                .map(String::as_str)
                .unwrap_or(""),
        )?;
        draft.class_play.revision = revision;
    }
    if let Some(feat) = fields
        .get("wu_jen_bonus_metamagic")
        .filter(|feat| !feat.trim().is_empty())
    {
        if advancing {
            return Err(forms::FormError::rejected(
                "Save the Wu Jen bonus metamagic feat before advancing another level",
            ));
        }
        let revision = draft.class_play.revision;
        *draft = engine.select_wu_jen_bonus_metamagic(draft, feat)?;
        draft.class_play.revision = revision;
    }
    if let Some(element) = fields
        .get("wu_jen_elemental_mastery")
        .filter(|element| !element.trim().is_empty())
    {
        let element = serde_json::from_value(serde_json::Value::String(element.clone()))
            .map_err(|_| forms::FormError::invalid_field("Invalid Wu Jen elemental mastery"))?;
        let revision = draft.class_play.revision;
        *draft = engine.select_wu_jen_elemental_mastery(draft, element)?;
        draft.class_play.revision = revision;
    }
    if let Some(taboo) = fields
        .get("wu_jen_initial_taboo")
        .filter(|taboo| !taboo.trim().is_empty())
    {
        if advancing {
            return Err(forms::FormError::rejected(
                "Save the initial Wu Jen taboo before advancing another level",
            ));
        }
        let revision = draft.class_play.revision;
        *draft = engine.select_wu_jen_initial_taboo(draft, taboo)?;
        draft.class_play.revision = revision;
    }
    if let Some(spell) = fields
        .get("wu_jen_secret_spell")
        .filter(|spell| !spell.trim().is_empty())
    {
        if advancing {
            return Err(forms::FormError::rejected(
                "Save the permanent Spell Secret before advancing another level",
            ));
        }
        let modification = serde_json::from_value(serde_json::Value::String(
            fields
                .get("wu_jen_secret_modification")
                .ok_or_else(|| {
                    forms::FormError::invalid_field("Choose the Spell Secret modification")
                })?
                .clone(),
        ))
        .map_err(|_| forms::FormError::invalid_field("Invalid Spell Secret modification"))?;
        let revision = draft.class_play.revision;
        let secret_level = fields
            .get("wu_jen_secret_level")
            .map(|value| {
                value.parse::<u32>().map_err(|_| {
                    forms::FormError::invalid_field("Invalid Spell Secret acquisition class level")
                })
            })
            .transpose()?
            .unwrap_or(draft.level_in_class("Wu Jen"));
        *draft = engine.select_wu_jen_spell_secret(
            draft,
            secret_level,
            spell.trim(),
            modification,
            fields
                .get("wu_jen_secret_taboo")
                .map(String::as_str)
                .unwrap_or(""),
        )?;
        draft.class_play.revision = revision;
    }
    Ok(())
}

fn run_editor_save(
    state: &AppState,
    id: &str,
    fields: &BTreeMap<String, String>,
    preloaded: Option<&(PathBuf, Arc<Engine>)>,
) -> forms::FormResult<String> {
    if id.is_empty()
        || !id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
    {
        return Err(forms::FormError::invalid_field(
            "Use letters, digits, hyphens or underscores for the character ID",
        ));
    }
    let mut draft = match state.repository.load(id) {
        Ok(e) => e.character,
        Err(BuilderError::NotFound(_)) => CharacterDraft::default(),
        Err(error) => return Err(forms::FormError::from(error)),
    };
    let previous_character = draft.clone();
    apply_identity_and_stats(fields, &mut draft)?;
    let pcc = fields
        .get("pcc")
        .ok_or_else(|| forms::FormError::invalid_field("Missing rule database"))?;
    let resolved = super::resolve_rule_path(&state.config, pcc);
    let engine = match preloaded {
        Some((preloaded_path, preloaded_engine)) if *preloaded_path == resolved => {
            preloaded_engine.clone()
        }
        _ => cached_engine(state, &resolved)?,
    };
    let revision = fields
        .get("revision")
        .ok_or_else(|| forms::FormError::invalid_field("Missing form revision"))?
        .parse::<u64>()
        .map_err(|_| forms::FormError::invalid_field("Invalid revision"))?;
    if revision != draft.class_play.revision {
        return Err(forms::FormError::conflict(
            "The character changed since this form was opened. Reload before saving.",
        ));
    }
    if draft.build_history.is_some() {
        return Err(forms::FormError::rejected(
            "This character uses acquisition history. Edit levels and choices on the Build page.",
        ));
    }
    super::editor_fields::apply(fields, &mut draft, &engine)?;
    apply_next_class_level(fields, &mut draft, &engine)?;
    for (key, value) in fields {
        if let Some(key) = key.strip_prefix("choice:") {
            if value.trim().is_empty() {
                draft.choices.remove(key);
            } else {
                draft.choices.insert(key.into(), value.trim().into());
            }
        }
    }
    validate_editor_edits(&engine, &previous_character, &mut draft)?;
    apply_wu_jen_and_language_choices(fields, &mut draft, &engine)?;
    draft.class_play.revision = draft.class_play.revision.checked_add(1).ok_or_else(|| {
        forms::FormError::Engine(pcgen_engine::EngineError::overflow("Revision overflow"))
    })?;
    let snapshot = engine.evaluate(&draft);
    let envelope = NativeSaveEnvelope::new(
        draft,
        engine.pack().header.rules_fingerprint.clone(),
        engine.pack().header.data_ref.clone(),
    )
    .with_pcc(Some(pcc.clone()));
    crate::save_with_history(&state.repository, &envelope)?;
    Ok(if snapshot.is_available() {
        "Saved. Derived values are available in the rules workbench.".into()
    } else if snapshot.any_domain_available() {
        format!(
            "Saved inputs. Some domains reported scoped diagnostics: {}",
            snapshot.diagnostics.join("; ")
        )
    } else {
        format!(
            "Saved inputs. Derived values unavailable: {}",
            snapshot.diagnostics.join("; ")
        )
    })
}

async fn preview_editor_archetypes(
    state: AppState,
    id: String,
    fields: BTreeMap<String, String>,
    preloaded: Option<(PathBuf, Arc<Engine>)>,
) -> axum::response::Response {
    let state_for_preview = state.clone();
    let id_for_preview = id.clone();
    let joined = tokio::task::spawn_blocking(move || {
        let res = (|| -> crate::forms::FormResult<(String, String)> {
            let pcc = fields
                .get("pcc")
                .map(String::as_str)
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(super::DEFAULT_RULE_PROFILE_REL);
            let resolved = super::resolve_rule_path(&state_for_preview.config, pcc);
            let engine = match preloaded.as_ref() {
                Some((preloaded_path, preloaded_engine)) if *preloaded_path == resolved => {
                    preloaded_engine.clone()
                }
                _ => cached_engine(&state_for_preview, &resolved)?,
            };
            let mut draft = state_for_preview
                .repository
                .load(&id_for_preview)
                .map(|e| e.character)
                .unwrap_or_default();
            let mut preview_fields = fields.clone();
            preview_fields.insert("arch_mode".to_string(), "preview".to_string());
            let (msg, card_html, _) = crate::lens_build_forms::run_archetype_stack_op(
                &mut draft,
                &engine,
                &preview_fields,
            )?;
            Ok((msg, card_html))
        })();
        (res, fields)
    })
    .await;

    let entry = match joined {
        Ok((Ok((message, raw_html)), fields)) => {
            let mut fl = super::flash::FlashEntry::ok(message);
            fl.raw_html = raw_html;
            fl.form_fields = Some(fields);
            fl
        }
        Ok((Err(err), fields)) => {
            let mut fl = super::flash::FlashEntry::from_form_error("Preview failed", &err);
            fl.form_fields = Some(fields);
            fl
        }
        Err(err) => super::flash::FlashEntry::blocking_failed("Preview failed", &err),
    };
    let tok_s = state.flash.put(entry).to_string();
    super::flash::see_other(super::flash::redirect_url(
        "/editor",
        [("id", id.as_str()), ("flash", tok_s.as_str())],
    ))
}

async fn preview_editor_racial_arts(
    state: AppState,
    id: String,
    fields: BTreeMap<String, String>,
    preloaded: Option<(PathBuf, Arc<Engine>)>,
) -> axum::response::Response {
    let state_for_preview = state.clone();
    let id_for_preview = id.clone();
    let joined = tokio::task::spawn_blocking(move || {
        let res = (|| -> crate::forms::FormResult<(String, String)> {
            let pcc = fields
                .get("pcc")
                .map(String::as_str)
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(super::DEFAULT_RULE_PROFILE_REL);
            let resolved = super::resolve_rule_path(&state_for_preview.config, pcc);
            let engine = match preloaded.as_ref() {
                Some((preloaded_path, preloaded_engine)) if *preloaded_path == resolved => {
                    preloaded_engine.clone()
                }
                _ => cached_engine(&state_for_preview, &resolved)?,
            };
            let mut draft = state_for_preview
                .repository
                .load(&id_for_preview)
                .map(|e| e.character)
                .unwrap_or_default();
            if let Some(race) = fields
                .get("race_id")
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
            {
                draft.race_id = race.to_string();
            }
            let mut preview_fields = fields.clone();
            preview_fields.insert("art_mode".to_string(), "preview".to_string());
            let (msg, card_html, _) = crate::lens_build_forms::run_racial_art_stack_op(
                &mut draft,
                &engine,
                &preview_fields,
            )?;
            Ok((msg, card_html))
        })();
        (res, fields)
    })
    .await;

    let entry = match joined {
        Ok((Ok((message, raw_html)), fields)) => {
            let mut fl = super::flash::FlashEntry::ok(message);
            fl.raw_html = raw_html;
            fl.form_fields = Some(fields);
            fl
        }
        Ok((Err(err), fields)) => {
            let mut fl = super::flash::FlashEntry::from_form_error("Preview failed", &err);
            fl.form_fields = Some(fields);
            fl
        }
        Err(err) => super::flash::FlashEntry::blocking_failed("Preview failed", &err),
    };
    let tok_s = state.flash.put(entry).to_string();
    super::flash::see_other(super::flash::redirect_url(
        "/editor",
        [("id", id.as_str()), ("flash", tok_s.as_str())],
    ))
}

pub(super) async fn save(
    State(state): State<AppState>,
    Form(fields): Form<BTreeMap<String, String>>,
) -> axum::response::Response {
    let id = fields.get("id").cloned().unwrap_or_default();
    let preloaded = match fields.get("pcc").cloned() {
        Some(pcc) => super::load_rule_engine(&state, pcc).await.ok(),
        None => None,
    };
    if fields
        .get("preview_archetypes")
        .is_some_and(|v| v.trim() == "1")
    {
        return preview_editor_archetypes(state, id, fields, preloaded).await;
    }
    if fields
        .get("preview_racial_arts")
        .is_some_and(|v| v.trim() == "1")
    {
        return preview_editor_racial_arts(state, id, fields, preloaded).await;
    }
    let joined = {
        let lock = state.mutation_lock.clone();
        let _guard = lock.lock().await;
        let state_for_save = state.clone();
        let id_for_save = id.clone();
        tokio::task::spawn_blocking(move || {
            let result =
                run_editor_save(&state_for_save, &id_for_save, &fields, preloaded.as_ref());
            (result, fields)
        })
        .await
    };
    let entry = match joined {
        Ok((Ok(message), _)) => super::flash::FlashEntry::ok(message),
        Ok((Err(error), fields)) => {
            let mut fl = super::flash::FlashEntry::from_form_error("Not saved", &error);
            fl.form_fields = Some(fields);
            fl
        }
        Err(error) => super::flash::FlashEntry::blocking_failed("Not saved", &error),
    };
    let tok_s = state.flash.put(entry).to_string();
    super::flash::see_other(super::flash::redirect_url(
        "/editor",
        [("id", id.as_str()), ("flash", tok_s.as_str())],
    ))
}
