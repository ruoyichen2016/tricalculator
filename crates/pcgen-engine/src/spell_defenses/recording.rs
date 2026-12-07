//! Conditional class spell-save bonuses and spell/SLA effect recording.

use crate::{CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{class_play::*, domain::SpellDefinition, magic::*};
use std::collections::{BTreeMap, HashMap};

pub(super) fn compute_recurring_rounds(
    formula: Option<&str>,
    cl: i32,
    metamagic: &[SpellRule],
) -> EngineResult<u32> {
    let Some(formula) = formula else {
        return Ok(1);
    };
    let bindings = HashMap::from([("CASTERLEVEL".into(), cl)]);
    let base = pcgen_formula::Formula::parse(formula)
        .and_then(|f| f.eval_i32(&bindings))
        .map_err(|e| EngineError::formula(format!("Recurring duration unavailable: {e}")))?;
    let n = if metamagic.contains(&SpellRule::Persistent) {
        14400
    } else {
        base.checked_mul(if metamagic.contains(&SpellRule::Extend) {
            2
        } else {
            1
        })
        .ok_or_else(|| EngineError::overflow("Duration overflow"))?
    };
    u32::try_from(n)
        .ok()
        .filter(|n| *n > 0)
        .ok_or_else(|| EngineError::invalid_input("Invalid recurring duration"))
}

pub(super) fn derive_undead_immunity(def: &SpellDefinition) -> Option<bool> {
    if def.school.eq_ignore_ascii_case("Enchantment")
        || def.descriptors.iter().any(|v| {
            ["Mind-Affecting", "Death"]
                .iter()
                .any(|k| v.eq_ignore_ascii_case(k))
        })
    {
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
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SpellEffectRecord<'a> {
    pub spell: &'a str,
    pub cl: i32,
    pub dc: i32,
    pub damage: Option<&'a crate::class_actions::DamageResolution>,
    pub use_feats: bool,
    pub metamagic: &'a [SpellRule],
}

impl Engine {
    /// Conditional class bonuses are not part of the unconditional save totals.
    /// Resolve the school from the spell catalog, not from a caller's verdict.
    pub fn class_spell_save_bonus(
        &self,
        d: &CharacterDraft,
        target: &str,
        spell: &str,
        save: SaveKind,
    ) -> EngineResult<i32> {
        if target != "self" || save == SaveKind::None {
            return Ok(0);
        }
        let definition = self
            .pack()
            .spells
            .values()
            .find(|s| s.name.eq_ignore_ascii_case(spell) || s.id.eq_ignore_ascii_case(spell))
            .ok_or_else(|| {
                EngineError::invalid_input("Unknown spell for conditional class save")
            })?;
        if !definition.school.eq_ignore_ascii_case("Enchantment") {
            return Ok(0);
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(
                "Character class defenses unavailable",
            ));
        }
        let has = |id: &str| snapshot.active_abilities.iter().any(|a| a == id);
        let still_mind = if has("monk_~_still_mind") { 2 } else { 0 };
        let indomitable = if save == SaveKind::Will
            && d.class_play
                .scene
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
    ) -> EngineResult<i32> {
        if target != "self"
            || !crate::druid_actions::druid_abilities_available(d)
            || save == SaveKind::None
            || !matches!(origin, EffectOrigin::SpellLike { creature_type, .. } if creature_type.eq_ignore_ascii_case("Fey"))
        {
            return Ok(0);
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(
                "Character class defenses unavailable",
            ));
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
    ) -> EngineResult<String> {
        let mut aura_context = d.clone();
        aura_context.class_play = state.clone();
        if crate::corruption_aura::affects(&aura_context, actor_id) {
            return Err(EngineError::rule_failure(
                "An enemy inside Corruption and Madness must commit its actual source SLA attempt and Concentration check before effect creation; use its source-bound successful-attempt materializer",
            ));
        }
        let actor = state
            .scene
            .actors
            .get(actor_id)
            .ok_or_else(|| EngineError::missing_evidence("Unknown SLA source actor"))?;
        if actor.creature_type.trim().is_empty() {
            return Err(EngineError::missing_evidence(
                "SLA source creature type is required",
            ));
        }
        let origin = EffectOrigin::SpellLike {
            actor_id: actor_id.into(),
            creature_type: self
                .magical_creature_type(&aura_context, actor_id)
                .map_err(EngineError::from_legacy)?,
        };
        let caster_spirit = self
            .spirit_shaman_target_eligibility(&aura_context, actor_id, None)
            .ok();
        let caster_incorporeal = Some(crate::spirit_form::incorporeal(state, actor_id));
        let key = self.record_spell_effect(
            d,
            state,
            SpellEffectRecord {
                spell,
                cl: caster_level,
                dc: save_dc,
                damage: None,
                use_feats: false,
                metamagic: &[],
            },
        )?;
        let event = state
            .scene
            .cast_effects
            .get_mut(&key)
            .ok_or_else(|| EngineError::rule_failure("Recorded SLA effect unavailable"))?;
        event.origin = origin;
        event.caster_actor = Some(actor_id.into());
        event.caster_spirit = caster_spirit;
        event.caster_incorporeal = caster_incorporeal;
        if event.spell.eq_ignore_ascii_case("Shield") {
            event.bound_target = Some(actor_id.into());
        }
        let plane = crate::monk_actions::actor_plane(state, actor_id);
        state.scene.casting_planes.insert(key.clone(), plane);
        Ok(key)
    }

    pub fn record_spell_effect(
        &self,
        d: &CharacterDraft,
        state: &mut ClassPlay,
        record: SpellEffectRecord<'_>,
    ) -> EngineResult<String> {
        let SpellEffectRecord {
            spell,
            cl,
            dc,
            damage,
            use_feats,
            metamagic,
        } = record;
        let def = self
            .pack()
            .spells
            .values()
            .find(|s| s.name.eq_ignore_ascii_case(spell) || s.id.eq_ignore_ascii_case(spell))
            .ok_or_else(|| EngineError::invalid_input("Unknown spell"))?;
        crate::augment_familiar::require_duration_metamagic(&def.name, metamagic)?;
        let has = |name: &str| {
            self.pack().entities.iter().any(|e| {
                e.name.eq_ignore_ascii_case(name)
                    && crate::effects::ability_matches_draft(self.pack(), d, e)
            })
        };
        let penetration_bonus = if use_feats {
            2 * i32::from(has("Spell Penetration"))
                + 2 * i32::from(has("Greater Spell Penetration"))
        } else {
            0
        };
        let rounds =
            compute_recurring_rounds(def.profile.recurring_rounds.as_deref(), cl, metamagic)?;
        let key = format!("cast-{}-{}", state.revision, state.scene.cast_effects.len());
        let plane = crate::monk_actions::actor_plane(state, "self");
        state.scene.casting_planes.insert(key.clone(), plane);
        let caster_incorporeal = state
            .scene
            .actors
            .contains_key("self")
            .then(|| crate::spirit_form::incorporeal(state, "self"));
        state.scene.cast_effects.insert(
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
                undead_immunity: derive_undead_immunity(def),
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
                .combat
                .tactics
                .pending_single_rays
                .insert(key.clone(), state.scene.encounter.seconds);
        }
        if def.name.eq_ignore_ascii_case("Magic Missile") {
            state
                .combat
                .tactics
                .pending_magic_missiles
                .insert(key.clone(), state.scene.encounter.seconds);
        }
        Ok(key)
    }
}
