//! Dragon #344 pp.102-103: Dazzling Strike and Ring the Ear.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::{ambush::AmbushPrecisionPool, class_play::ClassPlay, sensory_ambush::*};
use pcgen_engine_core::play_queries::sensory_ambush::live;

fn source(value: &str) -> bool {
    !value.trim().is_empty() && value.len() <= 4000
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
                .any(|candidate| *candidate == name || name == "deafened" && *candidate == "deaf")
        {
            effect.ended = Some((now, reason.into()));
            count += 1;
        }
    }
    count
}

/// Queue-time accounting only. Execution receives distinct remaining actual
/// dice after earlier substitutions in the SAME selected precision pool.
pub(crate) fn pending_precision_cost(
    state: &ClassPlay,
    target: &str,
    pool: AmbushPrecisionPool,
) -> usize {
    let erosion = state
        .martial_stealth
        .eldritch_erosion_attack
        .as_ref()
        .filter(|attack| attack.target == target && attack.precision == pool)
        .map_or(0, |_| 2);
    let hinder = state
        .martial_stealth
        .hinder_attack
        .as_ref()
        .filter(|attack| attack.target == target && attack.precision == pool)
        .map_or(0, |_| 1);
    let dazzling = state
        .martial_stealth
        .dazzling_strike_attack
        .as_ref()
        .filter(|attack| attack.target == target && attack.precision == pool)
        .map_or(0, |attack| attack.dice_forgone as usize);
    let ring = state
        .martial_stealth
        .ring_the_ear_attack
        .as_ref()
        .filter(|attack| attack.target == target && attack.precision == pool)
        .map_or(0, |_| 1);
    let painful = state
        .martial_stealth
        .painful_strike_attack
        .as_ref()
        .filter(|attack| attack.target == target && attack.precision == pool)
        .map_or(0, |_| 2);
    let weaken = state
        .martial_stealth
        .weaken_heart_attack
        .as_ref()
        .filter(|attack| attack.target == target && attack.precision == pool)
        .map_or(0, |_| 2);
    erosion + hinder + dazzling + ring + painful + weaken
}

fn light_anchors(
    state: &ClassPlay,
) -> Result<
    std::collections::BTreeMap<String, ([i32; 2], pcgen_core::class_play::EncounterPlane)>,
    String,
> {
    let mut anchors: std::collections::BTreeMap<
        String,
        ([i32; 2], pcgen_core::class_play::EncounterPlane),
    > = state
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
                .ok_or_else(|| {
                    "An active native illumination source lacks its registered anchor".into()
                })
        })
        .collect::<Result<_, String>>()?;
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
        crate::ambush::native_precision_dice(d) >= 2
            && self.pack().entities.iter().any(|entity| {
                entity.category == pcgen_core::EntityCategory::Feat
                    && entity.id.source == "dragon344_spellthief"
                    && entity.id.key == key
                    && crate::effects::ability_matches_draft(self.pack(), d, entity)
            })
    }
    pub fn dazzling_strike_available(&self, d: &CharacterDraft) -> bool {
        self.sensory_feat(d, "dazzling_strike_(dragon_344)")
    }
    pub fn ring_the_ear_available(&self, d: &CharacterDraft) -> bool {
        self.sensory_feat(d, "ring_the_ear_(dragon_344)")
            && (d.level_in_class("Monk") > 0
                || self.pack().entities.iter().any(|entity| {
                    entity.category == pcgen_core::EntityCategory::Feat
                        && entity.name.eq_ignore_ascii_case("Improved Unarmed Strike")
                        && crate::effects::ability_matches_draft(self.pack(), d, entity)
                }))
    }
    fn sensory_precision(
        &self,
        d: &CharacterDraft,
        target: &str,
        pool: AmbushPrecisionPool,
    ) -> Result<(usize, i64), String> {
        if target == "self" {
            return Err("Choose another creature for this native precision attack".into());
        }
        match pool {
            AmbushPrecisionPool::SneakAttack => {
                let attack = d
                    .class_play
                    .combat
                    .tactics
                    .rogue_sneak_attack
                    .as_ref()
                    .filter(|attack| attack.target == target)
                    .ok_or("Queue qualified native Sneak Attack for this target first")?;
                Ok((
                    attack.dice.len(),
                    crate::rogue_strike::sneak_damage(d, attack)?,
                ))
            }
            AmbushPrecisionPool::SuddenStrike => {
                let attack = d
                    .class_play
                    .combat
                    .tactics
                    .sudden_strike
                    .as_ref()
                    .filter(|attack| attack.target == target)
                    .ok_or("Queue qualified native Sudden Strike for this target first")?;
                Ok((
                    attack.dice.len(),
                    crate::ninja::sudden_strike_damage(d, attack)?,
                ))
            }
            AmbushPrecisionPool::Skirmish => {
                let attack = d
                    .class_play
                    .combat
                    .tactics
                    .skirmish_strike
                    .as_ref()
                    .filter(|attack| attack.target == target)
                    .ok_or("Queue qualified native Skirmish for this target first")?;
                let snapshot = self.evaluate(d);
                if !snapshot.is_available() {
                    return Err(snapshot.diagnostics.join("; "));
                }
                Ok((
                    attack.dice.len(),
                    crate::scout::skirmish_damage(d, &snapshot.equipment, attack)?,
                ))
            }
        }
    }
    fn require_dazzling_bright(
        &self,
        d: &CharacterDraft,
        target: &str,
        evidence: &DazzlingIllumination,
    ) -> Result<(), String> {
        if !source(&evidence.source) {
            return Err("Record current illumination and uncovered light-path evidence for both actual positions".into());
        }
        for (id, ambient) in [
            ("self", evidence.ambient_bright_self),
            (target, evidence.ambient_bright_target),
        ] {
            let actor = d
                .class_play
                .scene
                .actors
                .get(id)
                .ok_or("Register both actual Dazzling Strike actors")?;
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
                let anchor = d
                    .class_play
                    .scene
                    .actors
                    .get(&light.anchor)
                    .ok_or("Register each active illumination anchor")?;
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
                    .ok_or("Native illumination casting missing")?;
                if cast
                    .prepared_metamagic
                    .contains(&pcgen_core::magic::SpellRule::Widen)
                {
                    return Err("Resolve a modified illumination area from its actual casting profile before using Dazzling Strike".into());
                }
                let definition = self
                    .pack()
                    .spells
                    .values()
                    .find(|spell| {
                        spell.id.eq_ignore_ascii_case(&cast.spell)
                            || spell.name.eq_ignore_ascii_case(&cast.spell)
                    })
                    .ok_or("Native illumination spell definition missing")?;
                let (bright, radius) = match definition.name.to_ascii_lowercase().as_str() {
                    "light" => (true, 20),
                    "daylight" => (true, 60),
                    "darkness" => (false, 20),
                    "deeper darkness" => (false, 60),
                    _ => {
                        return Err(
                            "Unsupported native illumination source for Dazzling Strike".into()
                        )
                    }
                };
                if crate::targeting::distance(anchor, actor) > radius {
                    continue;
                }
                if !evidence.native_paths_uncovered {
                    return Err("Resolve actual coverings and light paths before using a native illumination source for Dazzling Strike".into());
                }
                if !bright {
                    return Err("Active native darkness at either position needs explicit light/darkness overlap resolution; ambient-bright evidence cannot override it".into());
                }
                if definition.name.eq_ignore_ascii_case("Light") {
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
                            .ok_or("Native illumination casting missing")?;
                        let dark_definition = self
                            .pack()
                            .spells
                            .values()
                            .find(|spell| {
                                spell.id.eq_ignore_ascii_case(&dark_cast.spell)
                                    || spell.name.eq_ignore_ascii_case(&dark_cast.spell)
                            })
                            .ok_or("Native illumination spell definition missing")?;
                        let dark_radius = match dark_definition.name.to_ascii_lowercase().as_str() {
                            "darkness" => 20,
                            "deeper darkness" => 60,
                            _ => continue,
                        };
                        let dark_anchor = d
                            .class_play
                            .scene
                            .actors
                            .get(&dark.anchor)
                            .ok_or("Register the active darkness anchor")?;
                        if crate::monk_actions::actor_plane(&d.class_play, &light.anchor)
                            == crate::monk_actions::actor_plane(&d.class_play, &dark.anchor)
                            && crate::targeting::distance(anchor, dark_anchor) <= dark_radius
                        {
                            return Err("A Light source inside active native magical darkness cannot establish brightness outside it; resolve that source overlap first".into());
                        }
                    }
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
                    return Err("Record clear actual light paths from Dancing Lights before using its brightness".into());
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
                    return Err("Dancing Lights with active native darkness requires explicit source-overlap resolution".into());
                }
                native_bright = true;
            }
            if !native_bright && !ambient {
                return Err(format!("Dazzling Strike requires bright illumination at {id}'s actual position; low-light vision, darkvision and shadowy illumination do not satisfy it"));
            }
        }
        Ok(())
    }
    pub fn queue_dazzling_strike_attack(
        &self,
        d: &CharacterDraft,
        req: DazzlingStrikeRequest<'_>,
    ) -> Result<PlayResult, String> {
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
            return Err("Acquire Dazzling Strike (Dragon 344) with precision +2d6 and declare its positive die cost before the actual attack roll, with a source".into());
        }
        if d.class_play
            .martial_stealth
            .dazzling_strike_attack
            .is_some()
        {
            return Err("Resolve or clear the previous Dazzling Strike declaration".into());
        }
        let (count, damage) = self.sensory_precision(d, target, precision)?;
        if damage <= 0
            || count
                < dice_forgone as usize
                    + pending_precision_cost(&d.class_play, target, precision)
                    + 1
        {
            return Err("Dazzling Strike must leave one qualified die in its selected pool after every declared ambush cost".into());
        }
        self.require_dazzling_bright(d, target, &illumination)?;
        let own = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        let other = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or("Register the target")?;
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
        crate::feature_resolution::finish(state,true,vec![format!("Dazzling Strike (Dragon 344) declared before the attack: {dice_forgone} distinct {precision:?} dice for {dice_forgone} rounds of dazzled on a qualified hit. Both actual positions are brightly illuminated. No save or separate action; source: {source_text}")])
    }
    pub fn queue_ring_the_ear_attack(
        &self,
        d: &CharacterDraft,
        req: RingTheEarRequest<'_>,
    ) -> Result<PlayResult, String> {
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
            || !(1..=20).contains(&fortitude_die)
        {
            return Err("Acquire Ring the Ear (Dragon 344), Improved Unarmed Strike and precision +2d6; predeclare one actual class for the ambiguous class-level DC, its ruling source and a Fortitude d20".into());
        }
        if d.class_play.martial_stealth.ring_the_ear_attack.is_some() {
            return Err("Resolve or clear the previous Ring the Ear declaration".into());
        }
        let setup = d
            .class_play
            .combat
            .combat_state
            .weapon
            .as_ref()
            .ok_or("Select the actual unarmed strike setup first")?;
        let weapon = self
            .pack()
            .equipment
            .get(&setup.equipment)
            .ok_or("Native unarmed equipment unavailable")?;
        if !weapon
            .type_tags
            .iter()
            .any(|tag| tag.eq_ignore_ascii_case("Unarmed"))
        {
            return Err("Ring the Ear specifically requires an unarmed strike; a natural or manufactured weapon cannot substitute".into());
        }
        let (count, damage) = self.sensory_precision(d, target, precision)?;
        if damage <= 0 || count < 2 + pending_precision_cost(&d.class_play, target, precision) {
            return Err("Ring the Ear must spend one die and leave one in the selected pool after every declared ambush cost".into());
        }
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
        crate::feature_resolution::finish(state,true,vec![format!("Ring the Ear (Dragon 344) declared for the next native unarmed strike against {target}; one distinct {precision:?} die is paid on a qualified hit even if Fortitude succeeds. DC uses actual {dc_class} level under the recorded ruling. Source: {source_text}")])
    }
    pub fn clear_dazzling_strike_attack(&self, d: &CharacterDraft) -> Result<PlayResult, String> {
        let mut state = d.class_play.clone();
        state.martial_stealth.dazzling_strike_attack = None;
        crate::feature_resolution::finish(
            state,
            true,
            vec![
                "Unused Dazzling Strike declaration cleared; active effects are unchanged.".into(),
            ],
        )
    }
    pub fn clear_ring_the_ear_attack(&self, d: &CharacterDraft) -> Result<PlayResult, String> {
        let mut state = d.class_play.clone();
        state.martial_stealth.ring_the_ear_attack = None;
        crate::feature_resolution::finish(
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
    ) -> Result<i64, String> {
        let crate::ambush::AmbushPrecisionContext {
            target,
            remaining_dice,
            qualified_damage,
        } = ctx;
        if declaration.target != target
            || qualified_damage <= 0
            || crate::combat::precision_damage_immune(state, target)
        {
            return Ok(0);
        }
        if !self.dazzling_strike_available(d)
            || !(1..=100).contains(&declaration.dice_forgone)
            || declaration.declared != state.scene.encounter.seconds
        {
            return Err("Dazzling Strike needs the acquired feat and current pre-roll illumination declaration; refresh after time advances".into());
        }
        let own = state.scene.actors.get("self").ok_or("Register self")?;
        let other = state
            .scene
            .actors
            .get(target)
            .ok_or("Register the target")?;
        if declaration.positions != [[own.x, own.y], [other.x, other.y]]
            || declaration.planes
                != [
                    crate::monk_actions::actor_plane(state, "self"),
                    crate::monk_actions::actor_plane(state, target),
                ]
            || declaration.native_light_anchors != light_anchors(state)?
        {
            return Err("Dazzling Strike illumination evidence must be refreshed after actor/light-source movement, plane or source changes".into());
        }
        let mut context = d.clone();
        context.class_play = state.clone();
        self.require_dazzling_bright(&context, target, &declaration.illumination)?;
        let cost = declaration.dice_forgone as usize;
        if remaining_dice.len() <= cost || remaining_dice.iter().any(|die| !(1..=6).contains(die)) {
            return Err("Dazzling Strike needs its declared distinct unspent d6 and at least one remaining in that same pool".into());
        }
        let dice = remaining_dice[..cost].to_vec();
        let forgone = dice.iter().map(|die| i64::from(*die)).sum();
        let expires = state
            .scene
            .encounter
            .seconds
            .checked_add(u64::from(declaration.dice_forgone) * 6)
            .ok_or("Dazzling Strike duration overflow")?;
        state
            .martial_stealth
            .sensory_ambush_effects
            .push(SensoryAmbushEffect {
                kind: SensoryAmbushKind::DazzlingStrike,
                target: target.into(),
                precision: declaration.precision,
                forgone_dice: dice,
                started: state.scene.encounter.seconds,
                expires,
                save: None,
                ended: None,
                source: declaration.source.clone(),
            });
        facts.push(format!("Dragon 344 Dazzling Strike pays {cost} {:?} dice ({forgone} damage): {target} is dazzled until second {expires}. No save; repeated applications have independent expirations without adding penalties. Bright illumination was resolved for both actual positions; source: {}.",declaration.precision,declaration.source));
        Ok(forgone)
    }
    pub(crate) fn resolve_ring_the_ear(
        &self,
        d: &CharacterDraft,
        state: &mut ClassPlay,
        declaration: &RingTheEarAttack,
        ctx: crate::ambush::AmbushPrecisionContext<'_>,
        unarmed: bool,
        facts: &mut Vec<String>,
    ) -> Result<i64, String> {
        let crate::ambush::AmbushPrecisionContext {
            target,
            remaining_dice,
            qualified_damage,
        } = ctx;
        if declaration.target != target
            || !unarmed
            || qualified_damage <= 0
            || crate::combat::precision_damage_immune(state, target)
        {
            return Ok(0);
        }
        if !self.ring_the_ear_available(d)
            || declaration.declared > state.scene.encounter.seconds
            || !source(&declaration.dc_class_source)
            || !(1..=20).contains(&declaration.fortitude_die)
        {
            return Err(
                "Ring the Ear needs the acquired magazine feat and preceding valid declaration"
                    .into(),
            );
        }
        if remaining_dice.len() < 2 || remaining_dice.iter().any(|die| !(1..=6).contains(die)) {
            return Err("Ring the Ear needs one distinct unspent d6 and at least one remaining in its selected pool".into());
        }
        let level = d.level_in_class(&declaration.dc_class);
        if level == 0 {
            return Err(
                "The explicitly adjudicated Ring the Ear DC class is no longer present".into(),
            );
        }
        let mut context = d.clone();
        context.class_play = state.clone();
        let snapshot = self.evaluate(&context);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let strength = (*snapshot
            .stats
            .get("STR")
            .ok_or("Current Strength unavailable")?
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
        let expires = state
            .scene
            .encounter
            .seconds
            .checked_add(60)
            .ok_or("Ring the Ear duration overflow")?;
        let die = remaining_dice[0];
        state
            .martial_stealth
            .sensory_ambush_effects
            .push(SensoryAmbushEffect {
                kind: SensoryAmbushKind::RingTheEar,
                target: target.into(),
                precision: declaration.precision,
                forgone_dice: vec![die],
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
        facts.push(format!("Dragon 344 Ring the Ear pays one {:?} die ({die} damage), Fortitude {}+{bonus} vs {dc}, passed {passed}. On failure {target} cannot hear until second {expires}; no penalty stacking. The source's class-level ambiguity is bound to actual {} {level}, not total character level; ruling: {}.",declaration.precision,declaration.fortitude_die,declaration.dc_class,declaration.dc_class_source));
        Ok(i64::from(die))
    }
}
