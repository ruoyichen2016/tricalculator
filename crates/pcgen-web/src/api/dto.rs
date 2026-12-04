//! Request and response DTOs for the local JSON Web API.

use pcgen_builder::{CreateRequest, LevelUpRequest, NativeSaveEnvelope};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Deserialize)]
pub struct RecalculateRequest {
    pub pcc: String,
    pub pcg: String,
    /// Optional draft overrides applied after `.pcg` parsing.
    #[serde(default)]
    pub overrides: DraftOverrides,
}

/// Draft fields the Web UI may override after `.pcg` parsing.
#[derive(Debug, Default, Clone, Deserialize)]
pub struct DraftOverrides {
    #[serde(default)]
    pub choices: BTreeMap<String, String>,
    #[serde(default)]
    pub abilities: Vec<(String, String)>,
    #[serde(default)]
    pub active_states: Vec<String>,
    #[serde(default)]
    pub class_subclasses: BTreeMap<String, String>,
    #[serde(default)]
    pub deity: Option<String>,
    #[serde(default)]
    pub domains: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct CuratedCase {
    pub label: String,
    pub pcc: String,
    pub pcg: String,
}

#[derive(Debug, Serialize)]
pub struct CuratedResponse {
    pub cases: Vec<CuratedCase>,
    /// Ability ids flagged `MULT` / `STACK`, offered by the pool editor.
    pub repeatable_abilities: Vec<String>,
    /// Subclass choices captured from the campaign, keyed by class id.
    pub class_choices: BTreeMap<String, String>,
    /// Ability-category membership and pool metadata, for the pool editor.
    pub ability_candidates: BTreeMap<String, AbilityCandidates>,
}

#[derive(Debug, Serialize)]
pub struct AbilityCandidates {
    pub pool: Option<String>,
    pub category: Option<String>,
    pub members: Vec<String>,
    pub repeatable: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct UnresolvedChoiceHint {
    pub spec: String,
    pub kind: String,
    pub options: Vec<String>,
    pub hint: String,
}

#[derive(Debug, Serialize)]
pub struct RecalculateResponse {
    pub snapshot: serde_json::Value,
    pub choices: serde_json::Value,
    pub unresolved_choices: Vec<String>,
    pub unresolved_hints: Vec<UnresolvedChoiceHint>,
    pub ability_pool_usage: serde_json::Value,
    pub diagnostics: Vec<String>,
    pub html: String,
}

#[derive(Debug, Serialize)]
pub struct ApiError {
    pub error: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decision_status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateCharacterRequest {
    pub pcc: String,
    pub pcg: String,
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct CharacterDetail {
    pub envelope: NativeSaveEnvelope,
    pub snapshot: Option<serde_json::Value>,
    pub html: Option<String>,
    pub error: Option<String>,
    /// Number of saved revisions available to undo.
    pub undo_depth: usize,
    /// Number of undone revisions available to redo.
    pub redo_depth: usize,
}

#[derive(Debug, Serialize)]
pub struct NamedOption {
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost_gp: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub starting_gold: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class_levels: Option<BTreeMap<String, u32>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub serves_as: Option<String>,
    /// Stable UI-facing identifier; internal PCGen key stays in `id`.
    pub uuid: String,
    #[serde(default)]
    pub is_prestige: bool,
    #[serde(default)]
    pub skill_points_per_level: u32,
    #[serde(default)]
    pub skill_multiplier: u32,
    #[serde(default)]
    pub type_tags: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct VariantOption {
    pub id: String,
    pub name: String,
    pub applies_to: Option<String>,
    pub kind: String,
    /// For substitution-level variants, the class level this variant targets.
    pub level: Option<u32>,
    pub replaces: Vec<String>,
    pub grants: Vec<String>,
    /// True when the variant's `replaces` intersects the class's known features.
    pub matches_features: bool,
}

#[derive(Debug, Serialize)]
pub struct PageMeta {
    pub page: u32,
    pub page_size: u32,
    pub total: usize,
    pub total_pages: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct SpellOption {
    pub id: String,
    pub name: String,
    pub school: String,
    pub class_levels: BTreeMap<String, u32>,
    pub domains: Vec<String>,
    pub is_psionic: bool,
}

#[derive(Debug, Serialize)]
pub struct SpellOptionsResponse {
    pub items: Vec<SpellOption>,
    pub meta: PageMeta,
}

#[derive(Debug, Clone, Serialize)]
pub struct EquipmentOption {
    pub id: String,
    pub name: String,
    pub type_tags: Vec<String>,
    pub slot: String,
    pub base_item: Option<String>,
    pub cost_gp: f64,
}

#[derive(Debug, Serialize)]
pub struct EquipmentOptionsResponse {
    pub items: Vec<EquipmentOption>,
    pub meta: PageMeta,
}

#[derive(Debug, Clone, Serialize)]
pub struct AbilityOptionDetail {
    pub id: String,
    pub name: String,
    pub category: Option<String>,
    pub type_tags: Vec<String>,
    /// Prerequisite ability/feat names extracted from `requirements`.
    pub requires: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct AbilityOptionsResponse {
    pub items: Vec<AbilityOptionDetail>,
    pub meta: PageMeta,
}

#[derive(Debug, Deserialize)]
pub struct SpellOptionsQuery {
    pub pcc: String,
    #[serde(default)]
    pub class: Option<String>,
    #[serde(default)]
    pub level: Option<u32>,
    #[serde(default)]
    pub domain: Option<String>,
    #[serde(default)]
    pub school: Option<String>,
    #[serde(default)]
    pub search: Option<String>,
    /// The character's `prohibited_spells`, as JSON.
    ///
    /// Passed whole rather than flattened to name lists because
    /// `ALIGNMENT.Chaotic.Evil` is a conjunction — a spell needs both
    /// descriptors — which a set of excluded names cannot express.
    #[serde(default)]
    pub prohibited: Option<String>,
    #[serde(default)]
    pub page: Option<u32>,
    #[serde(default)]
    pub page_size: Option<u32>,
}

#[derive(Debug, Deserialize)]
pub struct EquipmentOptionsQuery {
    pub pcc: String,
    #[serde(default)]
    pub type_tag: Option<String>,
    #[serde(default)]
    pub slot: Option<String>,
    #[serde(default)]
    pub base_item: Option<String>,
    #[serde(default)]
    pub search: Option<String>,
    #[serde(default)]
    pub page: Option<u32>,
    #[serde(default)]
    pub page_size: Option<u32>,
}

#[derive(Debug, Deserialize)]
pub struct TemplateOptionsQuery {
    pub pcc: String,
    #[serde(default)]
    pub search: Option<String>,
    #[serde(default)]
    pub page: Option<u32>,
    #[serde(default)]
    pub page_size: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TemplateOptionDetail {
    pub uuid: String,
    pub id: String,
    pub name: String,
    pub type_tags: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct TemplateOptionsResponse {
    pub items: Vec<TemplateOptionDetail>,
    pub meta: PageMeta,
}

#[derive(Debug, Deserialize)]
pub struct RaceOptionsQuery {
    pub pcc: String,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub search: Option<String>,
    #[serde(default)]
    pub page: Option<u32>,
    #[serde(default)]
    pub page_size: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RaceOptionDetail {
    pub uuid: String,
    pub id: String,
    pub name: String,
    pub display_name: String,
    pub serves_as: Option<String>,
    pub type_tags: Vec<String>,
    pub size: String,
    pub speed: BTreeMap<String, u32>,
    pub ability_adjustments: BTreeMap<String, i32>,
    pub favored_class: Option<String>,
    pub playability: pcgen_core::RacePlayability,
    pub level_adjustment: Option<i32>,
    pub racial_hd: u32,
}

#[derive(Debug, Serialize)]
pub struct RaceOptionsResponse {
    pub categories: Vec<String>,
    pub items: Vec<RaceOptionDetail>,
    pub meta: PageMeta,
}

#[derive(Debug, Deserialize)]
pub struct AbilityOptionsQuery {
    pub pcc: String,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub type_tag: Option<String>,
    #[serde(default)]
    pub search: Option<String>,
    #[serde(default)]
    pub page: Option<u32>,
    #[serde(default)]
    pub page_size: Option<u32>,
}

#[derive(Debug, Serialize)]
pub struct PackOptions {
    pub races: Vec<NamedOption>,
    pub classes: Vec<NamedOption>,
    pub skills: Vec<NamedOption>,
    pub ability_categories: Vec<NamedOption>,
    pub variants: Vec<VariantOption>,
    pub deities: Vec<NamedOption>,
    pub domains: Vec<NamedOption>,
    pub alignments: Vec<NamedOption>,
    pub standard_point_buy_budget: u32,
}

#[derive(Debug, Deserialize)]
pub struct PackOptionsQuery {
    pub pcc: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateFromRequest {
    pub pcc: String,
    pub request: CreateRequest,
}

#[derive(Debug, Deserialize)]
pub struct LevelUpFromRequest {
    pub pcc: String,
    pub request: LevelUpRequest,
    /// When true, compute the level-up and return the result without saving.
    #[serde(default)]
    pub preview: bool,
    /// Optional optimistic-concurrency revision guard.
    #[serde(default)]
    pub revision: Option<u64>,
}

#[derive(Debug, Deserialize)]
pub struct PreviewRequest {
    pub pcc: String,
    pub request: CreateRequest,
}

#[derive(Debug, Deserialize)]
pub struct ExportRequest {
    #[serde(default)]
    pub pcc: String,
    #[serde(default)]
    pub pcg: String,
    /// Optional saved native character ID (alternative to `pcc` + `pcg`).
    #[serde(default)]
    pub id: Option<String>,
    /// Optional output format (`pcg` default, or `statblock`, `foundry-vtt`,
    /// `text`, `markdown`, `csv`, `json`, `html`).
    #[serde(default)]
    pub format: Option<String>,
    #[serde(default)]
    pub overrides: DraftOverrides,
}

#[derive(Debug, Default, Deserialize)]
pub struct ExportQuery {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub format: String,
}

#[derive(Debug, Serialize)]
pub struct ExportResponse {
    /// Lossless `.pcg` text produced from the draft after overrides.
    pub pcg: String,
    /// Requested output format name when an explicit format was requested.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    /// MIME content type for `content` when an explicit format was requested.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content_type: Option<String>,
    /// Rendered output text for the requested format (e.g. `statblock` or `foundry-vtt`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    /// Unresolved choices still present after evaluation.
    pub unresolved_choices: Vec<String>,
    pub unresolved_hints: Vec<UnresolvedChoiceHint>,
    /// Ability pool usage, so the UI can highlight remaining budget.
    pub ability_pool_usage: serde_json::Value,
    /// Diagnostics produced by the evaluation.
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct BundleDeletePayload {
    pub ids: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct BundlePayload {
    pub characters: Vec<NativeSaveEnvelope>,
}

#[derive(Debug, Deserialize)]
pub struct CharactersQuery {
    /// When set, only characters matching this campaign's rules fingerprint
    /// are listed.
    #[serde(default)]
    pub pcc: Option<String>,
    /// Case-insensitive substring match on the character name or id.
    #[serde(default)]
    pub q: Option<String>,
    /// Only characters with this class (case-insensitive, id).
    #[serde(default)]
    pub class: Option<String>,
    /// Inclusive total-level bounds.
    #[serde(default)]
    pub min_level: Option<u32>,
    #[serde(default)]
    pub max_level: Option<u32>,
}
