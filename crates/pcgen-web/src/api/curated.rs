//! Curated cohort catalog, legacy `.pcg` recalculate/export endpoints, and override application.

use super::api_error;
use super::dto::{
    AbilityCandidates, CuratedCase, CuratedResponse, DraftOverrides, ExportRequest, ExportResponse,
    RecalculateRequest, RecalculateResponse, UnresolvedChoiceHint,
};
use crate::security::{
    confine_curated_path, ensure_confined_path, resolve_path, resolve_rule_path,
};
use crate::{cached_engine, draft_from_pcg, pcg_from_draft, AppState};
use axum::{extract::State, http::StatusCode, response::IntoResponse, Json};
use pcgen_core::CompiledRulePack;
use pcgen_engine::CharacterDraft;
use pcgen_import::parse_pcg_draft_file;
use pcgen_output::{render_html, render_json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Curated catalogue assembled from the checked-in cohort or built-in defaults.
struct CuratedCatalog {
    cases: Vec<CuratedCase>,
    repeatable_abilities: Vec<String>,
    class_choices: BTreeMap<String, String>,
    ability_candidates: BTreeMap<String, AbilityCandidates>,
}

/// Curated case list.  When the data root contains the PCGen test suite the
/// standard cohort is offered; otherwise a small built-in list is used.
pub(crate) async fn curated(State(state): State<AppState>) -> impl IntoResponse {
    match tokio::task::spawn_blocking(move || curated_cases(&state)).await {
        Ok(catalog) => (
            StatusCode::OK,
            Json(CuratedResponse {
                cases: catalog.cases,
                repeatable_abilities: catalog.repeatable_abilities,
                class_choices: catalog.class_choices,
                ability_candidates: catalog.ability_candidates,
            }),
        )
            .into_response(),
        Err(error) => api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("blocking task failed: {error}"),
        ),
    }
}

fn curated_cases(state: &AppState) -> CuratedCatalog {
    let cohort_candidate = state
        .config
        .cohort_root
        .join("tests")
        .join("fixtures")
        .join("differential")
        .join("broad_cohort.json");
    if let Ok(cohort) = ensure_confined_path(&state.config, cohort_candidate) {
        if cohort.is_file() {
            if let Ok(text) = std::fs::read_to_string(&cohort) {
                if let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) {
                    let mut cases: Vec<(CuratedCase, PathBuf)> = Vec::new();
                    if let Some(map) = value.get("cases").and_then(|cases| cases.as_object()) {
                        for (label, case) in map {
                            let pcc = case.get("pcc").and_then(|value| value.as_str());
                            let pcg = case.get("pcg").and_then(|value| value.as_str());
                            if let (Some(pcc), Some(pcg)) = (pcc, pcg) {
                                if let (Some((pcc_canon, pcc_rel)), Some((_, pcg_rel))) = (
                                    confine_curated_path(&state.config, pcc),
                                    confine_curated_path(&state.config, pcg),
                                ) {
                                    cases.push((
                                        CuratedCase {
                                            label: label.clone(),
                                            pcc: pcc_rel,
                                            pcg: pcg_rel,
                                        },
                                        pcc_canon,
                                    ));
                                }
                            }
                        }
                    }
                    cases.sort_by(|left, right| left.0.label.cmp(&right.0.label));
                    if let Some((_, first_pcc)) = cases.first() {
                        let (repeatable, candidates) = campaign_candidates(state, first_pcc);
                        return CuratedCatalog {
                            cases: cases.into_iter().map(|(case, _)| case).collect(),
                            repeatable_abilities: repeatable,
                            class_choices: BTreeMap::new(),
                            ability_candidates: candidates,
                        };
                    }
                }
            }
        }
    }
    CuratedCatalog {
        cases: vec![
            CuratedCase {
                label: "35e Bard".to_string(),
                pcc: "data/35e/wizards_of_the_coast/rsrd/basics/_rsrd_basics.pcc".to_string(),
                pcg: "code/testsuite/PCGfiles/35e_Bard.pcg".to_string(),
            },
            CuratedCase {
                label: "3e FigFae".to_string(),
                pcc: "data/3e/wizards_of_the_coast/srd/basics/srdbasic.pcc".to_string(),
                pcg: "code/testsuite/PCGfiles/3e_FigFae.pcg".to_string(),
            },
        ],
        repeatable_abilities: Vec::new(),
        class_choices: BTreeMap::new(),
        ability_candidates: BTreeMap::new(),
    }
}

/// Best-effort ability-category candidates for the first curated campaign.
fn campaign_candidates(
    state: &AppState,
    first_pcc: &Path,
) -> (Vec<String>, BTreeMap<String, AbilityCandidates>) {
    let mut candidates = BTreeMap::new();
    let Ok(engine) = cached_engine(state, first_pcc) else {
        return (Vec::new(), candidates);
    };
    let pack = engine.pack();
    let mut repeatable_set = BTreeSet::new();
    for (id, ability) in &pack.abilities {
        if ability.stack == Some(true) || ability.multi == Some(true) {
            repeatable_set.insert(id.clone());
        }
    }
    let mut repeatable: Vec<String> = repeatable_set.iter().cloned().collect();
    repeatable.sort();
    for (id, category) in &pack.ability_categories {
        let mut members: Vec<String> = if category.ability_list.is_empty() {
            pack.abilities
                .values()
                .filter(|ability| {
                    ability.category.as_deref().is_some_and(|ability_category| {
                        category.category.as_deref().is_some_and(|pool_category| {
                            ability_category.eq_ignore_ascii_case(pool_category)
                        })
                    })
                })
                .map(|ability| ability.name.clone())
                .collect()
        } else {
            category.ability_list.clone()
        };
        members.sort();
        members.dedup();
        members.truncate(60);
        let repeatable_members: Vec<String> = members
            .iter()
            .filter(|name| {
                let key = name.trim().to_ascii_lowercase().replace(' ', "_");
                repeatable_set.contains(&key)
            })
            .cloned()
            .collect();
        candidates.insert(
            id.clone(),
            AbilityCandidates {
                pool: category.pool.clone(),
                category: category.category.clone(),
                members,
                repeatable: repeatable_members,
            },
        );
    }
    (repeatable, candidates)
}

pub(crate) async fn recalculate(
    State(state): State<AppState>,
    Json(request): Json<RecalculateRequest>,
) -> impl IntoResponse {
    let res = tokio::task::spawn_blocking(move || run_recalculate(&state, &request)).await;
    match res {
        Ok(Ok(response)) => (StatusCode::OK, Json(response)).into_response(),
        Ok(Err(error)) => api_error(StatusCode::BAD_REQUEST, error.to_string()),
        Err(error) => api_error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()),
    }
}

pub(crate) async fn export(
    State(state): State<AppState>,
    Json(request): Json<ExportRequest>,
) -> impl IntoResponse {
    let res = tokio::task::spawn_blocking(move || run_export(&state, &request)).await;
    match res {
        Ok(Ok(response)) => (StatusCode::OK, Json(response)).into_response(),
        Ok(Err(error)) => api_error(StatusCode::BAD_REQUEST, error.to_string()),
        Err(error) => api_error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()),
    }
}

fn run_export(state: &AppState, request: &ExportRequest) -> anyhow::Result<ExportResponse> {
    let pcc = resolve_rule_path(&state.config, &request.pcc);
    let pcg = ensure_confined_path(
        &state.config,
        resolve_path(&state.config.data_root, &request.pcg),
    )
    .map_err(anyhow::Error::msg)?;
    let engine = cached_engine(state, &pcc).map_err(anyhow::Error::msg)?;
    let mut draft = draft_from_pcg(parse_pcg_draft_file(&pcg)?);
    apply_overrides(&mut draft, &request.overrides);
    let snapshot = engine.evaluate(&draft);
    let exported = pcg_from_draft(&draft);
    let unresolved_choices = snapshot.unresolved_choices.clone();
    let hints = unresolved_hints(&draft, &unresolved_choices, engine.pack());
    Ok(ExportResponse {
        pcg: pcgen_import::write_pcg_draft_string(&exported)?,
        unresolved_choices,
        unresolved_hints: hints,
        ability_pool_usage: serde_json::to_value(snapshot.available(&snapshot.ability_pool_usage))?,
        diagnostics: snapshot.diagnostics.clone(),
    })
}

fn run_recalculate(
    state: &AppState,
    request: &RecalculateRequest,
) -> anyhow::Result<RecalculateResponse> {
    let pcc = resolve_rule_path(&state.config, &request.pcc);
    let pcg = ensure_confined_path(
        &state.config,
        resolve_path(&state.config.data_root, &request.pcg),
    )
    .map_err(anyhow::Error::msg)?;
    let engine = cached_engine(state, &pcc).map_err(anyhow::Error::msg)?;
    let mut draft = draft_from_pcg(parse_pcg_draft_file(&pcg)?);
    apply_overrides(&mut draft, &request.overrides);
    let snapshot = engine.evaluate(&draft);
    let snapshot_json: serde_json::Value = serde_json::from_str(&render_json(&snapshot)?)?;
    let choices = serde_json::to_value(&snapshot.choices)?;
    let ability_pool_usage =
        serde_json::to_value(snapshot.available(&snapshot.ability_pool_usage))?;
    let unresolved_choices = snapshot.unresolved_choices.clone();
    let hints = unresolved_hints(&draft, &unresolved_choices, engine.pack());
    Ok(RecalculateResponse {
        snapshot: snapshot_json,
        choices,
        unresolved_choices,
        unresolved_hints: hints,
        ability_pool_usage,
        diagnostics: snapshot.diagnostics.clone(),
        html: render_html(&snapshot),
    })
}

/// Explain each unresolved choice with its kind, candidates and a hint.
fn unresolved_hints(
    draft: &CharacterDraft,
    unresolved: &[String],
    pack: &CompiledRulePack,
) -> Vec<UnresolvedChoiceHint> {
    unresolved
        .iter()
        .map(|spec| {
            let kind = spec
                .split('|')
                .next()
                .unwrap_or(spec)
                .trim()
                .to_ascii_uppercase();
            let mut options: Vec<String> = match kind.as_str() {
                "SKILL" => draft
                    .skills
                    .keys()
                    .cloned()
                    .collect::<Vec<_>>()
                    .into_iter()
                    .chain(pack.skills.values().map(|skill| skill.name.clone()))
                    .collect(),
                "CLASS" => pack
                    .classes
                    .values()
                    .map(|class| class.name.clone())
                    .collect(),
                "SCHOOL" => pack
                    .spells
                    .values()
                    .map(|spell| spell.school.clone())
                    .filter(|school| !school.is_empty())
                    .collect(),
                "DOMAIN" => pack
                    .domains
                    .values()
                    .map(|domain| domain.name.clone())
                    .collect(),
                "SPELLS" | "SPELL" => pack
                    .spells
                    .values()
                    .map(|spell| spell.name.clone())
                    .collect(),
                "ABILITY" | "FEAT" => pack
                    .abilities
                    .values()
                    .map(|ability| ability.name.clone())
                    .collect(),
                _ => Vec::new(),
            };
            options.sort();
            options.dedup();
            let hint = if options.is_empty() {
                format!("provide draft.choices[\"{spec}\"]; no built-in candidate list for {kind}")
            } else {
                format!(
                    "provide draft.choices[\"{spec}\"]; {} candidate(s) available",
                    options.len()
                )
            };
            UnresolvedChoiceHint {
                spec: spec.clone(),
                kind,
                options: options.into_iter().take(200).collect(),
                hint,
            }
        })
        .collect()
}

/// Apply Web UI overrides on top of a parsed `.pcg` draft.
pub fn apply_overrides(draft: &mut CharacterDraft, overrides: &DraftOverrides) {
    for (key, value) in &overrides.choices {
        draft.choices.insert(key.clone(), value.clone());
    }
    for (category, key) in &overrides.abilities {
        if !draft
            .abilities
            .iter()
            .any(|(existing_category, existing_key)| {
                existing_category.eq_ignore_ascii_case(category)
                    && existing_key.eq_ignore_ascii_case(key)
            })
        {
            draft.abilities.push((category.clone(), key.clone()));
        }
    }
    for state in &overrides.active_states {
        if !draft
            .active_states
            .iter()
            .any(|existing| existing.eq_ignore_ascii_case(state))
        {
            draft.active_states.push(state.clone());
        }
    }
    for (class_id, subclass) in &overrides.class_subclasses {
        draft
            .class_subclasses
            .insert(class_id.clone(), subclass.clone());
    }
    if let Some(deity) = &overrides.deity {
        if !deity.trim().is_empty() {
            draft.deity = Some(deity.clone());
        }
    }
    for domain in &overrides.domains {
        if !draft
            .domains
            .iter()
            .any(|existing| existing.eq_ignore_ascii_case(domain))
        {
            draft.domains.push(domain.clone());
        }
    }
}
