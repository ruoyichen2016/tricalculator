//! CAd pp.14-15: real prepared/spontaneous resource transfer, half-level storage units.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::spelltheft::{CasterLedger, SpellResources, StolenSpell};
#[derive(Debug, Clone, Copy)]
pub struct StealWillingSpell<'a> {
    pub target: &'a str,
    pub requested: &'a str,
    pub random_roll: Option<u32>,
    pub discard: &'a [String],
    pub standard_available: bool,
    pub consume: Option<&'a pcgen_core::spelltheft::SpelleaterConsumption>,
}

impl Engine {
    pub fn recover_external_caster_spells(
        &self,
        d: &CharacterDraft,
        target: &str,
        recovery_id: &str,
        mut ledger: CasterLedger,
        completed_recovery: bool,
        choices: Vec<String>,
    ) -> Result<PlayResult, String> {
        if !completed_recovery
            || recovery_id.trim().is_empty()
            || recovery_id.len() > 200
            || d.class_play
                .combat
                .tactics
                .external_spell_recoveries
                .contains(recovery_id)
        {
            return Err("Identify a new completed external spell-recovery event; a repeated event cannot replenish resources".into());
        }
        let old = d
            .class_play
            .combat
            .tactics
            .spelltheft_casters
            .get(target)
            .ok_or("Register the external caster before recovering its resources")?;
        let mut context = d.clone();
        context
            .class_play
            .combat
            .tactics
            .spelltheft_casters
            .remove(target);
        // Reuse initial ledger validation before applying continuing drain losses.
        let validated = self.register_spelltheft_caster(&context, target, ledger.clone())?;
        let count = crate::necromancy::negative_levels(&d.class_play, target).max(0) as u32;
        let mut chosen = choices.into_iter();
        match (&old.resources, &mut ledger.resources) {
            (SpellResources::Prepared { .. }, SpellResources::Prepared { spells }) => {
                if let Some(highest) = spells.values().map(|spell| spell.level).max() {
                    for _ in 0..count {
                        let available = spells
                            .iter()
                            .filter(|(_, spell)| spell.level == highest)
                            .map(|(key, _)| key.clone())
                            .collect::<Vec<_>>();
                        if available.is_empty() {
                            break;
                        }
                        let choice=chosen.next().or_else(||if available.len()==1 {available.first().cloned()} else {None}).ok_or("Victim must choose highest-level prepared copies unavailable after recovery")?;
                        if !available.contains(&choice) {
                            return Err("External recovery loss choice must be a highest-level prepared copy".into());
                        }
                        spells.remove(&choice);
                    }
                }
            }
            (
                SpellResources::Spontaneous {
                    known: old_known,
                    blocked_until,
                    ..
                },
                SpellResources::Spontaneous {
                    known,
                    slots,
                    blocked_until: new_blocks,
                },
            ) => {
                if known != old_known {
                    return Err("Spell recovery cannot change this caster's registered known spells or spell parameters".into());
                }
                *new_blocks = blocked_until
                    .iter()
                    .filter(|(_, until)| **until > d.class_play.scene.encounter.seconds)
                    .map(|(key, until)| (key.clone(), *until))
                    .collect();
                if let Some(highest) = slots
                    .iter()
                    .filter(|(_, remaining)| **remaining > 0)
                    .map(|(level, _)| *level)
                    .max()
                {
                    let remaining = slots
                        .get_mut(&highest)
                        .ok_or("Highest recovery slot unavailable")?;
                    *remaining = remaining.saturating_sub(count);
                }
            }
            _ => return Err(
                "Spell recovery cannot change the registered prepared/spontaneous resource model"
                    .into(),
            ),
        }
        if chosen.next().is_some() {
            return Err(
                "Unused prepared-copy recovery choices; external resources were not replenished"
                    .into(),
            );
        }
        let mut state = validated.state;
        state
            .combat
            .tactics
            .spelltheft_casters
            .insert(target.into(), ledger);
        state
            .combat
            .tactics
            .external_spell_recoveries
            .insert(recovery_id.into());
        crate::feature_resolution::finish(state,true,vec![format!("External recovery {recovery_id}: {target} resources recovered with {count} ongoing negative-level highest-level capacity losses. Unexpired theft lockouts and historical spell-loss events remain; completed rest/preparation is an explicit source fact.")])
    }
    pub fn materialize_external_spell_attempt(
        &self,
        d: &CharacterDraft,
        attempt_id: &str,
        ranged_delivery: Option<&pcgen_core::spelltheft::ExternalRangedDelivery>,
    ) -> Result<PlayResult, String> {
        let attempt = d
            .class_play
            .combat
            .tactics
            .spelltheft_external_casts
            .get(attempt_id)
            .ok_or("Record the source's committed external casting attempt first")?;
        if attempt.seconds != d.class_play.scene.encounter.seconds {
            return Err("Materialize the external spell in its committed casting second; it cannot be banked".into());
        }
        if !attempt.succeeded
            || d.class_play
                .combat
                .tactics
                .external_spell_effects
                .contains_key(attempt_id)
        {
            return Err("Only a successful, not-yet-materialized external attempt can create one native effect".into());
        }
        if !d.class_play.scene.actors.contains_key(&attempt.actor) {
            return Err("Register the original external caster".into());
        }
        let definition = self
            .pack()
            .spells
            .values()
            .find(|spell| {
                spell.name.eq_ignore_ascii_case(&attempt.spell.spell)
                    || spell.id.eq_ignore_ascii_case(&attempt.spell.spell)
            })
            .ok_or("External spell is absent from the native catalogue")?;
        if definition.profile.ranged_touch && ranged_delivery.is_none() {
            return Err("This native spell profile requires its ranged touch attack delivery facts before materialization".into());
        }
        let mut metamagic = Vec::new();
        for name in &attempt.spell.prepared_metamagic {
            let key = name.trim().to_ascii_lowercase().replace(' ', "_");
            let rule: pcgen_core::magic::SpellRule =
                serde_json::from_value(serde_json::Value::String(key))
                    .map_err(|_| "Unsupported external prepared metamagic")?;
            if metamagic.contains(&rule) {
                return Err("Duplicate external metamagic needs explicit source handling".into());
            }
            metamagic.push(rule);
        }
        let cl = i32::try_from(attempt.spell.caster_level)
            .map_err(|_| "External caster level overflow")?;
        let damage = definition
            .profile
            .damage
            .as_ref()
            .map(|profile| crate::class_actions::damage_range(profile, cl, 0, &metamagic))
            .transpose()?;
        let mut state = d.class_play.clone();
        let casting = self.record_spell_effect(
            d,
            &mut state,
            crate::spell_defenses::recording::SpellEffectRecord {
                spell: &attempt.spell.spell,
                cl,
                dc: attempt.spell.save_dc,
                damage: damage.as_ref(),
                use_feats: false,
                metamagic: &metamagic,
            },
        )?;
        let caster_incorporeal = state
            .scene
            .actors
            .contains_key(&attempt.actor)
            .then(|| crate::spirit_form::incorporeal(&state, &attempt.actor));
        let caster_spirit = self
            .spirit_shaman_target_eligibility(d, &attempt.actor, None)
            .ok();
        let original_source = state
            .scene
            .cast_effects
            .get_mut(&casting)
            .ok_or("External spell event unavailable")?;
        original_source.caster_actor = Some(attempt.actor.clone());
        original_source.caster_incorporeal = caster_incorporeal;
        original_source.caster_spirit = caster_spirit;
        state
            .scene
            .cast_effects
            .get_mut(&casting)
            .ok_or("External spell event unavailable")?
            .donor_source_class = attempt.spell.source_class.clone();
        let event = state
            .scene
            .cast_effects
            .get_mut(&casting)
            .ok_or("External spell event unavailable")?;
        event.original_arcane = Some(attempt.spell.arcane);
        event.original_base_spell_level = Some(attempt.spell.level);
        event.original_resource_spell_level = Some(attempt.spell.level);
        if definition.name.eq_ignore_ascii_case("Shield") {
            state
                .scene
                .cast_effects
                .get_mut(&casting)
                .ok_or("External spell event unavailable")?
                .bound_target = Some(attempt.actor.clone());
        }
        state.scene.casting_planes.insert(
            casting.clone(),
            crate::monk_actions::actor_plane(&d.class_play, &attempt.actor),
        );
        if let Some(delivery) = ranged_delivery {
            let target = delivery.target.as_str();
            let hit = delivery.hit;
            let origin = state
                .scene
                .actors
                .get(&attempt.actor)
                .ok_or("Register the external spell source")?;
            let victim = state
                .scene
                .actors
                .get(target)
                .ok_or("Register the external ranged target")?;
            let multiplier = if metamagic.contains(&pcgen_core::magic::SpellRule::Enlarge) {
                2
            } else {
                1
            };
            let range = crate::targeting::range_feet(
                definition.profile.range,
                cl,
                multiplier,
                definition.profile.fixed_range_feet,
            )?
            .ok_or("Native ranged spell range is unavailable")?;
            if crate::targeting::distance(origin, victim) > range
                || !matches!(
                    delivery.path,
                    pcgen_core::class_play::TargetPath::Clear
                        | pcgen_core::class_play::TargetPath::Obscured
                )
            {
                return Err("External ray requires line of effect from its actual caster and a target within native range".into());
            }
            if !self.spell_reaches_between_planes(
                crate::monk_actions::actor_plane(&state, &attempt.actor),
                crate::monk_actions::actor_plane(&state, target),
                &definition.name,
            )? {
                return Err("External ray cannot reach across these source/target planes".into());
            }
            if !state.scene.actors.contains_key(target)
                || definition
                    .profile
                    .damage
                    .as_ref()
                    .is_some_and(|damage| damage.area)
            {
                return Err(
                    "Ranged attack delivery requires a registered target and a nonarea profile"
                        .into(),
                );
            }
            let event = state
                .scene
                .cast_effects
                .get_mut(&casting)
                .ok_or("External spell event unavailable")?;
            event.native_ranged_attack_required = false;
            event.bound_target = Some(target.into());
            let key = format!("{}:{target}", event.round);
            state.combat.tactics.external_ranged_spell_wards.insert(
                format!("{casting}:{key}"),
                target == "self"
                    && (crate::warlock_skill_invocations::entropic_shield_active(d)
                        || crate::hexblade::unluck_active(d)),
            );
            if !hit {
                event.resolved.insert(
                    key,
                    pcgen_core::class_play::DefenseOutcome {
                        resisted: false,
                        saved: None,
                        damage: Some(0),
                        effect: "missed".into(),
                        facts: vec!["External ranged attack missed before target defenses".into()],
                    },
                );
            }
        }
        state.combat.tactics.pending_single_rays.remove(&casting);
        if let Some(delivery) = ranged_delivery {
            crate::combat::note_confusion_attack(d, &mut state, &attempt.actor, &delivery.target);
        }
        state
            .combat
            .tactics
            .external_spell_effects
            .insert(attempt_id.into(), casting.clone());
        crate::feature_resolution::finish(state,true,vec![format!("External attempt {attempt_id} materialized once as {casting}: original caster {}, CL {cl}, DC {}. No second resource expenditure and no feats from self applied. Resolve attack delivery, target defenses and HP separately.",attempt.actor,attempt.spell.save_dc)])
    }
    /// Consume resources for an externally adjudicated casting attempt, not its effects.
    pub fn record_spelltheft_caster_attempt(
        &self,
        d: &CharacterDraft,
        target: &str,
        attempt_id: &str,
        resource: &str,
        committed: bool,
        succeeded: bool,
    ) -> Result<PlayResult, String> {
        crate::rogue_strike::require_synaptic_access(&d.class_play, target)?;
        if !committed
            || attempt_id.trim().is_empty()
            || attempt_id.len() > 200
            || d.class_play
                .combat
                .tactics
                .spelltheft_external_casts
                .contains_key(attempt_id)
        {
            return Err("Supply a unique committed external casting-attempt identity; an uncommitted declaration spends no resources".into());
        }
        let ledger = d
            .class_play
            .combat
            .tactics
            .spelltheft_casters
            .get(target)
            .ok_or("Register the source caster's resources first")?;
        let now = d.class_play.scene.encounter.seconds;
        let mut spell = match &ledger.resources {
            SpellResources::Prepared { spells } => spells
                .get(resource)
                .ok_or("This prepared copy has already been lost or spent")?
                .clone(),
            SpellResources::Spontaneous {
                known,
                slots,
                blocked_until,
            } => {
                let spell = known
                    .get(resource)
                    .ok_or("Unknown spontaneous spell resource")?;
                if blocked_until.get(resource).copied().unwrap_or(0) > now {
                    return Err("Steal Spell's one-minute lockout prevents casting this spell; no further slot is spent".into());
                }
                if slots.get(&spell.level).copied().unwrap_or(0) == 0 {
                    return Err("No spontaneous slot of this level remains".into());
                }
                spell.clone()
            }
        };
        spell.caster_level = u32::try_from(crate::spellthief::hampered_caster_level(
            &d.class_play,
            target,
            i32::try_from(spell.caster_level).map_err(|_| "Caster level overflow")?,
        )?)
        .map_err(|_| "Negative caster level")?;
        let mut state = d.class_play.clone();
        let mut facts = Vec::new();
        let aura_passed = self.consume_corruption_aura_check(
            d,
            &mut state,
            crate::corruption_aura::CorruptionCheckInput {
                actor: target,
                attempt: attempt_id,
                resource,
                kind: pcgen_core::corruption_aura::CorruptionCastingKind::Spell,
            },
            &mut facts,
        )?;
        let succeeded = succeeded && aura_passed;
        match &mut state
            .combat
            .tactics
            .spelltheft_casters
            .get_mut(target)
            .ok_or("Caster ledger unavailable")?
            .resources
        {
            SpellResources::Prepared { spells } => {
                spells.remove(resource);
            }
            SpellResources::Spontaneous { slots, .. } => {
                let count = slots.get_mut(&spell.level).ok_or("Slot unavailable")?;
                *count = count.checked_sub(1).ok_or("Slot unavailable")?;
            }
        }
        state.combat.tactics.spelltheft_external_casts.insert(
            attempt_id.into(),
            pcgen_core::spelltheft::ExternalSpellAttempt {
                actor: target.into(),
                resource: resource.into(),
                spell: spell.clone(),
                seconds: now,
                succeeded,
            },
        );
        facts.push(format!("External caster {target} attempt {attempt_id}: {} level {}; source resource spent once, success {succeeded}. Theft-lost copies/slots cannot be reused. Applicable Corruption and Madness concentration is native; effects, action timing, components and other casting-failure adjudication remain external. A failed committed attempt still spends the resource.",spell.spell,spell.level));
        crate::feature_resolution::finish(state, succeeded, facts)
    }
    pub fn register_spelltheft_caster(
        &self,
        d: &CharacterDraft,
        target: &str,
        ledger: CasterLedger,
    ) -> Result<PlayResult, String> {
        if target == "self"
            || !d.class_play.scene.actors.contains_key(target)
            || ledger.source.trim().is_empty()
            || ledger.source.len() > 4000
            || d.class_play
                .combat
                .tactics
                .spelltheft_casters
                .contains_key(target)
        {
            return Err("Register a separate caster and a source once; existing resources cannot be silently replenished".into());
        }
        let spells = match &ledger.resources {
            SpellResources::Prepared { spells } => spells,
            SpellResources::Spontaneous {
                known,
                slots,
                blocked_until,
            } => {
                if !blocked_until.is_empty()
                    || slots
                        .iter()
                        .any(|(level, count)| *level > 9 || *count > 1000)
                {
                    return Err(
                        "Supply bounded initial spell slots and no invented theft lockouts".into(),
                    );
                }
                known
            }
        };
        if spells.len() > 1000 {
            return Err("Too many spell entries".into());
        }
        let mut known_names = std::collections::BTreeSet::new();
        for (id, spell) in spells {
            let definition = self
                .pack()
                .spells
                .values()
                .find(|definition| {
                    definition.name.eq_ignore_ascii_case(&spell.spell)
                        || definition.id.eq_ignore_ascii_case(&spell.spell)
                })
                .ok_or("Unknown spell resource")?;
            if definition.is_psionic {
                return Err("Steal Spell resources cannot contain psionic powers; power points require their own feature rules".into());
            }
            if spell
                .source_class
                .as_deref()
                .is_some_and(|class| class.eq_ignore_ascii_case("Bard"))
                && !spell.arcane
            {
                return Err("A Bard source spell must retain its arcane classification".into());
            }
            if spell.source_class.as_ref().is_some_and(|class| {
                class.trim().is_empty() || class.len() > 200 || class.trim() != class
            }) {
                return Err("Original casting class must be a nonblank, trimmed identity of at most 200 bytes".into());
            }
            if spell.prepared_metamagic.len() > 20
                || spell
                    .prepared_metamagic
                    .iter()
                    .any(|name| name.trim().is_empty() || name.len() > 200)
            {
                return Err("Prepared metamagic identities must be bounded and nonblank".into());
            }
            if spell
                .source_class
                .as_deref()
                .is_some_and(|class| class.eq_ignore_ascii_case("Bard"))
                && spell.prepared_metamagic.iter().any(|name| {
                    name.trim().eq_ignore_ascii_case("Silent")
                        || name.trim().eq_ignore_ascii_case("Silent Spell")
                })
            {
                return Err("Original Bard spells cannot use Silent Spell".into());
            }
            if id.trim().is_empty()
                || id.len() > 200
                || spell.level > 9
                || spell.caster_level > 1000
                || !(-100..=1000).contains(&spell.save_dc)
                || !self.pack().spells.values().any(|definition| {
                    definition.name.eq_ignore_ascii_case(&spell.spell)
                        || definition.id.eq_ignore_ascii_case(&spell.spell)
                })
            {
                return Err("Each spell needs a bounded unique resource identity and known spell definition".into());
            }
            if matches!(&ledger.resources, SpellResources::Spontaneous { .. })
                && !spell.prepared_metamagic.is_empty()
            {
                return Err(
                    "Spontaneous known spells do not carry prepared metamagic variants".into(),
                );
            }
            if matches!(&ledger.resources, SpellResources::Spontaneous { .. }) {
                let canonical = self
                    .pack()
                    .spells
                    .values()
                    .find(|definition| {
                        definition.name.eq_ignore_ascii_case(&spell.spell)
                            || definition.id.eq_ignore_ascii_case(&spell.spell)
                    })
                    .ok_or("Unknown spell")?;
                if !known_names.insert(canonical.id.clone()) {
                    return Err("A spontaneous known spell cannot have duplicate aliases that bypass its lockout".into());
                }
            }
        }
        let mut state = d.class_play.clone();
        state
            .combat
            .tactics
            .spelltheft_casters
            .insert(target.into(), ledger);
        crate::feature_resolution::finish(state,true,vec![format!("Source-bound spell resources registered for {target}. These are spells, not psionic powers or spell-like uses.")])
    }
    pub fn steal_willing_spell(
        &self,
        d: &CharacterDraft,
        target: &str,
        requested: &str,
        random_roll: Option<u32>,
        discard: &[String],
        standard_available: bool,
    ) -> Result<PlayResult, String> {
        self.steal_willing_spell_with_consumption(
            d,
            StealWillingSpell {
                target,
                requested,
                random_roll,
                discard,
                standard_available,
                consume: None,
            },
        )
    }
    pub fn steal_willing_spell_with_consumption(
        &self,
        d: &CharacterDraft,
        req: StealWillingSpell<'_>,
    ) -> Result<PlayResult, String> {
        crate::native_charge::require_ordinary_action(d)?;
        let mut result = self.transfer_stolen_spell(d, req, false)?;
        crate::reactive_actions::spend_standard_action(&mut result.state)?;
        result.facts.push("Willing spell theft spends one standard action, including an executed attempt with no transferable spell; actual own-turn tracking records the expenditure.".into());
        Ok(result)
    }
    pub(crate) fn steal_hostile_spell(
        &self,
        d: &CharacterDraft,
        request: &pcgen_core::spelltheft::StealSpellAttack,
    ) -> Result<PlayResult, String> {
        self.transfer_stolen_spell(
            d,
            StealWillingSpell {
                target: &request.target,
                requested: &request.requested,
                random_roll: request.random_roll,
                discard: &request.discard,
                standard_available: false,
                consume: request.consume.as_ref(),
            },
            true,
        )
    }
    pub fn queue_steal_spell_attack(
        &self,
        d: &CharacterDraft,
        request: pcgen_core::spelltheft::StealSpellAttack,
    ) -> Result<PlayResult, String> {
        crate::spellthief::require_supernatural_use(d, "self")?;
        if d.level_in_class("Spellthief") == 0
            || d.class_play
                .combat
                .tactics
                .spellthief_supernatural_suppressed
            || d.class_play.combat.tactics.steal_spell_attack.is_some()
        {
            return Err(
                "Acquire unsuppressed Steal Spell and resolve the pending theft first".into(),
            );
        }
        if let Some(mode) = &request.consume {
            if !request.discard.is_empty() {
                return Err("Immediate Spelleater consumption leaves stored spells intact; do not supply storage discards".into());
            }
            if d.class_play
                .combat
                .tactics
                .steal_sla_attack
                .as_ref()
                .is_some_and(|theft| theft.consume.is_some())
            {
                return Err("One attack cannot declare two immediate Spelleater consumptions using the same swift action".into());
            }
            self.require_spelleater_consumption(d, false, mode)?;
        }
        let sneak = d
            .class_play
            .combat
            .tactics
            .rogue_sneak_attack
            .as_ref()
            .filter(|sneak| sneak.target == request.target)
            .ok_or("Queue a qualifying Sneak Attack against the same target first")?;
        if crate::rogue_strike::sneak_damage(d, sneak)? <= 0
            || !d
                .class_play
                .combat
                .tactics
                .spelltheft_casters
                .contains_key(&request.target)
        {
            return Err("Steal Spell requires native Sneak Attack qualification and registered target spell resources".into());
        }
        let immediate = request.consume.is_some();
        let mut state = d.class_play.clone();
        state.combat.tactics.steal_spell_attack = Some(request);
        let mut facts=vec!["Steal Spell declared for the next melee attack: forgo the first individual Sneak Attack d6, then steal on a qualifying hit. A miss or different target consumes the declaration; Sudden Strike alone does not substitute.".into()];
        if immediate {
            facts.push("Immediate Spelleater consumption is elected for successfully stolen energy. The declaration spends no swift action; a successful theft rechecks and spends it once. A miss or a target with no eligible energy grants no healing and spends no consumption action.".into());
        }
        crate::feature_resolution::finish(state, true, facts)
    }
    pub fn clear_steal_spell_attack(&self, d: &CharacterDraft) -> Result<PlayResult, String> {
        let mut state = d.class_play.clone();
        state.combat.tactics.steal_spell_attack = None;
        crate::feature_resolution::finish(
            state,
            true,
            vec!["Pending Steal Spell attack cleared.".into()],
        )
    }
    fn transfer_stolen_spell(
        &self,
        d: &CharacterDraft,
        req: StealWillingSpell<'_>,
        hostile: bool,
    ) -> Result<PlayResult, String> {
        let StealWillingSpell {
            target,
            requested,
            random_roll,
            discard,
            standard_available,
            consume,
        } = req;
        crate::spellthief::require_supernatural_use(d, "self")?;
        crate::monk_actions::require_action_available(d)?;
        let level = d.level_in_class("Spellthief");
        if level == 0
            || !hostile && !standard_available
            || d.class_play
                .combat
                .tactics
                .spellthief_supernatural_suppressed
        {
            return Err(
                "Steal Spell requires unsuppressed Spellthief power and the appropriate action"
                    .into(),
            );
        }
        if let Some(mode) = consume {
            if !discard.is_empty() {
                return Err(
                    "Immediate Spelleater consumption cannot also discard stored spells".into(),
                );
            }
            self.require_spelleater_consumption(d, false, mode)?;
        }
        let caster = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or("Register the target")?;
        let thief = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        if target == "self"
            || !hostile && !caster.willing()
            || caster.dead
            || thief.dead
            || thief.unconscious
            || crate::bard::fascinated(d, "self")
            || crate::combat::condition(&d.class_play, "self", "paralyzed")
            || !hostile && crate::targeting::distance(thief, caster) > thief.touch_reach_feet
            || !matches!(
                caster.path,
                pcgen_core::class_play::TargetPath::Clear
                    | pcgen_core::class_play::TargetPath::Obscured
            )
        {
            return Err(
                "A conscious acting spellthief must touch a willing accessible target".into(),
            );
        }
        if !hostile {
            crate::monk_actions::require_same_plane(&d.class_play, "self", target)?;
        }
        let ledger = d
            .class_play
            .combat
            .tactics
            .spelltheft_casters
            .get(target)
            .ok_or("Register source spell resources first")?;
        let now = d.class_play.scene.encounter.seconds;
        let maximum = (level / 2).clamp(1, 9);
        let eligible: Vec<_> = match &ledger.resources {
            SpellResources::Prepared { spells } => spells
                .iter()
                .filter(|(_, spell)| spell.level <= maximum)
                .collect(),
            SpellResources::Spontaneous {
                known,
                slots,
                blocked_until,
            } => known
                .iter()
                .filter(|(id, spell)| {
                    spell.level <= maximum
                        && slots.get(&spell.level).copied().unwrap_or(0) > 0
                        && blocked_until.get(*id).copied().unwrap_or(0) <= now
                })
                .collect(),
        };
        if eligible.is_empty() {
            return crate::feature_resolution::finish(d.class_play.clone(),false,vec!["Steal Spell attempted, but the target has no eligible spell resource; nothing stolen. Any declared Sneak Attack die remains forgone.".into()]);
        }
        let selected=eligible.iter().find(|(id,_)|id.as_str()==requested).copied().or_else(||random_roll.and_then(|roll|roll.checked_sub(1)).and_then(|index|eligible.get(index as usize).copied()))
            .ok_or_else(||format!("Requested resource unavailable; supply a uniform GM random roll 1-{} among eligible resources",eligible.len()))?;
        let (resource, spell) = selected;
        let spell = spell.clone();
        let mut state = d.class_play.clone();
        state
            .combat
            .tactics
            .stolen_spells
            .retain(|_, spell| spell.expires > now);
        let mut seen = std::collections::BTreeSet::new();
        for id in discard {
            if !seen.insert(id) || state.combat.tactics.stolen_spells.remove(id).is_none() {
                return Err("Discard each existing unexpired stolen spell at most once".into());
            }
        }
        let cost = |level: u32| if level == 0 { 1 } else { level * 2 };
        let total = state
            .combat
            .tactics
            .stolen_spells
            .values()
            .map(|spell| u64::from(cost(spell.spell.level)))
            .sum::<u64>()
            + u64::from(cost(spell.level));
        if consume.is_none() && total > u64::from(level) * 2 {
            return Err("Choose enough stored spells to lose; zero-level spells cost half a level and total storage cannot exceed class level".into());
        }
        consume_caster_spell_resource(&mut state, target, resource, spell.level, now)?;
        let id = format!(
            "stolen-{}-{}",
            state.revision,
            state.combat.tactics.stolen_spells.len()
        );
        if state.combat.tactics.stolen_spells.contains_key(&id) {
            return Err("Stolen spell identity collision".into());
        }
        state.combat.tactics.stolen_spells.insert(
            id.clone(),
            StolenSpell {
                owner: target.into(),
                spell: spell.clone(),
                stolen_at: now,
                expires: now.checked_add(3600).ok_or("Time overflow")?,
            },
        );
        let mut facts=vec![format!("Steal Spell via {}: energy {id}, {} level {}, original caster level {}, save DC {}. Prepared copy or spontaneous slot consumed; spontaneous selected-spell lockout lasts one minute.",if hostile {"Sneak Attack substitution"} else {"standard-action willing touch"},spell.spell,spell.level,spell.caster_level,spell.save_dc)];
        if level >= 13 {
            facts.push(self.discover_spells_fact(ledger, &spell)?);
        }
        if let Some(mode) = consume {
            let mut consumption_draft = d.clone();
            consumption_draft.class_play = state;
            let mut consumed = self.consume_spelleater(&consumption_draft, &id, false, mode)?;
            facts.push("Newly stolen energy was consumed immediately instead of retained. Existing stored spells use no additional capacity and none are discarded. The source's prepared-copy/slot loss and spontaneous lockout remain; one swift action pays for consumption.".into());
            facts.append(&mut consumed.facts);
            consumed.facts = facts;
            Ok(consumed)
        } else {
            facts.push(
                "Stolen energy remains stored for one hour; explicitly discarded spells are lost."
                    .into(),
            );
            crate::feature_resolution::finish(state, true, facts)
        }
    }
    fn discover_spells_fact(
        &self,
        ledger: &CasterLedger,
        spell: &pcgen_core::spelltheft::TheftSpell,
    ) -> Result<String, String> {
        let spells = match &ledger.resources {
            SpellResources::Prepared { spells } => spells,
            SpellResources::Spontaneous { known, .. } => known,
        };
        let selected_definition = self
            .pack()
            .spells
            .values()
            .find(|definition| {
                definition.name.eq_ignore_ascii_case(&spell.spell)
                    || definition.id.eq_ignore_ascii_case(&spell.spell)
            })
            .ok_or("Selected spell definition unavailable")?;
        let names: std::collections::BTreeSet<_> = spells
            .values()
            .filter(|other| other.level == spell.level)
            .filter_map(|other| {
                self.pack().spells.values().find(|definition| {
                    definition.name.eq_ignore_ascii_case(&other.spell)
                        || definition.id.eq_ignore_ascii_case(&other.spell)
                })
            })
            .filter(|definition| definition.id != selected_definition.id)
            .map(|definition| definition.name.clone())
            .collect();
        Ok(format!(
            "Discover Spells: other prepared/known level {} spell names: {}. Availability is not replenished and other spell levels are not revealed.",
            spell.level,
            if names.is_empty() {
                "none".into()
            } else {
                names.into_iter().collect::<Vec<_>>().join(", ")
            }
        ))
    }
}

fn consume_caster_spell_resource(
    state: &mut pcgen_core::class_play::ClassPlay,
    target: &str,
    resource: &str,
    spell_level: u32,
    now: u64,
) -> Result<(), String> {
    match &mut state
        .combat
        .tactics
        .spelltheft_casters
        .get_mut(target)
        .ok_or("Caster ledger unavailable")?
        .resources
    {
        SpellResources::Prepared { spells } => {
            spells.remove(resource);
        }
        SpellResources::Spontaneous {
            slots,
            blocked_until,
            ..
        } => {
            let slots = slots
                .get_mut(&spell_level)
                .ok_or("Spell slot unavailable")?;
            *slots = slots.checked_sub(1).ok_or("Spell slot unavailable")?;
            blocked_until.insert(
                resource.to_owned(),
                now.checked_add(60).ok_or("Time overflow")?,
            );
        }
    }
    Ok(())
}
