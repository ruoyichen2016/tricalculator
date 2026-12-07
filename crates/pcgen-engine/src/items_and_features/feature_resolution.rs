//! Data-driven class actions commit atomically to the shared encounter model.
use crate::{
    class_features::ResolvedClassFeature, class_play::PlayResult, CharacterDraft, Engine,
    EngineError, EngineResult,
};
use pcgen_core::{class_play::*, magic::*};
pub(crate) use pcgen_engine_core::play_queries::feature_resolution::encounter_stats;

pub(crate) fn finish(
    mut state: ClassPlay,
    success: bool,
    mut facts: Vec<String>,
) -> EngineResult<PlayResult> {
    crate::duskblade_attunement::refresh_lights(&mut state);
    crate::psionic_focus::refresh(&mut state);
    crate::loyal_death::end_if_dead(&mut state);
    crate::physical_power::expire(&mut state, &mut facts)?;
    crate::loyal_death::end_if_dead(&mut state);
    crate::native_powers::refresh(&mut state, &mut facts)?;
    crate::consumption_mantle::refresh(&mut state, &mut facts)?;
    crate::hexblade_familiar::capture_bound_death(&mut state);
    crate::ambush::refresh_companion_link_deaths(&mut state, &mut facts);
    crate::class_play::end_incompatible_attention(&mut state);
    crate::one_round_casting::refresh(&mut state);
    crate::concentration::refresh_detections(&mut state);
    crate::spirit_form::refresh(&mut state);
    crate::augment_familiar::refresh(&mut state);
    crate::dragon_vitality::refresh_commune(&mut state);
    crate::dragon_aura::refresh(&mut state);
    crate::tactical_features::refresh_challenge_expiry(&mut state);
    crate::ninja_ghost::refresh_invisible_step(&mut state);
    crate::bard::refresh_performances(&mut state);
    crate::paladin::refresh_mount(&mut state);
    crate::druid_actions::refresh(&mut state);
    crate::monk_actions::refresh_stunned_held_objects(&mut state, &mut facts);
    crate::spell_resistance::prune_restored_queue(&mut state);
    crate::fear::refresh_escalations(&mut state);
    state.revision = state
        .revision
        .checked_add(1)
        .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
    if state
        .martial_stealth
        .cursed_blow_opportunity
        .as_ref()
        .is_some_and(|event| {
            event.available_revision != state.revision
                || event.seconds != state.scene.encounter.seconds
        })
    {
        state.martial_stealth.cursed_blow_opportunity = None;
    }
    state
        .martial_stealth
        .cursed_blow_effects
        .retain(|effect| effect.expires > state.scene.encounter.seconds);
    state
        .arcane
        .hexblade_curses
        .retain(|curse| curse.expires > state.scene.encounter.seconds);
    Ok(PlayResult {
        state,
        ledger: None,
        success,
        facts,
    })
}

pub(crate) fn finish_ledger(
    state: ClassPlay,
    ledger: pcgen_core::encounter_ledger::EncounterLedger,
    success: bool,
    facts: Vec<String>,
) -> EngineResult<PlayResult> {
    let mut res = finish(state, success, facts)?;
    res.ledger = Some(ledger);
    Ok(res)
}
pub(crate) fn choose_feint_action(
    best: &str,
    requested: Option<&str>,
) -> EngineResult<&'static str> {
    let chosen = requested.unwrap_or(best);
    match chosen {
        "standard" => Ok("standard"),
        "move" if matches!(best, "move" | "swift") => Ok("move"),
        "swift" if best == "swift" => Ok("swift"),
        _ => Err(EngineError::invalid_input(
            "Choose standard, or a move/swift feint action actually granted by current features",
        )),
    }
}
fn die(value: Option<u32>) -> EngineResult<u32> {
    value
        .filter(|n| (1..=20).contains(n))
        .ok_or_else(|| EngineError::invalid_input("A d20 roll from 1 to 20 is required"))
}
fn val(f: &ResolvedClassFeature, name: &str) -> EngineResult<i32> {
    f.values
        .get(name)
        .copied()
        .ok_or_else(|| EngineError::rule_data(format!("{}: missing rule value {name}", f.name)))
}
pub(crate) fn record_feint(
    state: &mut ClassPlay,
    ledger: &mut pcgen_core::encounter_ledger::EncounterLedger,
    target: &str,
    spell_eligible: bool,
) -> EngineResult<()> {
    let expiry = state
        .scene
        .encounter
        .seconds
        .checked_add(6)
        .ok_or_else(|| EngineError::overflow("Feint time overflow"))?;
    let expires_own_turn = state
        .combat
        .tactics
        .reactive_actions
        .as_ref()
        .map(|turn_ledger| {
            turn_ledger
                .turn
                .checked_add(1)
                .ok_or_else(|| EngineError::overflow("Feint turn overflow"))
        })
        .transpose()?;
    ledger.set_encounter_feint(target, expiry);
    state.combat.feint_timing.insert(
        target.into(),
        pcgen_core::magic::FeintTiming {
            expires_own_turn,
            spell_eligible,
        },
    );
    Ok(())
}
/// Evaluate every committed waypoint, not only the final square. Returning to
/// melee later on the same route cannot restore a feint that was already lost.
pub(crate) fn break_feints_on_route(
    state: &mut ClassPlay,
    ledger: &mut pcgen_core::encounter_ledger::EncounterLedger,
    moving: &str,
    steps: &[[i32; 2]],
) -> usize {
    let Some(mover) = state.scene.actors.get(moving) else {
        return 0;
    };
    let lost = ledger
        .encounter_feints()
        .into_keys()
        .filter(|target| {
            if moving != "self" && target.as_str() != moving {
                return false;
            }
            let Some(origin) = state.scene.actors.get("self") else {
                return true;
            };
            let Some(opponent) = state.scene.actors.get(target) else {
                return true;
            };
            steps.iter().any(|position| {
                let mut at = mover.clone();
                at.x = position[0];
                at.y = position[1];
                let (a, b) = if moving == "self" {
                    (&at, opponent)
                } else {
                    (origin, &at)
                };
                crate::targeting::distance(a, b) > a.touch_reach_feet
            })
        })
        .collect::<Vec<_>>();
    let count = lost.len();
    for target in lost {
        ledger.remove_encounter_feint(&target);
        state.combat.feint_timing.remove(&target);
    }
    count
}
pub(crate) fn consume_feint(
    state: &mut ClassPlay,
    ledger: &mut pcgen_core::encounter_ledger::EncounterLedger,
    target: &str,
    facts: &mut Vec<String>,
) {
    if ledger.remove_encounter_feint(target).is_some() {
        facts.push(format!(
            "Next-melee feint against {target} consumed by this attack, including a miss."
        ));
    }
    state.combat.feint_timing.remove(target);
}
pub(crate) fn spell_feint_applies(d: &CharacterDraft, target: &str) -> bool {
    d.class_play
        .combat
        .feint_timing
        .get(target)
        .is_some_and(|timing| timing.spell_eligible)
        && feint_applies(d, target)
}
/// Surprise Casting is expended by the next committed spell, even when that
/// spell does not select the feinted opponent. Ordinary melee-only feints remain.
pub(crate) fn consume_spell_feints(
    state: &mut ClassPlay,
    ledger: &mut pcgen_core::encounter_ledger::EncounterLedger,
) {
    let targets = state
        .combat
        .feint_timing
        .iter()
        .filter(|(_, timing)| timing.spell_eligible)
        .map(|(target, _)| target.clone())
        .collect::<Vec<_>>();
    for target in targets {
        ledger.remove_encounter_feint(&target);
        state.combat.feint_timing.remove(&target);
    }
}
pub(crate) fn feint_applies(d: &CharacterDraft, target: &str) -> bool {
    crate::monk_actions::actor_plane(&d.class_play, "self")
        == crate::monk_actions::actor_plane(&d.class_play, target)
        && d.encounter_ledger
            .encounter_feint_until(target)
            .is_some_and(|until| {
                d.class_play
                    .combat
                    .feint_timing
                    .get(target)
                    .and_then(|timing| timing.expires_own_turn)
                    .map_or(until >= d.class_play.scene.encounter.seconds, |expiry| {
                        d.class_play
                            .combat
                            .tactics
                            .reactive_actions
                            .as_ref()
                            .is_some_and(|ledger| ledger.turn <= expiry)
                    })
            })
        && d.class_play
            .scene
            .actors
            .get("self")
            .zip(d.class_play.scene.actors.get(target))
            .is_some_and(|(a, b)| {
                crate::targeting::distance(a, b) <= a.touch_reach_feet
                    && b.path == TargetPath::Clear
            })
}
/// Source-bound normal/touch AC both include the same positive Dexterity
/// and explicitly registered dodge component. Do not deny either twice.
pub(crate) fn feint_ac_delta(
    d: &CharacterDraft,
    target: &str,
    invisibility_already_denied: bool,
) -> EngineResult<i32> {
    if !feint_applies(d, target) {
        return Ok(0);
    }
    let baseline = d
        .class_play
        .combat
        .feint_ac_provenance
        .get(target)
        .ok_or_else(|| {
            EngineError::missing_evidence(
                "Record target normal/touch AC and their included dodge bonus before native feint delivery",
            )
        })?;
    let normal = d
        .class_play
        .combat
        .tactics
        .actors
        .get(target)
        .ok_or_else(|| EngineError::missing_evidence("Register normal AC"))?
        .armor_class;
    let touch = d
        .class_play
        .scene
        .encounter
        .combat
        .get(target)
        .ok_or_else(|| EngineError::missing_evidence("Register touch AC"))?
        .touch_ac;
    if baseline.normal_ac != normal
        || baseline.touch_ac != touch
        || baseline.source.trim().is_empty()
        || !(0..=100).contains(&baseline.included_dodge)
    {
        return Err(EngineError::rule_failure("Feint AC provenance is stale; record the current complete normal/touch totals and included dodge contribution"));
    }
    if invisibility_already_denied {
        return Ok(0);
    }
    let already_denied = crate::combat::helpless(&d.class_play, target)
        || ["stunned", "blind", "blinded"]
            .iter()
            .any(|name| crate::combat::condition(&d.class_play, target, name));
    let dex = if already_denied {
        0
    } else {
        (crate::necromancy::score(&d.class_play, target, "DEX")? - 10)
            .div_euclid(2)
            .max(0)
    };
    Ok(-dex - baseline.included_dodge)
}
pub(crate) fn refresh_aura_conditions(state: &mut ClassPlay) {
    crate::duskblade_attunement::refresh_lights(state);
    crate::psionic_focus::refresh(state);
    crate::spirit_shaman::refresh_meditation(state);
    crate::spirit_shaman::refresh_blessing_rite(state);
    crate::hexblade_familiar::capture_bound_death(state);
    crate::augment_familiar::refresh(state);
    crate::one_round_casting::refresh(state);
    crate::concentration::refresh_detections(state);
    crate::dragon_aura::refresh(state);
    crate::ninja_ghost::refresh_invisible_step(state);
    crate::class_play::end_incompatible_attention(state);
    crate::bard::refresh_performances(state);
    crate::druid_actions::refresh(state);
    crate::combat::refresh_stench(state);
    let active = |target: &String| {
        state
            .scene
            .actors
            .get(target)
            .is_none_or(|a| !a.dead && a.body == TargetBody::Undead)
    };
    state
        .divine
        .necromancy
        .commands
        .retain(|target, _| active(target));
    state
        .divine
        .necromancy
        .animated
        .retain(|target, _| active(target));
    state
        .divine
        .necromancy
        .spell_bonds
        .retain(|target, _| active(target));
    let self_unconscious = crate::combat::condition(state, "self", "unconscious");
    let lost_feints = state
        .combat
        .feint_timing
        .keys()
        .filter(|target| {
            let in_melee = state
                .scene
                .actors
                .get("self")
                .zip(state.scene.actors.get(*target))
                .is_some_and(|(origin, opponent)| {
                    !origin.dead
                        && !origin.unconscious
                        && !self_unconscious
                        && !opponent.dead
                        && crate::targeting::distance(origin, opponent) <= origin.touch_reach_feet
                        && opponent.path == TargetPath::Clear
                        && crate::monk_actions::actor_plane(state, "self")
                            == crate::monk_actions::actor_plane(state, target)
                });
            !in_melee
        })
        .cloned()
        .collect::<Vec<_>>();
    for target in lost_feints {
        state.combat.feint_timing.remove(&target);
    }
    let scene = &mut *state.scene;
    scene.encounter.conditions.retain(|c| {
        c.aura_radius_feet.is_none_or(|radius| {
            scene
                .actors
                .get("self")
                .zip(scene.actors.get(&c.target))
                .is_some_and(|(origin, target)| {
                    !origin.dead
                        && !origin.unconscious
                        && !self_unconscious
                        && !target.dead
                        && crate::targeting::distance(origin, target) <= radius
                        && matches!(target.path, TargetPath::Clear | TargetPath::Obscured)
                })
        })
    });
}

pub(crate) fn refresh_ledger_aura_state(
    state: &mut ClassPlay,
    ledger: &mut pcgen_core::encounter_ledger::EncounterLedger,
) {
    let now = state.scene.encounter.seconds;
    ledger.retain_quivering_palms(|target, until| {
        until > now
            && state
                .scene
                .actors
                .get(target)
                .is_some_and(|actor| !actor.dead)
    });
    let self_unconscious = crate::combat::condition(state, "self", "unconscious");
    let lost_feints = ledger
        .encounter_feints()
        .into_keys()
        .filter(|target| {
            let in_melee = state
                .scene
                .actors
                .get("self")
                .zip(state.scene.actors.get(target))
                .is_some_and(|(origin, opponent)| {
                    !origin.dead
                        && !origin.unconscious
                        && !self_unconscious
                        && !opponent.dead
                        && crate::targeting::distance(origin, opponent) <= origin.touch_reach_feet
                        && opponent.path == TargetPath::Clear
                        && crate::monk_actions::actor_plane(state, "self")
                            == crate::monk_actions::actor_plane(state, target)
                });
            !in_melee
        })
        .collect::<Vec<_>>();
    for target in lost_feints {
        ledger.remove_encounter_feint(&target);
        state.combat.feint_timing.remove(&target);
    }
    state
        .combat
        .feint_timing
        .retain(|target, _| ledger.encounter_feint_until(target).is_some());
}
fn spend(state: &mut ClassPlay, f: &ResolvedClassFeature, amount: u32) -> EngineResult<()> {
    if let Some(cap) = f.daily_uses {
        let key = format!("{}: {}", f.class_id, f.name);
        let spent = state.scene.resources.daily.entry(key).or_default();
        *spent = spent
            .checked_add(amount)
            .filter(|n| *n <= cap)
            .ok_or_else(|| EngineError::rule_failure("Insufficient daily resource"))?;
    }
    Ok(())
}
fn in_range(state: &ClassPlay, target: &str, feet: u32, sight: bool) -> EngineResult<()> {
    let a = state
        .scene
        .actors
        .get("self")
        .ok_or_else(|| EngineError::missing_evidence("Register self in the scene first"))?;
    let b = state
        .scene
        .actors
        .get(target)
        .ok_or_else(|| EngineError::missing_evidence("Unknown target"))?;
    if crate::targeting::distance(a, b) > feet
        || !matches!(b.path, TargetPath::Clear | TargetPath::Obscured)
        || sight && b.path != TargetPath::Clear
    {
        return Err(EngineError::rule_failure(format!(
            "{target}: out of range or path blocked"
        )));
    }
    Ok(())
}
/// Highest unconditional morale component, including the component already
/// present in recorded saves. Conditional spell bonuses add only an excess.
pub(crate) fn save_morale_component(d: &CharacterDraft, target: &str, kind: SaveKind) -> i32 {
    let key = match kind {
        SaveKind::Fortitude => "Fortitude",
        SaveKind::Reflex => "Reflex",
        SaveKind::Will => "Will",
        SaveKind::None => return 0,
    };
    let mut bonus = d
        .class_play
        .bard
        .save_morale_included
        .get(target)
        .and_then(|m| m.get(key))
        .copied()
        .unwrap_or(0)
        .max(0);
    if crate::bard_heroics::active(&d.class_play, target) {
        bonus = bonus.max(4);
    }
    if target == "self" && kind == SaveKind::Will {
        bonus = bonus.max(
            d.class_play
                .scene
                .encounter
                .rage
                .as_ref()
                .map_or(0, |r| r.will_bonus),
        );
        if let Some(challenge) = d.class_play.combat.tactics.fighting.as_ref().filter(|c| {
            crate::knight_defense::lawful(d) && c.expires > d.class_play.scene.encounter.seconds
        }) {
            bonus = bonus.max(challenge.bonus);
        }
    }
    bonus
}

pub(crate) fn knight_code_delta(d: &CharacterDraft, target: &str) -> i32 {
    if target == "self"
        && crate::knight_defense::lawful(d)
        && d.class_play
            .scene
            .resources
            .daily
            .get("knight_code_penalty")
            .copied()
            .unwrap_or(0)
            > 0
    {
        -2
    } else {
        0
    }
}
pub(crate) fn save_bonus(d: &CharacterDraft, target: &str, kind: SaveKind) -> EngineResult<i32> {
    let s = d.class_play.scene.defenses.get(target).ok_or_else(|| {
        EngineError::missing_evidence(format!("{target}: record saving throws first"))
    })?;
    let mut n = match kind {
        SaveKind::Fortitude => s.fortitude,
        SaveKind::Reflex => s.reflex,
        SaveKind::Will => s.will,
        SaveKind::None => 0,
    };
    if target == "self" && kind == SaveKind::Fortitude {
        n = n
            .checked_add(d.class_play.martial_stealth.scout_battle_save_adjustment)
            .ok_or_else(|| EngineError::overflow("Scout Fortitude adjustment overflow"))?;
    }
    if kind != SaveKind::None {
        n -= crate::dark_companion::penalty(d, target);
        n += knight_code_delta(d, target);
    }
    if kind != SaveKind::None {
        n += crate::paladin::divine_grace_save_delta(d, target)?;
    }
    if kind == SaveKind::Reflex {
        n += crate::divine_mind::time_reflex_delta(d, target)?;
    }

    n += crate::augment_familiar::resistance_delta(d, target, kind)?;
    if kind != SaveKind::None {
        let key = match kind {
            SaveKind::Fortitude => "Fortitude",
            SaveKind::Reflex => "Reflex",
            _ => "Will",
        };
        let included = d
            .class_play
            .bard
            .save_morale_included
            .get(target)
            .and_then(|m| m.get(key))
            .copied()
            .unwrap_or(0)
            .max(0);
        n += (save_morale_component(d, target, kind) - included).max(0);
    }
    if kind == SaveKind::Fortitude {
        n += crate::bard_greatness::fortitude_delta(&d.class_play, target);
    }
    if ["shaken", "frightened", "panicked"]
        .iter()
        .any(|name| crate::combat::condition(&d.class_play, target, name))
    {
        n -= 2;
    }
    n += crate::necromancy::save_delta(
        &d.class_play,
        target,
        match kind {
            SaveKind::Fortitude => "CON",
            SaveKind::Reflex => "DEX",
            _ => "WIS",
        },
    )?;
    if crate::combat::condition(&d.class_play, target, "sickened") {
        n -= 2;
    }
    n -= crate::spellthief::cursed_blow_penalty(&d.class_play, target)
        + crate::hexblade::curse_penalty(&d.class_play, target);
    Ok(n)
}
/// PHB II p.28: Impetuous Endurance removes only natural-1 automatic failure.
/// Natural 20 still succeeds, and all other rolls must meet the actual DC.
pub(crate) fn saving_throw_succeeds(
    d: &CharacterDraft,
    target: &str,
    roll: u32,
    bonus: i32,
    dc: i64,
) -> bool {
    (1..=20).contains(&roll)
        && (roll == 20
            || (roll != 1 || target == "self" && d.level_in_class("Knight") >= 17)
                && i64::from(roll) + i64::from(bonus) >= dc)
}
pub(crate) fn fear_saved(
    d: &CharacterDraft,
    target: &str,
    kind: SaveKind,
    dc: i32,
    roll: Option<u32>,
    facts: &mut Vec<String>,
) -> EngineResult<bool> {
    if crate::paladin::fear_immune(d, target) {
        facts.push(format!(
            "{target}: active Aura of Courage grants fear immunity"
        ));
        return Ok(true);
    }
    let roll = die(roll)?;
    let morale =
        crate::bard::courage_bonus(d, target).max(crate::paladin::courage_ally_bonus(d, target));
    let extra = (morale - save_morale_component(d, target, kind)).max(0);
    let bonus = save_bonus(d, target, kind)?
        .checked_add(extra)
        .ok_or_else(|| EngineError::overflow("Save bonus overflow"))?;
    let saved = saving_throw_succeeds(d, target, roll, bonus, i64::from(dc));
    facts.push(format!("{target}: fear {kind:?} {roll} + {bonus} vs DC {dc}; saved {saved}; additional morale +{extra}"));
    Ok(saved)
}
pub(crate) fn saved(
    d: &CharacterDraft,
    target: &str,
    kind: SaveKind,
    dc: i32,
    roll: Option<u32>,
    facts: &mut Vec<String>,
) -> EngineResult<bool> {
    let roll = die(roll)?;
    let bonus = save_bonus(d, target, kind)?;
    let yes = saving_throw_succeeds(d, target, roll, bonus, i64::from(dc));
    facts.push(format!(
        "{target}: {kind:?} d20 {roll} + {bonus} vs DC {dc}: {}",
        if yes { "saved" } else { "failed" }
    ));
    Ok(yes)
}
impl Engine {
    pub fn record_feint_ac_provenance(
        &self,
        d: &CharacterDraft,
        target: &str,
        included_dodge: i32,
        source: &str,
        actual_complete_ac: bool,
    ) -> EngineResult<PlayResult> {
        if !actual_complete_ac
            || source.trim().is_empty()
            || source.len() > 4000
            || !(0..=100).contains(&included_dodge)
        {
            return Err(EngineError::invalid_input("Record actual complete normal/touch AC and their already included dodge component, excluding separately derived temporary dodge effects"));
        }
        let normal_ac = d
            .class_play
            .combat
            .tactics
            .actors
            .get(target)
            .ok_or_else(|| EngineError::missing_evidence("Register target normal AC"))?
            .armor_class;
        let touch_ac = d
            .class_play
            .scene
            .encounter
            .combat
            .get(target)
            .ok_or_else(|| EngineError::missing_evidence("Register target touch AC"))?
            .touch_ac;
        let mut state = d.class_play.clone();
        state.combat.feint_ac_provenance.insert(
            target.into(),
            pcgen_core::magic::FeintAcProvenance {
                normal_ac,
                touch_ac,
                included_dodge,
                source: source.trim().into(),
            },
        );
        crate::primitives::sla::finish_checked(state,true,vec![format!("Feint AC provenance for {target}: normal {normal_ac}, touch {touch_ac}, included dodge {included_dodge}; native denial preserves negative Dexterity modifiers. Source: {source}")])
    }

    pub fn save_combat_facts(
        &self,
        d: &CharacterDraft,
        target: &str,
        c: CombatFacts,
    ) -> EngineResult<PlayResult> {
        if !d.class_play.scene.actors.contains_key(target)
            || c.hit_dice == 0
            || c.hit_dice > 1000
            || c.intelligence > 100
            || c.touch_ac.unsigned_abs() > 1000
            || c.sense_motive.unsigned_abs() > 1000
            || c.base_attack_bonus.unsigned_abs() > 1000
        {
            return Err(EngineError::invalid_input(
                "Register an actor; HD 1-1000 and bounded combat values are required",
            ));
        }
        let mut state = d.class_play.clone();
        state.scene.encounter.combat.insert(target.into(), c);
        crate::primitives::sla::finish_checked(
            state,
            true,
            vec![format!("Recorded combat facts for {target}")],
        )
    }
    pub fn resolve_class_feature(
        &self,
        d: &CharacterDraft,
        r: &FeatureRequest,
    ) -> EngineResult<PlayResult> {
        self.resolve_class_feature_with_feint_action(d, r, None)
    }
    pub fn resolve_class_feature_with_feint_action(
        &self,
        d: &CharacterDraft,
        r: &FeatureRequest,
        feint_action: Option<&str>,
    ) -> EngineResult<PlayResult> {
        let PreparedFeatureActivation {
            feature,
            resolution,
            origin,
            lay_hands,
            mut state,
            mut facts,
        } = self.prepare_feature_activation(d, r)?;
        let mut merged = d.clone();
        let self_actor = pcgen_core::mechanisms::ActorId::new("self");
        let daily_key = format!("{}: {}", feature.class_id, feature.name);
        if let Ok(pool_id) = crate::item_casting::ledger::class_feature_daily_pool_id(&daily_key) {
            let ledger_spent = crate::primitives::pool::ledger_pool_counter(
                &d.encounter_ledger,
                &self_actor,
                &pool_id,
                0,
            )
            .spent;
            if ledger_spent > 0 {
                let state_entry = state
                    .scene
                    .resources
                    .daily
                    .entry(daily_key.clone())
                    .or_default();
                *state_entry = (*state_entry).max(ledger_spent);
                let draft_entry = merged
                    .class_play
                    .scene
                    .resources
                    .daily
                    .entry(daily_key)
                    .or_default();
                *draft_entry = (*draft_entry).max(ledger_spent);
            }
        }
        let ctx = FeatureContext {
            draft: &merged,
            request: r,
            feature: &feature,
            origin: &origin,
            lay_hands,
        };
        let mut play = match resolution {
            FeatureResolution::KnightChallenge { mode } => {
                self.resolve_knight_challenge(&merged, r, &feature, mode)
            }
            FeatureResolution::BreathWeapon => self.resolve_breath(&merged, r, &feature),
            FeatureResolution::QuickCast => Err(EngineError::invalid_input(
                "Apply Quick Cast in the Cast & record form",
            )),
            FeatureResolution::Vitality {
                energy,
                self_only,
                touch,
                radius_feet,
                dice_sides,
                save,
                points,
                cap_half,
            } => self.resolve_vitality_feature(
                &ctx,
                VitalitySpec {
                    energy,
                    self_only,
                    touch,
                    radius_feet,
                    dice_sides,
                    save,
                    points,
                    cap_half,
                },
                state,
                facts,
            ),
            FeatureResolution::FearAura { radius_feet } => {
                let mut ledger = merged.encounter_ledger.clone();
                self.resolve_fear_aura_feature(
                    &ctx,
                    radius_feet,
                    &mut state,
                    &mut ledger,
                    &mut facts,
                )?;
                crate::primitives::sla::finish_ledger_checked(state, ledger, true, facts)
            }
            FeatureResolution::SurpriseFeint => {
                self.resolve_surprise_feint_feature(&ctx, feint_action, state, facts)
            }
            FeatureResolution::Rage => {
                let mut ledger = merged.encounter_ledger.clone();
                resolve_rage_feature(&ctx, &mut state, &mut ledger, &mut facts)?;
                crate::primitives::sla::finish_ledger_checked(state, ledger, true, facts)
            }
        }?;
        let mut next_ledger = play
            .ledger
            .take()
            .unwrap_or_else(|| d.encounter_ledger.clone());
        crate::item_casting::ledger::sync_items_and_features_to_ledger(
            self,
            &merged,
            &play.state,
            &mut next_ledger,
        )?;
        play.ledger = Some(next_ledger);
        Ok(play)
    }

    fn prepare_feature_activation(
        &self,
        d: &CharacterDraft,
        r: &FeatureRequest,
    ) -> EngineResult<PreparedFeatureActivation> {
        crate::monk_actions::require_action_available(d)?;
        let feature = self
            .class_feature_values(d)?
            .into_iter()
            .find(|f| {
                f.class_id.eq_ignore_ascii_case(&r.class_id)
                    && f.name.eq_ignore_ascii_case(&r.feature)
            })
            .ok_or_else(|| EngineError::rule_failure("Feature not acquired"))?;
        let resolution = feature.resolution.clone().ok_or_else(|| {
            EngineError::not_implemented(
                "This feature does not yet have an executable encounter rule",
            )
        })?;
        if let Some(classification) = &feature.classification {
            if classification.source.trim().is_empty() {
                return Err(EngineError::missing_evidence(
                    "Native class ability classification requires an identified source",
                ));
            }
            if matches!(
                classification.kind,
                ClassAbilityKind::SpellLike | ClassAbilityKind::PsiLike
            ) {
                crate::rogue_strike::require_synaptic_access(d, "self")?;
            }
        }
        if feature.class_id.eq_ignore_ascii_case("Dragon Shaman") {
            crate::dragon_aura::require_power(self.pack(), d)?;
        }
        if !matches!(&resolution, FeatureResolution::FearAura { .. }) {
            crate::combat::require_attention(d)?;
        }
        let mut state = d.class_play.clone();
        let mut facts = vec![format!("{}: {}", feature.class_id, feature.name)];
        let origin = state
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self in the scene"))?
            .clone();
        if origin.dead || origin.unconscious {
            return Err(EngineError::rule_failure(
                "An unconscious or dead actor cannot use this ability",
            ));
        }
        if feature.class_id == "Paladin" && !crate::paladin::active(d) {
            return Err(EngineError::rule_failure(
                "Paladin class abilities are unavailable until appropriate atonement is recorded",
            ));
        }
        if feature.class_id == "Druid" && !crate::druid_actions::druid_abilities_available(d) {
            return Err(EngineError::rule_failure(
                "The current alignment or unresolved Druid loss prevents using Druid class abilities",
            ));
        }
        let lay_hands =
            feature.class_id == "Paladin" && feature.name.eq_ignore_ascii_case("Lay on Hands");
        self.spend_healing_feature_action(d, r, &feature, &mut state, &mut facts)?;
        Ok(PreparedFeatureActivation {
            feature,
            resolution,
            origin,
            lay_hands,
            state,
            facts,
        })
    }

    fn spend_healing_feature_action(
        &self,
        d: &CharacterDraft,
        r: &FeatureRequest,
        f: &ResolvedClassFeature,
        state: &mut ClassPlay,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        let lay_hands = f.class_id == "Paladin" && f.name.eq_ignore_ascii_case("Lay on Hands");
        let touch_of_vitality =
            f.class_id == "Dragon Shaman" && f.name.eq_ignore_ascii_case("Touch of Vitality");
        let wholeness = f.class_id == "Monk" && f.name.eq_ignore_ascii_case("Wholeness of Body");
        if lay_hands || touch_of_vitality || wholeness {
            crate::spellthief::require_supernatural_use(d, "self")?;
        }
        if touch_of_vitality {
            crate::native_charge::require_ordinary_action(d)?;
            crate::reactive_actions::spend_standard_action(state, &d.encounter_ledger)?;
            facts.push("Touch of Vitality spends one standard supernatural action and its shared daily healing points; undead receive no effect.".into());
        }
        if wholeness {
            crate::native_charge::require_ordinary_action(d)?;
            if r.target != "self" {
                return Err(EngineError::rule_failure(
                    "Wholeness of Body heals only the Monk",
                ));
            }
            crate::reactive_actions::spend_standard_action(state, &d.encounter_ledger)?;
            facts.push("Wholeness of Body uses a standard supernatural action without provoking; the selected points come from its own daily healing pool. No armor/load restriction or extra spell slot is imposed.".into());
        }
        if lay_hands {
            crate::native_charge::require_ordinary_action(d)?;
            let snapshot = self.evaluate(d);
            if !snapshot.is_available() {
                return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
            }
            if snapshot.stats.get("CHA").copied().unwrap_or(0) < 12 {
                return Err(EngineError::rule_failure(
                    "Lay on Hands requires current Charisma 12 or higher",
                ));
            }
            crate::reactive_actions::spend_standard_action(state, &d.encounter_ledger)?;
            facts.push("Lay on Hands spends one standard action on the tracked actual own turn, including an unsuccessful undead touch; healing points are spent only after a successful touch.".into());
        }
        Ok(())
    }

    fn resolve_vitality_touch_hit(
        &self,
        ctx: &FeatureContext<'_>,
        state: &ClassPlay,
        target: &str,
        facts: &mut Vec<String>,
    ) -> EngineResult<bool> {
        let roll = die(ctx.request.roll)?;
        let defense = state
            .scene
            .encounter
            .combat
            .get(target)
            .ok_or_else(|| EngineError::missing_evidence("Record target touch AC first"))?;
        let s = self.evaluate(ctx.draft);
        let strength = s
            .stats
            .get("STR")
            .ok_or_else(|| EngineError::rule_data("STR unavailable"))?;
        let bonus = s.base_attack_bonus
            + (strength - 10).div_euclid(2)
            + crate::combat::helpless_melee_bonus(&ctx.draft.class_play, target)
            + knight_code_delta(ctx.draft, "self")
            + crate::paladin::mount_death_penalty(ctx.draft)
            + crate::bard_greatness::attack_delta(&ctx.draft.class_play, "self")
            - crate::necromancy::negative_levels(state, "self");
        let ac = defense.touch_ac - crate::dark_companion::penalty(ctx.draft, target)
            + crate::necromancy::ability_delta(&ctx.draft.class_play, target, "DEX")?
            + crate::combat::stunned_ac_delta(&ctx.draft.class_play, target)?
            + crate::combat::helpless_ac_delta(&ctx.draft.class_play, target)?
            + self.inspire_heroics_ac_bonus(ctx.draft, target, feint_applies(ctx.draft, target));
        let hit = roll == 20 || roll != 1 && roll as i32 + bonus >= ac;
        facts.push(format!(
            "{target}: melee touch d20 {roll} + {bonus} vs AC {ac}"
        ));
        Ok(hit)
    }

    fn apply_vitality_effect(
        &self,
        ctx: &FeatureContext<'_>,
        delivery: &VitalityDelivery<'_>,
        state: &mut ClassPlay,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        let spec = delivery.spec;
        let target = delivery.target;
        if ctx.lay_hands {
            spend(state, ctx.feature, ctx.request.amount)?;
        }
        if delivery.heals {
            let n = if spec.energy == VitalityEnergy::Negative && spec.touch {
                i64::from(val(ctx.feature, "undead_healing")?)
            } else {
                delivery.amount
            };
            if spec.cap_half {
                crate::encounter_health::apply_healing(state, target, n, spec.cap_half, facts)?;
            } else {
                crate::encounter_health::apply_magical_healing(state, target, n, false, facts)?;
            }
        } else {
            let n = if spec.save != SaveKind::None
                && self.effective_save(
                    ctx.draft,
                    target,
                    spec.save,
                    val(ctx.feature, "save_dc")?,
                    ctx.request.saves.get(target).copied(),
                    facts,
                )? {
                delivery.amount / 2
            } else {
                delivery.amount
            };
            let fort = self.effective_save_bonus(ctx.draft, target, SaveKind::Fortitude)?;
            crate::encounter_health::apply_damage(
                self,
                ctx.draft,
                state,
                crate::encounter_health::DamagePacket {
                    target,
                    damage: n,
                    massive: ctx.request.massive_rolls.get(target).copied(),
                    fort,
                },
                facts,
            )?;
        }
        if spec.touch && spec.energy == VitalityEnergy::Negative {
            crate::necromancy::touch_riders(
                self,
                ctx.draft,
                state,
                target,
                &ctx.request.affliction,
                facts,
            )?;
        }
        Ok(())
    }

    fn resolve_vitality_feature(
        &self,
        ctx: &FeatureContext<'_>,
        spec: VitalitySpec,
        mut state: ClassPlay,
        mut facts: Vec<String>,
    ) -> EngineResult<PlayResult> {
        let prepared = prepare_vitality_resolution(ctx, &spec, &mut state)?;
        for target in prepared.targets {
            if spec.self_only && target != "self" {
                return Err(EngineError::rule_failure(
                    "This ability heals only the user",
                ));
            }
            if spec.touch {
                in_range(&state, &target, ctx.origin.touch_reach_feet, false)?;
            }
            crate::necromancy::require_actor(&state, &target)?;
            let actor = state
                .scene
                .actors
                .get(&target)
                .ok_or_else(|| EngineError::missing_evidence("Unknown target"))?;
            if actor.dead {
                return Err(EngineError::rule_failure("Target is dead or destroyed"));
            }
            if actor.body == TargetBody::LivingConstruct {
                return Err(EngineError::not_implemented(
                    "Vitality rules for living constructs are not structured",
                ));
            }
            let heals = match spec.energy {
                VitalityEnergy::Negative => actor.body == TargetBody::Undead,
                VitalityEnergy::Positive | VitalityEnergy::LivingHealing => {
                    actor.body == TargetBody::Living
                }
                VitalityEnergy::Healing => {
                    matches!(actor.body, TargetBody::Living | TargetBody::Undead)
                }
            };
            let damages = matches!(
                (spec.energy, actor.body),
                (VitalityEnergy::Negative, TargetBody::Living)
                    | (VitalityEnergy::Positive, TargetBody::Undead)
            );
            if !heals && !damages {
                facts.push(format!("{target}: unaffected body type"));
                continue;
            }
            if spec.touch
                && (damages || target != "self" && !actor.willing())
                && !self.resolve_vitality_touch_hit(ctx, &state, &target, &mut facts)?
            {
                if spec.energy == VitalityEnergy::Positive && spec.points {
                    if ctx.lay_hands {
                        facts.push("Touch missed; no healing points spent. The attempted touch action remains spent; choose the point expenditure only after a hit.".into());
                        return crate::primitives::sla::finish_checked(state, false, facts);
                    }
                    return crate::primitives::sla::finish_checked(
                        ctx.draft.class_play.clone(),
                        false,
                        vec!["Touch missed; no healing points spent. Choose the expenditure only after a hit.".into()],
                    );
                }
                let seconds = state.scene.encounter.seconds;
                let mut ledger = ctx.draft.encounter_ledger.clone();
                ledger.set_encounter_last_used(&prepared.key, seconds);
                return crate::primitives::sla::finish_ledger_checked(state, ledger, false, facts);
            }
            let delivery = VitalityDelivery {
                spec: &spec,
                target: &target,
                amount: prepared.amount,
                heals,
            };
            self.apply_vitality_effect(ctx, &delivery, &mut state, &mut facts)?;
        }
        let mut ledger = ctx.draft.encounter_ledger.clone();
        if spec.touch && spec.energy == VitalityEnergy::Negative {
            let seconds = state.scene.encounter.seconds;
            ledger.set_encounter_last_used(&prepared.key, seconds);
        }
        crate::primitives::sla::finish_ledger_checked(state, ledger, true, facts)
    }

    fn resolve_fear_aura_feature(
        &self,
        ctx: &FeatureContext<'_>,
        radius_feet: u32,
        state: &mut ClassPlay,
        ledger: &mut pcgen_core::encounter_ledger::EncounterLedger,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        let targets = state
            .scene
            .actors
            .iter()
            .filter(|(id, a)| {
                id.as_str() != "self"
                    && !a.dead
                    && !a.allied
                    && crate::targeting::distance(ctx.origin, a) <= radius_feet
                    && matches!(a.path, TargetPath::Clear | TargetPath::Obscured)
            })
            .map(|(id, _)| id.clone())
            .collect::<Vec<_>>();
        for target in targets {
            let a = &state.scene.actors[&target];
            if !matches!(a.body, TargetBody::Undead | TargetBody::Construct)
                && !state.scene.encounter.combat.contains_key(&target)
            {
                return Err(EngineError::missing_evidence(format!(
                    "{target}: record Intelligence and fear immunity first"
                )));
            }
            if crate::paladin::fear_immune(ctx.draft, &target)
                || a.body == TargetBody::Undead
                || a.body == TargetBody::Construct
                || state.scene.encounter.combat.get(&target).is_some_and(|c| {
                    c.intelligence == 0
                        || c.fear_immune
                        || state
                            .scene
                            .actors
                            .get(&target)
                            .is_some_and(|a| a.body == TargetBody::Undead)
                })
            {
                facts.push(format!("{target}: immune to mind-affecting fear"));
                continue;
            }
            if ledger
                .encounter_fear_immunity_until(&target)
                .is_some_and(|until| until > state.scene.encounter.seconds)
            {
                facts.push(format!("{target}: immune after successful aura save"));
                continue;
            }
            if state
                .scene
                .encounter
                .conditions
                .iter()
                .any(|c| c.source == ctx.feature.name && c.target == target)
            {
                facts.push(format!("{target}: already affected by this aura"));
                continue;
            }
            if self.effective_fear_save(
                ctx.draft,
                &target,
                SaveKind::Will,
                val(ctx.feature, "will_dc")?,
                ctx.request.saves.get(&target).copied(),
                facts,
            )? {
                let immune_until = state
                    .scene
                    .encounter
                    .seconds
                    .checked_add(86400)
                    .ok_or_else(|| EngineError::overflow("Clock overflow"))?;
                ledger.set_encounter_fear_immunity(&target, immune_until);
            } else if !state
                .scene
                .encounter
                .conditions
                .iter()
                .any(|c| c.source == ctx.feature.name && c.target == target)
            {
                state.scene.encounter.conditions.push(EncounterCondition {
                    aura_radius_feet: Some(radius_feet),
                    source: ctx.feature.name.clone(),
                    target,
                    name: "shaken".into(),
                    remaining_seconds: None,
                });
            }
        }
        Ok(())
    }

    fn resolve_surprise_feint_feature(
        &self,
        ctx: &FeatureContext<'_>,
        feint_action: Option<&str>,
        mut state: ClassPlay,
        mut facts: Vec<String>,
    ) -> EngineResult<PlayResult> {
        let r = ctx.request;
        let d = ctx.draft;
        crate::monk_actions::require_same_plane(&state, "self", &r.target)?;
        if state.scene.encounter.rage.is_some() {
            return Err(EngineError::rule_failure("Cannot use Bluff while raging"));
        }
        in_range(&state, &r.target, ctx.origin.touch_reach_feet, true)?;
        let a = &state.scene.actors[&r.target];
        let c = state.scene.encounter.combat.get(&r.target).ok_or_else(|| {
            EngineError::missing_evidence("Record target HD, Intelligence and opposed skill first")
        })?;
        if c.intelligence == 0 {
            return Err(EngineError::rule_failure(
                "An unintelligent creature cannot be feinted",
            ));
        }
        let roll = die(r.roll)?;
        let (bluff_total, favored) = self.favored_enemy_skill_check(d, &r.target, "Bluff", roll)?;
        let bluff = i32::try_from(bluff_total - i64::from(roll))
            .map_err(|_| EngineError::overflow("Feint Bluff modifier overflow"))?;
        facts.push(format!("Actual Bluff includes source-qualified Favored Enemy +{favored}; shared skill-use and condition rules applied."));
        let penalty = if c.intelligence <= 2 {
            8
        } else if !a.creature_type.eq_ignore_ascii_case("humanoid") {
            4
        } else {
            0
        };
        let bluff = bluff
            + crate::divine_mind::basic_aura_bonus(
                d,
                "self",
                pcgen_core::magic::DivineMindAura::Deception,
            );
        let total = roll as i32 + bluff - penalty;
        let opposed = die(r.opposed_roll)? as i32 + c.sense_motive + c.base_attack_bonus;
        // Opposed-check ties use the larger modifier, then require a reroll.
        let own = bluff - penalty;
        let other = c.sense_motive + c.base_attack_bonus;
        if total == opposed && own == other {
            return Err(EngineError::rule_failure(
                "Opposed feint tied with equal modifiers; reroll both dice",
            ));
        }
        let success = total > opposed || total == opposed && own > other;
        let mut ledger = d.encounter_ledger.clone();
        if success {
            record_feint(&mut state, &mut ledger, &r.target, true)?;
        }
        let improved = self.pack().entities.iter().any(|e| {
            e.name.eq_ignore_ascii_case("Improved Feint")
                && crate::effects::ability_matches_draft(self.pack(), d, e)
        });
        let action = if val(ctx.feature, "feint_move_action")? == 1 {
            if improved {
                "swift"
            } else {
                "move"
            }
        } else if improved {
            "move"
        } else {
            "standard"
        };
        let action = choose_feint_action(action, feint_action)?;
        crate::native_charge::require_ordinary_action(d)?;
        match action {
            "swift" => crate::reactive_actions::spend_swift(&mut state, &d.encounter_ledger)?,
            "move" => crate::reactive_actions::spend_move_action(&mut state, &d.encounter_ledger)?,
            _ => crate::reactive_actions::spend_standard_action(&mut state, &d.encounter_ledger)?,
        }
        facts.push(format!(
            "Bluff {total} vs Sense Motive + BAB {opposed}; {action} action; {}",
            if success {
                "target denied Dexterity to the next melee attack or spell on or before your next turn; remain in melee"
            } else {
                "feint failed"
            }
        ));
        crate::primitives::sla::finish_ledger_checked(state, ledger, success, facts)
    }
    pub fn end_rage(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        crate::monk_actions::require_action_available(d)?;
        let mut state = d.class_play.clone();
        let mut facts = vec![];
        end_rage_state(&mut state, &mut facts)?;
        crate::primitives::sla::finish_checked(state, true, facts)
    }
    fn validate_ability_time_boundaries(state: &ClassPlay, next: u64) -> EngineResult<()> {
        crate::time_mantle::require_clock_boundary(state, next)?;
        crate::loyal_death::require_clock(state, next)?;
        crate::dragon_adaptation::require_descent_clock(state, next)?;
        crate::rogue::require_slippery_retry_clock(state, next)?;
        if let Some(effect) = &state.martial_stealth.empty_body {
            // Ninja ghost powers use the same explicit materialization boundary.
            if next > effect.expires {
                return Err(EngineError::rule_failure("Advance to Empty Body's expiration, then resolve materialization before advancing further"));
            }
        }
        if let Some(effect) = &state.combat.tactics.ninja_ghost_effect {
            if effect.mode != pcgen_core::tactics::NinjaGhostMode::InvisibleStep
                && next > effect.expires
            {
                return Err(EngineError::rule_failure("Advance to the Ninja ethereal effect's expiration and resolve materialization before advancing further"));
            }
        }
        if let Some(performance) = &state.bard.song_of_freedom {
            if performance.concentration_until == performance.completes_at
                && next > performance.completes_at
            {
                return Err(EngineError::rule_failure("Advance only to Song of Freedom's completion time, then resolve or end the performance before advancing further"));
            }
        }
        Ok(())
    }
    pub fn advance_ability_time(
        &self,
        d: &CharacterDraft,
        seconds: u32,
    ) -> EngineResult<PlayResult> {
        if seconds == 0 {
            return Err(EngineError::invalid_input(
                "Elapsed seconds must be positive",
            ));
        }
        let next = d
            .class_play
            .scene
            .encounter
            .seconds
            .checked_add(u64::from(seconds))
            .ok_or_else(|| EngineError::overflow("Clock overflow"))?;
        Self::validate_ability_time_boundaries(&d.class_play, next)?;
        let mut state = d.class_play.clone();
        let mut facts = vec![];
        // End an aura before advancing time can expire its unconsciousness cause.
        crate::dragon_aura::refresh(&mut state);
        state.scene.encounter.seconds = next;
        crate::physical_power::expire(&mut state, &mut facts)?;
        crate::combat::expire(&mut state, &mut facts);
        if let Some(rage) = &mut state.scene.encounter.rage {
            rage.remaining_seconds = rage.remaining_seconds.saturating_sub(seconds);
            if rage.remaining_seconds == 0 {
                end_rage_state(&mut state, &mut facts)?;
            }
        }
        let now = state.scene.encounter.seconds;
        crate::tactical_features::refresh_challenge_expiry(&mut state);
        if state
            .combat
            .tactics
            .channel
            .as_ref()
            .is_some_and(|c| c.expires.is_some_and(|until| until <= now))
        {
            crate::touch_charges::discharge(&mut state, "Full-attack round ended");
            facts.push("Full-attack channeled spell discharged at round end".into());
        }
        state.divine.necromancy.spell_bonds.retain(|target, b| {
            let keep = b.expires.is_none_or(|until| until > now);
            if !keep {
                facts.push(format!("{target}: {} expired; control ended", b.source));
            }
            keep
        });
        let mut ledger = d.encounter_ledger.clone();
        ledger.retain_encounter_feints(|target, t| {
            state
                .combat
                .feint_timing
                .get(target)
                .is_some_and(|timing| timing.expires_own_turn.is_some())
                || t >= now
        });
        ledger.prune_encounter_fear_immunities(now);
        for c in &mut state.scene.encounter.conditions {
            if let Some(t) = &mut c.remaining_seconds {
                *t = t.saturating_sub(seconds);
            }
        }
        // A mundane creature-sourced pin expires after one round, but its
        // expiration alone does not release the underlying grapple. Legacy
        // free-text and radius-based effects need their own source migration.
        let scene = &mut *state.scene;
        for condition in &mut scene.encounter.conditions {
            if condition.name == "pinned"
                && condition.remaining_seconds == Some(0)
                && condition.aura_radius_feet.is_none()
                && condition.source != condition.target
                && scene
                    .actors
                    .get(&condition.source)
                    .is_some_and(|actor| !actor.dead && !actor.unconscious)
                && scene
                    .actors
                    .get(&condition.target)
                    .is_some_and(|actor| !actor.dead)
            {
                condition.name = "grappled".into();
                condition.remaining_seconds = None;
                facts.push(format!("Pin from {} on {} expired; the creature remains grappling with that source, without a new action or movement",condition.source,condition.target));
            }
        }
        state
            .scene
            .encounter
            .conditions
            .retain(|c| c.remaining_seconds != Some(0));
        refresh_aura_conditions(&mut state);
        refresh_ledger_aura_state(&mut state, &mut ledger);
        facts.push(format!("Advanced class ability clock by {seconds} seconds"));
        let due = state
            .psionics
            .time_mantle_damage
            .iter()
            .filter(|(_, record)| {
                record.resolved.is_none()
                    && record.damage.is_some()
                    && record.due <= state.scene.encounter.seconds
            })
            .map(|(hit, _)| hit.clone())
            .collect::<Vec<_>>();
        for hit in due {
            let revision = state.revision;
            let mut context = d.clone();
            context.class_play = state;
            context.encounter_ledger = ledger;
            let settled = self.resolve_time_mantle_delayed_damage(&context, &hit)?;
            state = settled.state;
            state.revision = revision;
            ledger = settled.ledger.unwrap_or(context.encounter_ledger);
            facts.extend(settled.facts);
        }
        crate::primitives::timed::sync_ledger_clock_from_seconds(
            &mut ledger,
            state.scene.encounter.seconds,
        )?;
        crate::primitives::sla::finish_ledger_checked(state, ledger, true, facts)
    }
    pub fn end_ability_encounter(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        let mut state = d.class_play.clone();
        let mut facts = vec![];
        if state
            .combat
            .tactics
            .channel
            .as_ref()
            .is_some_and(|c| c.mode == pcgen_core::tactics::ChargeMode::FullChannel)
        {
            if let Some(f) = crate::touch_charges::discharge(&mut state, "Encounter ended") {
                facts.push(f);
            }
        }
        if state.scene.encounter.rage.is_some() {
            end_rage_state(&mut state, &mut facts)?;
        }
        state.combat.tactics.wounded_in_melee.clear();
        state.combat.tactics.scout_turn = None;
        state.combat.tactics.skirmish_strike = None;
        state.combat.tactics.sudden_strike = None;
        state.combat.tactics.rogue_sneak_attack = None;
        state.martial_stealth.eldritch_erosion_attack = None;
        state.martial_stealth.hinder_attack = None;
        state.martial_stealth.dazzling_strike_attack = None;
        state.martial_stealth.ring_the_ear_attack = None;
        state.martial_stealth.painful_strike_attack = None;
        state.martial_stealth.weaken_heart_attack = None;
        state.martial_stealth.lacerate_attack = None;
        state.martial_stealth.burning_link_attack = None;
        state.arcane.ordinary_defensive_casting = None;
        state.arcane.ordinary_casting_injuries.clear();
        state.arcane.ordinary_distractions.clear();
        state.combat.loyal_death_declaration = None;
        for turn in state.combat.tactics.knight_foe_turns.values_mut() {
            turn.ended = true;
        }
        state.psionics.corruption_aura_check = None;
        state.psionics.fate_aura_pending.clear();
        state.combat.tactics.steal_spell_attack = None;
        state.combat.tactics.steal_energy_attack = None;
        state.combat.tactics.steal_sr_attack = None;
        state.combat.tactics.steal_sla_attack = None;
        state.combat.tactics.steal_effect_attack = None;
        state.combat.tactics.last_other_melee_damage = None;
        state.combat.tactics.ninja_ghost_strike = None;
        state.combat.tactics.ninja_turn_open = false;
        state.combat.tactics.ninja_observers.clear();
        state.scene.encounter.fatigued = false;
        state.combat.feint_timing.clear();
        state.psionics.justice_attacks.clear();
        state
            .scene
            .encounter
            .conditions
            .retain(|c| c.aura_radius_feet.is_none());
        facts.push("Encounter ended: fatigue and encounter-only states cleared; daily expenditure and 24-hour fear immunity retained.".into());
        let mut ledger = d.encounter_ledger.clone();
        ledger.set_encounter_rage_used(false);
        ledger.set_repose_declaration(None);
        ledger.set_fate_mantle_melee(None);
        ledger.set_fate_mantle_concentration(None);
        ledger.clear_encounter_feints();
        ledger.reset_cadence(pcgen_core::mechanisms::PoolResetCadence::Encounter);
        crate::primitives::sla::finish_ledger_checked(state, ledger, true, facts)
    }
}
struct PreparedFeatureActivation {
    feature: ResolvedClassFeature,
    resolution: FeatureResolution,
    origin: SceneActor,
    lay_hands: bool,
    state: ClassPlay,
    facts: Vec<String>,
}

struct FeatureContext<'a> {
    draft: &'a CharacterDraft,
    request: &'a FeatureRequest,
    feature: &'a ResolvedClassFeature,
    origin: &'a SceneActor,
    lay_hands: bool,
}

struct VitalitySpec {
    energy: VitalityEnergy,
    self_only: bool,
    touch: bool,
    radius_feet: Option<u32>,
    dice_sides: Option<u32>,
    save: SaveKind,
    points: bool,
    cap_half: bool,
}

struct PreparedVitality {
    targets: Vec<String>,
    amount: i64,
    key: String,
}

struct VitalityDelivery<'a> {
    spec: &'a VitalitySpec,
    target: &'a str,
    amount: i64,
    heals: bool,
}

fn prepare_vitality_resolution(
    ctx: &FeatureContext<'_>,
    spec: &VitalitySpec,
    state: &mut ClassPlay,
) -> EngineResult<PreparedVitality> {
    let r = ctx.request;
    let f = ctx.feature;
    let targets = if let Some(radius) = spec.radius_feet {
        state
            .scene
            .actors
            .iter()
            .filter(|(_, a)| {
                !a.dead
                    && crate::targeting::distance(ctx.origin, a) <= radius
                    && matches!(a.path, TargetPath::Clear | TargetPath::Obscured)
            })
            .map(|(id, _)| id.clone())
            .collect::<Vec<_>>()
    } else {
        vec![r.target.clone()]
    };
    if targets.is_empty() {
        return Err(EngineError::rule_failure("No eligible targets in range"));
    }
    let amount = if spec.touch
        && spec.energy == VitalityEnergy::Negative
        && state
            .scene
            .actors
            .get(&r.target)
            .is_some_and(|a| a.body == TargetBody::Undead)
    {
        i64::from(val(f, "undead_healing")?)
    } else if spec.points {
        if r.amount == 0 {
            return Err(EngineError::invalid_input(
                "Choose a positive number of healing points",
            ));
        }
        i64::from(r.amount)
    } else if let Some(sides) = spec.dice_sides {
        let dice = i64::from(val(f, "dice")?);
        let flat = i64::from(val(f, "flat")?);
        let low = dice + flat;
        let high = dice * i64::from(sides) + flat;
        r.damage_roll
            .filter(|n| *n >= low && *n <= high)
            .ok_or_else(|| {
                EngineError::invalid_input(format!(
                    "Supply one shared roll between {low} and {high}"
                ))
            })?
    } else {
        i64::from(val(f, "healing")?)
    };
    if amount < 0 {
        return Err(EngineError::invalid_input("Negative vitality amount"));
    }
    let key = format!("{}: {}", f.class_id, f.name);
    if spec.touch
        && spec.energy == VitalityEnergy::Negative
        && ctx
            .draft
            .encounter_ledger
            .encounter_last_used(&key)
            .is_some_and(|t| state.scene.encounter.seconds.saturating_sub(t) < 6)
    {
        return Err(EngineError::rule_failure(
            "This touch can be used at most once per round; advance encounter time",
        ));
    }
    if !ctx.lay_hands {
        spend(state, f, if spec.points { r.amount } else { 1 })?;
    }
    Ok(PreparedVitality {
        targets,
        amount,
        key,
    })
}

fn resolve_rage_feature(
    ctx: &FeatureContext<'_>,
    state: &mut ClassPlay,
    ledger: &mut pcgen_core::encounter_ledger::EncounterLedger,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    let d = ctx.draft;
    let r = ctx.request;
    let f = ctx.feature;
    crate::spontaneous_domain::cleric_alignment_axes(&d.alignment).map_err(|_| {
        EngineError::missing_evidence(
            "Record a recognized actual alignment before using Barbarian Rage; unknown alignment does not establish nonlawful eligibility",
        )
    })?;
    if crate::knight_defense::lawful(d) {
        return Err(EngineError::rule_failure(
            "A lawful ex-barbarian cannot rage",
        ));
    }
    if !r.during_own_action && state.combat.tactics.reactive_actions.is_some() {
        return Err(EngineError::rule_failure(
            "Rage may begin only during the barbarian's own action, not as a reaction",
        ));
    }
    if !r.target.is_empty() && r.target != "self" {
        return Err(EngineError::rule_failure(
            "Rage affects only the barbarian using it",
        ));
    }
    if state
        .combat
        .tactics
        .reactive_actions
        .as_ref()
        .is_some_and(|turn| !turn.own_turn_open)
    {
        return Err(EngineError::rule_failure(
            "The actual own turn must be open before beginning Rage; an own-action acknowledgement cannot override the tracked off-turn state",
        ));
    }
    if ctx.origin.body != TargetBody::Living {
        return Err(EngineError::not_implemented(
            "Rage requires structured living Constitution and HP rules",
        ));
    }
    if state.scene.encounter.rage.is_some()
        || ledger.encounter_rage_used()
        || crate::divine_mind::fatigue_severity(d, "self") > 0
    {
        return Err(EngineError::rule_failure(
            "Rage is already active, was used this encounter, or fatigue prevents it",
        ));
    }
    spend(state, f, 1)?;
    let bonus = val(f, "ability_bonus")?;
    let rounds = val(f, "rounds")?;
    let hp_bonus = i64::from(bonus / 2) * i64::from(d.total_level());
    let hp = state
        .scene
        .health
        .get_mut("self")
        .ok_or_else(|| EngineError::missing_evidence("Initialize self HP before raging"))?;
    hp.maximum = hp
        .maximum
        .checked_add(hp_bonus)
        .ok_or_else(|| EngineError::overflow("HP overflow"))?;
    hp.current = hp
        .current
        .checked_add(hp_bonus)
        .ok_or_else(|| EngineError::overflow("HP overflow"))?;
    state.scene.encounter.rage = Some(RageState {
        remaining_seconds: u32::try_from(rounds)
            .map_err(|_| EngineError::invalid_input("Invalid rage duration"))?
            .checked_mul(6)
            .ok_or_else(|| EngineError::overflow("Duration overflow"))?,
        ability_bonus: bonus,
        will_bonus: val(f, "will_bonus")?,
        hp_bonus,
        tireless: val(f, "tireless")? != 0,
    });
    ledger.set_encounter_rage_used(true);
    crate::class_play::end_incompatible_attention(state);
    crate::augment_familiar::end_self_concentration(state);
    crate::concentration::end_detection_concentration(state);
    facts.push(format!("Rage started: {rounds} rounds; STR/CON +{bonus}; AC -2; {hp_bonus} actual HP gained (not temporary HP)."));
    facts.push("Rage begins without consuming a standard, move, swift or immediate action, during the actual own action. Self-maintained concentration ends, preserving original spell tails and independent guide-maintained sessions. Concentrating music ends; independent nonconcentrating song persistence is not dispelled.".into());
    Ok(())
}

fn end_rage_state(state: &mut ClassPlay, facts: &mut Vec<String>) -> EngineResult<()> {
    let scene = &mut *state.scene;
    let rage = scene
        .encounter
        .rage
        .take()
        .ok_or_else(|| EngineError::rule_failure("No active rage"))?;
    let hp = scene
        .health
        .get_mut("self")
        .ok_or_else(|| EngineError::missing_evidence("Self HP unavailable"))?;
    hp.maximum = hp
        .maximum
        .checked_sub(rage.hp_bonus)
        .ok_or_else(|| EngineError::overflow("HP overflow"))?;
    hp.current = hp
        .current
        .checked_sub(rage.hp_bonus)
        .ok_or_else(|| EngineError::overflow("HP overflow"))?;
    let a = scene
        .actors
        .get_mut("self")
        .ok_or_else(|| EngineError::missing_evidence("Self actor unavailable"))?;
    // Losing a Constitution increase cannot revive someone killed by another effect.
    a.dead = a.dead || hp.current <= -10;
    if hp.current < 0 || a.dead {
        a.unconscious = true;
        hp.stable = false;
    }
    scene.encounter.fatigued = !rage.tireless;
    facts.push(format!(
        "Rage ended: removed {} actual HP; HP {}/{}; {}",
        rage.hp_bonus,
        hp.current,
        hp.maximum,
        if rage.tireless {
            "no fatigue"
        } else {
            "fatigued until encounter ends"
        }
    ));
    Ok(())
}
