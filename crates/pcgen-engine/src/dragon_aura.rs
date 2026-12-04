//! PHB II pp.12-13: one self-origin aura, with dynamic range and recipients.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::{
    class_play::{ClassPlay, TargetPath},
    dragon_aura::DraconicAura,
    CompiledRulePack,
};

pub(crate) fn compatible_totem(pack: &CompiledRulePack, d: &CharacterDraft) -> bool {
    let Some(magic) = crate::magic::class_magic(pack, "Dragon Shaman") else {
        return false;
    };
    magic
        .choices
        .iter()
        .find(|rule| rule.options.iter().any(|option| option.breath.is_some()))
        .and_then(|rule| {
            d.choices
                .get(&rule.key)
                .and_then(|chosen| rule.options.iter().find(|option| option.value == *chosen))
        })
        .is_some_and(|option| {
            option.alignments.is_empty()
                || option
                    .alignments
                    .iter()
                    .any(|alignment| alignment.eq_ignore_ascii_case(&d.alignment))
        })
}
pub(crate) fn require_power(pack: &CompiledRulePack, d: &CharacterDraft) -> Result<(), String> {
    if d.level_in_class("Dragon Shaman") == 0 || !compatible_totem(pack, d) {
        return Err("Dragon Shaman powers require a currently alignment-compatible totem; changing an established totem requires its mentor ritual".into());
    }
    Ok(())
}
pub(crate) fn body_immune(
    pack: &CompiledRulePack,
    d: &CharacterDraft,
    target: &str,
    kind: pcgen_core::class_play::BodyImmunity,
) -> bool {
    target == "self"
        && d.level_in_class("Dragon Shaman") >= 4
        && compatible_totem(pack, d)
        && matches!(
            kind,
            pcgen_core::class_play::BodyImmunity::Sleep
                | pcgen_core::class_play::BodyImmunity::Paralysis
        )
}
pub(crate) fn conscious_source(state: &ClassPlay) -> bool {
    state
        .scene
        .actors
        .get("self")
        .is_some_and(|actor| !actor.dead && !actor.unconscious)
        && state
            .scene
            .health
            .get("self")
            .is_none_or(|hp| hp.current >= 0)
        && !["unconscious", "sleeping", "asleep"]
            .iter()
            .any(|name| crate::combat::condition(state, "self", name))
}
pub(crate) fn refresh(state: &mut ClassPlay) {
    if !conscious_source(state) {
        state.draconic.draconic_aura = None;
    }
}
pub(crate) fn adaptation(
    pack: &CompiledRulePack,
    d: &CharacterDraft,
) -> Option<pcgen_core::dragon_aura::DraconicAdaptation> {
    use pcgen_core::dragon_aura::DraconicAdaptation::*;
    if d.level_in_class("Dragon Shaman") < 3 || !compatible_totem(pack, d) {
        return None;
    }
    let magic = crate::magic::class_magic(pack, "Dragon Shaman")?;
    let totem = magic.choices.iter().find_map(|rule| {
        rule.options.iter().find(|option| {
            d.choices.get(&rule.key) == Some(&option.value) && option.breath.is_some()
        })
    })?;
    match totem.value.to_ascii_lowercase().as_str() {
        "black" | "bronze" | "gold" | "green" => Some(UnderwaterBreathing),
        "blue" => Some(Ventriloquism),
        "brass" => Some(EndureElements),
        "copper" => Some(SpiderClimb),
        "silver" => Some(FeatherFall),
        "red" => Some(RedSkillBonus),
        "white" => Some(IceWalking),
        _ => None,
    }
}
pub(crate) fn bonus(
    pack: &CompiledRulePack,
    d: &CharacterDraft,
    target: &str,
    aura: DraconicAura,
) -> u32 {
    let level = d.level_in_class("Dragon Shaman");
    if level == 0
        || d.class_play.draconic.draconic_aura != Some(aura)
        || !d.draconic_auras.contains(&aura)
        || !compatible_totem(pack, d)
    {
        return 0;
    }
    let Some(origin) = d.class_play.scene.actors.get("self") else {
        return 0;
    };
    let Some(recipient) = d.class_play.scene.actors.get(target) else {
        return 0;
    };
    if !conscious_source(&d.class_play) || recipient.dead {
        return 0;
    }
    if target != "self"
        && (!recipient.allied
            || crate::targeting::distance(origin, recipient) > 30
            || !matches!(recipient.path, TargetPath::Clear | TargetPath::Obscured)
            || crate::monk_actions::actor_plane(&d.class_play, "self")
                != crate::monk_actions::actor_plane(&d.class_play, target))
    {
        return 0;
    }
    (1 + level / 5).min(5)
}
pub(crate) fn skill_bonuses(
    pack: &CompiledRulePack,
    d: &CharacterDraft,
) -> Vec<crate::effects::TypedBonus> {
    let mut bonuses = Vec::new();
    if crate::dragon_adaptation::active(d, pcgen_core::dragon_aura::DraconicAdaptation::SpiderClimb)
    {
        bonuses.push(crate::effects::TypedBonus {
            target: "SKILL.Climb".into(),
            value: 8,
            bonus_type: Some("Racial".into()),
            stack_key: None,
        });
    }
    if adaptation(pack, d) == Some(pcgen_core::dragon_aura::DraconicAdaptation::RedSkillBonus) {
        for skill in ["Appraise", "Search"] {
            bonuses.push(crate::effects::TypedBonus {
                target: format!("SKILL.{skill}"),
                value: 5,
                bonus_type: Some("Competence".into()),
                stack_key: None,
            });
        }
    }
    for (aura, targets) in [
        (
            DraconicAura::Presence,
            vec!["SKILL.Bluff", "SKILL.Diplomacy", "SKILL.Intimidate"],
        ),
        (
            DraconicAura::Senses,
            vec!["SKILL.Listen", "SKILL.Spot", "INITIATIVE"],
        ),
    ] {
        let value = bonus(pack, d, "self", aura) as i32;
        if value > 0 {
            bonuses.extend(
                targets
                    .into_iter()
                    .map(|target| crate::effects::TypedBonus {
                        target: target.into(),
                        value,
                        bonus_type: None,
                        stack_key: None,
                    }),
            );
        }
    }
    bonuses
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
        recipients: std::collections::BTreeSet<String>,
    ) -> Result<PlayResult, String> {
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        let effect =
            adaptation(self.pack(), d).ok_or("Acquire a compatible Draconic Adaptation")?;
        if d.level_in_class("Dragon Shaman") < 13 || effect.spell_like().is_some() {
            return Err("This operation shares an extraordinary adaptation at Dragon Shaman 13+; spell-like sharing must be selected during its activation".into());
        }
        let origin = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register the Dragon Shaman")?;
        if !conscious_source(&d.class_play) || recipients.is_empty() || recipients.len() > 100 {
            return Err("A conscious source and one to 100 allied recipients are required".into());
        }
        for target in &recipients {
            let actor = d
                .class_play
                .scene
                .actors
                .get(target)
                .ok_or("Register each recipient")?;
            if target == "self"
                || actor.dead
                || !actor.allied
                || crate::targeting::distance(origin, actor) > 30
            {
                return Err(
                    "Select separate living allies within 30 feet when sharing begins".into(),
                );
            }
            crate::monk_actions::require_same_plane(&d.class_play, "self", target)?;
        }
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_swift(&mut state)?;
        state.draconic.shared_draconic_adaptation =
            Some(pcgen_core::dragon_aura::SharedDraconicAdaptation {
                adaptation: effect,
                recipients,
            });
        crate::feature_resolution::finish(state,true,vec![format!("Previous sharing, if any, rescinded as a free action. Shared extraordinary adaptation {effect:?}: one swift action, recipients selected within 30 feet. Continues until rescinded; no invented ongoing-distance expiry or supernatural classification.")])
    }
    pub fn rescind_draconic_adaptation(&self, d: &CharacterDraft) -> Result<PlayResult, String> {
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        if !d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .is_some_and(|turn| turn.own_turn_open)
        {
            return Err("Rescinding sharing requires a free action on the shaman's turn".into());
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
            return Err("No shared adaptation".into());
        }
        for key in &deliveries {
            if let Some(effect) = state.draconic.draconic_adaptation_effects.get_mut(key) {
                effect.sharing_rescinded = true;
            }
            if let Some(cast) = state.scene.cast_effects.get_mut(key) {
                cast.ended = true;
            }
        }
        crate::feature_resolution::finish(state,true,vec![format!("Shared adaptation rescinded as a free action: passive sharing {passive}, {} spell-like recipient deliveries ended. The shaman's own adaptation/effects remain; no costs refunded.",deliveries.len())])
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
    ) -> Result<CharacterDraft, String> {
        if d.build_history.is_some() {
            return Err(
                "Historical Dragon Shaman Skill Focus requires advancement-history integration"
                    .into(),
            );
        }
        let slot_levels = crate::bonus_feats::dragon_shaman_skill_focus_levels(self.pack());
        if !slot_levels.contains(&slot)
            || d.level_in_class("Dragon Shaman") < slot
            || !at_acquisition
            || d.dragon_skill_focus.contains_key(&slot)
        {
            return Err(format!(
                "Choose an acquired, unused Dragon Shaman Skill Focus slot at level {}",
                crate::bonus_feats::format_level_list(slot_levels, "or")
            ));
        }
        if slot_levels
            .iter()
            .copied()
            .any(|earlier| earlier < slot && !d.dragon_skill_focus.contains_key(&earlier))
        {
            return Err("Resolve earlier Dragon Shaman Skill Focus rewards before later slots; later choices cannot establish an earlier slot's eligibility".into());
        }
        if !compatible_totem(self.pack(), d) {
            return Err("Choose an alignment-compatible totem first".into());
        }
        let definition = self
            .pack()
            .skills
            .values()
            .find(|definition| {
                definition.name.eq_ignore_ascii_case(skill)
                    || definition.id.eq_ignore_ascii_case(skill)
            })
            .ok_or("Choose a catalog skill")?;
        let feat = self
            .pack()
            .entities
            .iter()
            .find(|entity| {
                entity.category == pcgen_core::EntityCategory::Feat
                    && entity.name.eq_ignore_ascii_case("Skill Focus")
            })
            .ok_or("Skill Focus is absent from the active feat catalog")?;
        let effects = self.apply_effects(d);
        let scout_slots = crate::bonus_feats::scout_bonus_feat_levels(self.pack());
        let mut focused = d
            .dragon_skill_focus
            .iter()
            .filter(|(level, _)| {
                slot_levels.contains(level) && d.level_in_class("Dragon Shaman") >= **level
            })
            .map(|(_, name)| name.to_ascii_lowercase())
            .collect::<std::collections::BTreeSet<_>>();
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
            return Err(
                "Bind existing Skill Focus skills before selecting another targeted acquisition"
                    .into(),
            );
        }
        if focused.contains(&definition.name.to_ascii_lowercase()) {
            return Err("Skill Focus cannot be selected twice for the same skill".into());
        }
        let magic = self
            .class_magic("Dragon Shaman")
            .ok_or("Dragon Shaman rules unavailable")?;
        let totem = magic
            .choices
            .iter()
            .find_map(|rule| {
                rule.options.iter().find(|option| {
                    d.choices.get(&rule.key) == Some(&option.value) && option.breath.is_some()
                })
            })
            .ok_or("Choose a totem")?;
        let expanded = totem
            .class_skills
            .iter()
            .all(|name| focused.contains(&name.to_ascii_lowercase()));
        if expanded {
            if !crate::effects::class_skill_names_for_class(self.pack(), d, "Dragon Shaman")
                .contains(&definition.name.to_ascii_lowercase())
            {
                return Err("After all totem skills have Skill Focus, choose another Dragon Shaman class skill".into());
            }
        } else if !totem
            .class_skills
            .iter()
            .any(|name| name.eq_ignore_ascii_case(&definition.name))
        {
            return Err("Choose one of the current totem's three class skills until all three have Skill Focus".into());
        }
        let mut updated = d.clone();
        updated
            .dragon_skill_focus
            .insert(slot, definition.name.clone());
        updated.class_play.revision = updated
            .class_play
            .revision
            .checked_add(1)
            .ok_or("Revision overflow")?;
        Ok(updated)
    }
    pub fn resolve_draconic_energy_shield(
        &self,
        d: &CharacterDraft,
        hit_id: &str,
        contact: pcgen_core::dragon_aura::EnergyShieldContact,
    ) -> Result<PlayResult, String> {
        let hit = d
            .class_play
            .combat
            .tactics
            .incoming_weapon_hits
            .get(hit_id)
            .ok_or("Select a recorded weapon hit")?;
        if hit.cancelled
            || hit.source != pcgen_core::tactics::PhysicalWeaponSource::Melee
            || hit.resolved_damage.is_none()
        {
            return Err(
                "Resolve a noncancelled melee hit before its Energy Shield retaliation".into(),
            );
        }
        let shield = hit
            .energy_shield
            .as_ref()
            .filter(|effect| !effect.resolved)
            .ok_or("No unresolved Energy Shield contact was captured for this hit")?;
        let mut state = d.class_play.clone();
        state
            .combat
            .tactics
            .incoming_weapon_hits
            .get_mut(hit_id)
            .and_then(|hit| hit.energy_shield.as_mut())
            .ok_or("Shield contact unavailable")?
            .resolved = true;
        let mut facts=vec![format!("Energy Shield contact {hit_id}: {contact:?}; captured {} {:?} damage. No action, attack roll, saving throw or spell resistance check; weapon DR does not reduce energy retaliation.",shield.damage,shield.energy)];
        if contact == pcgen_core::dragon_aura::EnergyShieldContact::ReachMeleeWeapon {
            facts.push("Reach melee weapon does not trigger this retaliation; contact closed without damage.".into());
            return crate::feature_resolution::finish(state, false, facts);
        }
        let protections = self.encounter_protections(d, &hit.attacker)?;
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
            &hit.attacker,
            amount,
            None,
            0,
            &mut facts,
        )?;
        crate::feature_resolution::finish(state, true, facts)
    }
    /// Self's actual turn start. Other recipients need their own turn ledger.
    pub fn resolve_draconic_vigor_turn(
        &self,
        d: &CharacterDraft,
        eligible_hit_point_loss: u32,
    ) -> Result<PlayResult, String> {
        let turn = d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .filter(|ledger| ledger.own_turn_open)
            .ok_or("Begin the actual own turn first")?;
        if d.class_play
            .draconic
            .draconic_vigor_last_turn
            .is_some_and(|prior| prior >= turn.turn)
        {
            return Err("Draconic Vigor already resolved for this own turn".into());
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
            return Err("Resolve Vigor at turn start before taking actions".into());
        }
        let hp = d
            .class_play
            .scene
            .health
            .get("self")
            .ok_or("Record self HP")?;
        let missing = hp
            .maximum
            .checked_sub(hp.current)
            .ok_or("HP deficit overflow")?
            .max(0);
        if i64::from(eligible_hit_point_loss) > missing {
            return Err("Eligible wounds exceed missing HP".into());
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
        let mut facts=vec![format!("Vigor turn {}: at-or-below-half-HP eligibility checked before healing; fast healing {rate}, eligible nonlethal healed {healed}, lethal healing {lethal}. Supplied eligible wounds exclude starvation, thirst and suffocation; no body-part regrowth. Elapsed time and repeated submissions cannot grant another turn's healing.",turn.turn)];
        if lethal > 0 {
            crate::encounter_health::apply_healing(
                &mut state,
                "self",
                i64::from(lethal),
                false,
                &mut facts,
            )?;
        }
        crate::feature_resolution::finish(state, rate > 0, facts)
    }
    pub fn learn_draconic_aura(
        &self,
        d: &CharacterDraft,
        aura: DraconicAura,
        at_acquisition: bool,
    ) -> Result<CharacterDraft, String> {
        let level = d.level_in_class("Dragon Shaman");
        if d.build_history.is_some() {
            return Err(
                "Historical aura acquisition requires advancement-history integration".into(),
            );
        }
        if level == 0 || !at_acquisition {
            return Err("Select a Draconic Aura when acquiring its known-aura capacity".into());
        }
        let limit = 3 + ((level.saturating_sub(1)) / 2).min(4);
        if d.draconic_auras.contains(&aura) || d.draconic_auras.len() >= limit as usize {
            return Err("Aura already known or known-aura capacity is full".into());
        }
        let mut updated = d.clone();
        updated.draconic_auras.insert(aura);
        updated.class_play.revision = updated
            .class_play
            .revision
            .checked_add(1)
            .ok_or("Revision overflow")?;
        Ok(updated)
    }
    pub fn activate_draconic_aura(
        &self,
        d: &CharacterDraft,
        aura: DraconicAura,
    ) -> Result<PlayResult, String> {
        crate::spellthief::require_supernatural_use(d, "self")?;
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register the Dragon Shaman")?;
        if actor.dead || !conscious_source(&d.class_play) {
            return Err("A conscious Dragon Shaman is required".into());
        }
        if d.level_in_class("Dragon Shaman") == 0
            || !d.draconic_auras.contains(&aura)
            || !compatible_totem(self.pack(), d)
        {
            return Err("Acquire this aura and select an alignment-compatible totem".into());
        }
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_swift(&mut state)?;
        state.draconic.draconic_aura = Some(aura);
        crate::feature_resolution::finish(state,true,vec![format!("Draconic Aura {aura:?}: swift action; replaces the previous aura. Self and allies within 30 feet and line of effect benefit. Unconsciousness or death ends the aura.")])
    }
    pub fn dismiss_draconic_aura(&self, d: &CharacterDraft) -> Result<PlayResult, String> {
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        if !d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .is_some_and(|turn| turn.own_turn_open)
        {
            return Err(
                "Voluntary aura dismissal requires the shaman's turn for its free action".into(),
            );
        }
        let mut state = d.class_play.clone();
        state
            .draconic
            .draconic_aura
            .take()
            .ok_or("No active Draconic Aura")?;
        crate::feature_resolution::finish(
            state,
            true,
            vec!["Draconic Aura dismissed as a free action.".into()],
        )
    }
    pub fn draconic_aura_bonus(&self, d: &CharacterDraft, target: &str, aura: DraconicAura) -> u32 {
        bonus(self.pack(), d, target, aura)
    }
}
