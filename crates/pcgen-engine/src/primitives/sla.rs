//! Shared SLA / Supernatural / Invocation activation pipeline helpers:
//! target presence & touch geometry, Concentration checks, Spell Resistance,
//! and saving throws delegating to `Engine::effective_save_bonus` +
//! `SpellSaveAdjustments`.

use crate::{
    class_play::PlayResult, spell_saves::SpellSaveAdjustments, CharacterDraft, CharacterSnapshot,
    Engine, EngineError, EngineResult,
};
use pcgen_core::{
    class_play::{ClassPlay, SceneActor, TargetPath},
    magic::SaveKind,
};

/// Validates that `target` is registered in `state.scene.actors`.
pub fn validate_target_present<'a>(
    state: &'a ClassPlay,
    target: &str,
    missing_message: &str,
) -> EngineResult<&'a SceneActor> {
    state
        .scene
        .actors
        .get(target)
        .ok_or_else(|| EngineError::missing_evidence(missing_message))
}

/// Validates that a d20 roll lies in `1..=20`.
pub fn validate_d20(die: u32, message: &str) -> EngineResult<u32> {
    if (1..=20).contains(&die) {
        Ok(die)
    } else {
        Err(EngineError::invalid_input(message))
    }
}

/// How willingness is verified for touch delivery on a non-self recipient.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchWillingness {
    /// No willingness check (e.g., offensive touch attacks).
    Any,
    /// `recipient.willing()` (`willing || unconscious`).
    WillingOrUnconscious,
    /// Explicit `recipient.willing` flag only.
    ExplicitOnly,
}

/// Validates willingness, touch reach, and line of effect for a touch delivery
/// from `caster` to `recipient`.
pub fn validate_touch_geometry(
    caster: &SceneActor,
    recipient: &SceneActor,
    willingness: TouchWillingness,
    message: &str,
) -> EngineResult<()> {
    let willing_ok = match willingness {
        TouchWillingness::Any => true,
        TouchWillingness::WillingOrUnconscious => recipient.willing(),
        TouchWillingness::ExplicitOnly => recipient.willing,
    };
    if !willing_ok
        || crate::targeting::distance(caster, recipient) > caster.touch_reach_feet
        || !matches!(recipient.path, TargetPath::Clear | TargetPath::Obscured)
    {
        return Err(EngineError::rule_failure(message));
    }
    Ok(())
}

/// Request for a shared Concentration check against a target DC.
#[derive(Debug, Clone, Copy)]
pub struct ConcentrationCheckRequest<'a> {
    pub die: u32,
    pub dc: i64,
    pub event: &'a str,
    pub source: &'a str,
    pub combat_casting: bool,
}

/// Typed outcome of a Concentration check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConcentrationOutcome {
    pub die: u32,
    pub total: i64,
    pub dc: i64,
    pub passed: bool,
}

/// Resolves a Concentration check through `Engine::actual_concentration_total`,
/// triggering attempt hooks (`Weaken Heart`, `Fate`, `Repose`, `Combat Casting`).
pub fn resolve_concentration_check(
    engine: &Engine,
    d: &CharacterDraft,
    state: &mut ClassPlay,
    request: ConcentrationCheckRequest<'_>,
    facts: &mut Vec<String>,
) -> EngineResult<ConcentrationOutcome> {
    let die = validate_d20(
        request.die,
        "An actual Concentration attempt needs a d20 from 1 to 20",
    )?;
    let total = engine
        .actual_concentration_total(
            d,
            state,
            crate::concentration::ConcentrationRoll {
                die,
                event: request.event,
                source: request.source,
                combat_casting: request.combat_casting,
            },
            facts,
        )
        .map_err(EngineError::from_legacy)?;
    Ok(ConcentrationOutcome {
        die,
        total,
        dc: request.dc,
        passed: total >= request.dc,
    })
}

/// Computes the Spell Penetration / Greater Spell Penetration feat bonus for `d`.
pub fn spell_penetration_feat_bonus(
    engine: &Engine,
    d: &CharacterDraft,
    snapshot: &CharacterSnapshot,
) -> i32 {
    let has = |name: &str| {
        engine.pack().entities.iter().any(|entity| {
            entity.name.eq_ignore_ascii_case(name)
                && (crate::effects::ability_matches_draft(engine.pack(), d, entity)
                    || snapshot.active_abilities.contains(&entity.id.key))
        })
    };
    2 * i32::from(has("Spell Penetration")) + 2 * i32::from(has("Greater Spell Penetration"))
}

/// Request for a Spell Resistance / SR-style Spell Immunity check.
#[derive(Debug, Clone, Copy)]
pub struct SrCheckRequest<'a> {
    pub target: &'a str,
    pub caster_level: i32,
    pub penetration_bonus: i32,
    pub sr_die: Option<u32>,
    pub resistance_lowered: bool,
    pub missing_die_message: &'a str,
}

/// Typed outcome of a Spell Resistance check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SrOutcome {
    /// Target is `"self"`, voluntarily lowered SR, or has neither SR nor SR-style immunity.
    NotApplicable,
    /// Target has active SR-style spell immunity (cannot be overcome by caster-level checks).
    BlockedBySpellImmunity,
    /// Numeric SR check resolved (`1d20 + caster_level + penetration_bonus >= target_sr`;
    /// natural 1/20 are not automatic).
    Checked {
        die: u32,
        caster_level: i32,
        penetration_bonus: i32,
        total: i64,
        target_sr: u32,
        penetrated: bool,
    },
}

/// Resolves an SR-style Spell Immunity / numeric Spell Resistance check against `target`.
pub fn resolve_sr_check(
    engine: &Engine,
    d: &CharacterDraft,
    request: SrCheckRequest<'_>,
) -> EngineResult<SrOutcome> {
    if request.target == "self" || request.resistance_lowered {
        return Ok(SrOutcome::NotApplicable);
    }
    let defense = engine
        .encounter_spell_defenses(d, request.target)
        .map_err(EngineError::from_legacy)?;
    if engine
        .encounter_protections(d, request.target)
        .map_err(EngineError::from_legacy)?
        .spell_immunity
    {
        return Ok(SrOutcome::BlockedBySpellImmunity);
    }
    if defense.spell_resistance == 0 {
        return Ok(SrOutcome::NotApplicable);
    }
    let die = request
        .sr_die
        .filter(|roll| (1..=20).contains(roll))
        .ok_or_else(|| EngineError::invalid_input(request.missing_die_message))?;
    let total = i64::from(die)
        .checked_add(i64::from(request.caster_level))
        .and_then(|value| value.checked_add(i64::from(request.penetration_bonus)))
        .ok_or_else(|| EngineError::overflow("Spell resistance check total overflow"))?;
    Ok(SrOutcome::Checked {
        die,
        caster_level: request.caster_level,
        penetration_bonus: request.penetration_bonus,
        total,
        target_sr: defense.spell_resistance,
        penetrated: total >= i64::from(defense.spell_resistance),
    })
}

/// Request for a saving throw resolved via `Engine::effective_save_bonus`
/// plus conditional [`SpellSaveAdjustments`].
#[derive(Debug, Clone, Copy)]
pub struct SaveCheckRequest<'a> {
    pub target: &'a str,
    pub kind: SaveKind,
    pub dc: i64,
    pub die: Option<u32>,
    pub adjustments: SpellSaveAdjustments,
    pub missing_die_message: &'a str,
}

/// Typed outcome of a saving throw against a DC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SaveOutcome {
    pub die: u32,
    pub base_bonus: i32,
    pub conditional_bonus: i32,
    pub total_bonus: i32,
    pub dc: i64,
    pub saved: bool,
}

/// Resolves a saving throw against `request.dc`, delegating the unconditional bonus
/// to [`Engine::effective_save_bonus`] and adding [`SpellSaveAdjustments::over_save_bonus`].
pub fn resolve_save_vs_dc(
    engine: &Engine,
    d: &CharacterDraft,
    request: SaveCheckRequest<'_>,
) -> EngineResult<SaveOutcome> {
    let die = request
        .die
        .filter(|roll| (1..=20).contains(roll))
        .ok_or_else(|| EngineError::invalid_input(request.missing_die_message))?;
    let base_bonus = engine
        .effective_save_bonus(d, request.target, request.kind)
        .map_err(EngineError::from_legacy)?;
    let conditional_bonus = request.adjustments.over_save_bonus()?;
    let total_bonus = base_bonus
        .checked_add(conditional_bonus)
        .ok_or_else(|| EngineError::overflow("Saving throw bonus overflow"))?;
    let saved = crate::feature_resolution::saving_throw_succeeds(
        d,
        request.target,
        die,
        total_bonus,
        request.dc,
    );
    Ok(SaveOutcome {
        die,
        base_bonus,
        conditional_bonus,
        total_bonus,
        dc: request.dc,
        saved,
    })
}

/// Finalizes an encounter state transition via [`crate::feature_resolution::finish`],
/// returning a typed [`EngineResult<PlayResult>`].
pub fn finish_checked(
    state: ClassPlay,
    success: bool,
    facts: Vec<String>,
) -> EngineResult<PlayResult> {
    crate::feature_resolution::finish(state, success, facts).map_err(EngineError::from_legacy)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_core::class_play::{Protections, SpellDefenses};

    fn empty_engine() -> Engine {
        let mut pack = pcgen_core::CompiledRulePack::default();
        let mut conc = pcgen_core::domain::SkillDefinition::new("Concentration", "Concentration");
        conc.key_stat = Some("CON".into());
        pack.skills.insert("Concentration".into(), conc);
        Engine::new(pack)
    }

    fn test_actor(x: i32) -> SceneActor {
        SceneActor {
            body: pcgen_core::class_play::TargetBody::Living,
            creature_type: "humanoid".into(),
            dead: false,
            allied: true,
            willing: true,
            unconscious: false,
            x,
            y: 0,
            space: 5,
            touch_reach_feet: 5,
            path: TargetPath::Clear,
        }
    }

    fn base_draft() -> CharacterDraft {
        let mut d = CharacterDraft::default();
        d.stats.insert("CON".into(), 14);
        d.skills.insert("Concentration".into(), 5.0);
        d.class_play
            .scene
            .actors
            .insert("self".into(), test_actor(0));
        d.class_play
            .scene
            .actors
            .insert("ally".into(), test_actor(5));
        d.class_play.scene.defenses.insert(
            "ally".into(),
            SpellDefenses {
                fortitude: 6,
                reflex: 4,
                will: 5,
                spell_resistance: 18,
            },
        );
        d.class_play
            .scene
            .protections
            .insert("ally".into(), Protections::default());
        d
    }

    #[test]
    fn target_presence_d20_and_touch_geometry_validate_cleanly() {
        let mut d = base_draft();
        let caster = validate_target_present(&d.class_play, "self", "Register self")
            .expect("self actor present");
        let ally = validate_target_present(&d.class_play, "ally", "Register ally")
            .expect("ally actor present");
        assert!(validate_touch_geometry(
            caster,
            ally,
            TouchWillingness::ExplicitOnly,
            "out of reach"
        )
        .is_ok());

        let missing = validate_target_present(&d.class_play, "ghost", "Unknown target")
            .expect_err("unregistered target must return MissingEvidence");
        assert_eq!(missing, EngineError::missing_evidence("Unknown target"));

        assert_eq!(validate_d20(1, "bad d20"), Ok(1));
        assert_eq!(validate_d20(20, "bad d20"), Ok(20));
        assert_eq!(
            validate_d20(21, "bad d20"),
            Err(EngineError::invalid_input("bad d20"))
        );

        // Unconscious creature is accepted by WillingOrUnconscious, rejected by ExplicitOnly.
        if let Some(actor) = d.class_play.scene.actors.get_mut("ally") {
            actor.willing = false;
            actor.unconscious = true;
        }
        let caster = validate_target_present(&d.class_play, "self", "self").expect("self");
        let ally = validate_target_present(&d.class_play, "ally", "ally").expect("ally");
        assert!(validate_touch_geometry(
            caster,
            ally,
            TouchWillingness::WillingOrUnconscious,
            "touch rejected"
        )
        .is_ok());
        assert!(validate_touch_geometry(
            caster,
            ally,
            TouchWillingness::ExplicitOnly,
            "explicit willingness required"
        )
        .is_err());
        assert!(validate_touch_geometry(caster, ally, TouchWillingness::Any, "any").is_ok());
    }

    #[test]
    fn resolve_concentration_sr_and_save_primitives_work_end_to_end() {
        let engine = empty_engine();
        let mut d = base_draft();
        let mut state = d.class_play.clone();
        let mut facts = Vec::new();

        // Concentration check: 5 ranks + 2 CON + die 11 = 18 vs DC 18.
        let conc = resolve_concentration_check(
            &engine,
            &d,
            &mut state,
            ConcentrationCheckRequest {
                die: 11,
                dc: 18,
                event: "test:conc",
                source: "Unit test SLA",
                combat_casting: false,
            },
            &mut facts,
        )
        .expect("concentration check resolves");
        assert_eq!(conc.total, 18);
        assert!(conc.passed);

        // Spell resistance: self & lowered are NotApplicable; numeric check respects no auto 20.
        let self_sr = resolve_sr_check(
            &engine,
            &d,
            SrCheckRequest {
                target: "self",
                caster_level: 5,
                penetration_bonus: 0,
                sr_die: None,
                resistance_lowered: false,
                missing_die_message: "need SR die",
            },
        )
        .expect("self SR skipped");
        assert_eq!(self_sr, SrOutcome::NotApplicable);

        let sr_pass = resolve_sr_check(
            &engine,
            &d,
            SrCheckRequest {
                target: "ally",
                caster_level: 8,
                penetration_bonus: 2,
                sr_die: Some(8),
                resistance_lowered: false,
                missing_die_message: "need SR die",
            },
        )
        .expect("SR check succeeds at 18 vs 18");
        assert_eq!(
            sr_pass,
            SrOutcome::Checked {
                die: 8,
                caster_level: 8,
                penetration_bonus: 2,
                total: 18,
                target_sr: 18,
                penetrated: true,
            }
        );

        let missing_sr_die = resolve_sr_check(
            &engine,
            &d,
            SrCheckRequest {
                target: "ally",
                caster_level: 8,
                penetration_bonus: 0,
                sr_die: None,
                resistance_lowered: false,
                missing_die_message: "need SR die",
            },
        )
        .expect_err("missing SR die must fail");
        assert_eq!(missing_sr_die, EngineError::invalid_input("need SR die"));

        if let Some(prot) = d.class_play.scene.protections.get_mut("ally") {
            prot.spell_immunity = true;
        }
        let immune = resolve_sr_check(
            &engine,
            &d,
            SrCheckRequest {
                target: "ally",
                caster_level: 20,
                penetration_bonus: 4,
                sr_die: Some(20),
                resistance_lowered: false,
                missing_die_message: "need SR die",
            },
        )
        .expect("spell immunity blocks SR");
        assert_eq!(immune, SrOutcome::BlockedBySpellImmunity);

        // Save vs DC delegating to effective_save_bonus (+6 Fort) + SpellSaveAdjustments (+2 spirit).
        let save = resolve_save_vs_dc(
            &engine,
            &d,
            SaveCheckRequest {
                target: "ally",
                kind: SaveKind::Fortitude,
                dc: 18,
                die: Some(10),
                adjustments: SpellSaveAdjustments {
                    spirit_resistance: 2,
                    ..Default::default()
                },
                missing_die_message: "need Fort die",
            },
        )
        .expect("save check resolves");
        assert_eq!(save.base_bonus, 6);
        assert_eq!(save.conditional_bonus, 2);
        assert_eq!(save.total_bonus, 8);
        assert!(save.saved);

        // Natural 1 fails even with high total, natural 20 always succeeds.
        let nat1 = resolve_save_vs_dc(
            &engine,
            &d,
            SaveCheckRequest {
                target: "ally",
                kind: SaveKind::Fortitude,
                dc: 2,
                die: Some(1),
                adjustments: SpellSaveAdjustments::default(),
                missing_die_message: "need Fort die",
            },
        )
        .expect("nat 1 save resolves");
        assert!(!nat1.saved);

        let nat20 = resolve_save_vs_dc(
            &engine,
            &d,
            SaveCheckRequest {
                target: "ally",
                kind: SaveKind::Fortitude,
                dc: 50,
                die: Some(20),
                adjustments: SpellSaveAdjustments::default(),
                missing_die_message: "need Fort die",
            },
        )
        .expect("nat 20 save resolves");
        assert!(nat20.saved);

        let snapshot = engine.evaluate(&d);
        assert_eq!(spell_penetration_feat_bonus(&engine, &d, &snapshot), 0);
        let finished = finish_checked(state, true, vec!["ok".into()]).expect("finish succeeds");
        assert!(finished.success);
        assert_eq!(finished.state.revision, d.class_play.revision + 1);
    }
}
