//! Mounted Combat: SRD Feats. Incoming hits are explicit external combat facts;
//! their damage still uses native dice validation, DR and encounter HP transitions.
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{combat::WeaponTrait, tactics::*};
pub(crate) fn require_resolved_weapon_miss_chance(hit: &IncomingWeaponHit) -> Result<(), String> {
    if !hit.ki_dodge_checked
        && (hit.ninja_invisibility
            || hit.ninja_ki_miss_chance > 0
            || hit.entropic_ward
            || hit.hexblade_unluck)
    {
        return Err("Resolve the captured weapon miss chance before confirming contact or committing damage-dependent protection".into());
    }
    Ok(())
}
#[derive(Debug, Clone)]
pub struct IncomingWeaponHitRequest<'a> {
    pub id: &'a str,
    pub attacker: &'a str,
    pub target: &'a str,
    pub attack_total: i32,
    pub source: PhysicalWeaponSource,
    pub traits: Vec<WeaponTrait>,
}

struct WeaponMitigationInput<'a> {
    d: &'a CharacterDraft,
    hit_id: &'a str,
    hit: &'a IncomingWeaponHit,
    request: &'a IncomingWeaponDamage,
    amount: i64,
}

struct WeaponDamageApplication<'a> {
    d: &'a CharacterDraft,
    hit_id: &'a str,
    hit: &'a IncomingWeaponHit,
    request: &'a IncomingWeaponDamage,
    amount: i64,
    absorbed: i64,
}

struct WeaponHitFinalize<'a> {
    d: &'a CharacterDraft,
    hit_id: &'a str,
    hit: &'a IncomingWeaponHit,
    amount: i64,
    damage_event_start: usize,
}

fn try_resolve_prevented_weapon_hit(
    d: &CharacterDraft,
    hit_id: &str,
    hit: &IncomingWeaponHit,
) -> EngineResult<Option<PlayResult>> {
    if hit.cancelled {
        let mut state = d.class_play.clone();
        let mut facts = vec!["The hit was cancelled; no weapon damage can be applied.".into()];
        if state.psionics.time_mantle_damage.contains_key(hit_id) {
            crate::time_mantle::capture(d, &mut state, hit_id, 0, 0, None, &mut facts)
                .map_err(EngineError::from_legacy)?;
        }
        let now = state.scene.encounter.seconds;
        let recorded = state
            .combat
            .tactics
            .incoming_weapon_hits
            .get_mut(hit_id)
            .ok_or_else(|| EngineError::rule_failure("Hit unavailable"))?;
        recorded.resolved_damage = Some(0);
        recorded.resolved_at = Some(now);
        recorded.energy_shield = None;
        crate::loyal_death::close_untriggered_weapon(
            &mut state,
            hit_id,
            "Incoming hit was cancelled before damage",
            &mut facts,
        );
        return crate::feature_resolution::finish(state, false, facts)
            .map(Some)
            .map_err(EngineError::from_legacy);
    }
    require_resolved_weapon_miss_chance(hit).map_err(EngineError::from_legacy)?;
    if let Some(defense) = &hit.spirit_form_defense {
        if !defense.resolved {
            return Err(EngineError::rule_failure("Resolve this hit's captured Spirit Form nonmagical immunity / independent damage-ignore first"));
        }
        if defense.immune || defense.ignored {
            let mut state = d.class_play.clone();
            if state.psionics.time_mantle_damage.contains_key(hit_id) {
                crate::time_mantle::capture(d, &mut state, hit_id, 0, 0, None, &mut Vec::new())
                    .map_err(EngineError::from_legacy)?;
            }
            let recorded = state
                .combat
                .tactics
                .incoming_weapon_hits
                .get_mut(hit_id)
                .ok_or_else(|| EngineError::rule_failure("Hit disappeared"))?;
            recorded.resolved_damage = Some(0);
            recorded.resolved_at = Some(state.scene.encounter.seconds);
            if defense.immune {
                if let Some(shield) = recorded.energy_shield.as_mut() {
                    shield.resolved = true;
                }
            }
            let mut facts = vec![format!(
                "Spirit Form: incoming weapon damage is zero (nonmagical immunity {}, incorporeal damage-ignore {}). The hit is not rewritten as a concealment miss; no DR, injury, HP loss or intercepted damage is applied.",
                defense.immune, defense.ignored
            )];
            crate::loyal_death::close_untriggered_weapon(
                &mut state,
                hit_id,
                "Captured Spirit Form prevented the weapon damage",
                &mut facts,
            );
            return crate::feature_resolution::finish(state, false, facts)
                .map(Some)
                .map_err(EngineError::from_legacy);
        }
    } else if hit.target == "self"
        && hit.registered_seconds.is_none()
        && crate::spirit_form::active(&d.class_play)
    {
        return Err(EngineError::missing_evidence("Legacy hit has no captured impact time/form defense; reconcile its actual event before damage instead of borrowing the present form"));
    }
    Ok(None)
}

fn compute_raw_weapon_damage(
    d: &CharacterDraft,
    hit_id: &str,
    hit: &IncomingWeaponHit,
    r: &IncomingWeaponDamage,
    facts: &mut Vec<String>,
) -> EngineResult<i64> {
    let count = i64::from(r.dice_count);
    let sides = i64::from(r.die_sides);
    if !(1..=100).contains(&r.dice_count)
        || !(2..=100).contains(&r.die_sides)
        || !(count..=count * sides).contains(&r.dice_total)
        || !(-10000..=10000).contains(&r.flat_bonus)
    {
        return Err(EngineError::invalid_input("Supply valid full weapon damage dice and flat bonus, including any confirmed critical contributions"));
    }
    if r.precision.len() > 3 {
        return Err(EngineError::invalid_input(
            "Supply at most one component per supported precision damage kind",
        ));
    }
    let mut precision = 0i64;
    let mut kinds = std::collections::BTreeSet::new();
    for component in &r.precision {
        if !kinds.insert(format!("{:?}", component.kind)) {
            return Err(EngineError::invalid_input(
                "Duplicate incoming precision damage kind",
            ));
        }
        if component.kind == PrecisionDamageKind::FavoredEnemy && component.dice_count != 0 {
            return Err(EngineError::invalid_input("Favored Enemy uses a flat bonus, including any already-confirmed critical contribution"));
        }
        let count = i64::from(component.dice_count);
        let sides = i64::from(component.die_sides);
        if component.dice_count > 100
            || component.flat_bonus < 0
            || component.flat_bonus > 10000
            || if component.dice_count == 0 {
                component.dice_total != 0
            } else {
                !(2..=100).contains(&component.die_sides)
                    || !(count..=count * sides).contains(&component.dice_total)
            }
        {
            return Err(EngineError::invalid_input(
                "Supply valid separate precision dice and nonnegative flat bonus",
            ));
        }
        let target = d
            .class_play
            .scene
            .actors
            .get(&hit.target)
            .ok_or_else(|| EngineError::missing_evidence("Damage target unavailable"))?;
        let incorporeal = hit.spirit_form_defense.is_some()
            || crate::spirit_form::incorporeal(&d.class_play, &hit.target);
        let precision_immune = !target.living()
            || crate::combat::immune(
                &d.class_play,
                &hit.target,
                pcgen_core::class_play::BodyImmunity::CriticalHits,
            )
            || crate::combat::immune(
                &d.class_play,
                &hit.target,
                pcgen_core::class_play::BodyImmunity::PrecisionDamage,
            )
            || incorporeal;
        let blocked = match component.kind {
            PrecisionDamageKind::FavoredEnemy => hit.ninja_unseen || incorporeal,
            PrecisionDamageKind::SneakAttack | PrecisionDamageKind::SuddenStrike => {
                hit.ninja_concealed || precision_immune
            }
        };
        let amount = if blocked {
            0
        } else {
            component.dice_total + i64::from(component.flat_bonus)
        };
        precision = precision
            .checked_add(amount)
            .ok_or_else(|| EngineError::overflow("Precision damage overflow"))?;
        facts.push(format!(
            "{:?}: separately supplied extra damage {amount}; blocked by recorded visibility/concealment or target immunity {blocked}. Sneak Attack/Sudden Strike dice do not multiply on criticals; Favored Enemy flat input includes any confirmed critical contribution. Other feature qualifications must already be established.",
            component.kind
        ));
    }
    let aura_adjustment = if let Some(record) =
        d.class_play.psionics.divine_mind_ally_attacks.get(hit_id)
    {
        if !record.hit
            || record.attacker != hit.attacker
            || record.target != hit.target
            || hit.registered_seconds != Some(record.seconds)
        {
            return Err(EngineError::rule_failure(
                "Ally aura attack provenance no longer matches this weapon hit",
            ));
        }
        facts.push(format!(
            "Divine Mind ally attack: frozen morale damage adjustment {}, including recorded critical multiplier {}; applied once before DR, without recalculating later aura positions.",
            record.damage_adjustment, record.critical_multiplier
        ));
        i64::from(record.damage_adjustment)
    } else {
        0
    };
    Ok((r.dice_total + i64::from(r.flat_bonus) + precision + aura_adjustment).max(1))
}

impl Engine {
    /// Record an existing riding relationship, not a free mount/dismount action.
    pub fn record_riding_mount(
        &self,
        d: &CharacterDraft,
        mount: Option<&str>,
    ) -> Result<PlayResult, String> {
        if let Some(target) = mount {
            let rider = d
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
                .ok_or("Unknown mount")?;
            if target == "self"
                || rider.dead
                || rider.unconscious
                || actor.dead
                || actor.unconscious
                || !actor.willing()
            {
                return Err(
                    "A conscious rider and a separate, willing, conscious mount are required"
                        .into(),
                );
            }
            crate::monk_actions::require_same_plane(&d.class_play, "self", target)?;
            if rider.x < actor.x
                || rider.y < actor.y
                || i64::from(rider.x) >= i64::from(actor.x) + i64::from(actor.space)
                || i64::from(rider.y) >= i64::from(actor.y) + i64::from(actor.space)
            {
                return Err("Record the rider within the mount's occupied space before binding the relationship".into());
            }
        }
        let mut state = d.class_play.clone();
        state.combat.tactics.riding_mount = mount.map(str::to_string);
        crate::feature_resolution::finish(state,true,vec![format!("Riding relationship recorded: {}. Mounting/dismounting action costs are adjudicated separately.",mount.unwrap_or("none"))])
    }

    pub fn record_incoming_weapon_hit(
        &self,
        d: &CharacterDraft,
        req: IncomingWeaponHitRequest<'_>,
    ) -> Result<PlayResult, String> {
        let IncomingWeaponHitRequest {
            id,
            attacker,
            target,
            attack_total,
            source,
            traits,
        } = req;
        if id.trim().is_empty()
            || id.len() > 200
            || d.class_play
                .combat
                .tactics
                .incoming_weapon_hits
                .contains_key(id)
            || d.class_play
                .martial_stealth
                .trap_weapon_attacks
                .contains_key(id)
            || d.class_play.combat.tactics.deflected_attacks.contains(id)
            || attacker == target
            || !d.class_play.scene.actors.contains_key(attacker)
            || !d.class_play.scene.actors.contains_key(target)
            || !(-1000..=1000).contains(&attack_total)
        {
            return Err("Record a unique confirmed weapon-hit ID, separate registered actors and a bounded attack total".into());
        }
        crate::monk_actions::require_same_plane(&d.class_play, attacker, target)?;
        if !traits.iter().any(|kind| {
            matches!(
                kind,
                WeaponTrait::Bludgeoning | WeaponTrait::Piercing | WeaponTrait::Slashing
            )
        }) {
            return Err("Record at least one physical weapon damage type".into());
        }
        let mut traits = traits;
        for aura_trait in crate::divine_mind::weapon_aura_traits(d, attacker) {
            if !traits.contains(&aura_trait) {
                traits.push(aura_trait);
            }
        }
        let mut state = d.class_play.clone();
        let elements_aura = crate::mantle_elements_aura::capture(d, attacker, target)?;
        crate::combat::note_confusion_attack(d, &mut state, attacker, target);
        state.combat.tactics.incoming_weapon_hits.insert(
            id.into(),
            IncomingWeaponHit {
                attack_ward_sources: crate::attack_wards::source_ids(
                    d,
                    target,
                    source == PhysicalWeaponSource::Ranged,
                ),
                elements_aura,
                registered_seconds: Some(state.scene.encounter.seconds),
                spirit_form_defense: if target == "self"
                    && crate::spirit_form::active(&d.class_play)
                {
                    Some(pcgen_core::spirit_shaman::SpiritFormWeaponDefense {
                        seconds: state.scene.encounter.seconds,
                        source_incorporeal: crate::spirit_form::incorporeal(
                            &d.class_play,
                            attacker,
                        ),
                        weakened: crate::spirit_shaman::weakened(&d.class_play, target),
                        resolved: false,
                        immune: false,
                        ignored: false,
                        ghost_touch: None,
                        die: None,
                        source: String::new(),
                    })
                } else {
                    None
                },
                hexblade_unluck: crate::attack_wards::active(
                    d,
                    target,
                    pcgen_core::combat::AttackWardKind::AuraOfUnluck,
                ),
                energy_shield: if source == PhysicalWeaponSource::Melee {
                    let amount = 2 * crate::dragon_aura::bonus(
                        self.pack(),
                        d,
                        target,
                        pcgen_core::dragon_aura::DraconicAura::EnergyShield,
                    );
                    crate::dragon_aura::energy(self.pack(), d)
                        .filter(|_| amount > 0)
                        .map(|energy| pcgen_core::dragon_aura::EnergyShieldHit {
                            energy,
                            damage: amount,
                            resolved: false,
                        })
                } else {
                    None
                },
                entropic_ward: source == PhysicalWeaponSource::Ranged
                    && crate::attack_wards::active(
                        d,
                        target,
                        pcgen_core::combat::AttackWardKind::EntropicShield,
                    ),
                resolved_at: None,
                ninja_unseen: false,
                ninja_concealed: false,
                ninja_invisibility: target == "self"
                    && crate::ninja_ghost::invisible(&d.class_play),
                ninja_ki_miss_chance: if target == "self"
                    && !d.class_play.combat.tactics.ninja_ki_suppressed
                {
                    d.class_play
                        .combat
                        .tactics
                        .ninja_ki_dodge
                        .as_ref()
                        .filter(|effect| effect.expires > d.class_play.scene.encounter.seconds)
                        .map_or(0, |effect| effect.miss_chance)
                } else {
                    0
                },
                ki_dodge_checked: false,
                attacker: attacker.into(),
                target: target.into(),
                attack_total,
                source,
                traits,
                cancelled: false,
                mounted_combat_attempted: false,
                shield_ally_absorption: None,
                resolved_damage: None,
            },
        );
        crate::feature_resolution::finish(state,true,vec![format!("Confirmed weapon hit {id} recorded before damage. Resolve eligible reactions before applying damage.")])
    }

    pub fn mounted_combat_reaction(
        &self,
        d: &CharacterDraft,
        hit_id: &str,
        ride_die: u32,
    ) -> Result<PlayResult, String> {
        let hit = d
            .class_play
            .combat
            .tactics
            .incoming_weapon_hits
            .get(hit_id)
            .ok_or("Unknown incoming hit")?;
        if hit.resolved_damage.is_some() || hit.cancelled || hit.mounted_combat_attempted {
            return Err("This hit is resolved, cancelled or already checked".into());
        }
        require_resolved_weapon_miss_chance(hit)?;
        if d.class_play.combat.tactics.riding_mount.as_deref() != Some(hit.target.as_str()) {
            return Err("This hit must target the mount currently being ridden".into());
        }
        let rider = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        let mount = d
            .class_play
            .scene
            .actors
            .get(&hit.target)
            .ok_or("Mount unavailable")?;
        crate::monk_actions::require_same_plane(&d.class_play, "self", &hit.target)?;
        if rider.x < mount.x
            || rider.y < mount.y
            || i64::from(rider.x) >= i64::from(mount.x) + i64::from(mount.space)
            || i64::from(rider.y) >= i64::from(mount.y) + i64::from(mount.space)
        {
            return Err(
                "Rider and mount positions no longer establish the recorded riding relationship"
                    .into(),
            );
        }
        if rider.dead
            || rider.unconscious
            || mount.dead
            || mount.unconscious
            || ["stunned", "paralyzed", "fascinated"]
                .iter()
                .any(|condition| crate::combat::condition(&d.class_play, "self", condition))
        {
            return Err("The rider cannot make this mounted reaction".into());
        }
        if d.class_play.combat.mounted_combat_used_turn.is_some()
            && d.class_play.combat.tactics.reactive_actions.is_none()
        {
            return Err(
                "Restore actual turn tracking before another turn-bound Mounted Combat attempt"
                    .into(),
            );
        }
        let tracked_turn = d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .map(|turn| turn.turn);
        let used_this_round = if let Some(turn) = tracked_turn {
            d.class_play.combat.mounted_combat_used_turn == Some(turn)
                || d.class_play.combat.mounted_combat_used_turn.is_none()
                    && d.class_play.combat.tactics.mounted_combat_next_use
                        > d.class_play.scene.encounter.seconds
        } else {
            d.class_play.combat.tactics.mounted_combat_next_use
                > d.class_play.scene.encounter.seconds
        };
        if used_this_round {
            return Err("Mounted Combat has already been attempted this actual round; advancing seconds does not refresh it".into());
        }
        let definition = self
            .pack()
            .skills
            .values()
            .find(|skill| skill.name.eq_ignore_ascii_case("Ride"))
            .ok_or("Ride skill unavailable")?;
        if !d.skills.iter().any(|(name, ranks)| {
            *ranks >= 1.0
                && (name.eq_ignore_ascii_case(&definition.name)
                    || name.eq_ignore_ascii_case(&definition.id))
        }) {
            return Err("Mounted Combat requires at least one Ride rank".into());
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        if !snapshot
            .active_abilities
            .iter()
            .any(|key| key.eq_ignore_ascii_case("mounted_combat"))
        {
            return Err("Mounted Combat is not active".into());
        }
        let total = self.skill_check_total(d, "Ride", Some(ride_die), true)?;
        let negated = total > i64::from(hit.attack_total);
        let mut state = d.class_play.clone();
        state.combat.tactics.mounted_combat_next_use = state
            .scene
            .encounter
            .seconds
            .checked_add(6)
            .ok_or("Time overflow")?;
        state.combat.mounted_combat_used_turn = tracked_turn;
        let recorded = state
            .combat
            .tactics
            .incoming_weapon_hits
            .get_mut(hit_id)
            .ok_or("Hit unavailable")?;
        recorded.mounted_combat_attempted = true;
        recorded.cancelled = negated;
        crate::feature_resolution::finish(state,negated,vec![format!("Mounted Combat Ride {total} vs attack total {}; hit negated {negated}. Equality does not negate the hit; one round's attempt spent.",hit.attack_total)])
    }

    fn apply_physical_dr_and_shield_ally(
        &self,
        d: &CharacterDraft,
        hit: &IncomingWeaponHit,
        raw: i64,
        facts: &mut Vec<String>,
    ) -> EngineResult<(i64, i64)> {
        let traits = hit.traits.iter().copied().collect();
        let mut reductions = self
            .encounter_physical_reductions(d, &hit.target)
            .map_err(EngineError::from_legacy)?;
        crate::mantle_elements_aura::apply(
            hit.elements_aura.as_ref(),
            &hit.target,
            &mut reductions,
            facts,
        )
        .map_err(EngineError::from_legacy)?;
        let Some(absorption) = &hit.shield_ally_absorption else {
            return Ok((
                crate::combat::physical_after_dr(&reductions, &traits, raw, facts),
                0,
            ));
        };
        let basis = match absorption.mitigation {
            ShieldAllyMitigation::AfterAllyDr => {
                crate::combat::physical_after_dr(&reductions, &traits, raw, facts)
            }
            ShieldAllyMitigation::BeforeRecipientDr => raw,
        };
        let knight = match absorption.share {
            ShieldAllyShare::Half => basis / 2,
            ShieldAllyShare::All => basis,
        };
        let ally = basis - knight;
        match absorption.mitigation {
            ShieldAllyMitigation::AfterAllyDr => Ok((ally, knight)),
            ShieldAllyMitigation::BeforeRecipientDr => {
                let mut knight_reductions = self
                    .encounter_physical_reductions(d, "self")
                    .map_err(EngineError::from_legacy)?;
                crate::mantle_elements_aura::apply(
                    absorption.elements_aura.as_ref(),
                    "self",
                    &mut knight_reductions,
                    facts,
                )
                .map_err(EngineError::from_legacy)?;
                Ok((
                    crate::combat::physical_after_dr(&reductions, &traits, ally, facts),
                    crate::combat::physical_after_dr(&knight_reductions, &traits, knight, facts),
                ))
            }
        }
    }

    fn apply_energy_aura_and_defensive_roll(
        &self,
        input: &WeaponMitigationInput<'_>,
        state: &mut pcgen_core::class_play::ClassPlay,
        facts: &mut Vec<String>,
    ) -> EngineResult<i64> {
        let d = input.d;
        let hit = input.hit;
        let r = input.request;
        let energy = d
            .class_play
            .psionics
            .divine_mind_ally_attacks
            .get(input.hit_id)
            .and_then(|record| record.energy);
        let amount = if let Some((energy, extra)) = energy {
            if !(1..=5).contains(&extra) {
                return Err(EngineError::rule_failure(
                    "Invalid frozen Energy aura packet; reconcile the originating attack",
                ));
            }
            if hit.shield_ally_absorption.is_some() {
                return Err(EngineError::needs_ruling("Energy aura packets with Shield Ally require separate physical/energy splitting before recipient defenses"));
            }
            let protections = self
                .encounter_protections(d, &hit.target)
                .map_err(EngineError::from_legacy)?;
            let extra = crate::encounter_health::energy_after_resistance(
                &protections,
                energy,
                extra,
                facts,
            );
            facts.push(format!(
                "Frozen Energy aura {energy:?}: after-resistance packet {extra}, without physical DR or critical multiplication. Entered weapon dice/flat damage must exclude this separately resolved packet."
            ));
            input.amount.checked_add(extra).ok_or_else(|| {
                EngineError::overflow("Combined incoming weapon and Energy aura damage overflow")
            })?
        } else {
            input.amount
        };
        let amount = if let Some(reaction) = &r.defensive_roll {
            if hit.target != "self" || hit.shield_ally_absorption.is_some() {
                return Err(EngineError::rule_failure("Integrated Defensive Roll applies only to a direct hit on self, without Shield Ally splitting"));
            }
            self.defensive_roll_damage(
                d,
                &pcgen_core::rogue::DefensiveRollRequest {
                    damage: amount,
                    source: pcgen_core::rogue::IncomingDamageSource::WeaponOrBlow,
                    aware: reaction.aware,
                    denied_dexterity: reaction.denied_dexterity
                        || hit.ninja_unseen
                            && !self
                                .evaluate(d)
                                .uncanny_dodge
                                .as_ref()
                                .is_some_and(|feature| feature.uncanny_dodge),
                    reflex_roll: reaction.reflex_roll,
                    massive_damage_roll: r.massive_roll,
                },
                state,
                facts,
            )
            .map_err(EngineError::from_legacy)?
            .0
        } else {
            amount
        };
        for roll in [r.massive_roll, r.shield_ally_massive_roll]
            .into_iter()
            .flatten()
        {
            if !(1..=20).contains(&roll) {
                return Err(EngineError::invalid_input(
                    "Massive-damage dice must be d20 results",
                ));
            }
        }
        Ok(amount)
    }

    fn apply_resolved_weapon_damage(
        &self,
        input: &WeaponDamageApplication<'_>,
        state: &mut pcgen_core::class_play::ClassPlay,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        let d = input.d;
        let hit_id = input.hit_id;
        let hit = input.hit;
        let r = input.request;
        let amount = input.amount;
        let absorbed = input.absorbed;
        if amount > 0 {
            let fortitude = self
                .effective_save_bonus(d, &hit.target, pcgen_core::magic::SaveKind::Fortitude)
                .map_err(EngineError::from_legacy)?;
            let delayed = hit.target == "self"
                && crate::time_mantle::capture(
                    d,
                    state,
                    hit_id,
                    amount,
                    fortitude,
                    r.massive_roll,
                    facts,
                )
                .map_err(EngineError::from_legacy)?;
            if !delayed {
                if hit.target == "self" {
                    crate::loyal_death::trigger(self, d, state, hit_id, amount, facts)
                        .map_err(EngineError::from_legacy)?;
                }
                let knight_hp = if hit.target == "self" {
                    let hp = state
                        .scene
                        .health
                        .get("self")
                        .ok_or_else(|| EngineError::missing_evidence("Self HP missing"))?;
                    Some((
                        hp.current,
                        hp.current
                            .checked_sub(amount - hp.temporary.min(amount))
                            .ok_or_else(|| EngineError::overflow("Knight defeat HP overflow"))?,
                    ))
                } else {
                    None
                };
                crate::encounter_health::apply_damage(
                    self,
                    d,
                    state,
                    crate::encounter_health::DamagePacket {
                        target: &hit.target,
                        damage: amount,
                        massive: r.massive_roll,
                        fort: fortitude,
                    },
                    facts,
                )
                .map_err(EngineError::from_legacy)?;
                if let Some((before, after)) = knight_hp {
                    crate::tactical_features::record_native_knight_defeat(
                        d,
                        state,
                        crate::tactical_features::NativeKnightDefeat {
                            attacker: &hit.attacker,
                            original_target: &hit.target,
                            event: &format!("weapon:{hit_id}"),
                            before,
                            after,
                        },
                        facts,
                    )
                    .map_err(EngineError::from_legacy)?;
                }
            }
        }
        if amount == 0 && state.psionics.time_mantle_damage.contains_key(hit_id) {
            crate::time_mantle::capture(d, state, hit_id, 0, 0, None, facts)
                .map_err(EngineError::from_legacy)?;
        }
        if absorbed > 0 {
            let fortitude = self
                .effective_save_bonus(d, "self", pcgen_core::magic::SaveKind::Fortitude)
                .map_err(EngineError::from_legacy)?;
            crate::loyal_death::trigger_shield_ally(self, d, state, hit_id, absorbed, facts)
                .map_err(EngineError::from_legacy)?;
            let hp = state
                .scene
                .health
                .get("self")
                .ok_or_else(|| EngineError::missing_evidence("Shield Ally self HP missing"))?;
            let before = hp.current;
            let after = before
                .checked_sub(absorbed - hp.temporary.min(absorbed))
                .ok_or_else(|| EngineError::overflow("Shield Ally defeat HP overflow"))?;
            crate::encounter_health::apply_damage(
                self,
                d,
                state,
                crate::encounter_health::DamagePacket {
                    target: "self",
                    damage: absorbed,
                    massive: r.shield_ally_massive_roll,
                    fort: fortitude,
                },
                facts,
            )
            .map_err(EngineError::from_legacy)?;
            crate::tactical_features::record_native_knight_defeat(
                d,
                state,
                crate::tactical_features::NativeKnightDefeat {
                    attacker: &hit.attacker,
                    original_target: &hit.target,
                    event: &format!("shield-ally:{hit_id}:self"),
                    before,
                    after,
                },
                facts,
            )
            .map_err(EngineError::from_legacy)?;
        }
        if hit.shield_ally_absorption.is_some() {
            facts.push(format!(
                "Shield Ally: {amount} damage to ally; {absorbed} damage to knight. Odd half-damage remainder stays with the ally."
            ));
        }
        Ok(())
    }

    fn finalize_resolved_weapon_hit(
        &self,
        input: &WeaponHitFinalize<'_>,
        mut state: pcgen_core::class_play::ClassPlay,
        mut facts: Vec<String>,
    ) -> EngineResult<PlayResult> {
        let hit_id = input.hit_id;
        let hit = input.hit;
        let amount = input.amount;
        state
            .combat
            .tactics
            .incoming_weapon_hits
            .get_mut(hit_id)
            .ok_or_else(|| EngineError::rule_failure("Hit unavailable"))?
            .resolved_damage = Some(amount);
        for event in state
            .combat
            .native_damage_events
            .iter_mut()
            .skip(input.damage_event_start)
        {
            event.source_hit = Some(hit_id.into());
            event.source = format!("Resolved incoming weapon hit {hit_id}");
        }
        state
            .combat
            .tactics
            .incoming_weapon_hits
            .get_mut(hit_id)
            .ok_or_else(|| EngineError::rule_failure("Hit unavailable"))?
            .resolved_at = Some(state.scene.encounter.seconds);
        crate::pain_mantle::reflect(self, input.d, &mut state, hit_id, amount, &mut facts)
            .map_err(EngineError::from_legacy)?;
        state.combat.tactics.last_other_melee_damage = if amount > 0
            && !state.psionics.time_mantle_damage.contains_key(hit_id)
            && hit.source == PhysicalWeaponSource::Melee
            && hit.attacker != "self"
        {
            Some(hit_id.into())
        } else {
            None
        };
        facts.push(format!(
            "Incoming weapon hit {hit_id}: {amount} damage resolved once."
        ));
        crate::loyal_death::close_untriggered_weapon(
            &mut state,
            hit_id,
            "Original weapon/absorbed packet completed without triggering this declaration",
            &mut facts,
        );
        crate::feature_resolution::finish(state, true, facts).map_err(EngineError::from_legacy)
    }

    pub fn resolve_incoming_weapon_damage_checked(
        &self,
        d: &CharacterDraft,
        hit_id: &str,
        r: &IncomingWeaponDamage,
    ) -> EngineResult<PlayResult> {
        let hit = d
            .class_play
            .combat
            .tactics
            .incoming_weapon_hits
            .get(hit_id)
            .ok_or_else(|| EngineError::invalid_input("Unknown incoming weapon hit"))?;
        if hit.resolved_damage.is_some() {
            return Err(EngineError::rule_failure(
                "This hit's damage has already been resolved",
            ));
        }
        if let Some(early) = try_resolve_prevented_weapon_hit(d, hit_id, hit)? {
            return Ok(early);
        }
        let mut facts = vec![];
        let raw = compute_raw_weapon_damage(d, hit_id, hit, r, &mut facts)?;
        let (amount, absorbed) = self.apply_physical_dr_and_shield_ally(d, hit, raw, &mut facts)?;
        let mut state = d.class_play.clone();
        let amount = self.apply_energy_aura_and_defensive_roll(
            &WeaponMitigationInput {
                d,
                hit_id,
                hit,
                request: r,
                amount,
            },
            &mut state,
            &mut facts,
        )?;
        let damage_event_start = state.combat.native_damage_events.len();
        self.apply_resolved_weapon_damage(
            &WeaponDamageApplication {
                d,
                hit_id,
                hit,
                request: r,
                amount,
                absorbed,
            },
            &mut state,
            &mut facts,
        )?;
        self.finalize_resolved_weapon_hit(
            &WeaponHitFinalize {
                d,
                hit_id,
                hit,
                amount,
                damage_event_start,
            },
            state,
            facts,
        )
    }

    pub fn resolve_incoming_weapon_damage(
        &self,
        d: &CharacterDraft,
        hit_id: &str,
        r: &IncomingWeaponDamage,
    ) -> Result<PlayResult, String> {
        self.resolve_incoming_weapon_damage_checked(d, hit_id, r)
            .map_err(Into::into)
    }
}
