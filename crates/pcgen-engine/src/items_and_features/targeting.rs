//! Named recipients and current scene facts; no caller-supplied legality flags.
use crate::{CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{class_play::*, magic::*};
pub use pcgen_engine_core::play_queries::targeting::distance;
use std::collections::BTreeSet;
#[derive(Debug)]
pub struct TargetResolution {
    pub eligible: Vec<String>,
    pub rejected: Vec<String>,
}
impl Engine {
    /// CW p.116: ownership is separate from creature type or willingness.
    pub(crate) fn familiar_spell_target_eligible(
        &self,
        d: &CharacterDraft,
        spell: &str,
        caster: &str,
        target: &str,
    ) -> bool {
        let requires_familiar = self
            .pack()
            .spells
            .values()
            .find(|entry| {
                entry.name.eq_ignore_ascii_case(spell) || entry.id.eq_ignore_ascii_case(spell)
            })
            .is_some_and(|entry| entry.name.eq_ignore_ascii_case("Augment Familiar"));
        !requires_familiar
            || caster != target
                && d.class_play
                    .combat
                    .tactics
                    .encounter_familiars
                    .get(target)
                    .is_some_and(|(master, source)| master == caster && !source.trim().is_empty())
    }
    pub(crate) fn require_familiar_spell_target(
        &self,
        d: &CharacterDraft,
        spell: &str,
        caster: &str,
        target: &str,
    ) -> EngineResult<()> {
        if !self.familiar_spell_target_eligible(d, spell, caster, target) {
            return Err(EngineError::rule_failure("Augment Familiar requires the actual caster's own sourced encounter familiar; willingness, alliance, animal type or another master's familiar does not establish ownership"));
        }
        Ok(())
    }
}
/// Resolve approach only for the actor that caused the recorded turning.
/// Endpoints do not describe intermediate squares of a longer route.
pub(crate) fn end_turning_on_approach(
    state: &mut ClassPlay,
    origin: &str,
    before: &SceneActor,
    after: &SceneActor,
) {
    let ended: Vec<String> = state
        .scene
        .encounter
        .conditions
        .iter()
        .filter(|effect| effect.source == "Turn Undead" && effect.name == "turned")
        .filter(|effect| {
            state
                .divine
                .necromancy
                .turning_sources
                .get(&effect.target)
                .map(|record| record.origin.as_str())
                .unwrap_or("self")
                == origin
        })
        .filter(|effect| {
            crate::monk_actions::actor_plane(state, origin)
                == crate::monk_actions::actor_plane(state, &effect.target)
        })
        .filter_map(|effect| {
            state
                .scene
                .actors
                .get(&effect.target)
                .filter(|target| {
                    distance(after, target) <= 10
                        && distance(after, target) < distance(before, target)
                })
                .map(|_| effect.target.clone())
        })
        .collect();
    state.scene.encounter.conditions.retain(|effect| {
        !(effect.source == "Turn Undead"
            && effect.name == "turned"
            && ended.contains(&effect.target))
    });
    for target in ended {
        state.divine.necromancy.turning_sources.remove(&target);
        state.divine.necromancy.turning_checks.remove(&target);
    }
}

pub fn range_feet(
    range: SpellRange,
    cl: i32,
    multiplier: u32,
    fixed: Option<u32>,
) -> EngineResult<Option<u32>> {
    let cl = u64::try_from(cl).map_err(|_| EngineError::invalid_input("Negative caster level"))?;
    let base = match range {
        SpellRange::Close => Some(25 + 5 * (cl / 2)),
        SpellRange::Medium => Some(100 + 10 * cl),
        SpellRange::Long => Some(400 + 40 * cl),
        SpellRange::Fixed => fixed.map(u64::from),
        _ => None,
    };
    base.map(|n| {
        n.checked_mul(u64::from(multiplier))
            .and_then(|n| u32::try_from(n).ok())
            .ok_or_else(|| EngineError::overflow("spell range"))
    })
    .transpose()
}
fn unique(ids: &[String]) -> EngineResult<()> {
    if ids.iter().collect::<BTreeSet<_>>().len() != ids.len() {
        return Err(EngineError::invalid_input("Duplicate recipient ID"));
    }
    Ok(())
}
impl Engine {
    pub(crate) fn exceeds_spell_target_size(
        &self,
        d: &CharacterDraft,
        target: &str,
        rule: Option<&TargetingRule>,
    ) -> EngineResult<bool> {
        let Some(maximum) = rule.and_then(|rule| rule.maximum_size) else {
            return Ok(false);
        };
        let rank = if target == "self" {
            let snapshot = self.evaluate(d);
            if !snapshot.is_available() {
                return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
            }
            snapshot.size_rank
        } else {
            *d.class_play
                .combat
                .tactics
                .actor_size_categories
                .get(target)
                .ok_or_else(|| {
                    EngineError::missing_evidence(
                        "Record the recipient's actual size category before resolving this size-limited spell",
                    )
                })? as usize
        };
        Ok(rank > maximum as usize)
    }
    pub fn save_scene_actor(
        &self,
        d: &CharacterDraft,
        id: &str,
        actor: SceneActor,
    ) -> EngineResult<crate::class_play::PlayResult> {
        if id.trim().is_empty()
            || id.len() > 100
            || actor.space == 0
            || actor.space > 6
            || actor.x.unsigned_abs() > 10000
            || actor.y.unsigned_abs() > 10000
            || actor.touch_reach_feet > 100
        {
            return Err(EngineError::invalid_input("Actor needs an ID, coordinates within 10000 squares, footprint 1–6, and reach 0–100 feet"));
        }
        let types = [
            "aberration",
            "animal",
            "construct",
            "dragon",
            "elemental",
            "fey",
            "giant",
            "humanoid",
            "magical_beast",
            "monstrous_humanoid",
            "ooze",
            "outsider",
            "plant",
            "undead",
            "vermin",
            "object",
        ];
        if !types.contains(&actor.creature_type.as_str())
            || matches!(actor.body, TargetBody::Living)
                && ["construct", "undead", "object"].contains(&actor.creature_type.as_str())
            || matches!(
                actor.body,
                TargetBody::Construct | TargetBody::LivingConstruct
            ) && actor.creature_type != "construct"
            || actor.body == TargetBody::Undead && actor.creature_type != "undead"
            || actor.body == TargetBody::Object && actor.creature_type != "object"
        {
            return Err(EngineError::invalid_input(
                "Body and creature type disagree",
            ));
        }
        let mut state = d.class_play.clone();
        // An undead approaching its turner does not end the effect.
        crate::dragon_aura::refresh(&mut state);
        if let Some(previous) = state.scene.actors.get(id).cloned() {
            end_turning_on_approach(&mut state, id, &previous, &actor);
        }
        if state.scene.actors.get(id).is_some_and(|previous| {
            previous.body != actor.body
                || previous.creature_type != actor.creature_type
                || previous.space != actor.space
        }) {
            state.combat.tactics.actor_size_categories.remove(id);
        }
        state.scene.actors.insert(id.into(), actor);
        let mut ledger = d.encounter_ledger.clone();
        crate::feature_resolution::refresh_ledger_aura_state(&mut state, &mut ledger);
        state.revision = state
            .revision
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        Ok(crate::class_play::PlayResult {
            ledger: Some(ledger),
            state,
            success: true,
            facts: vec![format!(
                "Updated scene actor {id}; existing tapestry membership is unchanged"
            )],
        })
    }
    pub fn weave_members(&self, d: &CharacterDraft, ids: &[String]) -> EngineResult<()> {
        unique(ids)?;
        if !d.class_play.scene.actors.contains_key("self") {
            return Err(EngineError::missing_evidence(
                "Register caster scene actor with ID self",
            ));
        }
        for id in ids {
            if id == "self" {
                return Err(EngineError::invalid_input(
                    "The caster is connected automatically and is not an ally slot",
                ));
            }
            let a = d.class_play.scene.actors.get(id).ok_or_else(|| {
                EngineError::missing_evidence(format!("Unknown scene actor {id}"))
            })?;
            if !a.living()
                || !a.allied
                || !a.willing()
                || !matches!(a.path, TargetPath::Clear | TargetPath::TransparentSolid)
            {
                return Err(EngineError::rule_failure(format!(
                    "{id}: weaving requires a living, willing ally in sight"
                )));
            }
        }
        Ok(())
    }
    /// `storage` targets the tapestry itself. Only membership and the single
    /// casting decision bind now; creature legality and geometry bind at release.
    pub fn tapestry_targets(
        &self,
        d: &CharacterDraft,
        spell: &str,
        selection: &TapestryTargets,
        range: SpellRange,
        feet: Option<u32>,
        storage: bool,
    ) -> EngineResult<TargetResolution> {
        unique(&selection.recipients)?;
        let t = d
            .class_play
            .scene
            .resources
            .tapestry
            .as_ref()
            .ok_or_else(|| EngineError::rule_failure("Weave a tapestry first"))?;
        let def = self
            .pack()
            .spells
            .values()
            .find(|s| s.name.eq_ignore_ascii_case(spell) || s.id.eq_ignore_ascii_case(spell))
            .ok_or_else(|| EngineError::invalid_input("Unknown spell"))?;
        let rule = def.profile.targeting.as_ref().ok_or_else(|| {
            EngineError::rule_data(format!(
                "{}: structured targeting rules unavailable",
                def.name
            ))
        })?;
        if rule.choices.is_empty() {
            if selection.choice.as_ref().is_some_and(|c| !c.is_empty()) {
                return Err(EngineError::invalid_input(
                    "This spell has no supported casting choice",
                ));
            }
        } else if !selection
            .choice
            .as_ref()
            .is_some_and(|c| rule.choices.contains(c))
        {
            return Err(EngineError::invalid_input(format!(
                "Choose one shared spell option: {}",
                rule.choices.join(", ")
            )));
        }
        let caster = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Caster scene actor unavailable"))?;
        let mut result = TargetResolution {
            eligible: vec![],
            rejected: vec![],
        };
        for id in &selection.recipients {
            if id != "self" && !t.members.contains(id) {
                return Err(EngineError::rule_failure(format!(
                    "{id} is not connected to this tapestry"
                )));
            }
            let a = d.class_play.scene.actors.get(id).ok_or_else(|| {
                EngineError::missing_evidence(format!("Scene actor {id} unavailable"))
            })?;
            if storage {
                result.eligible.push(id.clone());
                continue;
            }
            let dist = distance(caster, a);
            let magical_type = self.magical_creature_type(d, id)?;
            let oversized = self.exceeds_spell_target_size(d, id, Some(rule))?;
            let reason = if a.body == TargetBody::Object || a.dead {
                Some("objects cannot receive tapestry spells")
            } else if rule.requires_willing && !a.willing() {
                Some("recipient is unwilling")
            } else if rule.living_only && !a.living() {
                Some("spell requires a living creature")
            } else if oversized {
                Some("recipient exceeds the spell's maximum size")
            } else if rule.allied_only && id != "self" && !a.allied {
                Some("spell requires an allied creature")
            } else if !rule.creature_types.is_empty()
                && !rule
                    .creature_types
                    .iter()
                    .any(|kind| kind.eq_ignore_ascii_case(&magical_type))
            {
                Some("creature type excluded by this spell")
            } else if id != "self"
                && matches!(a.path, TargetPath::Solid | TargetPath::TransparentSolid)
            {
                Some("solid barrier blocks line of effect")
            } else if range == SpellRange::Touch && dist > caster.touch_reach_feet {
                Some("outside touch reach")
            } else if range != SpellRange::Touch
                && dist
                    > feet
                        .ok_or_else(|| EngineError::rule_data("Numeric spell range unavailable"))?
            {
                Some("outside spell range")
            } else if id != "self"
                && a.path == TargetPath::Obscured
                && dist > caster.touch_reach_feet
            {
                Some("target cannot be seen or touched")
            } else {
                None
            };
            if let Some(why) = reason {
                result.rejected.push(format!("{id}: {why} ({dist} feet)"));
            } else {
                result.eligible.push(id.clone());
            }
        }
        if !storage {
            if let Some(max) = rule.max_pair_distance_feet {
                for (i, id) in result.eligible.iter().enumerate() {
                    for other in &result.eligible[i + 1..] {
                        if distance(
                            &d.class_play.scene.actors[id],
                            &d.class_play.scene.actors[other],
                        ) > max
                        {
                            return Err(EngineError::rule_failure(format!("{id} and {other} exceed the spell's {max}-foot separation limit; select a smaller group")));
                        }
                    }
                }
            }
        }
        Ok(result)
    }
}
