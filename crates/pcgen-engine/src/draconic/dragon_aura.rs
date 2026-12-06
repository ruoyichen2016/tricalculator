//! PHB II pp.12-13: one self-origin aura (or two with *Double Draconic Aura*),
//! converged onto `aura_concurrency` + `EncounterLedger` with dynamic range,
//! consent, and recipient evaluation.
use crate::{
    class_play::PlayResult,
    dragon_adaptation::aura_concurrency::{
        activate_draconic_aura_for_draft, derive_draconic_aura_profile,
        dismiss_draconic_aura_in_ledger, evaluate_draconic_aura_bonus,
        sync_draconic_aura_to_ledger, DraconicAuraLedgerOutcome, DraconicAuraLedgerSync,
        DRACONIC_AURA_RADIUS_FEET,
    },
    primitives::sla::finish_checked,
    CharacterDraft, Engine, EngineError, EngineResult,
};
use pcgen_core::{
    class_play::{ClassPlay, SceneActor},
    dragon_aura::DraconicAura,
    encounter_ledger::EncounterLedger,
    mechanisms::ActorId,
    CompiledRulePack,
};
pub(crate) use pcgen_engine_core::play_queries::dragon_aura::{
    adaptation, body_immune, compatible_totem, conscious_source,
};
use std::collections::BTreeSet;

pub(crate) fn bonus(
    pack: &CompiledRulePack,
    d: &CharacterDraft,
    target: &str,
    aura: DraconicAura,
) -> u32 {
    evaluate_draconic_aura_bonus(pack, d, target, aura)
}

pub(crate) fn require_power(pack: &CompiledRulePack, d: &CharacterDraft) -> EngineResult<()> {
    if d.level_in_class("Dragon Shaman") == 0 || !compatible_totem(pack, d) {
        return Err(EngineError::rule_failure(
            "Dragon Shaman powers require a currently alignment-compatible totem; changing an established totem requires its mentor ritual",
        ));
    }
    Ok(())
}

pub(crate) fn validate_adaptation_sharing_recipients_checked(
    state: &ClassPlay,
    origin: &SceneActor,
    recipients: &BTreeSet<String>,
    require_living_body: bool,
    missing_err: &'static str,
    ineligible_err: &'static str,
) -> EngineResult<()> {
    for target in recipients {
        let actor = state
            .scene
            .actors
            .get(target)
            .ok_or_else(|| EngineError::missing_evidence(missing_err))?;
        let alive = if require_living_body {
            actor.living()
        } else {
            !actor.dead
        };
        if target == "self"
            || !alive
            || !actor.allied
            || crate::targeting::distance(origin, actor) > DRACONIC_AURA_RADIUS_FEET
        {
            return Err(EngineError::rule_failure(ineligible_err));
        }
        crate::monk_actions::require_same_plane(state, "self", target)?;
    }
    Ok(())
}

pub(crate) fn refresh(state: &mut ClassPlay) {
    if !conscious_source(state) {
        state.draconic.draconic_aura = None;
    }
}

pub(crate) fn energy(
    pack: &CompiledRulePack,
    d: &CharacterDraft,
) -> Option<pcgen_core::magic::Energy> {
    crate::magic::class_magic(pack, "Dragon Shaman")?
        .choices
        .iter()
        .find_map(|rule| {
            rule.options
                .iter()
                .find(|option| d.choices.get(&rule.key) == Some(&option.value))
                .and_then(|option| option.breath.as_ref())
                .map(|breath| breath.energy)
        })
}

pub(crate) fn add_resistance(
    pack: &CompiledRulePack,
    d: &CharacterDraft,
    target: &str,
    protections: &mut pcgen_core::class_play::Protections,
) {
    if target == "self" && d.level_in_class("Dragon Shaman") >= 9 && compatible_totem(pack, d) {
        if let Some(energy) = energy(pack, d) {
            if !protections.immunity.contains(&energy) {
                protections.immunity.push(energy);
            }
        }
    }
    let amount = 5 * bonus(pack, d, target, DraconicAura::Resistance);
    if amount == 0 {
        return;
    }
    if let Some(energy) = energy(pack, d) {
        let value = protections.resistance.entry(energy).or_default();
        *value = (*value).max(amount);
    }
}

impl Engine {
    pub fn dragon_shaman_condition_immunity(
        &self,
        d: &CharacterDraft,
        target: &str,
        kind: pcgen_core::class_play::BodyImmunity,
    ) -> bool {
        body_immune(self.pack(), d, target, kind)
    }

    pub fn share_extraordinary_draconic_adaptation(
        &self,
        d: &CharacterDraft,
        recipients: BTreeSet<String>,
    ) -> EngineResult<PlayResult> {
        crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_attention(d).map_err(EngineError::from_legacy)?;
        let effect = adaptation(self.pack(), d)
            .ok_or_else(|| EngineError::rule_failure("Acquire a compatible Draconic Adaptation"))?;
        if d.level_in_class("Dragon Shaman") < 13 || effect.spell_like().is_some() {
            return Err(EngineError::rule_failure(
                "This operation shares an extraordinary adaptation at Dragon Shaman 13+; spell-like sharing must be selected during its activation",
            ));
        }
        let origin = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register the Dragon Shaman"))?;
        if !conscious_source(&d.class_play) || recipients.is_empty() || recipients.len() > 100 {
            return Err(EngineError::rule_failure(
                "A conscious source and one to 100 allied recipients are required",
            ));
        }
        validate_adaptation_sharing_recipients_checked(
            &d.class_play,
            origin,
            &recipients,
            false,
            "Register each recipient",
            "Select separate living allies within 30 feet when sharing begins",
        )?;
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_swift(&mut state).map_err(EngineError::from_legacy)?;
        state.draconic.shared_draconic_adaptation =
            Some(pcgen_core::dragon_aura::SharedDraconicAdaptation {
                adaptation: effect,
                recipients,
            });
        finish_checked(
            state,
            true,
            vec![format!(
                "Previous sharing, if any, rescinded as a free action. Shared extraordinary adaptation {effect:?}: one swift action, recipients selected within 30 feet. Continues until rescinded; no invented ongoing-distance expiry or supernatural classification."
            )],
        )
    }

    pub fn rescind_draconic_adaptation(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_attention(d).map_err(EngineError::from_legacy)?;
        if !d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .is_some_and(|turn| turn.own_turn_open)
        {
            return Err(EngineError::rule_failure(
                "Rescinding sharing requires a free action on the shaman's turn",
            ));
        }
        let mut state = d.class_play.clone();
        let passive = state.draconic.shared_draconic_adaptation.take().is_some();
        let deliveries = state
            .draconic
            .draconic_adaptation_effects
            .iter()
            .filter(|(_, effect)| effect.shared_from.is_some() && !effect.sharing_rescinded)
            .map(|(key, _)| key.clone())
            .collect::<Vec<_>>();
        if !passive && deliveries.is_empty() {
            return Err(EngineError::rule_failure("No shared adaptation"));
        }
        for key in &deliveries {
            if let Some(effect) = state.draconic.draconic_adaptation_effects.get_mut(key) {
                effect.sharing_rescinded = true;
            }
            if let Some(cast) = state.scene.cast_effects.get_mut(key) {
                cast.ended = true;
            }
        }
        finish_checked(
            state,
            true,
            vec![format!(
                "Shared adaptation rescinded as a free action: passive sharing {passive}, {} spell-like recipient deliveries ended. The shaman's own adaptation/effects remain; no costs refunded.",
                deliveries.len()
            )],
        )
    }

    pub fn draconic_adaptation_for(
        &self,
        d: &CharacterDraft,
        target: &str,
    ) -> Option<pcgen_core::dragon_aura::DraconicAdaptation> {
        let own = adaptation(self.pack(), d)?;
        if target == "self" {
            return Some(own);
        }
        d.class_play
            .draconic
            .shared_draconic_adaptation
            .as_ref()
            .filter(|shared| {
                shared.adaptation == own
                    && shared.recipients.contains(target)
                    && d.level_in_class("Dragon Shaman") >= 13
            })
            .map(|shared| shared.adaptation)
    }

    pub fn dragon_shaman_adaptation(
        &self,
        d: &CharacterDraft,
    ) -> Option<pcgen_core::dragon_aura::DraconicAdaptation> {
        adaptation(self.pack(), d)
    }

    /// Query actual underwater capability without granting general suffocation immunity.
    pub fn dragon_shaman_breathes_underwater(&self, d: &CharacterDraft) -> bool {
        adaptation(self.pack(), d)
            == Some(pcgen_core::dragon_aura::DraconicAdaptation::UnderwaterBreathing)
    }

    pub fn dragon_shaman_walks_on_ice(&self, d: &CharacterDraft) -> bool {
        adaptation(self.pack(), d) == Some(pcgen_core::dragon_aura::DraconicAdaptation::IceWalking)
    }

    pub fn select_dragon_skill_focus(
        &self,
        d: &CharacterDraft,
        slot: u32,
        skill: &str,
        at_acquisition: bool,
    ) -> EngineResult<CharacterDraft> {
        if d.build_history.is_some() {
            return Err(EngineError::not_implemented(
                "Historical Dragon Shaman Skill Focus requires advancement-history integration",
            ));
        }
        let slot_levels = crate::bonus_feats::dragon_shaman_skill_focus_levels(self.pack());
        if !slot_levels.contains(&slot)
            || d.level_in_class("Dragon Shaman") < slot
            || !at_acquisition
            || d.dragon_skill_focus.contains_key(&slot)
        {
            return Err(EngineError::rule_failure(format!(
                "Choose an acquired, unused Dragon Shaman Skill Focus slot at level {}",
                crate::bonus_feats::format_level_list(slot_levels, "or")
            )));
        }
        if slot_levels
            .iter()
            .copied()
            .any(|earlier| earlier < slot && !d.dragon_skill_focus.contains_key(&earlier))
        {
            return Err(EngineError::rule_failure(
                "Resolve earlier Dragon Shaman Skill Focus rewards before later slots; later choices cannot establish an earlier slot's eligibility",
            ));
        }
        if !compatible_totem(self.pack(), d) {
            return Err(EngineError::rule_failure(
                "Choose an alignment-compatible totem first",
            ));
        }
        let definition = self
            .pack()
            .skills
            .values()
            .find(|definition| {
                definition.name.eq_ignore_ascii_case(skill)
                    || definition.id.eq_ignore_ascii_case(skill)
            })
            .ok_or_else(|| EngineError::invalid_input("Choose a catalog skill"))?;
        let feat = self
            .pack()
            .entities
            .iter()
            .find(|entity| {
                entity.category == pcgen_core::EntityCategory::Feat
                    && entity.name.eq_ignore_ascii_case("Skill Focus")
            })
            .ok_or_else(|| {
                EngineError::rule_data("Skill Focus is absent from the active feat catalog")
            })?;
        let effects = self.apply_effects(d);
        let scout_slots = crate::bonus_feats::scout_bonus_feat_levels(self.pack());
        let mut focused = d
            .dragon_skill_focus
            .iter()
            .filter(|(level, _)| {
                slot_levels.contains(level) && d.level_in_class("Dragon Shaman") >= **level
            })
            .map(|(_, name)| name.to_ascii_lowercase())
            .collect::<BTreeSet<_>>();
        for (level, record) in &d.scout_bonus_feats {
            if scout_slots.contains(level)
                && d.level_in_class("Scout") >= *level
                && record.feat_name.eq_ignore_ascii_case("Skill Focus")
            {
                if let Some(pcgen_core::tactics::ClassFeatChoice::Skill { name }) = &record.choice {
                    focused.insert(name.to_ascii_lowercase());
                }
            }
        }
        if let Some(bound) = effects.choice_bindings.get("skill_focus") {
            focused.extend(bound.iter().map(|name| name.to_ascii_lowercase()));
        }
        if effects.active_abilities.contains(&feat.id.key) && focused.is_empty() {
            return Err(EngineError::rule_failure(
                "Bind existing Skill Focus skills before selecting another targeted acquisition",
            ));
        }
        if focused.contains(&definition.name.to_ascii_lowercase()) {
            return Err(EngineError::rule_failure(
                "Skill Focus cannot be selected twice for the same skill",
            ));
        }
        let magic = self
            .class_magic("Dragon Shaman")
            .ok_or_else(|| EngineError::rule_data("Dragon Shaman rules unavailable"))?;
        let totem = magic
            .choices
            .iter()
            .find_map(|rule| {
                rule.options.iter().find(|option| {
                    d.choices.get(&rule.key) == Some(&option.value) && option.breath.is_some()
                })
            })
            .ok_or_else(|| EngineError::rule_failure("Choose a totem"))?;
        let expanded = totem
            .class_skills
            .iter()
            .all(|name| focused.contains(&name.to_ascii_lowercase()));
        if expanded {
            if !crate::effects::class_skill_names_for_class(self.pack(), d, "Dragon Shaman")
                .contains(&definition.name.to_ascii_lowercase())
            {
                return Err(EngineError::rule_failure(
                    "After all totem skills have Skill Focus, choose another Dragon Shaman class skill",
                ));
            }
        } else if !totem
            .class_skills
            .iter()
            .any(|name| name.eq_ignore_ascii_case(&definition.name))
        {
            return Err(EngineError::rule_failure(
                "Choose one of the current totem's three class skills until all three have Skill Focus",
            ));
        }
        let mut updated = d.clone();
        updated
            .dragon_skill_focus
            .insert(slot, definition.name.clone());
        updated.class_play.revision = updated
            .class_play
            .revision
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        Ok(updated)
    }

    pub fn resolve_draconic_energy_shield(
        &self,
        d: &CharacterDraft,
        hit_id: &str,
        contact: pcgen_core::dragon_aura::EnergyShieldContact,
    ) -> EngineResult<PlayResult> {
        let hit = d
            .class_play
            .combat
            .tactics
            .incoming_weapon_hits
            .get(hit_id)
            .ok_or_else(|| EngineError::invalid_input("Select a recorded weapon hit"))?;
        if hit.cancelled
            || hit.source != pcgen_core::tactics::PhysicalWeaponSource::Melee
            || hit.resolved_damage.is_none()
        {
            return Err(EngineError::rule_failure(
                "Resolve a noncancelled melee hit before its Energy Shield retaliation",
            ));
        }
        let shield = hit
            .energy_shield
            .as_ref()
            .filter(|effect| !effect.resolved)
            .ok_or_else(|| {
                EngineError::rule_failure(
                    "No unresolved Energy Shield contact was captured for this hit",
                )
            })?;
        let mut state = d.class_play.clone();
        state
            .combat
            .tactics
            .incoming_weapon_hits
            .get_mut(hit_id)
            .and_then(|hit| hit.energy_shield.as_mut())
            .ok_or_else(|| EngineError::rule_failure("Shield contact unavailable"))?
            .resolved = true;
        let mut facts = vec![format!(
            "Energy Shield contact {hit_id}: {contact:?}; captured {} {:?} damage. No action, attack roll, saving throw or spell resistance check; weapon DR does not reduce energy retaliation.",
            shield.damage, shield.energy
        )];
        if contact == pcgen_core::dragon_aura::EnergyShieldContact::ReachMeleeWeapon {
            facts.push(
                "Reach melee weapon does not trigger this retaliation; contact closed without damage."
                    .into(),
            );
            return finish_checked(state, false, facts);
        }
        let protections = self
            .encounter_protections(d, &hit.attacker)
            .map_err(EngineError::from_legacy)?;
        let protections =
            crate::spellthief_resistance::energy_protection(d, &hit.attacker, &protections);
        let amount = crate::encounter_health::energy_after_resistance(
            &protections,
            shield.energy,
            i64::from(shield.damage),
            &mut facts,
        );
        // Aura damage is at most 10 for PHB II's progression, below massive damage.
        crate::encounter_health::apply_damage(
            self,
            d,
            &mut state,
            crate::encounter_health::DamagePacket {
                target: &hit.attacker,
                damage: amount,
                massive: None,
                fort: 0,
            },
            &mut facts,
        )
        .map_err(EngineError::from_legacy)?;
        finish_checked(state, true, facts)
    }

    /// Self's actual turn start. Other recipients need their own turn ledger.
    pub fn resolve_draconic_vigor_turn(
        &self,
        d: &CharacterDraft,
        eligible_hit_point_loss: u32,
    ) -> EngineResult<PlayResult> {
        let turn = d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .filter(|ledger| ledger.own_turn_open)
            .ok_or_else(|| EngineError::rule_failure("Begin the actual own turn first"))?;
        if d.class_play
            .draconic
            .draconic_vigor_last_turn
            .is_some_and(|prior| prior >= turn.turn)
        {
            return Err(EngineError::rule_failure(
                "Draconic Vigor already resolved for this own turn",
            ));
        }
        if turn.swift_used
            || d.class_play.combat.tactics.own_standard_action_turn == Some(turn.turn)
            || d.class_play
                .combat
                .tactics
                .own_move_actions
                .is_some_and(|(id, count)| id == turn.turn && count > 0)
            || d.class_play.combat.tactics.lowered_spell_resistance_turn == Some(turn.turn)
            || crate::native_charge::active(&d.class_play)
            || d.class_play
                .combat
                .tactics
                .running_defense
                .is_some_and(|(id, _)| id == turn.turn)
        {
            return Err(EngineError::rule_failure(
                "Resolve Vigor at turn start before taking actions",
            ));
        }
        let hp = d
            .class_play
            .scene
            .health
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Record self HP"))?;
        let missing = hp
            .maximum
            .checked_sub(hp.current)
            .ok_or_else(|| EngineError::overflow("HP deficit overflow"))?
            .max(0);
        if i64::from(eligible_hit_point_loss) > missing {
            return Err(EngineError::invalid_input(
                "Eligible wounds exceed missing HP",
            ));
        }
        let rate = if hp.current <= hp.maximum.div_euclid(2) {
            bonus(self.pack(), d, "self", DraconicAura::Vigor)
        } else {
            0
        };
        let wounds = d.class_play.scene.nonlethal_wounds.get("self");
        let nonlethal = wounds.map_or(0, |wounds| wounds.amount);
        let healed =
            rate.min(wounds.map_or(0, |wounds| wounds.fast_healing_eligible.min(wounds.amount)));
        let lethal = if nonlethal > healed {
            0
        } else {
            (rate - healed).min(eligible_hit_point_loss)
        };
        let mut state = d.class_play.clone();
        state.draconic.draconic_vigor_last_turn = Some(turn.turn);
        if let Some(wounds) = state.scene.nonlethal_wounds.get_mut("self") {
            wounds.amount -= healed;
            wounds.fast_healing_eligible = wounds.fast_healing_eligible.saturating_sub(healed);
            if let Some(eligible) = wounds.magical_healing_eligible.as_mut() {
                *eligible = eligible.saturating_sub(healed);
            }
        }
        let mut facts = vec![format!(
            "Vigor turn {}: at-or-below-half-HP eligibility checked before healing; fast healing {rate}, eligible nonlethal healed {healed}, lethal healing {lethal}. Supplied eligible wounds exclude starvation, thirst and suffocation; no body-part regrowth. Elapsed time and repeated submissions cannot grant another turn's healing.",
            turn.turn
        )];
        if lethal > 0 {
            crate::encounter_health::apply_healing(
                &mut state,
                "self",
                i64::from(lethal),
                false,
                &mut facts,
            )
            .map_err(EngineError::from_legacy)?;
        }
        finish_checked(state, rate > 0, facts)
    }

    pub fn learn_draconic_aura(
        &self,
        d: &CharacterDraft,
        aura: DraconicAura,
        at_acquisition: bool,
    ) -> EngineResult<CharacterDraft> {
        let level = d.level_in_class("Dragon Shaman");
        if d.build_history.is_some() {
            return Err(EngineError::not_implemented(
                "Historical aura acquisition requires advancement-history integration",
            ));
        }
        if level == 0 || !at_acquisition {
            return Err(EngineError::rule_failure(
                "Select a Draconic Aura when acquiring its known-aura capacity",
            ));
        }
        let limit = 3 + ((level.saturating_sub(1)) / 2).min(4);
        if d.draconic_auras.contains(&aura) || d.draconic_auras.len() >= limit as usize {
            return Err(EngineError::rule_failure(
                "Aura already known or known-aura capacity is full",
            ));
        }
        let mut updated = d.clone();
        updated.draconic_auras.insert(aura);
        updated.class_play.revision = updated
            .class_play
            .revision
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        Ok(updated)
    }

    pub fn activate_draconic_aura(
        &self,
        d: &CharacterDraft,
        aura: DraconicAura,
    ) -> EngineResult<PlayResult> {
        crate::spellthief::require_supernatural_use(d, "self").map_err(EngineError::from_legacy)?;
        crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_attention(d).map_err(EngineError::from_legacy)?;
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register the Dragon Shaman"))?;
        let profile = derive_draconic_aura_profile(self.pack(), d);
        if actor.dead || !profile.conscious {
            return Err(EngineError::rule_failure(
                "A conscious Dragon Shaman is required",
            ));
        }
        if profile.dragon_shaman_level == 0
            || !d.draconic_auras.contains(&aura)
            || !profile.compatible_totem
        {
            return Err(EngineError::rule_failure(
                "Acquire this aura and select an alignment-compatible totem",
            ));
        }
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_swift(&mut state).map_err(EngineError::from_legacy)?;
        state.draconic.draconic_aura = Some(aura);
        finish_checked(
            state,
            true,
            vec![format!(
                "Draconic Aura {aura:?}: swift action; replaces the previous aura. Self and allies within 30 feet and line of effect benefit. Unconsciousness or death ends the aura."
            )],
        )
    }

    pub fn dismiss_draconic_aura(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_attention(d).map_err(EngineError::from_legacy)?;
        if !d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .is_some_and(|turn| turn.own_turn_open)
        {
            return Err(EngineError::rule_failure(
                "Voluntary aura dismissal requires the shaman's turn for its free action",
            ));
        }
        let mut state = d.class_play.clone();
        state
            .draconic
            .draconic_aura
            .take()
            .ok_or_else(|| EngineError::rule_failure("No active Draconic Aura"))?;
        finish_checked(
            state,
            true,
            vec!["Draconic Aura dismissed as a free action.".into()],
        )
    }

    pub fn draconic_aura_bonus(&self, d: &CharacterDraft, target: &str, aura: DraconicAura) -> u32 {
        bonus(self.pack(), d, target, aura)
    }

    /// Bridge `d`'s Dragon Shaman aura state and *Double Draconic Aura* capacity onto a cloned
    /// [`EncounterLedger`].
    pub fn sync_draconic_aura_encounter_ledger(
        &self,
        d: &CharacterDraft,
    ) -> EngineResult<(EncounterLedger, DraconicAuraLedgerSync)> {
        let mut ledger = d.encounter_ledger.clone();
        let summary = sync_draconic_aura_to_ledger(self.pack(), d, &mut ledger)?;
        Ok((ledger, summary))
    }

    /// Activate `aura` directly inside `d.encounter_ledger` via `MechanismVm`, honoring
    /// `cap = 1` radio auto-replace or `cap = 2` (*Double Draconic Aura*) explicit eviction.
    pub fn activate_draconic_aura_ledger(
        &self,
        d: &CharacterDraft,
        aura: DraconicAura,
        evict_ids: &[String],
    ) -> EngineResult<DraconicAuraLedgerOutcome> {
        activate_draconic_aura_for_draft(self.pack(), d, aura, evict_ids)
    }

    /// Dismiss an active Draconic Aura directly inside `d.encounter_ledger`.
    pub fn dismiss_draconic_aura_ledger(
        &self,
        d: &CharacterDraft,
        aura: DraconicAura,
    ) -> EngineResult<EncounterLedger> {
        dismiss_draconic_aura_in_ledger(&d.encounter_ledger, &ActorId::new("self"), aura)
    }
}
