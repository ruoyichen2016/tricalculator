//! Complete Adventurer pp.6-8: Ninja Acrobatics and Great Leap.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
pub(crate) fn unarmored_light(
    d: &CharacterDraft,
    equipment: &[pcgen_core::EquipmentDefinition],
) -> bool {
    let light = d
        .class_play
        .combat
        .land_movement
        .as_ref()
        .is_none_or(|context| context.load == pcgen_core::movement::LoadCategory::Light);
    light
        && !equipment.iter().any(|item| {
            item.type_tags
                .iter()
                .any(|tag| tag.eq_ignore_ascii_case("Armor"))
                && !item
                    .type_tags
                    .iter()
                    .any(|tag| tag.eq_ignore_ascii_case("Shield"))
                && !item.location.as_deref().is_some_and(|location| {
                    location.eq_ignore_ascii_case("Carried")
                        || location.eq_ignore_ascii_case("Not Carried")
                })
        })
}
pub(crate) fn acrobatics(d: &CharacterDraft) -> i32 {
    match d.level_in_class("Ninja") {
        0..=5 => 0,
        6..=11 => 2,
        12..=17 => 4,
        _ => 6,
    }
}
pub(crate) fn ghost_mind_active(d: &CharacterDraft) -> bool {
    d.level_in_class("Ninja") >= 14 && !d.class_play.combat.tactics.ninja_ki_suppressed
}
pub(crate) fn sudden_strike_damage(
    d: &CharacterDraft,
    r: &pcgen_core::tactics::NinjaSuddenStrike,
) -> Result<i64, String> {
    sudden_strike_damage_for_delivery(d, r, false)
}
pub(crate) fn ranged_sudden_strike_damage(
    d: &CharacterDraft,
    r: &pcgen_core::tactics::NinjaSuddenStrike,
) -> Result<i64, String> {
    sudden_strike_damage_for_delivery(d, r, true)
}
fn sudden_strike_damage_for_delivery(
    d: &CharacterDraft,
    r: &pcgen_core::tactics::NinjaSuddenStrike,
    ranged: bool,
) -> Result<i64, String> {
    let level = d.level_in_class("Ninja");
    if level == 0 {
        return Err("Sudden Strike requires Ninja levels".into());
    }
    let count = 1 + (level.min(20) - 1) / 2;
    if r.dice.len() != count as usize || r.dice.iter().any(|die| !(1..=6).contains(die)) {
        return Err(format!(
            "Sudden Strike requires exactly {count} individual d6 results"
        ));
    }
    let target = d
        .class_play
        .scene
        .actors
        .get(&r.target)
        .ok_or("Register the Sudden Strike target")?;
    if ranged {
        let origin = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register the ranged Sudden Strike attacker")?;
        if r.target == "self"
            || origin.dead
            || origin.unconscious
            || target.dead
            || crate::targeting::distance(origin, target) > 30
            || crate::monk_actions::actor_plane(&d.class_play, "self")
                != crate::monk_actions::actor_plane(&d.class_play, &r.target)
        {
            return Ok(0);
        }
    }
    let invisibility_denies = if crate::ninja_ghost::invisible(&d.class_play) {
        if ranged {
            crate::ninja_ghost::invisible_ranged_terms(d, &r.target)?.2
        } else {
            crate::ninja_ghost::invisible_melee_terms(d, &r.target)?.2
        }
    } else {
        false
    };
    let denied = invisibility_denies
        || r.denied_dexterity
        || !ranged && crate::feature_resolution::feint_applies(d, &r.target)
        || target.unconscious
        || crate::confusion_movement::running_denies_dex(&d.class_play, &r.target)
        || ["paralyzed", "stunned", "helpless", "blind", "blinded"]
            .iter()
            .any(|name| crate::combat::condition(&d.class_play, &r.target, name));
    let immune = crate::combat::precision_damage_immune(&d.class_play, &r.target);
    let blindsight = crate::scout::attack_blindsight(d, &r.target);
    if !denied
        || immune
        || !r.discernible_anatomy
        || !r.vitals_reachable
        || (r.target_has_concealment || crate::combat::blinded(&d.class_play, "self"))
            && !blindsight
        || !r.lethal_attack
        || !(target.path == pcgen_core::class_play::TargetPath::Clear
            || blindsight && target.path == pcgen_core::class_play::TargetPath::Obscured)
    {
        return Ok(0);
    }
    Ok(r.dice.iter().map(|die| i64::from(*die)).sum())
}
impl Engine {
    pub fn queue_ninja_sudden_strike(
        &self,
        d: &CharacterDraft,
        r: pcgen_core::tactics::NinjaSuddenStrike,
    ) -> Result<PlayResult, String> {
        if d.class_play.combat.tactics.sudden_strike.is_some() {
            return Err("Resolve or clear the previous Sudden Strike queue".into());
        }
        if sudden_strike_damage(d, &r)? == 0 {
            return Err("Sudden Strike requires denied Dexterity, no concealment, reachable discernible vitals and a lethal attack; flanking alone is insufficient".into());
        }
        let mut state = d.class_play.clone();
        state.combat.tactics.sudden_strike = Some(r);
        crate::feature_resolution::finish(state,true,vec!["Sudden Strike facts queued for one native melee attack. The next attack consumes this queue even on a miss or different target; the extra dice do not multiply on a critical.".into()])
    }
    pub fn clear_ninja_sudden_strike(&self, d: &CharacterDraft) -> Result<PlayResult, String> {
        let mut state = d.class_play.clone();
        state.combat.tactics.sudden_strike = None;
        crate::feature_resolution::finish(
            state,
            true,
            vec!["Sudden Strike queue cleared without damage.".into()],
        )
    }
    pub fn ninja_ghost_sight(
        &self,
        d: &CharacterDraft,
        target: &str,
        ordinary_visibility: bool,
    ) -> Result<PlayResult, String> {
        use pcgen_core::class_play::{EncounterPlane, TargetPath};
        let observer = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        let actor = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or("Register the observed target")?;
        if target == "self" {
            return Err("Choose another observed creature".into());
        }
        let active =
            d.level_in_class("Ninja") >= 16 && !d.class_play.combat.tactics.ninja_ki_suppressed;
        let origin_plane = crate::monk_actions::actor_plane(&d.class_play, "self");
        let target_plane = crate::monk_actions::actor_plane(&d.class_play, target);
        let plane_visible = origin_plane == target_plane
            || origin_plane == EncounterPlane::Material && target_plane == EncounterPlane::Ethereal;
        let blind = ["blind", "blinded"]
            .iter()
            .any(|name| crate::combat::condition(&d.class_play, "self", name));
        let seen = active
            && !observer.dead
            && !observer.unconscious
            && !blind
            && ordinary_visibility
            && actor.path != TargetPath::Solid
            && plane_visible;
        crate::feature_resolution::finish(d.class_play.clone(),seen,vec![format!("Ghost Sight active {active}; target plane {target_plane:?}; visible with this feature {seen}. Ordinary sight range, lighting, hiding and other concealment still require their normal resolution. Transparent solid barriers can permit sight while still blocking attacks."),
            "Ghost Sight defeats invisibility and permits seeing ethereal creatures; it is not True Seeing, does not reveal every illusion or remove Ki Dodge concealment, and grants no cross-plane attack or spell targeting permission. Other ethereal observer rules remain separate.".into()])
    }
    pub fn ninja_ghost_mind(
        &self,
        d: &CharacterDraft,
        casting: &str,
        die: u32,
        targeted: bool,
    ) -> Result<PlayResult, String> {
        if !ghost_mind_active(d) || !(1..=20).contains(&die) {
            return Err("Ghost Mind requires unsuppressed Ninja 14 and a caster-level d20".into());
        }
        if d.class_play
            .combat
            .tactics
            .ghost_mind_checks
            .contains_key(casting)
        {
            return Err("This casting already has a Ghost Mind check; do not reroll it".into());
        }
        let cast = d
            .class_play
            .scene
            .cast_effects
            .get(casting)
            .ok_or("Register the actual scrying casting")?;
        if cast.ended || !(0..=1000).contains(&cast.caster_level) {
            return Err("Use an active casting with a bounded frozen caster level".into());
        }
        let definition = self
            .pack()
            .spells
            .values()
            .find(|spell| {
                spell.name.eq_ignore_ascii_case(&cast.spell)
                    || spell.id.eq_ignore_ascii_case(&cast.spell)
            })
            .ok_or("Spell definition unavailable")?;
        if !definition
            .subschool
            .as_deref()
            .is_some_and(|school| school.eq_ignore_ascii_case("Scrying"))
        {
            return Err(
                "Ghost Mind applies only to the scrying subschool, not every divination".into(),
            );
        }
        let dc = 20 + u64::from(d.level_in_class("Ninja"));
        let total = i64::from(die) + i64::from(cast.caster_level);
        let passed = total >= dc as i64;
        let mut state = d.class_play.clone();
        state.combat.tactics.ghost_mind_checks.insert(
            casting.into(),
            pcgen_core::tactics::GhostMindCheck {
                caster_actor: cast.caster_actor.clone(),
                spell: cast.spell.clone(),
                caster_level: cast.caster_level,
                die,
                dc,
                targeted,
                passed,
            },
        );
        crate::feature_resolution::finish(state,passed,vec![format!("Ghost Mind: caster-level check {die} + {} = {total} vs DC {dc}; passed {passed}. Natural 1/20 do not automatically fail/succeed on caster-level checks.",cast.caster_level),
            if passed {"Ghost Mind does not block this casting; other scrying defenses still apply.".into()}
            else if targeted {"The attempt specifically targeting the ninja fails. This is not ordinary spell resistance.".into()}
            else {"The area-scanning scrying spell continues, but does not detect the ninja; other subjects are unaffected.".into()}])
    }
    pub fn ninja_speed_climb(
        &self,
        d: &CharacterDraft,
        r: &pcgen_core::tactics::NinjaSpeedClimb,
    ) -> Result<PlayResult, String> {
        crate::five_foot_step::require_no_step(&d.class_play)?;
        crate::painful_strike::require_lacerate_free_hand(&d.class_play)?;
        if crate::spirit_form::incorporeal(&d.class_play, "self") {
            return Err("Incorporeal movement does not use this physical free-hand wall-climbing/fall workflow; use its own supported movement path".into());
        }
        crate::monk_actions::require_action_available(d)?;
        if d.level_in_class("Ninja") < 7
            || !r.free_hand
            || !r.starts_horizontal
            || !r.completes_round_movement
            || !r.surface_climbable
            || r.dc > 10000
            || r.distance_feet == 0
        {
            return Err("Speed Climb requires Ninja 7, a free hand, a climbable wall/slope and a round traversal beginning on a horizontal surface".into());
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        if !unarmored_light(d, &snapshot.equipment) {
            return Err("Speed Climb requires no armor and light load".into());
        }
        let effective = self.scout_freedom_context(d);
        let state = effective
            .as_ref()
            .map(|draft| &draft.class_play)
            .unwrap_or(&d.class_play);
        let actor = state.scene.actors.get("self").ok_or("Register self")?;
        if actor.dead
            || actor.unconscious
            || ["paralyzed", "dazed", "stunned", "bound", "immobilized"]
                .iter()
                .any(|name| crate::combat::condition(state, "self", name))
        {
            return Err("This actor cannot physically climb".into());
        }
        let speed = snapshot
            .movement
            .get("walk")
            .copied()
            .ok_or("Land speed unavailable")?;
        if r.distance_feet > speed {
            return Err("One Speed Climb move action cannot exceed current speed".into());
        }
        let total =
            self.skill_check_total_with_hand_context(d, "Climb", Some(r.die), true, false, true)?;
        let passed = total >= i64::from(r.dc);
        let falls = total + 5 <= i64::from(r.dc) || passed && !r.ends_horizontal;
        let mut working = d.clone();
        crate::reactive_actions::spend_move_action(&mut working.class_play)?;
        if passed {
            crate::five_foot_step::note_movement(&mut working.class_play);
        }
        let mut result = if falls {
            if !r.fall_onto_hard_ground {
                return Err("This integrated fall path covers accidental hard-ground falls; resolve water/soft-surface falls separately".into());
            }
            self.resolve_accidental_hard_surface_fall(
                &working,
                r.fall_height_feet,
                r.fall_wall_within_reach,
                &r.fall_dice,
                r.massive_roll,
            )?
        } else {
            if !r.fall_dice.is_empty() || r.massive_roll.is_some() {
                return Err("No falling damage dice are consumed when no fall occurs".into());
            }
            crate::feature_resolution::finish(working.class_play, passed, vec![])?
        };
        result.success = passed && !falls;
        result.facts.push(format!("Speed Climb: Climb {total} vs DC {}; no accelerated-climb penalty; move action, requested {} feet at speed {speed}; progress {}; falls {falls}. This resolves the final movement of the round, not intermediate multi-action wall positioning.",r.dc,r.distance_feet,if passed {r.distance_feet} else {0}));
        result.facts.push("The ability needs one free hand, not two; it does not grant a climb speed or remove ordinary climbing defense restrictions. One move action is recorded on success, failure or an integrated fall; update actual scene position separately.".into());
        Ok(result)
    }
    pub fn ninja_jump_check(
        &self,
        d: &CharacterDraft,
        die: u32,
        running_start_dc: u32,
        actual_running_start: bool,
        supernatural_suppressed: bool,
    ) -> Result<PlayResult, String> {
        if !(1..=20).contains(&die) || running_start_dc > 10000 {
            return Err("Supply a Jump d20 and bounded running-start DC".into());
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let leap = d.level_in_class("Ninja") >= 4
            && unarmored_light(d, &snapshot.equipment)
            && !supernatural_suppressed
            && !d.class_play.combat.tactics.ninja_ki_suppressed;
        let running = actual_running_start || leap;
        let has_run = snapshot
            .active_abilities
            .iter()
            .any(|id| id.eq_ignore_ascii_case("run"));
        let run_bonus = if running && (leap || has_run) { 4 } else { 0 };
        let total = self.skill_check_total(d, "Jump", Some(die), false)? + run_bonus;
        let dc = if running {
            running_start_dc
        } else {
            running_start_dc.checked_mul(2).ok_or("Jump DC overflow")?
        };
        crate::feature_resolution::finish(d.class_play.clone(),total>=i64::from(dc),vec![format!("Jump total {total} vs DC {dc}; Great Leap {leap}; treated as running {running}; Run-equivalent bonus +{run_bonus}, applied once even with the actual Run feat. Native Acrobatics is already included in the derived skill total; current land-speed adjustment is included by the shared check resolver. Natural 1/20 do not automatically determine skill-check success."),
            "This resolves a running-start-sensitive jump check, not a movement path or landing. Supply the DC for the actual jump, including its environmental modifiers; ordinary movement distance and failed-jump consequences remain separate.".into()])
    }
}
