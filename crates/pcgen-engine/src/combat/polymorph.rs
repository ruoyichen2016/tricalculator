//! `[Polymorph]` non-destructive size suppression & 4-step `RealSize -> SacredWeapon -> VirtualSize`
//! base-die calculus.
//!
//! Under tabletop 3.5e / PF1 rules, an active `[Polymorph]` effect (e.g. *Beast Shape*,
//! *Elemental Body*, *Form of the Dragon*) sets the creature's physical size directly and
//! **suppresses** all non-polymorph actual size changes (*Enlarge Person*, *Reduce Person*,
//! *Righteous Might*) **without dispelling them or halting their durations**. When the
//! `[Polymorph]` effect expires, any remaining unexpired non-polymorph size effect resumes
//! immediately. Meanwhile, Step 4 non-stacking `VirtualSize` effects (*Impact*, *Lead Blades*,
//! *Strong Jaw*) continue to step on top of the resolved physical size.

use crate::{Engine, EngineError, EngineResult};
use pcgen_core::abstract_values::DiceTerm;
use pcgen_core::weapon_modes::{BaseDieSpec, CreatureSize, DieSizeChart, RealSize, VirtualSize};
use pcgen_engine_core::wield_eval::{evaluate_base_die, BaseDieEvaluation};
use serde::{Deserialize, Serialize};

/// Classification of a timed size-modifying effect on an actor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SizeEffectKind {
    /// `[Polymorph]` form setting absolute creature size (suppresses non-polymorph size buffs).
    Polymorph { target_size: CreatureSize },
    /// Non-polymorph actual size change (e.g. *Enlarge Person* `+1`, *Reduce Person* `-1`).
    NonPolymorphDelta { size_delta: i32 },
    /// Virtual effective size step (e.g. *Impact* / *Lead Blades* `+1`, *Strong Jaw* `+2`).
    VirtualSizeDelta { step_delta: i32 },
}

/// Timed size effect instance tracked without destructive deletion on suppression.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TimedSizeEffect {
    pub effect_id: String,
    pub label: String,
    pub kind: SizeEffectKind,
    pub applied_round: u64,
    /// Exclusive expiry round (`None` = indefinite until manually removed).
    pub expires_round: Option<u64>,
}

impl TimedSizeEffect {
    pub const fn is_alive_at(&self, round: u64) -> bool {
        match self.expires_round {
            Some(exp) => exp > round,
            None => true,
        }
    }
}

/// Resolved snapshot of an actor's physical and virtual size state at a specific encounter round.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EffectiveSizeSnapshot {
    pub round: u64,
    pub real_size: RealSize,
    pub virtual_size: VirtualSize,
    pub effective_creature_size: CreatureSize,
    pub effective_weapon_size: CreatureSize,
    pub active_polymorph_id: Option<String>,
    /// Non-polymorph size effects that remain live in duration but are currently suppressed by `[Polymorph]`.
    pub suppressed_non_polymorph_ids: Vec<String>,
    /// Non-polymorph size effects actively contributing to `real_size`.
    pub active_non_polymorph_ids: Vec<String>,
}

/// Tracks concurrent `[Polymorph]`, non-polymorph, and virtual size effects on an actor
/// across encounter rounds so suppressed buffs resume automatically once `[Polymorph]` ends.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PolymorphSizeTracker {
    pub base_size: CreatureSize,
    /// Oversized/undersized weapon offset relative to creature size (e.g. *Titan Mauler* `+1`).
    pub weapon_size_offset: i32,
    pub effects: Vec<TimedSizeEffect>,
}

impl PolymorphSizeTracker {
    pub fn new(base_size: CreatureSize) -> Self {
        Self {
            base_size,
            weapon_size_offset: 0,
            effects: Vec::new(),
        }
    }

    pub fn with_weapon_size_offset(mut self, offset: i32) -> Self {
        self.weapon_size_offset = offset;
        self
    }

    /// Record a timed size effect starting at `current_round` (replaces an identical `effect_id`).
    pub fn apply_effect(
        &mut self,
        effect_id: impl Into<String>,
        label: impl Into<String>,
        kind: SizeEffectKind,
        current_round: u64,
        duration_rounds: Option<u32>,
    ) -> EngineResult<()> {
        let expires_round = match duration_rounds {
            Some(dur) => Some(
                current_round
                    .checked_add(u64::from(dur))
                    .ok_or_else(|| EngineError::overflow("Size effect expiry overflow"))?,
            ),
            None => None,
        };
        let id = effect_id.into();
        self.effects.retain(|existing| existing.effect_id != id);
        self.effects.push(TimedSizeEffect {
            effect_id: id,
            label: label.into(),
            kind,
            applied_round: current_round,
            expires_round,
        });
        Ok(())
    }

    /// Explicitly dispel or dismiss a size effect by `effect_id`.
    pub fn remove_effect(&mut self, effect_id: &str) -> bool {
        let before = self.effects.len();
        self.effects.retain(|e| e.effect_id != effect_id);
        self.effects.len() < before
    }

    /// Prune only genuinely expired effects (`expires_round <= current_round`).
    /// Never removes a suppressed effect that still has remaining duration.
    pub fn prune_expired(&mut self, current_round: u64) {
        self.effects.retain(|e| e.is_alive_at(current_round));
    }

    /// Resolve effective `(RealSize, VirtualSize)` and suppression audit at `round`.
    pub fn evaluate_at(&self, round: u64) -> EffectiveSizeSnapshot {
        // Most recent active `[Polymorph]` effect wins (standard overlapping polymorph rule).
        let active_poly = self
            .effects
            .iter()
            .rev()
            .find_map(|effect| match effect.kind {
                SizeEffectKind::Polymorph { target_size } if effect.is_alive_at(round) => {
                    Some((effect.effect_id.clone(), target_size))
                }
                _ => None,
            });

        // Non-polymorph actual size changes do not stack in same direction (take strongest pos + neg).
        let mut max_pos_non_poly = 0i32;
        let mut max_neg_non_poly = 0i32;
        let mut non_poly_ids = Vec::new();
        let mut virtual_deltas = Vec::new();

        for effect in &self.effects {
            if !effect.is_alive_at(round) {
                continue;
            }
            match effect.kind {
                SizeEffectKind::Polymorph { .. } => {}
                SizeEffectKind::NonPolymorphDelta { size_delta } => {
                    non_poly_ids.push(effect.effect_id.clone());
                    if size_delta > max_pos_non_poly {
                        max_pos_non_poly = size_delta;
                    } else if size_delta < max_neg_non_poly {
                        max_neg_non_poly = size_delta;
                    }
                }
                SizeEffectKind::VirtualSizeDelta { step_delta } => {
                    virtual_deltas.push(step_delta);
                }
            }
        }

        let non_polymorph_delta = max_pos_non_poly.saturating_add(max_neg_non_poly);
        let (active_polymorph_id, polymorph_size) = match active_poly {
            Some((id, size)) => (Some(id), Some(size)),
            None => (None, None),
        };

        let real_size = RealSize::new(
            self.base_size,
            polymorph_size,
            non_polymorph_delta,
            self.weapon_size_offset,
        );
        let virtual_size = VirtualSize::from_deltas(virtual_deltas);

        let (suppressed_non_polymorph_ids, active_non_polymorph_ids) =
            if active_polymorph_id.is_some() {
                (non_poly_ids, Vec::new())
            } else {
                (Vec::new(), non_poly_ids)
            };

        EffectiveSizeSnapshot {
            round,
            real_size,
            virtual_size,
            effective_creature_size: real_size.creature_size(),
            effective_weapon_size: real_size.weapon_size(),
            active_polymorph_id,
            suppressed_non_polymorph_ids,
            active_non_polymorph_ids,
        }
    }

    /// Evaluate the exact 4-step `RealSize -> SacredWeapon -> VirtualSize` base-die calculus at `round`.
    pub fn evaluate_weapon_base_die(
        &self,
        round: u64,
        natural_die: DiceTerm,
        natural_base_size: CreatureSize,
        sacred_weapon_die: Option<(DiceTerm, CreatureSize)>,
        chart: DieSizeChart,
    ) -> BaseDieEvaluation {
        let size_snap = self.evaluate_at(round);
        let (sacred_die, sacred_base) = match sacred_weapon_die {
            Some((die, size)) => (Some(die), size),
            None => (None, CreatureSize::Medium),
        };
        evaluate_base_die(BaseDieSpec {
            natural_die,
            natural_base_size,
            sacred_weapon_die: sacred_die,
            sacred_base_size: sacred_base,
            real_size: size_snap.real_size,
            virtual_size: size_snap.virtual_size,
            chart,
        })
    }
}

impl Engine {
    /// Evaluate a weapon's 4-step `RealSize -> SacredWeapon -> VirtualSize` damage die
    /// under an actor's active [`PolymorphSizeTracker`] at `round`.
    pub fn evaluate_polymorph_weapon_die(
        &self,
        tracker: &PolymorphSizeTracker,
        round: u64,
        natural_die: DiceTerm,
        natural_base_size: CreatureSize,
        sacred_weapon_die: Option<(DiceTerm, CreatureSize)>,
        chart: DieSizeChart,
    ) -> BaseDieEvaluation {
        tracker.evaluate_weapon_base_die(
            round,
            natural_die,
            natural_base_size,
            sacred_weapon_die,
            chart,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn polymorph_suppresses_enlarge_person_without_dispelling_and_resumes_on_expiry() {
        let mut tracker = PolymorphSizeTracker::new(CreatureSize::Medium);

        // Round 1: Cast Enlarge Person (+1 real size, 10 rounds -> expires round 11).
        assert!(tracker
            .apply_effect(
                "spell:enlarge_person",
                "Enlarge Person",
                SizeEffectKind::NonPolymorphDelta { size_delta: 1 },
                1,
                Some(10),
            )
            .is_ok());

        let r1 = tracker.evaluate_at(1);
        assert_eq!(r1.effective_creature_size, CreatureSize::Large);
        assert_eq!(
            r1.active_non_polymorph_ids,
            vec!["spell:enlarge_person".to_string()]
        );
        assert!(r1.suppressed_non_polymorph_ids.is_empty());

        let die_r1 = tracker.evaluate_weapon_base_die(
            1,
            DiceTerm::dice_only(1, 8),
            CreatureSize::Medium,
            None,
            DieSizeChart::Pf1Unified2015,
        );
        assert_eq!(die_r1.final_die, DiceTerm::dice_only(2, 6));
        assert!(!die_r1.polymorph_suppressed_non_polymorph);

        // Round 2: Cast Beast Shape I ([Polymorph] -> Small, 3 rounds -> expires round 5).
        // Enlarge Person is suppressed (NOT dispelled!) while Beast Shape I is active.
        assert!(tracker
            .apply_effect(
                "spell:beast_shape_1",
                "Beast Shape I",
                SizeEffectKind::Polymorph {
                    target_size: CreatureSize::Small,
                },
                2,
                Some(3),
            )
            .is_ok());

        let r2 = tracker.evaluate_at(2);
        assert_eq!(r2.effective_creature_size, CreatureSize::Small);
        assert_eq!(
            r2.active_polymorph_id.as_deref(),
            Some("spell:beast_shape_1")
        );
        assert_eq!(
            r2.suppressed_non_polymorph_ids,
            vec!["spell:enlarge_person".to_string()]
        );
        assert!(r2.active_non_polymorph_ids.is_empty());

        let die_r2 = tracker.evaluate_weapon_base_die(
            2,
            DiceTerm::dice_only(1, 8),
            CreatureSize::Medium,
            None,
            DieSizeChart::Pf1Unified2015,
        );
        assert_eq!(die_r2.final_die, DiceTerm::dice_only(1, 6));
        assert!(die_r2.polymorph_suppressed_non_polymorph);

        // Round 4: Beast Shape I still active (expires round 5); Enlarge Person still suppressed.
        assert_eq!(
            tracker.evaluate_at(4).effective_creature_size,
            CreatureSize::Small
        );

        // Round 5: Beast Shape I expires! Enlarge Person (expires round 11) AUTOMATICALLY RESUMES!
        tracker.prune_expired(5);
        let r5 = tracker.evaluate_at(5);
        assert_eq!(r5.active_polymorph_id, None);
        assert_eq!(r5.effective_creature_size, CreatureSize::Large);
        assert_eq!(
            r5.active_non_polymorph_ids,
            vec!["spell:enlarge_person".to_string()]
        );
        assert!(r5.suppressed_non_polymorph_ids.is_empty());

        let die_r5 = tracker.evaluate_weapon_base_die(
            5,
            DiceTerm::dice_only(1, 8),
            CreatureSize::Medium,
            None,
            DieSizeChart::Pf1Unified2015,
        );
        assert_eq!(die_r5.final_die, DiceTerm::dice_only(2, 6));
        assert!(!die_r5.polymorph_suppressed_non_polymorph);

        // Round 11: Enlarge Person expires -> returns to Medium (1d8).
        tracker.prune_expired(11);
        let r11 = tracker.evaluate_at(11);
        assert_eq!(r11.effective_creature_size, CreatureSize::Medium);
        assert!(r11.active_non_polymorph_ids.is_empty());
    }

    #[test]
    fn virtual_size_impact_still_applies_over_polymorph_and_warpriest_four_step_order() {
        // Warpriest 1 (Medium) with Enlarge Person (+1) + Impact (+1) + Lead Blades (+1 non-stacking)
        // + Sacred Weapon (1d6 at Medium) on a Dagger (1d4 at Medium):
        // Step 1: Large creature & weapon
        // Step 2: Dagger 1d4 -> 1d6
        // Step 3: Sacred Weapon 1d6 -> 1d8 wins over 1d6
        // Step 4: Impact + Lead Blades collapse to +1 virtual -> 1d8 -> 2d6!
        let mut warpriest = PolymorphSizeTracker::new(CreatureSize::Medium);
        assert!(warpriest
            .apply_effect(
                "enlarge",
                "Enlarge Person",
                SizeEffectKind::NonPolymorphDelta { size_delta: 1 },
                1,
                Some(10),
            )
            .is_ok());
        assert!(warpriest
            .apply_effect(
                "impact",
                "Impact",
                SizeEffectKind::VirtualSizeDelta { step_delta: 1 },
                1,
                None,
            )
            .is_ok());
        assert!(warpriest
            .apply_effect(
                "lead_blades",
                "Lead Blades",
                SizeEffectKind::VirtualSizeDelta { step_delta: 1 },
                1,
                Some(10),
            )
            .is_ok());

        let eval = warpriest.evaluate_weapon_base_die(
            1,
            DiceTerm::dice_only(1, 4),
            CreatureSize::Medium,
            Some((DiceTerm::dice_only(1, 6), CreatureSize::Medium)),
            DieSizeChart::Pf1Unified2015,
        );
        assert_eq!(eval.natural_at_real_weapon_size, DiceTerm::dice_only(1, 6));
        assert_eq!(
            eval.sacred_at_real_creature_size,
            Some(DiceTerm::dice_only(1, 8))
        );
        assert_eq!(eval.virtual_delta, 1);
        assert_eq!(eval.final_die, DiceTerm::dice_only(2, 6));

        // Polymorph to Huge suppresses Enlarge Person, yet Impact (+1 virtual) STILL applies on top!
        assert!(warpriest
            .apply_effect(
                "giant_form",
                "Giant Form II",
                SizeEffectKind::Polymorph {
                    target_size: CreatureSize::Huge,
                },
                2,
                Some(5),
            )
            .is_ok());
        let poly_eval = warpriest.evaluate_weapon_base_die(
            2,
            DiceTerm::dice_only(1, 4),
            CreatureSize::Medium,
            Some((DiceTerm::dice_only(1, 6), CreatureSize::Medium)),
            DieSizeChart::Pf1Unified2015,
        );
        assert!(poly_eval.polymorph_suppressed_non_polymorph);
        assert_eq!(poly_eval.real_creature_size, CreatureSize::Huge);
        assert_eq!(poly_eval.virtual_delta, 1);
        // Sacred 1d6 at Medium -> Large 1d8 -> Huge 2d6 -> Impact (+1) 3d6!
        assert_eq!(poly_eval.final_die, DiceTerm::dice_only(3, 6));
    }
}
