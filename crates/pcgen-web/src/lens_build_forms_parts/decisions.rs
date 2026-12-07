use super::lens_and_extensions::CharacterRouteQuery;
use crate::decision_forms::{
    render_daily_rest_rebind_panel, render_decision_panel, DecisionFormTarget,
};
use crate::forms::{FormError, FormResult};
use crate::{character_context, AppState, CharacterDraft};
use axum::extract::{Query, State};
use axum::Form;
use pcgen_core::coords::SlotPath;
use pcgen_core::decisions::{
    DecisionBinding, DecisionRecord, RebindCadence as RecordCadence, UnboundPolicy,
};
use pcgen_core::mechanisms::{
    ChoiceItem, DecisionSlotSpec, PoolResetCadence, RebindCadence as FormCadence,
};
use pcgen_engine::EngineError;
use std::collections::{BTreeMap, BTreeSet};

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

pub(super) fn render_decisions_section(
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
