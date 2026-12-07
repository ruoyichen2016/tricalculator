//! Shared formatting, escaping, lens projection, and domain-validity helpers for snapshot renderers.

use pcgen_core::abstract_values::{CritProfile, D20Mult, DiceTerm, ManeuverMod};
use pcgen_core::class_play::PactQuality;
use pcgen_core::creature_body::{CreatureBody, RaceBranchAxis, TemplateCostModel};
use pcgen_core::domain::TemplateKind;
use pcgen_core::monster_progression::{MonsterChassisKind, MonsterProgressionRef};
use pcgen_core::rule_lens::{ContestLens, FavoredClassLens};
use pcgen_core::shadow_magic::MysteryGrade;
use pcgen_core::slot_algebra::SlotPayload;
use pcgen_core::truenaming::UtteranceLexicon;
use pcgen_core::weapon_modes::{CreatureSize, PostThrowState, WeaponSpec, WeaponUsageMode};
use pcgen_engine_core::lens_eval::{
    evaluate_maneuver_defense, special_size_modifier, ManeuverDefenseInput, SituationalSkillBonus,
};
use pcgen_engine_core::wield_eval::{evaluate_weapon_modes, WeaponEvalContext};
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

/// Active [`pcgen_core::coords::LensId`] string resolved on `snapshot`, defaulting to `"dnd35"`.
pub(crate) fn active_lens_id(snapshot: &CharacterSnapshot) -> &str {
    let raw = snapshot.active_rule_lens.id.as_str().trim();
    if raw.is_empty() {
        "dnd35"
    } else {
        raw
    }
}

/// Human-readable active rule lens badge string (including skill cut / horizon override info).
pub(crate) fn active_lens_badge(snapshot: &CharacterSnapshot) -> String {
    let lens_id = active_lens_id(snapshot);
    let cut_id = snapshot.active_rule_lens.horizon.skill_cut.cut_id.as_str();
    let mut parts = vec![lens_id.to_string()];
    if !cut_id.is_empty() && !cut_id.eq_ignore_ascii_case(lens_id) {
        parts.push(format!("cut: {cut_id}"));
    }
    if snapshot.horizon_lens_overridden {
        parts.push("horizon override".to_string());
    }
    if parts.len() == 1 {
        parts.into_iter().next().unwrap_or_default()
    } else {
        format!("{} ({})", parts[0], parts[1..].join(", "))
    }
}

/// True when `snapshot`'s active `RuleLens` resolves combat maneuvers via PF1 CMB/CMD.
pub(crate) fn is_pf1_contest(snapshot: &CharacterSnapshot) -> bool {
    snapshot.active_rule_lens.horizon.contest == ContestLens::Pf1CmbCmd
}

/// Active Favored Class Bonus summary when the lens uses `FavoredClassLens::Pf1Bonus`.
///
/// Honors `SnapshotDomain::General` suppression before reading any recorded FCB entries
/// from `snapshot.choices` or `snapshot.variables`.
pub(crate) fn fcb_summary(snapshot: &CharacterSnapshot) -> Option<String> {
    let FavoredClassLens::Pf1Bonus { allowed_count } =
        snapshot.active_rule_lens.frame.favored_class
    else {
        return None;
    };
    let noun = if allowed_count == 1 {
        "favored class"
    } else {
        "favored classes"
    };
    let mut details = Vec::new();
    if snapshot.is_domain_available(SnapshotDomain::General) {
        for (key, value) in &snapshot.choices {
            let lower = key.to_ascii_lowercase();
            if lower.starts_with("fcb") || lower.starts_with("favored_class") {
                details.push(format!("{key}={value}"));
            }
        }
        for (key, &value) in &snapshot.variables {
            let lower = key.to_ascii_lowercase();
            if value != 0 && (lower.starts_with("fcb") || lower.starts_with("favored_class")) {
                details.push(format!("{key} {value:+}"));
            }
        }
    }
    if details.is_empty() {
        Some(format!("PF1 Favored Class Bonus ({allowed_count} {noun})"))
    } else {
        Some(format!(
            "PF1 Favored Class Bonus ({allowed_count} {noun}; {})",
            details.join(", ")
        ))
    }
}

/// Lookup an ability score by code (case-insensitive), defaulting to 10.
pub(crate) fn stat_score(snapshot: &CharacterSnapshot, code: &str) -> i32 {
    snapshot
        .stats
        .get(code)
        .copied()
        .or_else(|| {
            snapshot
                .stats
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(code))
                .map(|(_, &v)| v)
        })
        .unwrap_or(10)
}

/// Attack/AC size modifier for a canonical [`CharacterSnapshot::size_rank`].
pub(crate) fn attack_size_modifier(size_rank: usize) -> i32 {
    match size_rank {
        0 => 8,
        1 => 4,
        2 => 2,
        3 => 1,
        4 => 0,
        5 => -1,
        6 => -2,
        7 => -4,
        8 => -8,
        _ => 0,
    }
}

/// Combat maneuver statistics projected under the active [`ContestLens`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ManeuverSummary {
    Dnd35Grapple {
        grapple: i32,
    },
    Pf1CmbCmd {
        cmb: i32,
        cmd: i32,
        flat_footed_cmd: i32,
    },
}

/// Compute combat maneuver metrics under `snapshot.active_rule_lens.horizon.contest`.
pub(crate) fn maneuver_summary(snapshot: &CharacterSnapshot) -> ManeuverSummary {
    match snapshot.active_rule_lens.horizon.contest {
        ContestLens::Dnd35Opposed => ManeuverSummary::Dnd35Grapple {
            grapple: snapshot.grapple_attack,
        },
        ContestLens::Pf1CmbCmd => {
            let size = CreatureSize::from_step_index(snapshot.size_rank as i32);
            let str_mod = ability_modifier(stat_score(snapshot, "STR"));
            let dex_mod = ability_modifier(stat_score(snapshot, "DEX"));
            let special_size = special_size_modifier(size, ContestLens::Pf1CmbCmd);
            let cmb = snapshot
                .base_attack_bonus
                .saturating_add(str_mod)
                .saturating_add(special_size);
            let def = evaluate_maneuver_defense(
                ContestLens::Pf1CmbCmd,
                ManeuverDefenseInput {
                    bab: snapshot.base_attack_bonus,
                    str_mod,
                    dex_mod,
                    size,
                    deflection_bonus: 0,
                    dodge_bonus: 0,
                    misc_ac_cmd_bonus: 0,
                    maneuver_defense_mod: ManeuverMod::default(),
                },
            );
            ManeuverSummary::Pf1CmbCmd {
                cmb,
                cmd: def.defense,
                flat_footed_cmd: def.flat_footed_defense,
            }
        }
    }
}

/// Skill display row projected from `snapshot.projected_skills` or `snapshot.skills`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OutputSkillRow {
    pub id: String,
    pub name: String,
    pub display_label: String,
    pub total: i32,
    pub key_ability: Option<String>,
    pub is_class_skill: Option<bool>,
    pub is_trained: Option<bool>,
    pub effective_rank_f64: Option<String>,
    pub situational_tags: Vec<String>,
}

/// Extract canonical skill rows from `snapshot.projected_skills` when present,
/// falling back cleanly to `snapshot.skills` for legacy / unprojected 3.5e snapshots.
pub(crate) fn extract_display_skills(
    snapshot: &CharacterSnapshot,
) -> (Option<String>, Vec<OutputSkillRow>) {
    if let Some(table) = &snapshot.projected_skills {
        if !table.skills.is_empty() {
            let rows = table
                .skills
                .iter()
                .map(|skill| {
                    let total = skill
                        .total_check_bonus
                        .clamp(i64::from(i32::MIN), i64::from(i32::MAX))
                        as i32;
                    let situational_tags = skill
                        .situational_modifiers
                        .iter()
                        .map(SituationalSkillBonus::formatted_tag)
                        .collect();
                    OutputSkillRow {
                        id: skill.id.clone(),
                        name: skill.name.clone(),
                        display_label: skill.display_label(),
                        total,
                        key_ability: Some(skill.key_ability.clone()),
                        is_class_skill: Some(skill.is_class_skill),
                        is_trained: Some(skill.is_trained),
                        effective_rank_f64: Some(skill.effective_rank.to_string()),
                        situational_tags,
                    }
                })
                .collect();
            return (Some(table.cut_name.clone()), rows);
        }
    }

    let rows = snapshot
        .skills
        .iter()
        .map(|(skill, &total)| OutputSkillRow {
            id: canonical_skill_key(skill),
            name: skill.clone(),
            display_label: skill.clone(),
            total,
            key_ability: None,
            is_class_skill: None,
            is_trained: None,
            effective_rank_f64: None,
            situational_tags: Vec::new(),
        })
        .collect();
    (None, rows)
}

/// Normalized snake_case skill key used by D35E and fallback Foundry exports.
pub(crate) fn canonical_skill_key(skill: &str) -> String {
    let mut out = String::with_capacity(skill.len());
    let mut prev_sep = false;
    for ch in skill.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_sep = false;
        } else if !prev_sep && !out.is_empty() {
            out.push('_');
            prev_sep = true;
        }
    }
    out.trim_end_matches('_').to_string()
}

/// Foundry VTT `pf1` system short skill key (falling back to normalized key for
/// Unchained consolidated or external custom cut skills).
pub(crate) fn pf1_foundry_skill_key(id_or_name: &str) -> String {
    let norm = canonical_skill_key(id_or_name);
    let mapped = match norm.as_str() {
        "acrobatics" => "acr",
        "appraise" => "apr",
        "bluff" => "blf",
        "climb" => "clm",
        "craft" => "crf",
        "diplomacy" => "dip",
        "disable_device" => "dev",
        "disguise" => "dis",
        "escape_artist" => "esc",
        "fly" => "fly",
        "handle_animal" => "han",
        "heal" => "hea",
        "intimidate" => "int",
        "knowledge_arcana" => "kar",
        "knowledge_dungeoneering" => "kdu",
        "knowledge_engineering" => "ken",
        "knowledge_geography" => "kge",
        "knowledge_history" => "khi",
        "knowledge_local" => "klo",
        "knowledge_nature" => "kna",
        "knowledge_nobility" => "kno",
        "knowledge_planes" => "kpl",
        "knowledge_religion" => "kre",
        "linguistics" => "lin",
        "perception" => "per",
        "perform" => "prf",
        "profession" => "pro",
        "ride" => "rid",
        "sense_motive" => "sen",
        "sleight_of_hand" => "slt",
        "spellcraft" => "spl",
        "stealth" => "ste",
        "survival" => "sur",
        "swim" => "swm",
        "use_magic_device" => "umd",
        _ => return norm,
    };
    mapped.to_string()
}

/// One evaluated usage mode line of a multi-modal weapon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WeaponAttackModeLine {
    pub mode_label: String,
    pub delivery: &'static str,
    pub attack_bonus: i32,
    pub damage: String,
    pub crit: String,
    pub notes: Vec<String>,
}

/// Multi-modal weapon attack card projected from `snapshot.multi_modal_weapons`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MultiModalWeaponView {
    pub id: String,
    pub name: String,
    pub is_light: bool,
    pub is_finesseable: bool,
    pub damage_types: Vec<String>,
    pub modes: Vec<WeaponAttackModeLine>,
}

fn format_dice_with_mod(die: DiceTerm, bonus: i32) -> String {
    let total_flat = die.flat_attached.saturating_add(bonus);
    if total_flat == 0 {
        format!("{}d{}", die.count, die.sides)
    } else {
        format!("{}d{}{:+}", die.count, die.sides, total_flat)
    }
}

fn format_crit_string(profile: CritProfile, mult: D20Mult, stack_crits: bool) -> String {
    let threat_low = profile.min_threat_roll(stack_crits).unwrap_or(20);
    let factor = mult.factor();
    if threat_low >= 20 {
        format!("20/x{factor}")
    } else {
        format!("{threat_low}-20/x{factor}")
    }
}

fn has_ability_keyword(snapshot: &CharacterSnapshot, needle: &str) -> bool {
    snapshot.active_abilities.iter().any(|entry| {
        let lower = entry.to_ascii_lowercase().replace('_', " ");
        lower.contains(needle)
    })
}

/// Evaluate all `snapshot.multi_modal_weapons` into renderable attack mode lines.
pub(crate) fn extract_multi_modal_weapons(
    snapshot: &CharacterSnapshot,
) -> Vec<MultiModalWeaponView> {
    if snapshot.multi_modal_weapons.is_empty() {
        return Vec::new();
    }

    let mut ability_mods = BTreeMap::new();
    for code in CORE_ABILITY_ORDER {
        ability_mods.insert(
            code.to_string(),
            ability_modifier(stat_score(snapshot, code)),
        );
    }
    let ctx = WeaponEvalContext {
        ability_mods,
        has_weapon_finesse: has_ability_keyword(snapshot, "weapon finesse"),
        has_quick_draw: has_ability_keyword(snapshot, "quick draw"),
        has_two_weapon_fighting: has_ability_keyword(snapshot, "two-weapon fighting")
            || has_ability_keyword(snapshot, "two weapon fighting"),
        has_double_slice: has_ability_keyword(snapshot, "double slice"),
        has_improved_shield_bash: has_ability_keyword(snapshot, "improved shield bash"),
        has_unhindering_shield: has_ability_keyword(snapshot, "unhindering shield"),
        stat_replacements: Vec::new(),
    };
    let size_mod = attack_size_modifier(snapshot.size_rank);
    let stack_crits = snapshot
        .active_rule_lens
        .horizon
        .crit_stack
        .allows_stacking();

    snapshot
        .multi_modal_weapons
        .iter()
        .map(|spec| project_weapon_spec(snapshot, spec, &ctx, size_mod, stack_crits))
        .collect()
}

fn project_weapon_spec(
    snapshot: &CharacterSnapshot,
    spec: &WeaponSpec,
    ctx: &WeaponEvalContext,
    size_mod: i32,
    stack_crits: bool,
) -> MultiModalWeaponView {
    let eval = evaluate_weapon_modes(spec, ctx);
    let crit = format_crit_string(spec.crit_profile, spec.crit_multiplier, stack_crits);
    let dtype_label = if spec.damage_types.is_empty() {
        None
    } else {
        Some(spec.damage_types.join("/"))
    };

    let mut lines = Vec::new();
    for mode_eval in eval.modes {
        let atk = snapshot
            .base_attack_bonus
            .saturating_add(mode_eval.attack_ability_mod)
            .saturating_add(size_mod);
        match &mode_eval.mode {
            WeaponUsageMode::MeleeOneHanded => {
                let mut notes = Vec::new();
                if let Some(dt) = &dtype_label {
                    notes.push(dt.clone());
                }
                lines.push(WeaponAttackModeLine {
                    mode_label: "Melee (1H)".to_string(),
                    delivery: "melee",
                    attack_bonus: atk,
                    damage: format_dice_with_mod(spec.base_damage, mode_eval.damage_ability_bonus),
                    crit: crit.clone(),
                    notes,
                });
            }
            WeaponUsageMode::MeleeTwoHanded { .. } => {
                let mut notes = Vec::new();
                if let Some(dt) = &dtype_label {
                    notes.push(dt.clone());
                }
                notes.push(if mode_eval.two_hand_power_eligible {
                    "1.5x STR".to_string()
                } else {
                    "1x STR".to_string()
                });
                lines.push(WeaponAttackModeLine {
                    mode_label: "Melee (2H)".to_string(),
                    delivery: "melee",
                    attack_bonus: atk,
                    damage: format_dice_with_mod(spec.base_damage, mode_eval.damage_ability_bonus),
                    crit: crit.clone(),
                    notes,
                });
            }
            WeaponUsageMode::MeleeDouble { end_a, end_b } => {
                if let Some((eval_a, eval_b)) = &mode_eval.double_ends {
                    let atk_a = snapshot
                        .base_attack_bonus
                        .saturating_add(eval_a.attack_ability_mod)
                        .saturating_add(size_mod);
                    let atk_b = snapshot
                        .base_attack_bonus
                        .saturating_add(eval_b.attack_ability_mod)
                        .saturating_add(size_mod);
                    lines.push(WeaponAttackModeLine {
                        mode_label: format!("Double ({})", end_a.label),
                        delivery: "melee",
                        attack_bonus: atk_a,
                        damage: format_dice_with_mod(
                            eval_a.base_damage,
                            eval_a.damage_ability_bonus,
                        ),
                        crit: format_crit_string(
                            eval_a.crit_profile,
                            eval_a.crit_multiplier,
                            stack_crits,
                        ),
                        notes: end_a.damage_types.clone(),
                    });
                    lines.push(WeaponAttackModeLine {
                        mode_label: format!("Double ({})", end_b.label),
                        delivery: "melee",
                        attack_bonus: atk_b,
                        damage: format_dice_with_mod(
                            eval_b.base_damage,
                            eval_b.damage_ability_bonus,
                        ),
                        crit: format_crit_string(
                            eval_b.crit_profile,
                            eval_b.crit_multiplier,
                            stack_crits,
                        ),
                        notes: end_b.damage_types.clone(),
                    });
                }
            }
            WeaponUsageMode::Thrown {
                range_increment,
                post_throw_state,
                ..
            } => {
                let mut notes = Vec::new();
                if let Some(dt) = &dtype_label {
                    notes.push(dt.clone());
                }
                let recovery = match post_throw_state {
                    PostThrowState::DroppedAtTarget => "Dropped",
                    PostThrowState::ReturnNextTurnStart => "Returning",
                    PostThrowState::ImmediateReturn => "Immediate Return",
                };
                notes.push(recovery.to_string());
                if mode_eval
                    .thrown_economy
                    .is_some_and(|econ| econ.can_draw_as_free_action)
                {
                    notes.push("Free Draw".to_string());
                }
                lines.push(WeaponAttackModeLine {
                    mode_label: format!("Thrown ({range_increment} ft)"),
                    delivery: "thrown",
                    attack_bonus: atk,
                    damage: format_dice_with_mod(spec.base_damage, mode_eval.damage_ability_bonus),
                    crit: crit.clone(),
                    notes,
                });
            }
            WeaponUsageMode::Projectile {
                range_increment,
                composite_cap,
            } => {
                let mut notes = Vec::new();
                if let Some(dt) = &dtype_label {
                    notes.push(dt.clone());
                }
                if let Some(cap) = composite_cap {
                    notes.push(format!("Composite +{cap}"));
                }
                lines.push(WeaponAttackModeLine {
                    mode_label: format!("Ranged ({range_increment} ft)"),
                    delivery: "projectile",
                    attack_bonus: atk,
                    damage: format_dice_with_mod(spec.base_damage, mode_eval.damage_ability_bonus),
                    crit: crit.clone(),
                    notes,
                });
            }
        }
    }

    MultiModalWeaponView {
        id: spec.id.clone(),
        name: spec.name.clone(),
        is_light: spec.is_light,
        is_finesseable: spec.is_finesseable,
        damage_types: spec.damage_types.clone(),
        modes: lines,
    }
}

/// Format one multi-modal weapon mode line as a compact human-readable string.
pub(crate) fn format_weapon_mode_summary(line: &WeaponAttackModeLine) -> String {
    if line.notes.is_empty() {
        format!(
            "{}: {:+} ({}, {})",
            line.mode_label, line.attack_bonus, line.damage, line.crit
        )
    } else {
        format!(
            "{}: {:+} ({}, {}; {})",
            line.mode_label,
            line.attack_bonus,
            line.damage,
            line.crit,
            line.notes.join(", ")
        )
    }
}

/// Ability score row aware of `CreatureBody.nonabilities` (`CON = —` for Undead).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DisplayAbilityRow {
    pub code: String,
    pub score: Option<i32>,
    pub modifier: Option<i32>,
    pub is_nonability: bool,
}

impl DisplayAbilityRow {
    pub(crate) fn score_text(&self) -> String {
        match self.score {
            Some(score) if !self.is_nonability => score.to_string(),
            _ => "—".to_string(),
        }
    }

    pub(crate) fn score_and_mod_text(&self) -> String {
        match (self.score, self.modifier) {
            (Some(score), Some(modifier)) if !self.is_nonability => {
                format!("{score} ({modifier:+})")
            }
            _ => "—".to_string(),
        }
    }
}

/// Structured `CreatureBody` summary shared across all 7 output formats.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CreatureBodyDisplay {
    pub species_family: Option<String>,
    pub branch_axis: String,
    pub is_advanced_variant: bool,
    pub progression_ref: Option<MonsterProgressionRef>,
    pub progression_summary: Option<String>,
    pub creature_type: String,
    pub subtypes: Vec<String>,
    pub augmented_subtypes: Vec<String>,
    pub type_and_subtypes: String,
    pub counts_as: Vec<String>,
    pub nonabilities: Vec<String>,
    pub active_racial_traits: Vec<String>,
    pub templates_timeline: Vec<String>,
    pub hp_ability_override: Option<String>,
    pub fort_ability_override: Option<String>,
    pub hp_ability_note: Option<String>,
    pub cost_summary: Option<String>,
}

/// Human-readable display label for a [`MonsterChassisKind`].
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

/// Human-readable progression badge (`"True Dragon · Adult"`, `"Hydra Heads · 8-Headed"`).
pub(crate) fn format_progression_summary(prog: &MonsterProgressionRef) -> String {
    format!(
        "{} · {}",
        monster_chassis_label(prog.chassis),
        prog.tier_label
    )
}

/// True when `stat` is declared a nonability (`—`) on `snapshot.creature_body`.
pub(crate) fn is_nonability_stat(snapshot: &CharacterSnapshot, stat: &str) -> bool {
    snapshot.is_domain_available(SnapshotDomain::CoreStats)
        && snapshot.creature_body.as_ref().is_some_and(|body| {
            body.nonabilities
                .iter()
                .any(|candidate| candidate.eq_ignore_ascii_case(stat))
        })
}

/// Extract ordered ability score rows, replacing nonabilities with `—` (never `0` / `-5`).
pub(crate) fn extract_display_abilities(snapshot: &CharacterSnapshot) -> Vec<DisplayAbilityRow> {
    if !snapshot.is_domain_available(SnapshotDomain::CoreStats) {
        return Vec::new();
    }
    let nonabilities = snapshot.creature_body.as_ref().map(|b| &b.nonabilities);
    let mut emitted = std::collections::BTreeSet::new();
    let mut rows = Vec::new();

    for key in CORE_ABILITY_ORDER {
        let nonab = nonabilities.is_some_and(|set| {
            set.iter()
                .any(|candidate| candidate.eq_ignore_ascii_case(key))
        });
        let found = snapshot
            .stats
            .iter()
            .find(|(candidate, _)| candidate.eq_ignore_ascii_case(key));
        if nonab {
            if let Some((actual, _)) = found {
                emitted.insert(actual.to_ascii_uppercase());
            } else {
                emitted.insert(key.to_string());
            }
            rows.push(DisplayAbilityRow {
                code: key.to_string(),
                score: None,
                modifier: None,
                is_nonability: true,
            });
        } else if let Some((actual, &score)) = found {
            emitted.insert(actual.to_ascii_uppercase());
            rows.push(DisplayAbilityRow {
                code: key.to_string(),
                score: Some(score),
                modifier: Some(ability_modifier(score)),
                is_nonability: false,
            });
        }
    }

    for (key, &score) in &snapshot.stats {
        let upper = key.to_ascii_uppercase();
        if emitted.insert(upper.clone()) {
            let nonab = is_nonability_stat(snapshot, key);
            rows.push(DisplayAbilityRow {
                code: key.clone(),
                score: (!nonab).then_some(score),
                modifier: (!nonab).then_some(ability_modifier(score)),
                is_nonability: nonab,
            });
        }
    }
    if let Some(set) = nonabilities {
        for nonab in set {
            let upper = nonab.to_ascii_uppercase();
            if emitted.insert(upper) {
                rows.push(DisplayAbilityRow {
                    code: nonab.clone(),
                    score: None,
                    modifier: None,
                    is_nonability: true,
                });
            }
        }
    }
    rows
}

/// Extract structured `CreatureBody` display metadata when `CoreStats` is available.
pub(crate) fn creature_body_display(snapshot: &CharacterSnapshot) -> Option<CreatureBodyDisplay> {
    if !snapshot.is_domain_available(SnapshotDomain::CoreStats) {
        return None;
    }
    let body: &CreatureBody = snapshot.creature_body.as_ref()?;
    let type_and_subtypes = if body.subtypes.is_empty() {
        body.creature_type.clone()
    } else {
        format!("{} ({})", body.creature_type, body.subtypes.join(", "))
    };
    let active_racial_traits: Vec<String> = body
        .racial_slot_tree
        .nodes
        .values()
        .filter_map(|node| match &node.payload {
            SlotPayload::FeatureGrant(grant) => Some(grant.display_name.clone()),
            _ => None,
        })
        .collect();
    let templates_timeline: Vec<String> = body
        .applied_templates
        .iter()
        .map(|rec| match (rec.kind, rec.acquired_at_level) {
            (TemplateKind::Inherited, _) => format!("{} [Inherited]", rec.template_id),
            (TemplateKind::Acquired, Some(lvl)) => {
                format!("{} [Acquired @L{lvl}]", rec.template_id)
            }
            (TemplateKind::Acquired, None) => format!("{} [Acquired]", rec.template_id),
        })
        .collect();
    let hp_ability_note = match (
        body.hp_ability_override.as_deref(),
        body.nonabilities.contains("CON"),
    ) {
        (Some(stat), true) => Some(format!("{stat} to HP/Fort (CON —)")),
        (Some(stat), false) => Some(format!("{stat} to HP")),
        (None, true) => Some("0 CON bonus HP (CON —)".to_string()),
        (None, false) => None,
    };
    let cost_summary = match body.cost_model {
        TemplateCostModel::LevelAdjustment => body.level_adjustment.and_then(|la| {
            (la != 0 || !body.applied_templates.is_empty()).then(|| format!("LA {la:+}"))
        }),
        TemplateCostModel::CrAdjustment => body.cr_adjustment.and_then(|cr| {
            (cr != 0 || !body.applied_templates.is_empty()).then(|| format!("CR {cr:+}"))
        }),
    };

    let progression_summary = body
        .progression_ref
        .as_ref()
        .map(format_progression_summary);

    Some(CreatureBodyDisplay {
        species_family: body.species_family.clone(),
        branch_axis: body.branch_axis.as_str().to_string(),
        is_advanced_variant: body.branch_axis == RaceBranchAxis::AdvancedVariant,
        progression_ref: body.progression_ref.clone(),
        progression_summary,
        creature_type: body.creature_type.clone(),
        subtypes: body.subtypes.clone(),
        augmented_subtypes: body.augmented_subtypes.clone(),
        type_and_subtypes,
        counts_as: body.counts_as.iter().cloned().collect(),
        nonabilities: body.nonabilities.iter().cloned().collect(),
        active_racial_traits,
        templates_timeline,
        hp_ability_override: body.hp_ability_override.clone(),
        fort_ability_override: body.fort_ability_override.clone(),
        hp_ability_note,
        cost_summary,
    })
}
