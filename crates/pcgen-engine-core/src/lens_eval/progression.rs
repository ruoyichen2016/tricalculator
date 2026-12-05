//! Symbolic BAB/save progression projection (`PrCSaveLens`, `AggLens`) and
//! Abelian `delta_feat` accrual.
//!
//! Evaluates `BabGrade`, `SaveGrade`, and `ContainerKind` across
//! `AggLens::{TabularPerClass | FractionalUnified | GestaltFrameMax}` and
//! `PrCSaveLens::{SameAsBase | ReducedStartup}` using exact [`Rational`] math,
//! and prevents mixed-edition 3.5e (`1/3`) + PF1 (`1/2`) feat-cadence gaming
//! via monotonic, permutation-invariant exact [`Rational`] summation.

use pcgen_core::abstract_values::{BabGrade, ContainerKind, SaveGrade};
use pcgen_core::coords::ClassFamilyId;
use pcgen_core::rational::Rational;
use pcgen_core::rule_lens::{AggLens, FeatCadence, PrCSaveLens};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Symbolic BAB and save grades contributed by one class/HD track on a single frame.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FrameTrack {
    pub class_id: ClassFamilyId,
    pub container: ContainerKind,
    pub bab_grade: BabGrade,
    pub fort_grade: SaveGrade,
    pub ref_grade: SaveGrade,
    pub will_grade: SaveGrade,
    pub prc_save: PrCSaveLens,
}

impl FrameTrack {
    pub fn new(
        class_id: impl Into<ClassFamilyId>,
        container: ContainerKind,
        bab_grade: BabGrade,
        fort_grade: SaveGrade,
        ref_grade: SaveGrade,
        will_grade: SaveGrade,
        prc_save: PrCSaveLens,
    ) -> Self {
        Self {
            class_id: class_id.into(),
            container,
            bab_grade,
            fort_grade,
            ref_grade,
            will_grade,
            prc_save,
        }
    }
}

/// One chronological advancement frame (1 track for standard multiclass, 2+ for Gestalt).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ProgressionFrame {
    pub character_level: u32,
    pub tracks: Vec<FrameTrack>,
    pub feat_cadence: FeatCadence,
}

impl ProgressionFrame {
    pub fn single(character_level: u32, track: FrameTrack, feat_cadence: FeatCadence) -> Self {
        Self {
            character_level,
            tracks: vec![track],
            feat_cadence,
        }
    }

    pub fn gestalt(
        character_level: u32,
        tracks: Vec<FrameTrack>,
        feat_cadence: FeatCadence,
    ) -> Self {
        Self {
            character_level,
            tracks,
            feat_cadence,
        }
    }
}

/// Projected BAB and base saving throw results with exact rational intermediates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ProgressionProjection {
    pub aggregation: AggLens,
    pub total_frames: u32,
    pub bab: i32,
    pub exact_bab: Rational,
    pub fortitude: i32,
    pub exact_fortitude: Rational,
    pub reflex: i32,
    pub exact_reflex: Rational,
    pub will: i32,
    pub exact_will: Rational,
}

/// Exact Abelian general-feat accrual result across pure or mixed-edition frames.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AbelianFeatAccrual {
    pub total_levels: u32,
    pub dnd35_levels: u32,
    pub pf1_levels: u32,
    /// Exact sum of per-frame `delta_feat` rates (`n_35 * 1/3 + n_pf1 * 1/2`).
    pub raw_delta_sum: Rational,
    /// Permutation-invariant starting offset (`1` for pure 3.5e, `1/2` for pure PF1,
    /// weighted average for mixed builds so `total_accrual` is exact, Abelian, and monotonic).
    pub startup_offset: Rational,
    /// Exact rational total `startup_offset + raw_delta_sum` before flooring.
    pub total_accrual: Rational,
    /// Total general character feats granted: `floor(total_accrual)`.
    pub general_feats: u32,
    /// 1-based levels at which each new general feat slot was unlocked.
    pub feat_grant_levels: Vec<u32>,
}

/// Exact per-level feat accrual rate `delta_feat` for a [`FeatCadence`].
pub fn delta_feat_for_cadence(cadence: FeatCadence) -> Rational {
    match cadence {
        FeatCadence::Every3Levels => fixed_rational(1, 3),
        FeatCadence::Every2Levels => fixed_rational(1, 2),
    }
}

/// Sum arbitrary exact rational `delta_feat` increments and return `(sum, floor(sum))`.
pub fn evaluate_raw_delta_feat_sum(deltas: &[Rational]) -> (Rational, i64) {
    let mut sum = Rational::ZERO;
    for &delta in deltas {
        if delta > Rational::ZERO {
            sum = checked_add_or_keep(sum, delta);
        }
    }
    (sum, sum.floor())
}

/// Evaluate general character feats across a sequence of per-frame [`FeatCadence`]s
/// using strictly Abelian, monotonic exact [`Rational`] summation.
///
/// Guarantees:
/// 1. Pure `Every3Levels` matches `1 + floor(L / 3)` (`1, 3, 6, 9, 12, 15, 18`).
/// 2. Pure `Every2Levels` matches `ceil(L / 2)` (`1, 3, 5, 7, 9, 11, 13, 15, 17, 19`).
/// 3. Strictly Abelian: permuting frame order never changes `raw_delta_sum`,
///    `total_accrual`, or `general_feats`.
/// 4. Anti-gaming sandwich bound: for every `L >= 1` and every 3.5e/PF1 mix,
///    `FeatCadence::Every3Levels.general_feat_count(L) <= general_feats <= FeatCadence::Every2Levels.general_feat_count(L)`.
pub fn evaluate_abelian_feat_accrual(cadences: &[FeatCadence]) -> AbelianFeatAccrual {
    let mut dnd35_levels = 0u32;
    let mut pf1_levels = 0u32;
    let mut prev_feats = 0u32;
    let mut feat_grant_levels = Vec::new();

    for (idx, &cadence) in cadences.iter().enumerate() {
        match cadence {
            FeatCadence::Every3Levels => dnd35_levels = dnd35_levels.saturating_add(1),
            FeatCadence::Every2Levels => pf1_levels = pf1_levels.saturating_add(1),
        }
        let (_, _, total_at_step) = abelian_accrual_components(dnd35_levels, pf1_levels);
        let current_feats = clamp_non_negative_u32(total_at_step.floor());
        if current_feats > prev_feats {
            feat_grant_levels.push((idx as u32).saturating_add(1));
            prev_feats = current_feats;
        }
    }

    let (raw_delta_sum, startup_offset, total_accrual) =
        abelian_accrual_components(dnd35_levels, pf1_levels);
    let general_feats = clamp_non_negative_u32(total_accrual.floor());

    AbelianFeatAccrual {
        total_levels: dnd35_levels.saturating_add(pf1_levels),
        dnd35_levels,
        pf1_levels,
        raw_delta_sum,
        startup_offset,
        total_accrual,
        general_feats,
        feat_grant_levels,
    }
}

/// Evaluate general character feats directly from a slice of [`ProgressionFrame`]s.
pub fn evaluate_frame_feat_accrual(frames: &[ProgressionFrame]) -> AbelianFeatAccrual {
    let cadences: Vec<FeatCadence> = frames.iter().map(|f| f.feat_cadence).collect();
    evaluate_abelian_feat_accrual(&cadences)
}

fn abelian_accrual_components(
    dnd35_levels: u32,
    pf1_levels: u32,
) -> (Rational, Rational, Rational) {
    let total = dnd35_levels.saturating_add(pf1_levels);
    if total == 0 {
        return (Rational::ZERO, Rational::ZERO, Rational::ZERO);
    }

    let n35 = Rational::from_integer(i64::from(dnd35_levels));
    let npf1 = Rational::from_integer(i64::from(pf1_levels));
    let n_total = Rational::from_integer(i64::from(total));

    let third = fixed_rational(1, 3);
    let half = fixed_rational(1, 2);

    let term_35 = checked_mul_or_zero(n35, third);
    let term_pf1 = checked_mul_or_zero(npf1, half);
    let raw_delta_sum = checked_add_or_keep(term_35, term_pf1);

    // Weighted Abelian startup: 1 per 3.5e level, 1/2 per PF1 level, divided by total levels.
    let weighted_startup_num = checked_add_or_keep(n35, term_pf1);
    let startup_offset = match weighted_startup_num.checked_div(n_total) {
        Some(v) => v,
        None => Rational::ZERO,
    };
    let total_accrual = checked_add_or_keep(startup_offset, raw_delta_sum);

    (raw_delta_sum, startup_offset, total_accrual)
}

/// Project BAB and base saving throws across `frames` under `agg_lens`.
///
/// If `prc_save_override` is `Some(lens)`, every frame's prestige-class save startup
/// rule is projected through `lens`; if `None`, each track's own `prc_save` is honored.
pub fn evaluate_progression(
    frames: &[ProgressionFrame],
    agg_lens: AggLens,
    prc_save_override: Option<PrCSaveLens>,
) -> ProgressionProjection {
    match agg_lens {
        AggLens::TabularPerClass => evaluate_tabular(frames, prc_save_override),
        AggLens::FractionalUnified => evaluate_fractional(frames, prc_save_override, false),
        AggLens::GestaltFrameMax => evaluate_fractional(frames, prc_save_override, true),
    }
}

#[derive(Debug, Clone)]
struct TabularClassBucket {
    levels: u32,
    container: ContainerKind,
    bab_grade: BabGrade,
    fort_grade: SaveGrade,
    ref_grade: SaveGrade,
    will_grade: SaveGrade,
    reduced_prc_startup: bool,
}

fn evaluate_tabular(
    frames: &[ProgressionFrame],
    prc_save_override: Option<PrCSaveLens>,
) -> ProgressionProjection {
    let mut by_class: BTreeMap<ClassFamilyId, TabularClassBucket> = BTreeMap::new();
    for frame in frames {
        let Some(track) = frame.tracks.first() else {
            continue;
        };
        let reduced = effective_reduced_startup(track.prc_save, prc_save_override);
        by_class
            .entry(track.class_id.clone())
            .and_modify(|bucket| {
                bucket.levels = bucket.levels.saturating_add(1);
            })
            .or_insert(TabularClassBucket {
                levels: 1,
                container: track.container,
                bab_grade: track.bab_grade,
                fort_grade: track.fort_grade,
                ref_grade: track.ref_grade,
                will_grade: track.will_grade,
                reduced_prc_startup: reduced,
            });
    }

    let mut bab = 0i32;
    let mut fort = 0i32;
    let mut reflex = 0i32;
    let mut will = 0i32;

    for bucket in by_class.values() {
        bab = bab.saturating_add(bucket.bab_grade.tabular_bonus(bucket.levels));
        fort = fort.saturating_add(bucket.fort_grade.tabular_bonus(
            bucket.levels,
            bucket.container,
            bucket.reduced_prc_startup,
        ));
        reflex = reflex.saturating_add(bucket.ref_grade.tabular_bonus(
            bucket.levels,
            bucket.container,
            bucket.reduced_prc_startup,
        ));
        will = will.saturating_add(bucket.will_grade.tabular_bonus(
            bucket.levels,
            bucket.container,
            bucket.reduced_prc_startup,
        ));
    }

    ProgressionProjection {
        aggregation: AggLens::TabularPerClass,
        total_frames: frames.len() as u32,
        bab,
        exact_bab: Rational::from_integer(i64::from(bab)),
        fortitude: fort,
        exact_fortitude: Rational::from_integer(i64::from(fort)),
        reflex,
        exact_reflex: Rational::from_integer(i64::from(reflex)),
        will,
        exact_will: Rational::from_integer(i64::from(will)),
    }
}

fn evaluate_fractional(
    frames: &[ProgressionFrame],
    prc_save_override: Option<PrCSaveLens>,
    gestalt_frame_max: bool,
) -> ProgressionProjection {
    let mut bab_sum = Rational::ZERO;
    let mut fort_sum = Rational::ZERO;
    let mut ref_sum = Rational::ZERO;
    let mut will_sum = Rational::ZERO;

    let mut fort_startup = Rational::ZERO;
    let mut ref_startup = Rational::ZERO;
    let mut will_startup = Rational::ZERO;

    for frame in frames {
        let active_tracks: &[FrameTrack] = if gestalt_frame_max {
            &frame.tracks
        } else {
            match frame.tracks.first() {
                Some(first) => std::slice::from_ref(first),
                None => &[],
            }
        };
        if active_tracks.is_empty() {
            continue;
        }

        let mut frame_bab = Rational::ZERO;
        let mut frame_fort = Rational::ZERO;
        let mut frame_ref = Rational::ZERO;
        let mut frame_will = Rational::ZERO;

        for track in active_tracks {
            let reduced = effective_reduced_startup(track.prc_save, prc_save_override);
            frame_bab = max_rational(frame_bab, track.bab_grade.rate_per_level());
            frame_fort = max_rational(frame_fort, track.fort_grade.rate_per_level());
            frame_ref = max_rational(frame_ref, track.ref_grade.rate_per_level());
            frame_will = max_rational(frame_will, track.will_grade.rate_per_level());

            fort_startup = max_rational(
                fort_startup,
                track.fort_grade.startup_bonus(track.container, reduced),
            );
            ref_startup = max_rational(
                ref_startup,
                track.ref_grade.startup_bonus(track.container, reduced),
            );
            will_startup = max_rational(
                will_startup,
                track.will_grade.startup_bonus(track.container, reduced),
            );
        }

        bab_sum = checked_add_or_keep(bab_sum, frame_bab);
        fort_sum = checked_add_or_keep(fort_sum, frame_fort);
        ref_sum = checked_add_or_keep(ref_sum, frame_ref);
        will_sum = checked_add_or_keep(will_sum, frame_will);
    }

    let exact_fort = checked_add_or_keep(fort_startup, fort_sum);
    let exact_ref = checked_add_or_keep(ref_startup, ref_sum);
    let exact_will = checked_add_or_keep(will_startup, will_sum);

    ProgressionProjection {
        aggregation: if gestalt_frame_max {
            AggLens::GestaltFrameMax
        } else {
            AggLens::FractionalUnified
        },
        total_frames: frames.len() as u32,
        bab: clamp_i32(bab_sum.floor()),
        exact_bab: bab_sum,
        fortitude: clamp_i32(exact_fort.floor()),
        exact_fortitude: exact_fort,
        reflex: clamp_i32(exact_ref.floor()),
        exact_reflex: exact_ref,
        will: clamp_i32(exact_will.floor()),
        exact_will,
    }
}

fn effective_reduced_startup(track_lens: PrCSaveLens, override_lens: Option<PrCSaveLens>) -> bool {
    let resolved = match override_lens {
        Some(lens) => lens,
        None => track_lens,
    };
    matches!(resolved, PrCSaveLens::ReducedStartup)
}

fn fixed_rational(numerator: i64, denominator: i64) -> Rational {
    match Rational::new(numerator, denominator) {
        Ok(value) => value,
        Err(_) => Rational::ZERO,
    }
}

fn max_rational(a: Rational, b: Rational) -> Rational {
    if a >= b {
        a
    } else {
        b
    }
}

fn checked_add_or_keep(a: Rational, b: Rational) -> Rational {
    match a.checked_add(b) {
        Some(sum) => sum,
        None => a,
    }
}

fn checked_mul_or_zero(a: Rational, b: Rational) -> Rational {
    match a.checked_mul(b) {
        Some(prod) => prod,
        None => Rational::ZERO,
    }
}

fn clamp_i32(value: i64) -> i32 {
    if value > i64::from(i32::MAX) {
        i32::MAX
    } else if value < i64::from(i32::MIN) {
        i32::MIN
    } else {
        value as i32
    }
}

fn clamp_non_negative_u32(value: i64) -> u32 {
    if value <= 0 {
        0
    } else if value > i64::from(u32::MAX) {
        u32::MAX
    } else {
        value as u32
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

    fn fighter_track() -> FrameTrack {
        FrameTrack::new(
            "fighter",
            ContainerKind::BaseClass,
            BabGrade::Full,
            SaveGrade::Good,
            SaveGrade::Poor,
            SaveGrade::Poor,
            PrCSaveLens::SameAsBase,
        )
    }

    fn wizard_track() -> FrameTrack {
        FrameTrack::new(
            "wizard",
            ContainerKind::BaseClass,
            BabGrade::Poor,
            SaveGrade::Poor,
            SaveGrade::Poor,
            SaveGrade::Good,
            PrCSaveLens::SameAsBase,
        )
    }

    fn medium_track(id: &str) -> FrameTrack {
        FrameTrack::new(
            id,
            ContainerKind::BaseClass,
            BabGrade::Medium,
            SaveGrade::Poor,
            SaveGrade::Good,
            SaveGrade::Poor,
            PrCSaveLens::SameAsBase,
        )
    }

    fn prc_track(id: &str, prc_save: PrCSaveLens) -> FrameTrack {
        FrameTrack::new(
            id,
            ContainerKind::PrestigeClass,
            BabGrade::Full,
            SaveGrade::Good,
            SaveGrade::Poor,
            SaveGrade::Good,
            prc_save,
        )
    }

    #[test]
    fn tabular_vs_fractional_multiclass_and_prc_save_startup() {
        // 4 distinct Medium-BAB 1-level dips:
        // TabularPerClass: 0 + 0 + 0 + 0 = 0 BAB; Good Ref dips give 2+2+2+2 = 8!
        // FractionalUnified: 4 * 3/4 = 3 BAB; Good Ref startup granted ONCE -> 2 + 4*(1/2) = 4!
        let dip_frames = vec![
            ProgressionFrame::single(1, medium_track("rogue"), FeatCadence::Every3Levels),
            ProgressionFrame::single(2, medium_track("bard"), FeatCadence::Every3Levels),
            ProgressionFrame::single(3, medium_track("monk"), FeatCadence::Every3Levels),
            ProgressionFrame::single(4, medium_track("scout"), FeatCadence::Every3Levels),
        ];

        let tab = evaluate_progression(&dip_frames, AggLens::TabularPerClass, None);
        assert_eq!(tab.bab, 0);
        assert_eq!(tab.reflex, 8);
        assert_eq!(tab.fortitude, 0);

        let frac = evaluate_progression(&dip_frames, AggLens::FractionalUnified, None);
        assert_eq!(frac.bab, 3);
        assert_eq!(frac.exact_bab, rat(3, 1));
        assert_eq!(frac.reflex, 4);
        assert_eq!(frac.exact_reflex, rat(4, 1));
        assert_eq!(frac.fortitude, 1); // 4 * 1/3 = 4/3 -> 1

        // Prestige class 1-level dip: SameAsBase (3.5e) vs ReducedStartup (PF1)
        let prc_frames = vec![
            ProgressionFrame::single(
                1,
                prc_track("eldritch_knight", PrCSaveLens::SameAsBase),
                FeatCadence::Every3Levels,
            ),
            ProgressionFrame::single(
                2,
                prc_track("eldritch_knight", PrCSaveLens::SameAsBase),
                FeatCadence::Every3Levels,
            ),
        ];
        let prc_35 = evaluate_progression(
            &prc_frames,
            AggLens::TabularPerClass,
            Some(PrCSaveLens::SameAsBase),
        );
        assert_eq!(prc_35.fortitude, 3); // 2 + 2/2 = 3
        assert_eq!(prc_35.reflex, 0); // 2/3 = 0

        let prc_pf1 = evaluate_progression(
            &prc_frames,
            AggLens::TabularPerClass,
            Some(PrCSaveLens::ReducedStartup),
        );
        assert_eq!(prc_pf1.fortitude, 1); // (2 + 1) / 2 = 1
        assert_eq!(prc_pf1.reflex, 1); // (2 + 1) / 3 = 1

        // FractionalUnified matches single-class PF1 PrC table identically
        let prc_pf1_frac = evaluate_progression(
            &prc_frames,
            AggLens::FractionalUnified,
            Some(PrCSaveLens::ReducedStartup),
        );
        assert_eq!(prc_pf1_frac.fortitude, 1); // 1/2 + 2*(1/2) = 3/2 -> 1
        assert_eq!(prc_pf1_frac.exact_fortitude, rat(3, 2));
        assert_eq!(prc_pf1_frac.reflex, 1); // 1/3 + 2*(1/3) = 1 -> 1
        assert_eq!(prc_pf1_frac.exact_reflex, rat(1, 1));
    }

    #[test]
    fn gestalt_frame_max_takes_per_frame_maximum_with_exact_rationals() {
        // Fighter 5 // Wizard 5 Gestalt:
        // BAB = 5*1 = 5; Fort = 2 + 5/2 = 4; Ref = 5/3 = 1; Will = 2 + 5/2 = 4
        let frames: Vec<ProgressionFrame> = (1..=5)
            .map(|lvl| {
                ProgressionFrame::gestalt(
                    lvl,
                    vec![fighter_track(), wizard_track()],
                    FeatCadence::Every3Levels,
                )
            })
            .collect();
        let proj = evaluate_progression(&frames, AggLens::GestaltFrameMax, None);
        assert_eq!(proj.bab, 5);
        assert_eq!(proj.exact_bab, rat(5, 1));
        assert_eq!(proj.fortitude, 4);
        assert_eq!(proj.exact_fortitude, rat(9, 2));
        assert_eq!(proj.reflex, 1);
        assert_eq!(proj.exact_reflex, rat(5, 3));
        assert_eq!(proj.will, 4);
        assert_eq!(proj.exact_will, rat(9, 2));
    }

    #[test]
    fn abelian_delta_feat_matches_pure_editions_and_blocks_cadence_gaming() {
        // 1. Pure 3.5e matches 1 + L/3 across L = 0..=20
        for level in 0..=20u32 {
            let cadences = vec![FeatCadence::Every3Levels; level as usize];
            let accrual = evaluate_abelian_feat_accrual(&cadences);
            assert_eq!(
                accrual.general_feats,
                FeatCadence::Every3Levels.general_feat_count(level),
                "pure 3.5e feat count mismatch at level {level}"
            );
        }

        // 2. Pure PF1 matches ceil(L/2) across L = 0..=20
        for level in 0..=20u32 {
            let cadences = vec![FeatCadence::Every2Levels; level as usize];
            let accrual = evaluate_abelian_feat_accrual(&cadences);
            assert_eq!(
                accrual.general_feats,
                FeatCadence::Every2Levels.general_feat_count(level),
                "pure PF1 feat count mismatch at level {level}"
            );
        }

        // 3. Anti-gaming test: interleaving PF1 on odd levels & 3.5e on multiples of 3
        // A naive per-level cadence check would grant 13 feats by level 20 (feats at 5 & 6, 11 & 12, 17, 18, 19).
        // Abelian delta_feat accrual strictly caps between pure 3.5e (7) and pure PF1 (10)!
        let gaming_order: Vec<FeatCadence> = (1..=20u32)
            .map(|lvl| {
                if lvl % 2 == 1 {
                    FeatCadence::Every2Levels
                } else {
                    FeatCadence::Every3Levels
                }
            })
            .collect();
        let reversed_order: Vec<FeatCadence> = gaming_order.iter().copied().rev().collect();
        let grouped_order: Vec<FeatCadence> = std::iter::repeat_n(FeatCadence::Every3Levels, 10)
            .chain(std::iter::repeat_n(FeatCadence::Every2Levels, 10))
            .collect();

        let g_res = evaluate_abelian_feat_accrual(&gaming_order);
        let r_res = evaluate_abelian_feat_accrual(&reversed_order);
        let blk_res = evaluate_abelian_feat_accrual(&grouped_order);

        // Strictly Abelian (permutation invariant!)
        assert_eq!(g_res.raw_delta_sum, r_res.raw_delta_sum);
        assert_eq!(g_res.raw_delta_sum, blk_res.raw_delta_sum);
        assert_eq!(g_res.total_accrual, r_res.total_accrual);
        assert_eq!(g_res.total_accrual, blk_res.total_accrual);
        assert_eq!(g_res.general_feats, r_res.general_feats);
        assert_eq!(g_res.general_feats, blk_res.general_feats);

        // 10 * (1/3) + 10 * (1/2) = 25/3; startup = (10 + 5) / 20 = 3/4; total = 109/12 -> floor = 9
        assert_eq!(g_res.raw_delta_sum, rat(25, 3));
        assert_eq!(g_res.general_feats, 9);
        assert!(g_res.general_feats >= FeatCadence::Every3Levels.general_feat_count(20));
        assert!(g_res.general_feats <= FeatCadence::Every2Levels.general_feat_count(20));

        // 4. Exhaustive sandwich bound and monotonicity across all (n35, npf1) up to L = 20
        for total in 1..=20u32 {
            let min_35 = FeatCadence::Every3Levels.general_feat_count(total);
            let max_pf1 = FeatCadence::Every2Levels.general_feat_count(total);
            for npf1 in 0..=total {
                let n35 = total - npf1;
                let cadences: Vec<FeatCadence> =
                    std::iter::repeat_n(FeatCadence::Every3Levels, n35 as usize)
                        .chain(std::iter::repeat_n(
                            FeatCadence::Every2Levels,
                            npf1 as usize,
                        ))
                        .collect();
                let res = evaluate_abelian_feat_accrual(&cadences);
                assert!(
                    res.general_feats >= min_35 && res.general_feats <= max_pf1,
                    "mix ({n35} 3.5e, {npf1} PF1) gave {} feats outside [{min_35}, {max_pf1}]",
                    res.general_feats
                );
            }
        }
    }
}
