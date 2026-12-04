//! Ordinary HTML forms; all rule evaluation remains on the server.
use super::ui::{escape, url};
use super::*;
use axum::Form;
use std::collections::BTreeMap;
use std::fmt::Write;
#[derive(Default, Deserialize)]
pub(super) struct EditorQuery {
    #[serde(default)]
    id: String,
    #[serde(default)]
    pcc: String,
    #[serde(default)]
    flash: Option<u64>,
}

fn render(
    state: &AppState,
    id: &str,
    pcc_hint: &str,
    message: &str,
    is_error: bool,
    submitted: Option<&BTreeMap<String, String>>,
) -> String {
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
    super::ui::notice(&mut out, message, is_error);
    out.push_str("<section id=\"characters\"><div class=\"section-heading\"><h2>Your characters</h2><a class=\"text-link\" href=\"/editor\">New character +</a></div><nav>");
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
    let env = if id.is_empty() {
        None
    } else {
        match state.repository.load(id) {
            Ok(e) => Some(e),
            Err(_) if submitted.is_some() => None,
            Err(e) => {
                let _ = write!(
                    out,
                    "<section class=\"error\">{}</section>",
                    escape(&e.to_string())
                );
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
        let _=write!(out,"<section><h2>Acquisition history is active</h2><p><a href=\"/build?id={}\">Edit this character on the Build page</a>. Final choices are projected from recorded acquisitions.</p></section>",url(id));
        super::ui::finish(&mut out, "Acquisition inputs are edited in one place");
        return out;
    }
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
        env.as_ref().and_then(|e| e.pcc.clone()).unwrap_or_else(|| {
            if !pcc_hint.is_empty() {
                return pcc_hint.to_string();
            }
            std::path::absolute(
                state
                    .config
                    .cohort_root
                    .join(super::DEFAULT_RULE_PROFILE_REL),
            )
            .expect("absolute rule path")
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
    for key in ["STR", "DEX", "CON", "INT", "WIS", "CHA"] {
        values.insert(key.into(), draft.stats.get(key).unwrap_or(&10).to_string());
    }
    let json = serde_json::to_value(&draft).expect("serializable draft");
    if let Some(obj) = json.as_object() {
        for (key, value) in obj {
            if !values.contains_key(key) {
                if let Ok(pretty) = serde_json::to_string_pretty(value) {
                    values.insert(key.clone(), pretty);
                }
            }
        }
    }
    if let Some(submitted) = submitted {
        values.extend(submitted.clone());
    }
    out.push_str("<form method=\"post\" action=\"/editor\"><section id=\"identity\"><h2>Identity &amp; abilities</h2><div class=\"grid\">");
    for (key, label) in [
        ("id", "Character ID"),
        ("name", "Name"),
        ("race_id", "Race"),
        ("alignment", "Alignment"),
        ("pcc", "Rule database"),
    ] {
        let list_attr = if key == "pcc" {
            " list=\"rule_databases\""
        } else {
            ""
        };
        let _ = write!(
            out,
            "<label>{label}<input name=\"{key}\" value=\"{}\"{list_attr} required></label>",
            escape(&values[key])
        );
    }
    out.push_str("</div><datalist id=\"rule_databases\">");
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
    out.push_str("</datalist><div class=\"ability-score-grid\">");
    for key in ["STR", "DEX", "CON", "INT", "WIS", "CHA"] {
        let _ = write!(
            out,
            "<label>{key}<input type=\"number\" min=\"1\" name=\"{key}\" value=\"{}\" required></label>",
            escape(&values[key])
        );
    }
    out.push_str("</div></section><section id=\"choices\"><h2>Character choices</h2><p class=\"muted\">Edit your levels, feats and resources using ordinary forms. Rules are evaluated when you save.</p>");
    let engine = cached_engine(
        state,
        &super::resolve_rule_path(&state.config, &values["pcc"]),
    );
    if let Err(error) = &engine {
        let _ = write!(out, "<p class=\"error\">{}</p>", escape(error));
    }
    super::editor_fields::render(&mut out, &draft, engine.as_deref().ok());
    let _ = write!(
        out,
        "<input type=\"hidden\" name=\"revision\" value=\"{}\">",
        draft.class_play.revision
    );
    out.push_str("<fieldset><legend>Add one class level</legend><label>Class<select name=\"next_class\"><option value=\"\">Do not add a level</option>");
    if let Ok(e) = &engine {
        for class in super::character_context::classes(e) {
            let _ = write!(
                out,
                "<option value=\"{}\">{}</option>",
                escape(&class.id),
                escape(&class.name)
            );
        }
    }
    out.push_str("</select></label><label>Hit die roll (before Constitution)<input type=\"number\" min=\"1\" name=\"next_hp\" value=\"3\"></label><label>Advance casting class (only for advancing levels)<input name=\"next_track\" value=\"\"></label></fieldset>");
    if let Ok(e) = &engine {
        if draft.total_level() == 1 || !draft.creation_bonus_languages.is_empty() {
            out.push_str("<details><summary>Starting bonus languages</summary><ul>");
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
                        (e.evaluate(&draft).stats.get("INT").copied().unwrap_or(10) - 10)
                            .div_euclid(2)
                            .max(0) as u32
                    });
                if let Some(slot) =
                    (1..=capacity).find(|slot| !draft.creation_bonus_languages.contains_key(slot))
                {
                    let _=write!(out,"<input type=\"hidden\" name=\"creation_language_slot\" value=\"{slot}\"><label>Bonus language for slot {slot}/{capacity}<select name=\"creation_bonus_language\"><option value=\"\">Leave unselected</option>");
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
                    for language in languages {
                        let _ = write!(
                            out,
                            "<option value=\"{}\">{}</option>",
                            escape(&language.id.key),
                            escape(&language.name)
                        );
                    }
                    out.push_str("</select></label><label class=\"check\"><input type=\"checkbox\" name=\"creation_language_racial\">For a race outside the core seven: confirm this language is on its racial bonus-language list</label><label>Eligibility source<input name=\"creation_language_source\" maxlength=\"1000\"></label><p>Core racial and Cleric/Druid/Wizard language options are checked automatically. A first-level Wu Jen may substitute Draconic or Giant for one existing bonus-language slot. Secret languages are excluded.</p>");
                }
            }
            out.push_str("</details>");
        }
        if draft.level_in_class("Wu Jen") > 0 {
            out.push_str("<details><summary>Wu Jen Spell Secrets</summary><p>Each spell and modification pair is permanent. Different secrets can modify the same spell. Spell Secrets do not increase spell level or slot cost.</p><ul>");
            for (level, secret) in &draft.wu_jen_spell_secrets {
                let _ = write!(
                    out,
                    "<li>Class level {level}: {} · {:?}</li>",
                    escape(&secret.spell),
                    secret.modification
                );
            }
            out.push_str("</ul>");
            let level = draft.level_in_class("Wu Jen");
            out.push_str("<details><summary>Wu Jen spellbook acquisitions</summary><ul>");
            for (acquired, record) in &draft.wu_jen_book_acquisitions {
                let _ = write!(
                    out,
                    "<li>Class level {acquired}, book {}: {}</li>",
                    escape(&record.book),
                    escape(&record.spells.join(", "))
                );
            }
            out.push_str("</ul>");
            let book_levels = (1..=level)
                .filter(|slot| {
                    !draft.wu_jen_book_acquisitions.contains_key(slot)
                        && (draft.build_history.is_some() || *slot == level)
                        && (*slot == 1 || draft.wu_jen_book_acquisitions.contains_key(&1))
                })
                .collect::<Vec<_>>();
            if !book_levels.is_empty() {
                out.push_str(
                    "<label>Free-book acquisition class level<select name=wu_jen_book_level>",
                );
                for slot in book_levels {
                    let _ = write!(out, "<option value=\"{slot}\">Wu Jen {slot}</option>");
                }
                out.push_str("</select></label><p>Historical choices use the actual acquisition frame's Intelligence and spell access. Record the initial book first. Existing current book availability is preserved.</p>");
                out.push_str("<label>Receiving spellbook<input name=\"wu_jen_acquisition_book\" maxlength=\"200\"></label><label>New spell names, one per line<textarea name=\"wu_jen_acquisition_spells\" rows=\"6\"></textarea></label><p>At first level choose three first-level spells plus your positive Intelligence bonus; cantrips are added automatically. At later levels choose two new spells you can cast. Leave blank to defer acquisition. Saving book entries does not prepare spells.</p>");
            }
            out.push_str("</details>");
            for (slot, record) in &draft.extra_wu_jen_spell_secrets {
                let _ = write!(
                    out,
                    "<p>Extra secret {slot}: {} · {:?}. Taboo: {}</p>",
                    escape(&record.secret.spell),
                    record.secret.modification,
                    escape(&record.taboo)
                );
            }
            let extra_count = e.extra_spell_secret_count(&draft).min(1000) as u32;
            if let Some(slot) =
                (1..=extra_count).find(|slot| !draft.extra_wu_jen_spell_secrets.contains_key(slot))
            {
                let _=write!(out,"<fieldset><legend>Extra Spell Secret {slot}</legend><p>History-backed choices use the actual supporting feat acquisition. Only spells known and second-level spellcasting available at that time qualify.</p><input type=\"hidden\" name=\"wu_jen_extra_slot\" value=\"{slot}\"><label>Known Wu Jen spell<select name=\"wu_jen_extra_spell\"><option value=\"\">Leave unselected</option>");
                if let Ok(spells) = e.spell_catalog(&draft, "Wu Jen") {
                    for spell in spells
                        .iter()
                        .filter(|spell| spell.known && !spell.prohibited)
                    {
                        let _ = write!(
                            out,
                            "<option value=\"{}\">{}</option>",
                            escape(&spell.spell),
                            escape(&spell.spell)
                        );
                    }
                }
                out.push_str("</select></label><label>Permanent modification<select name=\"wu_jen_extra_modification\"><option value=\"enlarge\">Enlarge Spell</option><option value=\"extend\">Extend Spell</option><option value=\"still\">Still Spell</option><option value=\"silent\">Silent Spell</option></select></label><label>Additional taboo<input name=\"wu_jen_extra_taboo\" maxlength=\"1000\"></label></fieldset>");
            }
            let bonus = draft
                .abilities
                .iter()
                .find(|(pool, _)| pool.eq_ignore_ascii_case("wu_jen_bonus_metamagic_1"));
            if let Some((_, feat)) = bonus {
                let _ = write!(
                    out,
                    "<p>First-level bonus metamagic feat: {}.</p>",
                    escape(feat)
                );
            } else if level == 1 || draft.build_history.is_some() {
                out.push_str("<label>First-level Wu Jen bonus metamagic feat<select name=\"wu_jen_bonus_metamagic\"><option value=\"\">Leave unselected</option>");
                let mut feats = e
                    .pack()
                    .entities
                    .iter()
                    .filter(|feat| {
                        feat.type_tags
                            .iter()
                            .any(|tag| tag.eq_ignore_ascii_case("Metamagic"))
                    })
                    .collect::<Vec<_>>();
                feats.sort_by(|a, b| a.name.cmp(&b.name));
                feats.dedup_by(|a, b| a.name.eq_ignore_ascii_case(&b.name));
                for feat in feats {
                    let _ = write!(
                        out,
                        "<option value=\"{}\">{}</option>",
                        escape(&feat.id.key),
                        escape(&feat.name)
                    );
                }
                out.push_str("</select></label><p>Prerequisites are checked at the actual first Wu Jen acquisition frame for history-backed characters. This choice uses the Wu Jen class bonus, not an ordinary feat slot.</p>");
            }
            if let Some(element) = draft.wu_jen_elemental_mastery {
                let _ = write!(out, "<p>Elemental Mastery: {:?}.</p>", element);
            } else if level >= 6 {
                out.push_str("<p>For a character with acquisition history, this permanent choice is recorded in the actual Wu Jen level-6 frame. Record history through that frame first.</p><label>Wu Jen Elemental Mastery<select name=\"wu_jen_elemental_mastery\"><option value=\"\">Leave unselected</option><option value=\"earth\">Earth</option><option value=\"fire\">Fire</option><option value=\"metal\">Metal</option><option value=\"water\">Water</option><option value=\"wood\">Wood</option></select></label>");
            }
            if (level == 1 || draft.build_history.is_some())
                && !draft.wu_jen_taboos.contains_key(&1)
            {
                out.push_str("<label>Initial Wu Jen taboo<input name=\"wu_jen_initial_taboo\" maxlength=\"1000\"></label><p>Choose one taboo at Wu Jen level 1. With acquisition history, this records the choice in the actual first Wu Jen frame, including multiclass entry. Save it before advancing further.</p>");
            }
            if !draft.wu_jen_taboos.is_empty() {
                out.push_str("<p>Acquired taboos:</p><ul>");
                for (level, taboo) in &draft.wu_jen_taboos {
                    let _ = write!(out, "<li>Class level {level}: {}</li>", escape(taboo));
                }
                out.push_str("</ul>");
            }
            let secret_slots = [3, 9, 12, 15, 18]
                .into_iter()
                .filter(|slot| {
                    *slot <= level
                        && !draft.wu_jen_spell_secrets.contains_key(slot)
                        && (draft.build_history.is_some() || *slot == level)
                })
                .collect::<Vec<_>>();
            if !secret_slots.is_empty() {
                out.push_str(
                    "<label>Spell Secret acquisition class level<select name=wu_jen_secret_level>",
                );
                for slot in secret_slots {
                    let _ = write!(out, "<option value=\"{slot}\">Wu Jen {slot}</option>");
                }
                out.push_str("</select></label><p>History-backed choices are checked against spells known in that acquisition frame. Later spell knowledge does not qualify an earlier secret.</p>");
                let _=write!(out,"<p>Choose the spell and modification for the selected acquisition slot.</p><label>Known Wu Jen spell<select name=\"wu_jen_secret_spell\"><option value=\"\">Leave unselected</option>");
                match e.spell_catalog(&draft, "Wu Jen") {
                    Ok(spells) => {
                        for spell in spells
                            .iter()
                            .filter(|spell| spell.known && !spell.prohibited)
                        {
                            let _ = write!(
                                out,
                                "<option value=\"{}\">{}</option>",
                                escape(&spell.spell),
                                escape(&spell.spell)
                            );
                        }
                    }
                    Err(error) => {
                        let _ = write!(out, "<option disabled>{}</option>", escape(&error));
                    }
                }
                out.push_str("</select></label><label>Permanent modification<select name=\"wu_jen_secret_modification\"><option value=\"enlarge\">Enlarge Spell</option><option value=\"extend\">Extend Spell</option><option value=\"still\">Still Spell</option><option value=\"silent\">Silent Spell</option></select></label>");
                out.push_str("<label>Additional taboo required by this Spell Secret<input name=\"wu_jen_secret_taboo\" maxlength=\"1000\"></label>");
            }
            out.push_str("</details>");
        }
        for entry in draft.class_levels() {
            if let Some(m) = e
                .pack()
                .entities
                .iter()
                .find(|c| c.name.eq_ignore_ascii_case(&entry.class_id))
                .and_then(|c| c.metadata.class_magic.as_ref())
            {
                if let Some(learning) = &m.advanced_learning {
                    let _=write!(out,"<details><summary>{} Advanced Learning</summary><p>Choose from {}. Eligible schools: {}.</p>",escape(&entry.class_id),escape(&learning.lists.join(", ")),escape(&learning.schools.join(", ")));
                    for level in learning.levels.iter().filter(|l| **l <= entry.level) {
                        let key = format!("{}.AdvancedLearning.{level}", entry.class_id);
                        let value = draft.choices.get(&key).map(String::as_str).unwrap_or("");
                        let permanent = entry.class_id.eq_ignore_ascii_case("Warmage")
                            && e.warmage_learning_choice_is_permanent(&draft, *level);
                        let _=write!(out,"<label>Class level {level}<input name=\"choice:{}\" value=\"{}\"{}></label>",escape(&key),escape(value),if permanent {" readonly"} else {""});
                        if permanent {
                            out.push_str("<p class=\"muted\">This Advanced Learning spell is permanently added to the Warmage list.</p>");
                        }
                    }
                    out.push_str("</details>");
                }
            }
        }
    }
    out.push_str("<div class=\"save-bar\"><span>Save your choices and update derived values.</span><button type=\"submit\">Save &amp; evaluate</button></div></section></form>");
    super::ui::finish(&mut out, "Your choices are saved when you submit");
    if let Some(fields) = submitted {
        super::workbench::restore_form(
            out,
            "/editor",
            &serde_json::to_value(fields).expect("form values"),
        )
    } else {
        out
    }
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
        move || {
            let (msg, is_err, submitted) = match &flash {
                Some(fl) => (fl.message.as_str(), fl.is_error, fl.form_fields.as_ref()),
                None => ("", false, None),
            };
            render(&state, &q.id, &q.pcc, msg, is_err, submitted)
        },
    )
    .await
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
    let joined = {
        let lock = state.mutation_lock.clone();
        let _guard = lock.lock().await;
        let state_for_save = state.clone();
        let id_for_save = id.clone();
        tokio::task::spawn_blocking(move || {
            let result = (|| -> Result<String, String> {
                if id_for_save.is_empty()
                    || !id_for_save
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
                {
                    return Err(
                        "Use letters, digits, hyphens or underscores for the character ID".into(),
                    );
                }
                let mut draft = match state_for_save.repository.load(&id_for_save) {
                    Ok(e) => e.character,
                    Err(BuilderError::NotFound(_)) => CharacterDraft::default(),
                    Err(error) => return Err(error.to_string()),
                };
                let previous_character = draft.clone();
                let mut value = serde_json::to_value(&draft).map_err(|e| e.to_string())?;
                for key in ["id", "name", "race_id", "alignment"] {
                    value[key] = serde_json::Value::String(
                        fields.get(key).ok_or(format!("Missing {key}"))?.clone(),
                    );
                }
                for key in ["STR", "DEX", "CON", "INT", "WIS", "CHA"] {
                    let n: i32 = fields
                        .get(key)
                        .ok_or(format!("Missing {key}"))?
                        .parse()
                        .map_err(|_| format!("{key} requires an integer"))?;
                    if n < 1 {
                        return Err(format!("{key} must be positive"));
                    }
                    value["stats"][key] = n.into();
                }
                draft = serde_json::from_value(value).map_err(|e| e.to_string())?;
                let pcc = fields.get("pcc").ok_or("Missing rule database")?;
                let resolved = super::resolve_rule_path(&state_for_save.config, pcc);
                let engine = match &preloaded {
                    Some((preloaded_path, preloaded_engine)) if *preloaded_path == resolved => {
                        preloaded_engine.clone()
                    }
                    _ => cached_engine(&state_for_save, &resolved)?,
                };
                let revision = fields
                    .get("revision")
                    .ok_or("Missing form revision")?
                    .parse::<u64>()
                    .map_err(|_| "Invalid revision")?;
                if revision != draft.class_play.revision {
                    return Err(
                        "The character changed since this form was opened. Reload before saving."
                            .into(),
                    );
                }
                if draft.build_history.is_some() {
                    return Err("This character uses acquisition history. Edit levels and choices on the Build page.".into());
                }
                super::editor_fields::apply(&fields, &mut draft, &engine)?;

        if let Some(class) = fields.get("next_class").filter(|c| !c.is_empty()) {
            engine.require_class_advancement(&draft, class)?;
            let definition = engine.pack().classes.get(class).ok_or("Unknown class")?;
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
                return Err(format!(
                    "{} has only {} class levels",
                    class, definition.max_level
                ));
            }
            let hp: i32 = fields
                .get("next_hp")
                .ok_or("Missing hit die roll")?
                .parse()
                .map_err(|_| "Invalid hit die roll")?;
            let die: i32 = definition
                .hit_die
                .trim_start_matches('d')
                .parse()
                .map_err(|_| "Hit die unavailable")?;
            if hp < 1 || hp > die {
                return Err(format!("Hit die roll must be 1 through {die}"));
            }
            let mut frame =
                pcgen_core::AdvancementFrame::single(draft.total_level() + 1, class, level, hp, 0);
            if definition.level_spellcaster_advance.contains_key(&level) {
                let track = fields
                    .get("next_track")
                    .filter(|s| !s.is_empty())
                    .ok_or("Select the casting class to advance for this prestige level")?;
                frame.lanes[0].advances.push(track.clone());
            }
            draft.advancement.push(frame);
        }
        for (key, value) in &fields {
            if let Some(key) = key.strip_prefix("choice:") {
                if value.trim().is_empty() {
                    draft.choices.remove(key);
                } else {
                    draft.choices.insert(key.into(), value.trim().into());
                }
            }
        }
        engine.require_dragon_totem_choice_edit(&previous_character, &draft)?;
        engine.require_beguiler_learning_choice_edit(&previous_character, &draft)?;
        engine.require_warmage_learning_choice_edit(&previous_character, &draft)?;
        engine.require_warlock_energy_choice_edit(&previous_character, &draft)?;
        engine.require_favored_soul_choice_edit(&previous_character, &draft)?;
        engine.require_warlock_imbue_history_edit(&previous_character, &draft)?;
        engine.require_scout_battle_baseline_edit(&previous_character, &draft)?;
        engine.require_lurk_augment_edit(&previous_character, &draft)?;
        engine.require_warmage_sudden_choice_edit(&previous_character, &draft)?;
        engine.require_wu_jen_secret_choice_edit(&previous_character, &draft)?;
        engine.require_divine_mind_patron_edit(&previous_character, &draft)?;
        engine.require_cleric_faith_edit(&previous_character, &draft)?;
        engine.require_ardent_acquisition_edit(&previous_character, &draft)?;
        engine.require_magic_skill_reconciliation_edit(&previous_character, &draft)?;
        engine.require_pain_mantle_edit(&previous_character, &draft)?;
        engine.require_fate_mantle_edit(&previous_character, &draft)?;
        engine.require_loyal_death_edit(&previous_character, &draft)?;
        engine.require_draconic_adaptation_history_edit(&previous_character, &draft)?;
        engine.require_trap_weapon_history_edit(&previous_character, &draft)?;
        engine.require_woodland_movement_edit(&previous_character, &draft)?;
        engine.require_core_ranger_style_edit(&previous_character, &draft)?;
        engine.require_skill_mastery_edit(&previous_character, &draft)?;
        engine.require_literacy_skill_edit(&previous_character, &draft)?;
        engine.require_wild_empathy_history_edit(&previous_character, &draft)?;
        engine.require_turning_focus_history_edit(&previous_character, &draft)?;
        engine.require_core_spontaneous_history_edit(&previous_character, &draft)?;
        engine.require_wizard_book_history_edit(&previous_character, &draft)?;
        engine.require_ability_recovery_edit(&previous_character, &draft)?;
        engine.require_magical_type_precedence_edit(&previous_character, &draft)?;
        engine.require_bard_suggestion_history_edit(&previous_character, &draft)?;
        engine.require_spellthief_substitution_edit(&previous_character, &draft)?;
        draft = engine.reconcile_samurai_edit(&previous_character, &draft)?;
        draft = engine.reconcile_hexblade_edit(&previous_character, &draft)?;
        if let Some(language) = fields
            .get("creation_bonus_language")
            .filter(|language| !language.trim().is_empty())
        {
            if fields
                .get("next_class")
                .is_some_and(|class| !class.is_empty())
            {
                return Err("Save starting bonus languages before advancing another level".into());
            }
            let slot = fields
                .get("creation_language_slot")
                .ok_or("Missing bonus-language slot")?
                .parse()
                .map_err(|_| "Invalid bonus-language slot")?;
            let revision = draft.class_play.revision;
            draft = engine.select_creation_bonus_language(
                &draft,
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
            if fields
                .get("next_class")
                .is_some_and(|class| !class.is_empty())
            {
                return Err("Save Wu Jen book acquisitions before advancing another level".into());
            }
            let selected = spells
                .lines()
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .map(str::to_owned)
                .collect::<Vec<_>>();
            let revision = draft.class_play.revision;
            let book_level = fields
                .get("wu_jen_book_level")
                .map(|value| {
                    value
                        .parse::<u32>()
                        .map_err(|_| "Invalid Wu Jen book acquisition level")
                })
                .transpose()?
                .unwrap_or(draft.level_in_class("Wu Jen"));
            draft = engine.acquire_wu_jen_level_spells_at(
                &draft,
                book_level,
                fields
                    .get("wu_jen_acquisition_book")
                    .map(String::as_str)
                    .unwrap_or(""),
                &selected,
            )?;
            draft.class_play.revision = revision;
        }
        if let Some(spell) = fields
            .get("wu_jen_extra_spell")
            .filter(|spell| !spell.trim().is_empty())
        {
            if fields
                .get("next_class")
                .is_some_and(|class| !class.is_empty())
            {
                return Err("Save the extra spell secret before advancing another level".into());
            }
            let slot = fields
                .get("wu_jen_extra_slot")
                .ok_or("Missing extra secret slot")?
                .parse()
                .map_err(|_| "Invalid extra secret slot")?;
            let modification = serde_json::from_value(serde_json::Value::String(
                fields
                    .get("wu_jen_extra_modification")
                    .ok_or("Choose extra secret modification")?
                    .clone(),
            ))
            .map_err(|_| "Invalid extra secret modification")?;
            let revision = draft.class_play.revision;
            draft = engine.select_extra_wu_jen_spell_secret(
                &draft,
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
            if fields
                .get("next_class")
                .is_some_and(|class| !class.is_empty())
            {
                return Err(
                    "Save the Wu Jen bonus metamagic feat before advancing another level".into(),
                );
            }
            let revision = draft.class_play.revision;
            draft = engine.select_wu_jen_bonus_metamagic(&draft, feat)?;
            draft.class_play.revision = revision;
        }
        if let Some(element) = fields
            .get("wu_jen_elemental_mastery")
            .filter(|element| !element.trim().is_empty())
        {
            let element = serde_json::from_value(serde_json::Value::String(element.clone()))
                .map_err(|_| "Invalid Wu Jen elemental mastery")?;
            let revision = draft.class_play.revision;
            draft = engine.select_wu_jen_elemental_mastery(&draft, element)?;
            draft.class_play.revision = revision;
        }
        if let Some(taboo) = fields
            .get("wu_jen_initial_taboo")
            .filter(|taboo| !taboo.trim().is_empty())
        {
            if fields
                .get("next_class")
                .is_some_and(|class| !class.is_empty())
            {
                return Err("Save the initial Wu Jen taboo before advancing another level".into());
            }
            let revision = draft.class_play.revision;
            draft = engine.select_wu_jen_initial_taboo(&draft, taboo)?;
            draft.class_play.revision = revision;
        }
        if let Some(spell) = fields
            .get("wu_jen_secret_spell")
            .filter(|spell| !spell.trim().is_empty())
        {
            if fields
                .get("next_class")
                .is_some_and(|class| !class.is_empty())
            {
                return Err(
                    "Save the permanent Spell Secret before advancing another level".into(),
                );
            }
            let modification = serde_json::from_value(serde_json::Value::String(
                fields
                    .get("wu_jen_secret_modification")
                    .ok_or("Choose the Spell Secret modification")?
                    .clone(),
            ))
            .map_err(|_| "Invalid Spell Secret modification")?;
            let revision = draft.class_play.revision;
            let secret_level = fields
                .get("wu_jen_secret_level")
                .map(|value| {
                    value
                        .parse::<u32>()
                        .map_err(|_| "Invalid Spell Secret acquisition class level")
                })
                .transpose()?
                .unwrap_or(draft.level_in_class("Wu Jen"));
            draft = engine.select_wu_jen_spell_secret(
                &draft,
                secret_level,
                spell.trim(),
                modification,
                fields
                    .get("wu_jen_secret_taboo")
                    .map(String::as_str)
                    .unwrap_or(""),
            )?;
            // This enclosing save owns the revision increment.
            draft.class_play.revision = revision;
        }
        draft.class_play.revision = draft
            .class_play
            .revision
            .checked_add(1)
            .ok_or("Revision overflow")?;
        let snapshot = engine.evaluate(&draft);
        let envelope = NativeSaveEnvelope::new(
            draft,
            engine.pack().header.rules_fingerprint.clone(),
            engine.pack().header.data_ref.clone(),
        )
        .with_pcc(Some(pcc.clone()));
        state_for_save
            .repository
            .replace_current(&envelope)
            .map_err(|e| e.to_string())?;
        Ok(if snapshot.is_available() {
            "Saved. Derived values are available in the rules workbench.".into()
        } else {
            format!(
                "Saved inputs. Derived values unavailable: {}",
                snapshot.diagnostics.join("; ")
            )
        })
            })();
            (result, fields)
        })
        .await
    };
    let entry = match joined {
        Ok((Ok(message), _)) => super::flash::FlashEntry {
            message,
            is_error: false,
            ..Default::default()
        },
        Ok((Err(error), fields)) => super::flash::FlashEntry {
            message: format!("Not saved: {error}"),
            is_error: true,
            form_fields: Some(fields),
            ..Default::default()
        },
        Err(error) => super::flash::FlashEntry {
            message: format!("Not saved: blocking task failed: {error}"),
            is_error: true,
            ..Default::default()
        },
    };
    let tok_s = state.flash.put(entry).to_string();
    super::flash::see_other(super::flash::redirect_url(
        "/editor",
        [("id", id.as_str()), ("flash", tok_s.as_str())],
    ))
}
