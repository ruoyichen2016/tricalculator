use super::html_helpers::{render_slot_conflict_card, render_slot_paths_line};
use crate::form_spec::{DetailsSpec, FieldBuilder, FormSpec, SectionSpec, SelectOption};
use crate::forms::{FormError, FormResult};
use crate::ui::escape;
use crate::{CharacterDraft, Engine};
use pcgen_builder::{
    effective_favored_class_lens, evaluate_draft_fcbs, format_fcb_diagnostic,
    format_fcb_progress_label, normalize_class_family, parse_fcb_slope, preview_archetype_stack,
    preview_draft_archetypes, validate_and_merge_fcb_choices, ArchetypeStackPreview,
    FcbValidationContext,
};
use pcgen_core::coords::{ChannelId, FcbOptionId, SlotPath};
use pcgen_core::decisions::{DecisionBinding, DecisionRecord, FcbChoice, FcbChoiceTarget};
use pcgen_core::rule_lens::FavoredClassLens;
use pcgen_core::CompiledRulePack;
use pcgen_engine::EngineError;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

/// Render the active `FavoredClassLens` status banner and cumulative per-key
/// fractional FCB progress table (`3/6 -> 6/6 = +1 Bonus Slot`). Shared by `/build` and `/editor`.
pub(crate) fn render_fcb_progress_table(
    out: &mut String,
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
) {
    let lens = effective_favored_class_lens(
        pack,
        draft.active_lens_id.as_ref(),
        &draft.race_id,
        &draft.abilities,
    );
    match lens {
        FavoredClassLens::Dnd35XpPenalty => {
            out.push_str(
                "<p class=\"muted fcb-lens-status\"><strong>Favored Class Lens:</strong> D&amp;D 3.5e XP Penalty (PF1 fractional favored class bonuses are inactive under this lens).</p>",
            );
        }
        FavoredClassLens::Pf1Bonus { allowed_count } => {
            let _ = write!(
                out,
                "<p class=\"fcb-lens-status\"><strong>Favored Class Lens:</strong> PF1 Favored Class Bonus (up to <strong>{allowed_count}</strong> favored class(es), strictly keyed per <code>(class_family, option_id)</code> with independent flooring).</p>",
            );
        }
    }

    let eval = evaluate_draft_fcbs(pack, draft);
    if !eval.diagnostics.is_empty() {
        out.push_str(
            "<div class=\"notice error\" role=\"alert\"><strong>FCB Diagnostics</strong><ul>",
        );
        for diag in &eval.diagnostics {
            let _ = write!(out, "<li>{}</li>", escape(&format_fcb_diagnostic(diag)));
        }
        out.push_str("</ul></div>");
    }

    if eval.by_key.is_empty() {
        out.push_str("<p class=\"muted\">No favored class bonus selections recorded yet.</p>");
        return;
    }

    out.push_str(
        r#"<div class="table-scroll"><table class="fcb-progress-table"><thead><tr><th>Class Family</th><th>Option</th><th>Picks</th><th>Cumulative Progress</th><th>Exact Total</th><th>Granted</th><th>Target</th></tr></thead><tbody>"#,
    );
    for summary in eval.by_key.values() {
        let progress = format_fcb_progress_label(summary, &draft.fcb_choices);
        let target_text = match &summary.target {
            Some(pcgen_builder::lens_eval::FcbTarget::Channel(ch)) => {
                format!("channel:{}", ch.as_str())
            }
            Some(pcgen_builder::lens_eval::FcbTarget::DecisionBudget(path)) => {
                format!("slot:{}", path.as_str())
            }
            None => "—".to_string(),
        };
        let _ = write!(
            out,
            "<tr><td><code>{}</code></td><td><code>{}</code></td><td>{}</td><td><strong>{}</strong></td><td><code>{}</code></td><td>+{}</td><td><code>{}</code></td></tr>",
            escape(summary.key.class_family.as_str()),
            escape(summary.key.option_id.as_str()),
            summary.selections_count,
            escape(&progress),
            escape(&summary.exact_total.to_string()),
            summary.granted,
            escape(&target_text),
        );
    }
    out.push_str("</tbody></table></div>");
}

/// Render the zero-JS `#fcb` section inside `/build`.
pub(crate) fn render_fcb_section(
    out: &mut String,
    id: &str,
    draft: &CharacterDraft,
    engine: &Engine,
    level: u32,
) {
    let rev = draft.class_play.revision;
    SectionSpec::new("fcb", "Favored Class Bonuses (Fractional FCB)").render(out, |out| {
        render_fcb_progress_table(out, engine.pack(), draft);

        if !draft.fcb_choices.is_empty() {
            out.push_str("<ul class=\"fcb-choices-list\">");
            for choice in &draft.fcb_choices {
                let _ = write!(
                    out,
                    "<li><strong>Level {}</strong> · <code>{}:{}</code> (+{}) ",
                    choice.character_level,
                    escape(choice.class_family.as_str()),
                    escape(choice.option_id.as_str()),
                    escape(&choice.slope.to_string()),
                );
                FormSpec::new("remove_fcb", "Remove")
                    .action("/build")
                    .class("inline-remove-form")
                    .hidden("level", level.to_string())
                    .hidden("fcb_level", choice.character_level.to_string())
                    .render(out, id, rev);
                out.push_str("</li>");
            }
            out.push_str("</ul>");
        }

        let mut class_opts = Vec::new();
        let mut seen = BTreeSet::new();
        for cls in draft.class_levels() {
            let fam = normalize_class_family(&cls.class_id);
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
            ("1", "+1 (HP, Skill Point, or full bonus)"),
            ("1/2", "+1/2 (2 picks = +1)"),
            ("1/3", "+1/3 (3 picks = +1)"),
            ("1/4", "+1/4 (4 picks = +1)"),
            ("1/6", "+1/6 (6 picks = +1 Bonus Slot / Talent / Arcana)"),
        ]
        .into_iter()
        .map(|(v, l)| SelectOption::new(v, l))
        .collect::<Vec<_>>();

        let target_kind_opts = [
            ("auto", "Auto-infer from option"),
            ("channel", "StatDAG Channel (e.g. vitality.hp, pool.ki)"),
            ("slot", "DecisionSlot Budget (e.g. features.rogue.talents)"),
            ("none", "No explicit target"),
        ]
        .into_iter()
        .map(|(v, l)| SelectOption::new(v, l))
        .collect::<Vec<_>>();

        let default_lvl = level.clamp(1, draft.total_level().max(1));
        let fcb_form = FormSpec::new("add_fcb", "Record per-level FCB")
            .action("/build")
            .hidden("level", level.to_string())
            .div("grid", |g| {
                g.number("Character level", "fcb_level", default_lvl.to_string())
                    .select("Favored class family", "fcb_class_family", class_opts)
                    .text(
                        "Option ID (e.g. hp, skill_point, rogue_talent)",
                        "fcb_option_id",
                        "hp",
                    )
                    .select("Fractional slope", "fcb_slope", slope_opts)
                    .select("Target kind", "fcb_target_kind", target_kind_opts)
                    .text("Target path (optional)", "fcb_target_path", "")
            });
        DetailsSpec::new("Add per-level Favored Class Bonus")
            .open(true)
            .render_form(out, id, rev, &fcb_form);
    });
}

/// Parse an [`FcbChoice`] from prefixed web form fields (shared by `/build` and `/editor`).
pub(crate) fn parse_fcb_choice_from_form(
    f: &BTreeMap<String, String>,
    prefix: &str,
    default_level: u32,
) -> FormResult<FcbChoice> {
    let level_key = format!("{prefix}level");
    let level = match f
        .get(&level_key)
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
    {
        Some(raw) => raw.parse::<u32>().map_err(|_| {
            FormError::Engine(EngineError::invalid_input(format!(
                "Invalid FCB character level `{raw}`"
            )))
        })?,
        None => default_level,
    };
    let class_raw = f
        .get(&format!("{prefix}class_family"))
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| FormError::Engine(EngineError::invalid_input("Missing FCB class family")))?;
    let option_raw = f
        .get(&format!("{prefix}option_id"))
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| FormError::Engine(EngineError::invalid_input("Missing FCB option ID")))?;
    let slope_raw = f
        .get(&format!("{prefix}slope"))
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or("1");
    let slope = parse_fcb_slope(slope_raw)
        .map_err(|err| FormError::Engine(EngineError::rule_failure(err.to_string())))?;

    let class_family = normalize_class_family(class_raw);
    let canonical_opt = match option_raw.to_ascii_lowercase().as_str() {
        "hp" | "hit_point" | "hit_points" => "hp".to_string(),
        "skill" | "skill_point" | "skill_points" => "skill_point".to_string(),
        other => other.to_string(),
    };

    let target_kind = f
        .get(&format!("{prefix}target_kind"))
        .map(|s| s.trim())
        .unwrap_or("auto");
    let target_path = f
        .get(&format!("{prefix}target_path"))
        .map(|s| s.trim())
        .unwrap_or("");

    let target = match target_kind {
        "none" => None,
        "channel" => {
            if target_path.is_empty() {
                return Err(FormError::Engine(EngineError::invalid_input(
                    "Channel target requires a non-empty target path",
                )));
            }
            Some(FcbChoiceTarget::Channel(ChannelId::new(target_path)))
        }
        "slot" => {
            if target_path.is_empty() {
                return Err(FormError::Engine(EngineError::invalid_input(
                    "Slot target requires a non-empty SlotPath",
                )));
            }
            Some(FcbChoiceTarget::DecisionBudget(SlotPath::new(target_path)))
        }
        _ => {
            if !target_path.is_empty() {
                Some(FcbChoiceTarget::DecisionBudget(SlotPath::new(target_path)))
            } else if canonical_opt == "hp" {
                Some(FcbChoiceTarget::Channel(ChannelId::new("vitality.hp")))
            } else if canonical_opt == "skill_point" {
                Some(FcbChoiceTarget::Channel(ChannelId::new("skill.points")))
            } else {
                Some(FcbChoiceTarget::DecisionBudget(SlotPath::new(format!(
                    "features.{}.{canonical_opt}",
                    class_family.as_str()
                ))))
            }
        }
    };

    Ok(FcbChoice::new(
        level,
        class_family,
        FcbOptionId::new(canonical_opt),
        slope,
        target,
    ))
}

/// Apply `op=add_fcb` on `/build`, validating `FavoredClassLens` and exact slope before persisting.
pub(crate) fn apply_add_fcb(
    draft: &mut CharacterDraft,
    engine: &Engine,
    f: &BTreeMap<String, String>,
    default_level: u32,
) -> FormResult<()> {
    let incoming = parse_fcb_choice_from_form(f, "fcb_", default_level)?;
    let ctx = FcbValidationContext {
        pack: engine.pack(),
        active_lens_id: draft.active_lens_id.as_ref(),
        race_id: &draft.race_id,
        abilities: &draft.abilities,
        advancement: &draft.advancement,
    };
    let merged =
        validate_and_merge_fcb_choices(&ctx, &draft.fcb_choices, &[incoming], default_level)
            .map_err(|err| FormError::Engine(EngineError::rule_failure(err.to_string())))?;
    draft.fcb_choices = merged;
    Ok(())
}

/// Apply `op=remove_fcb` on `/build`.
pub(crate) fn apply_remove_fcb(
    draft: &mut CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<()> {
    let lvl = f
        .get("fcb_level")
        .and_then(|s| s.trim().parse::<u32>().ok())
        .ok_or_else(|| FormError::Engine(EngineError::invalid_input("Invalid fcb_level")))?;
    let before = draft.fcb_choices.len();
    draft.fcb_choices.retain(|c| c.character_level != lvl);
    if draft.fcb_choices.len() == before {
        return Err(FormError::Engine(EngineError::rule_failure(format!(
            "No FCB selection found at character level {lvl}"
        ))));
    }
    Ok(())
}

/// Render a green commutative stack summary (`P1 ⊗ P2` compatible) OR an exact
/// `SlotConflictError` collision card. Shared by `/build` and `/editor`.
pub(crate) fn render_archetype_preview_card(out: &mut String, preview: &ArchetypeStackPreview) {
    if preview.compatible {
        let fp = preview
            .composed_patch_fingerprint
            .as_deref()
            .unwrap_or("none");
        let _ = write!(
            out,
            r#"<div class="notice result archetype-stack-ok" role="status"><strong>SlotTree ⊗ Compatible ({}):</strong> {} <span>{}</span> · {} patch op(s) · fingerprint <code>{}</code>"#,
            escape(&preview.class_id),
            crate::ui::decision_badge_html(crate::forms::NoticeBadge::Preview),
            escape(&preview.stack_expression()),
            preview.op_count,
            escape(fp),
        );
        render_slot_paths_line(out, "Removed slots", &preview.removed_paths);
        out.push_str("</div>");
    } else {
        let collisions: Vec<_> = preview
            .conflicts
            .iter()
            .map(|c| (&c.path, c.reason.as_str(), c.archetypes.as_slice()))
            .collect();
        render_slot_conflict_card(
            out,
            "archetype-stack-conflict",
            "SlotTree ⊗ Conflict",
            &preview.class_id,
            &preview.stack_expression(),
            "archetypes",
            &collisions,
        );
    }
}

/// Render the `#archetypes` multi-archetype `SlotTree ⊗` conflict preview section on `/build`.
pub(crate) fn render_archetypes_section(
    out: &mut String,
    id: &str,
    draft: &CharacterDraft,
    engine: &Engine,
    level: u32,
) {
    let rev = draft.class_play.revision;
    SectionSpec::new("archetypes", "Multi-Archetype SlotTree ⊗ Conflict Preview").render(
        out,
        |out| {
            match preview_draft_archetypes(engine.pack(), draft, None, &[]) {
                Ok(previews) if !previews.is_empty() => {
                    for preview in &previews {
                        render_archetype_preview_card(out, preview);
                    }
                }
                Ok(_) => {
                    out.push_str(
                        "<p class=\"muted\">No active archetypes stacked yet. Preview any multi-archetype combination below before mutating the character.</p>",
                    );
                }
                Err(err) => {
                    let _ = write!(
                        out,
                        "<p class=\"error\">Archetype preview note: {}</p>",
                        escape(&err.to_string())
                    );
                }
            }

            let mut class_opts = Vec::new();
            let mut seen_classes = BTreeSet::new();
            for cls in draft.class_levels() {
                if seen_classes.insert(cls.class_id.clone()) {
                    class_opts.push(SelectOption::same(&cls.class_id));
                }
            }
            for variant in engine.pack().variants.values() {
                if let Some(target) = &variant.applies_to {
                    if seen_classes.insert(target.clone()) {
                        class_opts.push(SelectOption::same(target));
                    }
                }
            }
            if class_opts.is_empty() {
                class_opts.push(SelectOption::same("Fighter"));
            }

            let mut arch_opts = vec![SelectOption::new("", "(None)")];
            let mut variants: Vec<_> = engine.pack().variants.values().collect();
            variants.sort_by(|a, b| a.name.cmp(&b.name));
            for variant in variants {
                let label = match &variant.applies_to {
                    Some(target) => format!("{} ({})", variant.name, target),
                    None => variant.name.clone(),
                };
                arch_opts.push(SelectOption::new(&variant.id, label));
            }

            let mode_opts = [
                ("preview", "Preview only (compose ⊗ without mutating character)"),
                ("apply", "Apply stack (blocks automatically if ⊗ detects conflict)"),
            ]
            .into_iter()
            .map(|(v, l)| SelectOption::new(v, l))
            .collect::<Vec<_>>();

            let form = FormSpec::new("archetype_stack", "Check / apply archetype stack (⊗)")
                .action("/build")
                .hidden("level", level.to_string())
                .div("grid", |g| {
                    g.select("Target class", "arch_class", class_opts)
                        .select("Archetype #1", "archetype_1", arch_opts.clone())
                        .select("Archetype #2", "archetype_2", arch_opts.clone())
                        .select("Archetype #3 (optional)", "archetype_3", arch_opts)
                        .select("Action mode", "arch_mode", mode_opts)
                });
            DetailsSpec::new("Preview or apply multi-archetype SlotTree ⊗ composition")
                .open(true)
                .render_form(out, id, rev, &form);
        },
    );
}

/// Evaluate an archetype stack request (`preview` or `apply`), returning
/// `(message, raw_html_card, mutated)` with zero mutation on preview or conflict.
pub(crate) fn run_archetype_stack_op(
    draft: &mut CharacterDraft,
    engine: &Engine,
    f: &BTreeMap<String, String>,
) -> FormResult<(String, String, bool)> {
    let class_id = f
        .get("arch_class")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| FormError::Engine(EngineError::invalid_input("Missing arch_class")))?;
    let mut selected = Vec::new();
    for key in ["archetype_1", "archetype_2", "archetype_3"] {
        if let Some(val) = f.get(key).map(|s| s.trim()).filter(|s| !s.is_empty()) {
            selected.push(val.to_string());
        }
    }
    if selected.is_empty() {
        return Err(FormError::Engine(EngineError::invalid_input(
            "Select at least one archetype to compose via SlotTree ⊗",
        )));
    }

    let preview = preview_archetype_stack(engine.pack(), class_id, &selected)
        .map_err(|err| FormError::Engine(EngineError::rule_failure(err.to_string())))?;

    let mut card_html = String::new();
    render_archetype_preview_card(&mut card_html, &preview);

    let mode = f.get("arch_mode").map(|s| s.trim()).unwrap_or("preview");
    if mode == "apply" {
        if !preview.compatible {
            let detail = preview
                .conflicts
                .iter()
                .map(|c| format!("{}: {} [{}]", c.path, c.reason, c.archetypes.join(", ")))
                .collect::<Vec<_>>()
                .join("; ");
            return Err(FormError::Engine(EngineError::rule_failure(format!(
                "Archetype conflict on {class_id}: {detail}"
            ))));
        }
        apply_compatible_archetypes_to_draft(draft, class_id, &preview);
        let msg = format!(
            "Applied compatible archetype stack on {class_id}: {} (⊗ compatible).",
            preview.stack_expression()
        );
        return Ok((msg, card_html, true));
    }

    let msg = if preview.compatible {
        format!(
            "Preview only: {} on {class_id} is compatible (⊗, {} ops).",
            preview.stack_expression(),
            preview.op_count
        )
    } else {
        let first = preview
            .conflicts
            .first()
            .map(|c| format!("collision at {} ({})", c.path, c.archetypes.join(", ")))
            .unwrap_or_else(|| "slot conflict detected".to_string());
        format!(
            "Preview only — SlotTree ⊗ conflict on {class_id}: {first}. Character was not mutated."
        )
    };
    Ok((msg, card_html, false))
}

/// Apply a pre-validated compatible [`ArchetypeStackPreview`] onto `draft` without
/// bypassing `SlotTree ⊗`.
pub(crate) fn apply_compatible_archetypes_to_draft(
    draft: &mut CharacterDraft,
    class_id: &str,
    preview: &ArchetypeStackPreview,
) {
    let ids: Vec<String> = preview.archetypes.iter().map(|e| e.id.clone()).collect();
    if ids.is_empty() {
        return;
    }
    let mut matching_lanes: Vec<&mut pcgen_core::AdvancementLane> = draft
        .advancement
        .iter_mut()
        .flat_map(|f| f.lanes.iter_mut())
        .filter(|l| l.class_id.eq_ignore_ascii_case(class_id))
        .collect();
    for (idx, lane) in matching_lanes.iter_mut().enumerate() {
        lane.archetype = ids.get(idx).cloned();
    }
    let class_slug = normalize_class_family(class_id);
    let slot_path = SlotPath::new(format!("features.{}.archetypes", class_slug.as_str()));
    if let Some(existing) = draft
        .decisions
        .iter_mut()
        .find(|rec| rec.slot_path == slot_path)
    {
        existing.binding = DecisionBinding::BoundChain(ids);
        existing.owner_class_id = Some(class_id.to_string());
    } else {
        let mut rec =
            DecisionRecord::permanent(slot_path, draft.total_level().max(1), String::new())
                .with_owner_class(class_id.to_string());
        rec.binding = DecisionBinding::BoundChain(ids);
        draft.decisions.push(rec);
    }
}
