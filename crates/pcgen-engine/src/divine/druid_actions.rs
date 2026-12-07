//! Sources: SRD Druid / Wild Shape and Special Abilities / Alternate Form.
//! https://www.d20srd.org/srd/classes/druid.htm#wildShape
//! https://www.d20srd.org/srd/specialAbilities.htm#alternateForm
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::druid::{ShapeAnatomy, ShapeKind, ShapeSize, WildShapeForm, WildShapeState};
pub(crate) use pcgen_engine_core::play_queries::druid_actions::{
    active_shape, druid_abilities_available, druid_alignment_allows_abilities, equipment_is_melded,
};

pub(crate) fn wild_shape_daily_limit(level: u32, elemental: bool) -> (&'static str, u32) {
    if elemental {
        (
            "druid_elemental_shape",
            if level >= 20 {
                3
            } else if level >= 18 {
                2
            } else if level >= 16 {
                1
            } else {
                0
            },
        )
    } else {
        (
            "druid_wild_shape",
            [5, 6, 7, 10, 14, 18]
                .iter()
                .filter(|threshold| level >= **threshold)
                .count() as u32,
        )
    }
}

pub(crate) fn require_druid_power(d: &CharacterDraft) -> EngineResult<()> {
    if !druid_abilities_available(d) {
        return Err(EngineError::rule_failure(
            "Druid class abilities require an allowed neutral alignment; resolve ex-Druid standing and atonement before using them",
        ));
    }
    if d.encounter_ledger.is_druid_prohibited_equipment_worn()
        || d.class_play
            .divine
            .druid_equipment_uses
            .values()
            .any(|item| item.prohibited())
    {
        return Err(EngineError::rule_failure(
            "Prohibited armor or shield use prevents Druid casting and supernatural/spell-like class ability use",
        ));
    }
    if let Some(until) = d
        .encounter_ledger
        .druid_equipment_lockout_until()
        .filter(|until| *until > d.class_play.scene.encounter.seconds)
    {
        return Err(EngineError::rule_failure(format!(
            "Druid armor/shield violation lockout continues until encounter second {until}"
        )));
    }
    Ok(())
}

fn validate_wild_shape_form(
    level: u32,
    form: &WildShapeForm,
) -> EngineResult<(&ShapeAnatomy, &'static str, u32)> {
    if form.name.trim().is_empty() || form.source.trim().is_empty() || form.hit_dice == 0 {
        return Err(EngineError::invalid_input(
            "Supply a creature name, source and positive Hit Dice",
        ));
    }
    let physical = form.physical.as_ref().ok_or_else(|| {
        EngineError::missing_evidence("Record the form's physical ability scores")
    })?;
    if form.natural_attacks.len() > 20
        || form.natural_attacks.iter().any(|attack| {
            attack.name.trim().is_empty()
                || attack.count == 0
                || attack.count > 20
                || attack.dice_count == 0
                || attack.dice_count > 100
                || !(2..=100).contains(&attack.die_sides)
                || !(1..=20).contains(&attack.critical_range)
                || !(2..=10).contains(&attack.critical_multiplier)
                || attack.damage_types.is_empty()
                || attack.damage_types.iter().any(|kind| {
                    !matches!(
                        kind,
                        pcgen_core::combat::WeaponTrait::Bludgeoning
                            | pcgen_core::combat::WeaponTrait::Piercing
                            | pcgen_core::combat::WeaponTrait::Slashing
                    )
                })
        })
    {
        return Err(EngineError::invalid_input(
            "Invalid natural attack profile; record physical damage types, dice, count and critical profile",
        ));
    }
    let anatomy = form.anatomy.as_ref().ok_or_else(|| {
        EngineError::missing_evidence("Record the form's natural armor and reach")
    })?;
    let movement = form
        .movement
        .as_ref()
        .ok_or_else(|| EngineError::missing_evidence("Record the form's movement speeds"))?;
    if movement.speeds.is_empty() || movement.speeds.values().any(|feet| *feet > 10000) {
        return Err(EngineError::invalid_input(
            "Record at least one movement mode; speeds must be at most 10,000 feet",
        ));
    }
    let flies = movement
        .speeds
        .get(&pcgen_core::druid::ShapeMovementMode::Fly)
        .is_some_and(|feet| *feet > 0);
    if flies != movement.flight_maneuverability.is_some() {
        return Err(EngineError::invalid_input(
            "Record flight maneuverability exactly when the form has a positive fly speed",
        ));
    }
    if anatomy.natural_armor > 100 || anatomy.reach_feet > 100 || anatomy.reach_feet % 5 != 0 {
        return Err(EngineError::invalid_input(
            "Natural armor must be at most 100 and reach a multiple of five feet from 0 to 100",
        ));
    }
    if [physical.strength, physical.dexterity, physical.constitution]
        .iter()
        .any(|score| !(1..=100).contains(score))
    {
        return Err(EngineError::invalid_input(
            "Form physical scores must be between 1 and 100",
        ));
    }
    if !form.familiar || form.templated || form.hit_dice > level {
        return Err(EngineError::rule_failure(
            "Wild Shape requires a familiar, untemplated creature with HD no greater than Druid level",
        ));
    }
    let elemental = form.kind.elemental();
    let size_allowed = if elemental {
        level >= 16
            && (matches!(
                form.size,
                ShapeSize::Small | ShapeSize::Medium | ShapeSize::Large
            ) || level >= 20 && form.size == ShapeSize::Huge)
    } else {
        (form.kind == ShapeKind::Animal || form.kind == ShapeKind::Plant && level >= 12)
            && match form.size {
                ShapeSize::Small | ShapeSize::Medium => true,
                ShapeSize::Large => level >= 8,
                ShapeSize::Tiny => level >= 11,
                ShapeSize::Huge => level >= 15,
            }
    };
    if !size_allowed {
        return Err(EngineError::rule_failure(
            "The selected form type or size is unavailable at this Druid level",
        ));
    }
    let (resource, limit) = wild_shape_daily_limit(level, elemental);
    Ok((anatomy, resource, limit))
}

impl Engine {
    /// Forward advancement only; existing class history is not removed.
    pub fn require_druid_advancement(&self, d: &CharacterDraft, class: &str) -> EngineResult<()> {
        if !class.eq_ignore_ascii_case("Druid") {
            return Ok(());
        }
        let current = d.materialized()?;
        if !druid_abilities_available(&current) {
            return Err(EngineError::rule_failure(
                "Cannot gain a Druid level while standing is lost or alignment is prohibited; record appropriate atonement first",
            ));
        }
        Ok(())
    }

    pub fn record_druid_fall(
        &self,
        d: &CharacterDraft,
        reason: pcgen_core::druid::DruidFallReason,
        note: &str,
    ) -> EngineResult<PlayResult> {
        if note.trim().is_empty() || note.len() > 4000 {
            return Err(EngineError::invalid_input(
                "Record an adjudicated Druid loss with a source note and no existing unresolved loss",
            ));
        }
        if d.level_in_class("Druid") == 0 || d.class_play.divine.druid_fall.is_some() {
            return Err(EngineError::rule_failure(
                "Record an adjudicated Druid loss with a source note and no existing unresolved loss",
            ));
        }
        if reason == pcgen_core::druid::DruidFallReason::ProhibitedAlignment
            && druid_alignment_allows_abilities(d)
        {
            return Err(EngineError::rule_failure(
                "Update the actual prohibited alignment before recording this cause",
            ));
        }
        let mut state = d.class_play.clone();
        state.divine.druid_fall = Some(pcgen_core::druid::DruidFall {
            reason,
            source_note: note.trim().into(),
            recorded_at: state.scene.encounter.seconds,
        });
        self.reopen_class_immune_stench(d, &mut state)?;
        crate::feature_resolution::finish(
            state,
            true,
            vec!["Druid loss recorded. Returning to an allowed alignment alone does not clear this record. Existing resources, gear, form and companion records are retained for explicit source-aware resolution.".into()],
        )
    }
    pub fn record_druid_atonement(
        &self,
        d: &CharacterDraft,
        note: &str,
        completed: bool,
    ) -> EngineResult<PlayResult> {
        if !completed || note.trim().is_empty() || note.len() > 4000 {
            return Err(EngineError::invalid_input(
                "Restore an allowed alignment and record the completed appropriate atonement with its source",
            ));
        }
        if !druid_alignment_allows_abilities(d) {
            return Err(EngineError::rule_failure(
                "Restore an allowed alignment and record the completed appropriate atonement with its source",
            ));
        }
        let mut state = d.class_play.clone();
        let fall = state
            .divine
            .druid_fall
            .take()
            .ok_or_else(|| EngineError::rule_failure("No Druid loss awaits atonement"))?;
        state
            .divine
            .druid_atonements
            .push(pcgen_core::druid::DruidAtonement {
                fall,
                resolution_note: note.trim().into(),
                recorded_at: state.scene.encounter.seconds,
            });
        crate::feature_resolution::finish(
            state,
            true,
            vec!["Completed Druid atonement recorded; native standing gates are restored without resetting resources or completing a companion ceremony. This imports the adjudicated ritual, not a free Atonement casting.".into()],
        )
    }

    pub fn record_druid_equipment_use(
        &self,
        d: &CharacterDraft,
        item: &str,
        evidence: pcgen_core::druid::DruidEquipmentUse,
    ) -> EngineResult<PlayResult> {
        if item.trim().is_empty()
            || item.len() > 500
            || evidence.source.trim().is_empty()
            || evidence.source.len() > 4000
        {
            return Err(EngineError::invalid_input(
                "Require Druid levels, an item identity and a bounded source for its actual material/use facts",
            ));
        }
        if d.level_in_class("Druid") == 0 {
            return Err(EngineError::rule_failure(
                "Require Druid levels, an item identity and a bounded source for its actual material/use facts",
            ));
        }
        let key = item.trim().to_ascii_lowercase();
        if d.class_play.divine.druid_equipment_uses.len() >= 1000
            && !d.class_play.divine.druid_equipment_uses.contains_key(&key)
        {
            return Err(EngineError::invalid_input(
                "At most 1000 Druid equipment evidence records are supported",
            ));
        }
        if d.class_play.divine.druid_equipment_uses.get(&key) == Some(&evidence) {
            return Err(EngineError::rule_failure(
                "This exact equipment evidence is already recorded",
            ));
        }
        let before = d
            .class_play
            .divine
            .druid_equipment_uses
            .values()
            .any(|item| item.prohibited());
        let mut state = d.class_play.clone();
        let mut ledger = d.encounter_ledger.clone();
        state.divine.druid_equipment_uses.insert(key, evidence);
        let after = state
            .divine
            .druid_equipment_uses
            .values()
            .any(|item| item.prohibited());
        if before && !after {
            let until = state
                .scene
                .encounter
                .seconds
                .checked_add(86400)
                .ok_or_else(|| EngineError::overflow("Druid equipment lockout time overflow"))?;
            let next_until = ledger
                .druid_equipment_lockout_until()
                .unwrap_or(0)
                .max(until);
            ledger.set_druid_equipment_lockout_until(Some(next_until));
        }
        crate::feature_resolution::finish_ledger(
            state,
            ledger,
            true,
            vec![format!(
                "Druid equipment evidence updated for {item}; prohibited use from recorded items {after}. Metal worn armor and nonwood shields trigger the core restriction. Ending the last recorded violation starts its 24-hour aftermath; any independent aggregate violation remains active. Inventory and don/doff actions are not changed."
            )],
        )
    }
    /// Record an already resolved equipment transition, not a free don/doff.
    pub fn record_druid_prohibited_equipment(
        &self,
        d: &CharacterDraft,
        worn: bool,
    ) -> EngineResult<PlayResult> {
        if d.level_in_class("Druid") == 0 {
            return Err(EngineError::rule_failure(
                "This equipment restriction requires Druid levels",
            ));
        }
        if worn == d.encounter_ledger.is_druid_prohibited_equipment_worn() {
            return Err(EngineError::rule_failure(
                "Record an actual change in prohibited armor/shield use",
            ));
        }
        let state = d.class_play.clone();
        let mut ledger = d.encounter_ledger.clone();
        ledger.set_druid_prohibited_equipment_worn(worn);
        if !worn {
            let until = state
                .scene
                .encounter
                .seconds
                .checked_add(86400)
                .ok_or_else(|| EngineError::overflow("Druid equipment lockout time overflow"))?;
            let next_until = ledger
                .druid_equipment_lockout_until()
                .unwrap_or(0)
                .max(until);
            ledger.set_druid_equipment_lockout_until(Some(next_until));
        }
        crate::feature_resolution::finish_ledger(
            state,
            ledger,
            true,
            vec![if worn {
                "Prohibited armor/shield use recorded: Druid casting and supernatural/spell-like class ability activation are blocked while it continues and for 24 hours after removal. This records an externally resolved equipment event; it does not equip an item or grant a free action.".into()
            } else {
                "All prohibited armor/shield use ended: the native Druid power lockout persists for 24 hours from this encounter timestamp; daily resource refresh cannot clear it.".into()
            }],
        )
    }
    /// SRD Druid, A Thousand Faces; Disguise Self. Physical alteration of
    /// the body only: no glamer, no illusion disbelief and no changed equipment.
    pub fn change_thousand_faces(
        &self,
        d: &CharacterDraft,
        appearance: pcgen_core::druid::ThousandFacesAppearance,
    ) -> EngineResult<PlayResult> {
        let mut next_ledger = d.encounter_ledger.clone();
        crate::primitives::timed::sync_ledger_clock_from_seconds(
            &mut next_ledger,
            d.class_play.scene.encounter.seconds,
        )?;
        let self_actor = pcgen_core::mechanisms::ActorId::new("self");
        crate::necromancy::ledger::require_no_druid_armor_lockout(&next_ledger, &self_actor)?;
        if crate::necromancy::ledger::is_wild_shape_active_in_ledger(&next_ledger, &self_actor) {
            return Err(EngineError::rule_failure(
                "A Thousand Faces requires Druid 13 and the natural form",
            ));
        }
        require_druid_power(d)?;
        crate::native_charge::require_ordinary_action(d)?;
        crate::monk_actions::require_action_available(d)?;
        if d.level_in_class("Druid") < 13 || active_shape(d).is_some() {
            return Err(EngineError::rule_failure(
                "A Thousand Faces requires Druid 13 and the natural form",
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
                "A conscious, unfascinated druid is required",
            ));
        }
        if appearance.description.trim().is_empty()
            || appearance.description.len() > 4000
            || !(-12..=12).contains(&appearance.height_change_inches)
            || !appearance.same_body_type
        {
            return Err(EngineError::invalid_input(
                "Describe the new body appearance, keep the same body type and limit height changes to twelve inches",
            ));
        }
        // Default effective caster level of a supernatural ability is total HD.
        let expires = d
            .class_play
            .scene
            .encounter
            .seconds
            .checked_add(u64::from(d.total_level()) * 600)
            .ok_or_else(|| EngineError::overflow("Time overflow"))?;
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_standard_action(&mut state, &d.encounter_ledger)?;
        state.divine.thousand_faces = Some(pcgen_core::druid::ThousandFacesState {
            appearance,
            expires,
        });
        let mut play = crate::feature_resolution::finish(
            state,
            true,
            vec![
                format!("A Thousand Faces: body appearance changed until second {expires}; standard action, no daily use spent."),
                "Physical appearance only: possessions, voice, abilities and mannerisms are unchanged. No illusion-disbelief save. Suppressed outside natural form.".into(),
            ],
        )?;
        crate::necromancy::ledger::sync_divine_to_ledger(self, d, &play.state, &mut next_ledger)?;
        play.ledger = Some(next_ledger);
        Ok(play)
    }

    pub fn end_thousand_faces(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        let mut next_ledger = d.encounter_ledger.clone();
        crate::primitives::timed::sync_ledger_clock_from_seconds(
            &mut next_ledger,
            d.class_play.scene.encounter.seconds,
        )?;
        let self_actor = pcgen_core::mechanisms::ActorId::new("self");
        crate::necromancy::ledger::require_no_druid_armor_lockout(&next_ledger, &self_actor)?;
        if crate::necromancy::ledger::is_wild_shape_active_in_ledger(&next_ledger, &self_actor) {
            return Err(EngineError::rule_failure(
                "Voluntary A Thousand Faces alteration requires Druid 13 in natural form",
            ));
        }
        let clock_key = pcgen_core::encounter_ledger::ClockInstanceKey::new(
            self_actor.clone(),
            crate::necromancy::ledger::THOUSAND_FACES_CLOCK_ID,
        );
        if next_ledger.sustained_clocks.contains_key(&clock_key)
            && !crate::necromancy::ledger::is_thousand_faces_active_in_ledger(
                &next_ledger,
                &self_actor,
            )
        {
            return Err(EngineError::rule_failure(
                "No active A Thousand Faces alteration is recorded in EncounterLedger",
            ));
        }
        require_druid_power(d)?;
        crate::native_charge::require_ordinary_action(d)?;
        crate::monk_actions::require_action_available(d)?;
        if d.level_in_class("Druid") < 13 || active_shape(d).is_some() {
            return Err(EngineError::rule_failure(
                "Voluntary A Thousand Faces alteration requires Druid 13 in natural form",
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
                "A conscious, unfascinated druid is required for voluntary restoration",
            ));
        }
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_standard_action(&mut state, &d.encounter_ledger)?;
        state.divine.thousand_faces.take().ok_or_else(|| {
            EngineError::rule_failure("No A Thousand Faces alteration is recorded")
        })?;
        let mut play = crate::feature_resolution::finish(
            state,
            true,
            vec!["A Thousand Faces voluntarily ended as a standard action; natural appearance restored. Automatic expiration does not spend this action.".into()],
        )?;
        crate::necromancy::ledger::sync_divine_to_ledger(self, d, &play.state, &mut next_ledger)?;
        play.ledger = Some(next_ledger);
        Ok(play)
    }

    /// Natural-only attack routine. No manufactured weapon or touch spell is
    /// delivered. Additional attacks from BAB are never generated.
    pub fn wild_shape_attacks(
        &self,
        d: &CharacterDraft,
        attacks: &[pcgen_core::druid::ShapeStrike],
        full_attack: bool,
    ) -> EngineResult<PlayResult> {
        crate::native_charge::require_attack_action(d)?;
        crate::monk_actions::require_action_available(d)?;
        let shape =
            active_shape(d).ok_or_else(|| EngineError::rule_failure("No active Wild Shape"))?;
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        if actor.dead || actor.unconscious {
            return Err(EngineError::rule_failure(
                "A conscious attacker is required",
            ));
        }
        if attacks.is_empty() || attacks.len() > 400 || !full_attack && attacks.len() != 1 {
            return Err(EngineError::invalid_input(
                "A standard attack uses one natural weapon; a full attack must fit the form's attack counts",
            ));
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let multiattack = snapshot
            .active_abilities
            .iter()
            .any(|name| name.eq_ignore_ascii_case("multiattack"));
        let sole_weapon = shape
            .form
            .natural_attacks
            .iter()
            .map(|attack| attack.count)
            .sum::<u32>()
            == 1;
        let mut used = std::collections::BTreeMap::<usize, u32>::new();
        let mut working = d.clone();
        if full_attack {
            crate::reactive_actions::spend_full_round_action(
                &mut working.class_play,
                &working.encounter_ledger,
            )?;
        } else {
            crate::reactive_actions::spend_standard_action(
                &mut working.class_play,
                &working.encounter_ledger,
            )?;
        }
        let mut facts = vec![if full_attack {
            "Natural weapons: full attack; unused attacks are forfeited.".into()
        } else {
            "Natural weapon: one standard attack.".into()
        }];
        let mut any_hit = false;
        for attack in attacks {
            let profile = shape
                .form
                .natural_attacks
                .get(attack.attack_index)
                .ok_or_else(|| EngineError::invalid_input("Unknown form natural attack"))?;
            let count = used.entry(attack.attack_index).or_default();
            *count += 1;
            if *count > profile.count {
                return Err(EngineError::rule_failure(
                    "This natural weapon's attack count is exhausted",
                ));
            }
            let mut equipment =
                pcgen_core::EquipmentDefinition::new("wild_shape_natural_attack", &profile.name);
            equipment.damage = Some(format!("{}d{}", profile.dice_count, profile.die_sides));
            equipment.crit_range = Some(profile.critical_range as i32);
            equipment.crit_mult = Some(format!("x{}", profile.critical_multiplier));
            equipment.type_tags = profile
                .damage_types
                .iter()
                .map(|kind| {
                    match kind {
                        pcgen_core::combat::WeaponTrait::Bludgeoning => "Bludgeoning",
                        pcgen_core::combat::WeaponTrait::Piercing => "Piercing",
                        pcgen_core::combat::WeaponTrait::Slashing => "Slashing",
                        _ => "Unsupported",
                    }
                    .into()
                })
                .collect();
            let setup = pcgen_core::combat::WeaponSetup {
                equipment: equipment.id.clone(),
                enhancement: 0,
                material: pcgen_core::combat::WeaponMaterial::Ordinary,
                masterwork: false,
                two_handed: false,
                alignments: vec![],
            };
            let penalty = if profile.primary {
                0
            } else if multiattack {
                2
            } else {
                5
            };
            let outcome = self.weapon_hit_with_delivery(
                &working,
                &crate::combat::WeaponDeliveryContext {
                    strike: &attack.strike,
                    iterative: penalty,
                    flurry_attack: false,
                    setup: &setup,
                    eq: &equipment,
                    manufactured_off_hand: false,
                    natural: Some((profile.primary, sole_weapon)),
                    ranged: None,
                },
            )?;
            working.class_play = outcome.state;
            if let Some(ledger) = outcome.ledger {
                working.encounter_ledger = ledger;
            }
            any_hit |= outcome.hit;
            facts.extend(outcome.facts);
        }
        crate::feature_resolution::finish_ledger(
            working.class_play,
            working.encounter_ledger,
            any_hit,
            facts,
        )
    }

    /// Natural Spell replaces components, not ordinary speech or item use.
    /// Missing component facts remain unknown rather than silently absent.
    pub(crate) fn require_shape_spell_components(
        &self,
        d: &CharacterDraft,
        profile: &pcgen_core::magic::SpellProfile,
        metamagic: &[pcgen_core::magic::SpellRule],
        abilities: &std::collections::BTreeSet<String>,
    ) -> EngineResult<()> {
        let Some(shape) = active_shape(d) else {
            return Ok(());
        };
        let anatomy = shape
            .form
            .anatomy
            .as_ref()
            .ok_or_else(|| EngineError::missing_evidence("Shape anatomy is unavailable"))?;
        let natural_spell = abilities
            .iter()
            .any(|key| key.eq_ignore_ascii_case("natural_spell"))
            && self
                .evaluate(d)
                .stats
                .get("WIS")
                .is_some_and(|wisdom| *wisdom >= 13);
        if natural_spell {
            return Ok(());
        }
        let speaks = shape.form.kind != ShapeKind::Animal && anatomy.intelligible_speech;
        if !speaks && !metamagic.contains(&pcgen_core::magic::SpellRule::Silent) {
            match profile.verbal {
                Some(false) => {}
                Some(true) => {
                    return Err(EngineError::rule_failure(
                        "This Wild Shape cannot supply the spell's verbal component",
                    ));
                }
                None => {
                    return Err(EngineError::missing_evidence(
                        "Verbal component data is required to cast in this Wild Shape without Natural Spell or Silent Spell",
                    ));
                }
            }
        }
        if !anatomy.humanlike_hands && !metamagic.contains(&pcgen_core::magic::SpellRule::Still) {
            match profile.somatic {
                Some(false) => {}
                Some(true) => {
                    return Err(EngineError::rule_failure(
                        "This Wild Shape lacks the humanlike hands required for somatic components",
                    ));
                }
                None => {
                    return Err(EngineError::missing_evidence(
                        "Somatic component data is required to cast in this Wild Shape without Natural Spell or Still Spell",
                    ));
                }
            }
        }
        Ok(())
    }

    pub(crate) fn require_shape_trigger_item(&self, d: &CharacterDraft) -> EngineResult<()> {
        if let Some(shape) = active_shape(d) {
            let anatomy = shape
                .form
                .anatomy
                .as_ref()
                .ok_or_else(|| EngineError::missing_evidence("Shape anatomy is unavailable"))?;
            if shape.form.kind == ShapeKind::Animal
                || !anatomy.intelligible_speech
                || !anatomy.can_use_trigger_items
            {
                return Err(EngineError::rule_failure(
                    "This form cannot speak the trigger word or use the device; Natural Spell does not grant magic-item use",
                ));
            }
        }
        Ok(())
    }

    /// Native qualification, resource, physical-profile and healing transition.
    /// Melded gear and granted attacks/abilities still need their own consumers.
    pub fn start_wild_shape(
        &self,
        d: &CharacterDraft,
        form: WildShapeForm,
    ) -> EngineResult<PlayResult> {
        let mut next_ledger = d.encounter_ledger.clone();
        crate::primitives::timed::sync_ledger_clock_from_seconds(
            &mut next_ledger,
            d.class_play.scene.encounter.seconds,
        )?;
        let self_actor = pcgen_core::mechanisms::ActorId::new("self");
        crate::necromancy::ledger::require_no_druid_armor_lockout(&next_ledger, &self_actor)?;
        let pool_id = pcgen_core::mechanisms::PoolId::new(if form.kind.elemental() {
            crate::necromancy::ledger::ELEMENTAL_SHAPE_POOL_ID
        } else {
            crate::necromancy::ledger::WILD_SHAPE_POOL_ID
        });
        let ledger_spent = crate::necromancy::ledger::require_ledger_pool_available(
            &next_ledger,
            &self_actor,
            &pool_id,
            "No uses remain in this Wild Shape daily pool",
        )?;
        crate::spellthief::require_supernatural_use(d, "self")?;
        require_druid_power(d)?;
        crate::native_charge::require_ordinary_action(d)?;
        crate::monk_actions::require_action_available(d)?;
        let level = d.level_in_class("Druid");
        if level < 5 {
            return Err(EngineError::rule_failure(
                "Wild Shape requires Druid level 5",
            ));
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self first"))?;
        if actor.dead || actor.unconscious || crate::bard::fascinated(d, "self") {
            return Err(EngineError::rule_failure(
                "A conscious, unfascinated druid is required",
            ));
        }
        let (anatomy, resource, limit) = validate_wild_shape_form(level, &form)?;
        let aquatic_form = anatomy.aquatic;
        let reach_feet = anatomy.reach_feet;
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_standard_action(&mut state, &d.encounter_ledger)?;
        let spent = state
            .scene
            .resources
            .daily
            .entry(resource.into())
            .or_default();
        if let Some(ledger_used) = ledger_spent {
            *spent = (*spent).max(ledger_used);
        }
        if *spent >= limit {
            return Err(EngineError::rule_failure(
                "No uses remain in this Wild Shape daily pool",
            ));
        }
        *spent += 1;
        let started = state.scene.encounter.seconds;
        let expires = started
            .checked_add(u64::from(level) * 3600)
            .ok_or_else(|| EngineError::overflow("Time overflow"))?;
        let name = form.name.clone();
        let mut facts = Vec::new();
        crate::encounter_health::apply_healing(
            &mut state,
            "self",
            i64::from(d.total_level()),
            false,
            &mut facts,
        )?;
        let natural_geometry = state
            .divine
            .wild_shape
            .as_ref()
            .and_then(|shape| shape.natural_geometry.clone())
            .unwrap_or(pcgen_core::druid::NaturalGeometry {
                space: actor.space,
                reach_feet: actor.touch_reach_feet,
            });
        if state
            .divine
            .wild_shape
            .as_ref()
            .is_some_and(|shape| shape.added_aquatic)
        {
            if let Some(subtypes) = state.scene.actor_subtypes.get_mut("self") {
                subtypes.retain(|name| !name.eq_ignore_ascii_case("aquatic"));
            }
        }
        let subtypes = state.scene.actor_subtypes.entry("self".into()).or_default();
        let added_aquatic = aquatic_form
            && !subtypes
                .iter()
                .any(|name| name.eq_ignore_ascii_case("aquatic"));
        if added_aquatic {
            subtypes.push("aquatic".into());
        }
        let scene = state
            .scene
            .actors
            .get_mut("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self first"))?;
        scene.space = match form.size {
            ShapeSize::Large => 2,
            ShapeSize::Huge => 3,
            _ => 1,
        };
        scene.touch_reach_feet = reach_feet;
        let mut melded_equipment = state
            .divine
            .wild_shape
            .as_ref()
            .map(|shape| shape.melded_equipment.clone())
            .unwrap_or_default();
        for item in &d.equipment {
            if !melded_equipment
                .iter()
                .any(|name| name.eq_ignore_ascii_case(item))
            {
                melded_equipment.push(item.clone());
            }
        }
        next_ledger.set_wild_shape_end_source(None);
        state.divine.wild_shape = Some(WildShapeState {
            form,
            started,
            expires,
            natural_geometry: Some(natural_geometry),
            melded_equipment,
            added_aquatic,
        });
        facts.extend([
            format!("Wild Shape: {name}, until encounter second {expires}; one {resource} use spent. Standard action; no opportunity provoked."),
            "Physical scores, size, natural armor and reach use the new form; mental scores and original-form hit points are retained. Carried equipment melds and its equipment effects stop. Recorded natural weapons use the native natural-attack routine; elemental abilities require their own supported execution paths.".into(),
        ]);
        let mut play = crate::feature_resolution::finish(state, true, facts)?;
        crate::necromancy::ledger::sync_divine_to_ledger(self, d, &play.state, &mut next_ledger)?;
        play.ledger = Some(next_ledger);
        Ok(play)
    }

    /// Import a source-adjudicated forced return; this is not a voluntary use.
    pub fn record_wild_shape_forced_return(
        &self,
        d: &CharacterDraft,
        source: &str,
        natural_space_clear: bool,
    ) -> EngineResult<PlayResult> {
        if source.trim().is_empty() || source.len() > 2000 || !natural_space_clear {
            return Err(EngineError::invalid_input(
                "Record the forced-return source and confirm clear space for the natural form",
            ));
        }
        let mut state = d.class_play.clone();
        let mut next_ledger = d.encounter_ledger.clone();
        let shape = state
            .divine
            .wild_shape
            .take()
            .ok_or_else(|| EngineError::rule_failure("No Wild Shape is recorded"))?;
        restore_geometry(&mut state, &shape);
        next_ledger.set_wild_shape_end_source(Some(source.trim()));
        let mut play = crate::feature_resolution::finish(
            state,
            true,
            vec![format!(
                "Forced Wild Shape return recorded: {source}. Natural geometry and previously melded equipment become available; no action, healing or use refund is granted. New equipment worn in the assumed form still requires its existing handling path."
            )],
        )?;
        crate::necromancy::ledger::sync_divine_to_ledger(self, d, &play.state, &mut next_ledger)?;
        play.ledger = Some(next_ledger);
        Ok(play)
    }
    pub fn end_wild_shape(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        let mut next_ledger = d.encounter_ledger.clone();
        crate::primitives::timed::sync_ledger_clock_from_seconds(
            &mut next_ledger,
            d.class_play.scene.encounter.seconds,
        )?;
        let self_actor = pcgen_core::mechanisms::ActorId::new("self");
        crate::necromancy::ledger::require_no_druid_armor_lockout(&next_ledger, &self_actor)?;
        let clock_key = pcgen_core::encounter_ledger::ClockInstanceKey::new(
            self_actor.clone(),
            crate::necromancy::ledger::WILD_SHAPE_CLOCK_ID,
        );
        if next_ledger.sustained_clocks.contains_key(&clock_key)
            && !crate::necromancy::ledger::is_wild_shape_active_in_ledger(&next_ledger, &self_actor)
        {
            return Err(EngineError::rule_failure(
                "No active Wild Shape is recorded in EncounterLedger",
            ));
        }
        crate::spellthief::require_supernatural_use(d, "self")?;
        require_druid_power(d)?;
        crate::native_charge::require_ordinary_action(d)?;
        crate::monk_actions::require_action_available(d)?;
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self first"))?;
        if actor.dead || actor.unconscious || crate::bard::fascinated(d, "self") {
            return Err(EngineError::rule_failure(
                "A conscious, unfascinated druid is required for voluntary reversion",
            ));
        }
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_standard_action(&mut state, &d.encounter_ledger)?;
        let shape = state
            .divine
            .wild_shape
            .take()
            .ok_or_else(|| EngineError::rule_failure("No Wild Shape is recorded"))?;
        restore_geometry(&mut state, &shape);
        let mut play = crate::feature_resolution::finish(
            state,
            true,
            vec!["Returned to natural form as a standard action; no use refunded and no opportunity provoked.".into()],
        )?;
        crate::necromancy::ledger::sync_divine_to_ledger(self, d, &play.state, &mut next_ledger)?;
        play.ledger = Some(next_ledger);
        Ok(play)
    }
}

pub(crate) fn refresh(state: &mut pcgen_core::class_play::ClassPlay) {
    crate::hexblade_familiar::refresh_touch_designation(state);
    crate::animal_companion::refresh_shared_spells(state);
    if state
        .scene
        .actors
        .get("self")
        .is_some_and(|actor| actor.dead || actor.unconscious)
    {
        state.companions.companion_ceremony = None;
    }
    if state
        .divine
        .thousand_faces
        .as_ref()
        .is_some_and(|effect| effect.expires <= state.scene.encounter.seconds)
    {
        state.divine.thousand_faces = None;
    }
    if state
        .divine
        .wild_shape
        .as_ref()
        .is_some_and(|shape| shape.expires <= state.scene.encounter.seconds)
        || state
            .scene
            .actors
            .get("self")
            .is_some_and(|actor| actor.dead)
    {
        if let Some(shape) = state.divine.wild_shape.take() {
            restore_geometry(state, &shape);
        }
    }
}
fn restore_geometry(state: &mut pcgen_core::class_play::ClassPlay, shape: &WildShapeState) {
    if shape.added_aquatic {
        if let Some(subtypes) = state.scene.actor_subtypes.get_mut("self") {
            subtypes.retain(|name| !name.eq_ignore_ascii_case("aquatic"));
        }
    }
    if let (Some(actor), Some(natural)) = (
        state.scene.actors.get_mut("self"),
        shape.natural_geometry.as_ref(),
    ) {
        actor.space = natural.space;
        actor.touch_reach_feet = natural.reach_feet;
    }
}
