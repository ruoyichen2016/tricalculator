//! `Nonability` representation and `AbilityRouter` with anti-double-dip enforcement.
//!
//! Handles Undead/Construct `CON = Nonability` routing (e.g., Undead routing HP,
//! Fortitude, and Concentration to `CHA`, Construct resolving `CON = Nonability`
//! cleanly to `+0`) as well as custom ability-to-target replacements and additions
//! (*Nature's Whispers* CHA-to-AC vs. *Scaled Fist* CHA-to-AC) without ever
//! double-dipping the same ability modifier twice as untyped/primary on one target.

use crate::coords::ChannelId;
use crate::stat_dag::bonus::{BonusType, ChannelModifier};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Canonical six d20 ability scores.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AbilityKind {
    Str,
    Dex,
    Con,
    Int,
    Wis,
    Cha,
}

impl AbilityKind {
    pub const ALL: [Self; 6] = [
        Self::Str,
        Self::Dex,
        Self::Con,
        Self::Int,
        Self::Wis,
        Self::Cha,
    ];

    pub const fn key(self) -> &'static str {
        match self {
            Self::Str => "str",
            Self::Dex => "dex",
            Self::Con => "con",
            Self::Int => "int",
            Self::Wis => "wis",
            Self::Cha => "cha",
        }
    }

    pub fn score_channel_id(self) -> ChannelId {
        ChannelId::new(format!("ability.{}", self.key()))
    }

    pub fn mod_channel_id(self) -> ChannelId {
        ChannelId::new(format!("ability.{}.mod", self.key()))
    }
}

/// Ability score state distinguishing finite scores (with drain and damage) from
/// true d20 [`AbilityScoreValue::Nonability`] (`—`, e.g., Undead/Construct `CON`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AbilityScoreValue {
    Score {
        /// Base score plus all active typed/untyped score modifiers.
        base_and_bonuses: i32,
        /// Permanent/persistent ability drain (`>= 0`).
        drain: i32,
        /// Transient ability damage (`>= 0`).
        damage: i32,
    },
    /// Creature has no score in this ability (`—`).
    Nonability,
}

impl Default for AbilityScoreValue {
    fn default() -> Self {
        Self::score(10)
    }
}

impl AbilityScoreValue {
    pub const fn score(base_and_bonuses: i32) -> Self {
        Self::Score {
            base_and_bonuses,
            drain: 0,
            damage: 0,
        }
    }

    pub const fn is_nonability(self) -> bool {
        matches!(self, Self::Nonability)
    }

    /// Apply additional drain and damage (no-op on `Nonability`).
    pub const fn with_penalties(self, extra_drain: i32, extra_damage: i32) -> Self {
        match self {
            Self::Score {
                base_and_bonuses,
                drain,
                damage,
            } => Self::Score {
                base_and_bonuses,
                drain: drain.saturating_add(if extra_drain < 0 { 0 } else { extra_drain }),
                damage: damage.saturating_add(if extra_damage < 0 { 0 } else { extra_damage }),
            },
            Self::Nonability => Self::Nonability,
        }
    }

    /// Effective score (`>= 0`), or `None` if `Nonability`.
    pub const fn effective_score(self) -> Option<i32> {
        match self {
            Self::Score {
                base_and_bonuses,
                drain,
                damage,
            } => {
                let raw = base_and_bonuses
                    .saturating_sub(drain)
                    .saturating_sub(damage);
                if raw < 0 {
                    Some(0)
                } else {
                    Some(raw)
                }
            }
            Self::Nonability => None,
        }
    }

    /// Ability modifier `floor((score - 10) / 2)`, or `None` if `Nonability`.
    pub const fn modifier(self) -> Option<i32> {
        match self.effective_score() {
            Some(score) => Some(score.saturating_sub(10).div_euclid(2)),
            None => None,
        }
    }

    /// Ability modifier or `0` when `Nonability`.
    pub const fn modifier_or_zero(self) -> i32 {
        match self.modifier() {
            Some(m) => m,
            None => 0,
        }
    }

    /// True iff this ability is NOT a `Nonability` and its effective score is `>= min_score`.
    pub const fn meets_minimum(self, min_score: i32) -> bool {
        match self.effective_score() {
            Some(score) => score >= min_score,
            None => false,
        }
    }
}

/// Complete six-ability block supporting `Nonability` per ability.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AbilityBlock {
    pub scores: BTreeMap<AbilityKind, AbilityScoreValue>,
}

impl Default for AbilityBlock {
    fn default() -> Self {
        let mut scores = BTreeMap::new();
        for ability in AbilityKind::ALL {
            scores.insert(ability, AbilityScoreValue::score(10));
        }
        Self { scores }
    }
}

impl AbilityBlock {
    pub fn from_scores(str_v: i32, dex: i32, con: i32, int: i32, wis: i32, cha: i32) -> Self {
        let mut scores = BTreeMap::new();
        scores.insert(AbilityKind::Str, AbilityScoreValue::score(str_v));
        scores.insert(AbilityKind::Dex, AbilityScoreValue::score(dex));
        scores.insert(AbilityKind::Con, AbilityScoreValue::score(con));
        scores.insert(AbilityKind::Int, AbilityScoreValue::score(int));
        scores.insert(AbilityKind::Wis, AbilityScoreValue::score(wis));
        scores.insert(AbilityKind::Cha, AbilityScoreValue::score(cha));
        Self { scores }
    }

    pub fn set(&mut self, ability: AbilityKind, value: AbilityScoreValue) {
        self.scores.insert(ability, value);
    }

    pub fn get(&self, ability: AbilityKind) -> AbilityScoreValue {
        self.scores
            .get(&ability)
            .copied()
            .unwrap_or(AbilityScoreValue::score(10))
    }
}

/// Derived character targets that consume ability modifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AbilityTarget {
    ArmorClass,
    CombatManeuverDefense,
    HitPointsPerHd,
    FortitudeSave,
    ReflexSave,
    WillSave,
    Concentration,
    Initiative,
    MeleeAttack,
    MeleeDamage,
    RangedAttack,
}

impl AbilityTarget {
    pub const ALL: [Self; 11] = [
        Self::ArmorClass,
        Self::CombatManeuverDefense,
        Self::HitPointsPerHd,
        Self::FortitudeSave,
        Self::ReflexSave,
        Self::WillSave,
        Self::Concentration,
        Self::Initiative,
        Self::MeleeAttack,
        Self::MeleeDamage,
        Self::RangedAttack,
    ];

    /// Canonical default primary ability for this target.
    pub const fn default_primary(self) -> AbilityKind {
        match self {
            Self::ArmorClass
            | Self::CombatManeuverDefense
            | Self::ReflexSave
            | Self::Initiative
            | Self::RangedAttack => AbilityKind::Dex,
            Self::HitPointsPerHd | Self::FortitudeSave | Self::Concentration => AbilityKind::Con,
            Self::WillSave => AbilityKind::Wis,
            Self::MeleeAttack | Self::MeleeDamage => AbilityKind::Str,
        }
    }

    /// True if the default primary ability contribution respects Armor/Shield/Load Max-Dex.
    pub const fn default_respects_max_dex(self) -> bool {
        matches!(self, Self::ArmorClass)
    }

    /// Canonical StatDAG channel that receives routed modifiers for this target.
    pub fn channel_id(self) -> ChannelId {
        let name = match self {
            Self::ArmorClass => "combat.ac",
            Self::CombatManeuverDefense => "combat.cmd",
            Self::HitPointsPerHd => "vitality.hp_per_hd",
            Self::FortitudeSave => "save.fort",
            Self::ReflexSave => "save.reflex",
            Self::WillSave => "save.will",
            Self::Concentration => "magic.concentration",
            Self::Initiative => "combat.initiative",
            Self::MeleeAttack => "combat.melee.attack",
            Self::MeleeDamage => "combat.melee.damage",
            Self::RangedAttack => "combat.ranged.attack",
        };
        ChannelId::new(name)
    }
}

/// How an [`AbilityRouteRule`] binds an ability modifier to a target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AbilityRouteKind {
    /// Replaces the target's default primary ability (e.g., *Nature's Whispers* DEX -> CHA).
    ReplacePrimary,
    /// Adds an additional ability modifier alongside the primary ability (e.g., *Scaled Fist* CHA -> AC).
    AddModifier,
    /// Replaces the primary ability ONLY when the current primary ability is [`AbilityScoreValue::Nonability`]
    /// (e.g., Undead `CON = Nonability` -> `CHA` for HP, Fortitude, Concentration).
    NonabilityFallback,
}

/// Declarative rule routing an ability modifier to an [`AbilityTarget`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AbilityRouteRule {
    pub id: String,
    pub label: String,
    pub target: AbilityTarget,
    pub kind: AbilityRouteKind,
    pub ability: AbilityKind,
    /// Priority among competing `ReplacePrimary` / `NonabilityFallback` rules (higher wins).
    pub priority: i32,
    /// When `true`, negative ability modifiers clamp to `0` (e.g., Monk AC, Divine Grace).
    pub non_negative_only: bool,
    /// Optional upper bound on the modifier (e.g., Kensai *Canny Defense* capped by class level).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_cap: Option<i32>,
    /// True if Armor/Shield/Load Max-Dex caps this contribution (false for *Nature's Whispers*).
    pub respects_max_dex_cap: bool,
    /// Bonus type emitted: `Untyped` participates in PF1 same-ability anti-double-dip;
    /// typed bonuses (e.g., `Deflection` from *Smite Evil*) may coexist with primary untyped.
    pub bonus_type: BonusType,
    /// Optional guard node ID that must be active for this rule to apply.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guard_node_id: Option<String>,
}

impl AbilityRouteRule {
    pub fn replace_primary(
        id: impl Into<String>,
        label: impl Into<String>,
        target: AbilityTarget,
        ability: AbilityKind,
        respects_max_dex_cap: bool,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            target,
            kind: AbilityRouteKind::ReplacePrimary,
            ability,
            priority: 10,
            non_negative_only: false,
            max_cap: None,
            respects_max_dex_cap,
            bonus_type: BonusType::Untyped,
            guard_node_id: None,
        }
    }

    pub fn add_modifier(
        id: impl Into<String>,
        label: impl Into<String>,
        target: AbilityTarget,
        ability: AbilityKind,
        bonus_type: BonusType,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            target,
            kind: AbilityRouteKind::AddModifier,
            ability,
            priority: 0,
            non_negative_only: true,
            max_cap: None,
            respects_max_dex_cap: false,
            bonus_type,
            guard_node_id: None,
        }
    }

    pub fn nonability_fallback(
        id: impl Into<String>,
        label: impl Into<String>,
        target: AbilityTarget,
        ability: AbilityKind,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            target,
            kind: AbilityRouteKind::NonabilityFallback,
            ability,
            priority: 10,
            non_negative_only: false,
            max_cap: None,
            respects_max_dex_cap: false,
            bonus_type: BonusType::Untyped,
            guard_node_id: None,
        }
    }

    pub fn with_guard(mut self, node_id: impl Into<String>) -> Self {
        self.guard_node_id = Some(node_id.into());
        self
    }

    pub fn with_max_cap(mut self, cap: i32) -> Self {
        self.max_cap = Some(cap);
        self
    }
}

/// One resolved ability contribution to an [`AbilityTarget`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RoutedContribution {
    pub rule_id: String,
    pub label: String,
    pub ability: AbilityKind,
    pub bonus_type: BonusType,
    pub value: i32,
    pub is_primary: bool,
}

/// Diagnostic record when an untyped ability addition was suppressed to prevent
/// double-dipping the same ability modifier on one target.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SuppressedAbilityDuplicate {
    pub rule_id: String,
    pub target: AbilityTarget,
    pub ability: AbilityKind,
}

/// Resolved routing result for a single [`AbilityTarget`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TargetRoutingSnapshot {
    pub target: AbilityTarget,
    /// Active primary ability (or `None` when resolved to an unrouted `Nonability`, e.g., Construct CON).
    pub primary_ability: Option<AbilityKind>,
    pub primary_value: i32,
    pub contributions: Vec<RoutedContribution>,
    pub suppressed_duplicates: Vec<SuppressedAbilityDuplicate>,
    pub total_modifier: i32,
}

impl TargetRoutingSnapshot {
    /// Convert all resolved contributions into [`ChannelModifier`]s for the target's channel.
    pub fn to_channel_modifiers(&self) -> Vec<ChannelModifier> {
        self.contributions
            .iter()
            .map(|c| {
                let mut m = ChannelModifier::new(
                    format!("ability_route:{}", c.rule_id),
                    c.label.clone(),
                    c.bonus_type,
                    c.value,
                );
                if c.bonus_type == BonusType::Untyped {
                    m = m.with_stack_key(format!("ability_mod:{}", c.ability.key()));
                }
                m
            })
            .collect()
    }
}

/// Configurable ability routing engine handling `Nonability` fallbacks, custom primary
/// replacements, additive bonuses, and anti-double-dip enforcement.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct AbilityRouter {
    pub rules: Vec<AbilityRouteRule>,
}

impl AbilityRouter {
    /// Standard Undead routing: when `CON = Nonability`, route HP/HD, Fortitude, and
    /// Concentration to `CHA`.
    pub fn undead_defaults() -> Self {
        Self {
            rules: vec![
                AbilityRouteRule::nonability_fallback(
                    "undead:hp_cha",
                    "Undead Charisma HP",
                    AbilityTarget::HitPointsPerHd,
                    AbilityKind::Cha,
                ),
                AbilityRouteRule::nonability_fallback(
                    "undead:fort_cha",
                    "Undead Charisma Fortitude",
                    AbilityTarget::FortitudeSave,
                    AbilityKind::Cha,
                ),
                AbilityRouteRule::nonability_fallback(
                    "undead:conc_cha",
                    "Undead Charisma Concentration",
                    AbilityTarget::Concentration,
                    AbilityKind::Cha,
                ),
            ],
        }
    }

    pub fn add_rule(&mut self, rule: AbilityRouteRule) {
        self.rules.push(rule);
    }

    /// Resolve a single [`AbilityTarget`] against `abilities`, `effective_max_dex`, and
    /// the set of currently active guard nodes.
    pub fn resolve_target(
        &self,
        target: AbilityTarget,
        abilities: &AbilityBlock,
        effective_max_dex: Option<i32>,
        active_nodes: &BTreeSet<String>,
    ) -> TargetRoutingSnapshot {
        let active_rules: Vec<&AbilityRouteRule> = self
            .rules
            .iter()
            .filter(|rule| rule.target == target && rule_is_active(rule, active_nodes))
            .collect();

        let (primary_ability, primary_rule) = select_primary(target, abilities, &active_rules);

        let mut contributions = Vec::new();
        let mut suppressed_duplicates = Vec::new();
        let mut used_untyped_abilities = BTreeSet::new();

        let primary_value = match primary_ability {
            Some(ability) => {
                let raw_mod = abilities.get(ability).modifier_or_zero();
                let respects_cap = match primary_rule {
                    Some(rule) => rule.respects_max_dex_cap,
                    None => target.default_respects_max_dex(),
                };
                let capped = apply_caps(
                    raw_mod,
                    primary_rule.is_some_and(|r| r.non_negative_only),
                    primary_rule.and_then(|r| r.max_cap),
                    if respects_cap {
                        effective_max_dex
                    } else {
                        None
                    },
                );
                used_untyped_abilities.insert(ability);
                let (rule_id, label) = match primary_rule {
                    Some(rule) => (rule.id.clone(), rule.label.clone()),
                    None => (
                        format!("default:{}", ability.key()),
                        format!("Primary {}", ability.key().to_ascii_uppercase()),
                    ),
                };
                contributions.push(RoutedContribution {
                    rule_id,
                    label,
                    ability,
                    bonus_type: BonusType::Untyped,
                    value: capped,
                    is_primary: true,
                });
                capped
            }
            None => 0,
        };

        let mut additive_rules: Vec<&AbilityRouteRule> = active_rules
            .into_iter()
            .filter(|r| matches!(r.kind, AbilityRouteKind::AddModifier))
            .collect();
        additive_rules.sort_by(|a, b| b.priority.cmp(&a.priority).then_with(|| a.id.cmp(&b.id)));

        for rule in additive_rules {
            let score_val = abilities.get(rule.ability);
            if score_val.is_nonability() {
                continue;
            }
            // PF1 anti-double-dip rule: untyped additions cannot reuse an ability already
            // applied as primary or untyped on the same target.
            if rule.bonus_type == BonusType::Untyped
                && used_untyped_abilities.contains(&rule.ability)
            {
                suppressed_duplicates.push(SuppressedAbilityDuplicate {
                    rule_id: rule.id.clone(),
                    target,
                    ability: rule.ability,
                });
                continue;
            }
            let raw_mod = score_val.modifier_or_zero();
            let value = apply_caps(
                raw_mod,
                rule.non_negative_only,
                rule.max_cap,
                if rule.respects_max_dex_cap {
                    effective_max_dex
                } else {
                    None
                },
            );
            if rule.bonus_type == BonusType::Untyped {
                used_untyped_abilities.insert(rule.ability);
            }
            contributions.push(RoutedContribution {
                rule_id: rule.id.clone(),
                label: rule.label.clone(),
                ability: rule.ability,
                bonus_type: rule.bonus_type,
                value,
                is_primary: false,
            });
        }

        let total_modifier = contributions
            .iter()
            .fold(0i32, |acc, item| acc.saturating_add(item.value));

        TargetRoutingSnapshot {
            target,
            primary_ability,
            primary_value,
            contributions,
            suppressed_duplicates,
            total_modifier,
        }
    }

    /// Resolve all canonical [`AbilityTarget`]s deterministically.
    pub fn resolve_all(
        &self,
        abilities: &AbilityBlock,
        effective_max_dex: Option<i32>,
        active_nodes: &BTreeSet<String>,
    ) -> BTreeMap<AbilityTarget, TargetRoutingSnapshot> {
        let mut out = BTreeMap::new();
        for target in AbilityTarget::ALL {
            out.insert(
                target,
                self.resolve_target(target, abilities, effective_max_dex, active_nodes),
            );
        }
        out
    }
}

fn rule_is_active(rule: &AbilityRouteRule, active_nodes: &BTreeSet<String>) -> bool {
    match &rule.guard_node_id {
        Some(node_id) => active_nodes.contains(node_id),
        None => true,
    }
}

fn select_primary<'a>(
    target: AbilityTarget,
    abilities: &AbilityBlock,
    active_rules: &[&'a AbilityRouteRule],
) -> (Option<AbilityKind>, Option<&'a AbilityRouteRule>) {
    let best_replace = active_rules
        .iter()
        .copied()
        .filter(|r| matches!(r.kind, AbilityRouteKind::ReplacePrimary))
        .max_by(|a, b| a.priority.cmp(&b.priority).then_with(|| b.id.cmp(&a.id)));

    let (candidate_ability, chosen_rule) = match best_replace {
        Some(rule) => (rule.ability, Some(rule)),
        None => (target.default_primary(), None),
    };

    if !abilities.get(candidate_ability).is_nonability() {
        return (Some(candidate_ability), chosen_rule);
    }

    // Primary is Nonability: look for highest-priority active NonabilityFallback with a finite score.
    let best_fallback = active_rules
        .iter()
        .copied()
        .filter(|r| {
            matches!(r.kind, AbilityRouteKind::NonabilityFallback)
                && !abilities.get(r.ability).is_nonability()
        })
        .max_by(|a, b| a.priority.cmp(&b.priority).then_with(|| b.id.cmp(&a.id)));

    match best_fallback {
        Some(rule) => (Some(rule.ability), Some(rule)),
        None => (None, None),
    }
}

fn apply_caps(
    raw_mod: i32,
    non_negative_only: bool,
    max_cap: Option<i32>,
    max_dex_cap: Option<i32>,
) -> i32 {
    let mut val = if non_negative_only && raw_mod < 0 {
        0
    } else {
        raw_mod
    };
    if let Some(cap) = max_cap {
        if val > cap {
            val = cap;
        }
    }
    if let Some(dex_cap) = max_dex_cap {
        if val > dex_cap {
            val = dex_cap;
        }
    }
    val
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undead_nonability_con_routes_hp_fort_and_concentration_to_cha_while_construct_yields_zero() {
        let mut undead_stats = AbilityBlock::from_scores(16, 14, 10, 12, 10, 18);
        undead_stats.set(AbilityKind::Con, AbilityScoreValue::Nonability);
        assert!(undead_stats.get(AbilityKind::Con).is_nonability());
        assert!(!undead_stats.get(AbilityKind::Con).meets_minimum(1));

        let undead_router = AbilityRouter::undead_defaults();
        let active = BTreeSet::new();

        let hp = undead_router.resolve_target(
            AbilityTarget::HitPointsPerHd,
            &undead_stats,
            None,
            &active,
        );
        let fort = undead_router.resolve_target(
            AbilityTarget::FortitudeSave,
            &undead_stats,
            None,
            &active,
        );
        let conc = undead_router.resolve_target(
            AbilityTarget::Concentration,
            &undead_stats,
            None,
            &active,
        );

        assert_eq!(hp.primary_ability, Some(AbilityKind::Cha));
        assert_eq!(hp.total_modifier, 4);
        assert_eq!(fort.primary_ability, Some(AbilityKind::Cha));
        assert_eq!(fort.total_modifier, 4);
        assert_eq!(conc.primary_ability, Some(AbilityKind::Cha));
        assert_eq!(conc.total_modifier, 4);

        // Construct: CON = Nonability and INT = Nonability with NO fallback -> resolves cleanly to 0
        let mut construct_stats = AbilityBlock::from_scores(22, 10, 10, 10, 11, 1);
        construct_stats.set(AbilityKind::Con, AbilityScoreValue::Nonability);
        construct_stats.set(AbilityKind::Int, AbilityScoreValue::Nonability);
        let construct_router = AbilityRouter::default();

        let c_hp = construct_router.resolve_target(
            AbilityTarget::HitPointsPerHd,
            &construct_stats,
            None,
            &active,
        );
        let c_fort = construct_router.resolve_target(
            AbilityTarget::FortitudeSave,
            &construct_stats,
            None,
            &active,
        );
        assert_eq!(c_hp.primary_ability, None);
        assert_eq!(c_hp.total_modifier, 0);
        assert_eq!(c_fort.primary_ability, None);
        assert_eq!(c_fort.total_modifier, 0);
    }

    #[test]
    fn natures_whispers_and_scaled_fist_never_double_dip_cha_while_distinct_or_typed_stack() {
        let stats = AbilityBlock::from_scores(12, 10, 14, 10, 16, 20); // DEX +0, WIS +3, CHA +5
        let mut router = AbilityRouter::default();
        // Nature's Whispers: replaces DEX with CHA to AC, ignoring Max-Dex cap
        router.add_rule(AbilityRouteRule::replace_primary(
            "oracle:natures_whispers",
            "Nature's Whispers",
            AbilityTarget::ArmorClass,
            AbilityKind::Cha,
            false,
        ));
        // Scaled Fist: adds CHA as Untyped bonus to AC
        router.add_rule(AbilityRouteRule::add_modifier(
            "monk:scaled_fist_ac",
            "Scaled Fist AC Bonus",
            AbilityTarget::ArmorClass,
            AbilityKind::Cha,
            BonusType::Untyped,
        ));
        // Standard Monk WIS-to-AC (different ability WIS != CHA)
        router.add_rule(AbilityRouteRule::add_modifier(
            "monk:wis_ac",
            "Monk Wisdom AC",
            AbilityTarget::ArmorClass,
            AbilityKind::Wis,
            BonusType::Untyped,
        ));
        // Smite Evil: Deflection bonus equal to CHA (explicitly typed -> allowed alongside primary CHA!)
        router.add_rule(AbilityRouteRule::add_modifier(
            "paladin:smite_deflection",
            "Smite Evil Deflection",
            AbilityTarget::ArmorClass,
            AbilityKind::Cha,
            BonusType::Deflection,
        ));

        // Even with Full Plate Max-Dex = Some(1), Nature's Whispers gets full +5 CHA
        let ac_route =
            router.resolve_target(AbilityTarget::ArmorClass, &stats, Some(1), &BTreeSet::new());

        assert_eq!(ac_route.primary_ability, Some(AbilityKind::Cha));
        assert_eq!(ac_route.primary_value, 5);
        // Scaled Fist CHA was suppressed to prevent untyped CHA double-dip!
        assert_eq!(ac_route.suppressed_duplicates.len(), 1);
        assert_eq!(
            ac_route.suppressed_duplicates[0].rule_id,
            "monk:scaled_fist_ac"
        );
        // Total = +5 (Nature's Whispers CHA) + +3 (Monk WIS) + +5 (Smite Deflection CHA) = 13 (NOT 18!)
        assert_eq!(ac_route.total_modifier, 13);
    }
}
