//! Dragon #344 pp.102-103: Dazzling Strike and Ring the Ear.
use crate::rogue_strike::precision_pipeline::{
    ambush_hit_eligible, checked_expiry, evaluate_available_checked, finish_play,
    has_dragon344_feat, has_pack_feat, registered_actor, validate_ambush_queue_budget,
    validate_d20, validate_source_text, AmbushDiceCost, OptionExt,
};
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{ambush::AmbushPrecisionPool, class_play::ClassPlay, sensory_ambush::*};
use pcgen_engine_core::play_queries::sensory_ambush::live;

fn source(value: &str) -> bool {
    validate_source_text(value, 4000, "invalid source").is_ok()
}

/// A real named-condition cure ends its source, preserving the paid attack and
/// save evidence instead of allowing a removed generic flag to reappear.
pub(crate) fn end_conditions(
    state: &mut ClassPlay,
    target: &str,
    names: &[&str],
    reason: &str,
) -> usize {
    let now = state.scene.encounter.seconds;
    let mut count = 0;
    for effect in &mut state.martial_stealth.sensory_ambush_effects {
        let name = match effect.kind {
            SensoryAmbushKind::DazzlingStrike => "dazzled",
            SensoryAmbushKind::RingTheEar => "deafened",
        };
        if effect.target == target
            && live(effect, now)
            && names
                .iter()
                .any(|candidate| *candidate == name || (name == "deafened" && *candidate == "deaf"))
        {
            effect.ended = Some((now, reason.into()));
            count += 1;
        }
    }
    count
}

type LightAnchorMap =
    std::collections::BTreeMap<String, ([i32; 2], pcgen_core::class_play::EncounterPlane)>;

fn light_anchors(state: &ClassPlay) -> EngineResult<LightAnchorMap> {
    let mut anchors: LightAnchorMap = state
        .scene
        .native_illumination
        .values()
        .filter(|light| {
            light.started <= state.scene.encounter.seconds
                && light.expires > state.scene.encounter.seconds
                && light.ended.is_none()
        })
        .map(|light| {
            state
                .scene
                .actors
                .get(&light.anchor)
                .map(|actor| {
                    (
                        light.casting.clone(),
                        (
                            [actor.x, actor.y],
                            crate::monk_actions::actor_plane(state, &light.anchor),
                        ),
                    )
                })
                .or_missing("An active native illumination source lacks its registered anchor")
        })
        .collect::<EngineResult<_>>()?;
    anchors.extend(
        crate::duskblade_attunement::light_points(state)
            .into_iter()
            .map(|(id, position, plane)| (id, (position, plane))),
    );
    Ok(anchors)
}

#[derive(Debug, Clone)]
pub struct DazzlingStrikeRequest<'a> {
    pub target: &'a str,
    pub precision: AmbushPrecisionPool,
    pub dice_forgone: u32,
    pub illumination: DazzlingIllumination,
    pub source_text: &'a str,
    pub declared_before_attack_roll: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct RingTheEarRequest<'a> {
    pub target: &'a str,
    pub precision: AmbushPrecisionPool,
    pub fortitude_die: u32,
    pub dc_class: &'a str,
    pub dc_class_source: &'a str,
    pub source_text: &'a str,
    pub declared_before_attack_roll: bool,
}

impl Engine {
    fn sensory_feat(&self, d: &CharacterDraft, key: &str) -> bool {
        crate::ambush::native_precision_dice(d) >= 2 && has_dragon344_feat(self, d, key)
    }

    pub fn dazzling_strike_available(&self, d: &CharacterDraft) -> bool {
        self.sensory_feat(d, "dazzling_strike_(dragon_344)")
    }

    pub fn ring_the_ear_available(&self, d: &CharacterDraft) -> bool {
        self.sensory_feat(d, "ring_the_ear_(dragon_344)")
            && (d.level_in_class("Monk") > 0 || has_pack_feat(self, d, "Improved Unarmed Strike"))
    }

    fn require_no_darkness_on_light_anchor(
        &self,
        d: &CharacterDraft,
        light_anchor_id: &str,
        anchor: &pcgen_core::class_play::SceneActor,
    ) -> EngineResult<()> {
        for dark in d
            .class_play
            .scene
            .native_illumination
            .values()
            .filter(|effect| {
                effect.started <= d.class_play.scene.encounter.seconds
                    && effect.expires > d.class_play.scene.encounter.seconds
                    && effect.ended.is_none()
            })
        {
            let dark_cast = d
                .class_play
                .scene
                .cast_effects
                .get(&dark.casting)
                .or_missing("Native illumination casting missing")?;
            let dark_definition = self
                .pack()
                .spells
                .values()
                .find(|spell| {
                    spell.id.eq_ignore_ascii_case(&dark_cast.spell)
                        || spell.name.eq_ignore_ascii_case(&dark_cast.spell)
                })
                .or_missing("Native illumination spell definition missing")?;
            let dark_radius = match dark_definition.name.to_ascii_lowercase().as_str() {
                "darkness" => 20,
                "deeper darkness" => 60,
                _ => continue,
            };
            let dark_anchor = registered_actor(
                &d.class_play,
                &dark.anchor,
                "Register the active darkness anchor",
            )?;
            if crate::monk_actions::actor_plane(&d.class_play, light_anchor_id)
                == crate::monk_actions::actor_plane(&d.class_play, &dark.anchor)
                && crate::targeting::distance(anchor, dark_anchor) <= dark_radius
            {
                return Err(EngineError::rule_failure(
                    "A Light source inside active native magical darkness cannot establish brightness outside it; resolve that source overlap first",
                ));
            }
        }
        Ok(())
    }

    fn require_dazzling_bright(
        &self,
        d: &CharacterDraft,
        target: &str,
        evidence: &DazzlingIllumination,
    ) -> EngineResult<()> {
        if !source(&evidence.source) {
            return Err(EngineError::invalid_input(
                "Record current illumination and uncovered light-path evidence for both actual positions",
            ));
        }
        for (id, ambient) in [
            ("self", evidence.ambient_bright_self),
            (target, evidence.ambient_bright_target),
        ] {
            let actor = registered_actor(
                &d.class_play,
                id,
                "Register both actual Dazzling Strike actors",
            )?;
            let mut native_bright = false;
            for light in d
                .class_play
                .scene
                .native_illumination
                .values()
                .filter(|light| {
                    light.started <= d.class_play.scene.encounter.seconds
                        && light.expires > d.class_play.scene.encounter.seconds
                        && light.ended.is_none()
                })
            {
                let anchor = registered_actor(
                    &d.class_play,
                    &light.anchor,
                    "Register each active illumination anchor",
                )?;
                if crate::monk_actions::actor_plane(&d.class_play, id)
                    != crate::monk_actions::actor_plane(&d.class_play, &light.anchor)
                {
                    continue;
                }
                let cast = d
                    .class_play
                    .scene
                    .cast_effects
                    .get(&light.casting)
                    .or_missing("Native illumination casting missing")?;
                if cast
                    .prepared_metamagic
                    .contains(&pcgen_core::magic::SpellRule::Widen)
                {
                    return Err(EngineError::rule_failure(
                        "Resolve a modified illumination area from its actual casting profile before using Dazzling Strike",
                    ));
                }
                let definition = self
                    .pack()
                    .spells
                    .values()
                    .find(|spell| {
                        spell.id.eq_ignore_ascii_case(&cast.spell)
                            || spell.name.eq_ignore_ascii_case(&cast.spell)
                    })
                    .or_missing("Native illumination spell definition missing")?;
                let (bright, radius) = match definition.name.to_ascii_lowercase().as_str() {
                    "light" | "continual flame" | "dancing lights" => (true, 20),
                    "daylight" => (true, 60),
                    "darkness" => (false, 20),
                    "deeper darkness" => (false, 60),
                    _ => {
                        return Err(EngineError::needs_ruling(
                            "Non-standard illumination spell bright-light radius and Dazzling Strike interaction require table adjudication",
                        ))
                    }
                };
                if crate::targeting::distance(anchor, actor) > radius {
                    continue;
                }
                if !evidence.native_paths_uncovered {
                    return Err(EngineError::rule_failure(
                        "Resolve actual coverings and light paths before using a native illumination source for Dazzling Strike",
                    ));
                }
                if !bright {
                    return Err(EngineError::rule_failure(
                        "Active native darkness at either position needs explicit light/darkness overlap resolution; ambient-bright evidence cannot override it",
                    ));
                }
                if definition.name.eq_ignore_ascii_case("Light") {
                    self.require_no_darkness_on_light_anchor(d, &light.anchor, anchor)?;
                }
                native_bright = true;
            }
            for (_, position, plane) in crate::duskblade_attunement::light_points(&d.class_play) {
                if plane != crate::monk_actions::actor_plane(&d.class_play, id)
                    || crate::monk_actions::step_distance(
                        position[0],
                        position[1],
                        actor.x,
                        actor.y,
                    ) > 20
                {
                    continue;
                }
                if !evidence.native_paths_uncovered {
                    return Err(EngineError::rule_failure(
                        "Record clear actual light paths from Dancing Lights before using its brightness",
                    ));
                }
                if d.class_play.scene.native_illumination.values().any(|dark| {
                    dark.ended.is_none()
                        && dark.expires > d.class_play.scene.encounter.seconds
                        && d.class_play
                            .scene
                            .cast_effects
                            .get(&dark.casting)
                            .is_some_and(|cast| {
                                matches!(
                                    cast.spell.to_ascii_lowercase().as_str(),
                                    "darkness" | "deeper darkness"
                                )
                            })
                }) {
                    return Err(EngineError::rule_failure(
                        "Dancing Lights with active native darkness requires explicit source-overlap resolution",
                    ));
                }
                native_bright = true;
            }
            if !native_bright && !ambient {
                return Err(EngineError::rule_failure(format!(
                    "Dazzling Strike requires bright illumination at {id}'s actual position; low-light vision, darkvision and shadowy illumination do not satisfy it"
                )));
            }
        }
        Ok(())
    }

    pub fn queue_dazzling_strike_attack(
        &self,
        d: &CharacterDraft,
        req: DazzlingStrikeRequest<'_>,
    ) -> EngineResult<PlayResult> {
        let DazzlingStrikeRequest {
            target,
            precision,
            dice_forgone,
            illumination,
            source_text,
            declared_before_attack_roll,
        } = req;
        if !self.dazzling_strike_available(d)
            || !declared_before_attack_roll
            || !source(source_text)
            || !(1..=100).contains(&dice_forgone)
        {
            return Err(EngineError::rule_failure(
                "Acquire Dazzling Strike (Dragon 344) with precision +2d6 and declare its positive die cost before the actual attack roll, with a source",
            ));
        }
        if d.class_play
            .martial_stealth
            .dazzling_strike_attack
            .is_some()
        {
            return Err(EngineError::rule_failure(
                "Resolve or clear the previous Dazzling Strike declaration",
            ));
        }
        validate_ambush_queue_budget(
            self,
            d,
            target,
            precision,
            AmbushDiceCost::standard_ambush(dice_forgone as usize)?,
            "Dazzling Strike must leave one qualified die in its selected pool after every declared ambush cost",
        )?;
        self.require_dazzling_bright(d, target, &illumination)?;
        let own = registered_actor(&d.class_play, "self", "Register self")?;
        let other = registered_actor(&d.class_play, target, "Register the target")?;
        let mut state = d.class_play.clone();
        state.martial_stealth.dazzling_strike_attack = Some(DazzlingStrikeAttack {
            target: target.into(),
            precision,
            dice_forgone,
            illumination,
            positions: [[own.x, own.y], [other.x, other.y]],
            planes: [
                crate::monk_actions::actor_plane(&state, "self"),
                crate::monk_actions::actor_plane(&state, target),
            ],
            native_light_anchors: light_anchors(&state)?,
            declared: state.scene.encounter.seconds,
            source: source_text.trim().into(),
        });
        finish_play(
            state,
            true,
            vec![format!(
                "Dazzling Strike (Dragon 344) declared before the attack: {dice_forgone} distinct {precision:?} dice for {dice_forgone} rounds of dazzled on a qualified hit. Both actual positions are brightly illuminated. No save or separate action; source: {source_text}"
            )],
        )
    }

    pub fn queue_ring_the_ear_attack(
        &self,
        d: &CharacterDraft,
        req: RingTheEarRequest<'_>,
    ) -> EngineResult<PlayResult> {
        let RingTheEarRequest {
            target,
            precision,
            fortitude_die,
            dc_class,
            dc_class_source,
            source_text,
            declared_before_attack_roll,
        } = req;
        if !self.ring_the_ear_available(d)
            || !declared_before_attack_roll
            || !source(source_text)
            || !source(dc_class_source)
            || d.level_in_class(dc_class) == 0
            || validate_d20(fortitude_die, "invalid d20").is_err()
        {
            return Err(EngineError::rule_failure(
                "Acquire Ring the Ear (Dragon 344), Improved Unarmed Strike and precision +2d6; predeclare one actual class for the ambiguous class-level DC, its ruling source and a Fortitude d20",
            ));
        }
        if d.class_play.martial_stealth.ring_the_ear_attack.is_some() {
            return Err(EngineError::rule_failure(
                "Resolve or clear the previous Ring the Ear declaration",
            ));
        }
        let setup = d
            .class_play
            .combat
            .combat_state
            .weapon
            .as_ref()
            .or_missing("Select the actual unarmed strike setup first")?;
        let weapon = self
            .pack()
            .equipment
            .get(&setup.equipment)
            .or_missing("Native unarmed equipment unavailable")?;
        if !weapon
            .type_tags
            .iter()
            .any(|tag| tag.eq_ignore_ascii_case("Unarmed"))
        {
            return Err(EngineError::rule_failure(
                "Ring the Ear specifically requires an unarmed strike; a natural or manufactured weapon cannot substitute",
            ));
        }
        validate_ambush_queue_budget(
            self,
            d,
            target,
            precision,
            AmbushDiceCost::standard_ambush(1)?,
            "Ring the Ear must spend one die and leave one in the selected pool after every declared ambush cost",
        )?;
        self.effective_save_bonus(d, target, pcgen_core::magic::SaveKind::Fortitude)?;
        let mut state = d.class_play.clone();
        state.martial_stealth.ring_the_ear_attack = Some(RingTheEarAttack {
            target: target.into(),
            precision,
            fortitude_die,
            dc_class: dc_class.into(),
            dc_class_source: dc_class_source.trim().into(),
            declared: state.scene.encounter.seconds,
            source: source_text.trim().into(),
        });
        finish_play(
            state,
            true,
            vec![format!(
                "Ring the Ear (Dragon 344) declared for the next native unarmed strike against {target}; one distinct {precision:?} die is paid on a qualified hit even if Fortitude succeeds. DC uses actual {dc_class} level under the recorded ruling. Source: {source_text}"
            )],
        )
    }

    pub fn clear_dazzling_strike_attack(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        let mut state = d.class_play.clone();
        state.martial_stealth.dazzling_strike_attack = None;
        finish_play(
            state,
            true,
            vec![
                "Unused Dazzling Strike declaration cleared; active effects are unchanged.".into(),
            ],
        )
    }

    pub fn clear_ring_the_ear_attack(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        let mut state = d.class_play.clone();
        state.martial_stealth.ring_the_ear_attack = None;
        finish_play(
            state,
            true,
            vec!["Unused Ring the Ear declaration cleared; active effects are unchanged.".into()],
        )
    }

    pub(crate) fn resolve_dazzling_strike(
        &self,
        d: &CharacterDraft,
        state: &mut ClassPlay,
        declaration: &DazzlingStrikeAttack,
        ctx: crate::ambush::AmbushPrecisionContext<'_>,
        facts: &mut Vec<String>,
    ) -> EngineResult<i64> {
        if !ambush_hit_eligible(&declaration.target, state, ctx) {
            return Ok(0);
        }
        let target = ctx.target;
        if !self.dazzling_strike_available(d)
            || !(1..=100).contains(&declaration.dice_forgone)
            || declaration.declared != state.scene.encounter.seconds
        {
            return Err(EngineError::rule_failure(
                "Dazzling Strike needs the acquired feat and current pre-roll illumination declaration; refresh after time advances",
            ));
        }
        let own = registered_actor(state, "self", "Register self")?;
        let other = registered_actor(state, target, "Register the target")?;
        if declaration.positions != [[own.x, own.y], [other.x, other.y]]
            || declaration.planes
                != [
                    crate::monk_actions::actor_plane(state, "self"),
                    crate::monk_actions::actor_plane(state, target),
                ]
            || declaration.native_light_anchors != light_anchors(state)?
        {
            return Err(EngineError::rule_failure(
                "Dazzling Strike illumination evidence must be refreshed after actor/light-source movement, plane or source changes",
            ));
        }
        let mut context = d.clone();
        context.class_play = state.clone();
        self.require_dazzling_bright(&context, target, &declaration.illumination)?;
        let cost = declaration.dice_forgone as usize;
        let payment = AmbushDiceCost::standard_ambush(cost)?.pay_from_remaining(
            ctx.remaining_dice,
            "Dazzling Strike needs its declared distinct unspent d6 and at least one remaining in that same pool",
        )?;
        let expires = checked_expiry(
            state.scene.encounter.seconds,
            u64::from(declaration.dice_forgone) * 6,
            "Dazzling Strike duration overflow",
        )?;
        state
            .martial_stealth
            .sensory_ambush_effects
            .push(SensoryAmbushEffect {
                kind: SensoryAmbushKind::DazzlingStrike,
                target: target.into(),
                precision: declaration.precision,
                forgone_dice: payment.forgone_dice,
                started: state.scene.encounter.seconds,
                expires,
                save: None,
                ended: None,
                source: declaration.source.clone(),
            });
        facts.push(format!(
            "Dragon 344 Dazzling Strike pays {cost} {:?} dice ({} damage): {target} is dazzled until second {expires}. No save; repeated applications have independent expirations without adding penalties. Bright illumination was resolved for both actual positions; source: {}.",
            declaration.precision, payment.forgone_damage, declaration.source
        ));
        Ok(payment.forgone_damage)
    }

    pub(crate) fn resolve_ring_the_ear(
        &self,
        d: &CharacterDraft,
        state: &mut ClassPlay,
        declaration: &RingTheEarAttack,
        ctx: crate::ambush::AmbushPrecisionContext<'_>,
        unarmed: bool,
        facts: &mut Vec<String>,
    ) -> EngineResult<i64> {
        if !unarmed || !ambush_hit_eligible(&declaration.target, state, ctx) {
            return Ok(0);
        }
        let target = ctx.target;
        if !self.ring_the_ear_available(d)
            || declaration.declared > state.scene.encounter.seconds
            || !source(&declaration.dc_class_source)
            || validate_d20(declaration.fortitude_die, "invalid d20").is_err()
        {
            return Err(EngineError::rule_failure(
                "Ring the Ear needs the acquired magazine feat and preceding valid declaration",
            ));
        }
        let payment = AmbushDiceCost::standard_ambush(1)?.pay_from_remaining(
            ctx.remaining_dice,
            "Ring the Ear needs one distinct unspent d6 and at least one remaining in its selected pool",
        )?;
        let level = d.level_in_class(&declaration.dc_class);
        if level == 0 {
            return Err(EngineError::rule_failure(
                "The explicitly adjudicated Ring the Ear DC class is no longer present",
            ));
        }
        let mut context = d.clone();
        context.class_play = state.clone();
        let snapshot = evaluate_available_checked(self, &context)?;
        let strength = (*snapshot
            .stats
            .get("STR")
            .or_missing("Current Strength unavailable")?
            - 10)
            .div_euclid(2);
        let dc = 10 + i64::from(level / 2) + i64::from(strength);
        let bonus =
            self.effective_save_bonus(&context, target, pcgen_core::magic::SaveKind::Fortitude)?;
        let passed = crate::feature_resolution::saving_throw_succeeds(
            &context,
            target,
            declaration.fortitude_die,
            bonus,
            dc,
        );
        let expires = checked_expiry(
            state.scene.encounter.seconds,
            60,
            "Ring the Ear duration overflow",
        )?;
        let die = payment.forgone_dice[0];
        state
            .martial_stealth
            .sensory_ambush_effects
            .push(SensoryAmbushEffect {
                kind: SensoryAmbushKind::RingTheEar,
                target: target.into(),
                precision: declaration.precision,
                forgone_dice: payment.forgone_dice,
                started: state.scene.encounter.seconds,
                expires,
                save: Some(SensoryAmbushSave {
                    die: declaration.fortitude_die,
                    bonus,
                    dc,
                    passed,
                    dc_class: declaration.dc_class.clone(),
                    class_level: level,
                    strength_modifier: strength,
                    source: declaration.dc_class_source.clone(),
                }),
                ended: None,
                source: declaration.source.clone(),
            });
        facts.push(format!(
            "Dragon 344 Ring the Ear pays one {:?} die ({die} damage), Fortitude {}+{bonus} vs {dc}, passed {passed}. On failure {target} cannot hear until second {expires}; no penalty stacking. The source's class-level ambiguity is bound to actual {} {level}, not total character level; ruling: {}.",
            declaration.precision, declaration.fortitude_die, declaration.dc_class, declaration.dc_class_source
        ));
        Ok(payment.forgone_damage)
    }
}
