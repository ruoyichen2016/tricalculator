//! Spell-origin conditional saving-throw adjustments.
//!
//! Every path that resolves a save against a spell or spell-like effect (the
//! ordinary spell defense resolver, delayed enchantment retries, secondary
//! saves such as a Ghoul Touch stench) needs the same set of source-dependent
//! bonuses.  They used to be summed separately at each call site and the
//! copies drifted: the stench path counted familiar resistance twice and the
//! main spell path rebuilt the unconditional save by hand, missing modifiers
//! that apply to *all* saves (Hexblade curse, Cursed Blow, Dark Companion,
//! morale such as rage, Divine Grace and Time-aura deltas).
//!
//! The contract now is:
//! * the unconditional part is always [`Engine::effective_save_bonus`]
//!   (`feature_resolution::save_bonus` plus temporary contexts);
//! * the conditional part is [`SpellSaveAdjustments::over_save_bonus`].
use crate::{CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::class_play::{CastEffect, EffectOrigin};
use pcgen_core::magic::SaveKind;

/// Source-dependent save adjustments against one spell effect.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SpellSaveAdjustments {
    /// Divine Mind Life/Mental psychic aura (death / mind-affecting).
    pub psychic_aura: i32,
    /// Still Mind / Indomitable Will against enchantments.
    pub class_spell: i32,
    pub spellgrace: i32,
    pub arcane_resistance: i32,
    /// Wu Jen elemental mastery.
    pub elemental_mastery: i32,
    /// Resist Nature's Lure against fey spell-like abilities.
    pub natures_lure: i32,
    /// Morale excess over the morale already counted by `save_bonus`.
    pub courage: i32,
    pub devotion: i32,
    pub spirit_resistance: i32,
    pub alignment_resistance: i32,
    /// Already included by `save_bonus`; kept to compute the resistance excess.
    pub familiar_resistance: i32,
}

impl SpellSaveAdjustments {
    /// Resistance increases do not stack: the highest one applies.
    pub fn resistance(&self) -> i32 {
        self.spirit_resistance
            .max(self.alignment_resistance)
            .max(self.familiar_resistance)
    }

    /// Conditional class bonuses that do stack with each other.
    pub fn class_bonus(&self) -> i32 {
        self.psychic_aura
            + self.class_spell
            + self.spellgrace
            + self.arcane_resistance
            + self.elemental_mastery
    }

    /// Morale bonuses do not stack: the highest excess applies.
    pub fn morale(&self) -> i32 {
        self.courage.max(self.devotion)
    }

    /// Adjustment to add on top of `effective_save_bonus`, which already
    /// contains familiar resistance and the unconditional morale component.
    pub fn over_save_bonus(&self) -> EngineResult<i32> {
        let resistance_excess = self
            .resistance()
            .checked_sub(self.familiar_resistance)
            .ok_or_else(|| EngineError::overflow("conditional spell save resistance excess"))?;
        self.psychic_aura
            .checked_add(self.class_spell)
            .and_then(|n| n.checked_add(self.spellgrace))
            .and_then(|n| n.checked_add(self.arcane_resistance))
            .and_then(|n| n.checked_add(self.elemental_mastery))
            .and_then(|n| n.checked_add(self.natures_lure))
            .and_then(|n| n.checked_add(self.morale()))
            .and_then(|n| n.checked_add(resistance_excess))
            .ok_or_else(|| EngineError::overflow("conditional spell save bonus"))
    }
}

/// The creature whose traits define a spell effect's source: the recorded
/// caster, else the spell-like ability's actor, else `self`.
pub(crate) fn spell_source_actor(cast: &CastEffect) -> &str {
    cast.caster_actor.as_deref().unwrap_or(match &cast.origin {
        EffectOrigin::Spell => "self",
        EffectOrigin::SpellLike { actor_id, .. } => actor_id.as_str(),
    })
}

impl Engine {
    /// Collect every source-dependent adjustment for `target`'s `save`
    /// against `cast`.  Each component applies its own eligibility rule
    /// (school, descriptor, origin, class state), so callers need not filter.
    pub(crate) fn spell_save_adjustments(
        &self,
        d: &CharacterDraft,
        target: &str,
        cast: &CastEffect,
        save: SaveKind,
    ) -> Result<SpellSaveAdjustments, String> {
        if save == SaveKind::None {
            return Ok(SpellSaveAdjustments::default());
        }
        let source = spell_source_actor(cast);
        Ok(SpellSaveAdjustments {
            psychic_aura: self.divine_mind_effect_save_bonus(d, target, &cast.spell, save)?,
            class_spell: self.class_spell_save_bonus(d, target, &cast.spell, save)?,
            spellgrace: self.spellgrace_save_delta(d, target, &cast.origin, save)?,
            arcane_resistance: self.hexblade_arcane_resistance(d, target, save)?,
            elemental_mastery: self.wu_jen_mastery_save_delta(
                d,
                target,
                &cast.spell,
                &cast.origin,
                save,
            )?,
            natures_lure: self.resist_natures_lure_bonus(d, target, &cast.origin, save)?,
            courage: self.courage_spell_save_bonus(d, target, &cast.spell, save)?,
            devotion: self.companion_spell_save_bonus(d, target, &cast.spell, save)?,
            spirit_resistance: self.spirit_blessing_save_delta(
                d,
                target,
                save,
                cast.caster_spirit,
            )?,
            alignment_resistance: crate::divine_mind::alignment_save_delta(
                d, target, source, save,
            )?,
            familiar_resistance: crate::augment_familiar::resistance_delta(d, target, save)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn familiar_resistance_is_not_counted_twice() {
        // save_bonus already contains the familiar's +2; the spell adjustment
        // must add only the excess of a higher resistance source.
        let only_familiar = SpellSaveAdjustments {
            familiar_resistance: 2,
            ..Default::default()
        };
        assert_eq!(only_familiar.over_save_bonus().unwrap(), 0);
        let higher_spirit = SpellSaveAdjustments {
            familiar_resistance: 2,
            spirit_resistance: 4,
            ..Default::default()
        };
        assert_eq!(higher_spirit.over_save_bonus().unwrap(), 2);
    }

    #[test]
    fn morale_and_resistance_take_the_highest_while_class_bonuses_stack() {
        let adj = SpellSaveAdjustments {
            class_spell: 2,
            spellgrace: 1,
            arcane_resistance: 3,
            natures_lure: 4,
            courage: 1,
            devotion: 3,
            alignment_resistance: 2,
            ..Default::default()
        };
        assert_eq!(adj.class_bonus(), 6);
        assert_eq!(adj.morale(), 3);
        assert_eq!(adj.resistance(), 2);
        assert_eq!(adj.over_save_bonus().unwrap(), 6 + 4 + 3 + 2);
    }

    #[test]
    fn over_save_bonus_overflow_returns_structured_error() {
        let stacked_class_overflow = SpellSaveAdjustments {
            psychic_aura: i32::MAX,
            class_spell: 1,
            ..Default::default()
        };
        let err = stacked_class_overflow
            .over_save_bonus()
            .expect_err("class bonus overflow must fail cleanly");
        assert!(matches!(err, EngineError::ArithmeticOverflow(_)));
        assert_eq!(
            err.decision_status(),
            pcgen_core::build::DecisionStatus::Failed
        );

        let natures_lure_overflow = SpellSaveAdjustments {
            class_spell: i32::MAX,
            natures_lure: 1,
            ..Default::default()
        };
        let err = natures_lure_overflow
            .over_save_bonus()
            .expect_err("natures_lure addition overflow must fail cleanly");
        assert!(matches!(err, EngineError::ArithmeticOverflow(_)));
    }
}
