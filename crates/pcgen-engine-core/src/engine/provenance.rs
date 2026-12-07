//! Deterministic `StatDAG`-backed provenance breakdown for derived character statistics.
//!
//! Evaluates typed modifiers through [`pcgen_core::stat_dag::ChannelSnapshot`] so every
//! derived metric (`AC`, `Touch AC`, `Flat-Footed AC`, `Fortitude`, `Reflex`, `Will`,
//! `BAB`, `Initiative`, `CMB`, `Grapple`, `CMD`, key skills, and spell save DCs) records
//! exact typed components and marks overridden same-type bonuses as `suppressed = true`
//! per D&D 3.5e / Pathfinder 1e stacking rules.

use super::evaluate::core_stats::{CoreStatsContext, EquipmentDefenseContext};
use super::evaluate::typed_bonuses::{
    save_bonus_components, skill_bonus_components, ArmorClassSummary, EvaluatedBonuses,
};
use super::stats::{grapple_size_modifier_from_rank, save_ability_modifier};
use super::Engine;
use crate::bonuses::BonusPolicy;
use crate::draft::{CharacterDraft, ClassLevelSummary};
use crate::effects::{EffectState, TypedBonus};
use crate::lens_eval::combat::special_size_modifier;
use crate::snapshot::SnapshotDomain;
use pcgen_core::coords::ChannelId;
use pcgen_core::domain::EquipmentDefinition;
use pcgen_core::rule_lens::{ContestLens, RuleLens};
use pcgen_core::stat_dag::{
    AmplifyBonusType, BonusType, ChannelModifier, ChannelSnapshot, CHANNEL_AC, CHANNEL_FORT,
    CHANNEL_REFLEX, CHANNEL_WILL,
};
use pcgen_core::weapon_modes::CreatureSize;
use pcgen_core::{GestaltPlan, SaveKind};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// One typed term contributing to a derived statistic's provenance breakdown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProvenanceTerm {
    pub label: String,
    pub bonus_type: String,
    pub value: i32,
    pub source: String,
    /// True when this modifier was overridden by a higher/winning non-stacking bonus
    /// of the same [`BonusType`] (or deduplication key) under D&D 3.5e / PF1e stacking rules.
    #[serde(default)]
    pub suppressed: bool,
}

impl ProvenanceTerm {
    pub fn active(
        label: impl Into<String>,
        bonus_type: impl Into<String>,
        value: i32,
        source: impl Into<String>,
    ) -> Self {
        Self {
            label: label.into(),
            bonus_type: bonus_type.into(),
            value,
            source: source.into(),
            suppressed: false,
        }
    }

    pub fn suppressed(
        label: impl Into<String>,
        bonus_type: impl Into<String>,
        value: i32,
        source: impl Into<String>,
    ) -> Self {
        Self {
            label: label.into(),
            bonus_type: bonus_type.into(),
            value,
            source: source.into(),
            suppressed: true,
        }
    }
}

/// Complete deterministic `StatDAG` provenance breakdown for one derived statistic.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct StatProvenance {
    pub metric: String,
    pub total: i32,
    pub terms: Vec<ProvenanceTerm>,
}

impl StatProvenance {
    pub fn active_terms(&self) -> impl Iterator<Item = &ProvenanceTerm> {
        self.terms.iter().filter(|t| !t.suppressed)
    }

    pub fn suppressed_terms(&self) -> impl Iterator<Item = &ProvenanceTerm> {
        self.terms.iter().filter(|t| t.suppressed)
    }

    pub fn active_sum(&self) -> i32 {
        self.active_terms()
            .fold(0i32, |acc, t| acc.saturating_add(t.value))
    }

    /// Render a human-readable formula string, e.g.
    /// `AC 22 = 10 Base + 6 Armor + 3 Dex + 2 Deflection + 1 NaturalArmor`.
    pub fn format_formula(&self) -> String {
        let is_signed_metric = !is_unsigned_metric(&self.metric);
        let total_str = if is_signed_metric {
            format!("{:+}", self.total)
        } else {
            self.total.to_string()
        };
        let rhs = format_term_expression(&self.terms, false, is_signed_metric);
        format!("{} {} = {}", self.metric, total_str, rhs)
    }

    /// Render a compact formula expression without the metric prefix, suitable for
    /// narrow UI badges and Page 1 TeX cards (e.g. `10 Base + 6 Arm + 3 Dex + 2 Defl`).
    pub fn format_compact(&self) -> String {
        let is_signed_metric = !is_unsigned_metric(&self.metric);
        format_term_expression(&self.terms, true, is_signed_metric)
    }
}

/// Map a provenance metric key to the [`SnapshotDomain`] governing its visibility.
pub fn provenance_domain(metric: &str) -> SnapshotDomain {
    if metric.starts_with("Skill:") {
        SnapshotDomain::Skills
    } else if metric.starts_with("Spell DC:") {
        SnapshotDomain::Spellcasting
    } else {
        SnapshotDomain::Combat
    }
}

/// Record an additional post-finalization external modifier term into `stat_provenance`.
pub(crate) fn record_external_term(
    provenance: &mut BTreeMap<String, StatProvenance>,
    metric: &str,
    label: &str,
    value: i32,
    source: &str,
) {
    if value == 0 {
        return;
    }
    if let Some(entry) = provenance.get_mut(metric) {
        entry
            .terms
            .push(ProvenanceTerm::active(label, "Untyped", value, source));
        entry.total = entry.total.saturating_add(value);
    }
}

/// Input bundle passed from snapshot finalization to build deterministic `StatDAG` provenance.
pub(in crate::engine) struct ProvenanceBuildContext<'a> {
    pub(in crate::engine) draft: &'a CharacterDraft,
    pub(in crate::engine) effect_state: &'a EffectState,
    pub(in crate::engine) class_levels: &'a [ClassLevelSummary],
    pub(in crate::engine) core: &'a CoreStatsContext,
    pub(in crate::engine) defense: &'a EquipmentDefenseContext,
    pub(in crate::engine) gestalt: Option<&'a GestaltPlan>,
    pub(in crate::engine) bonuses: EvaluatedBonuses<'a>,
    pub(in crate::engine) ac: &'a ArmorClassSummary,
    pub(in crate::engine) retain_dex_flat_footed: bool,
    pub(in crate::engine) base_attack_bonus: i32,
    pub(in crate::engine) grapple_attack: i32,
    pub(in crate::engine) initiative: i32,
    pub(in crate::engine) saves: &'a BTreeMap<String, i32>,
    pub(in crate::engine) skills: &'a BTreeMap<String, i32>,
    pub(in crate::engine) spell_dcs: &'a BTreeMap<String, i32>,
    pub(in crate::engine) negative_levels: i32,
    pub(in crate::engine) condition_penalty: i32,
    pub(in crate::engine) active_rule_lens: &'a RuleLens,
}

/// Internal normalized candidate modifier fed into the `StatDAG` channel resolver.
#[derive(Debug, Clone)]
pub struct CandidateModifier {
    pub label: String,
    pub source: String,
    pub bonus_type: BonusType,
    pub display_type: String,
    pub value: i32,
    pub stack_key: Option<String>,
    pub is_replace: bool,
}

/// Resolve a channel's base terms and candidate typed modifiers through [`ChannelSnapshot`],
/// returning active terms, amplifier terms, and suppressed non-stacking terms.
pub fn resolve_channel_provenance(
    metric: impl Into<String>,
    channel: ChannelId,
    base_terms: Vec<ProvenanceTerm>,
    candidates: &[CandidateModifier],
    amplifiers: &[AmplifyBonusType],
) -> StatProvenance {
    let base_sum = base_terms
        .iter()
        .filter(|t| !t.suppressed)
        .fold(0i32, |acc, t| acc.saturating_add(t.value));

    let (channel_mods, replace_groups) = build_channel_modifiers(candidates);
    let snap = ChannelSnapshot::evaluate(channel.clone(), base_sum, &channel_mods, amplifiers);

    let mut terms = base_terms;
    let mut by_type: BTreeMap<BonusType, Vec<&CandidateModifier>> = BTreeMap::new();
    for cand in candidates {
        by_type.entry(cand.bonus_type).or_default().push(cand);
    }

    for (bonus_type, items) in by_type {
        let bucket = snap.buckets.get(&bonus_type);
        let replace_sum = replace_groups.get(&bonus_type).copied();
        append_resolved_bucket_terms(&mut terms, bonus_type, &items, replace_sum, bucket);

        if let Some(bucket) = bucket {
            if bucket.amplification_applied != 0 {
                let amp_label = active_amplifier_label(&channel, bonus_type, amplifiers);
                terms.push(ProvenanceTerm::active(
                    amp_label.0,
                    format!("{} (Amplify)", bonus_type_display_name(bonus_type)),
                    bucket.amplification_applied,
                    amp_label.1,
                ));
            }
        }
    }

    StatProvenance {
        metric: metric.into(),
        total: snap.total,
        terms,
    }
}

fn build_channel_modifiers(
    candidates: &[CandidateModifier],
) -> (Vec<ChannelModifier>, BTreeMap<BonusType, i32>) {
    let mut mods = Vec::new();
    let mut replace_sums: BTreeMap<BonusType, i32> = BTreeMap::new();
    for (idx, cand) in candidates.iter().enumerate() {
        if cand.is_replace {
            let entry = replace_sums.entry(cand.bonus_type).or_insert(0);
            *entry = entry.saturating_add(cand.value);
        } else {
            let mut m = ChannelModifier::new(
                format!("prov:{idx}:{}", cand.source),
                cand.label.clone(),
                cand.bonus_type,
                cand.value,
            );
            if let Some(key) = &cand.stack_key {
                m = m.with_stack_key(key.clone());
            }
            mods.push(m);
        }
    }
    for (&bonus_type, &sum) in &replace_sums {
        let name = bonus_type_display_name(bonus_type);
        mods.push(ChannelModifier::new(
            format!("replace:{name}"),
            format!("{name}.REPLACE"),
            bonus_type,
            sum,
        ));
    }
    (mods, replace_sums)
}

fn append_resolved_bucket_terms(
    out: &mut Vec<ProvenanceTerm>,
    bonus_type: BonusType,
    items: &[&CandidateModifier],
    replace_sum: Option<i32>,
    bucket: Option<&pcgen_core::stat_dag::ChannelBucket>,
) {
    if bonus_type == BonusType::Penalty {
        append_keyed_penalty_terms(out, items);
        return;
    }
    if bonus_type.always_stacks() {
        for cand in items {
            if cand.value != 0 {
                out.push(ProvenanceTerm::active(
                    cand.label.clone(),
                    cand.display_type.clone(),
                    cand.value,
                    cand.source.clone(),
                ));
            }
        }
        return;
    }
    if bonus_type.stacks_positives() {
        append_stacking_keyed_terms(out, items);
        return;
    }

    // Non-stacking typed bonus: highest positive wins; negatives stack (deduped by key).
    let winner_val = bucket.map(|b| b.positive_winner).unwrap_or(0);
    let max_standard_pos = items
        .iter()
        .filter(|c| !c.is_replace && c.value > 0)
        .map(|c| c.value)
        .max()
        .unwrap_or(0);
    let replace_wins = replace_sum.is_some_and(|sum| sum > 0 && sum > max_standard_pos);
    let mut standard_winner_claimed = false;

    for cand in items {
        if cand.value == 0 {
            continue;
        }
        if cand.value < 0 {
            continue;
        }
        let is_active = if cand.is_replace {
            replace_wins
        } else if !replace_wins && !standard_winner_claimed && cand.value == winner_val {
            standard_winner_claimed = true;
            true
        } else {
            false
        };
        if is_active {
            out.push(ProvenanceTerm::active(
                cand.label.clone(),
                cand.display_type.clone(),
                cand.value,
                cand.source.clone(),
            ));
        } else {
            out.push(ProvenanceTerm::suppressed(
                cand.label.clone(),
                cand.display_type.clone(),
                cand.value,
                cand.source.clone(),
            ));
        }
    }
    append_keyed_penalty_terms(out, items);
}

fn append_stacking_keyed_terms(out: &mut Vec<ProvenanceTerm>, items: &[&CandidateModifier]) {
    let mut pos_key_max: BTreeMap<&str, i32> = BTreeMap::new();
    for cand in items {
        if cand.value > 0 {
            if let Some(key) = cand.stack_key.as_deref() {
                let entry = pos_key_max.entry(key).or_insert(0);
                if cand.value > *entry {
                    *entry = cand.value;
                }
            }
        }
    }
    let mut claimed_pos_keys: BTreeMap<&str, bool> = BTreeMap::new();
    for cand in items {
        if cand.value <= 0 {
            continue;
        }
        let is_active = match cand.stack_key.as_deref() {
            None => true,
            Some(key) => {
                let max_val = pos_key_max.get(key).copied().unwrap_or(0);
                let claimed = claimed_pos_keys.entry(key).or_insert(false);
                if !*claimed && cand.value == max_val {
                    *claimed = true;
                    true
                } else {
                    false
                }
            }
        };
        if is_active {
            out.push(ProvenanceTerm::active(
                cand.label.clone(),
                cand.display_type.clone(),
                cand.value,
                cand.source.clone(),
            ));
        } else {
            out.push(ProvenanceTerm::suppressed(
                cand.label.clone(),
                cand.display_type.clone(),
                cand.value,
                cand.source.clone(),
            ));
        }
    }
    append_keyed_penalty_terms(out, items);
}

fn append_keyed_penalty_terms(out: &mut Vec<ProvenanceTerm>, items: &[&CandidateModifier]) {
    let mut neg_key_min: BTreeMap<&str, i32> = BTreeMap::new();
    for cand in items {
        if cand.value < 0 {
            if let Some(key) = cand.stack_key.as_deref() {
                let entry = neg_key_min.entry(key).or_insert(0);
                if cand.value < *entry {
                    *entry = cand.value;
                }
            }
        }
    }
    let mut claimed_neg_keys: BTreeMap<&str, bool> = BTreeMap::new();
    for cand in items {
        if cand.value >= 0 {
            continue;
        }
        let is_active = match cand.stack_key.as_deref() {
            None => true,
            Some(key) => {
                let min_val = neg_key_min.get(key).copied().unwrap_or(0);
                let claimed = claimed_neg_keys.entry(key).or_insert(false);
                if !*claimed && cand.value == min_val {
                    *claimed = true;
                    true
                } else {
                    false
                }
            }
        };
        if is_active {
            out.push(ProvenanceTerm::active(
                cand.label.clone(),
                cand.display_type.clone(),
                cand.value,
                cand.source.clone(),
            ));
        } else {
            out.push(ProvenanceTerm::suppressed(
                cand.label.clone(),
                cand.display_type.clone(),
                cand.value,
                cand.source.clone(),
            ));
        }
    }
}

fn active_amplifier_label(
    channel: &ChannelId,
    bonus_type: BonusType,
    amplifiers: &[AmplifyBonusType],
) -> (String, String) {
    for amp in amplifiers {
        if amp.bonus_type == bonus_type && amp.applies_to_channel(channel) {
            return (amp.label.clone(), amp.source_id.clone());
        }
    }
    ("Amplifier".to_string(), "stat_dag:amplifier".to_string())
}

fn typed_bonus_to_candidate(bonus: &TypedBonus, fallback_source: &str) -> CandidateModifier {
    let raw_lower = bonus
        .bonus_type
        .as_deref()
        .unwrap_or("")
        .to_ascii_lowercase();
    let bonus_type = pcgen_core::parse_stat_dag_bonus_type(
        bonus.bonus_type.as_deref(),
        bonus.stack_key.as_deref(),
    );
    let policy = BonusPolicy::of(bonus.stack_key.as_deref(), &raw_lower);
    let is_replace = raw_lower.contains("replace");
    let display_type = if bonus_type == BonusType::Untyped
        && !raw_lower.is_empty()
        && !matches!(raw_lower.as_str(), "untyped" | "type")
    {
        title_case_word(
            raw_lower
                .trim_end_matches(".replace")
                .trim_end_matches(".stack")
                .trim(),
        )
    } else {
        bonus_type_display_name(bonus_type).to_string()
    };

    // Custom non-standard bonus type strings (e.g. `"spell"`) compete non-stacking by type name.
    let stack_key = if bonus_type == BonusType::Untyped
        && matches!(policy, BonusPolicy::Standard | BonusPolicy::Replace)
    {
        let base_raw = raw_lower
            .trim_end_matches(".replace")
            .trim_end_matches(".stack")
            .trim();
        Some(format!("custom_type:{base_raw}"))
    } else if let Some(key) = &bonus.stack_key {
        if key.eq_ignore_ascii_case("stack") || key.eq_ignore_ascii_case("nonstack") {
            None
        } else {
            Some(key.clone())
        }
    } else {
        None
    };

    let source = bonus
        .source
        .clone()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            bonus
                .stack_key
                .as_deref()
                .filter(|k| !k.eq_ignore_ascii_case("stack") && !k.eq_ignore_ascii_case("nonstack"))
                .map(humanize_stack_key)
        })
        .unwrap_or_else(|| fallback_source.to_string());

    CandidateModifier {
        label: display_type.clone(),
        source,
        bonus_type,
        display_type,
        value: bonus.value,
        stack_key,
        is_replace,
    }
}

impl Engine {
    /// Build complete deterministic `StatDAG` provenance for all core derived snapshot metrics.
    pub(in crate::engine) fn build_stat_provenance(
        &self,
        ctx: &ProvenanceBuildContext<'_>,
    ) -> BTreeMap<String, StatProvenance> {
        let mut out = BTreeMap::new();
        self.insert_ac_provenance(ctx, &mut out);
        self.insert_save_provenance(ctx, &mut out);
        self.insert_bab_and_maneuver_provenance(ctx, &mut out);
        insert_initiative_provenance(ctx, &mut out);
        self.insert_skill_provenance(ctx, &mut out);
        self.insert_spell_dc_provenance(ctx, &mut out);
        out
    }

    fn insert_ac_provenance(
        &self,
        ctx: &ProvenanceBuildContext<'_>,
        out: &mut BTreeMap<String, StatProvenance>,
    ) {
        let armor_source = equipped_armor_source(&ctx.defense.equipment, false)
            .unwrap_or_else(|| "Worn Armor".to_string());
        let shield_source = equipped_armor_source(&ctx.defense.equipment, true)
            .or_else(|| {
                crate::play_queries::shield::active(&ctx.draft.class_play, "self")
                    .then(|| "Spell: Shield".to_string())
            })
            .or_else(|| {
                (crate::play_queries::native_powers::force_screen_bonus(
                    &ctx.draft.class_play,
                    "self",
                ) > 0)
                    .then(|| "Power: Force Screen".to_string())
            })
            .unwrap_or_else(|| "Worn Shield".to_string());

        let ac_typed: Vec<CandidateModifier> = ctx
            .bonuses
            .typed
            .iter()
            .filter(|b| {
                let u = b.target.to_ascii_uppercase();
                u == "AC" || u == "COMBAT.AC"
            })
            .map(|b| typed_bonus_to_candidate(b, "AC Modifier"))
            .collect();

        // Standard AC
        let mut ac_base = vec![ProvenanceTerm::active("Base", "Base", 10, "Base AC")];
        if ctx.defense.armor_bonus != 0 {
            ac_base.push(ProvenanceTerm::active(
                "Armor",
                "Armor",
                ctx.defense.armor_bonus,
                &armor_source,
            ));
        }
        if ctx.defense.dex_bonus != 0 {
            let dex_src = if ctx.defense.dex_bonus < ctx.core.dex_mod {
                "Dexterity (capped)"
            } else {
                "Dexterity"
            };
            ac_base.push(ProvenanceTerm::active(
                "Dex",
                "Ability",
                ctx.defense.dex_bonus,
                dex_src,
            ));
        }
        if ctx.core.size_modifier != 0 {
            ac_base.push(ProvenanceTerm::active(
                "Size",
                "Size",
                ctx.core.size_modifier,
                "Creature Size",
            ));
        }
        let mut ac_cands = ac_typed.clone();
        if ctx.defense.shield_bonus != 0 {
            ac_cands.insert(
                0,
                CandidateModifier {
                    label: "Shield".into(),
                    source: shield_source.clone(),
                    bonus_type: BonusType::Shield,
                    display_type: "Shield".into(),
                    value: ctx.defense.shield_bonus,
                    stack_key: None,
                    is_replace: false,
                },
            );
        }
        push_ac_encounter_penalties(ctx.draft, &mut ac_cands);
        let mut ac_prov = resolve_channel_provenance(
            "AC",
            ChannelId::new(CHANNEL_AC),
            ac_base,
            &ac_cands,
            ctx.bonuses.amplifiers,
        );
        reconcile_total(&mut ac_prov, ctx.ac.armor_class);
        out.insert("AC".into(), ac_prov);
        out.insert("Touch AC".into(), build_touch_ac_provenance(ctx, &ac_typed));
        out.insert(
            "Flat-Footed AC".into(),
            build_flat_footed_ac_provenance(ctx, &ac_typed, &armor_source, &shield_source),
        );
    }

    fn insert_save_provenance(
        &self,
        ctx: &ProvenanceBuildContext<'_>,
        out: &mut BTreeMap<String, StatProvenance>,
    ) {
        let base_saves = if let Some(plan) = ctx.gestalt {
            BTreeMap::from([
                (
                    SaveKind::Fortitude,
                    plan.frames.iter().map(|f| f.fortitude_increment).sum(),
                ),
                (
                    SaveKind::Reflex,
                    plan.frames.iter().map(|f| f.reflex_increment).sum(),
                ),
                (
                    SaveKind::Will,
                    plan.frames.iter().map(|f| f.will_increment).sum(),
                ),
            ])
        } else {
            crate::bab::derive_base_saves(&self.pack, ctx.draft, &ctx.effect_state.variables)
                .unwrap_or_default()
        };

        let fort_ability = ctx
            .effect_state
            .creature_body
            .as_ref()
            .map(|body| body.effective_fort_ability())
            .unwrap_or(Some("CON"));
        let cursed_blow =
            crate::play_queries::spellthief::cursed_blow_penalty(&ctx.draft.class_play, "self");
        let hexblade_curse =
            crate::play_queries::hexblade::curse_penalty(&ctx.draft.class_play, "self");

        for (kind, name, channel_str) in [
            (SaveKind::Fortitude, "Fortitude", CHANNEL_FORT),
            (SaveKind::Reflex, "Reflex", CHANNEL_REFLEX),
            (SaveKind::Will, "Will", CHANNEL_WILL),
        ] {
            let base_val = base_saves.get(&kind).copied().unwrap_or(0);
            let (ab_label, ab_val) = match kind {
                SaveKind::Fortitude => match fort_ability {
                    Some(stat) => (
                        stat.to_string(),
                        ctx.core.stat_mods.get(stat).copied().unwrap_or(0),
                    ),
                    None => ("CON (—)".to_string(), 0),
                },
                SaveKind::Reflex => (
                    "DEX".to_string(),
                    save_ability_modifier(&ctx.core.stat_mods, kind),
                ),
                SaveKind::Will => (
                    "WIS".to_string(),
                    save_ability_modifier(&ctx.core.stat_mods, kind),
                ),
            };
            let mut base_terms = vec![ProvenanceTerm::active(
                "Base",
                "Base",
                base_val,
                "Class Progression",
            )];
            if ab_val != 0 {
                base_terms.push(ProvenanceTerm::active(
                    title_case_word(&ab_label),
                    "Ability",
                    ab_val,
                    format!("{ab_label} Modifier"),
                ));
            }
            let mut cands: Vec<CandidateModifier> = ctx
                .bonuses
                .typed
                .iter()
                .filter(|b| {
                    save_bonus_components(b)
                        .iter()
                        .any(|s| s.eq_ignore_ascii_case(name))
                })
                .map(|b| typed_bonus_to_candidate(b, &format!("{name} Modifier")))
                .collect();
            push_affliction_penalties(
                &mut cands,
                ctx.negative_levels,
                ctx.condition_penalty,
                cursed_blow,
                hexblade_curse,
            );
            let mut prov = resolve_channel_provenance(
                name,
                ChannelId::new(channel_str),
                base_terms,
                &cands,
                ctx.bonuses.amplifiers,
            );
            if let Some(&expected) = ctx.saves.get(name) {
                reconcile_total(&mut prov, expected);
            }
            out.insert(name.to_string(), prov);
        }
    }

    fn insert_bab_and_maneuver_provenance(
        &self,
        ctx: &ProvenanceBuildContext<'_>,
        out: &mut BTreeMap<String, StatProvenance>,
    ) {
        let bab_prov = StatProvenance {
            metric: "BAB".into(),
            total: ctx.base_attack_bonus,
            terms: vec![ProvenanceTerm::active(
                "Base",
                "Base",
                ctx.base_attack_bonus,
                "Class Progression",
            )],
        };
        out.insert("BAB".into(), bab_prov);

        let str_mod = ctx.core.stat_mods.get("STR").copied().unwrap_or(0);
        let dex_mod = ctx.core.dex_mod;
        let size = CreatureSize::from_step_index(ctx.core.size_rank as i32);

        // Grapple (always recorded; primary maneuver in 3.5e)
        let grapple_size = grapple_size_modifier_from_rank(ctx.core.size_rank);
        let dm_phys = crate::play_queries::divine_mind::basic_aura_bonus(
            ctx.draft,
            "self",
            pcgen_core::magic::DivineMindAura::PhysicalPower,
        );
        let mut grapple_terms = vec![ProvenanceTerm::active(
            "BAB",
            "Base",
            ctx.base_attack_bonus,
            "Base Attack Bonus",
        )];
        if str_mod != 0 {
            grapple_terms.push(ProvenanceTerm::active(
                "Str", "Ability", str_mod, "Strength",
            ));
        }
        if grapple_size != 0 {
            grapple_terms.push(ProvenanceTerm::active(
                "Size",
                "Size",
                grapple_size,
                "Grapple Size Modifier",
            ));
        }
        if dm_phys != 0 {
            grapple_terms.push(ProvenanceTerm::active(
                "Aura",
                "Morale",
                dm_phys,
                "Divine Mind: Physical Power Aura",
            ));
        }
        let mut grapple_prov = StatProvenance {
            metric: "Grapple".into(),
            total: ctx.grapple_attack,
            terms: grapple_terms,
        };
        reconcile_total(&mut grapple_prov, ctx.grapple_attack);
        out.insert("Grapple".into(), grapple_prov);

        // PF1 CMB & CMD (recorded whenever PF1 ContestLens is active, or always for cross-lens inspection)
        let pf1_size = special_size_modifier(size, ContestLens::Pf1CmbCmd);
        if ctx.active_rule_lens.horizon.contest == ContestLens::Pf1CmbCmd {
            let mut cmb_terms = vec![ProvenanceTerm::active(
                "BAB",
                "Base",
                ctx.base_attack_bonus,
                "Base Attack Bonus",
            )];
            if str_mod != 0 {
                cmb_terms.push(ProvenanceTerm::active(
                    "Str", "Ability", str_mod, "Strength",
                ));
            }
            if pf1_size != 0 {
                cmb_terms.push(ProvenanceTerm::active(
                    "Size",
                    "Size",
                    pf1_size,
                    "Special Size Modifier",
                ));
            }
            let cmb_total = ctx.base_attack_bonus + str_mod + pf1_size;
            out.insert(
                "CMB".into(),
                StatProvenance {
                    metric: "CMB".into(),
                    total: cmb_total,
                    terms: cmb_terms,
                },
            );

            // CMD = 10 + BAB + STR + DEX + Size (+ Deflection + Dodge from resolved AC provenance)
            let defl_bonus = out
                .get("AC")
                .map(|p| {
                    p.active_terms()
                        .filter(|t| t.bonus_type == "Deflection")
                        .map(|t| t.value)
                        .sum::<i32>()
                })
                .unwrap_or(0);
            let dodge_bonus = out
                .get("AC")
                .map(|p| {
                    p.active_terms()
                        .filter(|t| t.bonus_type == "Dodge")
                        .map(|t| t.value)
                        .sum::<i32>()
                })
                .unwrap_or(0);
            let mut cmd_terms = vec![
                ProvenanceTerm::active("Base", "Base", 10, "Base CMD"),
                ProvenanceTerm::active("BAB", "Base", ctx.base_attack_bonus, "Base Attack Bonus"),
            ];
            if str_mod != 0 {
                cmd_terms.push(ProvenanceTerm::active(
                    "Str", "Ability", str_mod, "Strength",
                ));
            }
            if dex_mod != 0 {
                cmd_terms.push(ProvenanceTerm::active(
                    "Dex",
                    "Ability",
                    dex_mod,
                    "Dexterity",
                ));
            }
            if pf1_size != 0 {
                cmd_terms.push(ProvenanceTerm::active(
                    "Size",
                    "Size",
                    pf1_size,
                    "Special Size Modifier",
                ));
            }
            if defl_bonus != 0 {
                cmd_terms.push(ProvenanceTerm::active(
                    "Deflection",
                    "Deflection",
                    defl_bonus,
                    "Deflection AC Bonus",
                ));
            }
            if dodge_bonus != 0 {
                cmd_terms.push(ProvenanceTerm::active(
                    "Dodge",
                    "Dodge",
                    dodge_bonus,
                    "Dodge AC Bonus",
                ));
            }
            let cmd_total = 10
                + ctx.base_attack_bonus
                + str_mod
                + dex_mod
                + pf1_size
                + defl_bonus
                + dodge_bonus;
            out.insert(
                "CMD".into(),
                StatProvenance {
                    metric: "CMD".into(),
                    total: cmd_total,
                    terms: cmd_terms,
                },
            );
        }
    }

    fn insert_skill_provenance(
        &self,
        ctx: &ProvenanceBuildContext<'_>,
        out: &mut BTreeMap<String, StatProvenance>,
    ) {
        if ctx.skills.is_empty() {
            return;
        }
        let mut skill_stat_mods = self.ability_modifiers(&ctx.core.stats, &mut Vec::new());
        if let Some(body) = &ctx.effect_state.creature_body {
            for nonability in &body.nonabilities {
                skill_stat_mods.insert(nonability.clone(), 0);
            }
        }
        let nature_sense = ctx
            .effect_state
            .active_abilities
            .iter()
            .any(|id| id == "druid_~_nature_sense");

        for (skill_name, &total) in ctx.skills {
            let ranks = ctx
                .draft
                .skills
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(skill_name))
                .map(|(_, &r)| r.floor() as i32)
                .unwrap_or(0);
            let skill_def = self.skill(skill_name);
            let key_stat = if skill_name.eq_ignore_ascii_case("Concentration") {
                ctx.effect_state
                    .creature_body
                    .as_ref()
                    .and_then(|b| b.concentration_ability_override.as_deref())
                    .or_else(|| skill_def.and_then(|d| d.key_stat.as_deref()))
            } else {
                skill_def.and_then(|d| d.key_stat.as_deref())
            };
            let ab_mod = key_stat
                .and_then(|s| skill_stat_mods.get(&s.to_ascii_uppercase()).copied())
                .unwrap_or(0);
            let acp = if skill_def.is_some_and(|d| d.armor_check) {
                ctx.defense.armor_check_penalty
            } else {
                0
            };

            let mut base_terms = Vec::new();
            if ranks != 0 {
                base_terms.push(ProvenanceTerm::active(
                    "Ranks",
                    "Ranks",
                    ranks,
                    "Skill Ranks",
                ));
            }
            if ab_mod != 0 {
                let ab_name = key_stat.unwrap_or("Ability");
                base_terms.push(ProvenanceTerm::active(
                    title_case_word(ab_name),
                    "Ability",
                    ab_mod,
                    format!("{ab_name} Modifier"),
                ));
            }
            if acp != 0 {
                base_terms.push(ProvenanceTerm::active(
                    "ACP",
                    "Penalty",
                    acp,
                    "Armor Check Penalty",
                ));
            }
            if nature_sense
                && (skill_name.eq_ignore_ascii_case("Knowledge (Nature)")
                    || skill_name.eq_ignore_ascii_case("Survival"))
            {
                base_terms.push(ProvenanceTerm::active(
                    "Nature Sense",
                    "Untyped",
                    2,
                    "Druid: Nature Sense",
                ));
            }

            let cands: Vec<CandidateModifier> = ctx
                .bonuses
                .typed
                .iter()
                .filter(|b| {
                    skill_bonus_components(b)
                        .iter()
                        .any(|s| s.eq_ignore_ascii_case(skill_name))
                })
                .map(|b| typed_bonus_to_candidate(b, &format!("{skill_name} Modifier")))
                .collect();

            let metric = format!("Skill: {skill_name}");
            let mut prov = resolve_channel_provenance(
                metric.clone(),
                ChannelId::new(format!("skill.{}", skill_name.to_ascii_lowercase())),
                base_terms,
                &cands,
                ctx.bonuses.amplifiers,
            );
            reconcile_total(&mut prov, total);
            out.insert(metric, prov);
        }
    }

    fn insert_spell_dc_provenance(
        &self,
        ctx: &ProvenanceBuildContext<'_>,
        out: &mut BTreeMap<String, StatProvenance>,
    ) {
        for (dc_key, &dc_total) in ctx.spell_dcs {
            let (spell_name, class_id) = match dc_key.split_once('|') {
                Some((s, c)) => (s, c),
                None => (dc_key.as_str(), ""),
            };
            let class_def = self.class(class_id).or_else(|| {
                ctx.class_levels
                    .iter()
                    .find_map(|entry| self.class(&entry.class_id))
            });
            let stat = class_def
                .and_then(|c| c.spellcasting_ability.as_deref())
                .unwrap_or("INT");
            let stat_mod = ctx.core.stat_mods.get(stat).copied().unwrap_or(0);
            let spell_level = (dc_total - 10 - stat_mod).max(0);
            let mut terms = vec![ProvenanceTerm::active("Base", "Base", 10, "Base Spell DC")];
            if spell_level > 0 {
                terms.push(ProvenanceTerm::active(
                    "Spell Level",
                    "Base",
                    spell_level,
                    format!("{spell_name} (Level {spell_level})"),
                ));
            }
            if stat_mod != 0 {
                terms.push(ProvenanceTerm::active(
                    title_case_word(stat),
                    "Ability",
                    stat_mod,
                    format!("{stat} Modifier ({class_id})"),
                ));
            }
            let metric = format!("Spell DC: {dc_key}");
            let mut prov = StatProvenance {
                metric: metric.clone(),
                total: dc_total,
                terms,
            };
            reconcile_total(&mut prov, dc_total);
            out.insert(metric, prov);
        }
    }
}

fn build_touch_ac_provenance(
    ctx: &ProvenanceBuildContext<'_>,
    ac_typed: &[CandidateModifier],
) -> StatProvenance {
    let touch_dex = if ctx.defense.running_denies_dex {
        ctx.core.dex_mod.min(0)
    } else {
        ctx.core.dex_mod
    };
    let mut touch_base = vec![ProvenanceTerm::active("Base", "Base", 10, "Base AC")];
    if touch_dex != 0 {
        touch_base.push(ProvenanceTerm::active(
            "Dex",
            "Ability",
            touch_dex,
            "Dexterity",
        ));
    }
    if ctx.core.size_modifier != 0 {
        touch_base.push(ProvenanceTerm::active(
            "Size",
            "Size",
            ctx.core.size_modifier,
            "Creature Size",
        ));
    }
    let mut touch_cands: Vec<CandidateModifier> = ac_typed
        .iter()
        .filter(|c| !c.bonus_type.is_excluded_from_touch_ac())
        .cloned()
        .collect();
    push_ac_encounter_penalties(ctx.draft, &mut touch_cands);
    let mut touch_prov = resolve_channel_provenance(
        "Touch AC",
        ChannelId::new("combat.ac.touch"),
        touch_base,
        &touch_cands,
        ctx.bonuses.amplifiers,
    );
    reconcile_total(&mut touch_prov, ctx.ac.touch_ac);
    touch_prov
}

fn build_flat_footed_ac_provenance(
    ctx: &ProvenanceBuildContext<'_>,
    ac_typed: &[CandidateModifier],
    armor_source: &str,
    shield_source: &str,
) -> StatProvenance {
    let ff_dex = if ctx.retain_dex_flat_footed {
        ctx.defense.dex_bonus
    } else {
        ctx.defense.dex_bonus.min(0)
    };
    let mut ff_base = vec![ProvenanceTerm::active("Base", "Base", 10, "Base AC")];
    if ctx.defense.armor_bonus != 0 {
        ff_base.push(ProvenanceTerm::active(
            "Armor",
            "Armor",
            ctx.defense.armor_bonus,
            armor_source,
        ));
    }
    if ff_dex != 0 {
        let dex_src = if ctx.retain_dex_flat_footed {
            "Dexterity (Uncanny Dodge)"
        } else {
            "Dexterity Penalty"
        };
        ff_base.push(ProvenanceTerm::active("Dex", "Ability", ff_dex, dex_src));
    }
    if ctx.core.size_modifier != 0 {
        ff_base.push(ProvenanceTerm::active(
            "Size",
            "Size",
            ctx.core.size_modifier,
            "Creature Size",
        ));
    }
    let mut ff_cands: Vec<CandidateModifier> = ac_typed
        .iter()
        .filter(|c| c.bonus_type != BonusType::Dodge)
        .cloned()
        .collect();
    if ctx.defense.shield_bonus != 0 {
        ff_cands.insert(
            0,
            CandidateModifier {
                label: "Shield".into(),
                source: shield_source.to_string(),
                bonus_type: BonusType::Shield,
                display_type: "Shield".into(),
                value: ctx.defense.shield_bonus,
                stack_key: None,
                is_replace: false,
            },
        );
    }
    push_ac_encounter_penalties(ctx.draft, &mut ff_cands);
    let mut ff_prov = resolve_channel_provenance(
        "Flat-Footed AC",
        ChannelId::new("combat.ac.flat_footed"),
        ff_base,
        &ff_cands,
        ctx.bonuses.amplifiers,
    );
    reconcile_total(&mut ff_prov, ctx.ac.flat_footed_ac);
    ff_prov
}

fn insert_initiative_provenance(
    ctx: &ProvenanceBuildContext<'_>,
    out: &mut BTreeMap<String, StatProvenance>,
) {
    let mut base_terms = Vec::new();
    if ctx.core.dex_mod != 0 || ctx.initiative == 0 {
        base_terms.push(ProvenanceTerm::active(
            "Dex",
            "Ability",
            ctx.core.dex_mod,
            "Dexterity",
        ));
    }
    let mut cands: Vec<CandidateModifier> = ctx
        .bonuses
        .typed
        .iter()
        .filter(|b| {
            ["INIT", "INITIATIVE", "COMBAT.INITIATIVE"]
                .contains(&b.target.to_ascii_uppercase().as_str())
        })
        .map(|b| typed_bonus_to_candidate(b, "Initiative Modifier"))
        .collect();
    if ctx.negative_levels > 0 {
        cands.push(penalty_candidate(
            "Negative Levels",
            "Negative Levels",
            -ctx.negative_levels,
        ));
    }
    if ctx.condition_penalty > 0 {
        cands.push(penalty_candidate(
            "Conditions",
            "Sickened / Fear",
            -ctx.condition_penalty,
        ));
    }
    let painful = crate::play_queries::painful_strike::penalty(&ctx.draft.class_play, "self");
    if painful > 0 {
        cands.push(penalty_candidate(
            "Painful Strike",
            "Painful Strike",
            -painful,
        ));
    }
    if crate::play_queries::combat::condition(&ctx.draft.class_play, "self", "deafened")
        || crate::play_queries::combat::condition(&ctx.draft.class_play, "self", "deaf")
    {
        cands.push(penalty_candidate("Deafened", "Deafened", -4));
    }
    let mut prov = resolve_channel_provenance(
        "Initiative",
        ChannelId::new("combat.initiative"),
        base_terms,
        &cands,
        ctx.bonuses.amplifiers,
    );
    reconcile_total(&mut prov, ctx.initiative);
    out.insert("Initiative".into(), prov);
}

fn push_ac_encounter_penalties(draft: &CharacterDraft, cands: &mut Vec<CandidateModifier>) {
    if crate::play_queries::native_charge::active(&draft.class_play) {
        cands.push(penalty_candidate("Charge", "Charging", -2));
    }
    if draft.class_play.scene.encounter.rage.is_some() {
        cands.push(penalty_candidate("Rage", "Barbarian Rage", -2));
    }
}

fn push_affliction_penalties(
    cands: &mut Vec<CandidateModifier>,
    negative_levels: i32,
    condition_penalty: i32,
    cursed_blow: i32,
    hexblade_curse: i32,
) {
    if negative_levels > 0 {
        cands.push(penalty_candidate(
            "Negative Levels",
            "Negative Levels",
            -negative_levels,
        ));
    }
    if condition_penalty > 0 {
        cands.push(penalty_candidate(
            "Conditions",
            "Sickened / Fear",
            -condition_penalty,
        ));
    }
    if cursed_blow > 0 {
        cands.push(penalty_candidate(
            "Cursed Blow",
            "Cursed Blow",
            -cursed_blow,
        ));
    }
    if hexblade_curse > 0 {
        cands.push(penalty_candidate(
            "Hexblade's Curse",
            "Hexblade's Curse",
            -hexblade_curse,
        ));
    }
}

fn penalty_candidate(label: &str, source: &str, value: i32) -> CandidateModifier {
    CandidateModifier {
        label: label.to_string(),
        source: source.to_string(),
        bonus_type: BonusType::Penalty,
        display_type: "Penalty".to_string(),
        value,
        stack_key: None,
        is_replace: false,
    }
}

fn reconcile_total(prov: &mut StatProvenance, expected_total: i32) {
    let diff = expected_total.saturating_sub(prov.active_sum());
    if diff != 0 {
        prov.terms.push(ProvenanceTerm::active(
            "Misc",
            if diff < 0 { "Penalty" } else { "Untyped" },
            diff,
            "Additional Rules Modifier",
        ));
    }
    prov.total = expected_total;
}

fn equipped_armor_source(equipment: &[EquipmentDefinition], want_shield: bool) -> Option<String> {
    equipment
        .iter()
        .find(|item| {
            let is_shield = item
                .type_tags
                .iter()
                .any(|t| t.eq_ignore_ascii_case("Shield"));
            let is_armor = item
                .type_tags
                .iter()
                .any(|t| t.eq_ignore_ascii_case("Armor"));
            let worn = !item.location.as_deref().is_some_and(|loc| {
                loc.eq_ignore_ascii_case("Carried") || loc.eq_ignore_ascii_case("Not Carried")
            });
            worn && item.armor_bonus > 0
                && if want_shield {
                    is_shield
                } else {
                    is_armor && !is_shield
                }
        })
        .map(|item| item.name.clone())
}

fn bonus_type_display_name(bonus_type: BonusType) -> &'static str {
    match bonus_type {
        BonusType::Untyped => "Untyped",
        BonusType::Alchemical => "Alchemical",
        BonusType::Armor => "Armor",
        BonusType::Circumstance => "Circumstance",
        BonusType::Competence => "Competence",
        BonusType::Deflection => "Deflection",
        BonusType::Dodge => "Dodge",
        BonusType::Enhancement => "Enhancement",
        BonusType::Inherent => "Inherent",
        BonusType::Insight => "Insight",
        BonusType::Luck => "Luck",
        BonusType::Morale => "Morale",
        BonusType::NaturalArmorBase => "NaturalArmor",
        BonusType::NaturalArmorIncrease => "NaturalArmor (Increase)",
        BonusType::NaturalArmorEnhancement => "NaturalArmor (Enhancement)",
        BonusType::Profane => "Profane",
        BonusType::Racial => "Racial",
        BonusType::Resistance => "Resistance",
        BonusType::Sacred => "Sacred",
        BonusType::Shield => "Shield",
        BonusType::Size => "Size",
        BonusType::Trait => "Trait",
        BonusType::Penalty => "Penalty",
    }
}

fn compact_label(label: &str) -> &str {
    match label {
        "Armor" => "Arm",
        "Shield" => "Shld",
        "Deflection" => "Defl",
        "NaturalArmor" | "NaturalArmor (Base)" => "Nat",
        "NaturalArmor (Increase)" => "Nat+",
        "NaturalArmor (Enhancement)" => "NatEnh",
        "Enhancement" => "Enh",
        "Resistance" => "Res",
        "Competence" => "Comp",
        "Circumstance" => "Circ",
        "Alchemical" => "Alch",
        "Insight" => "Ins",
        "Morale" => "Mor",
        "Penalty" => "Pen",
        "Untyped" => "Misc",
        other => other,
    }
}

fn is_unsigned_metric(metric: &str) -> bool {
    matches!(metric, "AC" | "Touch AC" | "Flat-Footed AC" | "CMD")
        || metric.starts_with("Spell DC:")
}

fn format_term_expression(terms: &[ProvenanceTerm], compact: bool, leading_signed: bool) -> String {
    let active: Vec<&ProvenanceTerm> = terms.iter().filter(|t| !t.suppressed).collect();
    if active.is_empty() {
        return "0".to_string();
    }
    let mut parts = Vec::with_capacity(active.len());
    for (idx, term) in active.iter().enumerate() {
        let lbl = if compact {
            compact_label(&term.label)
        } else {
            term.label.as_str()
        };
        if idx == 0 {
            if leading_signed {
                parts.push(format!("{:+} {lbl}", term.value));
            } else {
                parts.push(format!("{} {lbl}", term.value));
            }
        } else if term.value >= 0 {
            parts.push(format!("+ {} {lbl}", term.value));
        } else {
            parts.push(format!("- {} {lbl}", term.value.saturating_abs()));
        }
    }
    parts.join(" ")
}

fn title_case_word(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(first) => {
            first.to_ascii_uppercase().to_string() + &chars.as_str().to_ascii_lowercase()
        }
        None => String::new(),
    }
}

fn humanize_stack_key(key: &str) -> String {
    key.trim_start_matches("native_")
        .split('_')
        .filter(|part| !part.is_empty())
        .map(title_case_word)
        .collect::<Vec<_>>()
        .join(" ")
}
