//! Complete Divine p.17 temporary incorporeal form, independent of base subtypes.
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{
    class_play::{
        BodyImmunity, ClassPlay, LurkAlignedAttack, LurkSolidStrike, TargetBody, TargetPath,
    },
    spirit_shaman::SpiritFormTouch,
    tactics::NativeLuckyAttack,
};
pub(crate) use pcgen_engine_core::play_queries::spirit_form::{active, incorporeal};
pub(crate) fn materialization_pending(state: &ClassPlay) -> bool {
    state
        .spirit
        .spirit_forms
        .last()
        .is_some_and(|form| form.inside_solid)
        && !incorporeal(state, "self")
}
fn archive_pending_checks(state: &mut ClassPlay, sequence: u64) {
    let obsolete = state
        .spirit
        .spirit_form_spell_checks
        .iter()
        .filter(|(_, check)| {
            check.form_sequence == sequence
                && state
                    .scene
                    .cast_effects
                    .get(&check.casting)
                    .is_none_or(|cast| !cast.resolved.contains_key(&check.outcome))
        })
        .map(|(key, _)| key.clone())
        .collect::<Vec<_>>();
    for key in obsolete {
        if let Some(check) = state.spirit.spirit_form_spell_checks.remove(&key) {
            state
                .spirit
                .invalidated_spirit_form_spell_checks
                .push(check);
        }
    }
}
pub(crate) fn refresh(state: &mut ClassPlay) {
    if active(state) {
        let mut released = Vec::new();
        state.scene.encounter.conditions.retain(|condition| {
            let remove = condition.target == "self"
                && matches!(condition.name.as_str(), "grappling" | "grappled" | "pinned");
            if remove {
                released.push(condition.clone());
            }
            !remove
        });
        if let Some(form) = state.spirit.spirit_forms.last_mut() {
            form.released_grapples.extend(released);
        }
    }
    let now = state.scene.encounter.seconds;
    let expired = state
        .spirit
        .spirit_forms
        .last()
        .is_some_and(|form| form.ended.is_none() && form.expires <= now);
    if let Some(form) = state
        .spirit
        .spirit_forms
        .last_mut()
        .filter(|form| form.ended.is_none() && form.expires <= now)
    {
        form.ended = Some((form.expires, "Spirit Form maximum duration expired".into()));
    }
    if expired {
        let sequence = state.spirit.spirit_forms.len() as u64;
        archive_pending_checks(state, sequence);
    }
}
impl Engine {
    pub fn record_spirit_form_suppression(
        &self,
        d: &CharacterDraft,
        suppressed: bool,
        source: &str,
        actual_event: bool,
    ) -> EngineResult<PlayResult> {
        if !actual_event || source.trim().is_empty() || source.len() > 1000 {
            let msg = "Confirm an actual source-resolved suppression/restoration event with bounded evidence; this does not cast or dispel a power";
            return Err(if !actual_event {
                EngineError::missing_evidence(msg)
            } else {
                EngineError::invalid_input(msg)
            });
        }
        let now = d.class_play.scene.encounter.seconds;
        let form = d
            .class_play
            .spirit
            .spirit_forms
            .last()
            .filter(|form| form.ended.is_none() && form.expires > now)
            .ok_or_else(|| {
                EngineError::rule_failure(
                    "No unexpired Spirit Form; ending suppression cannot recreate expired or ended magic",
                )
            })?;
        if form.suppressed == suppressed {
            return Err(EngineError::rule_failure("This Spirit Form suppression state already applies; duplicate status events cannot rewrite its timing"));
        }
        if !suppressed && materialization_pending(&d.class_play) {
            return Err(EngineError::rule_failure("Resolve the actual solid-terrain materialization caused by suppression before recording later restoration; restoration cannot erase unresolved consequences"));
        }
        let mut state = d.class_play.clone();
        let form = state
            .spirit
            .spirit_forms
            .last_mut()
            .ok_or_else(|| EngineError::rule_failure("Form disappeared"))?;
        form.suppressed = suppressed;
        form.suppression_history
            .push(pcgen_core::spirit_shaman::SpiritFormSuppression {
                seconds: now,
                suppressed,
                source: source.trim().into(),
            });
        // Pending pre-impact checks are no longer applicable after a form
        // transition. Keep them as history, while allowing a new actual check.
        let sequence = state.spirit.spirit_forms.len() as u64;
        archive_pending_checks(&mut state, sequence);
        crate::feature_resolution::finish(state,true,vec![format!("Spirit Form suppressed {suppressed} at actual second {now}. Derived corporeality, form AC, touch, movement, grapple and falling consumers follow this state. Original expiry and daily use remain unchanged; restoration gives no new duration/action/use. Independent incorporeal sources are preserved, and captured earlier-impact weapon defenses are not rewritten. Other spells/powers in the suppressing area require their own source handling.")])
    }
    pub fn move_spirit_form(
        &self,
        d: &CharacterDraft,
        r: &pcgen_core::spirit_shaman::SpiritFormMove,
    ) -> EngineResult<PlayResult> {
        crate::monk_actions::require_action_available(d)?;
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register the shaman"))?;
        let source_invalid = r.source.trim().is_empty() || r.source.len() > 1000;
        if !active(&d.class_play)
            || crate::spirit_shaman::weakened(&d.class_play, "self")
            || actor.dead
            || actor.unconscious
            || ["paralyzed", "immobilized", "bound", "fascinated"]
                .iter()
                .any(|name| crate::combat::condition(&d.class_play, "self", name))
            || !r.force_path_clear
            || !r.adjacent_to_exterior
            || !r.opportunities_resolved
            || source_invalid
        {
            let msg = "Require active unweakened Spirit Form, a capable mover, no force barriers, continuous exterior adjacency and resolved actual movement opportunities with source evidence";
            return Err(if source_invalid {
                EngineError::invalid_input(msg)
            } else {
                EngineError::rule_failure(msg)
            });
        }
        if crate::mantle_confusion::confused(d, "self")
            && !d
                .class_play
                .combat
                .tactics
                .confusion_turn
                .is_some_and(|(_, behavior)| {
                    behavior == pcgen_core::combat::ConfusionBehavior::ActNormally
                })
        {
            return Err(EngineError::rule_failure("This voluntary incorporeal path requires Act Normally; forced confusion routes need their own geometry resolution"));
        }
        let distance = crate::monk_actions::step_distance(actor.x, actor.y, r.x, r.y);
        if r.x.unsigned_abs() > 10000
            || r.y.unsigned_abs() > 10000
            || r.path_feet == 0
            || !r.path_feet.is_multiple_of(5)
            || u64::from(r.path_feet) < distance
            || r.largest_crossed_object_space > actor.space
        {
            return Err(EngineError::invalid_input("Use a bounded five-foot-grid path at least as long as displacement; no fully crossed solid object's space may exceed the creature's space"));
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let speed = snapshot.movement.get("walk").copied().ok_or_else(|| {
            EngineError::missing_evidence("Current horizontal movement speed unavailable")
        })?;
        if u64::from(r.path_feet) > u64::from(speed) {
            return Err(EngineError::rule_failure("This one-move horizontal path exceeds current derived movement speed; flight/altitude and alternative speed rules need separate integration"));
        }
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_move_action(&mut state, &d.encounter_ledger)?;
        let from = [actor.x, actor.y];
        let mover = state
            .scene
            .actors
            .get_mut("self")
            .ok_or_else(|| EngineError::rule_failure("Shaman disappeared"))?;
        mover.x = r.x;
        mover.y = r.y;
        state
            .spirit
            .spirit_forms
            .last_mut()
            .ok_or_else(|| EngineError::rule_failure("Form disappeared"))?
            .inside_solid = r.destination_inside;
        state
            .spirit
            .spirit_form_travel
            .push(pcgen_core::spirit_shaman::SpiritFormTravel {
                seconds: state.scene.encounter.seconds,
                from,
                movement: r.clone(),
            });
        crate::feature_resolution::refresh_aura_conditions(&mut state);
        crate::feature_resolution::finish(state,true,vec![format!("Spirit Form horizontal move {} feet to ({},{}), inside solid {}. One move action spent; plane, duration and daily uses unchanged. Force barriers cannot be crossed and exterior adjacency is source-confirmed throughout. Interior cover/perception and eventual materialization remain separate.",r.path_feet,r.x,r.y,r.destination_inside)])
    }
    pub fn resolve_spirit_form_materialization(
        &self,
        d: &CharacterDraft,
        x: i32,
        y: i32,
        source: &str,
        actual_consequences_resolved: bool,
    ) -> EngineResult<PlayResult> {
        if !materialization_pending(&d.class_play)
            || !actual_consequences_resolved
            || source.trim().is_empty()
            || source.len() > 1000
            || x.unsigned_abs() > 10000
            || y.unsigned_abs() > 10000
        {
            let msg = "Resolve an actual pending Spirit Form materialization in confirmed open space, with source-specific placement and all consequences already resolved; this entry grants no automatic ejection or damage roll";
            return Err(if !materialization_pending(&d.class_play) {
                EngineError::rule_failure(msg)
            } else if !actual_consequences_resolved {
                EngineError::missing_evidence(msg)
            } else {
                EngineError::invalid_input(msg)
            });
        }
        let mut state = d.class_play.clone();
        let actor = state.scene.actors.get_mut("self").ok_or_else(|| {
            EngineError::missing_evidence("Register the actual materializing creature")
        })?;
        actor.x = x;
        actor.y = y;
        let form = state
            .spirit
            .spirit_forms
            .last_mut()
            .ok_or_else(|| EngineError::rule_failure("Pending form disappeared"))?;
        form.inside_solid = false;
        form.source
            .push_str(&format!("; materialization: {}", source.trim()));
        crate::feature_resolution::refresh_aura_conditions(&mut state);
        crate::feature_resolution::finish(state,true,vec!["Actual source-resolved materialization recorded in open space. No teleport distance, ejection rule, HP change, action refresh or daily-use refund is invented.".into()])
    }
    fn spirit_form_spell_needs_check(
        &self,
        d: &CharacterDraft,
        cast: &pcgen_core::class_play::CastEffect,
    ) -> EngineResult<bool> {
        if !active(&d.class_play)
            || crate::spirit_shaman::weakened(&d.class_play, "self")
            || cast.damage_kind == Some(pcgen_core::combat::DamageKind::NegativeEnergy)
        {
            return Ok(false);
        }
        let definition = self
            .pack()
            .spells
            .values()
            .find(|spell| {
                spell.id.eq_ignore_ascii_case(&cast.spell)
                    || spell.name.eq_ignore_ascii_case(&cast.spell)
            })
            .ok_or_else(|| {
                EngineError::rule_data(
                    "Resolve the original spell profile before Spirit Form force/energy exceptions",
                )
            })?;
        if definition
            .descriptors
            .iter()
            .any(|descriptor| descriptor.eq_ignore_ascii_case("Force"))
        {
            return Ok(false);
        }
        Ok(!cast.caster_incorporeal.ok_or_else(|| {
            EngineError::missing_evidence(
                "Legacy casting has no original corporeality record; Spirit Form cannot infer its source from the current holder/caster state",
            )
        })?)
    }
    pub fn record_spirit_form_spell_check(
        &self,
        d: &CharacterDraft,
        casting: &str,
        die: u32,
    ) -> EngineResult<PlayResult> {
        let cast = d
            .class_play
            .scene
            .cast_effects
            .get(casting)
            .ok_or_else(|| {
                EngineError::missing_evidence("Choose the actual source spell/SLA casting")
            })?;
        let die_invalid = !(1..=100).contains(&die);
        if cast.ended
            || cast.damage_bounds.is_none()
            || cast.hit_point_damage == Some(false)
            || die_invalid
            || !self.spirit_form_spell_needs_check(d, cast)?
        {
            let msg = "Use an ongoing HP-damage casting requiring one independent Spirit Form percentile; no roll for force, negative energy, incorporeal sources or weakening";
            return Err(if die_invalid {
                EngineError::invalid_input(msg)
            } else {
                EngineError::rule_failure(msg)
            });
        }
        let outcome = if cast.requires_touch {
            format!("touch-{}:self", cast.contact_sequence)
        } else {
            format!("{}:self", cast.round)
        };
        let key = format!("{casting}:{outcome}");
        if cast.resolved.contains_key(&outcome)
            || d.class_play
                .spirit
                .spirit_form_spell_checks
                .contains_key(&key)
        {
            return Err(EngineError::rule_failure("This source/contact/round already has a defense result or frozen percentile; it cannot be rerolled"));
        }
        let form = d
            .class_play
            .spirit
            .spirit_forms
            .last()
            .ok_or_else(|| EngineError::rule_failure("No Spirit Form"))?;
        let mut state = d.class_play.clone();
        state.spirit.spirit_form_spell_checks.insert(
            key,
            pcgen_core::spirit_shaman::SpiritFormSpellCheck {
                form_sequence: d.class_play.spirit.spirit_forms.len() as u64,
                form_epoch: form.suppression_history.len() as u64,
                casting: casting.into(),
                spell: cast.spell.clone(),
                outcome,
                seconds: state.scene.encounter.seconds,
                form_started: form.started,
                die,
                ignored: die <= 50,
            },
        );
        crate::feature_resolution::finish(state,true,vec![format!("Spirit Form source-damage percentile {die} frozen for this native casting/contact/round. No save, SR, attack, HP change or action is resolved. A later negated/zero-damage outcome needs no ignore roll; a frozen roll cannot be replaced.")])
    }
    pub(crate) fn spirit_form_spell_damage(
        &self,
        d: &CharacterDraft,
        casting: &str,
        cast: &pcgen_core::class_play::CastEffect,
        damage: i64,
        facts: &mut Vec<String>,
    ) -> EngineResult<i64> {
        if damage <= 0 || !self.spirit_form_spell_needs_check(d, cast)? {
            return Ok(damage);
        }
        let outcome = if cast.requires_touch {
            format!("touch-{}:self", cast.contact_sequence)
        } else {
            format!("{}:self", cast.round)
        };
        let check = d
            .class_play
            .spirit
            .spirit_form_spell_checks
            .get(&format!("{casting}:{outcome}"))
            .ok_or_else(|| {
                EngineError::missing_evidence(
                    "Record the separate Spirit Form spell-damage percentile for this casting/contact/round before applying HP damage",
                )
            })?;
        if check.form_sequence != d.class_play.spirit.spirit_forms.len() as u64
            || check.seconds != d.class_play.scene.encounter.seconds
            || check.spell != cast.spell
            || d.class_play.spirit.spirit_forms.last().is_none_or(|form| {
                form.started != check.form_started
                    || form.suppression_history.len() as u64 != check.form_epoch
            })
        {
            return Err(EngineError::rule_failure("Spirit Form damage check is stale or belongs to a different form/source; historical damage needs ordered event resolution"));
        }
        facts.push(format!("Spirit Form: separate corporeal-source HP-damage percentile {}, ignored {}. No concealment/Blind-Fight reroll; non-HP effects are not automatically negated.",check.die,check.ignored));
        Ok(if check.ignored { 0 } else { damage })
    }
    pub fn resolve_spirit_form_weapon_defense(
        &self,
        d: &CharacterDraft,
        hit_id: &str,
        ghost_touch: bool,
        die: Option<u32>,
        source: &str,
    ) -> EngineResult<PlayResult> {
        if source.trim().is_empty() || source.len() > 1000 {
            return Err(EngineError::invalid_input("Supply the actual weapon/source identity and ghost-touch evidence (including explicit absence)"));
        }
        let hit = d
            .class_play
            .combat
            .tactics
            .incoming_weapon_hits
            .get(hit_id)
            .ok_or_else(|| {
                EngineError::missing_evidence("Register the actual incoming physical weapon hit")
            })?;
        if hit.cancelled || hit.resolved_damage.is_some() {
            return Err(EngineError::rule_failure(
                "This weapon hit is already cancelled/resolved",
            ));
        }
        crate::mounted_combat::require_resolved_weapon_miss_chance(hit)?;
        let defense = hit.spirit_form_defense.as_ref().ok_or_else(|| {
            EngineError::rule_failure(
                "This hit did not capture active Spirit Form at impact; a later form cannot protect an earlier hit",
            )
        })?;
        if defense.resolved {
            return Err(EngineError::rule_failure("This hit's Spirit Form defense already resolved; no duplicate percentile or changed source exception"));
        }
        let magic = hit.traits.iter().any(|kind| {
            matches!(
                kind,
                pcgen_core::combat::WeaponTrait::Magic | pcgen_core::combat::WeaponTrait::Epic
            )
        });
        let exempt = defense.source_incorporeal || ghost_touch || defense.weakened;
        let immune = !exempt && !magic;
        let needs_die = !exempt && magic;
        if needs_die != die.is_some() || die.is_some_and(|die| !(1..=100).contains(&die)) {
            return Err(EngineError::invalid_input("Supply one independent incorporeal percentile only for a corporeal-source magic weapon without ghost touch or Weaken Spirits; no concealment/Blind-Fight reroll is allowed"));
        }
        let ignored = needs_die && die.is_some_and(|die| die <= 50);
        let mut state = d.class_play.clone();
        let defense = state
            .combat
            .tactics
            .incoming_weapon_hits
            .get_mut(hit_id)
            .and_then(|hit| hit.spirit_form_defense.as_mut())
            .ok_or_else(|| EngineError::rule_failure("Captured form defense disappeared"))?;
        defense.resolved = true;
        defense.immune = immune;
        defense.ignored = ignored;
        defense.ghost_touch = Some(ghost_touch);
        defense.die = die;
        defense.source = source.trim().into();
        crate::feature_resolution::finish(state,!immune && !ignored,vec![format!("Spirit Form weapon defense for {hit_id}: source magical {magic}, ghost touch {ghost_touch}, immunity {immune}, separate 50% damage-ignore {ignored}. Frozen source corporeality and weakening apply; no defender action/use, Blind-Fight reroll, damage or attack replay. Force/energy/spell effects require their actual delivery paths, not a physical-weapon flag.")])
    }
    pub fn spirit_form_touch(
        &self,
        d: &CharacterDraft,
        r: &SpiritFormTouch,
    ) -> EngineResult<PlayResult> {
        validate_spirit_form_touch_augments(d)?;
        validate_spirit_form_touch_request(d, r)?;
        let terms = self.spirit_form_touch_terms(d, r)?;
        let mut state = d.class_play.clone();
        let mut facts = Vec::new();
        crate::reactive_actions::spend_standard_action(&mut state, &d.encounter_ledger)?;
        let lucky = state.combat.tactics.next_lucky_attack.take();
        let die = crate::swashbuckler::lucky_attack_roll(
            d,
            &mut state,
            crate::swashbuckler::LuckyAttackRoll {
                queued: lucky.as_ref(),
                target: &r.target,
                phase: pcgen_core::tactics::LuckyAttackPhase::Attack,
                original: r.attack_die,
                bonus: terms.bonus,
                ac: terms.ac,
            },
            &mut facts,
        )?;
        let solid = crate::rogue_strike::solid_strike_active(&state)
            .then(|| state.psionics.lurk_solid_strike.clone())
            .flatten();
        let aligned = crate::rogue_strike::lurk_aligned_attack_active(&state)
            .then(|| state.psionics.lurk_aligned_attack.clone())
            .flatten();
        let mut ledger = d.encounter_ledger.clone();
        crate::object_sunder::note_attack_roll(&mut state, &mut ledger);
        if let Some(augment) = &solid {
            facts.push(format!("Solid Strike captured for this actual Spirit Form melee touch: +{} flat damage, originally {} PP, source {}. The next-attack effect is consumed even on a miss; no refund.",augment.damage,augment.power_points,augment.source));
        }
        facts.push(format!("Spirit Form melee touch includes current Power Attack penalty -{}; its supernatural damage receives no manufactured/natural weapon Power Attack bonus.", terms.power_penalty));
        let attack_hit =
            die == 20 || die != 1 && i64::from(die) + i64::from(terms.bonus) >= i64::from(terms.ac);
        let concealed = self.spirit_form_touch_concealed(d, r, attack_hit)?;
        state.combat.tactics.next_blind_melee = None;
        state.combat.tactics.next_melee_flank = None;
        crate::combat::note_confusion_attack(d, &mut state, "self", &r.target);
        crate::warlock_skill_invocations::break_walk_unseen(&mut state, &mut facts);
        let hit = attack_hit && !concealed;
        let (critical, amount) = if hit {
            self.resolve_spirit_form_touch_hit(
                d,
                r,
                &mut state,
                SpiritFormTouchImpact {
                    die,
                    bonus: terms.bonus,
                    ac: terms.ac,
                    lucky: lucky.as_ref(),
                    solid: solid.as_ref(),
                    aligned: aligned.as_ref(),
                },
                &mut facts,
            )?
        } else {
            (false, 0)
        };
        state
            .spirit
            .spirit_form_touches
            .push(pcgen_core::spirit_shaman::SpiritFormTouchOutcome {
                request: r.clone(),
                seconds: state.scene.encounter.seconds,
                attack_bonus: terms.bonus,
                armor_class: terms.ac,
                hit,
                critical,
                damage: amount,
            });
        facts.push(format!("Spirit Form melee touch: d20 {die} + {} vs touch AC {}; hit {hit}, concealment miss {concealed}, critical {critical}, damage after DR {amount}. Dexterity replaces Strength; no Strength damage, save, SR, spell slot, held spell delivery or additional daily activation. Magic bypass applies only to DR; optional weapon/precision riders need separate integration.", terms.bonus, terms.ac));
        crate::feature_resolution::finish_ledger(state, ledger, hit, facts)
    }
    fn spirit_form_touch_terms(
        &self,
        d: &CharacterDraft,
        r: &SpiritFormTouch,
    ) -> EngineResult<SpiritFormTouchTerms> {
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let (invisible_attack, invisible_ac, _) =
            crate::ninja_ghost::invisible_melee_terms(d, &r.target)?;
        // The bare ranged total is BAB + Dexterity + size; use melee-specific
        // modifiers below, never ranged-specific bonuses or a Strength term.
        let flank = crate::swashbuckler::melee_flank_delta(d, &r.target)?;
        let power_penalty = crate::object_sunder::power_attack_penalty(d);
        let bonus = snapshot.ranged_attack
            + invisible_attack
            + flank
            + [
                "ALL",
                "TOHIT",
                "TOHIT.MELEE",
                "COMBAT.TOHIT",
                "COMBAT.TOHIT.MELEE",
            ]
            .iter()
            .map(|key| snapshot.attack_bonuses.get(*key).copied().unwrap_or(0))
            .sum::<i32>()
            + crate::combat::helpless_melee_bonus(&d.class_play, &r.target)
            + crate::feature_resolution::knight_code_delta(d, "self")
            + crate::paladin::mount_death_penalty(d)
            + crate::bard_greatness::attack_delta(&d.class_play, "self")
            - crate::combat::attack_condition_penalty(&d.class_play, "self")
            - crate::combat::prone_melee_penalty(&d.class_play, "self")
            - power_penalty;
        let ac = d
            .class_play
            .scene
            .encounter
            .combat
            .get(&r.target)
            .ok_or_else(|| EngineError::missing_evidence("Record actual target touch AC"))?
            .touch_ac
            - crate::dark_companion::penalty(d, &r.target)
            + invisible_ac
            + self.spirit_circle_recipient_ac_delta(
                d,
                &r.target,
                self.spirit_shaman_target_eligibility(d, "self", None).ok(),
            )?
            + crate::combat::stunned_ac_delta(&d.class_play, &r.target)?
            + crate::combat::helpless_ac_delta(&d.class_play, &r.target)?
            + crate::combat::blinded_ac_delta(&d.class_play, &r.target)?
            + crate::combat::prone_ac_delta(&d.class_play, &r.target, true)
            + crate::necromancy::ability_delta(&d.class_play, &r.target, "DEX")?
            + self.inspire_heroics_ac_bonus(
                d,
                &r.target,
                crate::feature_resolution::feint_applies(d, &r.target),
            );
        Ok(SpiritFormTouchTerms {
            bonus,
            ac,
            power_penalty,
        })
    }
    fn spirit_form_touch_concealed(
        &self,
        d: &CharacterDraft,
        r: &SpiritFormTouch,
        attack_hit: bool,
    ) -> EngineResult<bool> {
        let blindsight = self.scout_attack_blindsight(d, &r.target)?;
        let concealment = r.concealment.max(
            if crate::combat::blinded(&d.class_play, "self") && !blindsight {
                50
            } else {
                0
            },
        );
        if !attack_hit || concealment == 0 {
            return Ok(false);
        }
        let roll = r
            .concealment_die
            .filter(|die| (1..=100).contains(die))
            .ok_or_else(|| {
                EngineError::invalid_input("Supply the actual melee concealment percentile")
            })?;
        let mut concealed = roll <= concealment;
        if concealed
            && self.pack().entities.iter().any(|entity| {
                entity.name.eq_ignore_ascii_case("Blind-Fight")
                    && crate::effects::ability_matches_draft(self.pack(), d, entity)
            })
        {
            concealed = r
                .concealment_retry
                .filter(|die| (1..=100).contains(die))
                .ok_or_else(|| {
                    EngineError::invalid_input(
                        "Blind-Fight requires its separate concealment reroll",
                    )
                })?
                <= concealment;
        }
        Ok(concealed)
    }
    fn resolve_spirit_form_touch_hit(
        &self,
        d: &CharacterDraft,
        r: &SpiritFormTouch,
        state: &mut ClassPlay,
        impact: SpiritFormTouchImpact<'_>,
        facts: &mut Vec<String>,
    ) -> EngineResult<(bool, i64)> {
        let mut critical = false;
        if impact.die == 20
            && !crate::combat::immune(&d.class_play, &r.target, BodyImmunity::CriticalHits)
        {
            let confirm = r
                .confirmation
                .filter(|die| (1..=20).contains(die))
                .ok_or_else(|| {
                    EngineError::invalid_input("Supply spirit-touch critical confirmation d20")
                })?;
            let confirm = crate::swashbuckler::lucky_attack_roll(
                d,
                state,
                crate::swashbuckler::LuckyAttackRoll {
                    queued: impact.lucky,
                    target: &r.target,
                    phase: pcgen_core::tactics::LuckyAttackPhase::Confirmation,
                    original: confirm,
                    bonus: impact.bonus,
                    ac: impact.ac,
                },
                facts,
            )?;
            critical = confirm == 20
                || confirm != 1
                    && i64::from(confirm) + i64::from(impact.bonus) >= i64::from(impact.ac);
        }
        if r.damage_dice.len() != if critical { 2 } else { 1 }
            || r.damage_dice.iter().any(|die| !(1..=6).contains(die))
        {
            return Err(EngineError::invalid_input(
                "Supply one actual d6, or two d6 for a confirmed spirit-touch critical",
            ));
        }
        let damage = r.damage_dice.iter().map(|die| i64::from(*die)).sum::<i64>()
            + i64::from(impact.solid.map_or(0, |augment| augment.damage))
                * if critical { 2 } else { 1 };
        let mut rules = self.encounter_physical_reductions(d, &r.target)?;
        let elements = crate::mantle_elements_aura::capture(d, "self", &r.target)?;
        crate::mantle_elements_aura::apply(elements.as_ref(), &r.target, &mut rules, facts)?;
        let mut traits = std::collections::BTreeSet::from([pcgen_core::combat::WeaponTrait::Magic]);
        if let Some(augment) = impact.aligned {
            let aspect = match augment.alignment.as_str() {
                "good" => pcgen_core::combat::WeaponTrait::Good,
                "evil" => pcgen_core::combat::WeaponTrait::Evil,
                _ => {
                    return Err(EngineError::invalid_input(
                        "Invalid imported Aligned Attack aspect",
                    ));
                }
            };
            traits.insert(aspect);
            facts.push(format!("Lurk Aligned Attack adds {:?} to this Spirit Form melee touch for DR only; source {}.",aspect,augment.source));
        }
        let amount = crate::combat::physical_after_dr(&rules, &traits, damage, facts);
        if amount > 0 {
            let fort =
                self.effective_save_bonus(d, &r.target, pcgen_core::magic::SaveKind::Fortitude)?;
            let start = state.combat.native_damage_events.len();
            crate::encounter_health::apply_damage(
                self,
                d,
                state,
                crate::encounter_health::DamagePacket {
                    target: &r.target,
                    damage: amount,
                    massive: None,
                    fort,
                },
                facts,
            )?;
            for event in &mut state.combat.native_damage_events[start..] {
                event.source = "Spirit Form special melee touch".into();
            }
            state
                .combat
                .tactics
                .wounded_in_melee
                .insert(r.target.clone());
        }
        Ok((critical, amount))
    }
    pub fn activate_spirit_form(
        &self,
        d: &CharacterDraft,
        source: &str,
        suppressed: bool,
    ) -> EngineResult<PlayResult> {
        let staged = crate::spirit_shaman::ledger::prepare_staged_ledger(
            &d.encounter_ledger,
            d.class_play.scene.encounter.seconds,
        )?;
        let self_actor = pcgen_core::mechanisms::ActorId::new("self");
        if crate::spirit_shaman::ledger::is_spirit_form_active(&staged, &self_actor) {
            return Err(EngineError::rule_failure(
                "An ongoing Spirit Form is already active in EncounterLedger",
            ));
        }
        let working = crate::spirit_shaman::ledger::hydrate_daily_pool_into_draft(
            d,
            &staged,
            crate::spirit_shaman::ledger::SPIRIT_FORM_POOL_ID,
            crate::spirit_shaman::ledger::SPIRIT_FORM_DAILY_KEY,
            "No Spirit Form daily uses remain",
        )?;
        let d = &working;
        crate::spellthief::require_supernatural_use(d, "self")?;
        crate::native_charge::require_ordinary_action(d)?;
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        let level = d.level_in_class("Spirit Shaman");
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register the shaman"))?;
        let source_invalid = source.trim().is_empty() || source.len() > 1000;
        if level < 9
            || suppressed
            || actor.dead
            || actor.unconscious
            || crate::bard::fascinated(d, "self")
            || crate::combat::condition(&d.class_play, "self", "paralyzed")
            || source_invalid
            || d.class_play.spirit.spirit_forms.last().is_some_and(|form| {
                form.ended.is_none() && form.expires > d.class_play.scene.encounter.seconds
            })
        {
            let msg = "Require capable Spirit Shaman 9, unsuppressed supernatural activation, actual source and no ongoing Spirit Form";
            return Err(if source_invalid {
                EngineError::invalid_input(msg)
            } else {
                EngineError::rule_failure(msg)
            });
        }
        crate::combat::require_confusion_spell_allowed(d)?;
        let capacity = if level >= 20 {
            3
        } else if level >= 15 {
            2
        } else {
            1
        };
        let spent = d
            .class_play
            .scene
            .resources
            .daily
            .get("spirit_shaman_form")
            .copied()
            .unwrap_or(0);
        if spent >= capacity {
            return Err(EngineError::rule_failure(
                "No Spirit Form daily uses remain",
            ));
        }
        let expires = d
            .class_play
            .scene
            .encounter
            .seconds
            .checked_add(60)
            .ok_or_else(|| EngineError::overflow("Spirit Form expiry overflow"))?;
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_standard_action(&mut state, &d.encounter_ledger)?;
        state
            .scene
            .resources
            .daily
            .insert("spirit_shaman_form".into(), spent + 1);
        let previous_sequence = state.spirit.spirit_forms.len() as u64;
        archive_pending_checks(&mut state, previous_sequence);
        state
            .spirit
            .spirit_forms
            .push(pcgen_core::spirit_shaman::SpiritForm {
                suppression_history: vec![pcgen_core::spirit_shaman::SpiritFormSuppression {
                    seconds: state.scene.encounter.seconds,
                    suppressed: false,
                    source: source.trim().into(),
                }],
                released_grapples: Vec::new(),
                inside_solid: false,
                started: state.scene.encounter.seconds,
                expires,
                source: source.trim().into(),
                ended: None,
                suppressed: false,
            });
        let play = crate::feature_resolution::finish(state,true,vec![format!("Spirit Form activated: standard action and daily use {}/{capacity}; incorporeal until second {expires}. Base body/type/subtype evidence, other powers and spell slots remain unchanged. Native precision/critical immunity and supported ray corporeality use the temporary form. Derived normal/touch/flat-footed AC removes ordinary material armor/shields and positive natural-armor bonuses, retains native force Shield, and uses the highest typed deflection bonus including current Charisma (minimum +1). The dedicated Dexterity-based 1d6 melee touch is available. Incoming physical weapon hits freeze and resolve nonmagical immunity / independent damage-ignore; optional attack riders, other damage paths and solid-object movement still require dedicated integration.",spent+1)])?;
        crate::spirit_shaman::ledger::finalize_spirit_play(self, d, staged, play)
    }
    pub fn end_spirit_form(
        &self,
        d: &CharacterDraft,
        source: &str,
        actual_end: bool,
    ) -> EngineResult<PlayResult> {
        let mut staged = crate::spirit_shaman::ledger::prepare_staged_ledger(
            &d.encounter_ledger,
            d.class_play.scene.encounter.seconds,
        )?;
        let self_actor = pcgen_core::mechanisms::ActorId::new("self");
        let clock_key = pcgen_core::encounter_ledger::ClockInstanceKey::new(
            self_actor.clone(),
            crate::spirit_shaman::ledger::SPIRIT_FORM_CLOCK_ID,
        );
        if staged
            .sustained_clocks
            .get(&clock_key)
            .is_some_and(|clock| !clock.active)
        {
            return Err(EngineError::rule_failure(
                "No ongoing Spirit Form in EncounterLedger",
            ));
        }
        if !actual_end || source.trim().is_empty() || source.len() > 1000 {
            let msg = "Confirm an actual form ending and its source; safe materialization/location consequences remain separate";
            return Err(if !actual_end {
                EngineError::missing_evidence(msg)
            } else {
                EngineError::invalid_input(msg)
            });
        }
        let has_mirror = d
            .class_play
            .spirit
            .spirit_forms
            .last()
            .is_some_and(|form| form.ended.is_none());
        if has_mirror {
            let mut state = d.class_play.clone();
            let now = state.scene.encounter.seconds;
            let form = state
                .spirit
                .spirit_forms
                .last_mut()
                .filter(|form| form.ended.is_none())
                .ok_or_else(|| EngineError::rule_failure("No ongoing Spirit Form"))?;
            form.ended = Some((now, source.trim().into()));
            let sequence = state.spirit.spirit_forms.len() as u64;
            archive_pending_checks(&mut state, sequence);
            let play = crate::feature_resolution::finish(state,true,vec!["Spirit Form ended; base subtype evidence is retained and no daily use is refunded. This does not move the creature out of solid terrain or settle materialization damage.".into()])?;
            return crate::spirit_shaman::ledger::finalize_spirit_play(self, d, staged, play);
        }
        if !crate::spirit_shaman::ledger::is_spirit_form_active(&staged, &self_actor) {
            return Err(EngineError::rule_failure("No ongoing Spirit Form"));
        }
        staged
            .cease_clock(
                &self_actor,
                crate::spirit_shaman::ledger::SPIRIT_FORM_CLOCK_ID,
            )
            .map_err(crate::primitives::ledger_error_to_engine_error)?;
        crate::spirit_shaman::ledger::remove_suppression_mask(
            &mut staged,
            &self_actor,
            crate::spirit_shaman::ledger::SPIRIT_FORM_SUPPRESSION_MASK_ID,
        );
        staged.relational_marks.retain(|k, _| {
            !(k.source == self_actor
                && k.kind == crate::spirit_shaman::ledger::SPIRIT_FORM_MARK_KIND)
        });
        let play = crate::feature_resolution::finish(
            d.class_play.clone(),
            true,
            vec!["Spirit Form ended in EncounterLedger; base subtype evidence is retained and no daily use is refunded.".into()],
        )?;
        crate::spirit_shaman::ledger::finalize_spirit_play(self, d, staged, play)
    }
}

struct SpiritFormTouchTerms {
    bonus: i32,
    ac: i32,
    power_penalty: i32,
}

struct SpiritFormTouchImpact<'a> {
    die: u32,
    bonus: i32,
    ac: i32,
    lucky: Option<&'a NativeLuckyAttack>,
    solid: Option<&'a LurkSolidStrike>,
    aligned: Option<&'a LurkAlignedAttack>,
}

fn validate_spirit_form_touch_augments(d: &CharacterDraft) -> EngineResult<()> {
    let state = &d.class_play;
    let ledger = &d.encounter_ledger;
    if crate::lurk_drain::stygian_active(state) {
        return Err(EngineError::not_implemented(
            "Stygian Weapon on Spirit Form touch requires dedicated impact integration",
        ));
    }
    if crate::lurk_drain::active(state, ledger) {
        return Err(EngineError::not_implemented("Power Drain on Spirit Form touch requires dedicated damage integration; resolve or end the pending augment first"));
    }
    if crate::rogue_strike::lurk_synaptic_active(state) {
        return Err(EngineError::not_implemented("Synaptic Disconnect on Spirit Form touch requires its own save integration; resolve or end the pending augment first"));
    }
    if crate::rogue_strike::lurk_stunning_active(state) {
        return Err(EngineError::not_implemented("Stunning Attack on Spirit Form touch requires its own Fortitude/stun integration; resolve or end the pending augment first"));
    }
    if crate::rogue_strike::lurk_unfocusing_active(state) {
        return Err(EngineError::not_implemented("Unfocusing Strike on Spirit Form touch requires its own Will/focus integration; resolve or end the pending augment first"));
    }
    if crate::rogue_strike::lurk_planar_active(state) {
        return Err(EngineError::not_implemented("Planar Attack on Spirit Form touch needs its own damage integration; resolve or end the pending augment first"));
    }
    if crate::rogue_strike::lurk_deceptive_active(state, ledger) {
        return Err(EngineError::not_implemented("Deceptive Strike on Spirit Form touch requires its own AC and precision integration; resolve or end the pending augment first"));
    }
    if crate::rogue_strike::lurk_ignore_concealment_active(state, ledger) {
        return Err(EngineError::not_implemented("Ignore Concealment on Spirit Form touch requires its own visual miss-chance integration; resolve or end the pending augment first"));
    }
    if crate::rogue_strike::lurk_sneak_undead_active(state, ledger)
        || crate::rogue_strike::lurk_sneak_constructs_active(state, ledger)
    {
        return Err(EngineError::not_implemented("Pending Lurk precision exceptions require ordinary melee weapon delivery; Spirit Form touch precision integration remains incomplete. Resolve or explicitly end the pending augment first"));
    }
    if crate::rogue_strike::mental_assault_active(state) {
        return Err(EngineError::not_implemented("Mental Assault on Spirit Form touch needs its own ability-damage integration; resolve or end the pending augment first"));
    }
    if crate::rogue_strike::extra_sneak_dice(state) > 0 {
        return Err(EngineError::not_implemented("Additional Sneak Attack on Spirit Form touch requires precision integration; resolve or end the pending augment first"));
    }
    if state
        .spirit
        .spirit_forms
        .last()
        .is_some_and(|form| form.inside_solid)
    {
        return Err(EngineError::rule_failure("Emerge before using this native Spirit Form touch; interior total-cover/concealment and readied-strike cover need their own delivery path"));
    }
    Ok(())
}

fn validate_spirit_form_touch_request(d: &CharacterDraft, r: &SpiritFormTouch) -> EngineResult<()> {
    crate::native_charge::require_attack_action(d)?;
    crate::monk_actions::require_action_available(d)?;
    crate::combat::require_attention(d)?;
    crate::combat::require_confused_spell_target(d, &r.target)?;
    let input_invalid = !(1..=20).contains(&r.attack_die)
        || r.concealment > 50
        || r.source.trim().is_empty()
        || r.source.len() > 1000;
    if !active(&d.class_play) || input_invalid {
        let msg = "Require active unsuppressed Spirit Form, a d20, concealment 0–50 and actual target/visibility evidence";
        return Err(if input_invalid {
            EngineError::invalid_input(msg)
        } else {
            EngineError::rule_failure(msg)
        });
    }
    let origin = d
        .class_play
        .scene
        .actors
        .get("self")
        .ok_or_else(|| EngineError::missing_evidence("Register the shaman"))?;
    let target = d
        .class_play
        .scene
        .actors
        .get(&r.target)
        .ok_or_else(|| EngineError::missing_evidence("Register the actual target"))?;
    if r.target == "self"
        || origin.dead
        || origin.unconscious
        || target.dead
        || target.body == TargetBody::Object
        || incorporeal(&d.class_play, &r.target)
        || ["paralyzed", "panicked", "fascinated"]
            .iter()
            .any(|name| crate::combat::condition(&d.class_play, "self", name))
        || crate::targeting::distance(origin, target) > origin.touch_reach_feet
        || !matches!(target.path, TargetPath::Clear | TargetPath::Obscured)
    {
        return Err(EngineError::rule_failure("Use a capable shaman and a surviving corporeal creature in touch reach with line of effect; object and incorporeal targets need separate source rules"));
    }
    crate::monk_actions::require_same_plane(&d.class_play, "self", &r.target)?;
    crate::necromancy::require_actor(&d.class_play, &r.target)?;
    Ok(())
}
