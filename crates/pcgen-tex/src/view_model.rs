//! Pure view-model adapter transforming [`CharacterSnapshot`], [`RuleLens`], and
//! optional [`SheetExtras`] into a domain-suppression-safe 4-page sheet model.
//!
//! Invariant: whenever `snapshot.is_domain_available(domain)` is `false` (whether
//! due to direct diagnostics, `CoreStats` cascade, or unattributed global failures),
//! the corresponding [`DomainSection`] is strictly [`DomainSection::Suppressed`]
//! and zero numeric values from that domain are copied into the view model.

use pcgen_core::build::BuildHistory;
use pcgen_core::creature_body::RaceBranchAxis;
use pcgen_core::domain::TemplateKind;
use pcgen_core::equipment::EquipSlot;
use pcgen_core::facet_mask::{CutSpec, FacetMask, ModifierClassification};
use pcgen_core::monster_progression::{MonsterChassisKind, MonsterProgressionRef};
use pcgen_core::rule_lens::{ConcentrationLens, ContestLens, RuleLens};
use pcgen_core::slot_algebra::SlotPayload;
use pcgen_core::weapon_modes::{PostThrowState, WeaponSpec, WeaponUsageMode};
use pcgen_core::EquipmentDefinition;
use pcgen_engine_core::{
    CharacterSnapshot, CompanionSnapshot, DomainValidity, IncarnumSnapshot, MartialAdeptSnapshot,
    PactBindingSnapshot, ShadowMagicSnapshot, SnapshotDomain, TruenamingSnapshot,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub use crate::extras::build_sheet_extras;

/// Explicit domain availability wrapper guaranteeing suppressed domains never
/// leak stale or fabricated numbers into rendered `.tex` output.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DomainSection<T> {
    Available(T),
    Suppressed {
        domain: SnapshotDomain,
        reasons: Vec<String>,
    },
}

/// Optional structured enrichments from higher-level callers (weapons, skill cuts,
/// `ArcanistHybrid` racks, `SlotTree` features, coins/charges, subordinates, chronicle).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SheetExtras {
    #[serde(default)]
    pub portrait_monogram: Option<String>,
    #[serde(default)]
    pub temp_hp: Option<i32>,
    #[serde(default)]
    pub weapons: Vec<WeaponSpec>,
    #[serde(default)]
    pub mechanism_cards: Vec<MechanismCardView>,
    #[serde(default)]
    pub skill_cut: Option<CutSpec>,
    #[serde(default)]
    pub situational_skill_mods: Vec<SituationalSkillMod>,
    #[serde(default)]
    pub arcanist_racks: Vec<ArcanistRackView>,
    #[serde(default)]
    pub concentration_bonuses: BTreeMap<String, i32>,
    #[serde(default)]
    pub metamagic_notes: Vec<String>,
    #[serde(default)]
    pub currency: Option<CurrencyPurse>,
    #[serde(default)]
    pub charge_slots: Vec<ChargeSlotView>,
    #[serde(default)]
    pub feature_nodes: Vec<FeatureTreeEntry>,
    #[serde(default)]
    pub subordinates: Vec<SubordinateStratumView>,
    #[serde(default)]
    pub build_history: Option<BuildHistory>,
    #[serde(default)]
    pub fcb_progress: Vec<FcbProgressView>,
    #[serde(default)]
    pub active_archetypes: Vec<String>,
    #[serde(default)]
    pub wield_topology_summary: Option<String>,
}

/// Keyed fractional Favored Class Bonus (FCB) progress bar entry for Page 1 & Page 4.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FcbProgressView {
    pub class_family: String,
    pub option_id: String,
    pub exact_fraction: String,
    pub granted: i64,
    pub progress_num: u32,
    pub progress_den: u32,
}

/// Situational sub-facet skill bonus evaluated against a [`CutSpec`] via [`FacetMask`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SituationalSkillMod {
    pub label: String,
    pub mask: FacetMask,
    pub bonus: i32,
}

/// Actionable mechanism / class-play card rendered on Page 1 alongside weapon cards.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MechanismCardView {
    pub name: String,
    pub action_cost: String,
    pub summary: String,
    #[serde(default)]
    pub uses_max: u32,
    #[serde(default)]
    pub uses_remaining: u32,
}

/// `ArcanistHybrid` preparation & casting rack rendered on Page 2.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArcanistRackView {
    pub class_name: String,
    pub caster_level: i32,
    pub spell_level: u32,
    pub prep_distinct_slots: u32,
    pub cast_slots_total: u32,
    pub cast_slots_remaining: u32,
    #[serde(default)]
    pub prepared_spells: Vec<String>,
    #[serde(default)]
    pub quick_study_ready: bool,
    #[serde(default)]
    pub metamixing_ready: bool,
}

/// Coinage summary for Page 3.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CurrencyPurse {
    pub pp: u32,
    pub gp: u32,
    pub sp: u32,
    pub cp: u32,
}

/// Charged staff, wand, rod, or pool slot rendered on Page 3.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChargeSlotView {
    pub name: String,
    pub category: String,
    pub max_charges: u32,
    pub remaining_charges: u32,
    #[serde(default)]
    pub note: String,
}

/// Feature entry in the 2-column `SlotTree` Features Tome on Page 3,
/// preserving `ui_series_group` continuity and standing-guard active/suppressed state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeatureTreeEntry {
    pub slot_path: String,
    pub name: String,
    pub ui_series_group: String,
    #[serde(default)]
    pub detail: String,
    pub active: bool,
    #[serde(default)]
    pub suppressed_reason: Option<String>,
}

/// 3-Stratum `SubordinateEntity` statblock (Companion / Familiar / Eidolon) for Page 4.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubordinateStratumView {
    pub name: String,
    pub kind: String,
    // Stratum 1: Base Chassis
    pub species: String,
    pub base_hd: u32,
    pub scores: BTreeMap<String, i32>,
    pub natural_armor: u32,
    // Stratum 2: Master-Derived Scaling
    pub master_level: u32,
    pub bonus_hd: i32,
    pub ac_bonus: i32,
    pub spell_resistance: Option<i32>,
    // Stratum 3: Independent State & Abilities
    pub hit_points: Option<i64>,
    pub armor_class: Option<i32>,
    pub touch_ac: Option<i32>,
    pub bab: Option<i32>,
    pub saves: Option<(i32, i32, i32)>,
    pub bonus_tricks: u32,
    pub abilities: Vec<String>,
    pub traits_summary: Vec<String>,
}

/// Root 4-page sheet view model consumed by the page generators.
#[derive(Debug, Clone, PartialEq)]
pub struct SheetViewModel {
    pub character_name: String,
    pub subtitle: String,
    pub portrait_monogram: String,
    pub portrait_caption: String,
    pub lens_badge: String,
    pub total_level: u32,
    pub include_chronicle: bool,
    pub suppressed_domains: Vec<SnapshotDomain>,
    pub core_stats: DomainSection<CoreStatsView>,
    pub combat: DomainSection<CombatView>,
    pub skills: DomainSection<SkillsView>,
    pub spellcasting: DomainSection<SpellcastingView>,
    pub psionics: DomainSection<PsionicsView>,
    pub non_vancian: DomainSection<NonVancianView>,
    pub equipment: DomainSection<EquipmentView>,
    pub features: DomainSection<FeaturesTomeView>,
    pub companions: DomainSection<Vec<SubordinateStratumView>>,
    pub chronicle: DomainSection<ChronicleView>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AbilityEntryView {
    pub code: String,
    pub score: i32,
    pub modifier: i32,
    pub is_nonability: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoreStatsView {
    pub abilities: [AbilityEntryView; 6],
    pub size_label: String,
    pub creature_type: String,
    pub subtypes: Vec<String>,
    pub species_branch_label: Option<String>,
    pub progression_badge: Option<String>,
    pub is_advanced_variant: bool,
    pub counts_as: Vec<String>,
    pub active_racial_traits: Vec<String>,
    pub active_archetypes: Vec<String>,
    pub fcb_progress: Vec<FcbProgressView>,
    pub template_badges: Vec<String>,
    pub hp_ability_annotation: Option<String>,
    pub immunities: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveEntryView {
    pub label: String,
    pub total: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttackLineView {
    pub mode_label: String,
    pub attack_bonus: String,
    pub damage: String,
    pub crit: String,
    pub tags: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttackCardView {
    pub weapon_name: String,
    pub lines: Vec<AttackLineView>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CombatView {
    pub hit_points: i32,
    pub temp_hp: Option<i32>,
    pub armor_class: i32,
    pub touch_ac: i32,
    pub flat_footed_ac: i32,
    pub armor_bonus: i32,
    pub shield_bonus: i32,
    pub initiative: i32,
    pub primary_speed: String,
    pub speed_modes: String,
    pub bab: i32,
    pub melee_attack: i32,
    pub ranged_attack: i32,
    pub maneuver_primary_label: String,
    pub maneuver_primary_value: String,
    pub maneuver_secondary_label: Option<String>,
    pub maneuver_secondary_value: Option<String>,
    pub maneuver_slot_note: String,
    pub saves: [SaveEntryView; 3],
    pub dr: Vec<String>,
    pub sr: Option<i32>,
    pub vision: Vec<String>,
    pub reach_feet: Option<i32>,
    pub uncanny_dodge: Option<String>,
    pub turning: Option<String>,
    pub wield_topology_summary: Option<String>,
    pub attack_cards: Vec<AttackCardView>,
    pub mechanism_cards: Vec<MechanismCardView>,
    pub ac_provenance_line: Option<String>,
    pub saves_provenance_line: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillRowView {
    pub name: String,
    pub key_ability: String,
    pub total: i32,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillsView {
    pub cut_name: String,
    pub skill_points: i32,
    pub rows: Vec<SkillRowView>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpellLevelRack {
    pub level: u32,
    pub slots_total: u32,
    pub slots_remaining: u32,
    pub save_dc: Option<i32>,
    pub spells: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpellTrackView {
    pub class_name: String,
    pub caster_level: i32,
    pub concentration: String,
    pub racks: Vec<SpellLevelRack>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpellcastingView {
    pub tracks: Vec<SpellTrackView>,
    pub arcanist_racks: Vec<ArcanistRackView>,
    pub domain_spells: Vec<(String, Vec<String>)>,
    pub prohibited_spells: Vec<String>,
    pub metamagic_notes: Vec<String>,
    pub caster_level_bonus: i32,
    pub has_spellbook: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PsionicsView {
    pub manifester_levels: Vec<(String, i32)>,
    pub power_points: Vec<(String, i32)>,
    pub powers_known: Vec<(String, Vec<String>)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NonVancianView {
    pub pact_binding: Option<PactBindingSnapshot>,
    pub shadow_magic: Option<ShadowMagicSnapshot>,
    pub truenaming: Option<TruenamingSnapshot>,
    pub martial_adept: Option<MartialAdeptSnapshot>,
    pub incarnum: Option<IncarnumSnapshot>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GearItemView {
    pub name: String,
    pub slot_label: String,
    pub location: String,
    pub weight_lb: f64,
    pub cost_gp: f64,
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EquipmentView {
    pub items: Vec<GearItemView>,
    pub total_weight_lb: f64,
    pub total_value_gp: f64,
    pub currency: CurrencyPurse,
    pub charge_slots: Vec<ChargeSlotView>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeatureSeriesGroup {
    pub group_name: String,
    pub entries: Vec<FeatureTreeEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeaturesTomeView {
    pub feat_slots: u32,
    pub series_groups: Vec<FeatureSeriesGroup>,
    pub ability_pools: Vec<(String, i32, i32, i32)>,
    pub languages: Vec<String>,
    pub active_states: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChronicleLevelGroup {
    pub level: u32,
    pub events: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChronicleView {
    pub initial_alignment: Option<String>,
    pub recorded_through: Option<u32>,
    pub initial_stats: Vec<(String, i32)>,
    pub levels: Vec<ChronicleLevelGroup>,
    pub class_summary: Vec<(String, i32)>,
    pub ancestry_summary: Option<String>,
    pub active_racial_traits: Vec<String>,
    pub active_archetypes: Vec<String>,
    pub fcb_progress: Vec<FcbProgressView>,
    pub template_badges: Vec<String>,
    pub provenance_line: String,
    pub rule_gaps: Vec<(String, String)>,
}

const CORE_ABILITIES: [&str; 6] = ["STR", "DEX", "CON", "INT", "WIS", "CHA"];

/// Build a suppression-safe [`SheetViewModel`] from a [`CharacterSnapshot`],
/// [`RuleLens`], and optional [`SheetExtras`].
pub fn build_view_model(
    snapshot: &CharacterSnapshot,
    lens: &RuleLens,
    include_chronicle: bool,
    extras: &SheetExtras,
) -> SheetViewModel {
    let suppressed_domains: Vec<SnapshotDomain> = SnapshotDomain::ALL
        .iter()
        .copied()
        .filter(|&d| !snapshot.is_domain_available(d))
        .collect();

    let class_summary = extract_class_levels(snapshot);
    let race_display = if snapshot.is_domain_available(SnapshotDomain::CoreStats) {
        snapshot
            .creature_body
            .as_ref()
            .and_then(format_species_branch_label)
            .unwrap_or_else(|| {
                if snapshot.race_id.trim().is_empty() {
                    "Adventurer".to_string()
                } else {
                    snapshot.race_id.trim().to_string()
                }
            })
    } else if snapshot.race_id.trim().is_empty() {
        "Adventurer".to_string()
    } else {
        snapshot.race_id.trim().to_string()
    };
    let size_display = if snapshot.is_domain_available(SnapshotDomain::CoreStats) {
        size_rank_label(snapshot.size_rank).to_string()
    } else {
        "Size Suppressed".to_string()
    };

    let class_str = if class_summary.is_empty() {
        format!("Level {}", snapshot.total_level)
    } else {
        class_summary
            .iter()
            .map(|(cls, lvl)| format!("{cls} {lvl}"))
            .collect::<Vec<_>>()
            .join(" / ")
    };

    let subtitle = format!("{race_display} · {class_str} · {size_display}");
    let portrait_monogram = extras
        .portrait_monogram
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| derive_monogram(&snapshot.name));
    let portrait_caption = format!("{race_display} · {size_display}");
    let lens_badge = format!("LENS: {}", lens.id.as_str().to_ascii_uppercase());

    let core_stats = build_core_stats(snapshot, extras);
    let combat = build_combat(snapshot, lens, extras);
    let skills = build_skills(snapshot, lens, extras);
    let spellcasting = build_spellcasting(snapshot, lens, extras);
    let psionics = build_psionics(snapshot);
    let non_vancian = build_non_vancian(snapshot);
    let equipment = build_equipment(snapshot, extras);
    let features = build_features_tome(snapshot, extras);
    let companions = build_companions(snapshot, extras);
    let chronicle = build_chronicle(snapshot, &class_summary, extras);

    SheetViewModel {
        character_name: snapshot.name.trim().to_string(),
        subtitle,
        portrait_monogram,
        portrait_caption,
        lens_badge,
        total_level: snapshot.total_level,
        include_chronicle,
        suppressed_domains,
        core_stats,
        combat,
        skills,
        spellcasting,
        psionics,
        non_vancian,
        equipment,
        features,
        companions,
        chronicle,
    }
}

fn check_domain<T>(
    snapshot: &CharacterSnapshot,
    domain: SnapshotDomain,
    build: impl FnOnce() -> T,
) -> DomainSection<T> {
    match snapshot.domain_validity(domain) {
        DomainValidity::Available => DomainSection::Available(build()),
        DomainValidity::Unavailable { reasons } => DomainSection::Suppressed { domain, reasons },
    }
}

fn ability_mod(score: i32) -> i32 {
    (score - 10).div_euclid(2)
}

fn stat_score(snapshot: &CharacterSnapshot, code: &str) -> i32 {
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

fn size_rank_label(rank: usize) -> &'static str {
    match rank {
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

fn special_size_mod(rank: usize) -> i32 {
    match rank {
        0 => -8,
        1 => -4,
        2 => -2,
        3 => -1,
        4 => 0,
        5 => 1,
        6 => 2,
        7 => 4,
        8 => 8,
        _ => 0,
    }
}

fn derive_monogram(name: &str) -> String {
    let mut chars = Vec::new();
    for word in name.split_whitespace() {
        if let Some(ch) = word.chars().next() {
            if ch.is_alphanumeric() {
                chars.push(ch.to_uppercase().to_string());
                if chars.len() == 2 {
                    break;
                }
            }
        }
    }
    if chars.is_empty() {
        "GL".to_string()
    } else if chars.len() == 1 {
        let mut iter = name.chars().filter(|c| c.is_alphanumeric());
        let first = iter.next().map(|c| c.to_uppercase().to_string());
        let second = iter.next().map(|c| c.to_uppercase().to_string());
        match (first, second) {
            (Some(a), Some(b)) => format!("{a}{b}"),
            (Some(a), None) => a,
            _ => "GL".to_string(),
        }
    } else {
        chars.concat()
    }
}

fn build_core_stats(
    snapshot: &CharacterSnapshot,
    extras: &SheetExtras,
) -> DomainSection<CoreStatsView> {
    check_domain(snapshot, SnapshotDomain::CoreStats, || {
        let body = snapshot.creature_body.as_ref();
        let abilities = std::array::from_fn(|idx| {
            let code = CORE_ABILITIES[idx];
            let is_nonability = body.is_some_and(|b| {
                b.nonabilities
                    .iter()
                    .any(|stat| stat.eq_ignore_ascii_case(code))
            });
            if is_nonability {
                AbilityEntryView {
                    code: code.to_string(),
                    score: 0,
                    modifier: 0,
                    is_nonability: true,
                }
            } else {
                let score = stat_score(snapshot, code);
                AbilityEntryView {
                    code: code.to_string(),
                    score,
                    modifier: ability_mod(score),
                    is_nonability: false,
                }
            }
        });
        let creature_type = body
            .map(|b| b.creature_type.clone())
            .or_else(|| {
                snapshot
                    .creature_type
                    .clone()
                    .filter(|s| !s.trim().is_empty())
            })
            .unwrap_or_else(|| "Humanoid".to_string());
        let subtypes = body.map(|b| b.subtypes.clone()).unwrap_or_default();
        let species_branch_label = body.and_then(format_species_branch_label);
        let progression_badge = body
            .and_then(|b| b.progression_ref.as_ref())
            .map(format_progression_badge);
        let is_advanced_variant =
            body.is_some_and(|b| b.branch_axis == RaceBranchAxis::AdvancedVariant);
        let counts_as = body
            .map(|b| b.counts_as.iter().cloned().collect())
            .unwrap_or_default();
        let active_racial_traits = body.map(extract_body_racial_traits).unwrap_or_default();
        let template_badges = body.map(extract_body_template_badges).unwrap_or_default();
        let hp_ability_annotation = body.and_then(format_hp_ability_annotation);
        let immunities = snapshot
            .body_immunities
            .iter()
            .map(|b| format!("{b:?}"))
            .collect();
        CoreStatsView {
            abilities,
            size_label: size_rank_label(snapshot.size_rank).to_string(),
            creature_type,
            subtypes,
            species_branch_label,
            progression_badge,
            is_advanced_variant,
            counts_as,
            active_racial_traits,
            active_archetypes: extras.active_archetypes.clone(),
            fcb_progress: extras.fcb_progress.clone(),
            template_badges,
            hp_ability_annotation,
            immunities,
        }
    })
}

fn format_branch_axis_short(axis: RaceBranchAxis) -> &'static str {
    match axis {
        RaceBranchAxis::Base => "Base",
        RaceBranchAxis::Subrace => "Subrace",
        RaceBranchAxis::Heritage => "Heritage",
        RaceBranchAxis::Environmental => "Environmental",
        RaceBranchAxis::Elemental => "Elemental",
        RaceBranchAxis::Dragonblood => "Dragonblood",
        RaceBranchAxis::LesserVariant => "Lesser",
        RaceBranchAxis::MonsterAgeTier => "Age Tier",
        RaceBranchAxis::PrebakedTemplate => "Prebaked",
        RaceBranchAxis::AdvancedVariant => "Advanced",
    }
}

fn format_chassis_short(chassis: MonsterChassisKind) -> &'static str {
    match chassis {
        MonsterChassisKind::TrueDragon => "True Dragon",
        MonsterChassisKind::ElementalTier => "Elemental Tier",
        MonsterChassisKind::SizeTier => "Size Tier",
        MonsterChassisKind::SummonTier => "Summon Tier",
        MonsterChassisKind::AgeTier => "Age Tier",
        MonsterChassisKind::HydraHeads => "Hydra Heads",
    }
}

fn format_progression_badge(prog: &MonsterProgressionRef) -> String {
    format!(
        "{} · {}",
        format_chassis_short(prog.chassis),
        prog.tier_label
    )
}

fn format_species_branch_label(body: &pcgen_core::creature_body::CreatureBody) -> Option<String> {
    let name = body.race_name.trim();
    if name.is_empty() {
        return None;
    }
    if let Some(ref prog) = body.progression_ref {
        return Some(format!("{name} ({})", format_progression_badge(prog)));
    }
    match &body.species_family {
        Some(family) if !family.trim().is_empty() && !family.eq_ignore_ascii_case(name) => {
            Some(format!(
                "{name} ({} · {})",
                family.trim(),
                format_branch_axis_short(body.branch_axis)
            ))
        }
        _ if body.branch_axis != RaceBranchAxis::Base => Some(format!(
            "{name} ({})",
            format_branch_axis_short(body.branch_axis)
        )),
        _ => Some(name.to_string()),
    }
}

fn extract_body_racial_traits(body: &pcgen_core::creature_body::CreatureBody) -> Vec<String> {
    body.racial_slot_tree
        .nodes
        .values()
        .filter_map(|node| match &node.payload {
            SlotPayload::FeatureGrant(grant) => Some(grant.display_name.clone()),
            _ => None,
        })
        .collect()
}

fn extract_body_template_badges(body: &pcgen_core::creature_body::CreatureBody) -> Vec<String> {
    body.applied_templates
        .iter()
        .map(|rec| match (rec.kind, rec.acquired_at_level) {
            (TemplateKind::Inherited, _) => format!("Inherited: {}", rec.template_id),
            (TemplateKind::Acquired, Some(lvl)) => {
                format!("Acquired @L{lvl}: {}", rec.template_id)
            }
            (TemplateKind::Acquired, None) => format!("Acquired: {}", rec.template_id),
        })
        .collect()
}

fn format_hp_ability_annotation(body: &pcgen_core::creature_body::CreatureBody) -> Option<String> {
    match (
        body.hp_ability_override.as_deref(),
        body.nonabilities.contains("CON"),
    ) {
        (Some(stat), true) => Some(format!("PF1 Lens: {stat} to HP/Fort (CON —)")),
        (Some(stat), false) => Some(format!("Lens: {stat} to HP")),
        (None, true) => Some("3.5e Lens: 0 CON bonus HP (CON —)".to_string()),
        (None, false) => None,
    }
}

fn build_combat(
    snapshot: &CharacterSnapshot,
    lens: &RuleLens,
    extras: &SheetExtras,
) -> DomainSection<CombatView> {
    check_domain(snapshot, SnapshotDomain::Combat, || {
        let (primary_speed, speed_modes) = format_movement(&snapshot.movement);
        let saves = [
            SaveEntryView {
                label: "Fortitude".to_string(),
                total: find_save(&snapshot.saves, &["Fortitude", "Fort"]).unwrap_or(0),
            },
            SaveEntryView {
                label: "Reflex".to_string(),
                total: find_save(&snapshot.saves, &["Reflex", "Ref"]).unwrap_or(0),
            },
            SaveEntryView {
                label: "Will".to_string(),
                total: find_save(&snapshot.saves, &["Will"]).unwrap_or(0),
            },
        ];

        let str_mod = ability_mod(stat_score(snapshot, "STR"));
        let dex_mod = ability_mod(stat_score(snapshot, "DEX"));
        let sz = special_size_mod(snapshot.size_rank);

        let (
            maneuver_primary_label,
            maneuver_primary_value,
            maneuver_secondary_label,
            maneuver_secondary_value,
            maneuver_slot_note,
        ) = match lens.horizon.contest {
            ContestLens::Pf1CmbCmd => {
                let cmb = snapshot.base_attack_bonus + str_mod + sz;
                let cmd = 10 + snapshot.base_attack_bonus + str_mod + dex_mod + sz;
                (
                    "CMB".to_string(),
                    format!("{cmb:+}"),
                    Some("CMD".to_string()),
                    Some(cmd.to_string()),
                    "Disarm/Sunder/Trip: Replace Melee · Grapple: Std".to_string(),
                )
            }
            ContestLens::Dnd35Opposed => (
                "Grapple".to_string(),
                format!("{:+}", snapshot.grapple_attack),
                None,
                None,
                "Disarm/Trip/Grapple: Replace Melee · Sunder: Std".to_string(),
            ),
        };

        let attack_cards = build_attack_cards(snapshot, lens, extras, str_mod, dex_mod);
        let uncanny_dodge = snapshot.uncanny_dodge.as_ref().map(|ud| {
            if ud.improved {
                format!("Improved Uncanny Dodge (Flank Lvl {})", ud.flanking_level)
            } else {
                "Uncanny Dodge".to_string()
            }
        });
        let turning = snapshot.turning.as_ref().map(|t| {
            format!(
                "{:?} Lvl {} ({}/day, 2d6{:+})",
                t.mode, t.level, t.times_per_day, t.damage_bonus
            )
        });

        let ac_provenance_line = snapshot
            .stat_provenance
            .get("AC")
            .filter(|p| !p.terms.is_empty())
            .map(pcgen_engine_core::StatProvenance::format_compact);
        let save_parts: Vec<String> = [("Fortitude", "F"), ("Reflex", "R"), ("Will", "W")]
            .iter()
            .filter_map(|(key, short)| {
                snapshot
                    .stat_provenance
                    .get(*key)
                    .filter(|p| !p.terms.is_empty())
                    .map(|p| format!("{short}: {}", p.format_compact()))
            })
            .collect();
        let saves_provenance_line = (!save_parts.is_empty()).then(|| save_parts.join(" · "));

        CombatView {
            hit_points: snapshot.hit_points,
            temp_hp: extras.temp_hp,
            armor_class: snapshot.armor_class,
            touch_ac: snapshot.touch_ac,
            flat_footed_ac: snapshot.flat_footed_ac,
            armor_bonus: snapshot.armor_bonus,
            shield_bonus: snapshot.shield_bonus,
            initiative: snapshot.initiative,
            primary_speed,
            speed_modes,
            bab: snapshot.base_attack_bonus,
            melee_attack: snapshot.melee_attack,
            ranged_attack: snapshot.ranged_attack,
            maneuver_primary_label,
            maneuver_primary_value,
            maneuver_secondary_label,
            maneuver_secondary_value,
            maneuver_slot_note,
            saves,
            dr: snapshot.damage_reduction.clone(),
            sr: snapshot.spell_resistance,
            vision: snapshot.vision.clone(),
            reach_feet: snapshot.reach_feet,
            uncanny_dodge,
            turning,
            wield_topology_summary: extras.wield_topology_summary.clone(),
            attack_cards,
            mechanism_cards: extras.mechanism_cards.clone(),
            ac_provenance_line,
            saves_provenance_line,
        }
    })
}

fn format_movement(movement: &BTreeMap<String, u32>) -> (String, String) {
    if movement.is_empty() {
        return ("30 ft".to_string(), "Land".to_string());
    }
    let land = movement
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("walk") || k.eq_ignore_ascii_case("land"))
        .map(|(_, &rate)| rate);
    let (primary_rate, primary_label) = match land {
        Some(rate) => (rate, "Land".to_string()),
        None => match movement.iter().next() {
            Some((mode, &rate)) => (rate, title_case(mode)),
            None => (30, "Land".to_string()),
        },
    };
    let extras: Vec<String> = movement
        .iter()
        .filter(|(k, _)| !k.eq_ignore_ascii_case("walk") && !k.eq_ignore_ascii_case("land"))
        .map(|(k, v)| format!("{} {v}", title_case(k)))
        .collect();
    let sub = if extras.is_empty() {
        primary_label
    } else {
        extras.join(", ")
    };
    (format!("{primary_rate} ft"), sub)
}

fn build_attack_cards(
    snapshot: &CharacterSnapshot,
    lens: &RuleLens,
    extras: &SheetExtras,
    str_mod: i32,
    dex_mod: i32,
) -> Vec<AttackCardView> {
    let mut cards = Vec::new();
    let stack_crits = lens.horizon.crit_stack.allows_stacking();
    for spec in &extras.weapons {
        cards.push(weapon_spec_to_card(
            snapshot,
            spec,
            str_mod,
            dex_mod,
            stack_crits,
        ));
    }

    if cards.is_empty() {
        for item in &snapshot.equipment {
            if item.damage.is_some()
                || item
                    .type_tags
                    .iter()
                    .any(|t| t.eq_ignore_ascii_case("Weapon"))
            {
                cards.push(equipment_weapon_to_card(snapshot, item, str_mod));
            }
        }
    }

    for nat in &snapshot.natural_attacks {
        cards.push(AttackCardView {
            weapon_name: nat.clone(),
            lines: vec![AttackLineView {
                mode_label: "Natural".to_string(),
                attack_bonus: format!("{:+}", snapshot.melee_attack),
                damage: "Per form".to_string(),
                crit: "20/x2".to_string(),
                tags: "Natural".to_string(),
            }],
        });
    }

    if cards.is_empty() {
        let unarmed_die = snapshot
            .unarmed_damage
            .first()
            .cloned()
            .unwrap_or_else(|| "1d3".to_string());
        cards.push(AttackCardView {
            weapon_name: "Unarmed Strike".to_string(),
            lines: vec![AttackLineView {
                mode_label: "Melee".to_string(),
                attack_bonus: format!("{:+}", snapshot.melee_attack),
                damage: format!("{unarmed_die}{str_mod:+}"),
                crit: "20/x2".to_string(),
                tags: "Bludgeoning".to_string(),
            }],
        });
    }
    cards
}

fn weapon_spec_to_card(
    snapshot: &CharacterSnapshot,
    spec: &WeaponSpec,
    str_mod: i32,
    dex_mod: i32,
    stack_crits: bool,
) -> AttackCardView {
    let threat_low = spec.crit_profile.min_threat_roll(stack_crits).unwrap_or(20);
    let crit_mult = spec.crit_multiplier.factor();
    let crit_str = if threat_low >= 20 {
        format!("20/x{crit_mult}")
    } else {
        format!("{threat_low}–20/x{crit_mult}")
    };
    let dtype = if spec.damage_types.is_empty() {
        "—".to_string()
    } else {
        spec.damage_types.join("/")
    };

    let mut lines = Vec::new();
    for mode in &spec.modes {
        match mode {
            WeaponUsageMode::MeleeOneHanded => {
                let atk = if spec.is_finesseable && dex_mod > str_mod {
                    snapshot.base_attack_bonus + dex_mod
                } else {
                    snapshot.melee_attack
                };
                lines.push(AttackLineView {
                    mode_label: "Melee (1H)".to_string(),
                    attack_bonus: format!("{atk:+}"),
                    damage: format_dice_with_mod(spec.base_damage, str_mod),
                    crit: crit_str.clone(),
                    tags: dtype.clone(),
                });
            }
            WeaponUsageMode::MeleeTwoHanded {
                two_hand_power_eligible,
            } => {
                let dmg_mod = if *two_hand_power_eligible && str_mod > 0 {
                    (str_mod * 3) / 2
                } else {
                    str_mod
                };
                let tag = if *two_hand_power_eligible {
                    format!("{dtype}, 1.5x STR")
                } else {
                    format!("{dtype}, 1x STR")
                };
                lines.push(AttackLineView {
                    mode_label: "Melee (2H)".to_string(),
                    attack_bonus: format!("{:+}", snapshot.melee_attack),
                    damage: format_dice_with_mod(spec.base_damage, dmg_mod),
                    crit: crit_str.clone(),
                    tags: tag,
                });
            }
            WeaponUsageMode::MeleeDouble { end_a, end_b } => {
                lines.push(AttackLineView {
                    mode_label: format!("Double ({})", end_a.label),
                    attack_bonus: format!("{:+}", snapshot.melee_attack),
                    damage: format_dice_with_mod(end_a.base_damage, str_mod),
                    crit: crit_str.clone(),
                    tags: end_a.damage_types.join("/"),
                });
                lines.push(AttackLineView {
                    mode_label: format!("Double ({})", end_b.label),
                    attack_bonus: format!("{:+}", snapshot.melee_attack),
                    damage: format_dice_with_mod(end_b.base_damage, str_mod / 2),
                    crit: crit_str.clone(),
                    tags: end_b.damage_types.join("/"),
                });
            }
            WeaponUsageMode::Thrown {
                range_increment,
                post_throw_state,
                ..
            } => {
                let recovery = match post_throw_state {
                    PostThrowState::DroppedAtTarget => "Drop",
                    PostThrowState::ReturnNextTurnStart => "Returning",
                    PostThrowState::ImmediateReturn => "Blinkback",
                };
                lines.push(AttackLineView {
                    mode_label: format!("Thrown ({range_increment} ft)"),
                    attack_bonus: format!("{:+}", snapshot.ranged_attack),
                    damage: format_dice_with_mod(spec.base_damage, str_mod),
                    crit: crit_str.clone(),
                    tags: format!("{dtype}, {recovery}"),
                });
            }
            WeaponUsageMode::Projectile {
                range_increment,
                composite_cap,
            } => {
                let dmg_mod = composite_cap.map_or(0, |cap| str_mod.min(cap));
                lines.push(AttackLineView {
                    mode_label: format!("Ranged ({range_increment} ft)"),
                    attack_bonus: format!("{:+}", snapshot.ranged_attack),
                    damage: format_dice_with_mod(spec.base_damage, dmg_mod),
                    crit: crit_str.clone(),
                    tags: dtype.clone(),
                });
            }
        }
    }
    AttackCardView {
        weapon_name: spec.name.clone(),
        lines,
    }
}

fn format_dice_with_mod(die: pcgen_core::abstract_values::DiceTerm, bonus: i32) -> String {
    let total_flat = die.flat_attached.saturating_add(bonus);
    if total_flat == 0 {
        format!("{}d{}", die.count, die.sides)
    } else {
        format!("{}d{}{:+}", die.count, die.sides, total_flat)
    }
}

fn equipment_weapon_to_card(
    snapshot: &CharacterSnapshot,
    item: &EquipmentDefinition,
    str_mod: i32,
) -> AttackCardView {
    let dmg = item.damage.as_deref().unwrap_or("1d4");
    let crit_low = 21 - item.crit_range.unwrap_or(1).max(1);
    let mult = item.crit_mult.as_deref().unwrap_or("x2");
    let crit = if crit_low >= 20 {
        format!("20/{mult}")
    } else {
        format!("{crit_low}–20/{mult}")
    };
    let lower_tags: Vec<String> = item
        .type_tags
        .iter()
        .map(|t| t.to_ascii_lowercase())
        .collect();
    let is_thrown = lower_tags.iter().any(|t| t.contains("thrown"));
    let is_ranged = lower_tags
        .iter()
        .any(|t| t.contains("ranged") || t.contains("projectile") || t.contains("bow"));
    let is_melee = lower_tags.iter().any(|t| t.contains("melee")) || !is_ranged;

    let mut lines = Vec::new();
    if is_melee {
        lines.push(AttackLineView {
            mode_label: item.wield.clone().unwrap_or_else(|| "Melee".to_string()),
            attack_bonus: format!("{:+}", snapshot.melee_attack),
            damage: format!("{dmg}{str_mod:+}"),
            crit: crit.clone(),
            tags: item.material.clone().unwrap_or_else(|| "Melee".to_string()),
        });
    }
    if is_thrown {
        lines.push(AttackLineView {
            mode_label: "Thrown".to_string(),
            attack_bonus: format!("{:+}", snapshot.ranged_attack),
            damage: format!("{dmg}{str_mod:+}"),
            crit: crit.clone(),
            tags: "Thrown".to_string(),
        });
    } else if is_ranged && !is_melee {
        lines.push(AttackLineView {
            mode_label: "Ranged".to_string(),
            attack_bonus: format!("{:+}", snapshot.ranged_attack),
            damage: dmg.to_string(),
            crit: crit.clone(),
            tags: "Ranged".to_string(),
        });
    }
    if let Some(alt_dmg) = &item.alternate_damage {
        lines.push(AttackLineView {
            mode_label: "Alt Mode".to_string(),
            attack_bonus: format!("{:+}", snapshot.melee_attack),
            damage: format!("{alt_dmg}{str_mod:+}"),
            crit: item
                .alternate_crit_mult
                .clone()
                .unwrap_or_else(|| crit.clone()),
            tags: item.alternate_types.join("/"),
        });
    }
    AttackCardView {
        weapon_name: item.name.clone(),
        lines,
    }
}

fn build_skills(
    snapshot: &CharacterSnapshot,
    lens: &RuleLens,
    extras: &SheetExtras,
) -> DomainSection<SkillsView> {
    check_domain(snapshot, SnapshotDomain::Skills, || {
        if let Some(cut) = &extras.skill_cut {
            let mut rows = Vec::new();
            for entry in &cut.skills {
                let projected = snapshot.projected_skills.as_ref().and_then(|table| {
                    table.skills.iter().find(|s| {
                        s.id.eq_ignore_ascii_case(&entry.id)
                            || s.name.eq_ignore_ascii_case(&entry.name)
                    })
                });
                let mut total = match projected {
                    Some(proj) => proj
                        .total_check_bonus
                        .clamp(i64::from(i32::MIN), i64::from(i32::MAX))
                        as i32,
                    None => lookup_skill_for_cut(&snapshot.skills, entry.name.as_str(), entry.mask),
                };
                let mut notes = Vec::new();
                if let Some(proj) = projected {
                    for sit in &proj.situational_modifiers {
                        let tag = sit.formatted_tag();
                        if !notes.contains(&tag) {
                            notes.push(tag);
                        }
                    }
                }
                for smod in &extras.situational_skill_mods {
                    match FacetMask::classify_modifier(smod.mask, entry.mask) {
                        ModifierClassification::Unconditional => {
                            if projected.is_none() {
                                total += smod.bonus;
                            }
                        }
                        ModifierClassification::Situational(sub) => {
                            let names = sub
                                .canonical_names()
                                .into_iter()
                                .map(title_case)
                                .collect::<Vec<_>>()
                                .join("/");
                            let tag = if names.is_empty() {
                                smod.label.clone()
                            } else {
                                names
                            };
                            let formatted = format!("{tag} {:+}", smod.bonus);
                            if !notes.contains(&formatted) {
                                notes.push(formatted);
                            }
                        }
                        ModifierClassification::Disjoint => {}
                    }
                }
                if entry.trained_only {
                    notes.push("Trained".to_string());
                }
                if entry.armor_check_penalty {
                    notes.push("ACP".to_string());
                }
                rows.push(SkillRowView {
                    name: entry.name.clone(),
                    key_ability: entry.key_ability.clone(),
                    total,
                    notes,
                });
            }
            SkillsView {
                cut_name: cut.name.clone(),
                skill_points: snapshot.skill_points,
                rows,
            }
        } else if let Some(table) = snapshot
            .projected_skills
            .as_ref()
            .filter(|t| !t.skills.is_empty())
        {
            let rows = table
                .skills
                .iter()
                .map(|proj| SkillRowView {
                    name: proj.name.clone(),
                    key_ability: proj.key_ability.clone(),
                    total: proj
                        .total_check_bonus
                        .clamp(i64::from(i32::MIN), i64::from(i32::MAX))
                        as i32,
                    notes: proj
                        .situational_modifiers
                        .iter()
                        .map(|s| s.formatted_tag())
                        .collect(),
                })
                .collect();
            SkillsView {
                cut_name: table.cut_name.clone(),
                skill_points: snapshot.skill_points,
                rows,
            }
        } else {
            let rows = snapshot
                .skills
                .iter()
                .map(|(name, &total)| SkillRowView {
                    name: name.clone(),
                    key_ability: "—".to_string(),
                    total,
                    notes: Vec::new(),
                })
                .collect();
            SkillsView {
                cut_name: lens.horizon.skill_cut.cut_id.as_str().to_string(),
                skill_points: snapshot.skill_points,
                rows,
            }
        }
    })
}

fn lookup_skill_for_cut(skills: &BTreeMap<String, i32>, cut_name: &str, mask: FacetMask) -> i32 {
    if let Some((_, &val)) = skills
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(cut_name))
    {
        return val;
    }
    let mut best: Option<i32> = None;
    for facet in mask.canonical_names() {
        let normalized = facet.replace('_', " ");
        if let Some((_, &val)) = skills
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(facet) || k.eq_ignore_ascii_case(&normalized))
        {
            best = Some(best.map_or(val, |prev| prev.max(val)));
        }
    }
    best.unwrap_or(0)
}

fn build_spellcasting(
    snapshot: &CharacterSnapshot,
    lens: &RuleLens,
    extras: &SheetExtras,
) -> DomainSection<SpellcastingView> {
    check_domain(snapshot, SnapshotDomain::Spellcasting, || {
        let mut tracks = Vec::new();
        let concentration_skill = snapshot
            .available_in(SnapshotDomain::Skills, &snapshot.skills)
            .and_then(|s| {
                s.iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case("Concentration"))
                    .map(|(_, &v)| v)
            });

        for (class_name, &cl) in &snapshot.caster_levels {
            let concentration = match extras.concentration_bonuses.get(class_name) {
                Some(&bonus) => format!("{bonus:+}"),
                None => match lens.horizon.concentration {
                    ConcentrationLens::CasterCheck => format!("CL {cl} + Mod"),
                    ConcentrationLens::SkillOnDemand => concentration_skill
                        .map(|v| format!("{v:+} (Skill)"))
                        .unwrap_or_else(|| "Skill".to_string()),
                },
            };

            let mut level_map: BTreeMap<u32, SpellLevelRack> = BTreeMap::new();
            for (slot_key, &count) in &snapshot.spell_slots {
                if let Some((cls, lvl)) = parse_slot_key(slot_key) {
                    if cls.eq_ignore_ascii_case(class_name) && lvl <= 9 {
                        let rack = level_map.entry(lvl).or_insert_with(|| SpellLevelRack {
                            level: lvl,
                            slots_total: 0,
                            slots_remaining: 0,
                            save_dc: find_dc_for_level(&snapshot.spell_dcs, class_name, lvl),
                            spells: Vec::new(),
                        });
                        rack.slots_total = rack.slots_total.saturating_add(count);
                        rack.slots_remaining = rack.slots_total;
                    }
                }
            }
            if let Some(accessible) = snapshot.spell_access.get(class_name) {
                for sp in accessible.iter().filter(|s| s.known && !s.prohibited) {
                    let rack = level_map.entry(sp.level).or_insert_with(|| SpellLevelRack {
                        level: sp.level,
                        slots_total: 0,
                        slots_remaining: 0,
                        save_dc: find_dc_for_level(&snapshot.spell_dcs, class_name, sp.level),
                        spells: Vec::new(),
                    });
                    if !rack.spells.contains(&sp.spell) {
                        rack.spells.push(sp.spell.clone());
                    }
                }
            }
            for (prep_name, &qty) in &snapshot.prepared_spells {
                let entry = if qty > 1 {
                    format!("{prep_name} (x{qty})")
                } else {
                    prep_name.clone()
                };
                if let Some(rack) = level_map.values_mut().next() {
                    if !rack.spells.iter().any(|s| s.starts_with(prep_name)) {
                        rack.spells.push(entry);
                    }
                }
            }

            tracks.push(SpellTrackView {
                class_name: class_name.clone(),
                caster_level: cl,
                concentration,
                racks: level_map.into_values().collect(),
            });
        }

        let domain_spells = snapshot
            .domain_spells
            .iter()
            .map(|(dom, list)| {
                let items = list
                    .iter()
                    .map(|sp| format!("L{}: {}", sp.level, sp.name))
                    .collect();
                (dom.clone(), items)
            })
            .collect();

        let prohibited_spells = snapshot
            .prohibited_spells
            .iter()
            .map(|p| format!("{p:?}"))
            .collect();

        SpellcastingView {
            tracks,
            arcanist_racks: extras.arcanist_racks.clone(),
            domain_spells,
            prohibited_spells,
            metamagic_notes: extras.metamagic_notes.clone(),
            caster_level_bonus: snapshot.caster_level_bonus,
            has_spellbook: snapshot.has_spellbook,
        }
    })
}

fn parse_slot_key(key: &str) -> Option<(&str, u32)> {
    for sep in ['|', ':'] {
        if let Some((cls, lvl_str)) = key.rsplit_once(sep) {
            if let Ok(lvl) = lvl_str.trim().parse::<u32>() {
                return Some((cls.trim(), lvl));
            }
        }
    }
    if let Some((cls, lvl_str)) = key.rsplit_once(' ') {
        if let Ok(lvl) = lvl_str.trim().parse::<u32>() {
            return Some((cls.trim(), lvl));
        }
    }
    None
}

fn find_dc_for_level(dcs: &BTreeMap<String, i32>, class_name: &str, level: u32) -> Option<i32> {
    let candidates = [
        format!("{class_name}|{level}"),
        format!("{class_name}:{level}"),
        format!("{class_name} {level}"),
        format!("L{level}"),
        level.to_string(),
    ];
    for key in &candidates {
        if let Some(&dc) = dcs.get(key) {
            return Some(dc);
        }
    }
    None
}

fn build_psionics(snapshot: &CharacterSnapshot) -> DomainSection<PsionicsView> {
    check_domain(snapshot, SnapshotDomain::Psionics, || PsionicsView {
        manifester_levels: snapshot
            .manifester_levels
            .iter()
            .map(|(k, &v)| (k.clone(), v))
            .collect(),
        power_points: snapshot
            .power_points
            .iter()
            .map(|(k, &v)| (k.clone(), v))
            .collect(),
        powers_known: snapshot
            .powers_known
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
    })
}

fn build_non_vancian(snapshot: &CharacterSnapshot) -> DomainSection<NonVancianView> {
    check_domain(snapshot, SnapshotDomain::NonVancian, || NonVancianView {
        pact_binding: snapshot.pact_binding.clone(),
        shadow_magic: snapshot.shadow_magic.clone(),
        truenaming: snapshot.truenaming.clone(),
        martial_adept: snapshot.martial_adept.clone(),
        incarnum: snapshot.incarnum.clone(),
    })
}

fn build_equipment(
    snapshot: &CharacterSnapshot,
    extras: &SheetExtras,
) -> DomainSection<EquipmentView> {
    check_domain(snapshot, SnapshotDomain::Combat, || {
        let mut sorted = snapshot.equipment.clone();
        pcgen_core::equipment::sort_equipment_by_slot(&mut sorted, |item| item.slot);

        let mut total_weight_lb = 0.0f64;
        let mut total_value_gp = 0.0f64;
        let mut items = Vec::with_capacity(sorted.len());
        let mut charge_slots = extras.charge_slots.clone();

        for item in &sorted {
            total_weight_lb += item.weight_lb;
            total_value_gp += item.cost_gp;
            let mut note_parts = Vec::new();
            if item.armor_bonus != 0 {
                note_parts.push(format!("AC {:+}", item.armor_bonus));
            }
            if let Some(max_dex) = item.max_dex_bonus {
                note_parts.push(format!("MaxDex {max_dex}"));
            }
            if item.armor_check_penalty != 0 {
                note_parts.push(format!("ACP {}", item.armor_check_penalty));
            }
            if let Some(asf) = item.arcane_failure_percent {
                note_parts.push(format!("ASF {asf}%"));
            }
            if let Some(mat) = &item.material {
                note_parts.push(mat.clone());
            }
            items.push(GearItemView {
                name: item.name.clone(),
                slot_label: equip_slot_label(item.slot).to_string(),
                location: item
                    .location
                    .clone()
                    .unwrap_or_else(|| "Carried".to_string()),
                weight_lb: item.weight_lb,
                cost_gp: item.cost_gp,
                notes: note_parts.join(" · "),
            });

            let is_charged = item.type_tags.iter().any(|t| {
                let l = t.to_ascii_lowercase();
                l.contains("staff") || l.contains("wand") || l.contains("rod")
            });
            if is_charged
                && !charge_slots
                    .iter()
                    .any(|c| c.name.eq_ignore_ascii_case(&item.name))
            {
                let cap = if item
                    .type_tags
                    .iter()
                    .any(|t| t.eq_ignore_ascii_case("Staff"))
                {
                    10
                } else {
                    50
                };
                charge_slots.push(ChargeSlotView {
                    name: item.name.clone(),
                    category: item
                        .base_item
                        .clone()
                        .unwrap_or_else(|| "Charged".to_string()),
                    max_charges: cap,
                    remaining_charges: cap,
                    note: item.equipment_mods.join(", "),
                });
            }
        }

        EquipmentView {
            items,
            total_weight_lb,
            total_value_gp,
            currency: extras.currency.unwrap_or_default(),
            charge_slots,
        }
    })
}

fn equip_slot_label(slot: EquipSlot) -> &'static str {
    match slot {
        EquipSlot::Head => "Head",
        EquipSlot::Neck => "Neck",
        EquipSlot::Body => "Body",
        EquipSlot::Arms => "Arms",
        EquipSlot::Wrist => "Wrist",
        EquipSlot::Hands => "Hands",
        EquipSlot::Waist => "Waist",
        EquipSlot::Feet => "Feet",
        EquipSlot::Weapon => "Weapon",
        EquipSlot::OffHand => "Off-Hand",
        EquipSlot::Shield => "Shield",
        EquipSlot::Special => "Special",
        EquipSlot::None => "Pack",
    }
}

fn build_features_tome(
    snapshot: &CharacterSnapshot,
    extras: &SheetExtras,
) -> DomainSection<FeaturesTomeView> {
    check_domain(snapshot, SnapshotDomain::General, || {
        let mut grouped: BTreeMap<String, Vec<FeatureTreeEntry>> = BTreeMap::new();
        for node in &extras.feature_nodes {
            let group = if node.ui_series_group.trim().is_empty() {
                "General Features".to_string()
            } else {
                node.ui_series_group.clone()
            };
            grouped.entry(group).or_default().push(node.clone());
        }

        for (cat, list) in &snapshot.ability_lists {
            for ability in list {
                let entry = FeatureTreeEntry {
                    slot_path: format!("features.{cat}.{ability}"),
                    name: ability.clone(),
                    ui_series_group: title_case(cat),
                    detail: String::new(),
                    active: true,
                    suppressed_reason: None,
                };
                let bucket = grouped.entry(title_case(cat)).or_default();
                if !bucket.iter().any(|e| e.name == entry.name) {
                    bucket.push(entry);
                }
            }
        }

        for ability in &snapshot.active_abilities {
            let (group_name, display_name) = match ability.split_once("_~_") {
                Some((cls, feat)) => (
                    title_case(&cls.replace('_', " ")),
                    title_case(&feat.replace('_', " ")),
                ),
                None => ("Class & General Features".to_string(), ability.clone()),
            };
            let bucket = grouped.entry(group_name.clone()).or_default();
            if !bucket
                .iter()
                .any(|e| e.name.eq_ignore_ascii_case(&display_name))
            {
                bucket.push(FeatureTreeEntry {
                    slot_path: format!("features.{ability}"),
                    name: display_name,
                    ui_series_group: group_name,
                    detail: String::new(),
                    active: true,
                    suppressed_reason: None,
                });
            }
        }

        let series_groups = grouped
            .into_iter()
            .map(|(group_name, entries)| FeatureSeriesGroup {
                group_name,
                entries,
            })
            .collect();

        let mut ability_pools = Vec::new();
        for (cat, usage) in &snapshot.ability_pool_usage {
            ability_pools.push((cat.clone(), usage.pool, usage.spent, usage.remaining));
        }
        for (cat, &pool) in &snapshot.ability_pools {
            if !ability_pools.iter().any(|(c, _, _, _)| c == cat) {
                ability_pools.push((cat.clone(), pool, 0, pool));
            }
        }

        FeaturesTomeView {
            feat_slots: snapshot.feat_slots,
            series_groups,
            ability_pools,
            languages: snapshot.languages.clone(),
            active_states: snapshot.active_states.clone(),
        }
    })
}

fn build_companions(
    snapshot: &CharacterSnapshot,
    extras: &SheetExtras,
) -> DomainSection<Vec<SubordinateStratumView>> {
    check_domain(snapshot, SnapshotDomain::Companions, || {
        let mut list = extras.subordinates.clone();
        for comp in &snapshot.companions {
            let view = companion_snapshot_to_stratum(comp);
            if !list
                .iter()
                .any(|s| s.name == view.name && s.kind == view.kind)
            {
                list.push(view);
            }
        }
        list
    })
}

pub(crate) fn companion_snapshot_to_stratum(comp: &CompanionSnapshot) -> SubordinateStratumView {
    let species = comp
        .race_id
        .clone()
        .unwrap_or_else(|| comp.companion_type.clone());
    let (base_hd, scores, natural_armor, hit_points, armor_class, touch_ac, bab, saves) =
        match &comp.animal_statistics {
            Some(stats) => (
                stats.total_hit_dice,
                stats.scores.clone(),
                stats.natural_armor,
                Some(stats.hit_points),
                stats.armor_class,
                stats.touch_armor_class,
                Some(stats.base_attack_bonus),
                Some((stats.fortitude, stats.reflex, stats.will)),
            ),
            None => (
                comp.master_level,
                comp.stat_adjustments.clone(),
                0,
                None,
                None,
                None,
                None,
                None,
            ),
        };

    let mut traits_summary = Vec::new();
    if !comp.traits.vision.is_empty() {
        traits_summary.push(format!("Vision: {}", comp.traits.vision.join(", ")));
    }
    if !comp.traits.damage_reduction.is_empty() {
        let drs = comp
            .traits
            .damage_reduction
            .iter()
            .map(|d| d.value.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        traits_summary.push(format!("DR: {drs}"));
    }

    SubordinateStratumView {
        name: species.clone(),
        kind: comp.companion_type.clone(),
        species,
        base_hd,
        scores,
        natural_armor,
        master_level: comp.master_level,
        bonus_hd: comp.hit_dice_bonus,
        ac_bonus: comp.armor_class_bonus,
        spell_resistance: comp.spell_resistance,
        hit_points,
        armor_class,
        touch_ac,
        bab,
        saves,
        bonus_tricks: comp.bonus_tricks,
        abilities: comp.abilities.clone(),
        traits_summary,
    }
}

fn build_chronicle(
    snapshot: &CharacterSnapshot,
    class_summary: &[(String, i32)],
    extras: &SheetExtras,
) -> DomainSection<ChronicleView> {
    check_domain(snapshot, SnapshotDomain::General, || {
        let (initial_alignment, recorded_through, initial_stats, levels) =
            match &extras.build_history {
                Some(history) => {
                    let mut by_level: BTreeMap<u32, Vec<String>> = BTreeMap::new();
                    for ev in &history.events {
                        by_level
                            .entry(ev.level)
                            .or_default()
                            .push(ev.action.label());
                    }
                    let groups = by_level
                        .into_iter()
                        .map(|(level, events)| ChronicleLevelGroup { level, events })
                        .collect();
                    let stats = history
                        .initial_stats
                        .iter()
                        .map(|(k, &v)| (k.clone(), v))
                        .collect();
                    (
                        Some(history.initial_alignment.clone()),
                        Some(history.recorded_through),
                        stats,
                        groups,
                    )
                }
                None => {
                    let mut fallback = Vec::new();
                    for (k, v) in &snapshot.choices {
                        fallback.push(format!("Choice {k}: {v}"));
                    }
                    for inter in &snapshot.class_interactions {
                        if let Some(ex) = &inter.excluded_class {
                            fallback.push(format!("{} excludes {}", inter.class_id, ex));
                        }
                    }
                    let levels = if fallback.is_empty() {
                        Vec::new()
                    } else {
                        vec![ChronicleLevelGroup {
                            level: snapshot.total_level.max(1),
                            events: fallback,
                        }]
                    };
                    (None, None, Vec::new(), levels)
                }
            };

        let provenance_line = snapshot.provenance.render();
        let rule_gaps = snapshot
            .rule_gaps
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let (ancestry_summary, active_racial_traits, template_badges) =
            if snapshot.is_domain_available(SnapshotDomain::CoreStats) {
                if let Some(body) = snapshot.creature_body.as_ref() {
                    let type_str = if body.subtypes.is_empty() {
                        body.creature_type.clone()
                    } else {
                        format!("{} ({})", body.creature_type, body.subtypes.join(", "))
                    };
                    let species =
                        format_species_branch_label(body).unwrap_or_else(|| body.race_name.clone());
                    let summary = format!("{species} · {type_str}");
                    (
                        Some(summary),
                        extract_body_racial_traits(body),
                        extract_body_template_badges(body),
                    )
                } else {
                    (None, Vec::new(), Vec::new())
                }
            } else {
                (None, Vec::new(), Vec::new())
            };

        ChronicleView {
            initial_alignment,
            recorded_through,
            initial_stats,
            levels,
            class_summary: class_summary.to_vec(),
            ancestry_summary,
            active_racial_traits,
            active_archetypes: extras.active_archetypes.clone(),
            fcb_progress: extras.fcb_progress.clone(),
            template_badges,
            provenance_line,
            rule_gaps,
        }
    })
}

fn find_save(saves: &BTreeMap<String, i32>, candidates: &[&str]) -> Option<i32> {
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

fn extract_class_levels(snapshot: &CharacterSnapshot) -> Vec<(String, i32)> {
    let mut by_name: BTreeMap<String, i32> = BTreeMap::new();
    if snapshot.is_domain_available(SnapshotDomain::General) {
        for (var_name, &level) in &snapshot.variables {
            if level <= 0 {
                continue;
            }
            if let Some(raw) = var_name.strip_prefix("ClassLevel_") {
                let display = title_case(&raw.replace('_', " "));
                by_name
                    .entry(display)
                    .and_modify(|e| {
                        if level > *e {
                            *e = level;
                        }
                    })
                    .or_insert(level);
            }
        }
    }
    if by_name.is_empty() && snapshot.is_domain_available(SnapshotDomain::Spellcasting) {
        for (cls, &lvl) in &snapshot.caster_levels {
            if lvl > 0 {
                by_name.entry(cls.clone()).or_insert(lvl);
            }
        }
    }
    by_name.into_iter().collect()
}

pub(crate) fn title_case(input: &str) -> String {
    input
        .split_whitespace()
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => {
                    let mut s = first.to_uppercase().to_string();
                    s.push_str(chars.as_str());
                    s
                }
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Human-readable label for a [`SnapshotDomain`].
pub const fn domain_display_name(domain: SnapshotDomain) -> &'static str {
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
