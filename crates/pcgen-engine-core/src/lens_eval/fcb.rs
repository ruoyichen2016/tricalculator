//! Keyed fractional Favored Class Bonus (FCB) evaluator.
//!
//! Accumulates exact [`Rational`] FCB slopes (`+1`, `+1/2`, `+1/3`, `+1/4`, `+1/6`,
//! or custom fractions) strictly keyed by `(ClassFamilyId, FcbOptionId)` and applies
//! `.floor()` independently per key before emitting channel or `DecisionSlot` budget
//! grants — guaranteeing that `3 * (+1/6 Rogue Talent) + 3 * (+1/6 Slayer Talent)`
//! yields `0 + 0 = 0`, never `1`.

use pcgen_core::coords::{ChannelId, ClassFamilyId, FcbOptionId, SlotPath};
use pcgen_core::rational::Rational;
use pcgen_core::rule_lens::FavoredClassLens;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Composite accumulator key isolating FCB fractional progress strictly per
/// `(ClassFamilyId, FcbOptionId)` pair.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct FcbKey {
    pub class_family: ClassFamilyId,
    pub option_id: FcbOptionId,
}

impl FcbKey {
    pub fn new(class_family: impl Into<ClassFamilyId>, option_id: impl Into<FcbOptionId>) -> Self {
        Self {
            class_family: class_family.into(),
            option_id: option_id.into(),
        }
    }
}

/// Destination fed by the floored integer grant of an FCB key.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "target", rename_all = "snake_case")]
pub enum FcbTarget {
    /// Emits floored grant into a `StatDAG` channel (e.g. `vitality.hp`, `pool.ki`).
    Channel(ChannelId),
    /// Emits floored grant into a `DecisionSlot` budget (e.g. `features.rogue.talents`).
    DecisionBudget(SlotPath),
}

/// Canonical tabletop FCB rational slope constructors.
pub struct FcbSlopes;

impl FcbSlopes {
    pub fn one() -> Rational {
        Rational::ONE
    }

    pub fn half() -> Rational {
        fixed_rational(1, 2)
    }

    pub fn third() -> Rational {
        fixed_rational(1, 3)
    }

    pub fn quarter() -> Rational {
        fixed_rational(1, 4)
    }

    pub fn sixth() -> Rational {
        fixed_rational(1, 6)
    }
}

/// One per-level favored class bonus selection made during character advancement.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FcbSelection {
    pub level: u32,
    pub class_family: ClassFamilyId,
    pub option_id: FcbOptionId,
    pub slope: Rational,
    pub target: Option<FcbTarget>,
}

impl FcbSelection {
    pub fn new(
        level: u32,
        class_family: impl Into<ClassFamilyId>,
        option_id: impl Into<FcbOptionId>,
        slope: Rational,
        target: Option<FcbTarget>,
    ) -> Self {
        Self {
            level,
            class_family: class_family.into(),
            option_id: option_id.into(),
            slope,
            target,
        }
    }
}

/// Per-key fractional FCB summary after applying `.floor()` strictly to that key.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FcbKeySummary {
    pub key: FcbKey,
    pub exact_total: Rational,
    pub granted: i64,
    pub remainder: Rational,
    pub selections_count: u32,
    pub target: Option<FcbTarget>,
}

/// Diagnostic emitted when favored class configuration violates the active [`FavoredClassLens`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FcbDiagnostic {
    /// PF1 favored class bonuses were supplied while `FavoredClassLens::Dnd35XpPenalty` is active.
    DisallowedUnderDnd35Lens { selection_count: usize },
    /// More distinct favored classes were declared than permitted by `allowed_count`.
    ExceedsAllowedFavoredClasses {
        allowed_count: u8,
        declared_count: usize,
    },
    /// Selection at `level` targeted a class not in the active favored class set.
    NonFavoredClassSelection {
        level: u32,
        class_family: ClassFamilyId,
    },
    /// Selection at `level` carried a non-positive FCB slope.
    NonPositiveSlope { level: u32, key: FcbKey },
}

/// Complete keyed FCB evaluation result.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct FcbEvalResult {
    #[serde(with = "fcb_by_key_serde")]
    pub by_key: BTreeMap<FcbKey, FcbKeySummary>,
    pub channel_grants: BTreeMap<ChannelId, i64>,
    pub decision_budget_grants: BTreeMap<SlotPath, i64>,
    pub diagnostics: Vec<FcbDiagnostic>,
}

mod fcb_by_key_serde {
    use super::{FcbKey, FcbKeySummary};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::collections::BTreeMap;

    pub fn serialize<S>(
        by_key: &BTreeMap<FcbKey, FcbKeySummary>,
        serializer: S,
    ) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let entries: Vec<&FcbKeySummary> = by_key.values().collect();
        entries.serialize(serializer)
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<BTreeMap<FcbKey, FcbKeySummary>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let entries = Vec::<FcbKeySummary>::deserialize(deserializer)?;
        Ok(entries
            .into_iter()
            .map(|summary| (summary.key.clone(), summary))
            .collect())
    }
}

impl FcbEvalResult {
    /// Total integer grants across all keys (sum of per-key floored grants).
    pub fn total_granted_across_keys(&self) -> i64 {
        self.by_key
            .values()
            .fold(0i64, |acc, summary| acc.saturating_add(summary.granted))
    }

    /// Look up the floored integer grant for a specific `(ClassFamilyId, FcbOptionId)` key.
    pub fn granted_for(&self, class_family: &str, option_id: &str) -> i64 {
        let key = FcbKey::new(class_family, option_id);
        self.by_key.get(&key).map_or(0, |s| s.granted)
    }
}

/// Evaluate favored class bonus selections under `lens` and `designated_favored_classes`.
pub fn evaluate_fcbs(
    lens: FavoredClassLens,
    designated_favored_classes: &[ClassFamilyId],
    selections: &[FcbSelection],
) -> FcbEvalResult {
    let mut result = FcbEvalResult::default();

    let allowed_count = match lens {
        FavoredClassLens::Dnd35XpPenalty => {
            if !selections.is_empty() {
                result
                    .diagnostics
                    .push(FcbDiagnostic::DisallowedUnderDnd35Lens {
                        selection_count: selections.len(),
                    });
            }
            return result;
        }
        FavoredClassLens::Pf1Bonus { allowed_count } => allowed_count,
    };

    let active_favored = resolve_active_favored_classes(
        designated_favored_classes,
        allowed_count,
        &mut result.diagnostics,
    );

    let mut raw_totals: BTreeMap<FcbKey, (Rational, u32, Option<FcbTarget>)> = BTreeMap::new();
    for sel in selections {
        let key = FcbKey::new(sel.class_family.clone(), sel.option_id.clone());
        if !active_favored.contains(&sel.class_family) {
            result
                .diagnostics
                .push(FcbDiagnostic::NonFavoredClassSelection {
                    level: sel.level,
                    class_family: sel.class_family.clone(),
                });
            continue;
        }
        if sel.slope <= Rational::ZERO {
            result.diagnostics.push(FcbDiagnostic::NonPositiveSlope {
                level: sel.level,
                key,
            });
            continue;
        }

        raw_totals
            .entry(key)
            .and_modify(|(sum, count, target)| {
                *sum = checked_add_or_keep(*sum, sel.slope);
                *count = count.saturating_add(1);
                if target.is_none() && sel.target.is_some() {
                    *target = sel.target.clone();
                }
            })
            .or_insert_with(|| (sel.slope, 1, sel.target.clone()));
    }

    for (key, (exact_total, selections_count, target)) in raw_totals {
        let granted = exact_total.floor();
        let remainder = checked_sub_or_zero(exact_total, Rational::from_integer(granted));
        if granted > 0 {
            if let Some(dest) = &target {
                match dest {
                    FcbTarget::Channel(ch) => {
                        let entry = result.channel_grants.entry(ch.clone()).or_insert(0);
                        *entry = entry.saturating_add(granted);
                    }
                    FcbTarget::DecisionBudget(path) => {
                        let entry = result
                            .decision_budget_grants
                            .entry(path.clone())
                            .or_insert(0);
                        *entry = entry.saturating_add(granted);
                    }
                }
            }
        }
        result.by_key.insert(
            key.clone(),
            FcbKeySummary {
                key,
                exact_total,
                granted,
                remainder,
                selections_count,
                target,
            },
        );
    }

    result
}

/// Direct keyed fractional FCB accumulator applying `.floor()` independently per
/// `(ClassFamilyId, FcbOptionId)` key.
pub fn accumulate_keyed_fcbs(
    entries: &[(ClassFamilyId, FcbOptionId, Rational)],
) -> BTreeMap<FcbKey, FcbKeySummary> {
    let mut totals: BTreeMap<FcbKey, (Rational, u32)> = BTreeMap::new();
    for (class_family, option_id, slope) in entries {
        if *slope <= Rational::ZERO {
            continue;
        }
        let key = FcbKey::new(class_family.clone(), option_id.clone());
        totals
            .entry(key)
            .and_modify(|(sum, count)| {
                *sum = checked_add_or_keep(*sum, *slope);
                *count = count.saturating_add(1);
            })
            .or_insert((*slope, 1));
    }

    totals
        .into_iter()
        .map(|(key, (exact_total, selections_count))| {
            let granted = exact_total.floor();
            let remainder = checked_sub_or_zero(exact_total, Rational::from_integer(granted));
            (
                key.clone(),
                FcbKeySummary {
                    key,
                    exact_total,
                    granted,
                    remainder,
                    selections_count,
                    target: None,
                },
            )
        })
        .collect()
}

fn resolve_active_favored_classes(
    designated: &[ClassFamilyId],
    allowed_count: u8,
    diagnostics: &mut Vec<FcbDiagnostic>,
) -> BTreeSet<ClassFamilyId> {
    let mut unique_ordered = Vec::new();
    for class_id in designated {
        if !unique_ordered.contains(class_id) {
            unique_ordered.push(class_id.clone());
        }
    }
    if unique_ordered.len() > usize::from(allowed_count) {
        diagnostics.push(FcbDiagnostic::ExceedsAllowedFavoredClasses {
            allowed_count,
            declared_count: unique_ordered.len(),
        });
    }
    unique_ordered
        .into_iter()
        .take(usize::from(allowed_count))
        .collect()
}

fn fixed_rational(numerator: i64, denominator: i64) -> Rational {
    match Rational::new(numerator, denominator) {
        Ok(value) => value,
        Err(_) => Rational::ZERO,
    }
}

fn checked_add_or_keep(a: Rational, b: Rational) -> Rational {
    match a.checked_add(b) {
        Some(sum) => sum,
        None => a,
    }
}

fn checked_sub_or_zero(a: Rational, b: Rational) -> Rational {
    match a.checked_sub(b) {
        Some(diff) => diff,
        None => Rational::ZERO,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rogue_and_slayer_one_sixth_talents_never_cross_pool() {
        // Half-Elf Multitalented (allowed_count = 2) with 3x (+1/6 Rogue Talent) + 3x (+1/6 Slayer Talent).
        // Even if both target the same DecisionBudget path or separate paths, per-key flooring yields 0 + 0 = 0!
        let shared_budget = SlotPath::new("features.bonus_talents");
        let selections = vec![
            FcbSelection::new(
                1,
                "rogue",
                "rogue_talent",
                FcbSlopes::sixth(),
                Some(FcbTarget::DecisionBudget(shared_budget.clone())),
            ),
            FcbSelection::new(
                2,
                "rogue",
                "rogue_talent",
                FcbSlopes::sixth(),
                Some(FcbTarget::DecisionBudget(shared_budget.clone())),
            ),
            FcbSelection::new(
                3,
                "rogue",
                "rogue_talent",
                FcbSlopes::sixth(),
                Some(FcbTarget::DecisionBudget(shared_budget.clone())),
            ),
            FcbSelection::new(
                4,
                "slayer",
                "slayer_talent",
                FcbSlopes::sixth(),
                Some(FcbTarget::DecisionBudget(shared_budget.clone())),
            ),
            FcbSelection::new(
                5,
                "slayer",
                "slayer_talent",
                FcbSlopes::sixth(),
                Some(FcbTarget::DecisionBudget(shared_budget.clone())),
            ),
            FcbSelection::new(
                6,
                "slayer",
                "slayer_talent",
                FcbSlopes::sixth(),
                Some(FcbTarget::DecisionBudget(shared_budget.clone())),
            ),
        ];

        let res = evaluate_fcbs(
            FavoredClassLens::Pf1Bonus { allowed_count: 2 },
            &[ClassFamilyId::new("rogue"), ClassFamilyId::new("slayer")],
            &selections,
        );

        assert!(res.diagnostics.is_empty());
        assert_eq!(res.granted_for("rogue", "rogue_talent"), 0);
        assert_eq!(res.granted_for("slayer", "slayer_talent"), 0);
        assert_eq!(res.total_granted_across_keys(), 0);
        assert!(res.decision_budget_grants.is_empty());

        let rogue_key = FcbKey::new("rogue", "rogue_talent");
        let rogue_summary = match res.by_key.get(&rogue_key) {
            Some(s) => s,
            None => panic!("expected rogue FCB summary"),
        };
        assert_eq!(rogue_summary.exact_total, FcbSlopes::half());
        assert_eq!(rogue_summary.remainder, FcbSlopes::half());

        // Even with identical option_id ("talent") across different ClassFamilyIds, keys stay strictly isolated!
        let same_option = accumulate_keyed_fcbs(&[
            (
                ClassFamilyId::new("rogue"),
                FcbOptionId::new("talent"),
                FcbSlopes::sixth(),
            ),
            (
                ClassFamilyId::new("rogue"),
                FcbOptionId::new("talent"),
                FcbSlopes::sixth(),
            ),
            (
                ClassFamilyId::new("rogue"),
                FcbOptionId::new("talent"),
                FcbSlopes::sixth(),
            ),
            (
                ClassFamilyId::new("slayer"),
                FcbOptionId::new("talent"),
                FcbSlopes::sixth(),
            ),
            (
                ClassFamilyId::new("slayer"),
                FcbOptionId::new("talent"),
                FcbSlopes::sixth(),
            ),
            (
                ClassFamilyId::new("slayer"),
                FcbOptionId::new("talent"),
                FcbSlopes::sixth(),
            ),
        ]);
        let sum_granted: i64 = same_option.values().map(|s| s.granted).sum();
        assert_eq!(sum_granted, 0);
    }

    #[test]
    fn all_standard_slopes_floor_accurately_and_emit_targets() {
        let hp_ch = ChannelId::new("vitality.hp");
        let ki_ch = ChannelId::new("pool.ki");
        let arcana_slot = SlotPath::new("features.magus.arcana");

        let mut selections = vec![
            FcbSelection::new(
                1,
                "magus",
                "hp",
                FcbSlopes::one(),
                Some(FcbTarget::Channel(hp_ch.clone())),
            ),
            FcbSelection::new(
                2,
                "magus",
                "arcane_pool",
                FcbSlopes::quarter(),
                Some(FcbTarget::Channel(ki_ch.clone())),
            ),
            FcbSelection::new(
                3,
                "magus",
                "arcane_pool",
                FcbSlopes::quarter(),
                Some(FcbTarget::Channel(ki_ch.clone())),
            ),
            FcbSelection::new(
                4,
                "magus",
                "arcane_pool",
                FcbSlopes::quarter(),
                Some(FcbTarget::Channel(ki_ch.clone())),
            ),
            FcbSelection::new(
                5,
                "magus",
                "arcane_pool",
                FcbSlopes::quarter(),
                Some(FcbTarget::Channel(ki_ch.clone())),
            ),
        ];
        // 6 selections of +1/6 Magus Arcana => exactly 1 bonus Arcana
        for lvl in 6..=11u32 {
            selections.push(FcbSelection::new(
                lvl,
                "magus",
                "magus_arcana",
                FcbSlopes::sixth(),
                Some(FcbTarget::DecisionBudget(arcana_slot.clone())),
            ));
        }

        let res = evaluate_fcbs(
            FavoredClassLens::Pf1Bonus { allowed_count: 1 },
            &[ClassFamilyId::new("magus")],
            &selections,
        );
        assert!(res.diagnostics.is_empty());
        assert_eq!(res.channel_grants.get(&hp_ch), Some(&1));
        assert_eq!(res.channel_grants.get(&ki_ch), Some(&1));
        assert_eq!(res.decision_budget_grants.get(&arcana_slot), Some(&1));

        // 1/2 and 1/3 slopes verified via direct accumulator
        let direct = accumulate_keyed_fcbs(&[
            (
                ClassFamilyId::new("alchemist"),
                FcbOptionId::new("bomb_damage"),
                FcbSlopes::half(),
            ),
            (
                ClassFamilyId::new("alchemist"),
                FcbOptionId::new("bomb_damage"),
                FcbSlopes::half(),
            ),
            (
                ClassFamilyId::new("alchemist"),
                FcbOptionId::new("bomb_damage"),
                FcbSlopes::half(),
            ),
            (
                ClassFamilyId::new("monk"),
                FcbOptionId::new("ki_point"),
                FcbSlopes::third(),
            ),
            (
                ClassFamilyId::new("monk"),
                FcbOptionId::new("ki_point"),
                FcbSlopes::third(),
            ),
            (
                ClassFamilyId::new("monk"),
                FcbOptionId::new("ki_point"),
                FcbSlopes::third(),
            ),
        ]);
        let bomb_key = FcbKey::new("alchemist", "bomb_damage");
        let ki_key = FcbKey::new("monk", "ki_point");
        assert_eq!(direct.get(&bomb_key).map(|s| s.granted), Some(1));
        assert_eq!(
            direct.get(&bomb_key).map(|s| s.remainder),
            Some(FcbSlopes::half())
        );
        assert_eq!(direct.get(&ki_key).map(|s| s.granted), Some(1));
        assert_eq!(
            direct.get(&ki_key).map(|s| s.remainder),
            Some(Rational::ZERO)
        );
    }

    #[test]
    fn enforces_dnd35_lens_suppression_and_allowed_favored_class_cap() {
        let sel = vec![FcbSelection::new(
            1,
            "fighter",
            "hp",
            FcbSlopes::one(),
            None,
        )];
        let dnd35 = evaluate_fcbs(
            FavoredClassLens::Dnd35XpPenalty,
            &[ClassFamilyId::new("fighter")],
            &sel,
        );
        assert_eq!(dnd35.total_granted_across_keys(), 0);
        assert_eq!(
            dnd35.diagnostics,
            vec![FcbDiagnostic::DisallowedUnderDnd35Lens { selection_count: 1 }]
        );

        // Standard PF1 allows 1 favored class: declaring 2 flags ExceedsAllowedFavoredClasses
        // and rejects selections on the 2nd class.
        let multi_sel = vec![
            FcbSelection::new(1, "fighter", "hp", FcbSlopes::one(), None),
            FcbSelection::new(2, "wizard", "hp", FcbSlopes::one(), None),
        ];
        let capped = evaluate_fcbs(
            FavoredClassLens::Pf1Bonus { allowed_count: 1 },
            &[ClassFamilyId::new("fighter"), ClassFamilyId::new("wizard")],
            &multi_sel,
        );
        assert_eq!(capped.granted_for("fighter", "hp"), 1);
        assert_eq!(capped.granted_for("wizard", "hp"), 0);
        assert_eq!(capped.diagnostics.len(), 2);

        // JSON round-trip of FcbEvalResult with struct-keyed BTreeMap succeeds cleanly
        let encoded = match serde_json::to_string(&capped) {
            Ok(json) => json,
            Err(err) => panic!("FcbEvalResult serialize failed: {err}"),
        };
        let decoded: FcbEvalResult = match serde_json::from_str(&encoded) {
            Ok(val) => val,
            Err(err) => panic!("FcbEvalResult deserialize failed: {err}"),
        };
        assert_eq!(decoded, capped);
    }
}
