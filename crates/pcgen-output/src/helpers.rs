//! Shared formatting, escaping, and domain-validity helpers for snapshot renderers.

use pcgen_core::class_play::PactQuality;
use pcgen_core::shadow_magic::MysteryGrade;
use pcgen_core::truenaming::UtteranceLexicon;
use pcgen_engine_core::{CharacterSnapshot, DomainValidity, SnapshotDomain};
use std::collections::BTreeMap;

/// True when the snapshot cannot publish core derived values at all
/// (either no domain is available or the root `CoreStats` domain is unavailable).
pub(crate) fn is_globally_unavailable(snapshot: &CharacterSnapshot) -> bool {
    !snapshot.any_domain_available() || !snapshot.is_domain_available(SnapshotDomain::CoreStats)
}

/// Return the deduplicated unavailability reasons for `domain`, or `None` when available.
pub(crate) fn domain_unavailable_reasons(
    snapshot: &CharacterSnapshot,
    domain: SnapshotDomain,
) -> Option<Vec<String>> {
    match snapshot.domain_validity(domain) {
        DomainValidity::Available => None,
        DomainValidity::Unavailable { reasons } => Some(reasons),
    }
}

/// All domains currently marked unavailable, in canonical [`SnapshotDomain::ALL`] order.
pub(crate) fn unavailable_domains(
    snapshot: &CharacterSnapshot,
) -> Vec<(SnapshotDomain, Vec<String>)> {
    SnapshotDomain::ALL
        .iter()
        .filter_map(|&domain| {
            domain_unavailable_reasons(snapshot, domain).map(|reasons| (domain, reasons))
        })
        .collect()
}

/// Human-readable display name for a [`SnapshotDomain`].
pub(crate) fn domain_label(domain: SnapshotDomain) -> &'static str {
    match domain {
        SnapshotDomain::CoreStats => "Core Stats",
        SnapshotDomain::Combat => "Combat",
        SnapshotDomain::Skills => "Skills",
        SnapshotDomain::Spellcasting => "Spellcasting",
        SnapshotDomain::Psionics => "Psionics",
        SnapshotDomain::Companions => "Companions",
        SnapshotDomain::NonVancian => "Non-Vancian",
        SnapshotDomain::General => "General",
    }
}

/// Escape text for safe inclusion in HTML elements and attributes.
pub(crate) fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Escape a CSV field per RFC 4180 only when quoting is required.
pub(crate) fn escape_csv(value: &str) -> String {
    if value.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

/// Standard D&D 3.5e ability modifier: `floor((score - 10) / 2)`.
pub(crate) fn ability_modifier(score: i32) -> i32 {
    (score - 10).div_euclid(2)
}

/// Canonical size name for a [`CharacterSnapshot::size_rank`].
pub(crate) fn size_rank_label(size_rank: usize) -> &'static str {
    match size_rank {
        0 => "Fine",
        1 => "Diminutive",
        2 => "Tiny",
        3 => "Small",
        4 => "Medium",
        5 => "Large",
        6 => "Huge",
        7 => "Gargantuan",
        8 => "Colossal",
        _ => "Medium",
    }
}

/// Foundry D35E short size code for a [`CharacterSnapshot::size_rank`].
pub(crate) fn foundry_size_code(size_rank: usize) -> &'static str {
    match size_rank {
        0 => "fine",
        1 => "dim",
        2 => "tiny",
        3 => "sm",
        4 => "med",
        5 => "lg",
        6 => "huge",
        7 => "grg",
        8 => "col",
        _ => "med",
    }
}

pub(crate) fn pact_quality_label(quality: PactQuality) -> &'static str {
    match quality {
        PactQuality::Good => "Good",
        PactQuality::Poor => "Poor",
    }
}

pub(crate) fn mystery_grade_label(grade: MysteryGrade) -> &'static str {
    match grade {
        MysteryGrade::Fundamental => "Fundamental",
        MysteryGrade::Apprentice => "Apprentice",
        MysteryGrade::Initiate => "Initiate",
        MysteryGrade::Master => "Master",
    }
}

pub(crate) fn lexicon_label(lexicon: UtteranceLexicon) -> &'static str {
    match lexicon {
        UtteranceLexicon::EvolvingMind => "Evolving Mind",
        UtteranceLexicon::CraftedTool => "Crafted Tool",
        UtteranceLexicon::PerfectedMap => "Perfected Map",
    }
}

/// Canonical D&D 3.5e display order for the six core ability scores.
pub(crate) const CORE_ABILITY_ORDER: [&str; 6] = ["STR", "DEX", "CON", "INT", "WIS", "CHA"];

/// Look up a saving throw total by canonical prefix (`Fortitude`/`Fort`, `Reflex`/`Ref`, `Will`).
pub(crate) fn find_save(saves: &BTreeMap<String, i32>, candidates: &[&str]) -> Option<i32> {
    for candidate in candidates {
        if let Some(&val) = saves.get(*candidate) {
            return Some(val);
        }
        if let Some((_, &val)) = saves
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(candidate))
        {
            return Some(val);
        }
    }
    None
}

/// Extract deduplicated class levels from available snapshot domains.
///
/// Prefers `ClassLevel_*` variables when `General` is available (matching clean
/// display names from caster/manifester/martial metadata when present), and
/// falls back to available caster/manifester/gestalt metadata for snapshots
/// constructed without seeded variables.
pub(crate) fn extract_class_levels(snapshot: &CharacterSnapshot) -> BTreeMap<String, i32> {
    let mut preferred_names: BTreeMap<String, String> = BTreeMap::new();
    let mut register_name = |name: &str| {
        let key = normalize_class_key(name);
        if !key.is_empty() {
            preferred_names
                .entry(key)
                .or_insert_with(|| name.trim().to_string());
        }
    };

    if snapshot.is_domain_available(SnapshotDomain::Spellcasting) {
        for class_id in snapshot.caster_levels.keys() {
            register_name(class_id);
        }
    }
    if snapshot.is_domain_available(SnapshotDomain::Psionics) {
        for class_id in snapshot.manifester_levels.keys() {
            register_name(class_id);
        }
    }
    if snapshot.is_domain_available(SnapshotDomain::NonVancian) {
        if let Some(martial) = &snapshot.martial_adept {
            for track in &martial.tracks {
                register_name(&track.class_id);
            }
        }
    }
    if snapshot.is_domain_available(SnapshotDomain::General) {
        for interaction in &snapshot.class_interactions {
            register_name(&interaction.class_id);
        }
    }

    let mut by_key: BTreeMap<String, (String, i32)> = BTreeMap::new();
    if snapshot.is_domain_available(SnapshotDomain::General) {
        for (var_name, &level) in &snapshot.variables {
            if level <= 0 {
                continue;
            }
            let Some(raw) = var_name.strip_prefix("ClassLevel_") else {
                continue;
            };
            let decoded = decode_class_level_name(raw);
            let key = normalize_class_key(&decoded);
            if key.is_empty() {
                continue;
            }
            let display = preferred_names
                .get(&key)
                .cloned()
                .unwrap_or_else(|| title_case_words(&decoded));
            by_key
                .entry(key)
                .and_modify(|(_, existing)| {
                    if level > *existing {
                        *existing = level;
                    }
                })
                .or_insert((display, level));
        }
    }

    if by_key.is_empty() {
        if snapshot.is_domain_available(SnapshotDomain::Spellcasting) {
            for (class_id, &level) in &snapshot.caster_levels {
                if level > 0 {
                    let key = normalize_class_key(class_id);
                    if !key.is_empty() {
                        by_key.entry(key).or_insert((class_id.clone(), level));
                    }
                }
            }
        }
        if snapshot.is_domain_available(SnapshotDomain::Psionics) {
            for (class_id, &level) in &snapshot.manifester_levels {
                if level > 0 {
                    let key = normalize_class_key(class_id);
                    if !key.is_empty() {
                        by_key.entry(key).or_insert((class_id.clone(), level));
                    }
                }
            }
        }
    }

    by_key.into_values().collect()
}

fn decode_class_level_name(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'_' && i + 2 < bytes.len() {
            let hex_slice = &raw[i + 1..i + 3];
            if let Ok(code) = u8::from_str_radix(hex_slice, 16) {
                if matches!(code, b' ' | b'\'' | b'-' | b'/' | b'(' | b')') {
                    out.push(code as char);
                    i += 3;
                    continue;
                }
            }
        }
        if bytes[i] == b'_' {
            out.push(' ');
        } else {
            out.push(bytes[i] as char);
        }
        i += 1;
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn normalize_class_key(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn title_case_words(input: &str) -> String {
    input
        .split_whitespace()
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => {
                    let mut titled = first.to_uppercase().to_string();
                    titled.push_str(chars.as_str());
                    titled
                }
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Deterministic 16-character hexadecimal ID (Foundry VTT item ID length) using FNV-1a 64-bit.
pub(crate) fn deterministic_id(namespace: &str, index: usize, label: &str) -> String {
    const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const FNV_PRIME: u64 = 0x0100_0000_01b3;
    let mut hash = FNV_OFFSET;
    let input = format!("{namespace}:{index}:{label}");
    for byte in input.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    format!("{hash:016x}")
}
