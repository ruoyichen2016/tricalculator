use super::decisions::render_decisions_section;
use super::fcb_and_archetypes::{render_archetypes_section, render_fcb_section};
use crate::form_spec::{DetailsSpec, FieldBuilder, FormSpec, SectionSpec, SelectOption};
use crate::forms::{FormError, FormResult};
use crate::security::{discover_confined_extensions, load_confined_extension};
use crate::ui::escape;
use crate::{AppState, CharacterDraft, Engine};
use pcgen_core::coords::{CutId, LensId};
use pcgen_core::rule_lens::{
    AggLens, ConcentrationLens, ContestLens, CritStackLens, DrClosureLens, FeatCadence,
    HorizonLens, SkillCutLens,
};
use pcgen_core::weapon_modes::DieSizeChart;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

#[derive(Default, Deserialize)]
pub(crate) struct CharacterRouteQuery {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub flash: Option<u64>,
}

fn horizon_preset_key(horizon: Option<&HorizonLens>) -> &'static str {
    match horizon {
        None => "inherit",
        Some(h) if *h == HorizonLens::dnd30() => "dnd30",
        Some(h) if *h == HorizonLens::dnd35() => "dnd35",
        Some(h) if *h == HorizonLens::pf1_core() => "pf1_core",
        Some(h) if *h == HorizonLens::pf1_unchained() => "pf1_unchained",
        Some(_) => "custom",
    }
}

/// Render `#lenses`, `#fcb`, `#archetypes`, and `#decisions` sections inside `/build`.
pub(crate) fn render_lens_and_decisions_sections(
    out: &mut String,
    state: &AppState,
    id: &str,
    draft: &CharacterDraft,
    engine: &Engine,
    level: u32,
) {
    render_lens_section(out, state, id, draft, engine, level);
    render_fcb_section(out, id, draft, engine, level);
    render_archetypes_section(out, id, draft, engine, level);
    render_decisions_section(out, "/build", id, draft, level);
}

fn render_lens_section(
    out: &mut String,
    state: &AppState,
    id: &str,
    draft: &CharacterDraft,
    engine: &Engine,
    level: u32,
) {
    let rev = draft.class_play.revision;
    let effective = engine.effective_rule_lens(draft);
    let campaign_default = engine.pack().active_rule_lens();
    let horizon_mode = if draft.horizon_lens.is_some() {
        "Per-character override active"
    } else {
        "Inheriting active campaign profile default"
    };

    SectionSpec::new("lenses", "RuleLens, HorizonLens & opt-in extensions").render(out, |out| {
        let _ = write!(
            out,
            "<p class=\"lens-summary\">Active lens: <strong>{}</strong> · HorizonLens: <strong>{}</strong> (skill cut <code>{}</code>, contest <code>{:?}</code>, feats <code>{:?}</code>)</p>",
            escape(effective.id.as_str()),
            escape(horizon_mode),
            escape(effective.horizon.skill_cut.cut_id.as_str()),
            effective.horizon.contest,
            effective.horizon.feat_cadence,
        );

        let mut lens_options = vec![SelectOption::new(
            "",
            format!("Campaign profile default ({})", campaign_default.id),
        )
        .selected(draft.active_lens_id.is_none())];
        for lens_id in engine.pack().rule_lenses.keys() {
            let selected = draft.active_lens_id.as_ref() == Some(lens_id);
            lens_options
                .push(SelectOption::new(lens_id.as_str(), lens_id.as_str()).selected(selected));
        }

        let preset_key = horizon_preset_key(draft.horizon_lens.as_ref());
        let horizon_presets = [
            (
                "inherit",
                "Inherit active campaign profile HorizonLens (default)",
            ),
            ("dnd30", "D&D 3.0e HorizonLens"),
            ("dnd35", "D&D 3.5e HorizonLens"),
            (
                "pf1_core",
                "Pathfinder 1e Core HorizonLens (35 skills, CMB/CMD, feats every 2)",
            ),
            (
                "pf1_unchained",
                "Pathfinder 1e Unchained HorizonLens (12 skills, fractional BAB/saves)",
            ),
            ("custom", "Custom per-axis HorizonLens override"),
        ]
        .into_iter()
        .map(|(val, label)| SelectOption::new(val, label).selected(preset_key == val))
        .collect::<Vec<_>>();

        let cur_h = &effective.horizon;
        let contest_opts = [
            (
                "dnd35_opposed",
                "3.5e Opposed Checks (Grapple replaces attack; Sunder standard)",
            ),
            (
                "pf1_cmb_cmd",
                "PF1 CMB/CMD (Disarm/Sunder/Trip replace attack)",
            ),
        ]
        .into_iter()
        .map(|(v, l)| {
            let sel = (v == "dnd35_opposed" && cur_h.contest == ContestLens::Dnd35Opposed)
                || (v == "pf1_cmb_cmd" && cur_h.contest == ContestLens::Pf1CmbCmd);
            SelectOption::new(v, l).selected(sel)
        })
        .collect::<Vec<_>>();

        let feat_opts = [
            ("every3_levels", "Every 3 levels (3.5e: 1, 3, 6, 9, ...)"),
            ("every2_levels", "Every odd level (PF1: 1, 3, 5, 7, ...)"),
        ]
        .into_iter()
        .map(|(v, l)| {
            let sel = (v == "every3_levels" && cur_h.feat_cadence == FeatCadence::Every3Levels)
                || (v == "every2_levels" && cur_h.feat_cadence == FeatCadence::Every2Levels);
            SelectOption::new(v, l).selected(sel)
        })
        .collect::<Vec<_>>();

        let agg_opts = [
            ("tabular_per_class", "Tabular per class"),
            (
                "fractional_unified",
                "Fractional unified (UA / PF1 Unchained)",
            ),
            ("gestalt_frame_max", "Gestalt per-frame max"),
        ]
        .into_iter()
        .map(|(v, l)| {
            let sel = (v == "tabular_per_class" && cur_h.aggregation == AggLens::TabularPerClass)
                || (v == "fractional_unified" && cur_h.aggregation == AggLens::FractionalUnified)
                || (v == "gestalt_frame_max" && cur_h.aggregation == AggLens::GestaltFrameMax);
            SelectOption::new(v, l).selected(sel)
        })
        .collect::<Vec<_>>();

        let mut cut_options: Vec<SelectOption> = engine
            .pack()
            .skill_cuts
            .keys()
            .map(|cut_id| {
                SelectOption::new(cut_id.as_str(), cut_id.as_str())
                    .selected(cur_h.skill_cut.cut_id == *cut_id)
            })
            .collect();
        if cut_options.is_empty() {
            cut_options.push(
                SelectOption::new(
                    cur_h.skill_cut.cut_id.as_str(),
                    cur_h.skill_cut.cut_id.as_str(),
                )
                .selected(true),
            );
        }

        let lens_form = FormSpec::new("lens_settings", "Save RuleLens & HorizonLens")
            .action("/build")
            .hidden("level", level.to_string())
            .div("grid", |g| {
                g.select("Active RuleLens", "active_lens_id", lens_options)
                    .select("HorizonLens override", "horizon_preset", horizon_presets)
                    .select("Custom: Skill cut", "horizon_skill_cut", cut_options)
                    .select("Custom: Maneuver contest", "horizon_contest", contest_opts)
                    .select("Custom: Feat cadence", "horizon_feat_cadence", feat_opts)
                    .select(
                        "Custom: BAB/Save aggregation",
                        "horizon_aggregation",
                        agg_opts,
                    )
            });

        DetailsSpec::new("Configure RuleLens & per-character HorizonLens override")
            .open(draft.horizon_lens.is_some() || draft.active_lens_id.is_some())
            .render_form(out, id, rev, &lens_form);

        render_extension_mount_panel(out, state, id, rev, level);
    });
}

fn render_extension_mount_panel(
    out: &mut String,
    state: &AppState,
    id: &str,
    rev: u64,
    level: u32,
) {
    let discovered = discover_confined_extensions(&state.config);
    let mounted_manifests = state.mounted_extension_manifests();
    let mounted_ids: BTreeSet<&str> = mounted_manifests
        .iter()
        .map(|m| m.pack_id.as_str())
        .collect();

    DetailsSpec::new("Opt-in external extension packs").render(out, |out| {
        if discovered.is_empty() {
            out.push_str("<p class=\"muted\">No external extension packs discovered under <code>extensions/</code>.</p>");
            return;
        }
        out.push_str("<ul class=\"extension-list\">");
        for ext in &discovered {
            let pid = ext.manifest.pack_id.as_str();
            let is_mounted = mounted_ids.contains(pid);
            let status_badge = if is_mounted {
                "Mounted"
            } else {
                "Unmounted (opt-in)"
            };
            let lenses_text = ext
                .manifest
                .lenses
                .iter()
                .map(LensId::as_str)
                .collect::<Vec<_>>()
                .join(", ");
            let _ = write!(
                out,
                "<li><strong>{}</strong> (v{}) · <span class=\"badge\">{}</span> · Lenses: <code>{}</code><p class=\"muted\">{}</p>",
                escape(pid),
                escape(&ext.manifest.semver),
                escape(status_badge),
                escape(&lenses_text),
                escape(&ext.manifest.description),
            );
            if is_mounted {
                FormSpec::new("unmount_extension", "Unmount extension")
                    .action("/build")
                    .hidden("level", level.to_string())
                    .hidden("pack_id", pid)
                    .render(out, id, rev);
            } else {
                FormSpec::new("mount_extension", "Mount extension")
                    .action("/build")
                    .hidden("level", level.to_string())
                    .hidden("pack_id", pid)
                    .render(out, id, rev);
            }
            out.push_str("</li>");
        }
        out.push_str("</ul>");
    });
}

/// Apply `op=lens_settings` submitted from `/build`.
pub(crate) fn apply_lens_settings(
    draft: &mut CharacterDraft,
    engine: &Engine,
    f: &BTreeMap<String, String>,
) -> FormResult<()> {
    let active_lens_raw = f.get("active_lens_id").map(|s| s.trim()).unwrap_or("");
    if active_lens_raw.is_empty() {
        draft.active_lens_id = None;
    } else {
        let lens_id = LensId::new(active_lens_raw);
        if !engine.pack().rule_lenses.is_empty()
            && !engine.pack().rule_lenses.contains_key(&lens_id)
        {
            return Err(FormError::invalid_field(format!(
                "Unknown or unmounted rule lens `{active_lens_raw}`"
            )));
        }
        draft.active_lens_id = Some(lens_id);
    }

    let preset = f
        .get("horizon_preset")
        .map(|s| s.trim())
        .unwrap_or("inherit");
    draft.horizon_lens = match preset {
        "" | "inherit" => None,
        "dnd30" => Some(HorizonLens::dnd30()),
        "dnd35" => Some(HorizonLens::dnd35()),
        "pf1_core" => Some(HorizonLens::pf1_core()),
        "pf1_unchained" => Some(HorizonLens::pf1_unchained()),
        "custom" => Some(parse_custom_horizon(engine, draft, f)?),
        other => {
            return Err(FormError::invalid_field(format!(
                "Unsupported HorizonLens preset `{other}`"
            )));
        }
    };
    Ok(())
}

fn parse_custom_horizon(
    engine: &Engine,
    draft: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<HorizonLens> {
    let mut base = engine.effective_rule_lens(draft).horizon;
    if let Some(cut) = f
        .get("horizon_skill_cut")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
    {
        let cut_id = CutId::new(cut);
        let is_builtin = matches!(cut, "dnd30" | "dnd35" | "pf1_core" | "pf1_unchained");
        let known = engine.pack().skill_cuts.contains_key(&cut_id);
        if (!engine.pack().skill_cuts.is_empty() && !known)
            || (engine.pack().skill_cuts.is_empty() && !is_builtin)
        {
            return Err(FormError::invalid_field(format!(
                "Unknown or unmounted skill cut `{cut}`"
            )));
        }
        base.skill_cut = SkillCutLens::new(cut_id);
    }
    if let Some(contest) = f.get("horizon_contest").map(|s| s.trim()) {
        base.contest = match contest {
            "dnd35_opposed" => ContestLens::Dnd35Opposed,
            "pf1_cmb_cmd" => ContestLens::Pf1CmbCmd,
            "" => base.contest,
            other => {
                return Err(FormError::invalid_field(format!(
                    "Invalid contest axis `{other}`"
                )));
            }
        };
    }
    if let Some(cadence) = f.get("horizon_feat_cadence").map(|s| s.trim()) {
        base.feat_cadence = match cadence {
            "every3_levels" => FeatCadence::Every3Levels,
            "every2_levels" => FeatCadence::Every2Levels,
            "" => base.feat_cadence,
            other => {
                return Err(FormError::invalid_field(format!(
                    "Invalid feat cadence `{other}`"
                )));
            }
        };
    }
    if let Some(agg) = f.get("horizon_aggregation").map(|s| s.trim()) {
        base.aggregation = match agg {
            "tabular_per_class" => AggLens::TabularPerClass,
            "fractional_unified" => AggLens::FractionalUnified,
            "gestalt_frame_max" => AggLens::GestaltFrameMax,
            "" => base.aggregation,
            other => {
                return Err(FormError::invalid_field(format!(
                    "Invalid aggregation axis `{other}`"
                )));
            }
        };
    }
    if let Some(crit) = f.get("horizon_crit_stack").map(|s| s.trim()) {
        base.crit_stack = match crit {
            "non_stacking" => CritStackLens::NonStacking,
            "additive_d20_mult" => CritStackLens::AdditiveD20Mult,
            "" => base.crit_stack,
            other => {
                return Err(FormError::invalid_field(format!(
                    "Invalid crit_stack axis `{other}`"
                )));
            }
        };
    }
    if let Some(die) = f.get("horizon_die_size_chart").map(|s| s.trim()) {
        base.die_size_chart = match die {
            "dnd35_dmg" => DieSizeChart::Dnd35Dmg,
            "pf1_unified2015" => DieSizeChart::Pf1Unified2015,
            "" => base.die_size_chart,
            other => {
                return Err(FormError::invalid_field(format!(
                    "Invalid die_size_chart axis `{other}`"
                )));
            }
        };
    }
    if let Some(conc) = f.get("horizon_concentration").map(|s| s.trim()) {
        base.concentration = match conc {
            "skill_on_demand" => ConcentrationLens::SkillOnDemand,
            "caster_check" => ConcentrationLens::CasterCheck,
            "" => base.concentration,
            other => {
                return Err(FormError::invalid_field(format!(
                    "Invalid concentration axis `{other}`"
                )));
            }
        };
    }
    if let Some(dr) = f.get("horizon_dr_closure").map(|s| s.trim()) {
        base.dr_closure = match dr {
            "dnd35_strict" => DrClosureLens::Dnd35Strict,
            "pf1_enhancement_closure" => DrClosureLens::Pf1EnhancementClosure,
            "" => base.dr_closure,
            other => {
                return Err(FormError::invalid_field(format!(
                    "Invalid dr_closure axis `{other}`"
                )));
            }
        };
    }
    Ok(base)
}

/// Mount or unmount an opt-in external extension pack on `state`.
pub(crate) fn apply_extension_mount_op(
    state: &AppState,
    op: &str,
    f: &BTreeMap<String, String>,
) -> FormResult<String> {
    let pack_id = f
        .get("pack_id")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| FormError::invalid_field("Missing extension pack_id"))?;
    match op {
        "mount_extension" => {
            let loaded = load_confined_extension(&state.config, pack_id)?;
            let mounted_id = loaded.manifest.pack_id.as_str().to_string();
            let lens_count = loaded.manifest.lenses.len();
            state.mount_extension(loaded);
            Ok(format!(
                "Mounted opt-in extension `{mounted_id}` ({lens_count} lens(es))."
            ))
        }
        "unmount_extension" => {
            if state.unmount_extension(pack_id) {
                Ok(format!("Unmounted extension `{pack_id}`."))
            } else {
                Err(FormError::not_found(format!(
                    "Extension `{pack_id}` is not currently mounted"
                )))
            }
        }
        other => Err(FormError::invalid_field(format!(
            "Unsupported extension op `{other}`"
        ))),
    }
}
