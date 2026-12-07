//! Weapon attack entry points, phase orchestration for `weapon_hit_with_delivery`,
//! and Phase 1 preparation (ranged bounds validation, Fate mantle melee
//! consumption, weapon mode/unarmed classification, dice & reach validation).

use super::conditions::{condition, require_attention};
use super::confusion::{require_confused_opportunity, require_confused_weapon_target};
use super::weapon_damage::{CriticalOutcome, WeaponTraitsOutcome};
use super::weapon_precision::PrecisionOutcome;
use super::weapon_roll::AttackModifiers;
use crate::{
    class_play::PlayResult, CharacterDraft, CharacterSnapshot, Engine, EngineError, EngineResult,
};
use pcgen_core::{class_play::*, combat::*, tactics::MeleeStrike};

pub(crate) struct WeaponDeliveryContext<'a> {
    pub strike: &'a MeleeStrike,
    pub iterative: i32,
    pub flurry_attack: bool,
    pub setup: &'a WeaponSetup,
    pub eq: &'a pcgen_core::EquipmentDefinition,
    pub manufactured_off_hand: bool,
    pub natural: Option<(bool, bool)>,
    pub ranged: Option<&'a RangedWeaponTerms>,
}

pub(crate) struct WeaponHitOutcome {
    pub state: ClassPlay,
    pub ledger: Option<pcgen_core::encounter_ledger::EncounterLedger>,
    pub hit: bool,
    pub facts: Vec<String>,
}

pub(super) struct PreparedWeaponAttack {
    pub granted_fate: i32,
    pub snap: CharacterSnapshot,
    pub unarmed: bool,
    pub monk_unarmed: bool,
    pub default_nonlethal: bool,
    pub nonlethal_weapon: bool,
    pub mode_penalty: i32,
    pub monk_dice: Option<(i64, i64)>,
    pub dice_count: i64,
    pub dice_sides: i64,
    pub distance_feet: u32,
    pub target_body: TargetBody,
    pub target_creature_type: String,
}

pub(super) struct WeaponHitResolution<'a> {
    pub prepared: &'a PreparedWeaponAttack,
    pub modifiers: &'a AttackModifiers,
    pub crit: &'a CriticalOutcome,
    pub traits_outcome: &'a WeaponTraitsOutcome,
    pub precision: &'a PrecisionOutcome,
}

fn validate_ranged_terms(terms: &RangedWeaponTerms) -> EngineResult<()> {
    if terms.range_increment == 0
        || !(1..=10).contains(&terms.maximum_increments)
        || terms.cover_bonus > 100
        || terms.visual_concealment > 50
        || terms.nonvisual_concealment > 50
        || terms
            .concealment_die
            .is_some_and(|die| !(1..=100).contains(&die))
        || terms
            .incorporeal_die
            .is_some_and(|die| !(1..=100).contains(&die))
    {
        return Err(EngineError::invalid_input(
            "Supply bounded actual ranged weapon geometry, cover and independent percentile facts",
        ));
    }
    Ok(())
}

fn parse_weapon_dice(text: &str) -> EngineResult<(i64, i64)> {
    let (n, s) = text
        .split_once('d')
        .ok_or_else(|| EngineError::rule_data("Weapon dice unavailable"))?;
    let n = n
        .parse::<i64>()
        .map_err(|_| EngineError::rule_data("Invalid weapon dice"))?;
    let s = s
        .parse::<i64>()
        .map_err(|_| EngineError::rule_data("Invalid weapon die"))?;
    if !(1..=100).contains(&n) || !(2..=100).contains(&s) {
        return Err(EngineError::invalid_input("Unsupported weapon dice"));
    }
    Ok((n, s))
}

fn consume_fate_mantle_melee(
    d: &CharacterDraft,
    strike: &MeleeStrike,
    ranged: Option<&RangedWeaponTerms>,
) -> EngineResult<(CharacterDraft, i32)> {
    let mut fate_context = d.clone();
    let granted_fate = if let Some(declaration) = d
        .encounter_ledger
        .fate_mantle_melee()
        .filter(|declaration| ranged.is_none() && declaration.target == strike.target)
    {
        if declaration.seconds != d.class_play.scene.encounter.seconds {
            return Err(EngineError::rule_failure(
                "Renew or clear the stale Fate granted melee declaration after scene time changes",
            ));
        }
        if d.class_play
            .combat
            .tactics
            .next_lucky_attack
            .as_ref()
            .is_some_and(|queued| {
                queued.target == strike.target
                    && queued.phase == pcgen_core::tactics::LuckyAttackPhase::Attack
            })
        {
            return Err(EngineError::needs_ruling("Fate granted melee plus a selected-die reroll needs explicit die-selection ordering; resolve these choices independently"));
        }
        if !(1..=20).contains(&strike.roll) {
            return Err(EngineError::invalid_input(
                "Fate granted melee requires an actual attack d20",
            ));
        }
        let event = format!("fate-melee:{}:{}", d.class_play.revision, strike.target);
        let bonus = crate::fate_granted::consume(
            d,
            &mut fate_context.class_play,
            &declaration.class_id,
            &event,
            strike.roll,
            &declaration.source,
        )?;
        fate_context.encounter_ledger.set_fate_mantle_melee(None);
        bonus
    } else {
        0
    };
    Ok((fate_context, granted_fate))
}

fn classify_weapon_mode(
    d: &CharacterDraft,
    setup: &WeaponSetup,
    eq: &pcgen_core::EquipmentDefinition,
    natural: Option<(bool, bool)>,
) -> (bool, bool, bool, bool, i32) {
    let unarmed_tag = eq.name.eq_ignore_ascii_case("Unarmed Strike")
        || eq
            .type_tags
            .iter()
            .any(|tag| tag.eq_ignore_ascii_case("Unarmed"));
    let monk_unarmed = unarmed_tag && d.level_in_class("Monk") > 0;
    let default_nonlethal = eq
        .type_tags
        .iter()
        .any(|tag| tag.eq_ignore_ascii_case("Nonlethal"))
        || unarmed_tag && !monk_unarmed;
    let nonlethal_weapon = if natural.is_none() {
        d.class_play
            .combat
            .tactics
            .weapon_nonlethal_modes
            .get(&setup.equipment)
            .copied()
            .unwrap_or(default_nonlethal)
    } else {
        default_nonlethal
    };
    let mode_penalty = if nonlethal_weapon != default_nonlethal && !monk_unarmed {
        4
    } else {
        0
    };
    let unarmed = natural.is_none() && unarmed_tag;
    (
        unarmed,
        monk_unarmed,
        default_nonlethal,
        nonlethal_weapon,
        mode_penalty,
    )
}

impl Engine {
    fn prepare_weapon_attack(
        &self,
        d: &CharacterDraft,
        ctx: &WeaponDeliveryContext<'_>,
    ) -> EngineResult<(CharacterDraft, PreparedWeaponAttack)> {
        if let Some(terms) = ctx.ranged {
            validate_ranged_terms(terms)?;
        }
        let (fate_context, granted_fate) = consume_fate_mantle_melee(d, ctx.strike, ctx.ranged)?;
        let d = &fate_context;
        require_attention(d)?;
        let (unarmed, monk_unarmed, default_nonlethal, nonlethal_weapon, mode_penalty) =
            classify_weapon_mode(d, ctx.setup, ctx.eq, ctx.natural);

        if d.class_play
            .combat
            .tactics
            .confusion_opportunity_target
            .as_deref()
            == Some(ctx.strike.target.as_str())
        {
            require_confused_opportunity(d, &ctx.strike.target)?;
        } else {
            crate::monk_actions::require_action_available(d)?;
            require_confused_weapon_target(d, &ctx.strike.target)?;
        }
        if ctx.ranged.is_some() {
            crate::monk_actions::require_same_plane(&d.class_play, "self", &ctx.strike.target)?;
        } else {
            crate::ninja_ghost::require_attack_plane(&d.class_play, &ctx.strike.target)?;
        }
        if crate::monk_actions::stunning_fist_declaration_active(&d.class_play, &d.encounter_ledger)
            && d.class_play
                .combat
                .tactics
                .stunning_fist
                .as_ref()
                .is_some_and(|pending| pending.target == ctx.strike.target)
            && !unarmed
        {
            return Err(EngineError::rule_failure(
                "The declared Stunning Fist attack must be unarmed",
            ));
        }
        let snap = self.evaluate(d);
        if !snap.is_available() {
            return Err(EngineError::missing_evidence(snap.diagnostics.join("; ")));
        }
        let monk_dice = if unarmed {
            self.monk_unarmed_damage_dice(d, snap.size_rank)?
        } else {
            None
        };
        let (dice_count, dice_sides) = match monk_dice {
            Some(dice) => dice,
            None => parse_weapon_dice(
                ctx.eq
                    .damage
                    .as_deref()
                    .ok_or_else(|| EngineError::rule_data("Weapon damage unavailable"))?,
            )?,
        };
        if !(dice_count..=dice_count * dice_sides).contains(&ctx.strike.weapon_dice_roll)
            || !(1..=20).contains(&ctx.strike.roll)
        {
            return Err(EngineError::invalid_input(format!(
                "Supply weapon dice total {dice_count}–{} and d20 1–20",
                dice_count * dice_sides
            )));
        }
        let origin = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        if condition(&d.class_play, "self", "fascinated")
            || condition(&d.class_play, "self", "paralyzed")
            || condition(&d.class_play, "self", "panicked")
        {
            return Err(EngineError::rule_failure(
                "This condition prevents channeling a melee attack",
            ));
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get(&ctx.strike.target)
            .ok_or_else(|| EngineError::missing_evidence("Unknown weapon target"))?;
        crate::necromancy::require_actor(&d.class_play, &ctx.strike.target)?;
        let distance_feet = crate::targeting::distance(origin, actor);
        let out_of_reach = match ctx.ranged {
            Some(terms) => distance_feet / terms.range_increment >= terms.maximum_increments,
            None => distance_feet > origin.touch_reach_feet,
        };
        if actor.dead
            || out_of_reach
            || !matches!(actor.path, TargetPath::Clear | TargetPath::Obscured)
        {
            return Err(EngineError::rule_failure(
                "Weapon target blocked, dead or beyond reach",
            ));
        }
        if condition(&d.class_play, &ctx.strike.target, "paralyzed") {
            crate::necromancy::score(&d.class_play, &ctx.strike.target, "DEX")?;
        }
        if crate::spirit_form::active(&d.class_play)
            && !crate::spirit_form::incorporeal(&d.class_play, &ctx.strike.target)
        {
            return Err(EngineError::rule_failure("Spirit Form has no Strength against corporeal targets and cannot make this physical weapon attack; use its dedicated spirit touch when supported"));
        }
        let prepared = PreparedWeaponAttack {
            granted_fate,
            snap,
            unarmed,
            monk_unarmed,
            default_nonlethal,
            nonlethal_weapon,
            mode_penalty,
            monk_dice,
            dice_count,
            dice_sides,
            distance_feet,
            target_body: actor.body,
            target_creature_type: actor.creature_type.clone(),
        };
        Ok((fate_context, prepared))
    }

    pub(crate) fn weapon_hit(
        &self,
        d: &CharacterDraft,
        strike: &MeleeStrike,
        iterative: i32,
    ) -> EngineResult<WeaponHitOutcome> {
        self.weapon_hit_in_routine(d, strike, iterative, false)
    }

    pub(crate) fn weapon_hit_in_routine(
        &self,
        d: &CharacterDraft,
        strike: &MeleeStrike,
        iterative: i32,
        flurry_attack: bool,
    ) -> EngineResult<WeaponHitOutcome> {
        let setup = d
            .class_play
            .combat
            .combat_state
            .weapon
            .as_ref()
            .ok_or_else(|| {
                EngineError::missing_evidence("Save a weapon setup before channeling")
            })?;
        if crate::druid_actions::equipment_is_melded(d, &setup.equipment) {
            return Err(EngineError::rule_failure(
                "The selected weapon is melded into the Wild Shape and cannot be used",
            ));
        }
        let eq = self
            .pack()
            .equipment
            .get(&setup.equipment)
            .ok_or_else(|| EngineError::rule_data("Weapon definition unavailable"))?;
        self.weapon_hit_with_delivery(
            d,
            &WeaponDeliveryContext {
                strike,
                iterative,
                flurry_attack,
                setup,
                eq,
                manufactured_off_hand: false,
                natural: None,
                ranged: None,
            },
        )
    }

    pub(crate) fn weapon_hit_with_delivery(
        &self,
        d: &CharacterDraft,
        ctx: &WeaponDeliveryContext<'_>,
    ) -> EngineResult<WeaponHitOutcome> {
        // Phase 1: Validate request, consume Fate mantle melee declaration, evaluate snapshot & geometry.
        let (fate_context, prepared) = self.prepare_weapon_attack(d, ctx)?;
        let d = &fate_context;

        // Phase 2: Compute target AC and total attack modifiers.
        let modifiers = self.compute_attack_modifiers(d, ctx, &prepared)?;

        // Phase 3: Commit attack roll, consume one-shot queues, and evaluate concealment/incorporeal misses.
        let mut commit = self.commit_weapon_attack_roll(d, ctx, &prepared, &modifiers)?;
        let hit_resolution = self.resolve_hit_defenses(d, ctx, &modifiers, &mut commit)?;
        if !hit_resolution.hit {
            self.resolve_stunning_fist(
                d,
                &mut commit.state,
                &commit.ledger,
                crate::monk_actions::StunningFistHit {
                    target: &ctx.strike.target,
                    damaging_hit: false,
                    unarmed: prepared.unarmed,
                    qualifying_sneak: false,
                },
                &mut commit.facts,
            )?;
            crate::monk_actions::resolve_declared_blow(
                &mut commit.state,
                &mut commit.ledger,
                d.level_in_class("Monk"),
                &ctx.strike.target,
                false,
                &mut commit.facts,
            )?;
            commit.facts.push("Weapon missed; no spell delivery".into());
            return Ok(WeaponHitOutcome {
                state: commit.state,
                ledger: Some(commit.ledger),
                hit: false,
                facts: commit.facts,
            });
        }

        // Phase 4: Critical confirmation, Strength damage, DR-bypass weapon traits, favored enemy.
        let crit =
            self.resolve_critical_hit(d, ctx, &prepared, &modifiers, &hit_resolution, &mut commit)?;
        let traits_outcome =
            self.build_weapon_traits_and_favored_enemy(d, ctx, &prepared, &mut commit)?;

        // Phase 5: Precision damage (Skirmish, Sudden Strike, Sneak Attack), Spellthief & Ambush substitutions.
        let precision = self.resolve_weapon_precision(d, ctx, &prepared, &mut commit)?;

        let hit_context = WeaponHitResolution {
            prepared: &prepared,
            modifiers: &modifiers,
            crit: &crit,
            traits_outcome: &traits_outcome,
            precision: &precision,
        };

        // Phase 6: Final physical damage, DR mitigation, poison hit, mantle energy, and HP application.
        let amount = self.resolve_and_apply_weapon_damage(d, ctx, &hit_context, &mut commit)?;

        // Phase 7: Post-damage hit riders (Burning Link, Devoted Inquisitor, Lacerate, Lurk augments, Monk/Spellthief).
        self.resolve_weapon_hit_riders(d, ctx, &hit_context, amount, &mut commit)?;

        commit
            .facts
            .push("Weapon hit; touch-spell resolution is independent of physical DR".into());
        Ok(WeaponHitOutcome {
            state: commit.state,
            ledger: Some(commit.ledger),
            hit: true,
            facts: commit.facts,
        })
    }

    /// One ordinary melee weapon attack. No spell is cast or delivered by this
    /// action; attack modifiers and weapon damage share the combat resolver.
    pub fn melee_weapon_attack(
        &self,
        d: &CharacterDraft,
        strike: &MeleeStrike,
    ) -> EngineResult<PlayResult> {
        crate::native_charge::require_attack_action(d)?;
        let mut working = d.clone();
        crate::reactive_actions::spend_standard_action(
            &mut working.class_play,
            &working.encounter_ledger,
        )?;
        let mut result = self.resolve_melee_attack_without_action(&working, strike)?;
        result.facts.push("One standard attack action recorded when actual-turn tracking is active, including a miss.".into());
        Ok(result)
    }

    /// Caller supplies the action/reaction budget. Do not expose this as an
    /// ordinary attack entry point: opportunity attacks spend their own ledger.
    pub(crate) fn resolve_melee_attack_without_action(
        &self,
        d: &CharacterDraft,
        strike: &MeleeStrike,
    ) -> EngineResult<PlayResult> {
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self first"))?;
        if actor.dead || actor.unconscious || crate::bard::fascinated(d, "self") {
            return Err(EngineError::rule_failure(
                "A conscious, unfascinated attacker is required",
            ));
        }
        let mut outcome = self.weapon_hit(d, strike, 0)?;
        outcome
            .facts
            .push("One melee attack resolved; no spell delivered.".into());
        let mut res = crate::feature_resolution::finish(outcome.state, outcome.hit, outcome.facts)?;
        res.ledger = outcome.ledger;
        Ok(res)
    }
}

#[cfg(test)]
mod weapon_attack_tests {
    use super::*;

    #[test]
    fn weapon_dice_parser_returns_structured_engine_errors() {
        assert_eq!(parse_weapon_dice("2d6"), Ok((2, 6)));
        assert!(matches!(
            parse_weapon_dice("invalid"),
            Err(EngineError::RuleData(_))
        ));
        assert!(matches!(
            parse_weapon_dice("0d6"),
            Err(EngineError::InvalidInput(_))
        ));
        assert!(matches!(
            parse_weapon_dice("1d1"),
            Err(EngineError::InvalidInput(_))
        ));
    }

    #[test]
    fn ranged_terms_validator_rejects_out_of_bounds_inputs() {
        let bad = RangedWeaponTerms {
            range_increment: 0,
            maximum_increments: 5,
            target_in_melee: false,
            cover_bonus: 0,
            visual_concealment: 0,
            nonvisual_concealment: 0,
            concealment_die: None,
            incorporeal_die: None,
            sudden_strike_cost: 0,
        };
        assert!(matches!(
            validate_ranged_terms(&bad),
            Err(EngineError::InvalidInput(_))
        ));
    }
}
