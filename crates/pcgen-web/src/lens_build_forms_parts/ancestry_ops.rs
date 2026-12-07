use super::ancestry_species::{
    build_race_family_select_groups, render_creature_body_card, render_racial_art_preview_card,
    render_species_family_filter_bar,
};
use crate::form_spec::{DetailsSpec, FieldBuilder, FieldSpec, FormSpec, SectionSpec, SelectOption};
use crate::forms::{FormError, FormResult};
use crate::ui::escape;
use crate::{CharacterDraft, Engine};
use pcgen_builder::{preview_racial_art_stack, validate_draft_creature_body};
use pcgen_core::coords::SlotPath;
use pcgen_core::creature_body::AcquiredTemplateStep;
use pcgen_core::domain::{RaceDefinition, TemplateKind};
use pcgen_core::CompiledRulePack;
use pcgen_engine::EngineError;
use std::collections::BTreeMap;
use std::fmt::Write;

/// Collect selected `art_patch_<id>` checkbox IDs from submitted form fields.
pub(crate) fn extract_art_patches_from_form(f: &BTreeMap<String, String>) -> Vec<String> {
    let mut selected = Vec::new();
    for (key, value) in f {
        if let Some(art_id) = key.strip_prefix("art_patch_") {
            if !art_id.trim().is_empty() && !value.trim().is_empty() {
                selected.push(art_id.trim().to_string());
            }
        }
    }
    selected
}

/// Evaluate a racial ART stack request (`preview` or `apply`), returning
/// `(message, raw_html_card, mutated)` without mutating on preview or conflict.
pub(crate) fn run_racial_art_stack_op(
    draft: &mut CharacterDraft,
    engine: &Engine,
    f: &BTreeMap<String, String>,
) -> FormResult<(String, String, bool)> {
    let selected = extract_art_patches_from_form(f);
    let preview = preview_racial_art_stack(engine.pack(), &draft.race_id, &selected)
        .map_err(|err| FormError::Engine(EngineError::rule_failure(err.to_string())))?;

    let mut card_html = String::new();
    render_racial_art_preview_card(&mut card_html, &preview);

    let mode = f.get("art_mode").map(|s| s.trim()).unwrap_or("preview");
    if mode == "apply" {
        if !preview.compatible {
            let detail = preview
                .conflicts
                .iter()
                .map(|c| format!("{}: {} [{}]", c.path, c.reason, c.arts.join(", ")))
                .collect::<Vec<_>>()
                .join("; ");
            return Err(FormError::Engine(EngineError::rule_failure(format!(
                "Racial ART conflict on {}: {detail}",
                preview.race_name
            ))));
        }
        draft.racial_trait_patches = preview
            .selected_arts
            .iter()
            .map(|entry| entry.id.clone())
            .collect();
        validate_draft_creature_body(engine.pack(), draft)
            .map_err(|err| FormError::Engine(EngineError::rule_failure(err.to_string())))?;
        let msg = if preview.selected_arts.is_empty() {
            format!("Cleared Alternate Racial Traits on {}.", preview.race_name)
        } else {
            format!(
                "Applied Alternate Racial Traits on {}: {} (⊗ compatible).",
                preview.race_name,
                preview.stack_expression()
            )
        };
        return Ok((msg, card_html, true));
    }

    let msg = if preview.compatible {
        if preview.selected_arts.is_empty() {
            format!(
                "Preview only: {} base racial traits active (no ARTs selected).",
                preview.race_name
            )
        } else {
            format!(
                "Preview only: {} on {} is compatible (⊗, {} slot(s) replaced).",
                preview.stack_expression(),
                preview.race_name,
                preview.replaced_slots.len()
            )
        }
    } else {
        let first = preview
            .conflicts
            .first()
            .map(|c| format!("collision at {} ({})", c.path, c.arts.join(", ")))
            .unwrap_or_else(|| "slot conflict detected".to_string());
        format!(
            "Preview only — Racial SlotTree ⊗ conflict on {}: {first}. Character was not mutated.",
            preview.race_name
        )
    };
    Ok((msg, card_html, false))
}

/// Apply an ancestry / template mutation on `/build`, validating the unified
/// `CreatureBody` pipeline before persisting.
pub(crate) fn apply_ancestry_op(
    draft: &mut CharacterDraft,
    engine: &Engine,
    op: &str,
    f: &BTreeMap<String, String>,
) -> FormResult<String> {
    let pack = engine.pack();
    match op {
        "set_race" => {
            let raw_race = f
                .get("race_id")
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .ok_or_else(|| FormError::invalid_field("Missing race_id"))?;
            let race = find_race_ci(pack, raw_race)
                .ok_or_else(|| FormError::invalid_field(format!("Unknown race `{raw_race}`")))?;
            let changed = !draft.race_id.eq_ignore_ascii_case(&race.id);
            draft.race_id = race.id.clone();
            if changed {
                draft.racial_trait_patches.retain(|patch_id| {
                    race.alternate_racial_traits
                        .iter()
                        .any(|art| art.id.eq_ignore_ascii_case(patch_id))
                });
            }
            validate_draft_creature_body(pack, draft)
                .map_err(|err| FormError::Engine(EngineError::rule_failure(err.to_string())))?;
            Ok(format!("Updated ancestry race to {}.", race.display_name))
        }
        "add_inherited_template" => {
            let raw_tmpl = f
                .get("inherited_template_id")
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .ok_or_else(|| FormError::invalid_field("Select an inherited template to add"))?;
            let (tmpl_id, tmpl) = find_template_ci(pack, raw_tmpl).ok_or_else(|| {
                FormError::invalid_field(format!("Unknown template `{raw_tmpl}`"))
            })?;
            if tmpl.kind != TemplateKind::Inherited {
                return Err(FormError::Engine(EngineError::rule_failure(format!(
                    "Template '{}' is an acquired template; add it in the Acquired Templates section instead.",
                    tmpl.name
                ))));
            }
            if !draft
                .templates
                .iter()
                .any(|existing| existing.eq_ignore_ascii_case(&tmpl_id))
            {
                draft.templates.push(tmpl_id.clone());
            }
            validate_draft_creature_body(pack, draft)
                .map_err(|err| FormError::Engine(EngineError::rule_failure(err.to_string())))?;
            Ok(format!("Added inherited template {}.", tmpl.name))
        }
        "remove_inherited_template" => {
            let raw_tmpl = f
                .get("template_id")
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .ok_or_else(|| FormError::invalid_field("Missing template_id"))?;
            draft
                .templates
                .retain(|existing| !existing.eq_ignore_ascii_case(raw_tmpl));
            validate_draft_creature_body(pack, draft)
                .map_err(|err| FormError::Engine(EngineError::rule_failure(err.to_string())))?;
            Ok(format!("Removed inherited template {raw_tmpl}."))
        }
        "add_acquired_template" => {
            let raw_tmpl = f
                .get("acquired_template_id")
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .ok_or_else(|| FormError::invalid_field("Select an acquired template to add"))?;
            let acquired_at_level = f
                .get("acquired_at_level")
                .and_then(|s| s.trim().parse::<u32>().ok())
                .ok_or_else(|| {
                    FormError::invalid_field("Enter a positive character level for acquisition")
                })?;
            let max_level = draft.total_level().max(1);
            if acquired_at_level == 0 || acquired_at_level > max_level {
                return Err(FormError::invalid_field(format!(
                    "Acquisition level must be between 1 and {max_level}"
                )));
            }
            let (tmpl_id, tmpl) = find_template_ci(pack, raw_tmpl).ok_or_else(|| {
                FormError::invalid_field(format!("Unknown template `{raw_tmpl}`"))
            })?;
            if tmpl.kind != TemplateKind::Acquired {
                return Err(FormError::Engine(EngineError::rule_failure(format!(
                    "Inherited template '{}' cannot be scheduled as an acquired template at level {acquired_at_level}.",
                    tmpl.name
                ))));
            }
            let step = AcquiredTemplateStep {
                template_id: tmpl_id.clone(),
                acquired_at_level,
            };
            if !draft.acquired_templates.iter().any(|existing| {
                existing.template_id.eq_ignore_ascii_case(&step.template_id)
                    && existing.acquired_at_level == step.acquired_at_level
            }) {
                draft.acquired_templates.push(step);
            }
            draft.acquired_templates.sort_by(|left, right| {
                left.acquired_at_level
                    .cmp(&right.acquired_at_level)
                    .then_with(|| left.template_id.cmp(&right.template_id))
            });
            validate_draft_creature_body(pack, draft)
                .map_err(|err| FormError::Engine(EngineError::rule_failure(err.to_string())))?;
            Ok(format!(
                "Added acquired template {} @L{acquired_at_level}.",
                tmpl.name
            ))
        }
        "remove_acquired_template" => {
            let raw_tmpl = f
                .get("template_id")
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .ok_or_else(|| FormError::invalid_field("Missing template_id"))?;
            let at_level = f
                .get("acquired_at_level")
                .and_then(|s| s.trim().parse::<u32>().ok());
            draft.acquired_templates.retain(|step| {
                !(step.template_id.eq_ignore_ascii_case(raw_tmpl)
                    && at_level.is_none_or(|lvl| step.acquired_at_level == lvl))
            });
            validate_draft_creature_body(pack, draft)
                .map_err(|err| FormError::Engine(EngineError::rule_failure(err.to_string())))?;
            Ok(format!("Removed acquired template {raw_tmpl}."))
        }
        other => Err(FormError::invalid_field(format!(
            "Unsupported ancestry op `{other}`"
        ))),
    }
}

/// Partition pack templates into deterministic sorted `(inherited, acquired)` option vectors.
pub(crate) fn template_select_options(
    pack: &CompiledRulePack,
) -> (Vec<SelectOption>, Vec<SelectOption>) {
    let mut inherited: Vec<_> = pack
        .templates
        .iter()
        .filter(|(_, t)| t.kind == TemplateKind::Inherited)
        .collect();
    inherited.sort_by(|a, b| a.1.name.cmp(&b.1.name));
    let mut acquired: Vec<_> = pack
        .templates
        .iter()
        .filter(|(_, t)| t.kind == TemplateKind::Acquired)
        .collect();
    acquired.sort_by(|a, b| a.1.name.cmp(&b.1.name));

    let mut inh_opts = vec![SelectOption::new("", "(Select inherited template)")];
    for (id, tmpl) in inherited {
        let cost = format_template_cost_tag(tmpl);
        inh_opts.push(SelectOption::new(id, format!("{} {cost}", tmpl.name)));
    }
    let mut acq_opts = vec![SelectOption::new("", "(Select acquired template)")];
    for (id, tmpl) in acquired {
        let cost = format_template_cost_tag(tmpl);
        acq_opts.push(SelectOption::new(id, format!("{} {cost}", tmpl.name)));
    }
    (inh_opts, acq_opts)
}

fn format_template_cost_tag(tmpl: &pcgen_core::domain::TemplateDefinition) -> String {
    let mut parts = Vec::new();
    if let Some(la) = tmpl.level_adjustment {
        parts.push(format!("LA {la:+}"));
    }
    if let Some(cr) = tmpl.cr_adjustment {
        parts.push(format!("CR {cr:+}"));
    }
    if parts.is_empty() {
        String::new()
    } else {
        format!("[{}]", parts.join(" / "))
    }
}

/// Render the zero-JS `#ancestry` section on `/build` (2-level race family picker,
/// PF1 ART multi-select + live `SlotTree ⊗` conflict preview, ordered Inherited vs
/// Acquired templates, and live `CreatureBody` summary card).
pub(crate) fn render_ancestry_section(
    out: &mut String,
    id: &str,
    draft: &CharacterDraft,
    engine: &Engine,
    level: u32,
    family_filter: &str,
    include_monsters: bool,
) {
    let rev = draft.class_play.revision;
    let pack = engine.pack();
    let snapshot = engine.evaluate(draft);
    let level_s = level.to_string();

    SectionSpec::new(
        "ancestry",
        "Ancestry, Alternate Racial Traits (⊗) & Templates",
    )
    .render(out, |out| {
        render_creature_body_card(out, pack, draft, snapshot.creature_body.as_ref());

        let (leading, groups, tree) =
            build_race_family_select_groups(pack, &draft.race_id, family_filter, include_monsters);
        DetailsSpec::new("Species Family → Subrace / Heritage / Environmental Branch")
            .open(true)
            .render(out, |out| {
                render_species_family_filter_bar(
                    out,
                    "/build",
                    &[("id", id), ("level", level_s.as_str())],
                    &tree,
                    family_filter,
                    include_monsters,
                );
                let race_form = FormSpec::new("set_race", "Update race")
                    .action("/build")
                    .hidden("level", level_s.as_str())
                    .grouped_select(
                        "Species Family → Subrace / Branch",
                        "race_id",
                        leading,
                        groups,
                        [],
                    );
                race_form.render(out, id, rev);
            });

        render_build_racial_arts_details(out, id, draft, pack, rev, &level_s);
        render_build_templates_details(out, id, draft, pack, rev, &level_s);
    });
}

fn render_build_racial_arts_details(
    out: &mut String,
    id: &str,
    draft: &CharacterDraft,
    pack: &CompiledRulePack,
    rev: u64,
    level_s: &str,
) {
    let race = find_race_ci(pack, &draft.race_id);
    DetailsSpec::new("Alternate Racial Traits (PF1 SlotTree ⊗)")
        .open(race.is_some_and(|r| !r.alternate_racial_traits.is_empty()))
        .render(out, |out| {
            let Some(race) = race else {
                out.push_str("<p class=\"muted\">Race definition not found in active pack.</p>");
                return;
            };
            if race.alternate_racial_traits.is_empty() {
                out.push_str("<p class=\"muted\">No Alternate Racial Traits declared for this race in the active rule profile.</p>");
                return;
            }
            if let Ok(preview) =
                preview_racial_art_stack(pack, &race.id, &draft.racial_trait_patches)
            {
                render_racial_art_preview_card(out, &preview);
            }
            let mode_opts = [
                ("preview", "Preview only (compose ⊗ without mutating character)"),
                ("apply", "Apply selected ARTs (blocks automatically on ⊗ conflict)"),
            ]
            .into_iter()
            .map(|(v, l)| SelectOption::new(v, l))
            .collect::<Vec<_>>();
            let mut form = FormSpec::new("racial_art_stack", "Check / apply Alternate Racial Traits (⊗)")
                .action("/build")
                .hidden("level", level_s)
                .hidden("art_patches_submitted", "1");
            for art in &race.alternate_racial_traits {
                let checked = draft
                    .racial_trait_patches
                    .iter()
                    .any(|p| p.eq_ignore_ascii_case(&art.id));
                let replaces: Vec<&str> = art.replaces.iter().map(SlotPath::as_str).collect();
                let label = format!(
                    "{} — replaces [{}] · {}",
                    art.name,
                    replaces.join(", "),
                    art.summary
                );
                form = form.field(FieldSpec::Check {
                    label,
                    name: format!("art_patch_{}", art.id),
                    checked,
                    value: Some("1".to_string()),
                });
            }
            form = form.select("Action mode", "art_mode", mode_opts);
            form.render(out, id, rev);
        });
}

fn render_build_templates_details(
    out: &mut String,
    id: &str,
    draft: &CharacterDraft,
    pack: &CompiledRulePack,
    rev: u64,
    level_s: &str,
) {
    let (inh_opts, acq_opts) = template_select_options(pack);
    DetailsSpec::new("Creature Templates (Inherited → Acquired Timeline)")
        .open(!draft.templates.is_empty() || !draft.acquired_templates.is_empty())
        .render(out, |out| {
            out.push_str("<h4>Inherited Templates (applied at birth / creation)</h4>");
            if draft.templates.is_empty() {
                out.push_str("<p class=\"muted\">No inherited templates applied.</p>");
            } else {
                out.push_str("<ul>");
                for tmpl in &draft.templates {
                    let _ = write!(out, "<li><strong>{}</strong> ", escape(tmpl));
                    FormSpec::new("remove_inherited_template", "Remove")
                        .action("/build")
                        .class("inline-remove-form")
                        .hidden("level", level_s)
                        .hidden("template_id", tmpl)
                        .render(out, id, rev);
                    out.push_str("</li>");
                }
                out.push_str("</ul>");
            }
            FormSpec::new("add_inherited_template", "Add inherited template")
                .action("/build")
                .hidden("level", level_s)
                .select("Inherited template", "inherited_template_id", inh_opts)
                .render(out, id, rev);

            out.push_str("<h4>Acquired Templates (chronological @level)</h4>");
            if draft.acquired_templates.is_empty() {
                out.push_str("<p class=\"muted\">No acquired templates scheduled.</p>");
            } else {
                out.push_str("<ul>");
                for step in &draft.acquired_templates {
                    let _ = write!(
                        out,
                        "<li><strong>{}</strong> <span class=\"badge\">@L{}</span> ",
                        escape(&step.template_id),
                        step.acquired_at_level
                    );
                    FormSpec::new("remove_acquired_template", "Remove")
                        .action("/build")
                        .class("inline-remove-form")
                        .hidden("level", level_s)
                        .hidden("template_id", &step.template_id)
                        .hidden("acquired_at_level", step.acquired_at_level.to_string())
                        .render(out, id, rev);
                    out.push_str("</li>");
                }
                out.push_str("</ul>");
            }
            FormSpec::new("add_acquired_template", "Add acquired template")
                .action("/build")
                .hidden("level", level_s)
                .div("grid", |g| {
                    g.select("Acquired template", "acquired_template_id", acq_opts)
                        .number(
                            "Acquired at character level",
                            "acquired_at_level",
                            draft.total_level().max(1).to_string(),
                        )
                })
                .render(out, id, rev);
        });
}

pub(crate) fn find_race_ci<'a>(
    pack: &'a CompiledRulePack,
    race_id: &str,
) -> Option<&'a RaceDefinition> {
    pack.races.get(race_id).or_else(|| {
        pack.races
            .values()
            .find(|r| r.id.eq_ignore_ascii_case(race_id) || r.name.eq_ignore_ascii_case(race_id))
    })
}

pub(crate) fn find_template_ci<'a>(
    pack: &'a CompiledRulePack,
    raw: &str,
) -> Option<(String, &'a pcgen_core::domain::TemplateDefinition)> {
    if let Some(def) = pack.templates.get(raw) {
        return Some((raw.to_string(), def));
    }
    pack.templates
        .iter()
        .find(|(k, t)| {
            k.eq_ignore_ascii_case(raw)
                || t.id.eq_ignore_ascii_case(raw)
                || t.name.eq_ignore_ascii_case(raw)
        })
        .map(|(k, t)| (k.clone(), t))
}
