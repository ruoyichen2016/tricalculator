//! Zero-JS `FormSpec` UI & HTTP routes for:
//! - Active `RuleLens` switching and optional per-character `HorizonLens` override on `/build`
//! - Opt-in external extension pack mounting / unmounting (`extensions/<pack_id>/`)
//! - Generic decision-slot binding forms (`decision_forms`) on `/build` and `/decisions`
//! - Generic encounter play-card forms (`play_card_forms`) on `/class-play` and `/play-cards`

use crate::decision_forms::{render_decision_panel, DecisionFormTarget};
use crate::form_spec::{DetailsSpec, FieldBuilder, FormSpec, SectionSpec, SelectOption};
use crate::play_card_forms::{render_mechanism_desk, PlayCardFormTarget};
use crate::security::{discover_confined_extensions, load_confined_extension};
use crate::ui::{escape, url};
use crate::{character_context, AppState, CharacterDraft, Engine};
use axum::extract::{Query, State};
use axum::Form;
use pcgen_core::coords::{AuraSourceKey, CutId, LeaseId, LensId, SlotPath};
use pcgen_core::decisions::{
    DecisionBinding, DecisionRecord, RebindCadence as RecordCadence, UnboundPolicy,
};
use pcgen_core::mechanisms::{
    ActorId, AuraConsent, ChoiceItem, DecisionSlotSpec, RebindCadence as FormCadence,
};
use pcgen_core::rule_lens::{
    AggLens, ConcentrationLens, ContestLens, CritStackLens, DrClosureLens, FeatCadence,
    HorizonLens, SkillCutLens,
};
use pcgen_core::weapon_modes::DieSizeChart;
use pcgen_engine::mechanism_vm::{evaluate_mechanism_desk, MechanismEvalContext};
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

/// Render the `#lenses` (RuleLens, HorizonLens override, opt-in extensions) and
/// `#decisions` (generic zero-JS `DecisionSlotSpec` forms) sections inside `/build`.
pub(crate) fn render_lens_and_decisions_sections(
    out: &mut String,
    state: &AppState,
    id: &str,
    draft: &CharacterDraft,
    engine: &Engine,
    level: u32,
) {
    render_lens_section(out, state, id, draft, engine, level);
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
            lens_options.push(SelectOption::new(lens_id.as_str(), lens_id.as_str()).selected(selected));
        }

        let preset_key = horizon_preset_key(draft.horizon_lens.as_ref());
        let horizon_presets = [
            ("inherit", "Inherit active campaign profile HorizonLens (default)"),
            ("dnd30", "D&D 3.0e HorizonLens"),
            ("dnd35", "D&D 3.5e HorizonLens"),
            ("pf1_core", "Pathfinder 1e Core HorizonLens (35 skills, CMB/CMD, feats every 2)"),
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
            ("dnd35_opposed", "3.5e Opposed Checks (Grapple replaces attack; Sunder standard)"),
            ("pf1_cmb_cmd", "PF1 CMB/CMD (Disarm/Sunder/Trip replace attack)"),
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
            ("fractional_unified", "Fractional unified (UA / PF1 Unchained)"),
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
                    .select("Custom: BAB/Save aggregation", "horizon_aggregation", agg_opts)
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
            let status_badge = if is_mounted { "Mounted" } else { "Unmounted (opt-in)" };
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

fn to_form_cadence(cadence: RecordCadence) -> FormCadence {
    match cadence {
        RecordCadence::BuildPermanent => FormCadence::BuildPermanent,
        RecordCadence::DailyRest => FormCadence::DailyRest,
        RecordCadence::EncounterTimed => FormCadence::EncounterTimed,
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
        bindings.insert(slot_id, current_values);
        slots.push(spec);
    }
    (slots, bindings)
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
) -> Result<(), String> {
    let active_lens_raw = f.get("active_lens_id").map(|s| s.trim()).unwrap_or("");
    if active_lens_raw.is_empty() {
        draft.active_lens_id = None;
    } else {
        let lens_id = LensId::new(active_lens_raw);
        if !engine.pack().rule_lenses.is_empty()
            && !engine.pack().rule_lenses.contains_key(&lens_id)
        {
            return Err(format!(
                "Unknown or unmounted rule lens `{active_lens_raw}`"
            ));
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
        other => return Err(format!("Unsupported HorizonLens preset `{other}`")),
    };
    Ok(())
}

fn parse_custom_horizon(
    engine: &Engine,
    draft: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<HorizonLens, String> {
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
            return Err(format!("Unknown or unmounted skill cut `{cut}`"));
        }
        base.skill_cut = SkillCutLens::new(cut_id);
    }
    if let Some(contest) = f.get("horizon_contest").map(|s| s.trim()) {
        base.contest = match contest {
            "dnd35_opposed" => ContestLens::Dnd35Opposed,
            "pf1_cmb_cmd" => ContestLens::Pf1CmbCmd,
            "" => base.contest,
            other => return Err(format!("Invalid contest axis `{other}`")),
        };
    }
    if let Some(cadence) = f.get("horizon_feat_cadence").map(|s| s.trim()) {
        base.feat_cadence = match cadence {
            "every3_levels" => FeatCadence::Every3Levels,
            "every2_levels" => FeatCadence::Every2Levels,
            "" => base.feat_cadence,
            other => return Err(format!("Invalid feat cadence `{other}`")),
        };
    }
    if let Some(agg) = f.get("horizon_aggregation").map(|s| s.trim()) {
        base.aggregation = match agg {
            "tabular_per_class" => AggLens::TabularPerClass,
            "fractional_unified" => AggLens::FractionalUnified,
            "gestalt_frame_max" => AggLens::GestaltFrameMax,
            "" => base.aggregation,
            other => return Err(format!("Invalid aggregation axis `{other}`")),
        };
    }
    if let Some(crit) = f.get("horizon_crit_stack").map(|s| s.trim()) {
        base.crit_stack = match crit {
            "non_stacking" => CritStackLens::NonStacking,
            "additive_d20_mult" => CritStackLens::AdditiveD20Mult,
            "" => base.crit_stack,
            other => return Err(format!("Invalid crit_stack axis `{other}`")),
        };
    }
    if let Some(die) = f.get("horizon_die_size_chart").map(|s| s.trim()) {
        base.die_size_chart = match die {
            "dnd35_dmg" => DieSizeChart::Dnd35Dmg,
            "pf1_unified2015" => DieSizeChart::Pf1Unified2015,
            "" => base.die_size_chart,
            other => return Err(format!("Invalid die_size_chart axis `{other}`")),
        };
    }
    if let Some(conc) = f.get("horizon_concentration").map(|s| s.trim()) {
        base.concentration = match conc {
            "skill_on_demand" => ConcentrationLens::SkillOnDemand,
            "caster_check" => ConcentrationLens::CasterCheck,
            "" => base.concentration,
            other => return Err(format!("Invalid concentration axis `{other}`")),
        };
    }
    if let Some(dr) = f.get("horizon_dr_closure").map(|s| s.trim()) {
        base.dr_closure = match dr {
            "dnd35_strict" => DrClosureLens::Dnd35Strict,
            "pf1_enhancement_closure" => DrClosureLens::Pf1EnhancementClosure,
            "" => base.dr_closure,
            other => return Err(format!("Invalid dr_closure axis `{other}`")),
        };
    }
    Ok(base)
}

/// Apply `op=bind_decision` submitted from `/build` or `/decisions`.
pub(crate) fn apply_bind_decision(
    draft: &mut CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<(), String> {
    let slot_id = f
        .get("slot_id")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Missing slot_id".to_string())?;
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
            return Err(format!(
                "Decision slot `{slot_id}` is required and cannot be cleared"
            ));
        }
    }

    let bound_vals = binding.values();
    if !bound_vals.is_empty() {
        let existing_distinct: BTreeSet<SlotPath> = existing_idx
            .map(|idx| draft.decisions[idx].distinct_from.clone())
            .unwrap_or_default();
        for (peer_idx, peer) in draft.decisions.iter().enumerate() {
            if Some(peer_idx) == existing_idx {
                continue;
            }
            let mutually_distinct = existing_distinct.contains(&peer.slot_path)
                || peer.distinct_from.contains(&slot_path);
            if !mutually_distinct {
                continue;
            }
            let peer_vals = peer.binding.values();
            for val in &bound_vals {
                if peer_vals
                    .iter()
                    .any(|peer_val| peer_val.eq_ignore_ascii_case(val))
                {
                    return Err(format!(
                        "Decision slot `{slot_id}` cannot bind `{val}` because it must be distinct from `{}`",
                        peer.slot_path
                    ));
                }
            }
        }
    }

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

/// Mount or unmount an opt-in external extension pack on `state`.
pub(crate) fn apply_extension_mount_op(
    state: &AppState,
    op: &str,
    f: &BTreeMap<String, String>,
) -> Result<String, String> {
    let pack_id = f
        .get("pack_id")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Missing extension pack_id".to_string())?;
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
                Err(format!("Extension `{pack_id}` is not currently mounted"))
            }
        }
        other => Err(format!("Unsupported extension op `{other}`")),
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
            "Bind permanent, daily-rest, and encounter-timed character decision slots.",
            &[("decisions", "Decision slots")],
        );
        if let Some(fl) = &flash {
            if !fl.message.is_empty() {
                crate::ui::notice(&mut out, &fl.message, fl.is_error);
            }
        }
        if q.id.is_empty() {
            out.push_str("<p class=\"muted\">Pass <code>?id=&lt;character_id&gt;</code> or select a character from <a href=\"/build\">Build</a>.</p>");
        } else {
            match character_context::load(&state, &q.id) {
                Ok((env, _)) => {
                    render_decisions_section(&mut out, "/decisions", &q.id, &env.character, 1);
                }
                Err(err) => crate::ui::notice(&mut out, &err, true),
            }
        }
        crate::ui::finish(&mut out, "Zero-JS decision binding forms");
        out
    })
    .await
}

/// Dedicated zero-JS `POST /decisions` handler updating `draft.decisions`.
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
        tokio::task::spawn_blocking(move || -> Result<(), String> {
            let mut env = state_for_save
                .repository
                .load(&id_for_save)
                .map_err(|e| e.to_string())?;
            let rev = f
                .get("revision")
                .and_then(|s| s.trim().parse::<u64>().ok())
                .ok_or_else(|| "Invalid revision".to_string())?;
            if rev != env.character.class_play.revision {
                return Err("Character changed; reload before saving".into());
            }
            apply_bind_decision(&mut env.character, &f)?;
            env.character.class_play.revision = env
                .character
                .class_play
                .revision
                .checked_add(1)
                .ok_or_else(|| "Revision overflow".to_string())?;
            let env = env.with_computed_extensions(&state_for_save.mounted_extension_manifests());
            crate::save_with_history(&state_for_save.repository, &env)?;
            Ok(())
        })
        .await
    };
    let (message, is_error) = match joined {
        Ok(Ok(())) => ("Saved decision slot binding.".to_string(), false),
        Ok(Err(e)) => (format!("Not saved: {e}"), true),
        Err(e) => (format!("Not saved: blocking task failed: {e}"), true),
    };
    let tok = state
        .flash
        .put(crate::flash::FlashEntry {
            message,
            is_error,
            ..Default::default()
        })
        .to_string();
    crate::flash::see_other(crate::flash::redirect_url(
        "/decisions",
        [("id", id.as_str()), ("flash", tok.as_str())],
    ))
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
                "Zero-JS mechanism cards, monotonic leases, aura consents, and condition suppression masks.",
                &[("mechanism-desk", "Encounter desk")],
            );
            if let Some(fl) = &flash {
                if !fl.message.is_empty() {
                    crate::ui::notice(&mut out, &fl.message, fl.is_error);
                }
            }
            if q.id.is_empty() {
                out.push_str("<p class=\"muted\">Pass <code>?id=&lt;character_id&gt;</code> or open <a href=\"/class-play\">Encounter Desk</a>.</p>");
            } else {
                match character_context::load(&state, &q.id) {
                    Ok((env, _)) => {
                        let actor = ActorId::new("self");
                        let known = vec![actor.clone()];
                        let owned = BTreeSet::new();
                        let catalogs = BTreeMap::new();
                        let desk = evaluate_mechanism_desk(&MechanismEvalContext {
                            actor: &actor,
                            mechanisms: &[],
                            ledger: &env.character.encounter_ledger,
                            known_actors: &known,
                            owned_features: &owned,
                            flex_catalogs: &catalogs,
                        });
                        let target = PlayCardFormTarget::new(
                            "/play-cards",
                            &q.id,
                            env.character.class_play.revision,
                        );
                        render_mechanism_desk(&mut out, &target, &desk);
                        let _ = write!(
                            out,
                            "<p><a class=\"text-link\" href=\"/class-play?id={}\">← Back to encounter desk</a></p>",
                            url(&q.id)
                        );
                    }
                    Err(err) => crate::ui::notice(&mut out, &err, true),
                }
            }
            crate::ui::finish(&mut out, "Zero-JS encounter mechanism cards");
            out
        },
    )
    .await
}

/// Dedicated zero-JS `POST /play-cards` handler for aura consent and lease revocation.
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
        tokio::task::spawn_blocking(move || -> Result<String, String> {
            let mut env = state_for_save
                .repository
                .load(&id_for_save)
                .map_err(|e| e.to_string())?;
            let rev = f
                .get("revision")
                .and_then(|s| s.trim().parse::<u64>().ok())
                .ok_or_else(|| "Invalid revision".to_string())?;
            if rev != env.character.class_play.revision {
                return Err("Character changed; reload before submitting".into());
            }
            let op = f.get("op").map(|s| s.trim()).unwrap_or("");
            let msg = match op {
                "set_aura_consent" => {
                    let source = f
                        .get("aura_source_key")
                        .map(|s| s.trim())
                        .filter(|s| !s.is_empty())
                        .ok_or_else(|| "Missing aura_source_key".to_string())?;
                    let consent_raw = f.get("aura_consent").map(|s| s.trim()).unwrap_or("");
                    let consent = match consent_raw {
                        "accept_external" => AuraConsent::AcceptExternal,
                        "use_own_rage_stats" => AuraConsent::UseOwnRageStats,
                        "decline" => AuraConsent::Decline,
                        other => return Err(format!("Unsupported aura_consent `{other}`")),
                    };
                    env.character
                        .encounter_ledger
                        .set_aura_consent(ActorId::new("self"), AuraSourceKey::new(source), consent)
                        .map_err(|err| err.to_string())?;
                    format!(
                        "Updated aura consent for `{source}` to {}.",
                        consent.label()
                    )
                }
                "revoke_lease" => {
                    let raw_id = f
                        .get("lease_id")
                        .and_then(|s| s.trim().parse::<u64>().ok())
                        .ok_or_else(|| "Invalid lease_id".to_string())?;
                    let removed = env
                        .character
                        .encounter_ledger
                        .timed_overlays
                        .remove(&LeaseId::new(raw_id));
                    if removed.is_none() {
                        return Err(format!("Lease #{raw_id} was not active"));
                    }
                    format!("Revoked lease #{raw_id}.")
                }
                other => return Err(format!("Unsupported play-card op `{other}`")),
            };
            env.character.class_play.revision = env
                .character
                .class_play
                .revision
                .checked_add(1)
                .ok_or_else(|| "Revision overflow".to_string())?;
            crate::save_with_history(&state_for_save.repository, &env)?;
            Ok(msg)
        })
        .await
    };
    let (message, is_error) = match joined {
        Ok(Ok(msg)) => (msg, false),
        Ok(Err(e)) => (format!("Not recorded: {e}"), true),
        Err(e) => (format!("Not recorded: blocking task failed: {e}"), true),
    };
    let tok = state
        .flash
        .put(crate::flash::FlashEntry {
            message,
            is_error,
            ..Default::default()
        })
        .to_string();
    crate::flash::see_other(crate::flash::redirect_url(
        "/play-cards",
        [("id", id.as_str()), ("flash", tok.as_str())],
    ))
}
