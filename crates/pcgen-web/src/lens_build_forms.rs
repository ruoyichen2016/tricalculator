//! Zero-JS `FormSpec` UI & HTTP routes for:
//! - Active `RuleLens` switching and optional per-character `HorizonLens` override on `/build`
//! - Opt-in external extension pack mounting / unmounting (`extensions/<pack_id>/`)
//! - Per-level fractional Favored Class Bonus (`FCB`) selection & cumulative progress tables
//! - Multi-archetype `SlotTree ⊗` conflict preview on `/build` and `/editor`
//! - Generic decision-slot & Shaman `DailyRest` rebind forms (`decision_forms`) on `/build` and `/decisions`
//! - Interactive PF1 & hybrid encounter controls (`WieldTopology`, Brawler *Martial Flexibility*,
//!   Skald *Inspired Rage* party `AuraConsent` matrix, and generic mechanism cards) on `/play-cards`

use crate::decision_forms::{
    render_daily_rest_rebind_panel, render_decision_panel, DecisionFormTarget,
};
use crate::form_spec::{
    DetailsSpec, FieldBuilder, FieldSpec, FormSpec, SectionSpec, SelectGroup, SelectOption,
};
use crate::forms::{FormError, FormResult};
use crate::play_card_forms::{
    render_aura_consent_matrix_panel, render_martial_flexibility_panel, render_mechanism_desk,
    render_wield_topology_panel, AuraConsentMatrixView, MartialFlexPanelView, PartyAllyConsentRow,
    PlayCardFormTarget, WeaponModeCardRow,
};
use crate::security::{discover_confined_extensions, load_confined_extension};
use crate::ui::{escape, url};
use crate::{character_context, AppState, CharacterDraft, Engine};
use axum::extract::{Query, State};
use axum::Form;
use pcgen_builder::wield_eval::{
    evaluate_weapon_modes, evaluate_wield_topology, query_off_turn_melee_reaction, try_switch_grip,
    OffTurnReactionQuery, WeaponEvalContext, WieldTopologyState,
};
use pcgen_builder::{
    effective_favored_class_lens, evaluate_draft_fcbs, format_fcb_diagnostic,
    format_fcb_progress_label, group_races_by_family, normalize_class_family, parse_fcb_slope,
    preview_archetype_stack, preview_draft_archetypes, preview_racial_art_stack,
    validate_and_merge_fcb_choices, validate_draft_creature_body, ArchetypeStackPreview,
    FcbValidationContext, RaceBranchEntry, RaceFamilyTree, RacialArtStackPreview,
};
use pcgen_core::abstract_values::{CritProfile, D20Mult, DiceTerm};
use pcgen_core::coords::{AuraSourceKey, ChannelId, CutId, FcbOptionId, LeaseId, LensId, SlotPath};
use pcgen_core::creature_body::{
    AcquiredTemplateStep, CreatureBody, RaceBranchAxis, TemplateCostModel,
};
use pcgen_core::decisions::{
    DecisionBinding, DecisionRecord, FcbChoice, FcbChoiceTarget, RebindCadence as RecordCadence,
    UnboundPolicy,
};
use pcgen_core::domain::{RaceDefinition, TemplateKind};
use pcgen_core::encounter_ledger::{AcquireLeaseRequest, ActiveAuraState};
use pcgen_core::mechanisms::{
    ActionEconomyCost, ActorId, AuraConsent, ChoiceItem, ConcurrencyGroupId, ConcurrencySlot,
    DecisionSlotSpec, MechanismId, PoolResetCadence, RebindCadence as FormCadence, ReplacePolicy,
};
use pcgen_core::monster_progression::{MonsterChassisKind, MonsterProgressionRef};
use pcgen_core::rule_lens::{
    AggLens, ConcentrationLens, ContestLens, CritStackLens, DrClosureLens, FavoredClassLens,
    FeatCadence, HorizonLens, SkillCutLens,
};
use pcgen_core::slot_algebra::SlotPayload;
use pcgen_core::weapon_modes::{
    AttackDelivery, CreatureSize, DieSizeChart, DrawAction, PostThrowState, WeaponSpec,
    WeaponUsageMode, WieldTopology,
};
use pcgen_core::CompiledRulePack;
use pcgen_engine::mechanism_vm::{
    evaluate_mechanism_desk, ActiveLeaseSummary, MechanismEvalContext,
};
use pcgen_engine::EngineError;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

const SHAMAN_SPIRIT_OPTIONS: &[(&str, &str, &str)] = &[
    ("battle", "Battle", "Battle Master & combat buffs"),
    ("bones", "Bones", "Necromancy & incorporeal wards"),
    ("flame", "Flame", "Fire magic & Cinder Dance"),
    ("heavens", "Heavens", "Starlight & illusion hexes"),
    ("life", "Life", "Channel Positive Energy & healing"),
    ("lore", "Lore", "Arcane Enlightenment & knowledge"),
    ("mammoth", "Mammoth", "Strength surges & beast power"),
    ("nature", "Nature", "Animal affinity & entangling roots"),
    ("slums", "Slums", "Urban stealth & ward magic"),
    ("stone", "Stone", "DR, earth glide & stone shape"),
    ("waves", "Waves", "Cold/water control & fluid travel"),
    ("wind", "Wind", "Air barrier, flight & lightning"),
];

const SHAMAN_WANDERING_HEX_OPTIONS: &[(&str, &str, &str)] = &[
    (
        "arcane_enlightenment",
        "Arcane Enlightenment",
        "Prepare Wizard/Sorcerer spells",
    ),
    (
        "battle_master",
        "Battle Master",
        "Extra AoOs & Weapon Specialization",
    ),
    (
        "cinder_dance",
        "Cinder Dance",
        "+10 ft. base speed & difficult terrain",
    ),
    (
        "evil_eye",
        "Evil Eye",
        "Penalty to AC, attacks, saves, or skills",
    ),
    (
        "fortune",
        "Fortune",
        "Roll twice and take the better result",
    ),
    ("healing", "Healing", "Cure wounds as a standard action"),
    (
        "misfortune",
        "Misfortune",
        "Target rolls twice and takes worse result",
    ),
    (
        "protective_luck",
        "Protective Luck",
        "Attackers roll twice vs ally",
    ),
    ("secret", "Secret", "Bonus metamagic feat"),
    ("slumber", "Slumber", "Put a target to sleep"),
    ("ward", "Ward", "+2 deflection AC & resistance saves"),
];

const FLEX_COMBAT_FEATS: &[(&str, &str, &[&str])] = &[
    ("Power Attack", "Power Attack", &[]),
    ("Cleave", "Cleave [prereq: Power Attack]", &["Power Attack"]),
    ("Great Cleave", "Great Cleave [prereq: Cleave]", &["Cleave"]),
    ("Combat Expertise", "Combat Expertise", &[]),
    (
        "Improved Trip",
        "Improved Trip [prereq: Combat Expertise]",
        &["Combat Expertise"],
    ),
    (
        "Greater Trip",
        "Greater Trip [prereq: Improved Trip]",
        &["Improved Trip"],
    ),
    (
        "Improved Disarm",
        "Improved Disarm [prereq: Combat Expertise]",
        &["Combat Expertise"],
    ),
    ("Dodge", "Dodge", &[]),
    ("Mobility", "Mobility [prereq: Dodge]", &["Dodge"]),
    (
        "Spring Attack",
        "Spring Attack [prereq: Mobility]",
        &["Mobility"],
    ),
    ("Blind-Fight", "Blind-Fight", &[]),
    ("Dedicated Adversary", "Dedicated Adversary", &[]),
    ("Step Up", "Step Up", &[]),
    ("Improved Initiative", "Improved Initiative", &[]),
];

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
        if !preview.removed_paths.is_empty() {
            let paths: Vec<&str> = preview.removed_paths.iter().map(SlotPath::as_str).collect();
            let _ = write!(
                out,
                "<p class=\"muted\">Removed slots: <code>{}</code></p>",
                escape(&paths.join(", "))
            );
        }
        out.push_str("</div>");
    } else {
        let _ = write!(
            out,
            r#"<div class="notice error archetype-stack-conflict" role="alert"><strong>SlotTree ⊗ Conflict ({}):</strong> {} <span>{}</span><ul>"#,
            escape(&preview.class_id),
            crate::ui::decision_badge_html(crate::forms::NoticeBadge::Rejected),
            escape(&preview.stack_expression()),
        );
        for conflict in &preview.conflicts {
            let _ = write!(
                out,
                "<li>Collision at <code>{}</code>: {} — conflicting archetypes: <strong>{}</strong></li>",
                escape(conflict.path.as_str()),
                escape(&conflict.reason),
                escape(&conflict.archetypes.join(", ")),
            );
        }
        out.push_str("</ul></div>");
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

fn to_form_cadence(cadence: RecordCadence) -> FormCadence {
    match cadence {
        RecordCadence::BuildPermanent => FormCadence::BuildPermanent,
        RecordCadence::DailyRest => FormCadence::DailyRest,
        RecordCadence::EncounterTimed => FormCadence::EncounterTimed,
    }
}

fn populate_catalog_options_for_slot(slot_id: &str, spec: &mut DecisionSlotSpec) {
    let lower = slot_id.to_ascii_lowercase();
    let catalog = if lower.contains("spirit") {
        Some(SHAMAN_SPIRIT_OPTIONS)
    } else if lower.contains("wandering_hex") || lower.ends_with(".hex") || lower == "hex" {
        Some(SHAMAN_WANDERING_HEX_OPTIONS)
    } else {
        None
    };
    if let Some(items) = catalog {
        for &(value, label, summary) in items {
            if !spec
                .options
                .iter()
                .any(|o| o.value.eq_ignore_ascii_case(value))
            {
                spec.options
                    .push(ChoiceItem::new(value, label).with_summary(summary));
            }
        }
    }
}

fn build_decision_slots_for_draft(
    draft: &CharacterDraft,
) -> (Vec<DecisionSlotSpec>, BTreeMap<String, Vec<String>>) {
    let mut slots = Vec::new();
    let mut bindings = BTreeMap::new();
    for record in &draft.decisions {
        let slot_id = record.slot_path.as_str().to_string();
        let current_values: Vec<String> = record
            .binding
            .values()
            .into_iter()
            .map(str::to_string)
            .collect();
        let mut spec = DecisionSlotSpec::new(
            slot_id.clone(),
            slot_id.clone(),
            to_form_cadence(record.cadence),
            current_values.len().max(1) as u32,
        );
        spec.allow_unbound_no_op = record.unbound_policy.allows_unbound_noop();
        spec.distinct_from = record
            .distinct_from
            .iter()
            .map(|p| p.as_str().to_string())
            .collect();
        for val in &current_values {
            if !val.is_empty() {
                spec.options.push(ChoiceItem::new(val.clone(), val.clone()));
            }
        }
        populate_catalog_options_for_slot(&slot_id, &mut spec);
        bindings.insert(slot_id, current_values);
        slots.push(spec);
    }
    (slots, bindings)
}

fn build_daily_rest_slots_for_draft(
    draft: &CharacterDraft,
    all_slots: &[DecisionSlotSpec],
) -> (Vec<DecisionSlotSpec>, Vec<String>) {
    let mut daily_slots: Vec<DecisionSlotSpec> = all_slots
        .iter()
        .filter(|s| s.cadence == FormCadence::DailyRest)
        .cloned()
        .collect();
    let permanent_ids: Vec<String> = draft
        .decisions
        .iter()
        .filter(|rec| rec.cadence == RecordCadence::BuildPermanent)
        .map(|rec| rec.slot_path.as_str().to_string())
        .collect();

    let is_shaman = draft.level_in_class("Shaman") > 0
        || draft.decisions.iter().any(|d| {
            let s = d.slot_path.as_str();
            s.contains("wandering_spirit")
                || s.contains("wandering_hex")
                || s.contains("primary_spirit")
        });

    if is_shaman {
        if !daily_slots.iter().any(|s| s.slot_id == "wandering_spirit") {
            let mut spirit_slot = DecisionSlotSpec::new(
                "wandering_spirit",
                "Wandering Spirit",
                FormCadence::DailyRest,
                1,
            );
            spirit_slot.prompt =
                "Rebind Shaman Wandering Spirit after daily meditation (distinct from primary_spirit)."
                    .to_string();
            spirit_slot.distinct_from.push("primary_spirit".to_string());
            spirit_slot.allow_unbound_no_op = true;
            populate_catalog_options_for_slot("wandering_spirit", &mut spirit_slot);
            daily_slots.push(spirit_slot);
        }
        if !daily_slots.iter().any(|s| s.slot_id == "wandering_hex") {
            let mut hex_slot =
                DecisionSlotSpec::new("wandering_hex", "Wandering Hex", FormCadence::DailyRest, 1);
            hex_slot.prompt = "Rebind Shaman Wandering Hex after daily meditation.".to_string();
            hex_slot.allow_unbound_no_op = true;
            populate_catalog_options_for_slot("wandering_hex", &mut hex_slot);
            daily_slots.push(hex_slot);
        }
    }

    (daily_slots, permanent_ids)
}

fn render_decisions_section(
    out: &mut String,
    action_url: &str,
    id: &str,
    draft: &CharacterDraft,
    level: u32,
) {
    let (slots, bindings) = build_decision_slots_for_draft(draft);
    let target = DecisionFormTarget::new(
        format!("{action_url}?level={level}"),
        id,
        draft.class_play.revision,
        "bind_decision",
    );
    render_decision_panel(
        out,
        "decisions",
        "Decision slot bindings",
        &target,
        &slots,
        &bindings,
    );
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

fn extract_decision_values(slot_id: &str, f: &BTreeMap<String, String>) -> Vec<String> {
    let single_key = format!("decision_{slot_id}");
    let mut values = Vec::new();
    if let Some(val) = f.get(&single_key) {
        let trimmed = val.trim();
        if !trimmed.is_empty() {
            values.push(trimmed.to_string());
        }
    } else {
        let prefix = format!("decision_{slot_id}_");
        let mut indexed: Vec<(usize, String)> = f
            .iter()
            .filter_map(|(k, v)| {
                let idx = k.strip_prefix(&prefix)?.parse::<usize>().ok()?;
                let trimmed = v.trim();
                (!trimmed.is_empty()).then_some((idx, trimmed.to_string()))
            })
            .collect();
        indexed.sort_by_key(|(idx, _)| *idx);
        values.extend(indexed.into_iter().map(|(_, v)| v));
    }
    values
}

fn check_distinct_peers(
    draft: &CharacterDraft,
    slot_path: &SlotPath,
    existing_idx: Option<usize>,
    implicit_distinct: &[SlotPath],
    bound_vals: &[&str],
) -> FormResult<()> {
    if bound_vals.is_empty() {
        return Ok(());
    }
    let mut distinct_peers: BTreeSet<SlotPath> = existing_idx
        .map(|idx| draft.decisions[idx].distinct_from.clone())
        .unwrap_or_default();
    for p in implicit_distinct {
        distinct_peers.insert(p.clone());
    }
    for (peer_idx, peer) in draft.decisions.iter().enumerate() {
        if Some(peer_idx) == existing_idx {
            continue;
        }
        let mutually_distinct =
            distinct_peers.contains(&peer.slot_path) || peer.distinct_from.contains(slot_path);
        if !mutually_distinct {
            continue;
        }
        let peer_vals = peer.binding.values();
        for val in bound_vals {
            if peer_vals
                .iter()
                .any(|peer_val| peer_val.eq_ignore_ascii_case(val))
            {
                return Err(FormError::Engine(EngineError::rule_failure(format!(
                    "Decision slot `{}` cannot bind `{val}` because it must be distinct from `{}`",
                    slot_path, peer.slot_path
                ))));
            }
        }
    }
    Ok(())
}

/// Apply `op=bind_decision` submitted from `/build` or `/decisions` with typed [`FormResult`].
pub(crate) fn apply_bind_decision_typed(
    draft: &mut CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<()> {
    let slot_id = f
        .get("slot_id")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| FormError::Engine(EngineError::invalid_input("Missing slot_id")))?;
    let values = extract_decision_values(slot_id, f);
    let slot_path = SlotPath::new(slot_id);
    let binding = match values.len() {
        0 => DecisionBinding::UnboundNoOp,
        1 => DecisionBinding::Bound(values.into_iter().next().unwrap_or_default()),
        _ => DecisionBinding::BoundChain(values),
    };

    let existing_idx = draft
        .decisions
        .iter()
        .position(|rec| rec.slot_path == slot_path);

    if let Some(idx) = existing_idx {
        if binding == DecisionBinding::UnboundNoOp
            && !draft.decisions[idx].unbound_policy.allows_unbound_noop()
        {
            return Err(FormError::Engine(EngineError::rule_failure(format!(
                "Decision slot `{slot_id}` is required and cannot be cleared"
            ))));
        }
    }

    let bound_vals = binding.values();
    check_distinct_peers(draft, &slot_path, existing_idx, &[], &bound_vals)?;

    if let Some(idx) = existing_idx {
        draft.decisions[idx].binding = binding;
    } else {
        let cadence = match f.get("cadence").map(|s| s.trim()) {
            Some("Daily rest") | Some("daily_rest") => RecordCadence::DailyRest,
            Some("Encounter timed") | Some("encounter_timed") => RecordCadence::EncounterTimed,
            _ => RecordCadence::BuildPermanent,
        };
        draft.decisions.push(DecisionRecord {
            slot_path,
            owner_class_id: None,
            acquired_at_level: draft.total_level().max(1),
            cadence,
            lease_id: None,
            binding,
            unbound_policy: UnboundPolicy::AllowUnboundNoOp,
            distinct_from: BTreeSet::new(),
        });
    }
    Ok(())
}

/// Apply `op=daily_rebind` (Shaman *Wandering Spirit / Wandering Hex*) on `/decisions`,
/// strictly enforcing `DailyRest` cadence and preserving `BuildPermanent` immutability.
pub(crate) fn apply_daily_rebind(
    draft: &mut CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<String> {
    let slot_id = f
        .get("slot_id")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| FormError::Engine(EngineError::invalid_input("Missing slot_id")))?;
    let slot_path = SlotPath::new(slot_id);
    let existing_idx = draft
        .decisions
        .iter()
        .position(|rec| rec.slot_path == slot_path);

    if let Some(idx) = existing_idx {
        match draft.decisions[idx].cadence {
            RecordCadence::BuildPermanent => {
                return Err(FormError::Engine(EngineError::rule_failure(format!(
                    "Decision slot `{slot_id}` has BuildPermanent cadence and is immutable during Daily Rest"
                ))));
            }
            RecordCadence::EncounterTimed => {
                return Err(FormError::Engine(EngineError::rule_failure(format!(
                    "Decision slot `{slot_id}` is EncounterTimed and cannot be rebound via Daily Rest"
                ))));
            }
            RecordCadence::DailyRest => {}
        }
    }

    let values = extract_decision_values(slot_id, f);
    let binding = match values.len() {
        0 => DecisionBinding::UnboundNoOp,
        1 => DecisionBinding::Bound(values.into_iter().next().unwrap_or_default()),
        _ => DecisionBinding::BoundChain(values),
    };

    if let Some(idx) = existing_idx {
        if binding == DecisionBinding::UnboundNoOp
            && !draft.decisions[idx].unbound_policy.allows_unbound_noop()
        {
            return Err(FormError::Engine(EngineError::rule_failure(format!(
                "DailyRest slot `{slot_id}` is required and cannot be cleared"
            ))));
        }
    }

    let implicit_distinct = if slot_id == "wandering_spirit" {
        vec![SlotPath::new("primary_spirit")]
    } else {
        Vec::new()
    };
    let bound_vals = binding.values();
    check_distinct_peers(
        draft,
        &slot_path,
        existing_idx,
        &implicit_distinct,
        &bound_vals,
    )?;

    let display_val = match &binding {
        DecisionBinding::Bound(v) => v.clone(),
        DecisionBinding::BoundChain(chain) => chain.join(" -> "),
        DecisionBinding::UnboundNoOp => "Unbound".to_string(),
    };
    if let Some(idx) = existing_idx {
        draft.decisions[idx].binding = binding;
    } else {
        let mut distinct_from = BTreeSet::new();
        for p in implicit_distinct {
            distinct_from.insert(p);
        }
        draft.decisions.push(DecisionRecord {
            slot_path,
            owner_class_id: Some("Shaman".to_string()),
            acquired_at_level: draft.total_level().max(1),
            cadence: RecordCadence::DailyRest,
            lease_id: None,
            binding,
            unbound_policy: UnboundPolicy::AllowUnboundNoOp,
            distinct_from,
        });
    }
    Ok(format!(
        "DailyRest rebind saved for `{slot_id}` -> {display_val}."
    ))
}

/// Apply `op=daily_reset` on `/decisions`: clears ONLY `DailyRest` decision slots
/// and resets daily encounter pools/locks while keeping `BuildPermanent` slots untouched.
pub(crate) fn apply_daily_reset(draft: &mut CharacterDraft) -> FormResult<String> {
    let mut reset_count = 0usize;
    let mut permanent_count = 0usize;
    for rec in &mut draft.decisions {
        match rec.cadence {
            RecordCadence::DailyRest => {
                rec.binding = DecisionBinding::UnboundNoOp;
                reset_count = reset_count.saturating_add(1);
            }
            RecordCadence::BuildPermanent => {
                permanent_count = permanent_count.saturating_add(1);
            }
            RecordCadence::EncounterTimed => {}
        }
    }
    draft
        .encounter_ledger
        .reset_cadence(PoolResetCadence::Daily);
    Ok(format!(
        "Daily Rest complete: reset {reset_count} DailyRest slot(s) and daily locks; preserved {permanent_count} BuildPermanent slot(s)."
    ))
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

/// Render inline generic `play_card_forms` mechanism desk on `/class-play` whenever
/// the character's `EncounterLedger` holds active clocks, leases, auras, or conditions.
pub(crate) fn render_inline_play_cards(out: &mut String, id: &str, draft: &CharacterDraft) {
    let ledger = &draft.encounter_ledger;
    let has_ledger_activity = !ledger.active_auras.is_empty()
        || !ledger.timed_overlays.is_empty()
        || !ledger.sustained_clocks.is_empty()
        || !ledger.conditions.is_empty();
    if !has_ledger_activity {
        return;
    }
    let actor = ActorId::new("self");
    let known = vec![actor.clone()];
    let owned = BTreeSet::new();
    let catalogs = BTreeMap::new();
    let desk = evaluate_mechanism_desk(&MechanismEvalContext {
        actor: &actor,
        mechanisms: &[],
        ledger,
        known_actors: &known,
        owned_features: &owned,
        flex_catalogs: &catalogs,
    });
    let target = PlayCardFormTarget::new("/play-cards", id, draft.class_play.revision);
    render_mechanism_desk(out, &target, &desk);
}

/// Dedicated zero-JS `GET /decisions?id=<id>` route wrapping [`crate::decision_forms`].
pub(crate) async fn decisions_page(
    State(state): State<AppState>,
    Query(q): Query<CharacterRouteQuery>,
) -> axum::response::Response {
    let flash = state.flash.take(q.flash);
    let id = q.id.clone();
    crate::ui::render_blocking(crate::ui::Page::Studio, id, "Decision Slots", move || {
        let mut out = crate::ui::start(
            crate::ui::Page::Studio,
            &q.id,
            "Decision Slots",
            "Bind permanent, daily-rest (Shaman Wandering Spirit/Hex), and encounter-timed decision slots.",
            &[
                ("decisions", "Decision slots"),
                ("daily-rest-rebind", "Daily Rest rebind"),
            ],
        );
        if let Some(fl) = &flash {
            crate::ui::notice_flash(&mut out, fl);
        }
        if q.id.is_empty() {
            out.push_str("<p class=\"muted\">Pass <code>?id=&lt;character_id&gt;</code> or select a character from <a href=\"/build\">Build</a>.</p>");
        } else {
            match character_context::load(&state, &q.id) {
                Ok((env, _)) => {
                    let (all_slots, all_bindings) = build_decision_slots_for_draft(&env.character);
                    let target = DecisionFormTarget::new(
                        "/decisions",
                        &q.id,
                        env.character.class_play.revision,
                        "bind_decision",
                    );
                    render_decision_panel(
                        &mut out,
                        "decisions",
                        "Decision slot bindings",
                        &target,
                        &all_slots,
                        &all_bindings,
                    );
                    let (daily_slots, permanent_ids) =
                        build_daily_rest_slots_for_draft(&env.character, &all_slots);
                    render_daily_rest_rebind_panel(
                        &mut out,
                        &target,
                        &daily_slots,
                        &all_bindings,
                        &permanent_ids,
                    );
                }
                Err(err) => crate::ui::notice_form_error(&mut out, &err),
            }
        }
        crate::ui::finish(&mut out, "Zero-JS decision binding & DailyRest rebind forms");
        out
    })
    .await
}

/// Dedicated zero-JS `POST /decisions` handler updating `draft.decisions` with typed `FormResult`.
pub(crate) async fn decisions_post(
    State(state): State<AppState>,
    Form(f): Form<BTreeMap<String, String>>,
) -> axum::response::Response {
    let id = f.get("id").cloned().unwrap_or_default();
    let joined = {
        let lock = state.mutation_lock.clone();
        let _guard = lock.lock().await;
        let state_for_save = state.clone();
        let id_for_save = id.clone();
        tokio::task::spawn_blocking(move || -> FormResult<String> {
            let mut env = state_for_save.repository.load(&id_for_save)?;
            let rev = f
                .get("revision")
                .and_then(|s| s.trim().parse::<u64>().ok())
                .ok_or_else(|| FormError::Engine(EngineError::invalid_input("Invalid revision")))?;
            if rev != env.character.class_play.revision {
                return Err(FormError::conflict(
                    "Character changed; reload before saving",
                ));
            }
            let op = f.get("op").map(|s| s.trim()).unwrap_or("bind_decision");
            let msg = match op {
                "bind_decision" | "" => {
                    apply_bind_decision_typed(&mut env.character, &f)?;
                    "Saved decision slot binding.".to_string()
                }
                "daily_rebind" => apply_daily_rebind(&mut env.character, &f)?,
                "daily_reset" => apply_daily_reset(&mut env.character)?,
                other => {
                    return Err(FormError::Engine(EngineError::invalid_input(format!(
                        "Unsupported decision op `{other}`"
                    ))));
                }
            };
            env.character.class_play.revision = env
                .character
                .class_play
                .revision
                .checked_add(1)
                .ok_or_else(|| FormError::Engine(EngineError::overflow("Revision overflow")))?;
            let env = env.with_computed_extensions(&state_for_save.mounted_extension_manifests());
            crate::save_with_history(&state_for_save.repository, &env)?;
            Ok(msg)
        })
        .await
    };
    let entry = match joined {
        Ok(Ok(msg)) => crate::flash::FlashEntry::ok(msg),
        Ok(Err(e)) => crate::flash::FlashEntry::from_form_error("Not saved", &e),
        Err(e) => crate::flash::FlashEntry::blocking_failed("Not saved", &e),
    };
    let tok = state.flash.put(entry).to_string();
    crate::flash::see_other(crate::flash::redirect_url(
        "/decisions",
        [("id", id.as_str()), ("flash", tok.as_str())],
    ))
}

fn build_weapon_eval_context(draft: &CharacterDraft, engine: &Engine) -> WeaponEvalContext {
    let snapshot = engine.evaluate(draft);
    let mut ability_mods = BTreeMap::new();
    for key in ["STR", "DEX", "CON", "INT", "WIS", "CHA"] {
        let score = snapshot
            .stats
            .get(key)
            .copied()
            .or_else(|| draft.stats.get(key).copied())
            .unwrap_or(10);
        ability_mods.insert(key.to_string(), (score - 10).div_euclid(2));
    }
    let has_feat = |needle: &str| {
        draft
            .abilities
            .iter()
            .any(|(_, name)| name.eq_ignore_ascii_case(needle))
            || draft.encounter_ledger.timed_overlays.values().any(|lease| {
                lease.expires_round > draft.encounter_ledger.clock.round
                    && lease
                        .granted_choices
                        .iter()
                        .any(|c| c.eq_ignore_ascii_case(needle))
            })
    };
    WeaponEvalContext {
        ability_mods,
        has_weapon_finesse: has_feat("Weapon Finesse"),
        has_quick_draw: has_feat("Quick Draw"),
        has_two_weapon_fighting: has_feat("Two-Weapon Fighting"),
        has_double_slice: has_feat("Double Slice"),
        has_improved_shield_bash: has_feat("Improved Shield Bash"),
        has_unhindering_shield: has_feat("Unhindering Shield"),
        stat_replacements: Vec::new(),
    }
}

fn lift_equipment_to_weapon_spec(item: &pcgen_core::EquipmentDefinition) -> Option<WeaponSpec> {
    let is_weapon = item
        .type_tags
        .iter()
        .any(|t| t.eq_ignore_ascii_case("Weapon"))
        || item.damage.as_deref().is_some_and(|d| !d.trim().is_empty());
    if !is_weapon {
        return None;
    }
    let base_damage = item
        .damage
        .as_deref()
        .and_then(parse_dice_term_simple)
        .unwrap_or_else(|| DiceTerm::dice_only(1, 6));
    let is_light = item
        .wield
        .as_deref()
        .is_some_and(|w| w.eq_ignore_ascii_case("Light"));
    let is_two_handed_only = item
        .wield
        .as_deref()
        .is_some_and(|w| w.eq_ignore_ascii_case("TwoHanded"));
    let lower_name = item.name.to_ascii_lowercase();
    let is_rapier_or_whip = lower_name.contains("rapier") || lower_name.contains("whip");
    let is_finesseable = is_light
        || is_rapier_or_whip
        || item
            .type_tags
            .iter()
            .any(|t| t.eq_ignore_ascii_case("Finesseable"));
    let has_melee = item
        .type_tags
        .iter()
        .any(|t| t.eq_ignore_ascii_case("Melee"));
    let has_thrown = item
        .type_tags
        .iter()
        .any(|t| t.eq_ignore_ascii_case("Thrown"))
        || lower_name.contains("dagger")
        || lower_name.contains("starknife");
    let has_projectile = item
        .type_tags
        .iter()
        .any(|t| t.eq_ignore_ascii_case("Projectile"));

    let mut modes = Vec::new();
    if has_melee || !has_projectile {
        if is_light {
            modes.push(WeaponUsageMode::MeleeOneHanded);
            modes.push(WeaponUsageMode::MeleeTwoHanded {
                two_hand_power_eligible: false,
            });
        } else if is_two_handed_only {
            modes.push(WeaponUsageMode::MeleeTwoHanded {
                two_hand_power_eligible: true,
            });
        } else {
            modes.push(WeaponUsageMode::MeleeOneHanded);
            modes.push(WeaponUsageMode::MeleeTwoHanded {
                two_hand_power_eligible: !is_rapier_or_whip,
            });
        }
    }
    if has_thrown {
        modes.push(WeaponUsageMode::Thrown {
            range_increment: 10,
            draw_action: DrawAction::MoveUnlessQuickDraw,
            post_throw_state: PostThrowState::DroppedAtTarget,
        });
    }
    if has_projectile {
        modes.push(WeaponUsageMode::Projectile {
            range_increment: 100,
            composite_cap: None,
        });
    }
    if modes.is_empty() {
        modes.push(WeaponUsageMode::MeleeOneHanded);
    }

    Some(WeaponSpec {
        id: item.id.clone(),
        name: item.name.clone(),
        base_damage,
        base_size: CreatureSize::Medium,
        crit_profile: CritProfile::new(
            u32::try_from(item.crit_range.unwrap_or(1).max(1)).unwrap_or(1),
            0,
            0,
        ),
        crit_multiplier: D20Mult::DOUBLE,
        is_light,
        is_finesseable,
        damage_types: Vec::new(),
        modes,
    })
}

fn parse_dice_term_simple(raw: &str) -> Option<DiceTerm> {
    let trimmed = raw.trim().to_ascii_lowercase();
    let (count_s, sides_s) = trimmed.split_once('d')?;
    let count = count_s.trim().parse::<u32>().ok()?;
    let sides = sides_s
        .trim()
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect::<String>()
        .parse::<u32>()
        .ok()?;
    Some(DiceTerm::dice_only(count.max(1), sides.max(1)))
}

fn reference_multimodal_weapons() -> Vec<WeaponSpec> {
    vec![
        WeaponSpec {
            id: "dagger".to_string(),
            name: "Dagger".to_string(),
            base_damage: DiceTerm::dice_only(1, 4),
            base_size: CreatureSize::Medium,
            crit_profile: CritProfile::new(2, 0, 0),
            crit_multiplier: D20Mult::DOUBLE,
            is_light: true,
            is_finesseable: true,
            damage_types: vec!["piercing".to_string(), "slashing".to_string()],
            modes: vec![
                WeaponUsageMode::MeleeOneHanded,
                WeaponUsageMode::MeleeTwoHanded {
                    two_hand_power_eligible: false,
                },
                WeaponUsageMode::Thrown {
                    range_increment: 10,
                    draw_action: DrawAction::MoveUnlessQuickDraw,
                    post_throw_state: PostThrowState::ImmediateReturn,
                },
            ],
        },
        WeaponSpec {
            id: "rapier".to_string(),
            name: "Rapier".to_string(),
            base_damage: DiceTerm::dice_only(1, 6),
            base_size: CreatureSize::Medium,
            crit_profile: CritProfile::new(3, 0, 0),
            crit_multiplier: D20Mult::DOUBLE,
            is_light: false,
            is_finesseable: true,
            damage_types: vec!["piercing".to_string()],
            modes: vec![
                WeaponUsageMode::MeleeOneHanded,
                WeaponUsageMode::MeleeTwoHanded {
                    two_hand_power_eligible: false,
                },
            ],
        },
        WeaponSpec {
            id: "longsword".to_string(),
            name: "Longsword".to_string(),
            base_damage: DiceTerm::dice_only(1, 8),
            base_size: CreatureSize::Medium,
            crit_profile: CritProfile::new(2, 0, 0),
            crit_multiplier: D20Mult::DOUBLE,
            is_light: false,
            is_finesseable: false,
            damage_types: vec!["slashing".to_string()],
            modes: vec![
                WeaponUsageMode::MeleeOneHanded,
                WeaponUsageMode::MeleeTwoHanded {
                    two_hand_power_eligible: true,
                },
            ],
        },
    ]
}

fn build_weapon_mode_rows(draft: &CharacterDraft, engine: &Engine) -> Vec<WeaponModeCardRow> {
    let ctx = build_weapon_eval_context(draft, engine);
    let mut specs: Vec<(bool, WeaponSpec)> = Vec::new();
    for item_key in &draft.equipment {
        let item_def = engine.pack().equipment.get(item_key).or_else(|| {
            engine
                .pack()
                .equipment
                .values()
                .find(|e| e.name.eq_ignore_ascii_case(item_key))
        });
        if let Some(def) = item_def {
            if let Some(spec) = lift_equipment_to_weapon_spec(def) {
                specs.push((true, spec));
            }
        }
    }
    if specs.is_empty() {
        for spec in reference_multimodal_weapons() {
            specs.push((false, spec));
        }
    }

    specs
        .into_iter()
        .map(|(equipped, spec)| {
            let evaluation = evaluate_weapon_modes(&spec, &ctx);
            let melee_reaction = query_off_turn_melee_reaction(
                &spec,
                OffTurnReactionQuery {
                    last_attack_delivery: Some(AttackDelivery::Melee),
                    last_thrown_post_state: None,
                    has_backup_weapon_in_hand: false,
                    active_topology: draft.wield_topology,
                },
            );
            let thrown_reaction = query_off_turn_melee_reaction(
                &spec,
                OffTurnReactionQuery {
                    last_attack_delivery: Some(AttackDelivery::Thrown),
                    last_thrown_post_state: None,
                    has_backup_weapon_in_hand: false,
                    active_topology: draft.wield_topology,
                },
            );
            WeaponModeCardRow {
                equipped,
                evaluation,
                melee_reaction,
                thrown_reaction,
            }
        })
        .collect()
}

fn default_martial_flex_cap(draft: &CharacterDraft) -> u32 {
    let brawler_lvl = draft.level_in_class("Brawler");
    if brawler_lvl >= 20 {
        4
    } else if brawler_lvl >= 10 {
        3
    } else if brawler_lvl >= 6 {
        2
    } else {
        1
    }
}

fn build_martial_flex_view(draft: &CharacterDraft) -> MartialFlexPanelView {
    let actor = ActorId::new("self");
    let group = ConcurrencyGroupId::new("martial_flexibility");
    let ledger = &draft.encounter_ledger;
    let default_cap = default_martial_flex_cap(draft);
    let cap_key =
        pcgen_core::encounter_ledger::ConcurrencyCapKey::new(actor.clone(), group.clone());
    let capacity = ledger
        .concurrency_caps
        .get(&cap_key)
        .copied()
        .unwrap_or(default_cap);
    let occupants = ledger.group_occupants(&actor, &group);
    let occupied_weight = occupants
        .iter()
        .fold(0u32, |acc, item| acc.saturating_add(item.weight));
    let active_leases: Vec<ActiveLeaseSummary> = ledger
        .timed_overlays
        .values()
        .filter(|lease| {
            lease.actor == actor
                && lease.expires_round > ledger.clock.round
                && lease
                    .concurrency
                    .as_ref()
                    .is_some_and(|slot| slot.group == group)
        })
        .map(|lease| ActiveLeaseSummary {
            lease_id: lease.lease_id,
            mechanism_id: lease.mechanism_id.clone(),
            overlay_kind: lease.overlay_kind.clone(),
            granted_choices: lease.granted_choices.clone(),
            expires_round: lease.expires_round,
            remaining_rounds: lease.expires_round.saturating_sub(ledger.clock.round),
            action_cost: lease.action_cost,
        })
        .collect();

    let feat_options = FLEX_COMBAT_FEATS
        .iter()
        .map(|&(id, label, _)| (id.to_string(), label.to_string()))
        .collect();

    MartialFlexPanelView {
        occupied_weight,
        capacity,
        occupants,
        active_leases,
        feat_options,
    }
}

fn build_aura_consent_matrices(draft: &CharacterDraft) -> Vec<AuraConsentMatrixView> {
    let ledger = &draft.encounter_ledger;
    let mut base_allies = BTreeSet::new();
    base_allies.insert(ActorId::new("self"));
    for key in ledger.aura_consents.keys() {
        base_allies.insert(key.recipient.clone());
    }
    for sub in &draft.subordinates {
        if !sub.id.trim().is_empty() {
            base_allies.insert(ActorId::new(sub.id.clone()));
        }
    }

    ledger
        .active_auras
        .values()
        .filter(|aura| aura.active && aura.requires_consent)
        .map(|aura| {
            let allies = base_allies
                .iter()
                .map(|ally_id| PartyAllyConsentRow {
                    ally_id: ally_id.clone(),
                    consent: ledger.aura_consent(ally_id, &aura.source_key),
                })
                .collect();
            AuraConsentMatrixView {
                source_key: aura.source_key.clone(),
                projector: aura.projector.clone(),
                label: aura.label.clone(),
                radius_feet: aura.radius_feet,
                own_rage_override_allowed: aura.own_rage_override_allowed,
                allies,
            }
        })
        .collect()
}

/// Dedicated zero-JS `GET /play-cards?id=<id>` route wrapping [`crate::play_card_forms`].
pub(crate) async fn play_cards_page(
    State(state): State<AppState>,
    Query(q): Query<CharacterRouteQuery>,
) -> axum::response::Response {
    let flash = state.flash.take(q.flash);
    let id = q.id.clone();
    crate::ui::render_blocking(
        crate::ui::Page::Encounter,
        id,
        "Encounter Play Cards",
        move || {
            let mut out = crate::ui::start(
                crate::ui::Page::Encounter,
                &q.id,
                "Encounter Play Cards",
                "Zero-JS WieldTopology grip toggles, Martial Flexibility chain leases, Skald AuraConsent matrix, and encounter mechanisms.",
                &[
                    ("wield-topology", "Weapon grip & delivery"),
                    ("martial-flexibility", "Martial Flexibility"),
                    ("skald-aura-matrix", "Skald AuraConsent matrix"),
                    ("mechanism-desk", "Encounter desk"),
                ],
            );
            if let Some(fl) = &flash {
                crate::ui::notice_flash(&mut out, fl);
            }
            if q.id.is_empty() {
                out.push_str("<p class=\"muted\">Pass <code>?id=&lt;character_id&gt;</code> or open <a href=\"/class-play\">Encounter Desk</a>.</p>");
            } else {
                match character_context::load(&state, &q.id) {
                    Ok((env, engine)) => {
                        let draft = &env.character;
                        let target = PlayCardFormTarget::new(
                            "/play-cards",
                            &q.id,
                            draft.class_play.revision,
                        );

                        let has_twf = draft
                            .abilities
                            .iter()
                            .any(|(_, name)| name.eq_ignore_ascii_case("Two-Weapon Fighting"));
                        let topo_eval = evaluate_wield_topology(
                            WieldTopologyState::new(draft.wield_topology),
                            true,
                            has_twf,
                        );
                        let weapon_rows = build_weapon_mode_rows(draft, &engine);
                        render_wield_topology_panel(
                            &mut out,
                            &target,
                            draft.wield_topology,
                            &topo_eval,
                            &weapon_rows,
                        );

                        let flex_view = build_martial_flex_view(draft);
                        render_martial_flexibility_panel(&mut out, &target, &flex_view);

                        let aura_matrices = build_aura_consent_matrices(draft);
                        render_aura_consent_matrix_panel(&mut out, &target, &aura_matrices);

                        let actor = ActorId::new("self");
                        let known = vec![actor.clone()];
                        let owned = BTreeSet::new();
                        let catalogs = BTreeMap::new();
                        let desk = evaluate_mechanism_desk(&MechanismEvalContext {
                            actor: &actor,
                            mechanisms: &[],
                            ledger: &draft.encounter_ledger,
                            known_actors: &known,
                            owned_features: &owned,
                            flex_catalogs: &catalogs,
                        });
                        render_mechanism_desk(&mut out, &target, &desk);
                        let _ = write!(
                            out,
                            "<p><a class=\"text-link\" href=\"/class-play?id={}\">← Back to encounter desk</a></p>",
                            url(&q.id)
                        );
                    }
                    Err(err) => crate::ui::notice_form_error(&mut out, &err),
                }
            }
            crate::ui::finish(&mut out, "Zero-JS encounter mechanism cards");
            out
        },
    )
    .await
}

fn parse_aura_consent_value(raw: &str) -> FormResult<AuraConsent> {
    match raw.trim() {
        "accept_external" => Ok(AuraConsent::AcceptExternal),
        "use_own_rage_stats" => Ok(AuraConsent::UseOwnRageStats),
        "decline" => Ok(AuraConsent::Decline),
        other => Err(FormError::Engine(EngineError::invalid_input(format!(
            "Unsupported aura_consent `{other}`"
        )))),
    }
}

fn apply_set_wield_topology(
    draft: &mut CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<String> {
    let raw = f
        .get("wield_topology")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| FormError::Engine(EngineError::invalid_input("Missing wield_topology")))?;
    let is_own_turn = f.contains_key("is_own_turn");
    let next = match raw {
        "one_handed" => WieldTopology::OneHanded,
        "two_handed" => WieldTopology::TwoHanded,
        "two_weapon_fighting" => WieldTopology::TwoWeaponFighting,
        "double_weapon_twf" => WieldTopology::DoubleWeaponTwf,
        "buckler_shared_hand" => WieldTopology::BucklerSharedHand {
            suppress_shield_ac_until_next_turn: f
                .contains_key("suppress_shield_ac_until_next_turn"),
            unhindering: f.contains_key("unhindering"),
        },
        "shield_bash_off_hand" => WieldTopology::ShieldBashOffHand {
            retain_shield_ac: f.contains_key("retain_shield_ac"),
        },
        other => {
            return Err(FormError::Engine(EngineError::invalid_input(format!(
                "Unsupported wield_topology `{other}`"
            ))));
        }
    };

    if matches!(
        (draft.wield_topology, next),
        (WieldTopology::OneHanded, WieldTopology::TwoHanded)
            | (WieldTopology::TwoHanded, WieldTopology::OneHanded)
    ) {
        let probe = WeaponSpec {
            id: "grip_probe".to_string(),
            name: "Grip Probe".to_string(),
            base_damage: DiceTerm::dice_only(1, 8),
            base_size: CreatureSize::Medium,
            crit_profile: CritProfile::new(1, 0, 0),
            crit_multiplier: D20Mult::DOUBLE,
            is_light: false,
            is_finesseable: false,
            damage_types: Vec::new(),
            modes: vec![
                WeaponUsageMode::MeleeOneHanded,
                WeaponUsageMode::MeleeTwoHanded {
                    two_hand_power_eligible: true,
                },
            ],
        };
        if let Err(err) = try_switch_grip(
            WieldTopologyState::new(draft.wield_topology),
            &probe,
            next,
            is_own_turn,
        ) {
            return Err(FormError::Engine(EngineError::rule_failure(format!(
                "Illegal grip switch ({err:?}): changing between One-Handed and Two-Handed grip is a free action on the wielder's own turn only"
            ))));
        }
    }

    draft.wield_topology = next;
    Ok(format!("Updated active WieldTopology to {raw}."))
}

fn apply_acquire_martial_flex(
    draft: &mut CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<String> {
    let mut chain = Vec::new();
    let mut saw_gap = false;
    for idx in 0..3usize {
        let val = f
            .get(&format!("flex_choice_{idx}"))
            .map(|s| s.trim())
            .unwrap_or("");
        if val.is_empty() {
            saw_gap = true;
        } else {
            if saw_gap {
                return Err(FormError::Engine(EngineError::invalid_input(
                    "Martial Flexibility chain must be contiguous from choice_0 without gaps",
                )));
            }
            if chain.iter().any(|c: &String| c.eq_ignore_ascii_case(val)) {
                return Err(FormError::Engine(EngineError::rule_failure(format!(
                    "Duplicate feat `{val}` in Martial Flexibility chain"
                ))));
            }
            chain.push(val.to_string());
        }
    }
    if chain.is_empty() {
        return Err(FormError::Engine(EngineError::invalid_input(
            "Select at least one combat feat (flex_choice_0) for Martial Flexibility",
        )));
    }

    let mut evict_ids = Vec::new();
    for (k, v) in f {
        if k.starts_with("evict_") && !v.trim().is_empty() {
            evict_ids.push(v.trim().to_string());
        }
    }
    if let Some(raw) = f.get("evict_ids") {
        for part in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            if !evict_ids.iter().any(|existing| existing == part) {
                evict_ids.push(part.to_string());
            }
        }
    }

    validate_flex_chain_prerequisites(draft, &chain, &evict_ids)?;

    let action_cost = match f
        .get("flex_action_cost")
        .map(|s| s.trim())
        .unwrap_or("move")
    {
        "swift" => ActionEconomyCost::Swift,
        "immediate" => ActionEconomyCost::Immediate,
        "free" => ActionEconomyCost::Free,
        _ => ActionEconomyCost::Move,
    };
    let duration_rounds = f
        .get("flex_duration_rounds")
        .and_then(|s| s.trim().parse::<u32>().ok())
        .filter(|&r| r > 0)
        .unwrap_or(10);

    let actor = ActorId::new("self");
    let group = ConcurrencyGroupId::new("martial_flexibility");
    let cap_key =
        pcgen_core::encounter_ledger::ConcurrencyCapKey::new(actor.clone(), group.clone());
    let default_cap = default_martial_flex_cap(draft);
    draft
        .encounter_ledger
        .concurrency_caps
        .entry(cap_key)
        .or_insert(default_cap);
    let weight = chain.len() as u32;
    let (lease_id, evicted) = draft
        .encounter_ledger
        .acquire_timed_overlay(AcquireLeaseRequest {
            actor,
            mechanism_id: MechanismId::new("martial_flexibility"),
            overlay_kind: "Martial Flexibility".to_string(),
            concurrency: Some(ConcurrencySlot::new(
                group,
                weight,
                ReplacePolicy::NormalCease,
            )),
            granted_choices: chain.clone(),
            duration_rounds,
            action_cost,
            daily_lock_key: None,
            evict_ids,
        })
        .map_err(|err| FormError::Engine(EngineError::rule_failure(err.to_string())))?;

    if evicted.is_empty() {
        Ok(format!(
            "Activated Martial Flexibility lease {lease_id}: [{}].",
            chain.join(" -> ")
        ))
    } else {
        Ok(format!(
            "Activated Martial Flexibility lease {lease_id}: [{}] (evicted {}).",
            chain.join(" -> "),
            evicted.join(", ")
        ))
    }
}

fn validate_flex_chain_prerequisites(
    draft: &CharacterDraft,
    chain: &[String],
    evict_ids: &[String],
) -> FormResult<()> {
    let mut available: BTreeSet<String> = draft
        .abilities
        .iter()
        .map(|(_, name)| name.to_ascii_lowercase())
        .collect();
    let now = draft.encounter_ledger.clock.round;
    for (lease_id, lease) in &draft.encounter_ledger.timed_overlays {
        let handle = format!("lease:{}", lease_id.as_u64());
        if lease.expires_round > now && !evict_ids.iter().any(|e| e == &handle) {
            for choice in &lease.granted_choices {
                available.insert(choice.to_ascii_lowercase());
            }
        }
    }

    for choice in chain {
        if let Some(&(_, _, prereqs)) = FLEX_COMBAT_FEATS
            .iter()
            .find(|(id, _, _)| id.eq_ignore_ascii_case(choice))
        {
            for &prereq in prereqs {
                if !available.contains(&prereq.to_ascii_lowercase()) {
                    return Err(FormError::Engine(EngineError::rule_failure(format!(
                        "Martial Flexibility choice `{choice}` requires prerequisite `{prereq}` earlier in the chain or already owned"
                    ))));
                }
            }
        }
        available.insert(choice.to_ascii_lowercase());
    }
    Ok(())
}

fn apply_aura_consent_matrix(
    draft: &mut CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<String> {
    let source = f
        .get("aura_source_key")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| FormError::Engine(EngineError::invalid_input("Missing aura_source_key")))?;
    let source_key = AuraSourceKey::new(source);
    let ally_count = f
        .get("ally_count")
        .and_then(|s| s.trim().parse::<usize>().ok())
        .unwrap_or(0);
    if ally_count > 64 {
        return Err(FormError::Engine(EngineError::invalid_input(
            "Too many party allies in aura consent matrix",
        )));
    }

    let mut updated = 0usize;
    for idx in 0..ally_count {
        let Some(ally_id) = f
            .get(&format!("ally_id_{idx}"))
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let consent_raw = f
            .get(&format!("ally_consent_{idx}"))
            .map(String::as_str)
            .unwrap_or("decline");
        let consent = parse_aura_consent_value(consent_raw)?;
        draft
            .encounter_ledger
            .set_aura_consent(ActorId::new(ally_id), source_key.clone(), consent)
            .map_err(|err| FormError::Engine(EngineError::rule_failure(err.to_string())))?;
        updated = updated.saturating_add(1);
    }

    if let Some(new_ally) = f
        .get("new_ally_id")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
    {
        let consent_raw = f
            .get("new_ally_consent")
            .map(String::as_str)
            .unwrap_or("accept_external");
        let consent = parse_aura_consent_value(consent_raw)?;
        draft
            .encounter_ledger
            .set_aura_consent(ActorId::new(new_ally), source_key, consent)
            .map_err(|err| FormError::Engine(EngineError::rule_failure(err.to_string())))?;
        updated = updated.saturating_add(1);
    }

    Ok(format!(
        "Saved Party AuraConsent matrix for `{source}` ({updated} ally stance(s))."
    ))
}

fn apply_play_card_op(
    draft: &mut CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<String> {
    let op = f.get("op").map(|s| s.trim()).unwrap_or("");
    match op {
        "set_wield_topology" => apply_set_wield_topology(draft, f),
        "acquire_martial_flex" => apply_acquire_martial_flex(draft, f),
        "set_flex_cap" => {
            let cap = f
                .get("flex_cap")
                .and_then(|s| s.trim().parse::<u32>().ok())
                .filter(|&c| (1..=4).contains(&c))
                .ok_or_else(|| {
                    FormError::Engine(EngineError::invalid_input(
                        "flex_cap must be an integer from 1 to 4",
                    ))
                })?;
            draft.encounter_ledger.set_concurrency_cap(
                ActorId::new("self"),
                ConcurrencyGroupId::new("martial_flexibility"),
                cap,
            );
            Ok(format!("Updated Martial Flexibility slot cap to {cap}."))
        }
        "activate_inspired_rage" => {
            let projector = f
                .get("projector_name")
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .unwrap_or("skald");
            let radius = f
                .get("radius_feet")
                .and_then(|s| s.trim().parse::<u32>().ok())
                .unwrap_or(30);
            let allow_own_rage = f.contains_key("own_rage_override_allowed");
            draft.encounter_ledger.set_active_aura(ActiveAuraState {
                source_key: AuraSourceKey::new("skald:inspired_rage"),
                projector: ActorId::new(projector),
                mechanism_id: MechanismId::new("inspired_rage"),
                label: "Inspired Rage".to_string(),
                radius_feet: radius,
                requires_consent: true,
                own_rage_override_allowed: allow_own_rage,
                active: true,
            });
            Ok(format!(
                "Activated Skald Inspired Rage aura from `{projector}` ({radius} ft)."
            ))
        }
        "set_aura_consent_matrix" => apply_aura_consent_matrix(draft, f),
        "set_aura_consent" => {
            let source = f
                .get("aura_source_key")
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .ok_or_else(|| {
                    FormError::Engine(EngineError::invalid_input("Missing aura_source_key"))
                })?;
            let recipient = f
                .get("recipient")
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .unwrap_or("self");
            let consent_raw = f.get("aura_consent").map(String::as_str).unwrap_or("");
            let consent = parse_aura_consent_value(consent_raw)?;
            draft
                .encounter_ledger
                .set_aura_consent(ActorId::new(recipient), AuraSourceKey::new(source), consent)
                .map_err(|err| FormError::Engine(EngineError::rule_failure(err.to_string())))?;
            Ok(format!(
                "Updated aura consent for `{source}` ({recipient}) to {}.",
                consent.label()
            ))
        }
        "revoke_lease" => {
            let raw_id = f
                .get("lease_id")
                .and_then(|s| s.trim().parse::<u64>().ok())
                .ok_or_else(|| FormError::Engine(EngineError::invalid_input("Invalid lease_id")))?;
            let removed = draft
                .encounter_ledger
                .timed_overlays
                .remove(&LeaseId::new(raw_id));
            if removed.is_none() {
                return Err(FormError::Engine(EngineError::rule_failure(format!(
                    "Lease #{raw_id} was not active"
                ))));
            }
            Ok(format!("Revoked lease #{raw_id}."))
        }
        other => Err(FormError::Engine(EngineError::invalid_input(format!(
            "Unsupported play-card op `{other}`"
        )))),
    }
}

/// Dedicated zero-JS `POST /play-cards` handler with typed `FormResult` & `DecisionStatus`.
pub(crate) async fn play_cards_post(
    State(state): State<AppState>,
    Form(f): Form<BTreeMap<String, String>>,
) -> axum::response::Response {
    let id = f.get("id").cloned().unwrap_or_default();
    let joined = {
        let lock = state.mutation_lock.clone();
        let _guard = lock.lock().await;
        let state_for_save = state.clone();
        let id_for_save = id.clone();
        tokio::task::spawn_blocking(move || -> FormResult<String> {
            let mut env = state_for_save.repository.load(&id_for_save)?;
            let rev = f
                .get("revision")
                .and_then(|s| s.trim().parse::<u64>().ok())
                .ok_or_else(|| FormError::Engine(EngineError::invalid_input("Invalid revision")))?;
            if rev != env.character.class_play.revision {
                return Err(FormError::conflict(
                    "Character changed; reload before submitting",
                ));
            }
            let msg = apply_play_card_op(&mut env.character, &f)?;
            env.character.class_play.revision = env
                .character
                .class_play
                .revision
                .checked_add(1)
                .ok_or_else(|| FormError::Engine(EngineError::overflow("Revision overflow")))?;
            crate::save_with_history(&state_for_save.repository, &env)?;
            Ok(msg)
        })
        .await
    };
    let entry = match joined {
        Ok(Ok(msg)) => crate::flash::FlashEntry::ok(msg),
        Ok(Err(e)) => crate::flash::FlashEntry::from_form_error("Not recorded", &e),
        Err(e) => crate::flash::FlashEntry::blocking_failed("Not recorded", &e),
    };
    let tok = state.flash.put(entry).to_string();
    crate::flash::see_other(crate::flash::redirect_url(
        "/play-cards",
        [("id", id.as_str()), ("flash", tok.as_str())],
    ))
}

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
        if !preview.replaced_slots.is_empty() {
            let replaced: Vec<&str> = preview
                .replaced_slots
                .iter()
                .map(SlotPath::as_str)
                .collect();
            let _ = write!(
                out,
                "<p class=\"muted\">Replaced slots: <code>{}</code></p>",
                escape(&replaced.join(", "))
            );
        }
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
        let _ = write!(
            out,
            r#"<div class="notice error racial-art-conflict" role="alert"><strong>Racial SlotTree ⊗ Conflict ({}):</strong> {} <span>{}</span><ul>"#,
            escape(&preview.race_name),
            crate::ui::decision_badge_html(crate::forms::NoticeBadge::Rejected),
            escape(&preview.stack_expression()),
        );
        for conflict in &preview.conflicts {
            let _ = write!(
                out,
                "<li>Collision at <code>{}</code>: {} — conflicting ARTs: <strong>{}</strong></li>",
                escape(conflict.path.as_str()),
                escape(&conflict.reason),
                escape(&conflict.arts.join(", ")),
            );
        }
        out.push_str("</ul></div>");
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
