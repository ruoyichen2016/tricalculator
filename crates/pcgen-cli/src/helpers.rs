use anyhow::{Context, Result};
use pcgen_builder::{CharacterRepository, LevelUpLane, NativeSaveEnvelope};
use std::collections::BTreeMap;
use std::path::Path;

/// Anchors the dataset opens for a class, for `REPLACES` targets that missed.
///
/// Guessing similarity between two names proved unreliable (`MonkAC` vs
/// `MonkBonusAC` have no useful edit distance, and word-overlap rules started
/// matching unrelated anchors), so instead of inventing a "near miss" verdict
/// this reports what the class actually offers.  A human can then decide
/// whether the target is a spelling disagreement or an anchor the dataset
/// never opened.
pub(crate) fn available_anchors(features: &[String], class_id: &str) -> Vec<String> {
    let prefix = pcgen_core::feature_match_key(class_id);
    let mut anchors: Vec<String> = Vec::new();
    for line in features {
        for segment in line.split([',', '|']) {
            let segment = segment.trim();
            let Some(tag) = segment
                .strip_prefix("TYPE.")
                .or_else(|| segment.strip_prefix("type."))
            else {
                continue;
            };
            // Only class-namespaced anchors are interesting here; drop the
            // generic quality words (`SpecialQuality`, `Extraordinary`).
            let lower = tag.to_ascii_lowercase();
            if matches!(
                lower.as_str(),
                "specialquality"
                    | "specialattack"
                    | "extraordinary"
                    | "supernatural"
                    | "spelllike"
                    | "classfeature"
                    | "classfeatures"
                    | "acf"
                    | "internal"
            ) {
                continue;
            }
            // Only anchors belonging to this class: the raw sweep sees every
            // class's guarded lines, and listing all of them buries the answer.
            if !prefix.is_empty() && !tag.to_ascii_lowercase().starts_with(&prefix) {
                continue;
            }
            if !anchors.iter().any(|existing| existing == tag) {
                anchors.push(tag.to_string());
            }
        }
    }
    anchors.sort();
    anchors
}

/// Read, migrate if legacy, and deserialize a native character save envelope from disk.
pub(crate) fn read_envelope(path: &Path) -> Result<NativeSaveEnvelope> {
    let bytes =
        std::fs::read(path).with_context(|| format!("failed to read {}", path.display()))?;
    let (envelope, _) = pcgen_save_migrate::migrate_save_bytes(&bytes)
        .with_context(|| format!("failed to load {}", path.display()))?;
    Ok(envelope)
}

/// Write a native save through the repository so the previous version is
/// backed up and `pcgen undo` can restore it.
pub(crate) fn save_envelope(path: &Path, envelope: &NativeSaveEnvelope) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }
    let root = path.parent().unwrap_or_else(|| Path::new("."));
    CharacterRepository::new(root)
        .with_live_path(path)
        .save(envelope)
        .with_context(|| format!("failed to write {}", path.display()))?;
    Ok(())
}

/// Pair repeatable `--lane` classes with repeatable `--lane-hp` values.
pub(crate) fn build_lanes(
    classes: &[String],
    hit_points: &[i32],
    archetypes: &[String],
    substitutions: &[String],
    subclasses: &[String],
) -> Vec<LevelUpLane> {
    let non_empty = |values: &[String], index: usize| {
        values
            .get(index)
            .filter(|value| !value.trim().is_empty())
            .cloned()
    };
    classes
        .iter()
        .enumerate()
        .map(|(index, class_id)| LevelUpLane {
            class_id: class_id.clone(),
            hp_gained: hit_points.get(index).copied(),
            archetype: non_empty(archetypes, index),
            substitution_level: non_empty(substitutions, index),
            subclass: non_empty(subclasses, index),
        })
        .collect()
}

pub(crate) fn top_counts(histogram: &BTreeMap<String, usize>, limit: usize) -> Vec<(&str, usize)> {
    let mut entries: Vec<(&str, usize)> = histogram
        .iter()
        .map(|(tag, count)| (tag.as_str(), *count))
        .collect();
    // Deterministic: sort by count desc, then tag name asc.
    entries.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    entries.truncate(limit);
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn top_counts_sorts_deterministically_and_truncates() {
        let hist = BTreeMap::from([
            ("BETA".to_string(), 5),
            ("ALPHA".to_string(), 5),
            ("GAMMA".to_string(), 10),
            ("DELTA".to_string(), 1),
        ]);
        assert_eq!(
            top_counts(&hist, 3),
            vec![("GAMMA", 10), ("ALPHA", 5), ("BETA", 5)]
        );
    }

    #[test]
    fn available_anchors_filters_generic_and_other_class_tags() {
        let features = vec![
            "CATEGORY=ACF,TYPE.MonkAC|TYPE.SpecialQuality|TYPE.FighterBonusFeats".to_string(),
            "TYPE.MonkFastMovement,TYPE.MonkAC,TYPE.Extraordinary".to_string(),
        ];
        assert_eq!(
            available_anchors(&features, "Monk"),
            vec!["MonkAC".to_string(), "MonkFastMovement".to_string()]
        );
    }

    #[test]
    fn build_lanes_pairs_positional_values_and_drops_blank_strings() {
        let lanes = build_lanes(
            &["Wizard".to_string(), "Rogue".to_string()],
            &[4],
            &["  ".to_string(), "Scout".to_string()],
            &[],
            &["Evoker".to_string()],
        );
        assert_eq!(lanes.len(), 2);
        assert_eq!(lanes[0].class_id, "Wizard");
        assert_eq!(lanes[0].hp_gained, Some(4));
        assert_eq!(lanes[0].archetype, None);
        assert_eq!(lanes[0].subclass.as_deref(), Some("Evoker"));
        assert_eq!(lanes[1].class_id, "Rogue");
        assert_eq!(lanes[1].hp_gained, None);
        assert_eq!(lanes[1].archetype.as_deref(), Some("Scout"));
        assert_eq!(lanes[1].subclass, None);
    }
}
