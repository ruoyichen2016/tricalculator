use super::{find_class, policy_dc_ability, AccessibleSpell};
use crate::{CharacterDraft, CharacterSnapshot, EffectState, Engine, EngineError, EngineResult};
use pcgen_core::magic::{CastRequest, SpellRule};
use pcgen_core::{ClassDefinition, SpellDefinition, SpellPowerType};
use std::borrow::Cow;

pub(super) struct CastAccessContext<'a> {
    pub(super) spirit_retrieved: Option<pcgen_core::spirit_shaman::RetrievedSpiritSpell>,
    pub(super) access: AccessibleSpell,
    pub(super) spell: &'a SpellDefinition,
    pub(super) class: Cow<'a, ClassDefinition>,
    pub(super) permanent_modifications: Vec<SpellRule>,
    pub(super) state: EffectState,
}

pub(super) struct CasterStatsContext {
    pub(super) snapshot: CharacterSnapshot,
    pub(super) score: i32,
    pub(super) modifier: i32,
    pub(super) dc_modifier: i32,
    pub(super) caster_level: i32,
}

impl Engine {
    pub(super) fn validate_cast_preconditions(
        &self,
        draft: &CharacterDraft,
        request: &CastRequest,
    ) -> EngineResult<Option<pcgen_core::spirit_shaman::RetrievedSpiritSpell>> {
        let spirit_retrieved = if request.class_id.eq_ignore_ascii_case("Spirit Shaman") {
            Some(
                crate::spirit_shaman::retrieved_cast(draft, request)
                    .map_err(EngineError::from_legacy)?,
            )
        } else {
            None
        };
        if request.class_id.eq_ignore_ascii_case("Druid") {
            crate::druid_actions::require_druid_power(draft).map_err(EngineError::rule_failure)?;
        }
        self.require_wu_jen_taboo_spellcasting(draft)
            .map_err(EngineError::rule_failure)?;
        if draft
            .class_play
            .arcane
            .one_round_castings
            .values()
            .any(|casting| !casting.completed && casting.ended.is_none())
        {
            return Err(EngineError::rule_failure(
                "Finish or explicitly abandon the pending one-round spell before casting another spell",
            ));
        }
        if crate::combat::condition(&draft.class_play, "self", "fascinated") {
            return Err(EngineError::rule_failure(
                "Cannot take this action while fascinated",
            ));
        }
        if crate::bard::music_performing(draft) {
            return Err(EngineError::rule_failure(
                "Cannot cast or activate this item while performing bardic music",
            ));
        }
        if draft.class_play.scene.encounter.rage.is_some() {
            return Err(EngineError::rule_failure("Cannot cast spells while raging"));
        }
        Ok(spirit_retrieved)
    }

    pub(super) fn resolve_cast_access_and_components<'a>(
        &'a self,
        draft: &CharacterDraft,
        request: &CastRequest,
        spirit_retrieved: Option<pcgen_core::spirit_shaman::RetrievedSpiritSpell>,
        domain_payment: Option<&crate::spontaneous_domain::DomainConversionPayment>,
        domain_slot: bool,
    ) -> EngineResult<CastAccessContext<'a>> {
        let catalog = self.spell_catalog_checked(draft, &request.class_id)?;
        let domain_preparation = if domain_slot {
            Some(
                draft
                    .class_play
                    .divine
                    .cleric_preparation_kinds
                    .values()
                    .find(|record| {
                        record.spell.eq_ignore_ascii_case(&request.spell) && record.domain > 0
                    })
                    .ok_or_else(|| {
                        EngineError::missing_evidence("Validated domain preparation unavailable")
                    })?,
            )
        } else {
            None
        };
        let mut access = catalog
            .iter()
            .find(|s| s.spell.eq_ignore_ascii_case(&request.spell))
            .cloned()
            .or_else(|| {
                domain_preparation.map(|record| AccessibleSpell {
                    spell: record.spell.clone(),
                    level: record.level,
                    power: SpellPowerType::Divine,
                    known: true,
                    prohibited: false,
                    source_list: "Validated domain preparation".into(),
                })
            })
            .ok_or_else(|| EngineError::rule_failure("Spell is not on an accessible list"))?;
        if let Some(record) = domain_preparation {
            access.level = record.level;
            access.known = true;
            access.power = SpellPowerType::Divine;
        }
        if let Some(payment) = domain_payment {
            access.level = payment.spell_level;
            access.known = true;
            access.power = SpellPowerType::Divine;
        }
        let spell = self
            .pack()
            .spells
            .values()
            .find(|s| s.name.eq_ignore_ascii_case(&access.spell))
            .ok_or_else(|| EngineError::rule_data("Missing spell definition"))?;
        if access.prohibited {
            let pf1_opposition_allowed = self.is_pf1_casting_rules(draft)
                && request.class_id.eq_ignore_ascii_case("Wizard")
                && !super::native_prohibited_schools(self.pack(), draft)?
                    .iter()
                    .any(|school| school.eq_ignore_ascii_case(&spell.school));
            if !pf1_opposition_allowed {
                return Err(EngineError::rule_failure(
                    "Focused Studies prohibits this spell school",
                ));
            }
        }
        if !access.known {
            return Err(EngineError::rule_failure(
                "Spell is not known at the current progression; Versatile Spellcaster does not grant knowledge",
            ));
        }
        let base_class = find_class(self.pack(), &request.class_id)
            .ok_or_else(|| EngineError::invalid_input("Unknown casting class"))?;
        let class = match self
            .spellthief_casting_projection(draft, base_class)
            .map_err(EngineError::from_legacy)?
        {
            Some(projected) => Cow::Owned(projected),
            None => Cow::Borrowed(base_class),
        };
        if class.id.eq_ignore_ascii_case("Cleric") {
            self.require_cleric_spell_alignment(draft, &spell.descriptors)
                .map_err(EngineError::rule_failure)?;
        }
        let permanent_modifications = self
            .wu_jen_secret_modifications(draft, &class.id, &spell.name)
            .map_err(EngineError::from_legacy)?;
        if let Some(target) = request.target.as_deref() {
            self.require_familiar_spell_target(draft, &spell.name, "self", target)
                .map_err(EngineError::rule_failure)?;
        }
        let mut component_modifications = request.metamagic.clone();
        for rule in &permanent_modifications {
            if component_modifications.contains(rule) {
                return Err(EngineError::invalid_input(
                    "A permanent Spell Secret modification cannot be applied again to the same casting",
                ));
            }
            component_modifications.push(*rule);
        }
        if class.id.eq_ignore_ascii_case("Paladin") && !crate::paladin::active(draft) {
            return Err(EngineError::rule_failure(
                "Paladin spellcasting is unavailable while fallen or not lawful good; record appropriate completed atonement before casting from this class",
            ));
        }
        let state = self.apply_effects(draft);
        self.validate_cast_components(draft, &class.id, spell, &component_modifications, &state)?;
        Ok(CastAccessContext {
            spirit_retrieved,
            access,
            spell,
            class,
            permanent_modifications,
            state,
        })
    }

    fn validate_cast_components(
        &self,
        draft: &CharacterDraft,
        class_id: &str,
        spell: &SpellDefinition,
        component_modifications: &[SpellRule],
        state: &EffectState,
    ) -> EngineResult<()> {
        let mut component_profile = spell.profile.clone();
        if class_id.eq_ignore_ascii_case("Bard") {
            if component_modifications.contains(&SpellRule::Silent) {
                return Err(EngineError::rule_failure(
                    "Bard spells cannot be enhanced by Silent Spell",
                ));
            }
            component_profile.verbal = Some(true);
        }
        crate::spell_components::require_physical_components(
            draft,
            &component_profile,
            component_modifications,
        )
        .map_err(EngineError::rule_failure)?;
        self.require_shape_spell_components(
            draft,
            &component_profile,
            component_modifications,
            &state.active_abilities,
        )
        .map_err(EngineError::rule_failure)?;
        if crate::concentration::grappled(&draft.class_play) {
            if !component_modifications.contains(&SpellRule::Still)
                && component_profile.somatic != Some(false)
            {
                return Err(EngineError::rule_failure(
                    "Grapple casting requires verified absence or legal removal of somatic components",
                ));
            }
            if !draft
                .class_play
                .combat
                .tactics
                .next_grappled_casting_check
                .as_ref()
                .is_some_and(|check| check.components_in_hand && (1..=20).contains(&check.die))
            {
                return Err(EngineError::missing_evidence(
                    "Queue a grapple casting Concentration d20 and confirm required components are already in hand",
                ));
            }
        }
        if crate::combat::condition(&draft.class_play, "self", "deafened")
            && !component_modifications.contains(&SpellRule::Silent)
        {
            if component_profile.verbal.is_none() {
                return Err(EngineError::missing_evidence(
                    "Verify verbal component data before a deafened casting attempt",
                ));
            }
            if component_profile.verbal == Some(true)
                && !draft
                    .class_play
                    .combat
                    .tactics
                    .next_cast_deafness_roll
                    .is_some_and(|die| (1..=100).contains(&die))
            {
                return Err(EngineError::missing_evidence(
                    "Queue a deafness casting percentile before this verbal casting attempt",
                ));
            }
        }
        if !state.diagnostics.is_empty() {
            return Err(EngineError::missing_evidence(state.diagnostics.join("; ")));
        }
        Ok(())
    }

    pub(super) fn compute_caster_stats_and_level(
        &self,
        draft: &CharacterDraft,
        class: &ClassDefinition,
        spell: &SpellDefinition,
    ) -> EngineResult<CasterStatsContext> {
        let snapshot = self.evaluate(draft);
        if !snapshot.diagnostics.is_empty() {
            return Err(EngineError::missing_evidence(
                snapshot.diagnostics.join("; "),
            ));
        }
        let ability = class
            .spellcasting_ability
            .as_ref()
            .ok_or_else(|| EngineError::rule_data("Missing casting ability"))?;
        let score = *snapshot
            .stats
            .get(ability)
            .ok_or_else(|| EngineError::missing_evidence("Casting ability score is unavailable"))?;
        let modifier = (score - 10).div_euclid(2);
        let dc_ability = policy_dc_ability(self.pack(), &class.id).unwrap_or(ability);
        let dc_modifier = (snapshot.stats.get(dc_ability).ok_or_else(|| {
            EngineError::missing_evidence("Save DC ability score is unavailable")
        })? - 10)
            .div_euclid(2);
        let mut caster_level = *snapshot
            .caster_levels
            .get(&class.id)
            .ok_or_else(|| EngineError::missing_evidence("Caster level unavailable"))?;
        caster_level = caster_level
            .checked_add(self.domain_spell_caster_level_bonus(
                draft,
                &spell.school,
                spell.subschool.as_deref(),
                &spell.descriptors,
            ))
            .ok_or_else(|| EngineError::overflow("Domain caster-level bonus overflow"))?;
        for l in crate::engine::effective_class_levels(self.pack(), draft) {
            if let Some(m) = self.class_magic(&l.class_id) {
                for bonus in &m.descriptor_bonuses {
                    if l.level >= bonus.at_level
                        && spell
                            .descriptors
                            .iter()
                            .any(|d| d.eq_ignore_ascii_case(&bonus.descriptor))
                    {
                        caster_level += bonus.caster_level;
                    }
                }
            }
        }
        Ok(CasterStatsContext {
            snapshot,
            score,
            modifier,
            dc_modifier,
            caster_level,
        })
    }
}
