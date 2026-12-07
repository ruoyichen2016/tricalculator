//! Bidirectional Foundry VTT Actor JSON importer supporting D35E and PF1 systems.
//!
//! Parses standard Foundry VTT character actor documents as well as documents
//! emitted by `pcgen-output`'s `FoundryVtt` exporter, producing a canonical
//! [`CharacterDraft`] with appropriate [`RuleLens`] settings and structured warnings.

use crate::error::ImportError;
use pcgen_core::coords::LensId;
use pcgen_core::rule_lens::RuleLens;
use pcgen_core::{AdvancementFrame, CharacterDraft, DraftSpell};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

const FOUNDRY_IMPORT_PATH: &str = "<foundry-actor.json>";

/// Detected Foundry VTT game system for an imported actor document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FoundrySystemKind {
    /// Foundry VTT D&D 3.5e (`D35E`) system.
    D35E,
    /// Foundry VTT Pathfinder 1e (`pf1`) system.
    Pf1,
}

impl FoundrySystemKind {
    /// Canonical lowercase identifier (`"d35e"` or `"pf1"`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::D35E => "d35e",
            Self::Pf1 => "pf1",
        }
    }

    /// Human-readable system label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::D35E => "FoundryVTT D35E",
            Self::Pf1 => "FoundryVTT PF1",
        }
    }

    /// Default [`RuleLens`] paired with this Foundry system.
    pub fn default_rule_lens(self) -> RuleLens {
        match self {
            Self::D35E => RuleLens::dnd35(),
            Self::Pf1 => RuleLens::pf1_core(),
        }
    }

    /// Default campaign label stored on imported drafts.
    pub const fn default_campaign(self) -> &'static str {
        match self {
            Self::D35E => "35e",
            Self::Pf1 => "PF1",
        }
    }

    /// Default built-in rule profile slug for this Foundry system.
    pub const fn default_profile_slug(self) -> &'static str {
        match self {
            Self::D35E => "wotc_official",
            Self::Pf1 => "pf1_core",
        }
    }
}

/// Structured output returned by [`import_foundry_actor_json`].
#[derive(Debug, Clone, PartialEq)]
pub struct FoundryImportReport {
    pub draft: CharacterDraft,
    pub detected_system: FoundrySystemKind,
    pub warnings: Vec<String>,
}

/// Parse a Foundry VTT D35E or PF1 character actor JSON document into a [`CharacterDraft`].
///
/// Fails closed on malformed JSON, non-object roots, missing `name` / `system` blocks,
/// or non-`"character"` actor types (e.g. `"npc"`, `"vehicle"`, `"hazard"`).
pub fn import_foundry_actor_json(bytes: &[u8]) -> Result<FoundryImportReport, ImportError> {
    let root: Value = serde_json::from_slice(bytes)?;
    let obj = root
        .as_object()
        .ok_or_else(|| ImportError::validation("Foundry actor JSON root must be a JSON object"))?;

    let actor_type = obj
        .get("type")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            ImportError::validation("Foundry actor JSON missing required string field `type`")
        })?;
    if !actor_type.eq_ignore_ascii_case("character") {
        return Err(ImportError::unsupported_format(
            FOUNDRY_IMPORT_PATH,
            format!(
                "unsupported Foundry actor type `{actor_type}`; only `character` actors can be imported"
            ),
        ));
    }

    let name = obj
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            ImportError::validation("Foundry actor JSON missing required non-empty field `name`")
        })?
        .to_string();

    let mut warnings = Vec::new();
    let system_obj = match obj.get("system").and_then(Value::as_object) {
        Some(sys) => sys,
        None => match obj.get("data").and_then(Value::as_object) {
            Some(legacy) => {
                warnings.push(
                    "Foundry actor uses legacy `data` block instead of `system`; imported with best-effort mapping"
                        .to_string(),
                );
                legacy
            }
            None => {
                return Err(ImportError::validation(
                    "Foundry actor JSON missing required `system` object",
                ));
            }
        },
    };

    let gladius_flags = obj
        .get("flags")
        .and_then(|f| f.get("gladius"))
        .and_then(Value::as_object);
    let detected_system = detect_foundry_system(obj, system_obj, gladius_flags);
    let resolved_lens =
        resolve_foundry_rule_lens(detected_system, system_obj, gladius_flags, &mut warnings);

    let items = obj
        .get("items")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);

    let id = extract_actor_id(obj, gladius_flags, &name);
    let race_id = extract_race(system_obj, items, &mut warnings);
    let alignment = extract_alignment(system_obj);
    let deity = extract_deity(system_obj);
    let size = extract_size(system_obj);
    let stats = extract_abilities(system_obj, &mut warnings);
    let skills = extract_skills(system_obj, &mut warnings);

    let mut advancement = Vec::new();
    let mut abilities = Vec::new();
    let mut spells = Vec::new();
    let mut equipment = Vec::new();
    let mut equip_slots = BTreeMap::new();
    extract_items(
        items,
        &mut advancement,
        &mut abilities,
        &mut spells,
        &mut equipment,
        &mut equip_slots,
        &mut warnings,
    );

    if advancement.is_empty() {
        let declared_level = system_obj
            .get("details")
            .and_then(|d| d.get("level"))
            .and_then(extract_u32_field)
            .unwrap_or(0);
        if declared_level > 0 {
            warnings.push(format!(
                "Foundry actor declares level {declared_level} in system.details.level but has no class items"
            ));
        }
    }

    let mut choices = BTreeMap::new();
    if let Some(canonical_size) = size {
        choices.insert("foundry.size".to_string(), canonical_size.to_string());
    }

    let draft = CharacterDraft {
        id,
        name,
        race_id,
        campaign: detected_system.default_campaign().to_string(),
        alignment,
        character_type: pcgen_core::default_character_type(),
        stats,
        advancement,
        skills,
        spells,
        equipment,
        equip_slots,
        abilities,
        choices,
        deity,
        horizon_lens: Some(resolved_lens.horizon),
        active_lens_id: Some(resolved_lens.id),
        ..CharacterDraft::default()
    };

    Ok(FoundryImportReport {
        draft,
        detected_system,
        warnings,
    })
}

fn detect_foundry_system(
    root: &serde_json::Map<String, Value>,
    system_obj: &serde_json::Map<String, Value>,
    gladius_flags: Option<&serde_json::Map<String, Value>>,
) -> FoundrySystemKind {
    if let Some(flags) = gladius_flags {
        if let Some(exporter) = flags.get("exporter").and_then(Value::as_str) {
            let lower = exporter.trim().to_ascii_lowercase();
            if lower.contains("pf1") {
                return FoundrySystemKind::Pf1;
            }
            if lower.contains("d35e") {
                return FoundrySystemKind::D35E;
            }
        }
        if let Some(sys) = flags.get("system").and_then(Value::as_str) {
            let lower = sys.trim().to_ascii_lowercase();
            if lower == "pf1" {
                return FoundrySystemKind::Pf1;
            }
            if lower == "d35e" {
                return FoundrySystemKind::D35E;
            }
        }
    }

    if let Some(sys_id) = root
        .get("_stats")
        .and_then(|s| s.get("systemId"))
        .and_then(Value::as_str)
    {
        let lower = sys_id.trim().to_ascii_lowercase();
        if lower == "pf1" {
            return FoundrySystemKind::Pf1;
        }
        if lower == "d35e" {
            return FoundrySystemKind::D35E;
        }
    }

    if let Some(lens_str) = extract_explicit_lens_id(system_obj, gladius_flags) {
        let lower = lens_str.to_ascii_lowercase();
        if lower.starts_with("pf1") {
            return FoundrySystemKind::Pf1;
        }
        if lower.starts_with("dnd35") || lower.starts_with("dnd30") {
            return FoundrySystemKind::D35E;
        }
    }

    let attributes = system_obj.get("attributes").and_then(Value::as_object);
    let has_pf1_attrs = attributes.is_some_and(|attrs| {
        attrs.contains_key("cmb") || attrs.contains_key("cmd") || attrs.contains_key("savingThrows")
    });
    if has_pf1_attrs {
        return FoundrySystemKind::Pf1;
    }

    let has_d35e_saves = system_obj.get("saves").is_some_and(|val| !val.is_null());
    if has_d35e_saves {
        return FoundrySystemKind::D35E;
    }

    let has_pf1_traits = system_obj
        .get("traits")
        .and_then(Value::as_object)
        .is_some_and(|traits| traits.contains_key("size"));
    if has_pf1_traits {
        return FoundrySystemKind::Pf1;
    }

    FoundrySystemKind::D35E
}

fn extract_explicit_lens_id<'a>(
    system_obj: &'a serde_json::Map<String, Value>,
    gladius_flags: Option<&'a serde_json::Map<String, Value>>,
) -> Option<&'a str> {
    if let Some(flags) = gladius_flags {
        for key in ["rule_lens", "ruleLens"] {
            if let Some(raw) = flags
                .get(key)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                return Some(raw);
            }
        }
    }
    system_obj
        .get("details")
        .and_then(|d| d.get("ruleLens").or_else(|| d.get("rule_lens")))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn resolve_foundry_rule_lens(
    detected: FoundrySystemKind,
    system_obj: &serde_json::Map<String, Value>,
    gladius_flags: Option<&serde_json::Map<String, Value>>,
    warnings: &mut Vec<String>,
) -> RuleLens {
    let Some(explicit) = extract_explicit_lens_id(system_obj, gladius_flags) else {
        return detected.default_rule_lens();
    };
    match explicit.to_ascii_lowercase().as_str() {
        "dnd30" => RuleLens::dnd30(),
        "dnd35" => RuleLens::dnd35(),
        "pf1_core" => RuleLens::pf1_core(),
        "pf1_unchained" => RuleLens::pf1_unchained(),
        _ => {
            warnings.push(format!(
                "Unrecognized built-in rule lens `{explicit}`; preserved lens ID with {} horizon defaults",
                detected.as_str()
            ));
            let mut lens = detected.default_rule_lens();
            lens.id = LensId::new(explicit);
            lens
        }
    }
}

fn extract_actor_id(
    root: &serde_json::Map<String, Value>,
    gladius_flags: Option<&serde_json::Map<String, Value>>,
    name: &str,
) -> String {
    if let Some(id) = gladius_flags
        .and_then(|f| f.get("draftId").or_else(|| f.get("draft_id")))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return id.to_string();
    }
    if let Some(id) = root
        .get("_id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return id.to_string();
    }
    slugify_id(name)
}

fn slugify_id(name: &str) -> String {
    let mut slug = String::new();
    let mut prev_dash = false;
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !slug.is_empty() {
            slug.push('-');
            prev_dash = true;
        }
    }
    while slug.ends_with('-') {
        slug.pop();
    }
    if slug.is_empty() {
        "foundry-actor".to_string()
    } else {
        slug
    }
}

fn extract_string_field(value: &Value) -> Option<String> {
    if let Some(text) = value.as_str() {
        let trimmed = text.trim();
        return (!trimmed.is_empty()).then(|| trimmed.to_string());
    }
    if let Some(obj) = value.as_object() {
        for key in ["value", "name", "label"] {
            if let Some(text) = obj.get(key).and_then(Value::as_str) {
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    return Some(trimmed.to_string());
                }
            }
        }
    }
    None
}

fn extract_u32_field(value: &Value) -> Option<u32> {
    if let Some(n) = value.as_u64() {
        return u32::try_from(n).ok();
    }
    if let Some(n) = value.as_i64() {
        return u32::try_from(n).ok();
    }
    if let Some(f) = value.as_f64() {
        if f.is_finite() && f >= 0.0 && f <= f64::from(u32::MAX) {
            return Some(f.round() as u32);
        }
    }
    if let Some(s) = value.as_str() {
        return s.trim().parse::<u32>().ok();
    }
    if let Some(obj) = value.as_object() {
        for key in ["value", "total", "level", "levels"] {
            if let Some(inner) = obj.get(key).and_then(extract_u32_field) {
                return Some(inner);
            }
        }
    }
    None
}

fn extract_i32_field(value: &Value) -> Option<i32> {
    if let Some(n) = value.as_i64() {
        return i32::try_from(n).ok();
    }
    if let Some(n) = value.as_u64() {
        return i32::try_from(n).ok();
    }
    if let Some(f) = value.as_f64() {
        if f.is_finite() && f >= f64::from(i32::MIN) && f <= f64::from(i32::MAX) {
            return Some(f.round() as i32);
        }
    }
    if let Some(s) = value.as_str() {
        return s.trim().parse::<i32>().ok();
    }
    None
}

fn extract_f64_field(value: &Value) -> Option<f64> {
    if let Some(f) = value.as_f64() {
        return f.is_finite().then_some(f);
    }
    if let Some(s) = value.as_str() {
        return s.trim().parse::<f64>().ok().filter(|f| f.is_finite());
    }
    None
}

fn extract_race(
    system_obj: &serde_json::Map<String, Value>,
    items: &[Value],
    warnings: &mut Vec<String>,
) -> String {
    for item in items {
        let is_race = item
            .get("type")
            .and_then(Value::as_str)
            .is_some_and(|t| t.eq_ignore_ascii_case("race"));
        if is_race {
            if let Some(name) = item
                .get("name")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                return name.to_string();
            }
        }
    }
    if let Some(race) = system_obj
        .get("details")
        .and_then(|d| d.get("race"))
        .and_then(extract_string_field)
    {
        return race;
    }
    warnings.push("Foundry actor missing race; defaulted `race_id` to `Human`".to_string());
    "Human".to_string()
}

fn extract_alignment(system_obj: &serde_json::Map<String, Value>) -> String {
    let raw = system_obj
        .get("details")
        .and_then(|d| d.get("alignment"))
        .and_then(extract_string_field);
    let Some(raw) = raw else {
        return "TN".to_string();
    };
    match raw.trim().to_ascii_lowercase().as_str() {
        "lg" | "lawful good" => "LG".to_string(),
        "ng" | "neutral good" => "NG".to_string(),
        "cg" | "chaotic good" => "CG".to_string(),
        "ln" | "lawful neutral" => "LN".to_string(),
        "tn" | "n" | "neutral" | "true neutral" => "TN".to_string(),
        "cn" | "chaotic neutral" => "CN".to_string(),
        "le" | "lawful evil" => "LE".to_string(),
        "ne" | "neutral evil" => "NE".to_string(),
        "ce" | "chaotic evil" => "CE".to_string(),
        _ => raw.trim().to_string(),
    }
}

fn extract_deity(system_obj: &serde_json::Map<String, Value>) -> Option<String> {
    system_obj
        .get("details")
        .and_then(|d| d.get("deity"))
        .and_then(extract_string_field)
}

fn extract_size(system_obj: &serde_json::Map<String, Value>) -> Option<&'static str> {
    let raw = system_obj
        .get("traits")
        .and_then(|t| t.get("size"))
        .and_then(extract_string_field)
        .or_else(|| {
            system_obj
                .get("details")
                .and_then(|d| d.get("size"))
                .and_then(extract_string_field)
        })?;
    match raw.trim().to_ascii_lowercase().as_str() {
        "fine" | "f" => Some("Fine"),
        "dim" | "diminutive" | "d" => Some("Diminutive"),
        "tiny" | "t" => Some("Tiny"),
        "sm" | "small" | "s" => Some("Small"),
        "med" | "medium" | "m" => Some("Medium"),
        "lg" | "large" | "l" => Some("Large"),
        "huge" | "h" => Some("Huge"),
        "grg" | "gargantuan" | "g" => Some("Gargantuan"),
        "col" | "colossal" | "c" => Some("Colossal"),
        _ => None,
    }
}

fn extract_abilities(
    system_obj: &serde_json::Map<String, Value>,
    warnings: &mut Vec<String>,
) -> BTreeMap<String, i32> {
    let mut stats = BTreeMap::new();
    let Some(abilities_obj) = system_obj.get("abilities").and_then(Value::as_object) else {
        warnings.push(
            "Foundry actor missing `system.abilities`; defaulted core abilities to 10".to_string(),
        );
        for key in ["STR", "DEX", "CON", "INT", "WIS", "CHA"] {
            stats.insert(key.to_string(), 10);
        }
        return stats;
    };

    for (lower, upper) in [
        ("str", "STR"),
        ("dex", "DEX"),
        ("con", "CON"),
        ("int", "INT"),
        ("wis", "WIS"),
        ("cha", "CHA"),
    ] {
        let entry = abilities_obj
            .get(lower)
            .or_else(|| abilities_obj.get(upper));
        match entry.and_then(Value::as_object) {
            Some(map) => {
                if map
                    .get("nonability")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
                {
                    continue;
                }
                let score = map
                    .get("base")
                    .and_then(extract_i32_field)
                    .or_else(|| map.get("value").and_then(extract_i32_field))
                    .or_else(|| map.get("total").and_then(extract_i32_field));
                match score {
                    Some(val) => {
                        stats.insert(upper.to_string(), val);
                    }
                    None => {
                        warnings.push(format!(
                            "Foundry actor ability `{lower}` missing numeric score; defaulted {upper} to 10"
                        ));
                        stats.insert(upper.to_string(), 10);
                    }
                }
            }
            None => {
                if let Some(val) = entry.and_then(extract_i32_field) {
                    stats.insert(upper.to_string(), val);
                } else {
                    warnings.push(format!(
                        "Foundry actor missing ability `{lower}`; defaulted {upper} to 10"
                    ));
                    stats.insert(upper.to_string(), 10);
                }
            }
        }
    }
    stats
}

fn canonical_foundry_skill_name(key: &str, entry: &serde_json::Map<String, Value>) -> String {
    for field in ["name", "label"] {
        if let Some(text) = entry
            .get(field)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            return text.to_string();
        }
    }
    match key.trim().to_ascii_lowercase().as_str() {
        "acr" => "Acrobatics".to_string(),
        "apr" => "Appraise".to_string(),
        "art" => "Artistry".to_string(),
        "bal" => "Balance".to_string(),
        "blf" => "Bluff".to_string(),
        "clm" => "Climb".to_string(),
        "con" => "Concentration".to_string(),
        "crf" => "Craft".to_string(),
        "dec" => "Decipher Script".to_string(),
        "dev" => "Disable Device".to_string(),
        "dip" => "Diplomacy".to_string(),
        "dis" => "Disguise".to_string(),
        "esc" => "Escape Artist".to_string(),
        "fly" => "Fly".to_string(),
        "for" => "Forgery".to_string(),
        "gat" => "Gather Information".to_string(),
        "han" => "Handle Animal".to_string(),
        "hea" => "Heal".to_string(),
        "hid" => "Hide".to_string(),
        "int" => "Intimidate".to_string(),
        "jmp" => "Jump".to_string(),
        "kar" => "Knowledge (Arcana)".to_string(),
        "kdu" => "Knowledge (Dungeoneering)".to_string(),
        "ken" => "Knowledge (Engineering)".to_string(),
        "kge" => "Knowledge (Geography)".to_string(),
        "khi" => "Knowledge (History)".to_string(),
        "klo" => "Knowledge (Local)".to_string(),
        "kna" => "Knowledge (Nature)".to_string(),
        "kno" => "Knowledge (Nobility)".to_string(),
        "kpl" => "Knowledge (Planes)".to_string(),
        "kre" => "Knowledge (Religion)".to_string(),
        "lin" => "Linguistics".to_string(),
        "lis" => "Listen".to_string(),
        "lor" => "Lore".to_string(),
        "mos" => "Move Silently".to_string(),
        "opl" => "Open Lock".to_string(),
        "per" => "Perception".to_string(),
        "prf" => "Perform".to_string(),
        "pro" => "Profession".to_string(),
        "rid" => "Ride".to_string(),
        "sen" => "Sense Motive".to_string(),
        "slt" => "Sleight of Hand".to_string(),
        "spl" => "Spellcraft".to_string(),
        "spt" => "Spot".to_string(),
        "src" => "Search".to_string(),
        "ste" => "Stealth".to_string(),
        "sur" => "Survival".to_string(),
        "swm" => "Swim".to_string(),
        "tmb" => "Tumble".to_string(),
        "umd" => "Use Magic Device".to_string(),
        "usr" => "Use Rope".to_string(),
        other => other.to_string(),
    }
}

fn extract_skills(
    system_obj: &serde_json::Map<String, Value>,
    warnings: &mut Vec<String>,
) -> BTreeMap<String, f64> {
    let mut skills = BTreeMap::new();
    let Some(skills_obj) = system_obj.get("skills").and_then(Value::as_object) else {
        return skills;
    };
    let mut saw_derived_without_rank = false;

    for (key, value) in skills_obj {
        let Some(entry) = value.as_object() else {
            continue;
        };
        let skill_name = canonical_foundry_skill_name(key, entry);
        let rank = entry
            .get("rank")
            .or_else(|| entry.get("ranks"))
            .and_then(extract_f64_field);
        if let Some(r) = rank {
            if r > 0.0 {
                skills.insert(skill_name.clone(), r);
            }
        } else if entry.contains_key("total") || entry.contains_key("mod") {
            saw_derived_without_rank = true;
        }

        if let Some(sub_skills) = entry.get("subSkills").and_then(Value::as_object) {
            for (sub_key, sub_val) in sub_skills {
                let Some(sub_entry) = sub_val.as_object() else {
                    continue;
                };
                if let Some(sub_rank) = sub_entry
                    .get("rank")
                    .or_else(|| sub_entry.get("ranks"))
                    .and_then(extract_f64_field)
                {
                    if sub_rank > 0.0 {
                        let sub_label = sub_entry
                            .get("name")
                            .or_else(|| sub_entry.get("label"))
                            .and_then(Value::as_str)
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .unwrap_or(sub_key.as_str());
                        skills.insert(format!("{skill_name} ({sub_label})"), sub_rank);
                    }
                }
            }
        }
    }

    if saw_derived_without_rank && skills.is_empty() {
        warnings.push(
            "Foundry actor `system.skills` contained derived totals without raw `rank` fields; skill ranks left empty"
                .to_string(),
        );
    }
    skills
}

fn extract_items(
    items: &[Value],
    advancement: &mut Vec<AdvancementFrame>,
    abilities: &mut Vec<(String, String)>,
    spells: &mut Vec<DraftSpell>,
    equipment: &mut Vec<String>,
    equip_slots: &mut BTreeMap<String, String>,
    warnings: &mut Vec<String>,
) {
    let mut seen_abilities = BTreeSet::new();
    for item in items {
        let Some(item_obj) = item.as_object() else {
            continue;
        };
        let Some(item_type) = item_obj.get("type").and_then(Value::as_str) else {
            continue;
        };
        let Some(item_name) = item_obj
            .get("name")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let item_sys = item_obj
            .get("system")
            .or_else(|| item_obj.get("data"))
            .and_then(Value::as_object);

        match item_type.trim().to_ascii_lowercase().as_str() {
            "class" => extract_class_item(item_name, item_sys, advancement, warnings),
            "feat" => {
                let category = feat_category_for_item(item_sys);
                let dedup_key = (category.to_string(), item_name.to_ascii_lowercase());
                if seen_abilities.insert(dedup_key) {
                    abilities.push((category.to_string(), item_name.to_string()));
                }
            }
            "spell" => spells.push(extract_spell_item(item_name, item_sys)),
            "weapon" => extract_equipment_item(item_name, item_sys, true, equipment, equip_slots),
            "equipment" | "consumable" | "loot" | "container" => {
                extract_equipment_item(item_name, item_sys, false, equipment, equip_slots);
            }
            "race" | "buff" | "attack" => {}
            other => {
                warnings.push(format!(
                    "Ignored unrecognized Foundry item `{item_name}` of type `{other}`"
                ));
            }
        }
    }
}

fn extract_class_item(
    class_name: &str,
    item_sys: Option<&serde_json::Map<String, Value>>,
    advancement: &mut Vec<AdvancementFrame>,
    warnings: &mut Vec<String>,
) {
    let raw_level = item_sys
        .and_then(|sys| sys.get("level").or_else(|| sys.get("levels")))
        .and_then(extract_u32_field)
        .unwrap_or(0);
    if raw_level == 0 {
        warnings.push(format!(
            "Foundry class item `{class_name}` had missing or zero level; skipped"
        ));
        return;
    }
    let capped_level = raw_level.min(pcgen_core::character::MAX_TRACKED_CLASS_LEVEL);
    if capped_level < raw_level {
        warnings.push(format!(
            "Foundry class item `{class_name}` level {raw_level} exceeded cap; clamped to {capped_level}"
        ));
    }

    let total_hp = item_sys
        .and_then(|sys| sys.get("hp"))
        .and_then(extract_i32_field)
        .filter(|&hp| hp > 0);
    let count_i32 = capped_level as i32;
    for cls_lvl in 1..=capped_level {
        let char_level = advancement.len() as u32 + 1;
        let hp = total_hp
            .map(|total| total / count_i32 + i32::from(cls_lvl as i32 <= total % count_i32));
        let mut frame = AdvancementFrame::single(
            char_level,
            class_name.to_string(),
            cls_lvl,
            hp.unwrap_or(0),
            0,
        );
        if hp.is_none() {
            frame.lanes[0].hit_points_gained = None;
        }
        advancement.push(frame);
    }
}

fn feat_category_for_item(item_sys: Option<&serde_json::Map<String, Value>>) -> &'static str {
    let subtype = item_sys
        .and_then(|sys| sys.get("subType").or_else(|| sys.get("featType")))
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("feat");
    match subtype.to_ascii_lowercase().as_str() {
        "trait" => "Trait",
        "racial" => "Special Ability",
        _ => "FEAT",
    }
}

fn extract_spell_item(
    spell_name: &str,
    item_sys: Option<&serde_json::Map<String, Value>>,
) -> DraftSpell {
    let level = item_sys
        .and_then(|sys| sys.get("level"))
        .and_then(extract_u32_field)
        .unwrap_or(0);
    let source_raw = item_sys
        .and_then(|sys| sys.get("source"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let spellbook = item_sys
        .and_then(|sys| sys.get("spellbook"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    let class_id = source_raw
        .filter(|s| !s.starts_with("Domain:"))
        .map(ToString::to_string);
    let times_memorized = item_sys
        .and_then(|sys| {
            sys.get("preparation")
                .and_then(Value::as_object)
                .and_then(|prep| {
                    prep.get("preparedAmount")
                        .or_else(|| prep.get("value"))
                        .and_then(extract_u32_field)
                })
                .or_else(|| {
                    sys.get("prepared")
                        .and_then(|v| v.as_bool().map(u32::from).or_else(|| extract_u32_field(v)))
                })
        })
        .unwrap_or(0);

    DraftSpell {
        name: spell_name.to_string(),
        level,
        class_id,
        times_memorized,
        book: spellbook,
    }
}

fn extract_equipment_item(
    item_name: &str,
    item_sys: Option<&serde_json::Map<String, Value>>,
    is_weapon: bool,
    equipment: &mut Vec<String>,
    equip_slots: &mut BTreeMap<String, String>,
) {
    equipment.push(item_name.to_string());
    let equipped = item_sys
        .and_then(|sys| sys.get("equipped"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if !equipped {
        return;
    }
    let key = item_name.to_ascii_lowercase();
    if is_weapon {
        let held = item_sys
            .and_then(|sys| sys.get("held"))
            .and_then(Value::as_str)
            .map(|s| s.trim().to_ascii_lowercase());
        let slot = match held.as_deref() {
            Some("2h" | "two_hands" | "twohanded") => "two_hands",
            Some("oh" | "offhand" | "secondary") => "secondary",
            _ => "primary",
        };
        equip_slots.insert(key, slot.to_string());
    }
}
