use super::html_helpers::{render_slot_conflict_card, render_slot_paths_line};
use crate::form_spec::{SelectGroup, SelectOption};
use crate::ui::{escape, url};
use crate::CharacterDraft;
use pcgen_builder::{
    group_races_by_family, validate_draft_creature_body, RaceBranchEntry, RaceFamilyTree,
    RacialArtStackPreview,
};
use pcgen_core::creature_body::{CreatureBody, RaceBranchAxis, TemplateCostModel};
use pcgen_core::domain::TemplateKind;
use pcgen_core::monster_progression::{MonsterChassisKind, MonsterProgressionRef};
use pcgen_core::slot_algebra::SlotPayload;
use pcgen_core::CompiledRulePack;
use std::fmt::Write;

/// Interpret a URL query or checkbox flag (`1`, `true`, `yes`, `on`) as `true`.
pub(crate) fn parse_truthy_flag(raw: Option<&str>) -> bool {
    raw.map(|s| s.trim().to_ascii_lowercase())
        .is_some_and(|v| matches!(v.as_str(), "1" | "true" | "yes" | "on"))
}

/// Human-readable label for a [`RaceBranchAxis`] badge in 2-level ancestry pickers.
pub(crate) fn race_branch_axis_label(axis: RaceBranchAxis) -> &'static str {
    match axis {
        RaceBranchAxis::Base => "Base",
        RaceBranchAxis::Subrace => "Subrace",
        RaceBranchAxis::Heritage => "Heritage",
        RaceBranchAxis::Environmental => "Environmental",
        RaceBranchAxis::Elemental => "Elemental",
        RaceBranchAxis::Dragonblood => "Dragonblood",
        RaceBranchAxis::LesserVariant => "Lesser Variant",
        RaceBranchAxis::MonsterAgeTier => "Monster Age Tier",
        RaceBranchAxis::PrebakedTemplate => "Prebaked Template",
        RaceBranchAxis::AdvancedVariant => "Advanced",
    }
}

/// Human-readable display name for a [`MonsterChassisKind`].
pub(crate) fn monster_chassis_label(chassis: MonsterChassisKind) -> &'static str {
    match chassis {
        MonsterChassisKind::TrueDragon => "True Dragon",
        MonsterChassisKind::ElementalTier => "Elemental Tier",
        MonsterChassisKind::SizeTier => "Size Tier",
        MonsterChassisKind::SummonTier => "Summon Tier",
        MonsterChassisKind::AgeTier => "Age Tier",
        MonsterChassisKind::HydraHeads => "Hydra Heads",
    }
}

/// Human-readable chassis/tier label (e.g. `"True Dragon · Adult"`, `"Hydra Heads · 8-Headed"`).
pub(crate) fn format_progression_label(prog: &MonsterProgressionRef) -> String {
    format!(
        "{} · {}",
        monster_chassis_label(prog.chassis),
        prog.tier_label
    )
}

fn format_race_option_label(entry: &RaceBranchEntry, is_branch: bool) -> String {
    let prefix = if is_branch { "↳ " } else { "" };
    let axis = race_branch_axis_label(entry.branch_axis);
    let prog_part = entry
        .progression_ref
        .as_ref()
        .map(|prog| format!(" [{}]", format_progression_label(prog)))
        .unwrap_or_default();
    let hd_part = if entry.racial_hd > 0 {
        format!(", {} HD", entry.racial_hd)
    } else {
        String::new()
    };
    let la_part = match entry.level_adjustment {
        Some(la) if la > 0 => format!(", LA +{la}"),
        Some(0) => String::new(),
        Some(la) => format!(", LA {la}"),
        None => ", LA —".to_string(),
    };
    let art_part = if entry.art_count > 0 {
        format!(", {} ARTs", entry.art_count)
    } else {
        String::new()
    };
    format!(
        "{prefix}{} [{axis}]{prog_part} ({}{hd_part}{la_part}{art_part})",
        entry.display_name, entry.size
    )
}

/// Build 2-level 「Species Family → Subrace / Heritage / Environmental Branch」
/// `<optgroup>` collections while isolating `MonsterAgeTier` and `PrebakedTemplate`
/// behind `include_monsters` and preserving exact `race_id` round-trip values.
pub(crate) fn build_race_family_select_groups(
    pack: &CompiledRulePack,
    selected_race_id: &str,
    family_filter: &str,
    include_monsters: bool,
) -> (Vec<SelectOption>, Vec<SelectGroup>, RaceFamilyTree) {
    let tree = group_races_by_family(pack, include_monsters);
    let filter_trimmed = family_filter.trim();
    let mut groups = Vec::new();
    let mut selected_seen = false;

    for group in &tree.playable_families {
        if !filter_trimmed.is_empty() && !group.family.eq_ignore_ascii_case(filter_trimmed) {
            continue;
        }
        let mut opts = Vec::with_capacity(group.total_count());
        if let Some(ref base) = group.base {
            let is_sel = base.race_id.eq_ignore_ascii_case(selected_race_id);
            selected_seen |= is_sel;
            opts.push(
                SelectOption::new(&base.race_id, format_race_option_label(base, false))
                    .selected(is_sel),
            );
        }
        for branch in &group.branches {
            let is_sel = branch.race_id.eq_ignore_ascii_case(selected_race_id);
            selected_seen |= is_sel;
            opts.push(
                SelectOption::new(&branch.race_id, format_race_option_label(branch, true))
                    .selected(is_sel),
            );
        }
        if !opts.is_empty() {
            groups.push(SelectGroup::new(
                format!("Species Family: {} ({})", group.family, group.total_count()),
                opts,
            ));
        }
    }

    if include_monsters {
        for group in &tree.non_playable_families {
            if !filter_trimmed.is_empty() && !group.family.eq_ignore_ascii_case(filter_trimmed) {
                continue;
            }
            let mut opts = Vec::with_capacity(group.total_count());
            for entry in group.all_entries() {
                let is_sel = entry.race_id.eq_ignore_ascii_case(selected_race_id);
                selected_seen |= is_sel;
                opts.push(
                    SelectOption::new(
                        &entry.race_id,
                        format_race_option_label(entry, entry.branch_axis != RaceBranchAxis::Base),
                    )
                    .selected(is_sel),
                );
            }
            if !opts.is_empty() {
                groups.push(SelectGroup::new(
                    format!(
                        "Monster / Prebaked: {} ({})",
                        group.family,
                        group.total_count()
                    ),
                    opts,
                ));
            }
        }
    }

    let mut leading = Vec::new();
    if !selected_seen && !selected_race_id.trim().is_empty() {
        let label = pack
            .races
            .get(selected_race_id)
            .map(|r| {
                let detail = r
                    .progression_ref
                    .as_ref()
                    .map(format_progression_label)
                    .unwrap_or_else(|| race_branch_axis_label(r.branch_axis).to_string());
                format!("{} [Current · {detail}]", r.display_name)
            })
            .unwrap_or_else(|| format!("{selected_race_id} [Current]"));
        leading.push(SelectOption::new(selected_race_id, label).selected(true));
    }

    (leading, groups, tree)
}

fn build_query_href(
    base_path: &str,
    base_params: &[(&str, &str)],
    species_family: Option<&str>,
    include_monsters: bool,
) -> String {
    let mut pairs: Vec<(&str, &str)> = base_params
        .iter()
        .copied()
        .filter(|(_, val)| !val.is_empty())
        .collect();
    if let Some(fam) = species_family.filter(|s| !s.is_empty()) {
        pairs.push(("species_family", fam));
    }
    if include_monsters {
        pairs.push(("include_monsters", "1"));
    }
    if pairs.is_empty() {
        base_path.to_string()
    } else {
        let qs = pairs
            .into_iter()
            .map(|(k, v)| format!("{}={}", url(k), url(v)))
            .collect::<Vec<_>>()
            .join("&");
        format!("{base_path}?{qs}")
    }
}

/// Render a zero-JS Species Family filter bar and opt-in Monster/Prebaked toggle.
pub(crate) fn render_species_family_filter_bar(
    out: &mut String,
    base_path: &str,
    base_params: &[(&str, &str)],
    tree: &RaceFamilyTree,
    active_family: &str,
    include_monsters: bool,
) {
    out.push_str("<div class=\"ancestry-filter-bar\"><span class=\"muted\"><strong>Species Families:</strong> </span>");
    let all_href = build_query_href(base_path, base_params, None, include_monsters);
    let _ = write!(
        out,
        "<a href=\"{}\"{}>All playable ({})</a>",
        escape(&all_href),
        if active_family.trim().is_empty() {
            " aria-current=\"true\""
        } else {
            ""
        },
        tree.playable_race_count
    );
    let mut featured: Vec<(&str, usize)> = tree
        .playable_families
        .iter()
        .filter(|g| g.total_count() > 1 || g.base.as_ref().is_some_and(|b| b.art_count > 0))
        .map(|g| (g.family.as_str(), g.total_count()))
        .collect();
    featured.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    for (family, count) in featured.into_iter().take(10) {
        let href = build_query_href(base_path, base_params, Some(family), include_monsters);
        let _ = write!(
            out,
            " · <a href=\"{}\"{}>{} ({})</a>",
            escape(&href),
            if active_family.eq_ignore_ascii_case(family) {
                " aria-current=\"true\""
            } else {
                ""
            },
            escape(family),
            count
        );
    }
    if tree.non_playable_race_count > 0 {
        let toggle_href = build_query_href(
            base_path,
            base_params,
            (!active_family.trim().is_empty()).then_some(active_family),
            !include_monsters,
        );
        let toggle_label = if include_monsters {
            format!(
                "Hide monsters & prebaked templates ({} age tiers, {} prebaked, {} advanced)",
                tree.monster_age_tier_count,
                tree.prebaked_template_count,
                tree.advanced_variant_count
            )
        } else {
            format!(
                "Show monsters & prebaked templates ({} isolated: {} dragon/age tiers, {} prebaked, {} advanced)",
                tree.non_playable_race_count,
                tree.monster_age_tier_count,
                tree.prebaked_template_count,
                tree.advanced_variant_count
            )
        };
        let _ = write!(
            out,
            " · <a class=\"monster-toggle\" href=\"{}\">{}</a>",
            escape(&toggle_href),
            escape(&toggle_label)
        );
    }
    out.push_str("</div>");
}

/// Render a zero-JS live PF1 Alternate Racial Trait `SlotTree ⊗` preview or conflict card
/// using unified `DecisionStatus` badges. Shared by `/build` and `/editor`.
pub(crate) fn render_racial_art_preview_card(out: &mut String, preview: &RacialArtStackPreview) {
    if preview.compatible {
        let stack_label = if preview.selected_arts.is_empty() {
            "Base racial traits (no ARTs selected)".to_string()
        } else {
            preview.stack_expression()
        };
        let _ = write!(
            out,
            r#"<div class="notice result racial-art-ok" role="status"><strong>Racial SlotTree ⊗ Compatible ({}):</strong> {} <span>{}</span>"#,
            escape(&preview.race_name),
            crate::ui::decision_badge_html(crate::forms::NoticeBadge::Preview),
            escape(&stack_label),
        );
        render_slot_paths_line(out, "Replaced slots", &preview.replaced_slots);
        if !preview.final_traits.is_empty() {
            out.push_str("<ul class=\"racial-traits-list\">");
            for tr in &preview.final_traits {
                let badge = if tr.from_art { " [ART]" } else { "" };
                let _ = write!(
                    out,
                    "<li><strong>{}{}</strong> (<code>{}</code>) — {}</li>",
                    escape(&tr.name),
                    badge,
                    escape(tr.slot.as_str()),
                    escape(&tr.summary)
                );
            }
            out.push_str("</ul>");
        }
        out.push_str("</div>");
    } else {
        let collisions: Vec<_> = preview
            .conflicts
            .iter()
            .map(|c| (&c.path, c.reason.as_str(), c.arts.as_slice()))
            .collect();
        render_slot_conflict_card(
            out,
            "racial-art-conflict",
            "Racial SlotTree ⊗ Conflict",
            &preview.race_name,
            &preview.stack_expression(),
            "ARTs",
            &collisions,
        );
    }
}

/// Render the live `CreatureBody` summary card showing creature type, `Augmented`
/// subtypes, `counts_as` closure, `Nonability` scores (e.g. Undead `CON = —`),
/// active `RuleLens` CHA-to-HP/Fort vs 3.5e 0-CON-HP projection, cost model,
/// and ordered Inherited → Acquired template timeline.
pub(crate) fn render_creature_body_card(
    out: &mut String,
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    body: Option<&CreatureBody>,
) {
    let fallback_body = if body.is_none() {
        validate_draft_creature_body(pack, draft).ok()
    } else {
        None
    };
    let Some(body) = body.or(fallback_body.as_ref()) else {
        out.push_str("<p class=\"muted\">CreatureBody summary unavailable for the current race/template combination.</p>");
        return;
    };

    let type_line = if body.subtypes.is_empty() {
        body.creature_type.clone()
    } else {
        format!("{} ({})", body.creature_type, body.subtypes.join(", "))
    };
    let family_label = body
        .species_family
        .as_deref()
        .unwrap_or(body.race_name.as_str());
    let counts_as_line = body
        .counts_as
        .iter()
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    let nonabilities_line = if body.nonabilities.is_empty() {
        "None".to_string()
    } else {
        body.nonabilities
            .iter()
            .map(|stat| format!("{stat} = —"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let hp_projection = match (
        body.hp_ability_override.as_deref(),
        body.fort_ability_override.as_deref(),
        body.nonabilities.contains("CON"),
    ) {
        (Some(hp_stat), Some(fort_stat), true) => format!(
            "PF1 RuleLens active: {hp_stat}-to-HP & {fort_stat}-to-Fortitude (replaces nonability CON)"
        ),
        (Some(hp_stat), _, _) => format!("Active RuleLens HP override: {hp_stat}"),
        (None, None, true) => {
            "3.5e RuleLens active: 0 CON bonus HP (nonability CON; no CHA-to-HP override)"
                .to_string()
        }
        _ => "Standard living body: CON governs bonus HP & Fortitude".to_string(),
    };
    let cost_line = match body.cost_model {
        TemplateCostModel::LevelAdjustment => {
            let la = body
                .level_adjustment
                .map(|v| format!("LA {v:+}"))
                .unwrap_or_else(|| "LA —".to_string());
            format!("{la} (3.5e LA model)")
        }
        TemplateCostModel::CrAdjustment => {
            let cr = body
                .cr_adjustment
                .map(|v| format!("CR {v:+}"))
                .unwrap_or_else(|| "CR +0".to_string());
            if body.cr_formula_hints.is_empty() {
                format!("{cr} (PF1 CR model)")
            } else {
                format!(
                    "{cr} (PF1 CR model; hints: {})",
                    body.cr_formula_hints.join("; ")
                )
            }
        }
    };

    out.push_str("<div class=\"creature-body-card\"><h4>Resolved CreatureBody</h4><dl>");
    let _ = write!(
        out,
        "<dt>Species &amp; Branch</dt><dd><strong>{}</strong> · Family: {} · Axis: <span class=\"badge\">{}</span>",
        escape(&body.race_name),
        escape(family_label),
        escape(race_branch_axis_label(body.branch_axis))
    );
    if let Some(ref prog) = body.progression_ref {
        let _ = write!(
            out,
            " · Progression: <span class=\"badge\">{}</span>",
            escape(&format_progression_label(prog))
        );
    }
    out.push_str("</dd>");
    let _ = write!(
        out,
        "<dt>Creature Type &amp; Subtypes</dt><dd><strong>{}</strong> · Size: {}</dd>",
        escape(&type_line),
        escape(&body.size)
    );
    if !body.augmented_subtypes.is_empty() {
        let _ = write!(
            out,
            "<dt>Augmented Heritage</dt><dd><code>{}</code></dd>",
            escape(&body.augmented_subtypes.join(", "))
        );
    }
    let _ = write!(
        out,
        "<dt>Counts As (Ancestry Closure)</dt><dd>{}</dd>",
        escape(&counts_as_line)
    );
    let _ = write!(
        out,
        "<dt>Nonabilities &amp; RuleLens Projection</dt><dd><strong>{}</strong> · {}</dd>",
        escape(&nonabilities_line),
        escape(&hp_projection)
    );
    let _ = write!(
        out,
        "<dt>Template Cost Model</dt><dd>{}</dd>",
        escape(&cost_line)
    );
    if !body.applied_templates.is_empty() {
        out.push_str(
            "<dt>Template Timeline (Inherited → Acquired)</dt><dd><ul class=\"template-timeline\">",
        );
        for rec in &body.applied_templates {
            let stage = match (rec.kind, rec.acquired_at_level) {
                (TemplateKind::Inherited, _) => "Inherited".to_string(),
                (TemplateKind::Acquired, Some(lvl)) => format!("Acquired @L{lvl}"),
                (TemplateKind::Acquired, None) => "Acquired".to_string(),
            };
            let transition = match &rec.prior_creature_type {
                Some(prior) => format!(" ({prior} → {})", rec.resulting_creature_type),
                None => String::new(),
            };
            let _ = write!(
                out,
                "<li><span class=\"badge\">{}</span> <strong>{}</strong>{}</li>",
                escape(&stage),
                escape(&rec.template_id),
                escape(&transition),
            );
        }
        out.push_str("</ul></dd>");
    }
    let active_traits: Vec<String> = body
        .racial_slot_tree
        .nodes
        .values()
        .filter_map(|node| match &node.payload {
            SlotPayload::FeatureGrant(grant) => Some(grant.display_name.clone()),
            _ => None,
        })
        .collect();
    if !active_traits.is_empty() {
        let _ = write!(
            out,
            "<dt>Active Racial Traits</dt><dd>{}</dd>",
            escape(&active_traits.join(", "))
        );
    }
    out.push_str("</dl></div>");
}
