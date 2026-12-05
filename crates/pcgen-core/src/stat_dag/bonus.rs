//! Exact `BonusType` stacking rules, 3-way Natural Armor, `BonusType::Trait`,
//! `AmplifyBonusType` (*Fate's Favored*), and deterministic `ChannelSnapshot`s.

use crate::abstract_values::NaturalArmorKind;
use crate::coords::ChannelId;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Canonical tabletop d20 / Pathfinder 1e modifier bonus types.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum BonusType {
    /// Untyped modifier (stacks across distinct sources; deduplicates within explicit `stack_key`).
    #[default]
    Untyped,
    Alchemical,
    Armor,
    /// Circumstance bonuses stack unless they share the same source/stack key.
    Circumstance,
    Competence,
    Deflection,
    /// Dodge bonuses always stack with each other.
    Dodge,
    Enhancement,
    Inherent,
    Insight,
    Luck,
    Morale,
    /// Base natural armor (e.g., racial or polymorph form): non-stacking `max`.
    NaturalArmorBase,
    /// Natural armor increase (e.g., Dragon Disciple, Amulet-exempt racial increases): stacking `sum`.
    NaturalArmorIncrease,
    /// Enhancement bonus to natural armor (e.g., *Barkskin*, *Amulet of Natural Armor*): non-stacking `max`.
    NaturalArmorEnhancement,
    Profane,
    Racial,
    Resistance,
    Sacred,
    Shield,
    Size,
    /// Pathfinder 1e trait bonus: strictly non-stacking `max`.
    Trait,
    /// Explicit penalty (always stacks across distinct sources; never amplified).
    Penalty,
}

impl BonusType {
    /// True if positive modifiers of this bonus type stack additively (when not sharing a `stack_key`).
    pub const fn stacks_positives(self) -> bool {
        matches!(
            self,
            Self::Untyped | Self::Circumstance | Self::Dodge | Self::NaturalArmorIncrease
        )
    }

    /// True if modifiers of this bonus type ALWAYS stack even if they share a source/stack key.
    pub const fn always_stacks(self) -> bool {
        matches!(self, Self::Dodge | Self::NaturalArmorIncrease)
    }

    /// True if this bonus type belongs to the 3-way Natural Armor family.
    pub const fn is_natural_armor(self) -> bool {
        matches!(
            self,
            Self::NaturalArmorBase | Self::NaturalArmorIncrease | Self::NaturalArmorEnhancement
        )
    }

    /// True if this bonus type is excluded from Touch AC (`Armor`, `Shield`, and all 3 Natural Armor kinds).
    pub const fn is_excluded_from_touch_ac(self) -> bool {
        matches!(self, Self::Armor | Self::Shield) || self.is_natural_armor()
    }
}

impl From<NaturalArmorKind> for BonusType {
    fn from(kind: NaturalArmorKind) -> Self {
        match kind {
            NaturalArmorKind::Base => Self::NaturalArmorBase,
            NaturalArmorKind::Increase => Self::NaturalArmorIncrease,
            NaturalArmorKind::Enhancement => Self::NaturalArmorEnhancement,
        }
    }
}

/// One typed modifier targeting a [`ChannelId`] inside a `StatDAG`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ChannelModifier {
    pub source_id: String,
    pub label: String,
    pub bonus_type: BonusType,
    pub value: i32,
    /// Optional deduplication key for stacking types (`Untyped`, `Circumstance`, `Penalty`).
    /// Modifiers sharing the same `Some(key)` on the same channel and bonus type do not stack
    /// with each other (taking max positive / min negative).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stack_key: Option<String>,
    /// Optional guard node ID that must be active for this modifier to apply.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guard_node_id: Option<String>,
}

impl ChannelModifier {
    pub fn new(
        source_id: impl Into<String>,
        label: impl Into<String>,
        bonus_type: BonusType,
        value: i32,
    ) -> Self {
        Self {
            source_id: source_id.into(),
            label: label.into(),
            bonus_type,
            value,
            stack_key: None,
            guard_node_id: None,
        }
    }

    pub fn with_stack_key(mut self, key: impl Into<String>) -> Self {
        self.stack_key = Some(key.into());
        self
    }

    pub fn with_guard(mut self, node_id: impl Into<String>) -> Self {
        self.guard_node_id = Some(node_id.into());
        self
    }
}

/// Bonus-type amplifier (e.g., Pathfinder 1e *Fate's Favored* increasing any active
/// winning positive `BonusType::Luck` modifier by `+1`).
///
/// Exact mathematical law inside [`ChannelSnapshot`]:
/// strictly when the winning positive modifier `W(B) > 0`,
/// `eff_winner(B) = W(B) + delta`; never triggers at `W(B) == 0` and never
/// softens negative penalties.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AmplifyBonusType {
    pub source_id: String,
    pub label: String,
    pub bonus_type: BonusType,
    pub delta: i32,
    /// Optional target channel scope (`None` applies to all channels).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_channel: Option<ChannelId>,
    /// Optional deduplication key so identical amplifiers do not double-stack.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stack_key: Option<String>,
    /// Optional guard node ID that must be active for this amplifier to apply.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guard_node_id: Option<String>,
}

impl AmplifyBonusType {
    pub fn new(
        source_id: impl Into<String>,
        label: impl Into<String>,
        bonus_type: BonusType,
        delta: i32,
    ) -> Self {
        Self {
            source_id: source_id.into(),
            label: label.into(),
            bonus_type,
            delta,
            target_channel: None,
            stack_key: None,
            guard_node_id: None,
        }
    }

    /// Canonical *Fate's Favored* amplifier (`+1` to winning positive `BonusType::Luck`).
    pub fn fates_favored() -> Self {
        Self::new("trait:fates_favored", "Fate's Favored", BonusType::Luck, 1)
            .with_stack_key("fates_favored")
    }

    pub fn for_channel(mut self, channel: ChannelId) -> Self {
        self.target_channel = Some(channel);
        self
    }

    pub fn with_stack_key(mut self, key: impl Into<String>) -> Self {
        self.stack_key = Some(key.into());
        self
    }

    pub fn with_guard(mut self, node_id: impl Into<String>) -> Self {
        self.guard_node_id = Some(node_id.into());
        self
    }

    /// True if this amplifier applies to `channel`.
    pub fn applies_to_channel(&self, channel: &ChannelId) -> bool {
        match &self.target_channel {
            Some(target) => target == channel,
            None => true,
        }
    }
}

/// Resolved per-[`BonusType`] stacking summary within a single [`ChannelSnapshot`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct ChannelBucket {
    /// Winning positive bonus `W(B)` before amplification (`>= 0`).
    pub positive_winner: i32,
    /// Total amplification delta applied (`0` whenever `positive_winner <= 0`).
    pub amplification_applied: i32,
    /// Effective positive contribution `eff_winner(B)` (`>= 0`).
    pub effective_positive: i32,
    /// Sum of all negative penalties (`<= 0`; never softened by `AmplifyBonusType`).
    pub penalties: i32,
    /// Net contribution of this bucket (`effective_positive + penalties`).
    pub net: i32,
    /// Active source IDs that contributed modifiers to this bucket.
    pub contributors: Vec<String>,
}

/// Complete deterministic evaluation snapshot of a single StatDAG channel.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ChannelSnapshot {
    pub channel: ChannelId,
    /// Intrinsic/derived base value before typed modifiers.
    pub base_value: i32,
    /// Per-[`BonusType`] resolved buckets (ordered deterministically by [`BonusType`]).
    pub buckets: BTreeMap<BonusType, ChannelBucket>,
    /// Total evaluated channel value (`base_value + sum(bucket.net)`).
    pub total: i32,
}

impl ChannelSnapshot {
    /// Evaluate a channel from its `base_value`, active `modifiers`, and active `amplifiers`.
    pub fn evaluate(
        channel: ChannelId,
        base_value: i32,
        modifiers: &[ChannelModifier],
        amplifiers: &[AmplifyBonusType],
    ) -> Self {
        let mut grouped: BTreeMap<BonusType, Vec<&ChannelModifier>> = BTreeMap::new();
        for modifier in modifiers {
            grouped
                .entry(modifier.bonus_type)
                .or_default()
                .push(modifier);
        }

        let amp_deltas = resolve_amplifier_deltas(&channel, amplifiers);
        let mut buckets = BTreeMap::new();
        let mut modifier_sum = 0i32;

        for (bonus_type, items) in grouped {
            let amp_delta = amp_deltas.get(&bonus_type).copied().unwrap_or(0);
            let bucket = resolve_bucket(bonus_type, &items, amp_delta);
            modifier_sum = modifier_sum.saturating_add(bucket.net);
            buckets.insert(bonus_type, bucket);
        }

        Self {
            channel,
            base_value,
            buckets,
            total: base_value.saturating_add(modifier_sum),
        }
    }

    /// Net contribution of a specific [`BonusType`] (`0` if absent).
    pub fn bucket_net(&self, bonus_type: BonusType) -> i32 {
        self.buckets
            .get(&bonus_type)
            .map(|bucket| bucket.net)
            .unwrap_or(0)
    }

    /// Resolved 3-way Natural Armor breakdown on this channel:
    /// `(base_max, increase_sum, enhancement_max, total)`.
    pub fn natural_armor_breakdown(&self) -> NaturalArmorBreakdown {
        let base = self.bucket_net(BonusType::NaturalArmorBase);
        let increase = self.bucket_net(BonusType::NaturalArmorIncrease);
        let enhancement = self.bucket_net(BonusType::NaturalArmorEnhancement);
        NaturalArmorBreakdown {
            base,
            increase,
            enhancement,
            total: base.saturating_add(increase).saturating_add(enhancement),
        }
    }

    /// Recompute channel total excluding every [`BonusType`] in `excluded`
    /// (e.g., Touch AC excludes `Armor`, `Shield`, and all 3 Natural Armor kinds).
    pub fn total_excluding(&self, excluded: &[BonusType]) -> i32 {
        let mut sum = self.base_value;
        for (&bonus_type, bucket) in &self.buckets {
            if !excluded.contains(&bonus_type) {
                sum = sum.saturating_add(bucket.net);
            }
        }
        sum
    }

    /// Touch AC projection of an AC channel: excludes `Armor`, `Shield`,
    /// `NaturalArmorBase`, `NaturalArmorIncrease`, and `NaturalArmorEnhancement` together.
    pub fn touch_ac_total(&self) -> i32 {
        let mut sum = self.base_value;
        for (&bonus_type, bucket) in &self.buckets {
            if !bonus_type.is_excluded_from_touch_ac() {
                sum = sum.saturating_add(bucket.net);
            }
        }
        sum
    }
}

/// Breakdown of 3-way Natural Armor on an Armor Class channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct NaturalArmorBreakdown {
    pub base: i32,
    pub increase: i32,
    pub enhancement: i32,
    pub total: i32,
}

/// Complete Armor Class projection derived from `combat.ac` and dexterity/uncanny-dodge state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct AcProjection {
    pub total: i32,
    pub touch: i32,
    pub flat_footed: i32,
    pub natural_armor: NaturalArmorBreakdown,
}

impl AcProjection {
    /// Project Total, Touch, and Flat-Footed AC from an evaluated AC [`ChannelSnapshot`].
    ///
    /// `dex_or_primary_ac_bonus` is the primary ability contribution to AC (e.g., capped DEX or
    /// *Nature's Whispers* CHA); positive portions are lost when flat-footed unless
    /// `retains_dex_when_flat_footed` is true (e.g., *Uncanny Dodge*).
    pub fn from_ac_snapshot(
        ac: &ChannelSnapshot,
        dex_or_primary_ac_bonus: i32,
        retains_dex_when_flat_footed: bool,
    ) -> Self {
        let touch = ac.touch_ac_total();
        let dodge_loss = if retains_dex_when_flat_footed {
            0
        } else {
            ac.buckets
                .get(&BonusType::Dodge)
                .map(|b| b.effective_positive)
                .unwrap_or(0)
        };
        let dex_loss = if retains_dex_when_flat_footed {
            0
        } else {
            dex_or_primary_ac_bonus.max(0)
        };
        let flat_footed = ac.total.saturating_sub(dodge_loss).saturating_sub(dex_loss);
        Self {
            total: ac.total,
            touch,
            flat_footed,
            natural_armor: ac.natural_armor_breakdown(),
        }
    }
}

fn resolve_amplifier_deltas(
    channel: &ChannelId,
    amplifiers: &[AmplifyBonusType],
) -> BTreeMap<BonusType, i32> {
    let mut unkeyed: BTreeMap<BonusType, i32> = BTreeMap::new();
    let mut keyed: BTreeMap<(BonusType, String), i32> = BTreeMap::new();

    for amp in amplifiers {
        if !amp.applies_to_channel(channel) {
            continue;
        }
        match &amp.stack_key {
            Some(key) => {
                let entry = keyed.entry((amp.bonus_type, key.clone())).or_insert(0);
                if amp.delta > *entry {
                    *entry = amp.delta;
                }
            }
            None => {
                let entry = unkeyed.entry(amp.bonus_type).or_insert(0);
                *entry = entry.saturating_add(amp.delta);
            }
        }
    }

    let mut totals = unkeyed;
    for ((bonus_type, _), delta) in keyed {
        let entry = totals.entry(bonus_type).or_insert(0);
        *entry = entry.saturating_add(delta);
    }
    totals
}

fn resolve_bucket(
    bonus_type: BonusType,
    modifiers: &[&ChannelModifier],
    amp_delta: i32,
) -> ChannelBucket {
    let positive_winner = resolve_positive_winner(bonus_type, modifiers);
    let penalties = resolve_penalties(bonus_type, modifiers);

    // Fate's Favored invariant: strictly when W(B) > 0, eff_winner(B) = W(B) + delta.
    // Never triggers at W(B) == 0 and never softens penalties.
    let (amplification_applied, effective_positive) = if positive_winner > 0 {
        let eff = positive_winner.saturating_add(amp_delta).max(0);
        (eff.saturating_sub(positive_winner), eff)
    } else {
        (0, 0)
    };

    let contributors = modifiers.iter().map(|m| m.source_id.clone()).collect();
    ChannelBucket {
        positive_winner,
        amplification_applied,
        effective_positive,
        penalties,
        net: effective_positive.saturating_add(penalties),
        contributors,
    }
}

fn resolve_positive_winner(bonus_type: BonusType, modifiers: &[&ChannelModifier]) -> i32 {
    if bonus_type == BonusType::Penalty {
        return 0;
    }

    if bonus_type.always_stacks() {
        return modifiers
            .iter()
            .filter(|m| m.value > 0)
            .fold(0i32, |acc, m| acc.saturating_add(m.value));
    }

    if bonus_type.stacks_positives() {
        let mut unkeyed_sum = 0i32;
        let mut keyed_max: BTreeMap<&str, i32> = BTreeMap::new();
        for modifier in modifiers {
            if modifier.value <= 0 {
                continue;
            }
            match modifier.stack_key.as_deref() {
                Some(key) => {
                    let entry = keyed_max.entry(key).or_insert(0);
                    if modifier.value > *entry {
                        *entry = modifier.value;
                    }
                }
                None => {
                    unkeyed_sum = unkeyed_sum.saturating_add(modifier.value);
                }
            }
        }
        return keyed_max
            .values()
            .fold(unkeyed_sum, |acc, &v| acc.saturating_add(v));
    }

    modifiers
        .iter()
        .filter(|m| m.value > 0)
        .map(|m| m.value)
        .max()
        .unwrap_or(0)
}

fn resolve_penalties(bonus_type: BonusType, modifiers: &[&ChannelModifier]) -> i32 {
    if bonus_type.always_stacks() {
        return modifiers
            .iter()
            .filter(|m| m.value < 0)
            .fold(0i32, |acc, m| acc.saturating_add(m.value));
    }

    let mut unkeyed_sum = 0i32;
    let mut keyed_min: BTreeMap<&str, i32> = BTreeMap::new();
    for modifier in modifiers {
        if modifier.value >= 0 {
            continue;
        }
        match modifier.stack_key.as_deref() {
            Some(key) => {
                let entry = keyed_min.entry(key).or_insert(0);
                if modifier.value < *entry {
                    *entry = modifier.value;
                }
            }
            None => {
                unkeyed_sum = unkeyed_sum.saturating_add(modifier.value);
            }
        }
    }
    keyed_min
        .values()
        .fold(unkeyed_sum, |acc, &v| acc.saturating_add(v))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_way_natural_armor_stacks_correctly_and_touch_ac_excludes_all_three() {
        let modifiers = vec![
            ChannelModifier::new("armor:breastplate", "Breastplate", BonusType::Armor, 6),
            ChannelModifier::new("shield:heavy", "Heavy Shield", BonusType::Shield, 2),
            ChannelModifier::new("ability:dex", "Dexterity", BonusType::Untyped, 2),
            ChannelModifier::new("ring:prot", "Ring of Protection", BonusType::Deflection, 1),
            ChannelModifier::new("feat:dodge", "Dodge", BonusType::Dodge, 1),
            ChannelModifier::new("spell:haste", "Haste", BonusType::Dodge, 1),
            ChannelModifier::new(
                "race:lizardfolk",
                "Racial Natural Armor",
                BonusType::NaturalArmorBase,
                2,
            ),
            ChannelModifier::new("poly:bear", "Beast Shape", BonusType::NaturalArmorBase, 5),
            ChannelModifier::new(
                "class:dd1",
                "Dragon Disciple +1",
                BonusType::NaturalArmorIncrease,
                1,
            ),
            ChannelModifier::new(
                "class:dd4",
                "Dragon Disciple +2",
                BonusType::NaturalArmorIncrease,
                2,
            ),
            ChannelModifier::new(
                "amulet:na2",
                "Amulet of Natural Armor +2",
                BonusType::NaturalArmorEnhancement,
                2,
            ),
            ChannelModifier::new(
                "spell:barkskin",
                "Barkskin +3",
                BonusType::NaturalArmorEnhancement,
                3,
            ),
        ];

        let snap = ChannelSnapshot::evaluate(ChannelId::new("combat.ac"), 10, &modifiers, &[]);
        let na = snap.natural_armor_breakdown();
        assert_eq!(na.base, 5);
        assert_eq!(na.increase, 3);
        assert_eq!(na.enhancement, 3);
        assert_eq!(na.total, 11);

        // Total AC = 10 + 6 (armor) + 2 (shield) + 2 (dex) + 1 (deflection) + 2 (dodge) + 11 (NA) = 34
        assert_eq!(snap.total, 34);

        // Touch AC excludes armor (6), shield (2), and all 3 NA types (11): 10 + 2 + 1 + 2 = 15
        let ac = AcProjection::from_ac_snapshot(&snap, 2, false);
        assert_eq!(ac.total, 34);
        assert_eq!(ac.touch, 15);
        // Flat-footed drops Dex (+2) and Dodge (+2): 34 - 4 = 30
        assert_eq!(ac.flat_footed, 30);

        // With Uncanny Dodge, flat-footed retains Dex and Dodge
        let ac_uncanny = AcProjection::from_ac_snapshot(&snap, 2, true);
        assert_eq!(ac_uncanny.flat_footed, 34);
    }

    #[test]
    fn trait_bonus_does_not_stack_and_fates_favored_enforces_strict_positive_winner_guard() {
        let fates = vec![AmplifyBonusType::fates_favored()];
        let save = ChannelId::new("save.fort");

        // 1. Trait bonuses take max (non-stacking)
        let traits = vec![
            ChannelModifier::new("trait:a", "Trait A", BonusType::Trait, 1),
            ChannelModifier::new("trait:b", "Trait B", BonusType::Trait, 2),
        ];
        let trait_snap = ChannelSnapshot::evaluate(save.clone(), 3, &traits, &fates);
        assert_eq!(trait_snap.bucket_net(BonusType::Trait), 2);
        assert_eq!(trait_snap.total, 5);

        // 2. W(Luck) == 0 (no luck modifier): Fate's Favored must NOT trigger
        let zero_luck = ChannelSnapshot::evaluate(save.clone(), 3, &[], &fates);
        assert_eq!(zero_luck.total, 3);

        // 3. Explicit +0 luck modifier: W(Luck) == 0 -> must NOT trigger
        let explicit_zero = ChannelSnapshot::evaluate(
            save.clone(),
            3,
            &[ChannelModifier::new(
                "luck:zero",
                "Zero",
                BonusType::Luck,
                0,
            )],
            &fates,
        );
        assert_eq!(explicit_zero.total, 3);
        assert_eq!(explicit_zero.bucket_net(BonusType::Luck), 0);

        // 4. Luck penalty only (-1 from enemy Prayer): must NOT soften penalty!
        let penalty_only = ChannelSnapshot::evaluate(
            save.clone(),
            3,
            &[ChannelModifier::new(
                "spell:prayer_foe",
                "Enemy Prayer",
                BonusType::Luck,
                -1,
            )],
            &fates,
        );
        assert_eq!(penalty_only.bucket_net(BonusType::Luck), -1);
        assert_eq!(penalty_only.total, 2);

        // 5. Competing positive luck bonuses (+1 Luckstone, +3 Divine Favor):
        // W(Luck) = 3 > 0 => eff_winner(Luck) = 3 + 1 = 4 (amplifies winner once!)
        let positive_luck = ChannelSnapshot::evaluate(
            save.clone(),
            3,
            &[
                ChannelModifier::new("item:luckstone", "Luckstone", BonusType::Luck, 1),
                ChannelModifier::new("spell:divine_favor", "Divine Favor", BonusType::Luck, 3),
            ],
            &fates,
        );
        assert_eq!(positive_luck.bucket_net(BonusType::Luck), 4);
        assert_eq!(positive_luck.total, 7);

        // 6. Positive luck bonus (+1) AND luck penalty (-2) simultaneously:
        // W(Luck) = 1 > 0 -> eff_positive = 2; penalty = -2 (not softened) -> net = 0
        let mixed_luck = ChannelSnapshot::evaluate(
            save,
            3,
            &[
                ChannelModifier::new("item:luckstone", "Luckstone", BonusType::Luck, 1),
                ChannelModifier::new("curse:ill_omen", "Luck Penalty", BonusType::Luck, -2),
            ],
            &fates,
        );
        let luck_bucket = match mixed_luck.buckets.get(&BonusType::Luck) {
            Some(b) => b,
            None => panic!("expected Luck bucket"),
        };
        assert_eq!(luck_bucket.positive_winner, 1);
        assert_eq!(luck_bucket.amplification_applied, 1);
        assert_eq!(luck_bucket.effective_positive, 2);
        assert_eq!(luck_bucket.penalties, -2);
        assert_eq!(luck_bucket.net, 0);
        assert_eq!(mixed_luck.total, 3);
    }
}
