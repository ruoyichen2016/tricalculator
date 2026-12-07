//! Declarative server-rendered rows for native flat-editor inputs.
//! No JSON editing or background lookup.

use super::form_spec::{
    datalist, DetailsSpec, FieldBuilder, FieldGroup, FieldSpec, InputSpec, SelectOption,
};
use super::*;
use std::collections::BTreeMap;

fn step_input(
    label: impl Into<String>,
    name: impl Into<String>,
    value: impl Into<String>,
    kind: &str,
) -> FieldSpec {
    FieldSpec::Input(InputSpec::new(label, name, value, kind).step("any"))
}

fn render_group(out: &mut String, group: FieldGroup) {
    for field in group.fields {
        field.render(out);
    }
}

fn render_level_history(out: &mut String, d: &CharacterDraft) {
    DetailsSpec::new("Level history").render(out, |out| {
        let mut group = FieldGroup::new();
        for (i, f) in d.advancement.iter().enumerate() {
            for (j, l) in f.lanes.iter().enumerate() {
                let hp_val = l
                    .hit_points_gained
                    .map(|n| n.to_string())
                    .unwrap_or_default();
                let adv_val = l.advances.join(", ");
                group = group.fieldset(
                    format!(
                        "Character {} · {} {}",
                        f.character_level, l.class_id, l.class_level
                    ),
                    |fs| {
                        fs.field(step_input(
                            "Hit die roll",
                            format!("hp_{i}_{j}"),
                            hp_val,
                            "number",
                        ))
                        .field(step_input(
                            "Casting class advanced (comma separated if more than one)",
                            format!("advance_{i}_{j}"),
                            adv_val,
                            "text",
                        ))
                    },
                );
            }
        }
        if !d.advancement.is_empty() {
            group = group.check("Remove the last character level", "remove_last_level");
        }
        render_group(out, group);
    });
}

fn render_feats(out: &mut String, d: &CharacterDraft, engine: Option<&Engine>) {
    DetailsSpec::new("Feats and acquisition levels")
        .open(true)
        .render(out, |out| {
            out.push_str("<p class=\"muted\">Acquisition levels establish when a feat was already owned. Automatic class grants do not spend general feat slots.</p>");
            let feats: Vec<_> = d
                .abilities
                .iter()
                .filter(|(pool, _)| !pool.contains("_sudden_"))
                .collect();
            let mut pool_options = vec![SelectOption::new("FEAT", "General feat")];
            if let Some(e) = engine {
                let pools = e.evaluate(d).ability_pools;
                for (id, c) in &e.pack().ability_categories {
                    if id != "feat"
                        && !id.contains("_sudden_")
                        && (c.category.as_deref() == Some("FEAT")
                            || c.category.as_deref() == Some("Flaw"))
                        && pools.get(id).is_some_and(|n| *n > 0)
                    {
                        pool_options.push(SelectOption::new(id, &c.name));
                    }
                }
            }
            let mut group = FieldGroup::new().hidden("feat_count", feats.len().to_string());
            for (i, (pool, name)) in feats.iter().enumerate() {
                let acq = d
                    .feat_acquired_at
                    .get(name.as_str())
                    .map(u32::to_string)
                    .unwrap_or_default();
                group = group.fieldset("", |fs| {
                    fs.field(step_input("Feat", format!("feat_{i}"), name.as_str(), "text"))
                        .field(step_input("Pool", format!("pool_{i}"), pool.as_str(), "text"))
                        .field(step_input(
                            "Character level acquired",
                            format!("acquired_{i}"),
                            acq,
                            "number",
                        ))
                        .check("Remove", format!("remove_feat_{i}"))
                });
            }
            group = group.fieldset("Add a feat", |fs| {
                fs.datalist_input("Feat", "new_feat", "", "text", "feat_catalog")
                    .select("Pool", "new_pool", pool_options)
                    .field(step_input(
                        "Character level acquired",
                        "new_acquired",
                        "",
                        "number",
                    ))
            });
            render_group(out, group);
            let catalog_names: Vec<&str> = engine
                .map(|e| {
                    e.pack()
                        .abilities
                        .values()
                        .filter(|a| matches!(a.category.as_deref(), Some("FEAT" | "Flaw")))
                        .map(|a| a.name.as_str())
                        .collect()
                })
                .unwrap_or_default();
            datalist(out, "feat_catalog", catalog_names);
        });
}

fn render_sudden_replacements(out: &mut String, d: &CharacterDraft, engine: Option<&Engine>) {
    DetailsSpec::new("Class bonus feat replacements").render(out, |out| {
        let Some(e) = engine else {
            return;
        };
        let mut group = FieldGroup::new();
        let slots = match e.sudden_replacements(d) {
            Ok(slots) => slots,
            Err(error) => {
                group = group.error_note(error.to_string());
                e.pack()
                    .entities
                    .iter()
                    .flat_map(|entity| {
                        entity.metadata.class_magic.iter().flat_map(move |m| {
                            m.sudden_grants
                                .iter()
                                .filter(|g| d.level_in_class(&entity.name) >= g.level)
                                .map(move |g| {
                                    let pool = format!(
                                        "{}_sudden_{}",
                                        entity.name.to_lowercase().replace(' ', "_"),
                                        g.level
                                    );
                                    pcgen_engine::class_features::SuddenReplacement {
                                        selected: d
                                            .abilities
                                            .iter()
                                            .find(|(p, _)| p.eq_ignore_ascii_case(&pool))
                                            .map(|(_, n)| n.clone()),
                                        pool,
                                        class_id: entity.name.clone(),
                                        class_level: g.level,
                                        character_level: 0,
                                        granted_feat: g.feat.clone(),
                                        available: false,
                                    }
                                })
                        })
                    })
                    .collect()
            }
        };
        for slot in slots {
            let mut options = vec![SelectOption::new(
                "",
                if slot.available {
                    "Choose a replacement"
                } else {
                    "Automatic grant; establish prior ownership for a replacement"
                },
            )];
            for a in e.pack().abilities.values().filter(|a| {
                a.type_tags
                    .iter()
                    .any(|t| t.eq_ignore_ascii_case("Metamagic"))
                    && a.name != slot.granted_feat
            }) {
                options.push(
                    SelectOption::same(&a.name).selected(slot.selected.as_ref() == Some(&a.name)),
                );
            }
            group = group.select(
                format!(
                    "{} {}: {}",
                    slot.class_id, slot.class_level, slot.granted_feat
                ),
                format!("replacement_{}", slot.pool),
                options,
            );
        }
        render_group(out, group);
    });
}

fn render_skills_and_choices(out: &mut String, d: &CharacterDraft, engine: Option<&Engine>) {
    DetailsSpec::new("Skill ranks").render(out, |out| {
        let mut group = FieldGroup::new().hidden("skill_count", d.skills.len().to_string());
        for (i, (name, rank)) in d.skills.iter().enumerate() {
            group = group
                .hidden(format!("skill_{i}"), name)
                .field(step_input(
                    name,
                    format!("rank_{i}"),
                    rank.to_string(),
                    "number",
                ))
                .check("Remove", format!("remove_skill_{i}"));
        }
        group = group
            .field(step_input("New skill", "new_skill", "", "text"))
            .field(step_input("Ranks", "new_rank", "0", "number"));
        render_group(out, group);
    });

    DetailsSpec::new("Class and feat choices").render(out, |out| {
        let mut group = FieldGroup::new();
        if d.level_in_class("Sacred Exorcist") >= 3 {
            let cur = d.choices.get("Sacred Exorcist.ChosenFoe").map(String::as_str);
            group = group.select(
                "Chosen foe",
                "chosen_foe",
                [
                    SelectOption::new("", "Choose a foe"),
                    SelectOption::new("undead", "Undead").selected(cur == Some("undead")),
                    SelectOption::new("evil_outsider", "Evil outsiders")
                        .selected(cur == Some("evil_outsider")),
                ],
            );
        }
        let mut choices: BTreeMap<String, String> = d
            .choices
            .iter()
            .filter(|(k, _)| {
                !k.contains(".AdvancedLearning.") && k.as_str() != "Sacred Exorcist.ChosenFoe"
            })
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let mut rules = BTreeMap::new();
        if let Some(e) = engine {
            for entity in &e.pack().entities {
                if let Some(m) = &entity.metadata.class_magic {
                    for rule in m
                        .choices
                        .iter()
                        .filter(|r| d.level_in_class(&entity.name) >= r.at_level)
                    {
                        choices.entry(rule.key.clone()).or_default();
                        rules.insert(rule.key.clone(), rule);
                    }
                }
            }
        }
        group = group.hidden("choice_count", choices.len().to_string());
        for (i, (key, value)) in choices.iter().enumerate() {
            group = group.hidden(format!("choice_key_{i}"), key);
            if key == "Dragon Shaman.Totem"
                && d.level_in_class("Dragon Shaman") > 0
                && !value.trim().is_empty()
            {
                group = group
                    .hidden(format!("choice_value_{i}"), value)
                    .paragraph(format!(
                        "Totem dragon: {value}. Change an established totem through the week-long mentor ritual on the class-play page."
                    ));
            } else if let Some(rule) = rules.get(key) {
                let mut opts = vec![SelectOption::new("", "Choose an option")];
                for option in &rule.options {
                    opts.push(
                        SelectOption::new(
                            &option.value,
                            format!("{} · {}", option.value, option.alignments.join(", ")),
                        )
                        .selected(value == &option.value),
                    );
                }
                group = group.select(&rule.label, format!("choice_value_{i}"), opts);
            } else {
                group = group.field(step_input(key, format!("choice_value_{i}"), value, "text"));
            }
        }
        group = group
            .field(step_input("New choice name", "new_choice_key", "", "text"))
            .field(step_input("Selection", "new_choice_value", "", "text"));
        render_group(out, group);
    });
}

fn render_spells_equipment_and_rulings(
    out: &mut String,
    d: &CharacterDraft,
    engine: Option<&Engine>,
) {
    DetailsSpec::new("Selected spells").render(out, |out| {
        let mut group = FieldGroup::new().hidden("spell_count", d.spells.len().to_string());
        for (i, s) in d.spells.iter().enumerate() {
            group = group.fieldset(
                format!(
                    "{} · {}",
                    s.name,
                    s.class_id.as_deref().unwrap_or("Unassigned")
                ),
                |fs| {
                    fs.field(step_input(
                        "Prepared copies",
                        format!("spell_copies_{i}"),
                        s.times_memorized.to_string(),
                        "number",
                    ))
                    .check("Remove", format!("remove_spell_{i}"))
                },
            );
        }
        let default_track = d
            .class_levels()
            .into_iter()
            .find(|c| {
                engine.is_some_and(|e| {
                    e.pack()
                        .classes
                        .get(&c.class_id)
                        .is_some_and(|c| c.spellcasting_ability.is_some())
                })
            })
            .map(|c| c.class_id)
            .unwrap_or_default();
        group = group
            .field(step_input("New spell", "new_spell", "", "text"))
            .field(step_input(
                "Casting class",
                "new_spell_class",
                default_track,
                "text",
            ));
        render_group(out, group);
    });

    DetailsSpec::new("Equipment and active conditions").render(out, |out| {
        let mut group = FieldGroup::new();
        for (prefix, label, items) in [
            ("equipment", "Equipment", &d.equipment),
            ("condition", "Active condition", &d.active_states),
        ] {
            group = group.hidden(format!("{prefix}_count"), items.len().to_string());
            for (i, name) in items.iter().enumerate() {
                group = group
                    .field(step_input(label, format!("{prefix}_{i}"), name, "text"))
                    .check("Remove", format!("remove_{prefix}_{i}"));
            }
            group = group.field(step_input(
                format!("Add {label}"),
                format!("new_{prefix}"),
                "",
                "text",
            ));
        }
        render_group(out, group);
    });

    DetailsSpec::new("Air-domain effective level")
        .intro("Cleric levels apply normally. For a noncleric, RAW supplies no effective-level conversion; record the table ruling explicitly.")
        .render(out, |out| {
            let group = FieldGroup::new()
                .field(step_input(
                    "Effective Cleric level (blank: use RAW Cleric levels)",
                    "air_level",
                    d.domain_level_rulings
                        .get("Air")
                        .map(|r| r.level.to_string())
                        .unwrap_or_default(),
                    "number",
                ))
                .field(step_input(
                    "Reason for this table ruling",
                    "air_reason",
                    d.domain_level_rulings
                        .get("Air")
                        .map(|r| r.reason.as_str())
                        .unwrap_or(""),
                    "text",
                ));
            render_group(out, group);
        });

    DetailsSpec::new("Magic-domain device effective level")
        .intro("Actual active Cleric levels apply by default. An independently acquired non-Cleric Magic domain requires a source-specific effective Cleric level ruling; this does not grant Wizard spells or slots.")
        .render(out, |out| {
            let group = FieldGroup::new()
                .field(step_input(
                    "Effective Cleric level (blank: actual Cleric levels)",
                    "magic_level",
                    d.domain_level_rulings
                        .get("Magic")
                        .map(|r| r.level.to_string())
                        .unwrap_or_default(),
                    "number",
                ))
                .field(step_input(
                    "Actual source and reason for this ruling",
                    "magic_reason",
                    d.domain_level_rulings
                        .get("Magic")
                        .map(|r| r.reason.as_str())
                        .unwrap_or(""),
                    "text",
                ));
            render_group(out, group);
        });
}

fn render_fcb_and_archetypes(out: &mut String, d: &CharacterDraft, engine: Option<&Engine>) {
    DetailsSpec::new("Favored Class Bonuses (Fractional FCB)").render(out, |out| {
        if let Some(e) = engine {
            crate::lens_build_forms::render_fcb_progress_table(out, e.pack(), d);
        }
        let mut group = FieldGroup::new().hidden("fcb_count", d.fcb_choices.len().to_string());
        for (i, choice) in d.fcb_choices.iter().enumerate() {
            group = group.check(
                format!(
                    "Remove Level {} FCB: {}:{} (+{})",
                    choice.character_level,
                    choice.class_family.as_str(),
                    choice.option_id.as_str(),
                    choice.slope
                ),
                format!("remove_fcb_{i}"),
            );
        }

        let mut class_opts = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        for cls in d.class_levels() {
            let fam = pcgen_builder::normalize_class_family(&cls.class_id);
            if seen.insert(fam.as_str().to_string()) {
                class_opts.push(SelectOption::new(
                    fam.as_str(),
                    format!("{} ({})", cls.class_id, fam.as_str()),
                ));
            }
        }
        if class_opts.is_empty() {
            class_opts.push(SelectOption::new("fighter", "Fighter (fighter)"));
        }

        let slope_opts = [
            ("1", "+1"),
            ("1/2", "+1/2"),
            ("1/3", "+1/3"),
            ("1/4", "+1/4"),
            ("1/6", "+1/6"),
        ]
        .into_iter()
        .map(|(v, l)| SelectOption::new(v, l))
        .collect::<Vec<_>>();
        let target_opts = [
            ("auto", "Auto-infer from option"),
            ("channel", "StatDAG Channel"),
            ("slot", "DecisionSlot Budget"),
            ("none", "No explicit target"),
        ]
        .into_iter()
        .map(|(v, l)| SelectOption::new(v, l))
        .collect::<Vec<_>>();

        group = group.fieldset("Add per-level Favored Class Bonus", |fs| {
            fs.field(step_input(
                "Character level",
                "new_fcb_level",
                d.total_level().max(1).to_string(),
                "number",
            ))
            .select("Favored class family", "new_fcb_class_family", class_opts)
            .field(step_input(
                "Option ID (blank to skip; e.g. hp, skill_point, rogue_talent)",
                "new_fcb_option_id",
                "",
                "text",
            ))
            .select("Fractional slope", "new_fcb_slope", slope_opts)
            .select("Target kind", "new_fcb_target_kind", target_opts)
            .field(step_input(
                "Target path (optional)",
                "new_fcb_target_path",
                "",
                "text",
            ))
        });
        render_group(out, group);
    });

    DetailsSpec::new("Multi-Archetype SlotTree ⊗ Conflict Preview").render(out, |out| {
        let Some(e) = engine else {
            out.push_str("<p class=\"muted\">Load a valid rule database to preview archetype stacks.</p>");
            return;
        };
        if let Ok(previews) = pcgen_builder::preview_draft_archetypes(e.pack(), d, None, &[]) {
            for preview in &previews {
                crate::lens_build_forms::render_archetype_preview_card(out, preview);
            }
        }
        let mut class_opts = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        for cls in d.class_levels() {
            if seen.insert(cls.class_id.clone()) {
                class_opts.push(SelectOption::same(&cls.class_id));
            }
        }
        for variant in e.pack().variants.values() {
            if let Some(target) = &variant.applies_to {
                if seen.insert(target.clone()) {
                    class_opts.push(SelectOption::same(target));
                }
            }
        }
        if class_opts.is_empty() {
            class_opts.push(SelectOption::same("Fighter"));
        }
        let mut arch_opts = vec![SelectOption::new("", "(None)")];
        let mut variants: Vec<_> = e.pack().variants.values().collect();
        variants.sort_by(|a, b| a.name.cmp(&b.name));
        for variant in variants {
            let label = match &variant.applies_to {
                Some(target) => format!("{} ({})", variant.name, target),
                None => variant.name.clone(),
            };
            arch_opts.push(SelectOption::new(&variant.id, label));
        }
        let group = FieldGroup::new().fieldset("Compose Archetypes via SlotTree ⊗", |fs| {
            fs.select("Target class", "arch_class", class_opts)
                .select("Archetype #1", "archetype_1", arch_opts.clone())
                .select("Archetype #2", "archetype_2", arch_opts.clone())
                .select("Archetype #3 (optional)", "archetype_3", arch_opts)
                .check(
                    "Apply compatible archetype stack on save (conflicts always abort)",
                    "apply_archetypes_on_save",
                )
                .raw_html(
                    r#"<div class="preview-bar"><button type="submit" name="preview_archetypes" value="1">Preview archetype stack (⊗)</button></div>"#,
                )
        });
        render_group(out, group);
    });
}

fn render_ancestry_arts_and_templates(
    out: &mut String,
    d: &CharacterDraft,
    engine: Option<&Engine>,
) {
    let Some(e) = engine else {
        return;
    };
    let pack = e.pack();
    let snapshot = e.evaluate(d);

    DetailsSpec::new("Creature Body, Alternate Racial Traits (⊗) & Templates")
        .open(
            !d.racial_trait_patches.is_empty()
                || !d.templates.is_empty()
                || !d.acquired_templates.is_empty()
                || crate::lens_build_forms::find_race_ci(pack, &d.race_id)
                    .is_some_and(|r| !r.alternate_racial_traits.is_empty()),
        )
        .render(out, |out| {
            crate::lens_build_forms::render_creature_body_card(
                out,
                pack,
                d,
                snapshot.creature_body.as_ref(),
            );

            if let Some(race) = crate::lens_build_forms::find_race_ci(pack, &d.race_id) {
                if !race.alternate_racial_traits.is_empty() {
                    if let Ok(preview) = pcgen_builder::preview_racial_art_stack(
                        pack,
                        &race.id,
                        &d.racial_trait_patches,
                    ) {
                        crate::lens_build_forms::render_racial_art_preview_card(out, &preview);
                    }
                    let mut art_group =
                        FieldGroup::new().hidden("art_patches_submitted", "1");
                    art_group = art_group.fieldset("Alternate Racial Traits (PF1 SlotTree ⊗)", |mut fs| {
                        for art in &race.alternate_racial_traits {
                            let checked = d
                                .racial_trait_patches
                                .iter()
                                .any(|p| p.eq_ignore_ascii_case(&art.id));
                            let replaces: Vec<&str> = art
                                .replaces
                                .iter()
                                .map(pcgen_core::coords::SlotPath::as_str)
                                .collect();
                            let label = format!(
                                "{} — replaces [{}] · {}",
                                art.name,
                                replaces.join(", "),
                                art.summary
                            );
                            fs = fs.field(FieldSpec::Check {
                                label,
                                name: format!("art_patch_{}", art.id),
                                checked,
                                value: Some("1".to_string()),
                            });
                        }
                        fs.raw_html(
                            r#"<div class="preview-bar"><button type="submit" name="preview_racial_arts" value="1">Preview racial traits (⊗)</button></div>"#,
                        )
                    });
                    render_group(out, art_group);
                }
            }

            let (inh_opts, acq_opts) = crate::lens_build_forms::template_select_options(pack);
            let mut tmpl_group = FieldGroup::new()
                .hidden("inherited_tmpl_count", d.templates.len().to_string())
                .hidden(
                    "acquired_tmpl_count",
                    d.acquired_templates.len().to_string(),
                );
            tmpl_group = tmpl_group.fieldset("Inherited Templates (birth / creation)", |mut fs| {
                for (i, tmpl) in d.templates.iter().enumerate() {
                    fs = fs
                        .hidden(format!("inherited_tmpl_{i}"), tmpl)
                        .check(format!("Remove inherited: {tmpl}"), format!("remove_inherited_tmpl_{i}"));
                }
                fs.select("Add inherited template", "new_inherited_template", inh_opts)
            });
            tmpl_group = tmpl_group.fieldset("Acquired Templates (chronological @level)", |mut fs| {
                for (i, step) in d.acquired_templates.iter().enumerate() {
                    fs = fs
                        .hidden(format!("acquired_tmpl_id_{i}"), &step.template_id)
                        .hidden(
                            format!("acquired_tmpl_lvl_{i}"),
                            step.acquired_at_level.to_string(),
                        )
                        .check(
                            format!(
                                "Remove acquired: {} @L{}",
                                step.template_id, step.acquired_at_level
                            ),
                            format!("remove_acquired_tmpl_{i}"),
                        );
                }
                fs.select("Add acquired template", "new_acquired_template", acq_opts)
                    .field(step_input(
                        "Acquired at character level",
                        "new_acquired_level",
                        d.total_level().max(1).to_string(),
                        "number",
                    ))
            });
            render_group(out, tmpl_group);
        });
}

pub(super) fn render(out: &mut String, d: &CharacterDraft, engine: Option<&Engine>) {
    render_ancestry_arts_and_templates(out, d, engine);
    render_level_history(out, d);
    render_feats(out, d, engine);
    render_sudden_replacements(out, d, engine);
    render_skills_and_choices(out, d, engine);
    render_spells_equipment_and_rulings(out, d, engine);
    render_fcb_and_archetypes(out, d, engine);
}

fn get<'a>(f: &'a BTreeMap<String, String>, key: &str) -> crate::forms::FormResult<&'a str> {
    f.get(key)
        .map(|s| s.trim())
        .ok_or_else(|| crate::forms::FormError::invalid_field(format!("Missing form field {key}")))
}

fn count(f: &BTreeMap<String, String>, key: &str) -> crate::forms::FormResult<usize> {
    let n = get(f, key)?
        .parse::<usize>()
        .map_err(|_| crate::forms::FormError::invalid_field(format!("Invalid {key}")))?;
    if n > 5000 {
        Err(crate::forms::FormError::invalid_field("Too many form rows"))
    } else {
        Ok(n)
    }
}

fn apply_levels_and_feats(
    f: &BTreeMap<String, String>,
    d: &mut CharacterDraft,
    e: &Engine,
) -> crate::forms::FormResult<()> {
    for (i, frame) in d.advancement.iter_mut().enumerate() {
        for (j, l) in frame.lanes.iter_mut().enumerate() {
            let hp = get(f, &format!("hp_{i}_{j}"))?;
            let roll = hp.parse::<i32>().map_err(|_| {
                crate::forms::FormError::invalid_field("Hit die roll must be an integer")
            })?;
            let max = e
                .pack()
                .classes
                .get(&l.class_id)
                .ok_or_else(|| crate::forms::FormError::invalid_field("Unknown class"))?
                .hit_die
                .trim_start_matches('d')
                .parse::<i32>()
                .map_err(|_| crate::forms::FormError::rule_data("Hit die unavailable"))?;
            if !(1..=max).contains(&roll) {
                return Err(crate::forms::FormError::invalid_field(
                    "Hit die roll is outside the class die range",
                ));
            }
            l.hit_points_gained = Some(roll);
            l.advances = get(f, &format!("advance_{i}_{j}"))?
                .split(',')
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .map(str::to_string)
                .collect();
        }
    }
    if f.contains_key("remove_last_level") {
        d.advancement.pop();
    }
    d.abilities.clear();
    d.feat_acquired_at.clear();
    for i in 0..count(f, "feat_count")? {
        if f.contains_key(&format!("remove_feat_{i}")) {
            continue;
        }
        let name = get(f, &format!("feat_{i}"))?;
        let pool = get(f, &format!("pool_{i}"))?;
        d.abilities.push((pool.into(), name.into()));
        let at = get(f, &format!("acquired_{i}"))?;
        if !at.is_empty() {
            let n = at.parse::<u32>().map_err(|_| {
                crate::forms::FormError::invalid_field("Invalid feat acquisition level")
            })?;
            if n == 0 || n > d.total_level() {
                return Err(crate::forms::FormError::invalid_field(
                    "Feat acquisition must be an existing character level",
                ));
            }
            d.feat_acquired_at.insert(name.into(), n);
        }
    }
    let new = get(f, "new_feat")?;
    if !new.is_empty() {
        if !e
            .pack()
            .abilities
            .values()
            .any(|a| a.name.eq_ignore_ascii_case(new))
        {
            return Err(crate::forms::FormError::invalid_field("Unknown feat"));
        }
        let at = get(f, "new_acquired")?.parse::<u32>().map_err(|_| {
            crate::forms::FormError::invalid_field("Enter the feat's acquisition level")
        })?;
        if at == 0 || at > d.total_level() {
            return Err(crate::forms::FormError::invalid_field(
                "Feat acquisition level is outside the current history",
            ));
        }
        d.abilities.push((get(f, "new_pool")?.into(), new.into()));
        d.feat_acquired_at.insert(new.into(), at);
    }
    for (key, value) in f {
        if let Some(pool) = key.strip_prefix("replacement_") {
            if !value.trim().is_empty() {
                d.abilities.push((pool.into(), value.trim().into()));
            }
        }
    }
    Ok(())
}

fn apply_skills_and_choices(
    f: &BTreeMap<String, String>,
    d: &mut CharacterDraft,
) -> crate::forms::FormResult<()> {
    d.skills.clear();
    for i in 0..count(f, "skill_count")? {
        if f.contains_key(&format!("remove_skill_{i}")) {
            continue;
        }
        let rank = get(f, &format!("rank_{i}"))?
            .parse::<f64>()
            .map_err(|_| crate::forms::FormError::invalid_field("Invalid skill rank"))?;
        if !rank.is_finite() || rank < 0.0 {
            return Err(crate::forms::FormError::invalid_field(
                "Skill ranks must be finite and nonnegative",
            ));
        }
        d.skills.insert(get(f, &format!("skill_{i}"))?.into(), rank);
    }
    let skill = get(f, "new_skill")?;
    if !skill.is_empty() {
        let rank = get(f, "new_rank")?
            .parse::<f64>()
            .map_err(|_| crate::forms::FormError::invalid_field("Invalid new skill rank"))?;
        if !rank.is_finite() || rank < 0.0 {
            return Err(crate::forms::FormError::invalid_field("Invalid skill rank"));
        }
        d.skills.insert(skill.into(), rank);
    }
    for i in 0..count(f, "choice_count")? {
        let key = get(f, &format!("choice_key_{i}"))?;
        let val = get(f, &format!("choice_value_{i}"))?;
        if val.is_empty() {
            d.choices.remove(key);
        } else {
            d.choices.insert(key.into(), val.into());
        }
    }
    let key = get(f, "new_choice_key")?;
    if !key.is_empty() {
        d.choices
            .insert(key.into(), get(f, "new_choice_value")?.into());
    }
    if let Some(foe) = f.get("chosen_foe") {
        if !["undead", "evil_outsider"].contains(&foe.as_str()) {
            return Err(crate::forms::FormError::invalid_field(
                "Select a Chosen Foe",
            ));
        }
        d.choices
            .insert("Sacred Exorcist.ChosenFoe".into(), foe.clone());
    }
    Ok(())
}

fn apply_spells_equipment_and_rulings(
    f: &BTreeMap<String, String>,
    d: &mut CharacterDraft,
    e: &Engine,
) -> crate::forms::FormResult<()> {
    let n = count(f, "spell_count")?;
    if n != d.spells.len() {
        return Err(crate::forms::FormError::conflict(
            "Spell list changed; reload the editor",
        ));
    }
    let mut spells = vec![];
    for (i, s) in d.spells.iter().enumerate() {
        if f.contains_key(&format!("remove_spell_{i}")) {
            continue;
        }
        let mut s = s.clone();
        s.times_memorized = get(f, &format!("spell_copies_{i}"))?
            .parse()
            .map_err(|_| crate::forms::FormError::invalid_field("Invalid prepared copies"))?;
        spells.push(s);
    }
    d.spells = spells;
    let name = get(f, "new_spell")?;
    if !name.is_empty() {
        let track = get(f, "new_spell_class")?;
        let access = e
            .spell_catalog(d, track)?
            .into_iter()
            .find(|s| s.spell.eq_ignore_ascii_case(name))
            .ok_or_else(|| {
                crate::forms::FormError::invalid_field("Spell is not on the selected casting list")
            })?;
        d.spells.push(pcgen_core::character::DraftSpell {
            name: access.spell,
            level: access.level,
            class_id: Some(track.into()),
            times_memorized: 0,
            book: Some("Known Spells".into()),
        });
    }
    for prefix in ["equipment", "condition"] {
        let mut items = vec![];
        for i in 0..count(f, &format!("{prefix}_count"))? {
            if !f.contains_key(&format!("remove_{prefix}_{i}")) {
                let item = get(f, &format!("{prefix}_{i}"))?;
                if !item.is_empty() {
                    items.push(item.into());
                }
            }
        }
        let new = get(f, &format!("new_{prefix}"))?;
        if !new.is_empty() {
            items.push(new.into());
        }
        if prefix == "equipment" {
            d.equipment = items;
        } else {
            d.active_states = items;
        }
    }
    let level = get(f, "air_level")?;
    if level.is_empty() {
        d.domain_level_rulings.remove("Air");
    } else {
        let level = level
            .parse::<u32>()
            .map_err(|_| crate::forms::FormError::invalid_field("Invalid Air level"))?;
        let reason = get(f, "air_reason")?;
        if level > 10000 || reason.is_empty() {
            return Err(crate::forms::FormError::invalid_field(
                "Air ruling requires a reason and a level from 0 to 10000",
            ));
        }
        d.domain_level_rulings.insert(
            "Air".into(),
            pcgen_core::class_play::DomainLevelRuling {
                level,
                reason: reason.into(),
            },
        );
    }
    if let Some(level) = f.get("magic_level") {
        if level.trim().is_empty() {
            d.domain_level_rulings.remove("Magic");
        } else {
            let level = level.parse::<u32>().map_err(|_| {
                crate::forms::FormError::invalid_field("Invalid Magic-domain effective level")
            })?;
            let reason = get(f, "magic_reason")?;
            if level > 10000 || reason.trim().is_empty() || reason.len() > 1000 {
                return Err(crate::forms::FormError::invalid_field(
                    "Magic-domain ruling requires an actual bounded source and level from 0 to 10000",
                ));
            }
            d.domain_level_rulings.insert(
                "Magic".into(),
                pcgen_core::class_play::DomainLevelRuling {
                    level,
                    reason: reason.trim().into(),
                },
            );
        }
    }
    Ok(())
}

fn apply_fcb_and_archetypes(
    f: &BTreeMap<String, String>,
    d: &mut CharacterDraft,
    e: &Engine,
) -> crate::forms::FormResult<()> {
    if let Some(raw_count) = f.get("fcb_count") {
        let n = raw_count
            .trim()
            .parse::<usize>()
            .map_err(|_| crate::forms::FormError::invalid_field("Invalid fcb_count"))?;
        if n > 200 {
            return Err(crate::forms::FormError::invalid_field("Too many FCB rows"));
        }
        let mut kept = Vec::new();
        for (i, choice) in d.fcb_choices.iter().enumerate() {
            if i < n && f.contains_key(&format!("remove_fcb_{i}")) {
                continue;
            }
            kept.push(choice.clone());
        }
        d.fcb_choices = kept;
    }
    let has_new_fcb = f
        .get("new_fcb_option_id")
        .is_some_and(|s| !s.trim().is_empty());
    if has_new_fcb {
        let default_lvl = d.total_level().max(1);
        let choice =
            crate::lens_build_forms::parse_fcb_choice_from_form(f, "new_fcb_", default_lvl)?;
        let ctx = pcgen_builder::FcbValidationContext {
            pack: e.pack(),
            active_lens_id: d.active_lens_id.as_ref(),
            race_id: &d.race_id,
            abilities: &d.abilities,
            advancement: &d.advancement,
        };
        d.fcb_choices = pcgen_builder::validate_and_merge_fcb_choices(
            &ctx,
            &d.fcb_choices,
            &[choice],
            default_lvl,
        )?;
    }
    if f.contains_key("apply_archetypes_on_save") {
        let mut applied_fields = f.clone();
        applied_fields.insert("arch_mode".to_string(), "apply".to_string());
        let _ = crate::lens_build_forms::run_archetype_stack_op(d, e, &applied_fields)?;
    }
    pcgen_builder::validate_draft_archetypes(e.pack(), d)?;
    Ok(())
}

fn apply_editor_inherited_templates(
    f: &BTreeMap<String, String>,
    d: &mut CharacterDraft,
    pack: &pcgen_core::CompiledRulePack,
) -> crate::forms::FormResult<bool> {
    let Some(raw_count) = f.get("inherited_tmpl_count") else {
        return Ok(false);
    };
    let n = raw_count
        .trim()
        .parse::<usize>()
        .map_err(|_| crate::forms::FormError::invalid_field("Invalid inherited_tmpl_count"))?;
    if n > 200 {
        return Err(crate::forms::FormError::invalid_field(
            "Too many inherited template rows",
        ));
    }
    let mut kept = Vec::new();
    for i in 0..n {
        if f.contains_key(&format!("remove_inherited_tmpl_{i}")) {
            continue;
        }
        if let Some(name) = f
            .get(&format!("inherited_tmpl_{i}"))
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
        {
            kept.push(name.to_string());
        }
    }
    if let Some(new_tmpl) = f
        .get("new_inherited_template")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
    {
        let (tmpl_id, def) =
            crate::lens_build_forms::find_template_ci(pack, new_tmpl).ok_or_else(|| {
                crate::forms::FormError::invalid_field(format!("Unknown template `{new_tmpl}`"))
            })?;
        if def.kind != pcgen_core::domain::TemplateKind::Inherited {
            return Err(crate::forms::FormError::Engine(
                pcgen_engine::EngineError::rule_failure(format!(
                    "Template '{}' is acquired and must be scheduled under Acquired Templates",
                    def.name
                )),
            ));
        }
        if !kept
            .iter()
            .any(|existing| existing.eq_ignore_ascii_case(&tmpl_id))
        {
            kept.push(tmpl_id);
        }
    }
    d.templates = kept;
    Ok(true)
}

fn apply_editor_acquired_templates(
    f: &BTreeMap<String, String>,
    d: &mut CharacterDraft,
    pack: &pcgen_core::CompiledRulePack,
) -> crate::forms::FormResult<bool> {
    let Some(raw_count) = f.get("acquired_tmpl_count") else {
        return Ok(false);
    };
    let n = raw_count
        .trim()
        .parse::<usize>()
        .map_err(|_| crate::forms::FormError::invalid_field("Invalid acquired_tmpl_count"))?;
    if n > 200 {
        return Err(crate::forms::FormError::invalid_field(
            "Too many acquired template rows",
        ));
    }
    let mut kept = Vec::new();
    for i in 0..n {
        if f.contains_key(&format!("remove_acquired_tmpl_{i}")) {
            continue;
        }
        let Some(tmpl_id) = f
            .get(&format!("acquired_tmpl_id_{i}"))
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let lvl = f
            .get(&format!("acquired_tmpl_lvl_{i}"))
            .and_then(|s| s.trim().parse::<u32>().ok())
            .ok_or_else(|| {
                crate::forms::FormError::invalid_field("Invalid acquired template level")
            })?;
        kept.push(pcgen_core::creature_body::AcquiredTemplateStep {
            template_id: tmpl_id.to_string(),
            acquired_at_level: lvl,
        });
    }
    if let Some(new_tmpl) = f
        .get("new_acquired_template")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
    {
        let (tmpl_id, def) =
            crate::lens_build_forms::find_template_ci(pack, new_tmpl).ok_or_else(|| {
                crate::forms::FormError::invalid_field(format!("Unknown template `{new_tmpl}`"))
            })?;
        if def.kind != pcgen_core::domain::TemplateKind::Acquired {
            return Err(crate::forms::FormError::Engine(
                pcgen_engine::EngineError::rule_failure(format!(
                    "Inherited template '{}' cannot be scheduled as an acquired template",
                    def.name
                )),
            ));
        }
        let lvl = f
            .get("new_acquired_level")
            .and_then(|s| s.trim().parse::<u32>().ok())
            .unwrap_or_else(|| d.total_level().max(1));
        if lvl == 0 || lvl > d.total_level().max(1) {
            return Err(crate::forms::FormError::invalid_field(
                "Acquired template level must be between 1 and current total level",
            ));
        }
        let step = pcgen_core::creature_body::AcquiredTemplateStep {
            template_id: tmpl_id,
            acquired_at_level: lvl,
        };
        if !kept.iter().any(|existing| {
            existing.template_id.eq_ignore_ascii_case(&step.template_id)
                && existing.acquired_at_level == step.acquired_at_level
        }) {
            kept.push(step);
        }
    }
    kept.sort_by(|left, right| {
        left.acquired_at_level
            .cmp(&right.acquired_at_level)
            .then_with(|| left.template_id.cmp(&right.template_id))
    });
    d.acquired_templates = kept;
    Ok(true)
}

fn apply_ancestry_arts_and_templates(
    f: &BTreeMap<String, String>,
    d: &mut CharacterDraft,
    e: &Engine,
) -> crate::forms::FormResult<()> {
    let pack = e.pack();
    let mut touched_ancestry = false;

    if f.contains_key("art_patches_submitted") {
        touched_ancestry = true;
        let selected = crate::lens_build_forms::extract_art_patches_from_form(f);
        let preview = pcgen_builder::validate_racial_art_stack(pack, &d.race_id, &selected)
            .map_err(|err| {
                crate::forms::FormError::Engine(pcgen_engine::EngineError::rule_failure(
                    err.to_string(),
                ))
            })?;
        d.racial_trait_patches = preview
            .selected_arts
            .into_iter()
            .map(|entry| entry.id)
            .collect();
    }

    touched_ancestry |= apply_editor_inherited_templates(f, d, pack)?;
    touched_ancestry |= apply_editor_acquired_templates(f, d, pack)?;

    if touched_ancestry || !d.racial_trait_patches.is_empty() || !d.acquired_templates.is_empty() {
        pcgen_builder::validate_draft_creature_body(pack, d).map_err(|err| {
            crate::forms::FormError::Engine(pcgen_engine::EngineError::rule_failure(
                err.to_string(),
            ))
        })?;
    }
    Ok(())
}

pub(super) fn apply(
    f: &BTreeMap<String, String>,
    d: &mut CharacterDraft,
    e: &Engine,
) -> crate::forms::FormResult<()> {
    apply_levels_and_feats(f, d, e)?;
    apply_skills_and_choices(f, d)?;
    apply_spells_equipment_and_rulings(f, d, e)?;
    apply_fcb_and_archetypes(f, d, e)?;
    apply_ancestry_arts_and_templates(f, d, e)?;
    Ok(())
}
