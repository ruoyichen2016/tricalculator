//! CAd p.17: one native SLA use, one-minute energy/owner lockout, no spell slot.
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{
    class_play::{ClassPlay, EffectOrigin, SceneActor},
    magic::SpellCastingTime,
    spelltheft::{SpellLikeSource, StolenSpellLike},
};

#[derive(Debug, Clone, Copy)]
pub struct StolenSpellLikeUse<'a> {
    pub id: &'a str,
    pub action_available: bool,
    pub suppressed: bool,
    pub defensive_die: Option<u32>,
    pub injuries: &'a [pcgen_core::spelltheft::SpellLikeActivationInjury],
    pub environment: &'a [pcgen_core::spelltheft::SpellLikeEnvironmentCheck],
}

struct SpellLikeTransfer<'a> {
    target: &'a str,
    requested: &'a str,
    random_roll: Option<u32>,
    standard_available: bool,
    hostile: bool,
    consume: Option<&'a pcgen_core::spelltheft::SpelleaterConsumption>,
}

struct ActivatedStolenSla<'a> {
    id: &'a str,
    stored: &'a StolenSpellLike,
    base_caster_level: i32,
    caster_level: i32,
    damage: Option<&'a crate::class_actions::DamageResolution>,
}

fn validate_sla_transfer_actors<'a>(
    d: &'a CharacterDraft,
    target: &str,
    hostile: bool,
) -> EngineResult<&'a SceneActor> {
    let thief = d
        .class_play
        .scene
        .actors
        .get("self")
        .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
    let actor = d
        .class_play
        .scene
        .actors
        .get(target)
        .ok_or_else(|| EngineError::missing_evidence("Register target"))?;
    if target == "self"
        || !hostile && !actor.willing()
        || actor.dead
        || thief.dead
        || thief.unconscious
        || crate::bard::fascinated(d, "self")
        || crate::combat::condition(&d.class_play, "self", "paralyzed")
        || !hostile && crate::targeting::distance(thief, actor) > thief.touch_reach_feet
        || !matches!(
            actor.path,
            pcgen_core::class_play::TargetPath::Clear
                | pcgen_core::class_play::TargetPath::Obscured
        )
    {
        return Err(EngineError::rule_failure(
            "Require an accessible owner while able to act; willing use requires touch",
        ));
    }
    if !hostile {
        crate::monk_actions::require_same_plane(&d.class_play, "self", target)?;
    }
    Ok(actor)
}

fn spend_stolen_sla_action(
    state: &mut ClassPlay,
    ledger: &pcgen_core::encounter_ledger::EncounterLedger,
    action: &SpellCastingTime,
) -> EngineResult<()> {
    match action {
        SpellCastingTime::Swift => crate::reactive_actions::spend_swift(state, ledger),
        SpellCastingTime::Immediate => crate::reactive_actions::spend_immediate(state, ledger),
        SpellCastingTime::FullRound => {
            crate::reactive_actions::spend_full_round_action(state, ledger)
        }
        SpellCastingTime::Standard => crate::reactive_actions::spend_standard_action(state, ledger),
        SpellCastingTime::Longer => Err(EngineError::not_implemented(
            "Longer SLA activation needs an uninterrupted workflow",
        )),
    }
}

impl Engine {
    pub fn consume_source_spell_like(
        &self,
        d: &CharacterDraft,
        target: &str,
        id: &str,
        attempt: &str,
        committed: bool,
    ) -> EngineResult<PlayResult> {
        crate::rogue_strike::require_synaptic_access(d, target)?;
        let original = d
            .class_play
            .combat
            .tactics
            .spell_like_sources
            .get(target)
            .and_then(|abilities| abilities.get(id))
            .ok_or_else(|| EngineError::invalid_input("Unknown source SLA"))?;
        let effective_cl = crate::spellthief::hampered_caster_level(
            &d.class_play,
            target,
            i32::try_from(original.caster_level)
                .map_err(|_| EngineError::overflow("SLA caster level overflow"))?,
        )?;
        if !committed
            || attempt.trim().is_empty()
            || attempt.len() > 200
            || d.class_play
                .combat
                .tactics
                .source_sla_attempts
                .contains(attempt)
        {
            return Err(EngineError::invalid_input(
                "Supply a unique committed source SLA attempt identity",
            ));
        }
        if d.class_play
            .combat
            .tactics
            .stolen_spell_like
            .values()
            .any(|stolen| {
                stolen.owner == target
                    && stolen.ability_id == id
                    && stolen.expires > d.class_play.scene.encounter.seconds
            })
        {
            return Err(EngineError::rule_failure(
                "This source SLA is temporarily unavailable while its stolen use remains held",
            ));
        }
        let mut state = d.class_play.clone();
        let ability = state
            .combat
            .tactics
            .spell_like_sources
            .get_mut(target)
            .and_then(|abilities| abilities.get_mut(id))
            .ok_or_else(|| EngineError::invalid_input("Unknown source SLA"))?;
        if !ability.currently_available {
            return Err(EngineError::rule_failure(
                "The source cannot currently use this ability",
            ));
        }
        if let Some(uses) = ability.remaining.as_mut() {
            *uses = uses
                .checked_sub(1)
                .ok_or_else(|| EngineError::rule_failure("No source SLA uses remain"))?;
        }
        let mut facts = Vec::new();
        let aura_passed = self.consume_corruption_aura_check(
            d,
            &mut state,
            crate::corruption_aura::CorruptionCheckInput {
                actor: target,
                attempt,
                resource: id,
                kind: pcgen_core::corruption_aura::CorruptionCastingKind::SpellLike,
            },
            &mut facts,
        )?;
        let owner = state
            .scene
            .actors
            .get(target)
            .ok_or_else(|| EngineError::missing_evidence("Register the original SLA owner"))?;
        let creature_type = owner.creature_type.clone();
        let incorporeal = crate::spirit_form::incorporeal(&state, target);
        let spirit = self.spirit_shaman_target_eligibility(d, target, None).ok();
        let plane = crate::monk_actions::actor_plane(&state, target);
        let mut source_context = d.clone();
        source_context.class_play = state.clone();
        let magical_creature_type = Some(self.magical_creature_type(&source_context, target)?);
        state.psionics.corruption_sla_attempts.insert(
            attempt.into(),
            pcgen_core::corruption_aura::CorruptionSlaAttempt {
                actor: target.into(),
                resource: id.into(),
                spell: original.spell.clone(),
                caster_level: effective_cl,
                save_dc: original.save_dc,
                seconds: state.scene.encounter.seconds,
                aura_passed,
                creature_type,
                magical_creature_type,
                incorporeal,
                spirit,
                plane,
                casting: None,
            },
        );
        state
            .combat
            .tactics
            .source_sla_attempts
            .insert(attempt.into());
        facts.push(format!(
            "Source SLA attempt consumed once, respecting theft lockout and remaining uses. Effective caster level {effective_cl}, including current Hamper Magic; Corruption and Madness check passed {aura_passed}. Other activation/effect success is resolved separately. A failed aura check consumes the original use and cannot materialize a native effect."
        ));
        crate::primitives::sla::finish_checked(state, aura_passed, facts)
    }

    pub fn register_spell_like_source(
        &self,
        d: &CharacterDraft,
        target: &str,
        id: &str,
        ability: SpellLikeSource,
    ) -> EngineResult<PlayResult> {
        if target == "self"
            || !d.class_play.scene.actors.contains_key(target)
            || id.trim().is_empty()
            || id.len() > 200
            || ability.source.trim().is_empty()
            || ability.source.len() > 4000
            || ability.spell_level > 9
            || ability.caster_level > 1000
            || ability.remaining.is_some_and(|uses| uses > 1000)
            || !(-100..=1000).contains(&ability.save_dc)
        {
            return Err(EngineError::invalid_input(
                "Supply a registered external owner, unique SLA identity and bounded original parameters/use count",
            ));
        }
        if d.class_play
            .combat
            .tactics
            .spell_like_sources
            .get(target)
            .is_some_and(|sources| sources.contains_key(id))
        {
            return Err(EngineError::rule_failure(
                "This source SLA is already recorded; do not replenish its uses by re-registering",
            ));
        }
        if !self.pack().spells.values().any(|spell| {
            spell.name.eq_ignore_ascii_case(&ability.spell)
                || spell.id.eq_ignore_ascii_case(&ability.spell)
        }) {
            return Err(EngineError::rule_data(
                "This native SLA path needs a spell-backed catalog ability",
            ));
        }
        let mut state = d.class_play.clone();
        state
            .combat
            .tactics
            .spell_like_sources
            .entry(target.into())
            .or_default()
            .insert(id.into(), ability);
        crate::primitives::sla::finish_checked(
            state,
            true,
            vec![format!(
                "Original spell-like source {target}/{id} recorded independently of spell slots and psionic powers."
            )],
        )
    }

    pub fn steal_willing_spell_like(
        &self,
        d: &CharacterDraft,
        target: &str,
        requested: &str,
        random_roll: Option<u32>,
        standard_available: bool,
    ) -> EngineResult<PlayResult> {
        self.steal_willing_spell_like_with_consumption(
            d,
            target,
            requested,
            random_roll,
            standard_available,
            None,
        )
    }

    pub fn steal_willing_spell_like_with_consumption(
        &self,
        d: &CharacterDraft,
        target: &str,
        requested: &str,
        random_roll: Option<u32>,
        standard_available: bool,
        consume: Option<&pcgen_core::spelltheft::SpelleaterConsumption>,
    ) -> EngineResult<PlayResult> {
        crate::native_charge::require_ordinary_action(d)?;
        let mut result = self.transfer_spell_like(
            d,
            SpellLikeTransfer {
                target,
                requested,
                random_roll,
                standard_available,
                hostile: false,
                consume,
            },
        )?;
        crate::reactive_actions::spend_standard_action(&mut result.state, &d.encounter_ledger)?;
        result.facts.push("Willing SLA theft spends one standard action even when the executed attempt finds no available ability; actual own-turn tracking records the expenditure.".into());
        crate::spellthief_theft::ledger::attach_spellthief_ledger(self, d, result)
    }

    pub(crate) fn steal_hostile_spell_like(
        &self,
        d: &CharacterDraft,
        request: &pcgen_core::spelltheft::StealSpellLikeAttack,
    ) -> EngineResult<PlayResult> {
        self.transfer_spell_like(
            d,
            SpellLikeTransfer {
                target: &request.target,
                requested: &request.ability_id,
                random_roll: request.random_roll,
                standard_available: false,
                hostile: true,
                consume: request.consume.as_ref(),
            },
        )
    }

    pub fn queue_steal_sla_attack(
        &self,
        d: &CharacterDraft,
        request: pcgen_core::spelltheft::StealSpellLikeAttack,
    ) -> EngineResult<PlayResult> {
        crate::spellthief::require_supernatural_use(d, "self")?;
        if d.spellthief_substitutions
            .contains(&pcgen_core::spelltheft::SpellthiefSubstitution::HamperMagic)
        {
            return Err(EngineError::rule_failure(
                "Hamper Magic replaces Steal Spell-Like Ability",
            ));
        }
        if d.level_in_class("Spellthief") < 5
            || d.class_play
                .combat
                .tactics
                .spellthief_supernatural_suppressed
            || d.class_play.combat.tactics.steal_sla_attack.is_some()
        {
            return Err(EngineError::rule_failure(
                "Require unsuppressed Spellthief 5 and no pending SLA theft",
            ));
        }
        if let Some(mode) = &request.consume {
            if d.class_play
                .combat
                .tactics
                .steal_spell_attack
                .as_ref()
                .is_some_and(|theft| theft.consume.is_some())
            {
                return Err(EngineError::rule_failure(
                    "One attack cannot declare two immediate Spelleater consumptions using the same swift action",
                ));
            }
            self.require_spelleater_consumption(d, true, mode)?;
        }
        let sneak = d
            .class_play
            .combat
            .tactics
            .rogue_sneak_attack
            .as_ref()
            .filter(|sneak| sneak.target == request.target)
            .ok_or_else(|| {
                EngineError::rule_failure(
                    "Queue a qualified Sneak Attack against this target first",
                )
            })?;
        let required =
            1 + usize::from(
                d.class_play
                    .combat
                    .tactics
                    .steal_spell_attack
                    .as_ref()
                    .is_some_and(|effect| effect.target == request.target),
            ) + usize::from(
                d.class_play
                    .combat
                    .tactics
                    .steal_energy_attack
                    .as_ref()
                    .is_some_and(|effect| effect.target == request.target),
            ) + 3 * usize::from(
                d.class_play
                    .combat
                    .tactics
                    .steal_sr_attack
                    .as_ref()
                    .is_some_and(|effect| effect.target == request.target),
            );
        if sneak.dice.len() < required
            || crate::rogue_strike::sneak_damage(d, sneak)? <= 0
            || !d
                .class_play
                .combat
                .tactics
                .spell_like_sources
                .contains_key(&request.target)
        {
            return Err(EngineError::rule_failure(
                "Require enough distinct Sneak Attack dice and registered target SLA sources",
            ));
        }
        let immediate = request.consume.is_some();
        let mut state = d.class_play.clone();
        state.combat.tactics.steal_sla_attack = Some(request);
        let mut facts = vec![
            "SLA theft declared for the next melee Sneak Attack. Forgo one distinct d6; miss or different target consumes the declaration.".into(),
        ];
        if immediate {
            facts.push("Immediate Spelleater healing is elected for successfully stolen energy. The declaration spends no swift action; actual successful theft rechecks and spends it once. No eligible SLA or a missed attack grants no healing and spends no consumption action.".into());
        }
        crate::primitives::sla::finish_checked(state, true, facts)
    }

    pub fn clear_steal_sla_attack(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        let mut state = d.class_play.clone();
        state.combat.tactics.steal_sla_attack = None;
        crate::primitives::sla::finish_checked(
            state,
            true,
            vec!["SLA-theft declaration cleared.".into()],
        )
    }

    fn transfer_spell_like(
        &self,
        d: &CharacterDraft,
        req: SpellLikeTransfer<'_>,
    ) -> EngineResult<PlayResult> {
        let SpellLikeTransfer {
            target,
            requested,
            random_roll,
            standard_available,
            hostile,
            consume,
        } = req;
        crate::spellthief::require_supernatural_use(d, "self")?;
        if d.spellthief_substitutions
            .contains(&pcgen_core::spelltheft::SpellthiefSubstitution::HamperMagic)
        {
            return Err(EngineError::rule_failure(
                "Hamper Magic replaces Steal Spell-Like Ability",
            ));
        }
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        crate::combat::require_confusion_spell_allowed(d)?;
        let level = d.level_in_class("Spellthief");
        let now = d.class_play.scene.encounter.seconds;
        if level < 5
            || !hostile && !standard_available
            || d.class_play
                .combat
                .tactics
                .spellthief_supernatural_suppressed
        {
            return Err(EngineError::rule_failure(
                "SLA theft requires Spellthief 5, the appropriate action and unsuppressed power",
            ));
        }
        if let Some(mode) = consume {
            self.require_spelleater_consumption(d, true, mode)?;
        }
        let actor = validate_sla_transfer_actors(d, target, hostile)?;
        let sources = d
            .class_play
            .combat
            .tactics
            .spell_like_sources
            .get(target)
            .ok_or_else(|| {
                EngineError::missing_evidence("Register original SLA resources first")
            })?;
        let eligible: Vec<_> = sources
            .iter()
            .filter(|(id, ability)| {
                ability.spell_level <= level / 3
                    && ability.currently_available
                    && ability.remaining.is_none_or(|uses| uses > 0)
                    && !d
                        .class_play
                        .combat
                        .tactics
                        .stolen_spell_like
                        .values()
                        .any(|stolen| {
                            stolen.owner == target
                                && stolen.ability_id.as_str() == id.as_str()
                                && stolen.expires > now
                        })
            })
            .collect();
        if eligible.is_empty() {
            return crate::primitives::sla::finish_checked(
                d.class_play.clone(),
                false,
                vec!["SLA theft touch attempted; no eligible currently usable spell-like ability remains.".into()],
            );
        }
        let (ability_id, ability) = eligible
            .iter()
            .find(|(id, _)| id.as_str() == requested)
            .copied()
            .or_else(|| {
                random_roll
                    .and_then(|roll| roll.checked_sub(1))
                    .and_then(|index| eligible.get(index as usize).copied())
            })
            .ok_or_else(|| {
                EngineError::invalid_input(format!(
                    "Select an eligible source ID or uniform GM roll 1-{}",
                    eligible.len()
                ))
            })?;
        let mut state = d.class_play.clone();
        state
            .combat
            .tactics
            .stolen_spell_like
            .retain(|_, ability| ability.expires > now);
        let source = state
            .combat
            .tactics
            .spell_like_sources
            .get_mut(target)
            .and_then(|sources| sources.get_mut(ability_id))
            .ok_or_else(|| EngineError::rule_failure("SLA source unavailable"))?;
        if let Some(uses) = source.remaining.as_mut() {
            *uses = uses
                .checked_sub(1)
                .ok_or_else(|| EngineError::rule_failure("SLA use unavailable"))?;
        }
        let id = format!(
            "stolen-sla-{}-{}",
            state.revision,
            state.combat.tactics.stolen_spell_like.len()
        );
        let owner_snapshot = Some(pcgen_core::spelltheft::SpellLikeOwnerSnapshot {
            seconds: now,
            body: actor.body,
            creature_type: actor.creature_type.clone(),
            incorporeal: crate::spirit_form::incorporeal(&d.class_play, target),
            spirit: self.spirit_shaman_target_eligibility(d, target, None).ok(),
        });
        state.combat.tactics.stolen_spell_like.insert(
            id.clone(),
            StolenSpellLike {
                owner_snapshot,
                owner: target.into(),
                owner_creature_type: actor.creature_type.clone(),
                ability_id: ability_id.clone(),
                ability: ability.clone(),
                expires: now
                    .checked_add(60)
                    .ok_or_else(|| EngineError::overflow("Time overflow"))?,
            },
        );
        if let Some(mode) = consume {
            let mut consumption_draft = d.clone();
            consumption_draft.class_play = state;
            let mut consumed = self.consume_spelleater(&consumption_draft, &id, true, mode)?;
            consumed.facts.insert(0, format!("One source SLA use was stolen as {id} and immediately consumed with one swift action. The limited source use stays spent; no held energy or continuing held-use lockout remains. No spell-storage capacity is charged."));
            Ok(consumed)
        } else {
            crate::primitives::sla::finish_checked(
                state,
                true,
                vec![format!(
                    "One SLA use transferred as {id}; original CL/DC/action and native possessor body/type/spirit/corporeality snapshot retained. Limited source use spent; owner cannot use this ability until the transferred use is attempted or its one-minute energy expires. No spell-storage level capacity is charged."
                )],
            )
        }
    }

    pub fn use_stolen_spell_like(
        &self,
        d: &CharacterDraft,
        id: &str,
        action_available: bool,
        suppressed: bool,
        defensive_die: Option<u32>,
    ) -> EngineResult<PlayResult> {
        self.use_stolen_spell_like_with_injuries(
            d,
            id,
            action_available,
            suppressed,
            defensive_die,
            &[],
        )
    }

    pub fn use_stolen_spell_like_with_injuries(
        &self,
        d: &CharacterDraft,
        id: &str,
        action_available: bool,
        suppressed: bool,
        defensive_die: Option<u32>,
        injuries: &[pcgen_core::spelltheft::SpellLikeActivationInjury],
    ) -> EngineResult<PlayResult> {
        self.use_stolen_spell_like_with_context(
            d,
            StolenSpellLikeUse {
                id,
                action_available,
                suppressed,
                defensive_die,
                injuries,
                environment: &[],
            },
        )
    }

    fn resolve_stolen_sla_activation_checks(
        &self,
        d: &CharacterDraft,
        state: &mut ClassPlay,
        ledger: &mut pcgen_core::encounter_ledger::EncounterLedger,
        req: StolenSpellLikeUse<'_>,
        spell_level: u32,
        facts: &mut Vec<String>,
    ) -> EngineResult<bool> {
        let mut passed = if let Some(die) = req.defensive_die {
            self.actual_concentration_total(
                d,
                state,
                ledger,
                crate::concentration::ConcentrationRoll {
                    die,
                    event: &format!("stolen-sla-defensive:{}:{}", d.class_play.revision, req.id),
                    source: "Actual defensive stolen SLA activation",
                    combat_casting: true,
                },
                facts,
            )? >= 15 + i64::from(spell_level)
        } else {
            true
        };
        passed &= self.resolve_sla_environment_checks(
            d,
            state,
            ledger,
            spell_level,
            req.environment,
            facts,
        )?;
        passed &=
            self.resolve_grappled_casting_check(d, state, ledger, i64::from(spell_level), facts)?;
        passed &= self.resolve_sla_activation_injuries(
            d,
            state,
            ledger,
            spell_level,
            req.injuries,
            facts,
        )?;
        Ok(passed)
    }

    pub fn use_stolen_spell_like_with_context(
        &self,
        d: &CharacterDraft,
        req: StolenSpellLikeUse<'_>,
    ) -> EngineResult<PlayResult> {
        let StolenSpellLikeUse {
            id,
            action_available,
            suppressed,
            ..
        } = req;
        crate::rogue_strike::require_synaptic_access(d, "self")?;
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        crate::combat::require_confusion_spell_allowed(d)?;
        if d.class_play.scene.encounter.rage.is_some() {
            return Err(EngineError::rule_failure(
                "Rage prevents the concentration required to activate a stolen spell-like ability",
            ));
        }
        let stored = d
            .class_play
            .combat
            .tactics
            .stolen_spell_like
            .get(id)
            .ok_or_else(|| EngineError::invalid_input("Unknown stolen SLA"))?;
        let base_caster_level = i32::try_from(stored.ability.caster_level)
            .map_err(|_| EngineError::overflow("Original SLA caster level overflow"))?;
        let caster_level =
            crate::spellthief::hampered_caster_level(&d.class_play, "self", base_caster_level)?;
        if !matches!(
            stored.ability.action,
            SpellCastingTime::Swift | SpellCastingTime::Immediate
        ) {
            crate::native_charge::require_ordinary_action(d)?;
        }
        if stored.expires <= d.class_play.scene.encounter.seconds || !action_available || suppressed
        {
            return Err(EngineError::rule_failure(
                "Use unexpired stolen SLA with its available action and unsuppressed spell-like power",
            ));
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        if actor.dead || actor.unconscious || crate::bard::fascinated(d, "self") {
            return Err(EngineError::rule_failure(
                "The spellthief cannot activate the ability",
            ));
        }
        if matches!(stored.ability.action, SpellCastingTime::Longer) {
            return Err(EngineError::not_implemented(
                "Longer SLA activation needs an uninterrupted workflow",
            ));
        }
        if crate::concentration::grappled(&d.class_play)
            && matches!(stored.ability.action, SpellCastingTime::FullRound)
        {
            return Err(EngineError::rule_failure(
                "Grappled stolen SLA activation cannot take longer than one standard action",
            ));
        }
        if let Some(snapshot) = &stored.owner_snapshot {
            if let Some(owner) = d.class_play.scene.actors.get(&stored.owner) {
                let spirit = self
                    .spirit_shaman_target_eligibility(d, &stored.owner, None)
                    .ok();
                if owner.body != snapshot.body
                    || !owner
                        .creature_type
                        .eq_ignore_ascii_case(&snapshot.creature_type)
                    || crate::spirit_form::incorporeal(&d.class_play, &stored.owner)
                        != snapshot.incorporeal
                    || spirit != snapshot.spirit
                {
                    return Err(EngineError::needs_ruling(
                        "Original SLA possessor's body/type/spirit/corporeality changed after theft; resolve which original-source state governs before spending the stolen use instead of borrowing the thief's profile",
                    ));
                }
            }
        }
        let definition = self
            .pack()
            .spells
            .values()
            .find(|spell| {
                spell.name.eq_ignore_ascii_case(&stored.ability.spell)
                    || spell.id.eq_ignore_ascii_case(&stored.ability.spell)
            })
            .ok_or_else(|| EngineError::rule_data("SLA spell profile unavailable"))?;
        let damage = definition
            .profile
            .damage
            .as_ref()
            .map(|profile| crate::class_actions::damage_range(profile, caster_level, 0, &[]))
            .transpose()?;
        let mut state = d.class_play.clone();
        spend_stolen_sla_action(&mut state, &d.encounter_ledger, &stored.ability.action)?;
        let mut injury_facts = vec![];
        let mut ledger = d.encounter_ledger.clone();
        let passed = self.resolve_stolen_sla_activation_checks(
            d,
            &mut state,
            &mut ledger,
            req,
            stored.ability.spell_level,
            &mut injury_facts,
        )?;
        state.combat.tactics.stolen_spell_like.remove(id);
        crate::concentration::end_detection_concentration(&mut state);
        crate::touch_charges::discharge(&mut state, "A spell-like ability was activated");
        let mut facts = vec![format!(
            "Stolen SLA {id} use spent, activation success {passed}; owner's temporary ability lockout ends. No components, ASF or spell slot. Ordinary activation provocation/disruption must be adjudicated; defensive check uses DC 15 + original SLA level."
        )];
        facts.push("Original standard/full-round activation expenditure is recorded on the actual own turn, including an executed Concentration failure. Swift/immediate activation retains its separate ledger; delayed effect resolution does not spend the activation action again.".into());
        facts.extend(injury_facts);
        if passed {
            self.record_activated_stolen_sla(
                d,
                &mut state,
                ActivatedStolenSla {
                    id,
                    stored,
                    base_caster_level,
                    caster_level,
                    damage: damage.as_ref(),
                },
                &mut facts,
            )?;
        }
        crate::spellthief_theft::ledger::sync_spellthief_to_ledger(self, d, &state, &mut ledger)?;
        crate::primitives::sla::finish_ledger_checked(state, ledger, passed, facts)
    }

    fn record_activated_stolen_sla(
        &self,
        d: &CharacterDraft,
        state: &mut ClassPlay,
        spec: ActivatedStolenSla<'_>,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        let ActivatedStolenSla {
            id,
            stored,
            base_caster_level,
            caster_level,
            damage,
        } = spec;
        let key = self.record_spell_effect(
            d,
            state,
            crate::spell_defenses::recording::SpellEffectRecord {
                spell: &stored.ability.spell,
                cl: caster_level,
                dc: stored.ability.save_dc,
                damage,
                use_feats: false,
                metamagic: &[],
            },
        )?;
        let creature_type = if stored.owner_creature_type.is_empty() {
            d.class_play
                .scene
                .actors
                .get(&stored.owner)
                .ok_or_else(|| {
                    EngineError::missing_evidence("Legacy original possessor type unavailable")
                })?
                .creature_type
                .clone()
        } else {
            stored.owner_creature_type.clone()
        };
        let event = state
            .scene
            .cast_effects
            .get_mut(&key)
            .ok_or_else(|| EngineError::rule_failure("SLA casting unavailable"))?;
        event.caster_actor = Some(stored.owner.clone());
        event.caster_incorporeal = stored
            .owner_snapshot
            .as_ref()
            .map(|snapshot| snapshot.incorporeal);
        event.caster_spirit = stored
            .owner_snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.spirit);
        event.origin = EffectOrigin::SpellLike {
            actor_id: stored.owner.clone(),
            creature_type,
        };
        state.combat.tactics.transferred_casting_levels.insert(
            key.clone(),
            pcgen_core::spelltheft::TransferredCastingLevel {
                resource: id.into(),
                owner: stored.owner.clone(),
                donor_spell: stored.ability.spell.clone(),
                donor_caster_level: stored.ability.caster_level,
                actor: "self".into(),
                base_caster_level,
                effective_caster_level: caster_level,
                seconds: state.scene.encounter.seconds,
                hamper_magic: d
                    .class_play
                    .martial_stealth
                    .hampered_magic
                    .get("self")
                    .filter(|effect| effect.expires > d.class_play.scene.encounter.seconds)
                    .cloned(),
                converted_own_spell: false,
            },
        );
        self.arm_touch_charge(state, &key)?;
        facts.push(format!(
            "Original-possessor SLA registered as {key}; preserved donor caster level {base_caster_level}, new activation caster level {caster_level} after current recipient Hamper Magic. Original DC and possessor facts are retained; resolve native target defenses and effects separately."
        ));
        Ok(())
    }
}
