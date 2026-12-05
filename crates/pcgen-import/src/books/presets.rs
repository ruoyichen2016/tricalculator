//! Core tabletop `RuleLens` and `CutSpec` TOML preset loaders (`data/lenses/*.toml`).
//!
//! Pure tabletop lenses live in `data/lenses/` and are validated here to reject:
//! - any unknown fields, unknown canonical facet names, or overlapping non-subtrack masks;
//! - any versioned `v1`/`v2` tokens in lens, cut, or skill identifiers;
//! - any external-extension namespace symbols inside core tabletop lens files.

use crate::error::ImportError;
use pcgen_core::coords::{CutId, LensId};
use pcgen_core::extensions::is_external_symbol;
use pcgen_core::facet_mask::{CutSkillEntry, CutSpec, FacetMask, OpenSubTrackKind};
use pcgen_core::rule_lens::{FrameLens, HorizonLens, RuleLens};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

/// Canonical TOML format marker for declarative lens preset files.
pub const LENS_FORMAT: &str = "gladius.lens";

/// Validated lens preset pairing an 8-axis [`RuleLens`] with its [`CutSpec`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoadedLensPreset {
    pub id: LensId,
    pub name: String,
    pub edition: String,
    pub description: String,
    pub lens: RuleLens,
    pub cut: CutSpec,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct TomlLensFile {
    format: String,
    id: String,
    name: String,
    #[serde(default)]
    edition: String,
    #[serde(default)]
    description: String,
    frame: FrameLens,
    horizon: HorizonLens,
    cut: TomlCutSpec,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct TomlCutSpec {
    id: String,
    name: String,
    skills: Vec<TomlCutSkillEntry>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct TomlCutSkillEntry {
    id: String,
    name: String,
    facets: Vec<String>,
    key_ability: String,
    #[serde(default)]
    armor_check_penalty: bool,
    #[serde(default)]
    trained_only: bool,
    #[serde(default)]
    sub_track: Option<OpenSubTrackKind>,
}

/// Returns `true` if `value` contains a forbidden version suffix token (`v1`/`v2`).
pub(crate) fn has_forbidden_version_token(value: &str) -> bool {
    value
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|tok| !tok.is_empty())
        .any(|tok| {
            let lower = tok.to_ascii_lowercase();
            lower == "v1" || lower == "v2" || lower.ends_with("v1") || lower.ends_with("v2")
        })
}

fn is_valid_key_ability(ability: &str) -> bool {
    matches!(
        ability,
        "STR" | "DEX" | "CON" | "INT" | "WIS" | "CHA" | "NONE"
    )
}

fn resolve_skill_entry(
    source: &Path,
    entry: TomlCutSkillEntry,
    allow_external: bool,
) -> Result<CutSkillEntry, ImportError> {
    if entry.id.trim().is_empty() || entry.name.trim().is_empty() {
        return Err(ImportError::validation(format!(
            "{}: cut skill entry must have non-empty id and name",
            source.display()
        )));
    }
    if has_forbidden_version_token(&entry.id) {
        return Err(ImportError::validation(format!(
            "{}: cut skill id '{}' contains forbidden version token (v1/v2)",
            source.display(),
            entry.id
        )));
    }
    if !allow_external && is_external_symbol(&entry.id) {
        return Err(ImportError::validation(format!(
            "{}: core lens skill id '{}' must not reference an external namespace",
            source.display(),
            entry.id
        )));
    }
    if !is_valid_key_ability(&entry.key_ability) {
        return Err(ImportError::validation(format!(
            "{}: skill '{}' has invalid key_ability '{}' (expected STR/DEX/CON/INT/WIS/CHA/NONE)",
            source.display(),
            entry.id,
            entry.key_ability
        )));
    }
    if entry.facets.is_empty() {
        return Err(ImportError::validation(format!(
            "{}: skill '{}' must declare at least one canonical facet",
            source.display(),
            entry.id
        )));
    }

    let mut mask = FacetMask::EMPTY;
    for facet_name in &entry.facets {
        let bit = FacetMask::from_canonical_name(facet_name).ok_or_else(|| {
            ImportError::validation(format!(
                "{}: skill '{}' references unknown canonical facet '{facet_name}'",
                source.display(),
                entry.id
            ))
        })?;
        if mask.intersects(bit) {
            return Err(ImportError::duplicate(format!(
                "{}: skill '{}' lists duplicate facet '{facet_name}'",
                source.display(),
                entry.id
            )));
        }
        mask |= bit;
    }

    Ok(CutSkillEntry {
        id: entry.id,
        name: entry.name,
        mask,
        key_ability: entry.key_ability,
        armor_check_penalty: entry.armor_check_penalty,
        trained_only: entry.trained_only,
        sub_track: entry.sub_track,
    })
}

fn validate_lens_header(
    source: &Path,
    raw: &TomlLensFile,
    allow_external: bool,
) -> Result<(), ImportError> {
    if raw.format != LENS_FORMAT {
        return Err(ImportError::unsupported_format(
            source,
            format!(
                "expected format = \"{LENS_FORMAT}\", found '{}'",
                raw.format
            ),
        ));
    }
    if raw.id.trim().is_empty() || raw.name.trim().is_empty() {
        return Err(ImportError::validation(format!(
            "{}: lens id and name must be non-empty",
            source.display()
        )));
    }
    if raw.cut.id.trim().is_empty() || raw.cut.name.trim().is_empty() {
        return Err(ImportError::validation(format!(
            "{}: cut id and name must be non-empty",
            source.display()
        )));
    }
    if raw.cut.skills.is_empty() {
        return Err(ImportError::validation(format!(
            "{}: cut '{}' must define at least one skill",
            source.display(),
            raw.cut.id
        )));
    }
    for (label, value) in [
        ("lens id", raw.id.as_str()),
        ("cut id", raw.cut.id.as_str()),
        ("horizon.skill_cut", raw.horizon.skill_cut.cut_id.as_str()),
    ] {
        if has_forbidden_version_token(value) {
            return Err(ImportError::validation(format!(
                "{}: {label} '{value}' contains forbidden version token (v1/v2)",
                source.display()
            )));
        }
        if !allow_external && is_external_symbol(value) {
            return Err(ImportError::validation(format!(
                "{}: core lens {label} '{value}' must not reference an external namespace",
                source.display()
            )));
        }
    }
    if raw.horizon.skill_cut.cut_id.as_str() != raw.cut.id {
        return Err(ImportError::validation(format!(
            "{}: horizon.skill_cut '{}' does not match cut.id '{}'",
            source.display(),
            raw.horizon.skill_cut.cut_id,
            raw.cut.id
        )));
    }
    Ok(())
}

fn parse_lens_toml_internal(
    source: &Path,
    text: &str,
    allow_external: bool,
) -> Result<LoadedLensPreset, ImportError> {
    let raw: TomlLensFile = toml::from_str(text).map_err(|err| ImportError::toml(source, err))?;
    validate_lens_header(source, &raw, allow_external)?;

    let mut seen_skill_ids = BTreeSet::new();
    let mut skills = Vec::with_capacity(raw.cut.skills.len());
    for entry in raw.cut.skills {
        let key = entry.id.to_ascii_lowercase();
        if !seen_skill_ids.insert(key) {
            return Err(ImportError::duplicate(format!(
                "{}: duplicate skill id '{}' in cut '{}'",
                source.display(),
                entry.id,
                raw.cut.id
            )));
        }
        skills.push(resolve_skill_entry(source, entry, allow_external)?);
    }

    let cut = CutSpec {
        id: CutId::new(raw.cut.id),
        name: raw.cut.name,
        skills,
    };
    if !cut.is_pairwise_disjoint() {
        return Err(ImportError::validation(format!(
            "{}: cut '{}' has overlapping facet masks across non-subtrack skills",
            source.display(),
            cut.id
        )));
    }

    let id = LensId::new(raw.id);
    let lens = RuleLens {
        id: id.clone(),
        frame: raw.frame,
        horizon: raw.horizon,
    };
    Ok(LoadedLensPreset {
        id,
        name: raw.name,
        edition: raw.edition,
        description: raw.description,
        lens,
        cut,
    })
}

/// Parse a lens TOML string for an opt-in external extension pack.
///
/// The caller (`extension_loader`) is responsible for enforcing strict
/// `<ns>:<pack_id>:` namespace ownership on the resulting preset.
pub(crate) fn parse_lens_for_extension(
    path: &Path,
    text: &str,
) -> Result<LoadedLensPreset, ImportError> {
    parse_lens_toml_internal(path, text, true)
}

/// Parse and validate a pure tabletop core lens TOML string.
pub fn parse_core_lens_str(
    source_label: &str,
    text: &str,
) -> Result<LoadedLensPreset, ImportError> {
    parse_lens_toml_internal(Path::new(source_label), text, false)
}

/// Load and validate a single pure tabletop lens preset from disk (`data/lenses/*.toml`).
pub fn load_core_lens_file(path: &Path) -> Result<LoadedLensPreset, ImportError> {
    let text = fs::read_to_string(path).map_err(|err| ImportError::io(path, err))?;
    parse_lens_toml_internal(path, &text, false)
}

/// Load and validate every pure tabletop lens preset (`*.toml`) inside `dir` in sorted order.
pub fn load_core_lenses_dir(dir: &Path) -> Result<BTreeMap<LensId, LoadedLensPreset>, ImportError> {
    let mut paths = Vec::new();
    let entries = fs::read_dir(dir).map_err(|err| ImportError::io(dir, err))?;
    for entry in entries {
        let entry = entry.map_err(|err| ImportError::io(dir, err))?;
        let path = entry.path();
        if path.is_file() && path.extension().is_some_and(|ext| ext == "toml") {
            paths.push(path);
        }
    }
    paths.sort();

    let mut presets = BTreeMap::new();
    for path in paths {
        let preset = load_core_lens_file(&path)?;
        if presets.contains_key(&preset.id) {
            return Err(ImportError::duplicate(format!(
                "{}: duplicate core lens id '{}'",
                path.display(),
                preset.id
            )));
        }
        presets.insert(preset.id.clone(), preset);
    }
    Ok(presets)
}

/// Load a specific pure tabletop lens preset by ID from `dir`.
pub fn load_core_lens_by_id(dir: &Path, lens_id: &str) -> Result<LoadedLensPreset, ImportError> {
    let mut all = load_core_lenses_dir(dir)?;
    all.remove(&LensId::new(lens_id)).ok_or_else(|| {
        ImportError::missing(format!(
            "core lens '{lens_id}' not found in '{}'",
            dir.display()
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_core::extensions::EXTERNAL_SYMBOL_NAMESPACE;
    use pcgen_core::rule_lens::{
        AggLens, CombatManeuverKind, ConcentrationLens, ContestLens, DrClosureLens,
        FavoredClassLens, ManeuverSlotMode,
    };
    use std::path::PathBuf;

    fn lenses_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("data")
            .join("lenses")
    }

    #[test]
    fn loads_all_four_pure_tabletop_core_lenses_with_exact_rule_lens_parity() {
        let dir = lenses_dir();
        let presets = match load_core_lenses_dir(&dir) {
            Ok(map) => map,
            Err(err) => panic!("failed to load core lenses from {}: {err}", dir.display()),
        };

        let expected_ids = ["dnd30", "dnd35", "pf1_core", "pf1_unchained"];
        assert_eq!(presets.len(), expected_ids.len());
        for id in expected_ids {
            assert!(
                presets.contains_key(&LensId::new(id)),
                "missing core tabletop lens '{id}'"
            );
        }

        // Exact 8-axis RuleLens parity with pcgen-core constructors.
        let dnd30 = match presets.get(&LensId::new("dnd30")) {
            Some(p) => p,
            None => panic!("missing dnd30 preset"),
        };
        assert_eq!(dnd30.lens, RuleLens::dnd30());
        assert!(dnd30.lens.horizon.crit_stack.allows_stacking());
        assert_eq!(dnd30.lens.horizon.dr_closure, DrClosureLens::Dnd35Strict);
        for legacy_skill in [
            "scry",
            "wilderness_lore",
            "innuendo",
            "pick_pocket",
            "intuit_direction",
            "read_lips",
            "alchemy",
            "animal_empathy",
        ] {
            assert!(
                dnd30.cut.find_by_id(legacy_skill).is_some(),
                "Cut30e missing 3.0e skill '{legacy_skill}'"
            );
        }

        let dnd35 = match presets.get(&LensId::new("dnd35")) {
            Some(p) => p,
            None => panic!("missing dnd35 preset"),
        };
        assert_eq!(dnd35.lens, RuleLens::dnd35());
        assert!(!dnd35.lens.horizon.crit_stack.allows_stacking());
        assert_eq!(dnd35.lens.horizon.contest, ContestLens::Dnd35Opposed);
        assert_eq!(
            dnd35
                .lens
                .horizon
                .contest
                .slot_mode(CombatManeuverKind::Grapple),
            ManeuverSlotMode::ReplaceMeleeAttack
        );
        assert_eq!(
            dnd35
                .lens
                .horizon
                .contest
                .slot_mode(CombatManeuverKind::Sunder),
            ManeuverSlotMode::StandardAction
        );
        for core_35_skill in [
            "spot",
            "listen",
            "search",
            "hide",
            "move_silently",
            "balance",
            "jump",
            "tumble",
            "concentration",
        ] {
            assert!(
                dnd35.cut.find_by_id(core_35_skill).is_some(),
                "Cut35e missing 3.5e skill '{core_35_skill}'"
            );
        }

        let pf1_core = match presets.get(&LensId::new("pf1_core")) {
            Some(p) => p,
            None => panic!("missing pf1_core preset"),
        };
        assert_eq!(pf1_core.lens, RuleLens::pf1_core());
        assert_eq!(pf1_core.cut.skills.len(), 35);
        assert_eq!(
            pf1_core.lens.horizon.concentration,
            ConcentrationLens::CasterCheck
        );
        assert_eq!(pf1_core.lens.horizon.contest, ContestLens::Pf1CmbCmd);
        assert_eq!(
            pf1_core
                .lens
                .horizon
                .contest
                .slot_mode(CombatManeuverKind::Sunder),
            ManeuverSlotMode::ReplaceMeleeAttack
        );
        assert_eq!(
            pf1_core
                .lens
                .horizon
                .contest
                .slot_mode(CombatManeuverKind::Grapple),
            ManeuverSlotMode::StandardAction
        );
        assert_eq!(
            pf1_core.lens.frame.favored_class,
            FavoredClassLens::Pf1Bonus { allowed_count: 1 }
        );
        let pf1_dd = match pf1_core.cut.find_by_id("disable_device") {
            Some(s) => s,
            None => panic!("PF1 Core missing disable_device"),
        };
        assert_eq!(pf1_dd.mask, FacetMask::PF1_DISABLE_DEVICE);
        let pf1_perc = match pf1_core.cut.find_by_id("perception") {
            Some(s) => s,
            None => panic!("PF1 Core missing perception"),
        };
        assert_eq!(pf1_perc.mask, FacetMask::PERCEPTION);
        assert!(pf1_core.cut.find_by_id("fly").is_some());
        assert!(pf1_core.cut.find_by_id("linguistics").is_some());
        assert!(pf1_core.cut.find_by_id("stealth").is_some());
        assert!(pf1_core.cut.find_by_id("acrobatics").is_some());

        let pf1_unchained = match presets.get(&LensId::new("pf1_unchained")) {
            Some(p) => p,
            None => panic!("missing pf1_unchained preset"),
        };
        assert_eq!(pf1_unchained.lens, RuleLens::pf1_unchained());
        assert_eq!(pf1_unchained.cut.skills.len(), 12);
        assert_eq!(
            pf1_unchained.lens.horizon.aggregation,
            AggLens::FractionalUnified
        );
        for unchained_skill in [
            "acrobatics",
            "athletics",
            "finesse",
            "influence",
            "nature",
            "perception",
            "performance",
            "religion",
            "society",
            "spellcraft",
            "stealth",
            "survival",
        ] {
            assert!(
                pf1_unchained.cut.find_by_id(unchained_skill).is_some(),
                "CutPf1Unchained12 missing skill '{unchained_skill}'"
            );
        }
    }

    #[test]
    fn rejects_external_namespace_and_version_tokens_in_core_lenses() {
        let external_id = format!("{EXTERNAL_SYMBOL_NAMESPACE}:sample:cut");
        let ext_toml = format!(
            r#"
format = "gladius.lens"
id = "{external_id}"
name = "Bad Core Lens"

[frame]
skill_rank_model = "pf1_class_bonus"
favored_class = {{ mode = "pf1_bonus", allowed_count = 1 }}
prc_save = "reduced_startup"

[horizon]
skill_cut = "{external_id}"
feat_cadence = "every2_levels"
aggregation = "tabular_per_class"
contest = "pf1_cmb_cmd"
crit_stack = "non_stacking"
die_size_chart = "pf1_unified2015"
concentration = "caster_check"
dr_closure = "pf1_enhancement_closure"

[cut]
id = "{external_id}"
name = "Bad Cut"

[[cut.skills]]
id = "perception"
name = "Perception"
facets = ["listen", "search", "spot", "read_lips"]
key_ability = "WIS"
"#
        );
        assert!(parse_core_lens_str("bad_ext.toml", &ext_toml).is_err());

        let versioned_toml = r#"
format = "gladius.lens"
id = "dnd35_v2"
name = "Versioned Lens"

[frame]
skill_rank_model = "dnd35_quad_first"
favored_class = { mode = "dnd35_xp_penalty" }
prc_save = "same_as_base"

[horizon]
skill_cut = "dnd35_v2"
feat_cadence = "every3_levels"
aggregation = "tabular_per_class"
contest = "dnd35_opposed"
crit_stack = "non_stacking"
die_size_chart = "dnd35_dmg"
concentration = "skill_on_demand"
dr_closure = "dnd35_strict"

[cut]
id = "dnd35_v2"
name = "Versioned Cut"

[[cut.skills]]
id = "spot"
name = "Spot"
facets = ["spot"]
key_ability = "WIS"
"#;
        assert!(parse_core_lens_str("bad_ver.toml", versioned_toml).is_err());
    }

    #[test]
    fn rejects_overlapping_facets_and_unknown_facet_names() {
        let overlap_toml = r#"
format = "gladius.lens"
id = "overlap_test"
name = "Overlap Test"

[frame]
skill_rank_model = "dnd35_quad_first"
favored_class = { mode = "dnd35_xp_penalty" }
prc_save = "same_as_base"

[horizon]
skill_cut = "overlap_test"
feat_cadence = "every3_levels"
aggregation = "tabular_per_class"
contest = "dnd35_opposed"
crit_stack = "non_stacking"
die_size_chart = "dnd35_dmg"
concentration = "skill_on_demand"
dr_closure = "dnd35_strict"

[cut]
id = "overlap_test"
name = "Overlap Cut"

[[cut.skills]]
id = "a"
name = "A"
facets = ["spot"]
key_ability = "WIS"

[[cut.skills]]
id = "b"
name = "B"
facets = ["spot", "listen"]
key_ability = "WIS"
"#;
        assert!(parse_core_lens_str("overlap.toml", overlap_toml).is_err());

        let unknown_facet_toml = overlap_toml.replace("\"spot\", \"listen\"", "\"nonexistent\"");
        assert!(parse_core_lens_str("unknown.toml", &unknown_facet_toml).is_err());
    }
}
