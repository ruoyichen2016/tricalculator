//! Edition-invariant abstract value space (`U`) primitives.
//!
//! Captures symbolic progression grades, two-component maneuver modifiers,
//! additive d20 multipliers, critical threat profiles, orthogonal Empower/Maximize
//! dice math, two-floor metamagic equations, Boolean DR bypass closures, 3-way
//! natural armor kinds, and HD-capped/uncapped scaling track evaluation.

use crate::rational::Rational;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

fn fixed_rational(numerator: i64, denominator: i64) -> Rational {
    match Rational::new(numerator, denominator) {
        Ok(value) => value,
        Err(_) => Rational::ZERO,
    }
}

/// Symbolic Base Attack Bonus progression grade.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum BabGrade {
    #[default]
    Poor,
    Medium,
    Full,
}

impl BabGrade {
    /// Exact fractional BAB gained per level in this grade (`1/2`, `3/4`, or `1`).
    pub fn rate_per_level(self) -> Rational {
        match self {
            Self::Poor => fixed_rational(1, 2),
            Self::Medium => fixed_rational(3, 4),
            Self::Full => Rational::ONE,
        }
    }

    /// Standard single-class tabular BAB for `level` levels in this grade.
    pub const fn tabular_bonus(self, level: u32) -> i32 {
        let lvl = level as i32;
        match self {
            Self::Poor => lvl / 2,
            Self::Medium => (lvl * 3) / 4,
            Self::Full => lvl,
        }
    }
}

/// Symbolic saving throw progression grade.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum SaveGrade {
    #[default]
    Poor,
    Good,
}

impl SaveGrade {
    /// Exact fractional save gained per level in this grade (`1/3` or `1/2`).
    pub fn rate_per_level(self) -> Rational {
        match self {
            Self::Poor => fixed_rational(1, 3),
            Self::Good => fixed_rational(1, 2),
        }
    }

    /// Startup bonus for fractional save aggregation given container kind and
    /// whether prestige classes use reduced startup (PF1 PrC table).
    pub fn startup_bonus(self, container: ContainerKind, reduced_prc_startup: bool) -> Rational {
        if reduced_prc_startup && container == ContainerKind::PrestigeClass {
            match self {
                Self::Good => fixed_rational(1, 2),
                Self::Poor => fixed_rational(1, 3),
            }
        } else {
            match self {
                Self::Good => Rational::from_integer(2),
                Self::Poor => Rational::ZERO,
            }
        }
    }

    /// Tabular single-class base save for `level` levels.
    pub const fn tabular_bonus(
        self,
        level: u32,
        container: ContainerKind,
        reduced_prc_startup: bool,
    ) -> i32 {
        if level == 0 {
            return 0;
        }
        let lvl = level as i32;
        if reduced_prc_startup && matches!(container, ContainerKind::PrestigeClass) {
            match self {
                Self::Good => (lvl + 1) / 2,
                Self::Poor => (lvl + 1) / 3,
            }
        } else {
            match self {
                Self::Good => 2 + lvl / 2,
                Self::Poor => lvl / 3,
            }
        }
    }
}

/// Structural class/HD container category.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum ContainerKind {
    #[default]
    BaseClass,
    PrestigeClass,
    RacialHd,
}

/// Two-component combat maneuver modifier separating edition-scaled maneuver
/// grades (e.g. `+4` per grade in 3.5e vs `+2` per grade in PF1 Improved/Greater feats)
/// from flat bonuses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct ManeuverMod {
    pub grades: i32,
    pub flat: i32,
}

impl ManeuverMod {
    pub const ZERO: Self = Self { grades: 0, flat: 0 };

    pub const fn new(grades: i32, flat: i32) -> Self {
        Self { grades, flat }
    }

    pub const fn combine(self, other: Self) -> Self {
        Self {
            grades: self.grades.saturating_add(other.grades),
            flat: self.flat.saturating_add(other.flat),
        }
    }

    /// Project to a concrete integer bonus with an explicit per-grade step.
    pub const fn resolve_with_grade_step(self, per_grade: i32) -> i32 {
        self.grades
            .saturating_mul(per_grade)
            .saturating_add(self.flat)
    }

    /// Project under 3.5e maneuver feat scaling (`+4` per grade + `flat`).
    pub const fn resolve_35(self) -> i32 {
        self.resolve_with_grade_step(4)
    }

    /// Project under PF1 CMB/CMD feat scaling (`+2` per grade + `flat`).
    pub const fn resolve_pf1(self) -> i32 {
        self.resolve_with_grade_step(2)
    }
}

/// Additive d20 multiplier satisfying `1 + sum(m_i - 1)`.
///
/// Under d20 rules, combining `x2` and `x2` yields `x3` (not `x4`), and
/// combining `x2` and `x3` yields `x4`. Values below `1` normalize to `x1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(from = "u32", into = "u32")]
pub struct D20Mult {
    pub(crate) multiplier: u32,
}

impl From<u32> for D20Mult {
    fn from(value: u32) -> Self {
        Self::new(value)
    }
}

impl From<D20Mult> for u32 {
    fn from(value: D20Mult) -> Self {
        value.factor()
    }
}

impl Default for D20Mult {
    fn default() -> Self {
        Self::ONE
    }
}

impl D20Mult {
    pub const ONE: Self = Self { multiplier: 1 };
    pub const DOUBLE: Self = Self { multiplier: 2 };
    pub const TRIPLE: Self = Self { multiplier: 3 };
    pub const QUADRUPLE: Self = Self { multiplier: 4 };

    pub const fn new(multiplier: u32) -> Self {
        if multiplier < 1 {
            Self::ONE
        } else {
            Self { multiplier }
        }
    }

    /// Effective integer multiplier (`>= 1`).
    pub const fn factor(self) -> u32 {
        if self.multiplier < 1 {
            1
        } else {
            self.multiplier
        }
    }

    /// Combine two d20 multipliers additively: `1 + (a - 1) + (b - 1)`.
    pub const fn combine(self, other: Self) -> Self {
        let extra = (self.factor() - 1).saturating_add(other.factor() - 1);
        Self {
            multiplier: 1u32.saturating_add(extra),
        }
    }

    /// Fold an arbitrary sequence of d20 multipliers using `1 + sum(m_i - 1)`.
    pub fn combine_all(multipliers: impl IntoIterator<Item = Self>) -> Self {
        multipliers
            .into_iter()
            .fold(Self::ONE, |acc, item| acc.combine(item))
    }

    /// Apply this multiplier to an integer base value.
    pub const fn apply(self, base: i32) -> i32 {
        let factor = self.factor();
        let clamped = if factor > i32::MAX as u32 {
            i32::MAX
        } else {
            factor as i32
        };
        base.saturating_mul(clamped)
    }
}

/// Edition-invariant critical threat profile separating base span, threat doublers,
/// and post-doubling flat threat expansions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CritProfile {
    /// Base critical threat span on a d20 (`1` = 20, `2` = 19-20, `3` = 18-20).
    pub base_span: u32,
    /// Number of threat-range doubling sources (e.g. *Keen*, *Improved Critical*).
    pub threat_doublers: u32,
    /// Flat threat expansion added *after* doubling (e.g. *Ki Critical* `+2`).
    pub post_double_flat: u32,
}

impl Default for CritProfile {
    fn default() -> Self {
        Self::NATURAL_20
    }
}

impl CritProfile {
    pub const NATURAL_20: Self = Self {
        base_span: 1,
        threat_doublers: 0,
        post_double_flat: 0,
    };

    pub const fn new(base_span: u32, threat_doublers: u32, post_double_flat: u32) -> Self {
        Self {
            base_span,
            threat_doublers,
            post_double_flat,
        }
    }

    /// Effective critical threat span clamped to `0..=20`.
    ///
    /// When `stack_doublers` is `false` (3.5e / PF1 RAW), at most one doubling
    /// applies (`x2`). When `true` (3.0e / additive house rule), `k` doublers
    /// combine via [`D20Mult`] as `1 + k` (`x2`, `x3`, ...).
    pub const fn effective_span(self, stack_doublers: bool) -> u32 {
        if self.base_span == 0 {
            return 0;
        }
        let mult = if self.threat_doublers == 0 {
            1
        } else if stack_doublers {
            1u32.saturating_add(self.threat_doublers)
        } else {
            2
        };
        let raw = self
            .base_span
            .saturating_mul(mult)
            .saturating_add(self.post_double_flat);
        if raw > 20 {
            20
        } else {
            raw
        }
    }

    /// Lowest natural d20 roll that threatens a critical hit, or `None` if `base_span == 0`.
    pub const fn min_threat_roll(self, stack_doublers: bool) -> Option<u32> {
        let span = self.effective_span(stack_doublers);
        if span == 0 {
            None
        } else {
            Some(21u32.saturating_sub(span))
        }
    }
}

/// Dice expression with an attached flat term (`count d sides + flat_attached`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct DiceTerm {
    pub count: u32,
    pub sides: u32,
    pub flat_attached: i32,
}

impl DiceTerm {
    pub const fn new(count: u32, sides: u32, flat_attached: i32) -> Self {
        Self {
            count,
            sides,
            flat_attached,
        }
    }

    pub const fn dice_only(count: u32, sides: u32) -> Self {
        Self {
            count,
            sides,
            flat_attached: 0,
        }
    }

    /// Minimum possible value (`count + flat_attached` when `sides >= 1`, else `flat_attached`).
    pub const fn min_total(self) -> i32 {
        let dice_min = if self.sides == 0 {
            0
        } else {
            self.count as i32
        };
        dice_min.saturating_add(self.flat_attached)
    }

    /// Maximum possible value (`count * sides + flat_attached`).
    pub const fn max_total(self) -> i32 {
        let dice_max = (self.count as i64).saturating_mul(self.sides as i64);
        let total = dice_max.saturating_add(self.flat_attached as i64);
        if total > i32::MAX as i64 {
            i32::MAX
        } else if total < i32::MIN as i64 {
            i32::MIN
        } else {
            total as i32
        }
    }

    /// Exact expected value: `count * (sides + 1) / 2 + flat_attached`.
    pub fn expected_value(self) -> Rational {
        if self.count == 0 || self.sides == 0 {
            return Rational::from_integer(i64::from(self.flat_attached));
        }
        let num = i64::from(self.count)
            .saturating_mul(i64::from(self.sides).saturating_add(1))
            .saturating_add(i64::from(self.flat_attached).saturating_mul(2));
        fixed_rational(num, 2)
    }

    /// Evaluate the orthogonal *Empower* + *Maximize* dice law:
    /// - Neither: `rolled_dice_sum + flat_attached`
    /// - Empower only: `(rolled_dice_sum + flat_attached) + floor((rolled_dice_sum + flat_attached) / 2)`
    /// - Maximize only: `count * sides + flat_attached`
    /// - Both Empower & Maximize: `(count * sides + flat_attached) + floor((rolled_dice_sum + flat_attached) / 2)`
    pub const fn resolve_empower_maximize(
        self,
        rolled_dice_sum: i32,
        empowered: bool,
        maximized: bool,
    ) -> i64 {
        let rolled_total = (rolled_dice_sum as i64).saturating_add(self.flat_attached as i64);
        let max_total = (self.count as i64)
            .saturating_mul(self.sides as i64)
            .saturating_add(self.flat_attached as i64);
        let empower_bonus = if empowered {
            rolled_total.div_euclid(2)
        } else {
            0
        };
        let base = if maximized { max_total } else { rolled_total };
        base.saturating_add(empower_bonus)
    }
}

/// One metamagic feat's cost adjustment subject to a per-feat floor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct MetamagicAdjustment {
    pub base_delta: i32,
    pub feat_reduction: i32,
    pub feat_floor: i32,
}

impl MetamagicAdjustment {
    pub const fn new(base_delta: i32, feat_reduction: i32, feat_floor: i32) -> Self {
        Self {
            base_delta,
            feat_reduction,
            feat_floor,
        }
    }

    /// Per-feat effective slot level delta: `max(feat_floor, base_delta - feat_reduction)`.
    pub const fn effective_delta(self) -> i32 {
        let reduced = self.base_delta.saturating_sub(self.feat_reduction);
        if reduced > self.feat_floor {
            reduced
        } else {
            self.feat_floor
        }
    }
}

/// Two-floor metamagic cost law combining per-feat floors (e.g. *Easy Metamagic*,
/// *Practical Metamagic*) with a spell-level floor (e.g. *Magical Lineage*,
/// *Wayang Spellhunter*):
/// `total_delta = max(spell_delta_floor, sum(max(feat_floor_i, base_i - red_i)) - spell_reduction)`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct TwoFloorMetamagic {
    pub adjustments: Vec<MetamagicAdjustment>,
    pub spell_reduction: i32,
    pub spell_delta_floor: i32,
}

impl TwoFloorMetamagic {
    pub fn new(
        adjustments: Vec<MetamagicAdjustment>,
        spell_reduction: i32,
        spell_delta_floor: i32,
    ) -> Self {
        Self {
            adjustments,
            spell_reduction,
            spell_delta_floor,
        }
    }

    /// Net metamagic slot delta after both floors are applied.
    pub fn total_delta(&self) -> i32 {
        let sum_feats: i32 = self
            .adjustments
            .iter()
            .fold(0i32, |acc, adj| acc.saturating_add(adj.effective_delta()));
        let reduced = sum_feats.saturating_sub(self.spell_reduction);
        if reduced > self.spell_delta_floor {
            reduced
        } else {
            self.spell_delta_floor
        }
    }

    /// Effective spell slot level (`max(0, base_spell_level + total_delta)`).
    pub fn effective_slot_level(&self, base_spell_level: i32) -> i32 {
        let level = base_spell_level.saturating_add(self.total_delta());
        if level < 0 {
            0
        } else {
            level
        }
    }
}

/// Boolean damage-reduction bypass formula (`All`, `Any`, `Atom`, `Untyped`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum BypassFormula {
    /// `DR/-` — never bypassed by weapon properties.
    #[default]
    Untyped,
    /// Single bypass atom (e.g. `"magic"`, `"silver"`, `"cold_iron"`, `"adamantine"`, `"good"`).
    Atom(String),
    /// Conjunction: every sub-formula must be satisfied (`Cold Iron AND Good`).
    All(Vec<BypassFormula>),
    /// Disjunction: any sub-formula suffices (`Bludgeoning OR Magic`).
    Any(Vec<BypassFormula>),
}

impl BypassFormula {
    pub fn atom(name: impl Into<String>) -> Self {
        Self::Atom(name.into().to_ascii_lowercase())
    }

    /// Evaluate whether `available_atoms` (normalized lowercase strings) bypasses this DR formula.
    pub fn is_bypassed_by(&self, available_atoms: &BTreeSet<String>) -> bool {
        match self {
            Self::Untyped => false,
            Self::Atom(atom) => {
                let normalized = atom.to_ascii_lowercase();
                available_atoms.contains(&normalized)
            }
            Self::All(items) => items
                .iter()
                .all(|item| item.is_bypassed_by(available_atoms)),
            Self::Any(items) => items
                .iter()
                .any(|item| item.is_bypassed_by(available_atoms)),
        }
    }
}

/// Three-way natural armor classification:
/// `total = max(Base) + sum(Increase) + max(Enhancement)` (all excluded from touch AC).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum NaturalArmorKind {
    /// Creature's base natural armor (`max` across sources, e.g. race / polymorph form).
    #[default]
    Base,
    /// Stacking natural armor increases (`sum` across sources, e.g. Dragon Disciple).
    Increase,
    /// Enhancement bonus to natural armor (`max` across sources, e.g. *Barkskin*, *Amulet*).
    Enhancement,
}

/// Resolve 3-way natural armor total:
/// `max(Base) + sum(Increase) + max(Enhancement)`.
pub fn resolve_natural_armor(entries: &[(NaturalArmorKind, i32)]) -> i32 {
    let mut base_max = 0i32;
    let mut increase_sum = 0i32;
    let mut enh_max = 0i32;

    for &(kind, value) in entries {
        match kind {
            NaturalArmorKind::Base => {
                if value > base_max {
                    base_max = value;
                }
            }
            NaturalArmorKind::Increase => {
                increase_sum = increase_sum.saturating_add(value);
            }
            NaturalArmorKind::Enhancement => {
                if value > enh_max {
                    enh_max = value;
                }
            }
        }
    }

    base_max
        .saturating_add(increase_sum)
        .saturating_add(enh_max)
}

/// Semantic scaling track formula supporting per-frame `max` coalescing,
/// HD-capped boosts (*Boon Companion*, *Magical Knack*), and uncapped bonuses
/// (*Orange Prism Ioun Stone*), while preserving `raw > character_hd`
/// (innate monster casters / *Ur-Priest*).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct ScalingTrackFormula {
    pub startup: Rational,
    pub per_frame_rate_cap: Option<Rational>,
    pub hd_capped_boost: Rational,
    pub uncapped_bonus: Rational,
}

impl ScalingTrackFormula {
    pub const fn new(
        startup: Rational,
        per_frame_rate_cap: Option<Rational>,
        hd_capped_boost: Rational,
        uncapped_bonus: Rational,
    ) -> Self {
        Self {
            startup,
            per_frame_rate_cap,
            hd_capped_boost,
            uncapped_bonus,
        }
    }

    /// Compute `raw = sum_t(max_{s in Frame[t]} rate_{t,s}) + startup`, optionally
    /// clamping each frame's coalesced contribution by `per_frame_rate_cap`.
    pub fn raw_level(&self, frame_rates: &[&[Rational]]) -> Rational {
        let mut total = self.startup;
        for frame in frame_rates {
            let mut frame_max = Rational::ZERO;
            for &rate in *frame {
                if rate > frame_max {
                    frame_max = rate;
                }
            }
            if let Some(cap) = self.per_frame_rate_cap {
                if frame_max > cap {
                    frame_max = cap;
                }
            }
            if let Some(next) = total.checked_add(frame_max) {
                total = next;
            }
        }
        total
    }

    /// Exact scaling track effective-level law:
    /// `eff_lvl = max(raw, min(character_hd, raw + hd_capped_boost)) + uncapped_bonus`.
    pub fn effective_level(
        raw: Rational,
        character_hd: Rational,
        hd_capped_boost: Rational,
        uncapped_bonus: Rational,
    ) -> Rational {
        let boosted = match raw.checked_add(hd_capped_boost) {
            Some(v) => v,
            None => raw,
        };
        let capped = if boosted < character_hd {
            boosted
        } else {
            character_hd
        };
        let base = if raw > capped { raw } else { capped };
        match base.checked_add(uncapped_bonus) {
            Some(v) => v,
            None => base,
        }
    }

    /// Evaluate `raw_level` followed by `effective_level` for a sequence of frames.
    pub fn evaluate(&self, frame_rates: &[&[Rational]], character_hd: Rational) -> Rational {
        let raw = self.raw_level(frame_rates);
        Self::effective_level(raw, character_hd, self.hd_capped_boost, self.uncapped_bonus)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rat(n: i64, d: i64) -> Rational {
        match Rational::new(n, d) {
            Ok(v) => v,
            Err(err) => panic!("invalid test rational {n}/{d}: {err}"),
        }
    }

    #[test]
    fn bab_and_save_grades_match_tabular_and_fractional_tables() {
        assert_eq!(BabGrade::Full.tabular_bonus(5), 5);
        assert_eq!(BabGrade::Medium.tabular_bonus(5), 3);
        assert_eq!(BabGrade::Poor.tabular_bonus(5), 2);
        assert_eq!(BabGrade::Medium.rate_per_level(), rat(3, 4));

        // Base class saves
        assert_eq!(
            SaveGrade::Good.tabular_bonus(1, ContainerKind::BaseClass, false),
            2
        );
        assert_eq!(
            SaveGrade::Poor.tabular_bonus(3, ContainerKind::BaseClass, false),
            1
        );

        // PF1 Prestige Class reduced startup saves: Good=(L+1)/2, Poor=(L+1)/3
        let good_pf1_prc: Vec<i32> = (1..=10)
            .map(|lvl| SaveGrade::Good.tabular_bonus(lvl, ContainerKind::PrestigeClass, true))
            .collect();
        assert_eq!(good_pf1_prc, vec![1, 1, 2, 2, 3, 3, 4, 4, 5, 5]);

        let poor_pf1_prc: Vec<i32> = (1..=10)
            .map(|lvl| SaveGrade::Poor.tabular_bonus(lvl, ContainerKind::PrestigeClass, true))
            .collect();
        assert_eq!(poor_pf1_prc, vec![0, 1, 1, 1, 2, 2, 2, 3, 3, 3]);
    }

    #[test]
    fn d20_mult_is_additive_commutative_monoid() {
        let x2 = D20Mult::DOUBLE;
        let x3 = D20Mult::TRIPLE;
        assert_eq!(x2.combine(x2).factor(), 3);
        assert_eq!(x2.combine(x3).factor(), 4);
        assert_eq!(x3.combine(x2).factor(), 4);
        assert_eq!(D20Mult::ONE.combine(x3).factor(), 3);
        assert_eq!(D20Mult::new(0).factor(), 1);
        assert_eq!(D20Mult::combine_all([x2, x2, x2]).factor(), 4);
        assert_eq!(x3.apply(7), 21);
    }

    #[test]
    fn crit_profile_respects_stacking_lens_and_post_double_flat() {
        // Scimitar (18-20 -> span 3) with Keen + Improved Critical
        let scimitar = CritProfile::new(3, 2, 0);
        // 3.5e / PF1 non-stacking: 3 * 2 = 6 -> 15-20
        assert_eq!(scimitar.effective_span(false), 6);
        assert_eq!(scimitar.min_threat_roll(false), Some(15));
        // 3.0e additive stacking: 3 * (1 + 2) = 9 -> 12-20
        assert_eq!(scimitar.effective_span(true), 9);
        assert_eq!(scimitar.min_threat_roll(true), Some(12));

        // Post-double flat (+2 Ki Critical): 3 * 2 + 2 = 8 -> 13-20
        let with_flat = CritProfile::new(3, 1, 2);
        assert_eq!(with_flat.effective_span(false), 8);
        assert_eq!(with_flat.min_threat_roll(false), Some(13));
    }

    #[test]
    fn dice_term_empower_maximize_is_orthogonal() {
        // Golden check from v8 blueprint: 2d8 + 10 => (16 + 10) + floor((roll + 10)/2)
        let term = DiceTerm::new(2, 8, 10);
        assert_eq!(term.min_total(), 12);
        assert_eq!(term.max_total(), 26);
        assert_eq!(term.expected_value(), rat(19, 1));

        // Normal roll=9 -> 9 + 10 = 19
        assert_eq!(term.resolve_empower_maximize(9, false, false), 19);
        // Maximize only -> 26
        assert_eq!(term.resolve_empower_maximize(9, false, true), 26);
        // Empower only with roll=9 -> 19 + floor(19/2) = 28
        assert_eq!(term.resolve_empower_maximize(9, true, false), 28);
        // Empower + Maximize with roll=9 -> 26 + floor((9 + 10)/2) = 26 + 9 = 35
        assert_eq!(term.resolve_empower_maximize(9, true, true), 35);
        // Empower + Maximize with roll=10 -> 26 + floor((10 + 10)/2) = 26 + 10 = 36
        assert_eq!(term.resolve_empower_maximize(10, true, true), 36);
    }

    #[test]
    fn two_floor_metamagic_enforces_both_floors() {
        // Silent (+1, Easy Metamagic -1, feat_floor 1 -> 1) + Empower (+2, -0, floor 1 -> 2)
        // with Magical Lineage (spell_reduction 1, spell_delta_floor 0) => max(0, (1 + 2) - 1) = 2
        let meta = TwoFloorMetamagic::new(
            vec![
                MetamagicAdjustment::new(1, 1, 1),
                MetamagicAdjustment::new(2, 0, 1),
            ],
            1,
            0,
        );
        assert_eq!(meta.total_delta(), 2);
        assert_eq!(meta.effective_slot_level(3), 5);

        // Single +1 feat with Magical Lineage -1 cannot drop below base spell level (delta 0)
        let floored = TwoFloorMetamagic::new(vec![MetamagicAdjustment::new(1, 0, 1)], 2, 0);
        assert_eq!(floored.total_delta(), 0);
        assert_eq!(floored.effective_slot_level(1), 1);
    }

    #[test]
    fn bypass_formula_and_natural_armor_rules() {
        let demon_dr = BypassFormula::All(vec![
            BypassFormula::atom("cold_iron"),
            BypassFormula::atom("good"),
        ]);
        let lich_dr = BypassFormula::Any(vec![
            BypassFormula::atom("bludgeoning"),
            BypassFormula::atom("magic"),
        ]);
        let untyped = BypassFormula::Untyped;

        let only_good = BTreeSet::from(["good".to_string()]);
        let cold_iron_good = BTreeSet::from(["cold_iron".to_string(), "good".to_string()]);
        let bludgeoning = BTreeSet::from(["bludgeoning".to_string()]);

        assert!(!demon_dr.is_bypassed_by(&only_good));
        assert!(demon_dr.is_bypassed_by(&cold_iron_good));
        assert!(lich_dr.is_bypassed_by(&bludgeoning));
        assert!(!untyped.is_bypassed_by(&cold_iron_good));

        // 3-way natural armor: max(2, 5) + (1 + 2) + max(2, 3) = 5 + 3 + 3 = 11
        let na = resolve_natural_armor(&[
            (NaturalArmorKind::Base, 2),
            (NaturalArmorKind::Base, 5),
            (NaturalArmorKind::Increase, 1),
            (NaturalArmorKind::Increase, 2),
            (NaturalArmorKind::Enhancement, 2),
            (NaturalArmorKind::Enhancement, 3),
        ]);
        assert_eq!(na, 11);
    }

    #[test]
    fn scaling_track_formula_prevents_double_scaling_and_preserves_ur_priest_raw() {
        // Sacred Huntsmaster + Ravener Hunter both contributing rate 1 on the same frame
        // must coalesce via per-frame max to 1xLvl (never 2xLvl).
        let formula = ScalingTrackFormula::new(
            Rational::ZERO,
            Some(Rational::ONE),
            Rational::ZERO,
            Rational::ZERO,
        );
        let frame_pair = [Rational::ONE, Rational::ONE];
        let frames: [&[Rational]; 5] = [
            &frame_pair,
            &frame_pair,
            &frame_pair,
            &frame_pair,
            &frame_pair,
        ];
        assert_eq!(
            formula.evaluate(&frames, Rational::from_integer(5)),
            Rational::from_integer(5)
        );

        // Magical Knack (+2 hd-capped boost) clamps at character HD = 5
        assert_eq!(
            ScalingTrackFormula::effective_level(
                Rational::from_integer(4),
                Rational::from_integer(5),
                Rational::from_integer(2),
                Rational::ZERO,
            ),
            Rational::from_integer(5)
        );

        // Ur-Priest / innate monster caster with raw=12 > character_hd=8 preserves full raw=12
        // and still stacks Orange Prism Ioun Stone (+1 uncapped) -> 13!
        assert_eq!(
            ScalingTrackFormula::effective_level(
                Rational::from_integer(12),
                Rational::from_integer(8),
                Rational::from_integer(2),
                Rational::ONE,
            ),
            Rational::from_integer(13)
        );
    }

    #[test]
    fn maneuver_mod_projects_35_and_pf1_grades() {
        let imp_trip = ManeuverMod::new(1, 2);
        assert_eq!(imp_trip.resolve_35(), 6);
        assert_eq!(imp_trip.resolve_pf1(), 4);
        let greater_trip = imp_trip.combine(ManeuverMod::new(1, 0));
        assert_eq!(greater_trip.resolve_pf1(), 6);
    }
}
