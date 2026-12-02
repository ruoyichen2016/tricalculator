//! Atomic per-event spell defenses and encounter HP; casting variables are frozen.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::{class_play::*, magic::*};
use std::collections::BTreeMap;
impl Engine {
    /// Conditional class bonuses are not part of the unconditional save totals.
    /// Resolve the school from the spell catalog, not from a caller's verdict.
    pub fn class_spell_save_bonus(
        &self,
        d: &CharacterDraft,
        target: &str,
        spell: &str,
        save: SaveKind,
    ) -> Result<i32, String> {
        if target != "self" || save == SaveKind::None {
            return Ok(0);
        }
        let definition = self
            .pack
            .spells
            .values()
            .find(|s| s.name.eq_ignore_ascii_case(spell) || s.id.eq_ignore_ascii_case(spell))
            .ok_or("Unknown spell for conditional class save")?;
        if !definition.school.eq_ignore_ascii_case("Enchantment") {
            return Ok(0);
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err("Character class defenses unavailable".into());
        }
        let has = |id: &str| snapshot.active_abilities.iter().any(|a| a == id);
        let still_mind = if has("monk_~_still_mind") { 2 } else { 0 };
        let indomitable = if save == SaveKind::Will
            && d.class_play
                .encounter
                .rage
                .as_ref()
                .is_some_and(|rage| rage.remaining_seconds > 0)
            && has("barbarian_~_indomitable_will")
        {
            4
        } else {
            0
        };
        Ok(still_mind + indomitable)
    }

    /// Source-sensitive extraordinary defense. This does not depend on school
    /// or on Will specifically: every save against a fey SLA qualifies.
    pub fn resist_natures_lure_bonus(
        &self,
        d: &CharacterDraft,
        target: &str,
        origin: &EffectOrigin,
        save: SaveKind,
    ) -> Result<i32, String> {
        if target != "self"
            || !crate::druid_actions::druid_abilities_available(d)
            || save == SaveKind::None
            || !matches!(origin, EffectOrigin::SpellLike { creature_type, .. } if creature_type.eq_ignore_ascii_case("Fey"))
        {
            return Ok(0);
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err("Character class defenses unavailable".into());
        }
        Ok(
            if snapshot
                .active_abilities
                .iter()
                .any(|id| id == "druid_~_resist_nature's_lure")
            {
                4
            } else {
                0
            },
        )
    }

    /// Record a catalog-backed SLA after its use has been adjudicated. Actor
    /// identity/type are frozen here; this does not validate monster uses/day.
    pub fn record_spell_like_effect(
        &self,
        d: &CharacterDraft,
        state: &mut ClassPlay,
        actor_id: &str,
        spell: &str,
        caster_level: i32,
        save_dc: i32,
    ) -> Result<String, String> {
        let mut aura_context = d.clone();
        aura_context.class_play = state.clone();
        if crate::corruption_aura::affects(&aura_context, actor_id) {
            return Err("An enemy inside Corruption and Madness must commit its actual source SLA attempt and Concentration check before effect creation; use its source-bound successful-attempt materializer".into());
        }
        let actor = state
            .actors
            .get(actor_id)
            .ok_or("Unknown SLA source actor")?;
        if actor.creature_type.trim().is_empty() {
            return Err("SLA source creature type is required".into());
        }
        let origin = EffectOrigin::SpellLike {
            actor_id: actor_id.into(),
            creature_type: self.magical_creature_type(&aura_context, actor_id)?,
        };
        let caster_spirit = self
            .spirit_shaman_target_eligibility(&aura_context, actor_id, None)
            .ok();
        let caster_incorporeal = Some(crate::spirit_form::incorporeal(state, actor_id));
        let key =
            self.record_spell_effect(d, state, spell, caster_level, save_dc, None, false, &[])?;
        let event = state.cast_effects.get_mut(&key).expect("new effect");
        event.origin = origin;
        event.caster_actor = Some(actor_id.into());
        event.caster_spirit = caster_spirit;
        event.caster_incorporeal = caster_incorporeal;
        if event.spell.eq_ignore_ascii_case("Shield") {
            event.bound_target = Some(actor_id.into());
        }
        state.casting_planes.insert(
            key.clone(),
            crate::monk_actions::actor_plane(state, actor_id),
        );
        Ok(key)
    }

    pub fn record_spell_effect(
        &self,
        d: &CharacterDraft,
        state: &mut ClassPlay,
        spell: &str,
        cl: i32,
        dc: i32,
        damage: Option<&crate::class_actions::DamageResolution>,
        use_feats: bool,
        metamagic: &[SpellRule],
    ) -> Result<String, String> {
        let def = self
            .pack
            .spells
            .values()
            .find(|s| s.name.eq_ignore_ascii_case(spell) || s.id.eq_ignore_ascii_case(spell))
            .ok_or("Unknown spell")?;
        crate::augment_familiar::require_duration_metamagic(&def.name, metamagic)?;
        let has = |name: &str| {
            self.pack.entities.iter().any(|e| {
                e.name.eq_ignore_ascii_case(name) && crate::effects::ability_matches_draft(d, e)
            })
        };
        let penetration_bonus = if use_feats {
            2 * i32::from(has("Spell Penetration"))
                + 2 * i32::from(has("Greater Spell Penetration"))
        } else {
            0
        };
        let rounds = if let Some(formula) = &def.profile.recurring_rounds {
            let bindings = std::collections::HashMap::from([("CASTERLEVEL".into(), cl)]);
            let base = pcgen_formula::Formula::parse(formula)
                .and_then(|f| f.eval_i32(&bindings))
                .map_err(|e| format!("Recurring duration unavailable: {e}"))?;
            let n = if metamagic.contains(&SpellRule::Persistent) {
                14400
            } else {
                base.checked_mul(if metamagic.contains(&SpellRule::Extend) {
                    2
                } else {
                    1
                })
                .ok_or("Duration overflow")?
            };
            u32::try_from(n)
                .ok()
                .filter(|n| *n > 0)
                .ok_or("Invalid recurring duration")?
        } else {
            1
        };
        let key = format!("cast-{}-{}", state.revision, state.cast_effects.len());
        let plane = crate::monk_actions::actor_plane(state, "self");
        state.casting_planes.insert(key.clone(), plane);
        let caster_incorporeal = state
            .actors
            .contains_key("self")
            .then(|| crate::spirit_form::incorporeal(state, "self"));
        state.cast_effects.insert(
            key.clone(),
            CastEffect {
                cloaked_casting: None,
                caster_incorporeal,
                caster_spirit: self.spirit_shaman_target_eligibility(d, "self", None).ok(),
                native_ranged_attack_required: def.profile.ranged_touch,
                native_blast: None,
                caster_actor: Some("self".into()),
                prepared_metamagic: metamagic.to_vec(),
                recurring_damage: def.profile.recurring_rounds.is_some(),
                origin: EffectOrigin::Spell,
                source_class: None,
                donor_source_class: None,
                original_arcane: None,
                original_base_spell_level: None,
                original_effective_spell_level: None,
                original_resource_spell_level: None,
                attack_damage_bonus: 0,
                requires_touch: false,
                contact_sequence: 0,
                duration_multiplier: if metamagic.contains(&SpellRule::Extend) {
                    2
                } else {
                    1
                },
                impact: def.profile.impact.clone(),
                damage_kind: def.profile.damage_kind.or(def
                    .profile
                    .energy
                    .map(pcgen_core::combat::DamageKind::Energy)),
                targeting: def.profile.targeting.clone(),
                hit_point_damage: def.profile.hit_point_damage,
                undead_immunity: if def.school.eq_ignore_ascii_case("Enchantment")
                    || def.descriptors.iter().any(|v| {
                        ["Mind-Affecting", "Death"]
                            .iter()
                            .any(|k| v.eq_ignore_ascii_case(k))
                    }) {
                    Some(true)
                } else if def
                    .profile
                    .defense
                    .as_ref()
                    .is_some_and(|r| r.save == SaveKind::Fortitude && !r.harmless)
                {
                    def.profile.affects_objects.map(|yes| !yes)
                } else {
                    Some(false)
                },
                spell: def.name.clone(),
                bypass_sr: false,
                energy: def.profile.energy,
                round: 0,
                rounds,
                ended: false,
                bound_target: if def.name.eq_ignore_ascii_case("Shield") {
                    Some("self".into())
                } else {
                    None
                },
                sr_results: BTreeMap::new(),
                caster_level: cl,
                save_dc: dc,
                penetration_bonus,
                defense: def.profile.defense.clone(),
                shared_damage: damage.is_some_and(|d| d.area),
                shared_damage_roll: None,
                damage_bounds: damage
                    .filter(|d| d.packets.len() == 1)
                    .map(|d| (d.packets[0].minimum, d.packets[0].maximum)),
                damage_packets: damage
                    .map(|damage| {
                        damage
                            .packets
                            .iter()
                            .map(|packet| (packet.minimum, packet.maximum))
                            .collect()
                    })
                    .unwrap_or_default(),
                resolved: BTreeMap::new(),
            },
        );
        if def.profile.ranged_touch {
            state
                .tactics
                .pending_single_rays
                .insert(key.clone(), state.encounter.seconds);
        }
        if def.name.eq_ignore_ascii_case("Magic Missile") {
            state
                .tactics
                .pending_magic_missiles
                .insert(key.clone(), state.encounter.seconds);
        }
        Ok(key)
    }
    /// Preserve explicit save totals while deriving the active character's SR.
    /// SR from independent sources uses the highest value, never their sum.
    pub fn encounter_spell_defenses(
        &self,
        d: &CharacterDraft,
        target: &str,
    ) -> Result<SpellDefenses, String> {
        let mut defense = d
            .class_play
            .defenses
            .get(target)
            .cloned()
            .ok_or("Target defenses unavailable; enter known values")?;
        if target == "self" {
            let battle = self.scout_battle_save_context(d)?;
            let input = battle.as_ref().unwrap_or(d);
            if let Some(effective) = self.warlock_luck_save_context(input, target)? {
                let adjusted = effective
                    .class_play
                    .defenses
                    .get(target)
                    .ok_or("Adjusted self saves unavailable")?;
                defense.fortitude = adjusted.fortitude;
                defense.reflex = adjusted.reflex;
                defense.will = adjusted.will;
            }
            defense.fortitude = defense
                .fortitude
                .checked_add(input.class_play.scout_battle_save_adjustment)
                .ok_or("Scout spell-defense Fortitude adjustment overflow")?;
            defense.fortitude = defense
                .fortitude
                .checked_add(crate::bard_greatness::fortitude_delta(
                    &input.class_play,
                    target,
                ))
                .ok_or("Inspire Greatness Fortitude adjustment overflow")?;
            let snapshot = self.evaluate(d);
            if !snapshot.is_available() {
                return Err("Character spell resistance unavailable".into());
            }
            if let Some(sr) = snapshot.spell_resistance {
                let sr = u32::try_from(sr).map_err(|_| "Negative character spell resistance")?;
                defense.spell_resistance = defense.spell_resistance.max(sr);
            }
        }
        if target != "self" {
            defense.fortitude = defense
                .fortitude
                .checked_add(crate::bard_greatness::fortitude_delta(
                    &d.class_play,
                    target,
                ))
                .ok_or("Recipient Inspire Greatness Fortitude adjustment overflow")?;
        }
        defense.spell_resistance = defense
            .spell_resistance
            .max(crate::paladin::mount_spell_resistance(d, target));
        defense.spell_resistance = defense
            .spell_resistance
            .max(self.familiar_spell_resistance(d, target)?);
        if let Some(delta) = self.mount_save_adjustments(d, target)? {
            defense.fortitude += delta[0];
            defense.reflex += delta[1];
            defense.will += delta[2];
        }
        defense.spell_resistance =
            crate::spellthief_sr::spell_resistance(d, target, defense.spell_resistance);
        defense.spell_resistance =
            crate::ambush::eldritch_erosion_sr(d, target, defense.spell_resistance)?;
        if crate::spirit_shaman::weakened(&d.class_play, target) {
            defense.spell_resistance = 0;
        }
        Ok(defense)
    }

    pub fn save_spell_defenses(
        &self,
        d: &CharacterDraft,
        id: &str,
        defense: SpellDefenses,
    ) -> Result<PlayResult, String> {
        if !d.class_play.actors.contains_key(id) {
            return Err("Register this scene actor first".into());
        }
        if [defense.fortitude, defense.reflex, defense.will]
            .iter()
            .any(|v| v.unsigned_abs() > 10000)
            || defense.spell_resistance > 10000
        {
            return Err("Defense values outside supported range".into());
        }
        let mut state = d.class_play.clone();
        state.defenses.insert(id.into(), defense);
        if id == "self" {
            state.tactics.warlock_luck_saves_included = None;
        }
        state.revision = state.revision.checked_add(1).ok_or("Revision overflow")?;
        Ok(PlayResult {
            state,
            success: true,
            facts: vec![format!("Saved defenses for {id}")],
        })
    }
    pub fn resolve_spell_defenses(
        &self,
        d: &CharacterDraft,
        casting: &str,
        r: &DefenseRequest,
    ) -> Result<PlayResult, String> {
        if d.class_play.encounter.combat.contains_key(&r.target)
            && d.class_play.cast_effects.get(casting).is_some_and(|cast| {
                cast.native_ranged_attack_required
                    && !(cast.round > 0 && crate::single_ray::attached_recurring(cast, &r.target))
            })
        {
            return Err("This native ray requires its attack delivery before target defenses; direct defense resolution cannot bypass the attack roll".into());
        }
        if d.class_play
            .cast_effects
            .get(casting)
            .is_some_and(|c| c.requires_touch)
        {
            return Err("Touch delivery requires the held-charge attack form; it cannot bypass contact or discharge".into());
        }
        self.resolve_delivered_spell(d, casting, r, false)
    }
    pub(crate) fn resolve_delivered_spell(
        &self,
        d: &CharacterDraft,
        casting: &str,
        r: &DefenseRequest,
        critical: bool,
    ) -> Result<PlayResult, String> {
        if !crate::animal_companion::shared_delivery_active(&d.class_play, casting) {
            let mut state = d.class_play.clone();
            crate::animal_companion::refresh_shared_spells(&mut state);
            return crate::feature_resolution::finish(state,false,vec!["Shared delivery is ended or its continuing proximity link is broken; no target save, spell effect or HP change is resolved and no casting cost is refunded.".into()]);
        }
        let freedom_context = self.scout_freedom_context(d);
        let effective_state = freedom_context
            .as_ref()
            .map(|draft| &draft.class_play)
            .unwrap_or(&d.class_play);
        let mut cast = d
            .class_play
            .cast_effects
            .get(casting)
            .ok_or("Unknown casting")?
            .clone();
        crate::spell_resistance::scope_cloaked_casting(&mut cast, &r.target);
        let missile_shielded = if cast.spell.eq_ignore_ascii_case("Magic Missile") {
            let (bounds, shielded) =
                crate::magic_missile::target_damage(&d.class_play, casting, &r.target)?;
            cast.damage_bounds = Some(bounds);
            shielded
        } else {
            false
        };
        if cast.spell.eq_ignore_ascii_case("Hail of Stone") {
            let area = d
                .class_play
                .hail_of_stone_areas
                .get(casting)
                .ok_or("Freeze Hail of Stone's affected cylinder recipients before defenses")?;
            if area.seconds != d.class_play.encounter.seconds
                || !area.recipients.contains(&r.target)
            {
                return Err(
                    "This target was not in the instantaneous Hail of Stone recipient set".into(),
                );
            }
        }
        let source = cast
            .caster_actor
            .as_deref()
            .unwrap_or_else(|| match &cast.origin {
                EffectOrigin::Spell => "self",
                EffectOrigin::SpellLike { actor_id, .. } => actor_id.as_str(),
            });
        self.require_familiar_spell_target(d, &cast.spell, source, &r.target)?;
        let touch_origin = d
            .class_play
            .familiar_touch_designation
            .as_ref()
            .filter(|designation| cast.requires_touch && designation.casting == casting)
            .map(|designation| designation.familiar.as_str());
        if let Some(origin) = touch_origin {
            if !crate::hexblade_familiar::ordinary_profile_active(&d.class_play, origin)
                || d.class_play
                    .actors
                    .get(origin)
                    .is_none_or(|actor| actor.dead)
            {
                return Err(
                    "Designated familiar delivery origin is no longer an active ordinary familiar"
                        .into(),
                );
            }
        }
        let source_plane = if let Some(origin) = touch_origin {
            crate::monk_actions::actor_plane(&d.class_play, origin)
        } else {
            d.class_play
                .casting_planes
                .get(casting)
                .copied()
                .unwrap_or_else(|| crate::monk_actions::actor_plane(&d.class_play, source))
        };
        let target_plane = crate::monk_actions::actor_plane(&d.class_play, &r.target);
        // A recurring effect already bound to its victim travels with that
        // victim. Planar reach is checked when establishing the effect.
        let already_attached =
            cast.round > 0 && cast.bound_target.as_deref() == Some(r.target.as_str());
        if !already_attached
            && !self.spell_reaches_between_planes(source_plane, target_plane, &cast.spell)?
        {
            return Err(
                "This spell cannot affect the target across the Material/Ethereal boundary".into(),
            );
        }
        if critical {
            if let Some(pcgen_core::combat::TouchImpact::Enervation {
                critical_multiplier,
            }) = &mut cast.impact
            {
                *critical_multiplier = 2;
            }
            cast.damage_bounds = cast.damage_bounds.map(|(a, b)| (a * 2, b * 2));
            if let Some(pcgen_core::combat::TouchImpact::Chill { strength_damage }) =
                &mut cast.impact
            {
                *strength_damage *= 2;
            }
        }
        if cast.ended || cast.round >= cast.rounds {
            return Err("This casting has ended".into());
        }
        if cast.bound_target.as_ref().is_some_and(|t| t != &r.target) {
            return Err("Recurring damage remains attached to the original hit target".into());
        }
        let event_key = if cast.requires_touch {
            format!("touch-{}:{}", cast.contact_sequence, r.target)
        } else {
            format!("{}:{}", cast.round, r.target)
        };
        let ward_key = format!("{casting}:{event_key}");
        if d.class_play
            .tactics
            .external_ranged_spell_wards
            .get(&ward_key)
            == Some(&true)
            && !d
                .class_play
                .tactics
                .entropic_ranged_spell_checks
                .contains_key(&ward_key)
        {
            return Err("Resolve the incoming ranged spell's frozen Entropic Warding check before target defenses".into());
        }
        if cast.resolved.contains_key(&event_key) {
            return Err("This target already resolved this round; advance the effect before its next damage tick".into());
        }
        if !d.class_play.actors.contains_key(&r.target) {
            return Err("Unknown scene actor".into());
        }
        let actor = &d.class_play.actors[&r.target];
        if missile_shielded {
            let mut state = d.class_play.clone();
            let mut facts=vec![format!("{casting}: the recorded Shield effect blocks every Magic Missile assigned to {}; no SR check or damage is required",r.target)];
            state
                .cast_effects
                .get_mut(casting)
                .ok_or("Casting disappeared")?
                .resolved
                .insert(
                    event_key.clone(),
                    DefenseOutcome {
                        resisted: false,
                        saved: None,
                        damage: Some(0),
                        effect: "shielded".into(),
                        facts: facts.clone(),
                    },
                );
            crate::magic_missile::finish_if_resolved(&mut state, casting);
            crate::loyal_death::close_untriggered_spell(
                &mut state,
                casting,
                &event_key,
                "Shield prevented the assigned Magic Missile damage",
                &mut facts,
            );
            state
                .spell_defense_times
                .entry(casting.into())
                .or_default()
                .insert(
                    format!("{}:{}", cast.round, r.target),
                    state.encounter.seconds,
                );
            return crate::feature_resolution::finish(state, true, facts);
        }
        let chill_undead = matches!(
            cast.impact,
            Some(pcgen_core::combat::TouchImpact::Chill { .. })
        ) && actor.body == TargetBody::Undead;
        if chill_undead {
            cast.defense = Some(SpellDefenseRule {
                save: SaveKind::Will,
                on_save: SaveEffect::Negates,
                harmless: false,
                spell_resistance: true,
            });
            cast.damage_bounds = None;
            cast.hit_point_damage = Some(false);
            cast.undead_immunity = Some(false);
        }
        let magical_type = self.magical_creature_type(d, &r.target)?;
        let oversized = self.exceeds_spell_target_size(d, &r.target, cast.targeting.as_ref())?;
        let ineligible = cast.targeting.as_ref().is_some_and(|t| {
            oversized
                || t.living_only && !actor.living()
                || !t.creature_types.is_empty()
                    && !t
                        .creature_types
                        .iter()
                        .any(|kind| kind.eq_ignore_ascii_case(&magical_type))
        });
        let rule = cast
            .defense
            .as_ref()
            .ok_or("Structured saving throw / SR rules unavailable for this spell")?;
        let defense = self.encounter_spell_defenses(d, &r.target)?;
        for roll in [r.sr_roll, r.save_roll, r.massive_roll]
            .into_iter()
            .flatten()
        {
            if !(1..=20).contains(&roll) {
                return Err("D20 must be 1–20".into());
            }
        }
        let mut facts = vec![format!(
            "{} / {} / {}: spell defenses and HP",
            casting, cast.spell, r.target
        )];
        let resolved_protections = self.encounter_protections(d, &r.target)?;
        let protections = &resolved_protections;
        crate::necromancy::require_actor(&d.class_play, &r.target)?;
        let actor = &d.class_play.actors[&r.target];
        let undead_immune = if actor.body == TargetBody::Undead {
            cast.undead_immunity.ok_or("Undead immunity unavailable: classify whether this Fortitude effect affects objects before resolving it")?
        } else {
            false
        };
        let is_scrying = self
            .pack
            .spells
            .values()
            .find(|spell| {
                spell.name.eq_ignore_ascii_case(&cast.spell)
                    || spell.id.eq_ignore_ascii_case(&cast.spell)
            })
            .is_some_and(|spell| {
                spell
                    .subschool
                    .as_deref()
                    .is_some_and(|school| school.eq_ignore_ascii_case("Scrying"))
            });
        let ghost_mind_check =
            d.class_play
                .tactics
                .ghost_mind_checks
                .get(casting)
                .filter(|check| {
                    check.spell == cast.spell
                        && check.caster_level == cast.caster_level
                        && check.caster_actor == cast.caster_actor
                });
        if r.target == "self"
            && is_scrying
            && crate::ninja::ghost_mind_active(d)
            && ghost_mind_check.is_none()
        {
            return Err("Resolve a matching Ghost Mind check for this spell, original caster and frozen caster level before detecting the ninja; stale records do not authorize another casting".into());
        }
        let mut sr_checked = None;
        let sr_applies =
            !cast.bypass_sr && rule.spell_resistance && (source != r.target.as_str() || r.trap);
        let lowered = if sr_applies && (defense.spell_resistance > 0 || protections.spell_immunity)
        {
            crate::spell_resistance::lowered(d, &r.target, r.sr_lowered)?
        } else {
            false
        };
        let cached_sr = if sr_applies {
            cast.sr_results.get(&r.target).copied()
        } else {
            None
        };
        let mut resisted = cached_sr.unwrap_or(false)
            || sr_applies && cached_sr.is_none() && protections.spell_immunity && !lowered;
        if let Some(result) = cached_sr {
            facts.push(format!(
                "Reused this casting's original SR result: resisted {result}; no repeat check"
            ));
        }
        if sr_applies && cached_sr.is_none() && protections.spell_immunity && !lowered {
            sr_checked = Some(true);
            facts.push("SR-style spell immunity prevents this spell".into());
        }
        if r.target == "self"
            && is_scrying
            && crate::ninja::ghost_mind_active(d)
            && ghost_mind_check.is_some_and(|check| !check.passed)
        {
            resisted = true;
            facts.push("Recorded Ghost Mind failure prevents this scrying effect from detecting the ninja; other recipients remain independent.".into());
        }
        let fear_spell = self
            .pack
            .spells
            .values()
            .find(|spell| {
                spell.name.eq_ignore_ascii_case(&cast.spell)
                    || spell.id.eq_ignore_ascii_case(&cast.spell)
            })
            .is_some_and(|spell| {
                spell
                    .descriptors
                    .iter()
                    .any(|descriptor| descriptor.eq_ignore_ascii_case("Fear"))
            });
        let native_name = self
            .pack
            .spells
            .values()
            .find(|spell| {
                spell.name.eq_ignore_ascii_case(&cast.spell)
                    || spell.id.eq_ignore_ascii_case(&cast.spell)
            })
            .map(|spell| spell.name.to_ascii_lowercase())
            .unwrap_or_else(|| cast.spell.to_ascii_lowercase());
        let resolve_sleep =
            crate::dragon_aura::body_immune(&self.pack, d, &r.target, BodyImmunity::Sleep)
                && matches!(native_name.as_str(), "sleep" | "deep slumber");
        let resolve_paralysis =
            crate::dragon_aura::body_immune(&self.pack, d, &r.target, BodyImmunity::Paralysis)
                && (matches!(
                    cast.impact,
                    Some(pcgen_core::combat::TouchImpact::Ghoul { .. })
                ) || matches!(
                    native_name.as_str(),
                    "hold person"
                        | "hold monster"
                        | "mass hold person"
                        | "mass hold monster"
                        | "hold person, mass"
                        | "hold monster, mass"
                ));
        if resolve_sleep || resolve_paralysis {
            resisted = true;
            facts.push("Active Draconic Resolve prevents this recognized sleep/paralysis effect; no general fear or mind-affecting immunity is inferred.".into());
        }
        if fear_spell && crate::paladin::fear_immune(d, &r.target) {
            resisted = true;
            facts.push("Active Paladin Aura of Courage prevents this fear effect.".into());
        }
        if ineligible
            || (matches!(
                cast.impact,
                Some(
                    pcgen_core::combat::TouchImpact::Idiocy { .. }
                        | pcgen_core::combat::TouchImpact::PhantomThreat { .. }
                )
            ) && (crate::combat::immune(&d.class_play, &r.target, BodyImmunity::MindAffecting)
                || d.class_play
                    .encounter
                    .combat
                    .get(&r.target)
                    .is_some_and(|c| c.intelligence == 0)))
            || (matches!(
                cast.impact,
                Some(pcgen_core::combat::TouchImpact::Fatigue { .. })
            ) && (crate::combat::immune(&d.class_play, &r.target, BodyImmunity::Fatigue)
                || crate::combat::condition(&d.class_play, &r.target, "fatigued")))
        {
            resisted = true;
            facts.push("Target type or condition immunity prevents this effect".into());
        }
        if undead_immune {
            resisted = true;
            facts.push("Undead type immunity prevents this effect".into());
        }
        if !cast.bypass_sr
            && !resisted
            && !cast
                .energy
                .is_some_and(|e| protections.immunity.contains(&e))
            && rule.spell_resistance
            && defense.spell_resistance > 0
            && (source != r.target.as_str() || r.trap)
            && !lowered
            && cached_sr.is_none()
        {
            if rule.harmless {
                resisted = true;
                sr_checked = Some(true);
                facts.push("Harmless spell: SR must be voluntarily lowered using the required standard action".into());
            } else {
                let die = r.sr_roll.ok_or("SR check d20 required")?;
                let power = crate::spell_resistance::penetration_power(self, d, &cast, &r.target)?;
                let planar =
                    crate::divine_mind::planar_spell_penetration(self, d, source, &r.target)?;
                if planar > 0 {
                    facts.push(format!("The Planes aura: +{planar} to caster-level penetration against an actual outsider; extraplanar subtype alone is insufficient."));
                }
                let total = i64::from(die)
                    + i64::from(cast.caster_level)
                    + i64::from(cast.penetration_bonus + power + planar);
                if power > 0 {
                    facts.push(format!(
                        "Spell Power +{power}: target injured by your melee weapon this encounter"
                    ));
                }
                resisted = total < i64::from(defense.spell_resistance);
                sr_checked = Some(resisted);
                facts.push(format!("SR: {die} + CL {} + penetration {} = {total} against {}; natural 1/20 have no automatic result",cast.caster_level,cast.penetration_bonus,defense.spell_resistance));
            }
        }
        let mut saving_context = d.clone();
        let saved = if resisted
            || cast
                .energy
                .is_some_and(|e| protections.immunity.contains(&e))
            || rule.save == SaveKind::None
        {
            None
        } else if r.waive_save {
            facts.push("Saving throw voluntarily waived".into());
            Some(false)
        } else {
            let die = r
                .save_roll
                .ok_or("Saving throw d20 required (or explicitly waive)")?;
            let psychic_aura =
                self.divine_mind_effect_save_bonus(d, &r.target, &cast.spell, rule.save)?;
            if psychic_aura > 0 {
                facts.push(format!("Life/Mental Power psychic aura: conditional +{psychic_aura} from native death/mind-affecting classification; excluded from unconditional entered saves."));
            }
            let class_bonus = psychic_aura
                + self.class_spell_save_bonus(d, &r.target, &cast.spell, rule.save)?
                + self.spellgrace_save_delta(d, &r.target, &cast.origin, rule.save)?
                + self.hexblade_arcane_resistance(d, &r.target, rule.save)?
                + self.wu_jen_mastery_save_delta(
                    d,
                    &r.target,
                    &cast.spell,
                    &cast.origin,
                    rule.save,
                )?;
            let nature_bonus =
                self.resist_natures_lure_bonus(d, &r.target, &cast.origin, rule.save)?;
            if nature_bonus != 0 {
                facts.push(format!(
                    "Resist Nature's Lure +{nature_bonus} against a fey spell-like ability"
                ));
            }

            if class_bonus != 0 {
                facts.push(format!(
                    "Conditional class save bonus +{class_bonus} against {}",
                    cast.spell
                ));
            }
            let trap_bonus = if r.trap && r.target == "self" && rule.save == SaveKind::Reflex {
                self.core_trap_sense_bonus(d)
            } else {
                0
            };
            if trap_bonus != 0 {
                facts.push(format!(
                    "Trap sense +{trap_bonus} on Reflex against this trap"
                ));
            }
            let courage_bonus =
                self.courage_spell_save_bonus(d, &r.target, &cast.spell, rule.save)?;
            let devotion_bonus =
                self.companion_spell_save_bonus(d, &r.target, &cast.spell, rule.save)?;
            if devotion_bonus > 0 {
                facts.push(format!(
                    "Companion Devotion: additional morale save bonus +{devotion_bonus}"
                ));
            }
            if courage_bonus > 0 {
                facts.push(format!(
                    "Courage sources: additional morale save bonus +{courage_bonus}"
                ));
            }
            let spirit_resistance =
                self.spirit_blessing_save_delta(d, &r.target, rule.save, cast.caster_spirit)?;
            let alignment_resistance =
                crate::divine_mind::alignment_save_delta(d, &r.target, source, rule.save)?;
            if alignment_resistance > 0 {
                facts.push(format!("Law/Chaos psychic aura: source creature {source}; resistance increase +{alignment_resistance}, competing with other resistance increases."));
            }
            let resistance_bonus =
                crate::augment_familiar::resistance_delta(d, &r.target, rule.save)?
                    .max(spirit_resistance)
                    .max(alignment_resistance);
            if spirit_resistance > 0 {
                facts.push(format!("Blessing of the Spirits: source is a spirit; resistance increase +{spirit_resistance}, taking the highest eligible resistance increase rather than stacking it."));
            }
            let bonus = courage_bonus.max(devotion_bonus)
                + nature_bonus
                + resistance_bonus
                + trap_bonus
                + class_bonus
                + match rule.save {
                    SaveKind::Fortitude => defense.fortitude,
                    SaveKind::Reflex => defense.reflex,
                    SaveKind::Will => defense.will,
                    SaveKind::None => unreachable!(),
                }
                - if ["shaken", "frightened", "panicked"]
                    .iter()
                    .any(|name| crate::combat::condition(&d.class_play, &r.target, name))
                {
                    2
                } else {
                    0
                }
                - if crate::combat::condition(&d.class_play, &r.target, "sickened") {
                    2
                } else {
                    0
                }
                + crate::necromancy::save_delta(
                    effective_state,
                    &r.target,
                    match rule.save {
                        SaveKind::Fortitude => "CON",
                        SaveKind::Reflex => "DEX",
                        _ => "WIS",
                    },
                )?;
            let fate_event = format!("spell:{casting}:{}:{event_key}", cast.round);
            let fate = self.consume_divine_mind_fate(
                d,
                &mut saving_context.class_play,
                &r.target,
                FateAuraRoll::SpellSave,
                casting,
                die,
                &fate_event,
                Some(rule.save),
                &mut facts,
            )?;
            let bonus = bonus + crate::feature_resolution::knight_code_delta(d, &r.target) + fate;
            let original_saved = crate::feature_resolution::saving_throw_succeeds(
                d,
                &r.target,
                die,
                bonus,
                i64::from(cast.save_dc),
            );
            let original_saved =
                if let Some(performance) = self.countersong_save_total(d, &r.target, &cast.spell) {
                    original_saved
                        || performance > i64::from(die) + i64::from(bonus)
                            && performance >= i64::from(cast.save_dc)
                } else {
                    original_saved
                };
            let die = if r.target == "self" {
                let die = self.guardian_spirit_save_roll(
                    d,
                    &mut saving_context.class_play,
                    GuardianSpiritSaveKind::Spell,
                    casting,
                    cast.round,
                    die,
                    &mut facts,
                )?;
                crate::swashbuckler::lucky_save_roll(
                    d,
                    &mut saving_context.class_play,
                    casting,
                    rule.save,
                    die,
                    original_saved,
                    &mut facts,
                )?
            } else {
                die
            };
            let success = crate::feature_resolution::saving_throw_succeeds(
                d,
                &r.target,
                die,
                bonus,
                i64::from(cast.save_dc),
            );
            facts.push(format!(
                "{:?}: d20 {die} + {bonus} against DC {}: {}",
                rule.save,
                cast.save_dc,
                if success { "saved" } else { "failed" }
            ));
            if die == 1 {
                facts.push("Natural 1: check exposed carried equipment separately if the spell can damage objects".into());
            }
            let success =
                if let Some(performance) = self.countersong_save_total(d, &r.target, &cast.spell) {
                    if performance > i64::from(die) + i64::from(bonus) {
                        facts.push(format!(
                            "Countersong substitutes Perform total {performance}"
                        ));
                        success || performance >= i64::from(cast.save_dc)
                    } else {
                        success
                    }
                } else {
                    success
                };
            Some(success)
        };
        let evasion = rule.save == SaveKind::Reflex
            && rule.on_save == SaveEffect::Half
            && self.evasion_with_freedom(d, &d.class_play, &r.target, actor, protections);
        let immune = cast
            .energy
            .is_some_and(|e| protections.immunity.contains(&e));
        let absorption = if let Some(request) = &r.absorb {
            if r.target != "self" {
                return Err(
                    "Absorb Spell applies only to the spellthief's own successful save".into(),
                );
            }
            if saved == Some(true) && !resisted && !r.waive_save {
                self.absorb_spell_before_impact(&saving_context, casting, request, &mut facts)?
            } else {
                facts.push("Absorb Spell did not trigger: no actual successful unresisted self save; normal spell outcome resolves.".into());
                None
            }
        } else {
            None
        };
        let absorbed = absorption.is_some();
        let mettle = saved == Some(true)
            && !r.waive_save
            && crate::hexblade::mettle_active(d, &r.target)
            && matches!(rule.save, SaveKind::Fortitude | SaveKind::Will)
            && matches!(rule.on_save, SaveEffect::Half | SaveEffect::Partial);
        let effect = if absorbed {
            "absorbed"
        } else if immune {
            "immune"
        } else if resisted {
            "resisted"
        } else if saved == Some(true) {
            if mettle {
                facts.push("Hexblade Mettle: actual successful Fortitude/Will save negates the normally lesser effect; extraordinary benefit retained after loss of supernatural powers.".into());
                "negated"
            } else {
                match rule.on_save {
                SaveEffect::Negates => "negated",
                SaveEffect::Half if evasion && protections.evasion != Evasion::None => "evaded",
                SaveEffect::Half => "half",
                SaveEffect::None => "full",
                SaveEffect::Partial => return Err("This partial-save outcome requires a source-specific lesser-effect transition; it is not ordinary half damage".into()),
            }
            }
        } else if evasion && protections.evasion == Evasion::Improved && !r.waive_save {
            "half"
        } else {
            "full"
        };
        if cast.shared_damage
            && r.damage_roll
                .zip(cast.shared_damage_roll)
                .is_some_and(|(a, b)| a != b)
        {
            return Err(
                "Area damage is already rolled for this casting; all targets use the same roll"
                    .into(),
            );
        }
        let rolled = r
            .damage_roll
            .or(cast.shared_damage_roll)
            .or_else(|| cast.damage_bounds.filter(|(a, b)| a == b).map(|(a, _)| a));
        let damage = if let Some(rolled) = rolled {
            let (min, max) = cast
                .damage_bounds
                .ok_or("A single damage packet is not available; do not enter a damage total")?;
            if rolled < min || rolled > max {
                return Err(format!(
                    "Damage total must be within the resolved {min}–{max} range"
                ));
            }
            let attack_bonus = if cast.hit_point_damage == Some(true) {
                i64::from(cast.attack_damage_bonus)
                    .checked_mul(if critical { 2 } else { 1 })
                    .ok_or("Attack damage bonus overflow")?
            } else {
                0
            };
            if attack_bonus != 0 {
                facts.push(format!("This attack's flat HP-damage rider adds {attack_bonus} after the verified spell dice roll, before save reduction and resistance; it does not alter future contacts or ability damage."));
            }
            let rolled = rolled
                .checked_add(attack_bonus)
                .ok_or("Attack damage total overflow")?;
            Some(match effect {
                "resisted" | "negated" | "immune" | "evaded" | "absorbed" => 0,
                "half" => rolled / 2,
                _ => rolled,
            })
        } else {
            None
        };
        let mut negative_healing = 0;
        let damage = if cast.damage_bounds.is_some() {
            let kind = cast
                .damage_kind
                .ok_or("Damage classification unavailable; HP cannot be resolved")?;
            let n = if matches!(
                effect,
                "resisted" | "negated" | "immune" | "evaded" | "absorbed"
            ) {
                0
            } else {
                damage.ok_or("Damage roll required before committing this event")?
            };
            let n = match kind {
                pcgen_core::combat::DamageKind::Energy(energy) => {
                    crate::encounter_health::energy_after_resistance(
                        &crate::spellthief_resistance::energy_protection(d, &r.target, protections),
                        energy,
                        n,
                        &mut facts,
                    )
                }
                pcgen_core::combat::DamageKind::NegativeEnergy
                    if effective_state
                        .actors
                        .get(&r.target)
                        .is_some_and(|actor| actor.body == TargetBody::Undead) =>
                {
                    negative_healing = n;
                    facts.push(
                        "Negative energy heals the undead target instead of causing HP damage"
                            .into(),
                    );
                    0
                }
                pcgen_core::combat::DamageKind::Untyped
                | pcgen_core::combat::DamageKind::NegativeEnergy => n,
            };
            let contact = if cast.requires_touch {
                d.class_play.touch_incorporeal_defenses.get(&format!(
                    "{casting}:touch-{}:{}",
                    cast.contact_sequence, r.target
                ))
            } else {
                None
            };
            let n = if let Some(contact) = contact {
                if contact.casting != casting
                    || contact.contact != cast.contact_sequence
                    || contact.target != r.target
                    || contact.seconds != d.class_play.encounter.seconds
                {
                    return Err("Touch incorporeal defense belongs to a different contact/time; resolve the original impact in order".into());
                }
                facts.push(format!("Original touch contact defense: Force aura {}, percentile {:?}, HP damage ignored {}",contact.force_aura,contact.die,contact.ignored));
                if contact.ignored {
                    0
                } else {
                    n
                }
            } else if r.target == "self" && cast.hit_point_damage != Some(false) {
                self.spirit_form_spell_damage(d, casting, &cast, n, &mut facts)?
            } else {
                n
            };
            Some(n)
        } else {
            if cast.hit_point_damage != Some(false) && !chill_undead {
                return Err(
                    "Damage packet unavailable; this event cannot be partially committed".into(),
                );
            }
            None
        };
        let mut state = absorption.unwrap_or(saving_context.class_play);
        if let Some(event) = state.cast_effects.get_mut(casting) {
            event.attack_damage_bonus = 0;
        }
        if negative_healing > 0 {
            crate::encounter_health::apply_healing(
                &mut state,
                &r.target,
                negative_healing,
                false,
                &mut facts,
            )?;
        }
        let victim_hp_before = if matches!(
            cast.impact,
            Some(pcgen_core::combat::TouchImpact::Vampiric { .. })
        ) {
            state
                .health
                .get(&r.target)
                .ok_or("Target HP unavailable for Vampiric Touch")?
                .current
        } else {
            0
        };
        if let Some(n) = damage.filter(|n| *n > 0) {
            let continuous =
                cast.recurring_damage && (cast.round > 0 || d.class_play.encounter.seconds == 0);
            if r.target == "self" {
                crate::loyal_death::trigger_spell(
                    self, d, &mut state, casting, &event_key, source, &cast, n, &mut facts,
                )?;
            }
            let injury_start = state.native_damage_events.len();
            let knight_hp = if r.target == "self" {
                let hp = state.health.get("self").ok_or("Self HP missing")?;
                Some((
                    hp.current,
                    hp.current
                        .checked_sub(n - hp.temporary.min(n))
                        .ok_or("Knight spell defeat HP overflow")?,
                ))
            } else {
                None
            };
            crate::encounter_health::apply_damage_concentration(
                self,
                d,
                &mut state,
                &r.target,
                n,
                r.massive_roll,
                self.effective_save_bonus(d, &r.target, SaveKind::Fortitude)?,
                continuous,
                &mut facts,
            )?;
            if r.target == "self" {
                for event in state
                    .native_damage_events
                    .iter_mut()
                    .skip(injury_start)
                    .filter(|event| event.target == "self")
                {
                    event.source = format!("Native spell injury {casting}, resolution {event_key}");
                }
            }
            if let Some((before, after)) = knight_hp {
                crate::tactical_features::record_native_knight_defeat(
                    d,
                    &mut state,
                    source,
                    &r.target,
                    &format!("spell:{casting}:{event_key}"),
                    before,
                    after,
                    &mut facts,
                )?;
            }
            if r.target == "self" && n > 0 {
                for (id, spell) in &mut state.spells {
                    if spell.ended.is_none()
                        && spell.concentration
                        && spell.controller == SpellController::Incantatrix
                    {
                        if state.actors["self"].unconscious || state.actors["self"].dead {
                            spell.controller = SpellController::None;
                            spell.awaiting_reassertion = true;
                            facts.push(format!("{id}: incapacitated; concentration lapsed, original caster may reassert"));
                        } else {
                            let damage_dc = if continuous { n / 2 } else { n };
                            let dc = 10 + damage_dc + i64::from(spell.spell_level);
                            let key = format!("{casting}:{}:{id}", cast.round);
                            state.concentration_checks.insert(
                                key.clone(),
                                ConcentrationCheck {
                                    spell: id.clone(),
                                    dc,
                                    success: None,
                                    fact: format!(
                                        "{id}: Concentration DC {dc}; {} damage {n}",
                                        if continuous {
                                            "continuous"
                                        } else {
                                            "interrupting"
                                        }
                                    ),
                                },
                            );
                            facts.push(format!("Concentration check pending: {key}, DC {dc}"));
                        }
                    }
                }
            }
        }
        if !matches!(
            effect,
            "resisted" | "negated" | "immune" | "evaded" | "absorbed"
        ) {
            self.resolve_touch_impact(
                d,
                &mut state,
                &cast,
                casting,
                r,
                saved,
                damage,
                victim_hp_before,
                &mut facts,
            )?;
        }
        if r.target == "self"
            && saved == Some(false)
            && !r.waive_save
            && !matches!(effect, "resisted" | "negated" | "immune" | "evaded")
            && state.combat_state.effects.values().any(|effect| {
                effect.casting == casting
                    && effect.target == "self"
                    && effect.expires > state.encounter.seconds
            })
            && self.pack.spells.values().any(|s| {
                (s.name.eq_ignore_ascii_case(&cast.spell) || s.id.eq_ignore_ascii_case(&cast.spell))
                    && s.school.eq_ignore_ascii_case("Enchantment")
            })
        {
            let snapshot = self.evaluate(d);
            if d.level_in_class("Spirit Shaman") >= 5
                && crate::spellthief::require_supernatural_use(d, "self").is_ok()
                && !state
                    .follow_guide_retries
                    .values()
                    .any(|retry| retry.casting == casting)
            {
                state.follow_guide_retries.insert(
                    format!("guide:self:{casting}"),
                    pcgen_core::rogue::SlipperyMindRetry {
                        casting: casting.into(),
                        save: rule.save,
                        dc: cast.save_dc,
                        due_seconds: state
                            .encounter
                            .seconds
                            .checked_add(6)
                            .ok_or("Follow the Guide time overflow")?,
                        resolved: false,
                    },
                );
                facts.push("Follow the Guide: one supernatural extra save at the original DC becomes available one round later.".into());
            }
            if crate::swashbuckler::slippery_mind(d, &snapshot.active_abilities)
                && !state
                    .slippery_mind
                    .values()
                    .any(|retry| retry.casting == casting)
            {
                let key = format!("slippery:self:{casting}");
                state
                    .slippery_mind
                    .entry(key)
                    .or_insert(pcgen_core::rogue::SlipperyMindRetry {
                        casting: casting.into(),
                        save: rule.save,
                        dc: cast.save_dc,
                        due_seconds: state
                            .encounter
                            .seconds
                            .checked_add(6)
                            .ok_or("Time overflow")?,
                        resolved: false,
                    });
                facts.push("Slippery Mind: one extra save at the original DC is available one round later.".into());
            }
        }
        facts.push(format!("Result: {effect}"));
        let outcome = DefenseOutcome {
            resisted,
            saved,
            damage,
            effect: effect.into(),
            facts: facts.clone(),
        };
        if lowered && sr_applies && cached_sr.is_none() {
            state
                .tactics
                .lowered_sr_exposures
                .insert((casting.into(), r.target.clone()));
        }
        let changed = state
            .cast_effects
            .get_mut(casting)
            .ok_or("Casting disappeared")?;
        if let Some(result) = sr_checked {
            changed.sr_results.insert(r.target.clone(), result);
        }
        if cast.rounds > 1 && !cast.requires_touch {
            changed.bound_target = Some(r.target.clone());
        }
        if cast.shared_damage {
            state
                .cast_effects
                .get_mut(casting)
                .ok_or("Casting disappeared")?
                .shared_damage_roll = rolled;
        }
        state
            .cast_effects
            .get_mut(casting)
            .ok_or("Casting disappeared")?
            .resolved
            .insert(event_key.clone(), outcome);
        crate::loyal_death::close_untriggered_spell(&mut state,casting,&event_key,"Original spell target resolution completed without triggering this survival declaration",&mut facts);
        state
            .spell_defense_times
            .entry(casting.into())
            .or_default()
            .insert(event_key, state.encounter.seconds);
        if cast.spell.eq_ignore_ascii_case("Magic Missile") {
            crate::magic_missile::finish_if_resolved(&mut state, casting);
        }
        if cast.spell.eq_ignore_ascii_case("Hail of Stone") {
            crate::one_round_casting::finish_hail_if_resolved(&mut state, casting);
        }
        state.revision = state.revision.checked_add(1).ok_or("Revision overflow")?;
        Ok(PlayResult {
            state,
            success: true,
            facts,
        })
    }
}

impl Engine {
    pub fn advance_damage_effect(
        &self,
        d: &CharacterDraft,
        casting: &str,
        end: bool,
    ) -> Result<PlayResult, String> {
        let mut state = d.class_play.clone();
        let c = state
            .cast_effects
            .get_mut(casting)
            .ok_or("Unknown casting")?;
        if c.ended || c.rounds <= 1 {
            return Err("No active recurring effect".into());
        }
        if !end && c.recurring_damage && state.encounter.seconds > 0 {
            let prefix = format!("{}:", c.round);
            let resolved_at=d.class_play.spell_defense_times.get(casting)
                .and_then(|times|times.iter().filter(|(key,_)|key.starts_with(&prefix)).map(|(_,seconds)|*seconds).min())
                .ok_or("Resolve the current recurring damage round with an actual timestamp before advancing it")?;
            let due = resolved_at
                .checked_add(6)
                .ok_or("Recurring damage round time overflow")?;
            if state.encounter.seconds < due {
                return Err(format!("The next recurring damage round is not due until encounter second {due}; advancing it cannot repeat damage or Warmage Edge in the same round"));
            }
        }
        if !end
            && !c
                .resolved
                .keys()
                .any(|key| key.starts_with(&format!("{}:", c.round)))
        {
            return Err("Resolve this round before advancing the damage effect".into());
        }
        if end {
            c.ended = true;
        } else {
            c.round += 1;
            c.shared_damage_roll = None;
            c.ended = c.round >= c.rounds;
        }
        let facts = vec![format!(
            "{}: round {}/{}; {}",
            c.spell,
            c.round + 1,
            c.rounds,
            if c.ended { "ended" } else { "active" }
        )];
        crate::feature_resolution::finish(state, true, facts)
    }
}

impl Engine {
    pub fn resolve_damage_concentration(
        &self,
        d: &CharacterDraft,
        id: &str,
        roll: u32,
    ) -> Result<PlayResult, String> {
        if !(1..=20).contains(&roll) {
            return Err("Concentration d20 must be 1-20".into());
        }
        let check = d
            .class_play
            .concentration_checks
            .get(id)
            .ok_or("Unknown concentration check")?;
        if check.success.is_some() {
            return Err("Concentration check already resolved".into());
        }
        let spell = d
            .class_play
            .spells
            .get(&check.spell)
            .ok_or("Controlled spell unavailable")?;
        if spell.ended.is_some() || spell.controller != SpellController::Incantatrix {
            return Err("Concentration already ended".into());
        }
        let total = self.skill_check_total(d, "Concentration", Some(roll), true)?;
        let bonus = total - i64::from(roll);
        let success = total >= check.dc;
        let mut state = if success {
            d.class_play.clone()
        } else {
            self.spell_control(d, &check.spell, &ControlEvent::Lapse)?
                .state
        };
        let fact = format!(
            "{}; d20 {roll} + {bonus}: {} (no automatic natural 1/20 result)",
            check.fact,
            if success {
                "maintained"
            } else {
                "concentration lapsed"
            }
        );
        let c = state.concentration_checks.get_mut(id).unwrap();
        c.success = Some(success);
        c.fact = fact.clone();
        if success {
            state.revision = state.revision.checked_add(1).ok_or("Revision overflow")?;
        }
        Ok(PlayResult {
            state,
            success,
            facts: vec![fact],
        })
    }
}
