use super::preview::CastPreviewOptions;
use super::preview_validation::{CastAccessContext, CasterStatsContext};
use super::{casting_levels, serde_rule_name};
use crate::{CharacterDraft, EffectState, Engine, EngineError, EngineResult};
use pcgen_core::magic::{CastRequest, SpellRange, SpellRule};
use pcgen_core::{CastingType, SpellPowerType};

pub(super) struct TransformedCast {
    pub(super) caster_level: i32,
    pub(super) effective: i32,
    pub(super) slot: u32,
    pub(super) heightening: u32,
    pub(super) duration: Option<String>,
    pub(super) range: SpellRange,
    pub(super) range_multiplier: u32,
    pub(super) turning_cost: u32,
    pub(super) turning_total: u32,
    pub(super) applied: Vec<SpellRule>,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct SlotPayment {
    pub(super) paid_slot_level: u32,
    pub(super) paid_slots: u32,
}

struct MetamagicRuleAccum<'a> {
    effective: &'a mut i32,
    duration: &'a mut Option<String>,
    range: SpellRange,
    range_multiplier: &'a mut u32,
    slot: &'a mut u32,
    turning_cost: &'a mut u32,
    applied: &'a mut Vec<SpellRule>,
}

impl Engine {
    pub(super) fn require_spell_rule_feat(
        &self,
        draft: &CharacterDraft,
        state: &EffectState,
        rule: SpellRule,
    ) -> EngineResult<()> {
        let entity = self
            .pack()
            .entities
            .iter()
            .find(|e| {
                e.metadata.spell_rule == Some(rule)
                    && (crate::effects::ability_matches_draft(self.pack(), draft, e)
                        || state.active_abilities.contains(&e.id.key))
            })
            .ok_or_else(|| {
                EngineError::rule_failure(format!("Required feat is not selected: {rule:?}"))
            })?;
        for pre in &entity.requirements {
            if crate::effects::predicate_result(Some(pre), draft, state) != Some(true) {
                return Err(EngineError::rule_failure(format!(
                    "Unmet or unavailable prerequisite for {}",
                    entity.name
                )));
            }
        }
        Ok(())
    }

    fn validate_divine_metamagic_binding(
        &self,
        draft: &CharacterDraft,
        state: &EffectState,
        power: SpellPowerType,
        rule: SpellRule,
    ) -> EngineResult<()> {
        crate::spellthief::require_supernatural_use(draft, "self")
            .map_err(EngineError::rule_failure)?;
        self.require_spell_rule_feat(draft, state, SpellRule::DivineMetamagic)?;
        if power != SpellPowerType::Divine {
            return Err(EngineError::rule_failure(
                "Divine Metamagic requires a divine spell; cleric-list overlap does not suffice",
            ));
        }
        let selected = self
            .pack()
            .entities
            .iter()
            .find(|e| e.metadata.spell_rule == Some(rule))
            .ok_or_else(|| EngineError::rule_data("Missing metamagic definition"))?;
        let dmm = self
            .pack()
            .entities
            .iter()
            .find(|e| e.metadata.spell_rule == Some(SpellRule::DivineMetamagic))
            .ok_or_else(|| EngineError::rule_data("Missing Divine Metamagic definition"))?;
        if !draft.choices.iter().any(|(k, v)| {
            (k.eq_ignore_ascii_case(&dmm.name)
                || k.eq_ignore_ascii_case(&dmm.id.key)
                || k == &dmm.id.as_string())
                && (v.eq_ignore_ascii_case(&selected.name)
                    || v.eq_ignore_ascii_case(&selected.id.key))
        }) {
            return Err(EngineError::rule_failure(
                "Divine Metamagic must be bound to this specific metamagic feat",
            ));
        }
        Ok(())
    }

    fn apply_request_metamagic_rules(
        &self,
        draft: &CharacterDraft,
        request: &CastRequest,
        ctx: &CastAccessContext<'_>,
        domain_payment: Option<&crate::spontaneous_domain::DomainConversionPayment>,
        accum: &mut MetamagicRuleAccum<'_>,
    ) -> EngineResult<()> {
        for rule in &request.metamagic {
            if accum.applied.contains(rule) {
                return Err(EngineError::invalid_input(
                    "A metamagic feat cannot be applied twice",
                ));
            }
            accum.applied.push(*rule);
            let sudden = request.sudden.contains(rule);
            if sudden {
                if !crate::class_features::sudden_granted(self.pack(), draft, *rule) {
                    return Err(EngineError::rule_failure(
                        "Sudden metamagic is not granted by an acquired class level",
                    ));
                }
                let key = serde_rule_name(*rule);
                if request.sudden_spent.get(key).copied().unwrap_or(0) >= 1 {
                    return Err(EngineError::rule_failure(
                        "This Sudden metamagic daily use is exhausted",
                    ));
                }
            } else {
                self.require_spell_rule_feat(draft, &ctx.state, *rule)?;
            }
            let instant = request.instant_metamagic == Some(*rule);
            if *rule == SpellRule::Quicken
                && (ctx.class.casting_type == CastingType::Spontaneous || domain_payment.is_some())
                && ctx.spirit_retrieved.is_none()
                && !instant
                && !sudden
            {
                return Err(EngineError::rule_failure(
                    "Normal spontaneous metamagic cannot use Quicken Spell",
                ));
            }
            if *rule == SpellRule::Quicken
                && sudden
                && domain_payment.is_some_and(|payment| payment.sudden_no_delay == Some(false))
            {
                return Err(EngineError::rule_failure(
                    "Sudden Quicken cannot use this selected spontaneous-delay ruling",
                ));
            }
            let adjustment = crate::metamagic::transform(
                self.pack(),
                ctx.spell,
                *rule,
                request.inside_sanctum,
                crate::metamagic::MetamagicState {
                    effective: accum.effective,
                    duration: accum.duration,
                    range: accum.range,
                    multiplier: accum.range_multiplier,
                },
            )
            .map_err(EngineError::from_legacy)?;
            let adjustment = crate::class_features::improved_cost(self.pack(), draft, adjustment);
            if (sudden || instant) && request.divine_metamagic == Some(*rule) {
                return Err(EngineError::invalid_input(
                    "Choose only one payment method for each metamagic application",
                ));
            }
            if request.divine_metamagic == Some(*rule) {
                self.validate_divine_metamagic_binding(draft, &ctx.state, ctx.access.power, *rule)?;
                *accum.turning_cost = 1 + adjustment;
            } else if !sudden && !instant {
                *accum.slot += adjustment;
            }
        }
        Ok(())
    }

    pub(super) fn apply_metamagic_and_transformations(
        &self,
        draft: &CharacterDraft,
        request: &CastRequest,
        ctx: &CastAccessContext<'_>,
        stats: &CasterStatsContext,
        domain_payment: Option<&crate::spontaneous_domain::DomainConversionPayment>,
    ) -> EngineResult<TransformedCast> {
        let mut caster_level = stats.caster_level;
        let mut effective = ctx.access.level as i32;
        let mut slot = ctx.access.level;
        let mut heightening = 0;
        if let Some(level) = request.heighten_to {
            self.require_spell_rule_feat(draft, &ctx.state, SpellRule::Heighten)?;
            if level <= ctx.access.level || level > 9 {
                return Err(EngineError::invalid_input(
                    "Heighten must raise the spell level, at most to ninth",
                ));
            }
            heightening = level - ctx.access.level;
            effective = level as i32;
            slot = level;
        }
        if request.earth {
            self.require_spell_rule_feat(draft, &ctx.state, SpellRule::Earth)?;
            if request.versatile && !request.earth_uses_virtual_slot {
                return Err(EngineError::needs_ruling(
                    "Earth Spell with Versatile Spellcaster requires the explicit virtual-slot adjudication",
                ));
            }
            if heightening == 0 || !request.on_stone_or_unworked_earth {
                return Err(EngineError::rule_failure(
                    "Earth Spell requires Heighten and contact with stone or unworked earth",
                ));
            }
            if ctx.spell.descriptors.iter().any(|d| {
                ["air", "fire", "water"]
                    .iter()
                    .any(|x| d.eq_ignore_ascii_case(x))
            }) {
                return Err(EngineError::rule_failure(
                    "Earth Spell excludes air, fire and water spells",
                ));
            }
            effective += 1;
            caster_level += heightening as i32;
        }
        if ctx.class.id.eq_ignore_ascii_case("Wu Jen")
            && self.wu_jen_mastery_matches(draft, &ctx.spell.name)
        {
            caster_level = caster_level
                .checked_add(2)
                .ok_or_else(|| EngineError::overflow("Elemental Mastery caster level overflow"))?;
        }
        caster_level =
            crate::spellthief::hampered_caster_level(&draft.class_play, "self", caster_level)
                .map_err(EngineError::from_legacy)?;
        let mut duration = ctx.spell.profile.duration.clone();
        let mut range = ctx.spell.profile.range;
        if request.spellguard_touch {
            let level = crate::engine::effective_class_levels(self.pack(), draft)
                .iter()
                .find(|c| c.class_id == "Spellguard of Silverymoon")
                .map(|c| c.level)
                .unwrap_or(0);
            range = crate::spell_features::spellguard_range(
                level,
                ctx.access.power,
                &ctx.spell.profile,
            )?;
        }
        let mut range_multiplier = 1;
        let mut turning_cost = 0;
        let mut applied = Vec::new();
        for rule in &ctx.permanent_modifications {
            // Spell Secret applies the transformation without requiring feat
            // possession, increasing spell/slot level, or spending a daily use.
            crate::metamagic::transform(
                self.pack(),
                ctx.spell,
                *rule,
                request.inside_sanctum,
                crate::metamagic::MetamagicState {
                    effective: &mut effective,
                    duration: &mut duration,
                    range,
                    multiplier: &mut range_multiplier,
                },
            )
            .map_err(EngineError::from_legacy)?;
            applied.push(*rule);
        }
        self.apply_request_metamagic_rules(
            draft,
            request,
            ctx,
            domain_payment,
            &mut MetamagicRuleAccum {
                effective: &mut effective,
                duration: &mut duration,
                range,
                range_multiplier: &mut range_multiplier,
                slot: &mut slot,
                turning_cost: &mut turning_cost,
                applied: &mut applied,
            },
        )?;
        if request
            .divine_metamagic
            .is_some_and(|r| !applied.contains(&r))
        {
            return Err(EngineError::invalid_input(
                "Divine Metamagic target is not applied to this cast",
            ));
        }
        if stats.score < 10 + effective.max(0) {
            return Err(EngineError::rule_failure(
                "Casting ability is too low for the effective spell level",
            ));
        }
        if ctx.spirit_retrieved.as_ref().is_some_and(|retrieved| {
            retrieved.base_level != ctx.access.level || retrieved.retrieval_level != slot
        }) {
            return Err(EngineError::rule_failure(
                "The retrieved variant's source spell level or adjusted slot cost changed; reconcile retrieval rather than silently changing its payment",
            ));
        }
        let turning_total = stats
            .snapshot
            .turning
            .as_ref()
            .map(|t| t.times_per_day.max(0) as u32)
            .unwrap_or(0);
        if request.turning_spent > turning_total
            || turning_cost > turning_total - request.turning_spent
        {
            return Err(EngineError::rule_failure(format!(
                "Insufficient turning attempts: need {turning_cost}, total {turning_total}, already spent {}",
                request.turning_spent
            )));
        }
        Ok(TransformedCast {
            caster_level,
            effective,
            slot,
            heightening,
            duration,
            range,
            range_multiplier,
            turning_cost,
            turning_total,
            applied,
        })
    }

    pub(super) fn validate_slot_and_preparation_payment(
        &self,
        draft: &CharacterDraft,
        request: &CastRequest,
        ctx: &CastAccessContext<'_>,
        stats: &CasterStatsContext,
        transformed: &TransformedCast,
        options: CastPreviewOptions<'_>,
    ) -> EngineResult<SlotPayment> {
        let CastPreviewOptions {
            domain_payment,
            domain_slot,
            ..
        } = options;
        if domain_payment.is_some_and(|payment| payment.preparation.level < transformed.slot) {
            return Err(EngineError::rule_failure(
                "The surrendered ordinary preparation is too low for the domain spell's adjusted metamagic slot requirement",
            ));
        }
        let (paid_slot_level, paid_slots) = if let Some(payment) = domain_payment {
            (payment.preparation.level, 1)
        } else if request.versatile {
            self.require_spell_rule_feat(draft, &ctx.state, SpellRule::Versatile)?;
            if ctx.class.casting_type != CastingType::Spontaneous || transformed.slot == 0 {
                return Err(EngineError::rule_failure(
                    "Versatile Spellcaster requires spontaneous casting and a nonzero resulting slot level",
                ));
            }
            (transformed.slot - 1, 2)
        } else {
            (transformed.slot, 1)
        };
        let payment = SlotPayment {
            paid_slot_level,
            paid_slots,
        };
        self.validate_sudden_and_instant_metamagic(draft, request, ctx, stats, transformed.slot)?;
        self.validate_slot_capacity(draft, request, ctx, stats.modifier, payment, options)?;
        if ctx.class.casting_type == CastingType::Prepared {
            self.validate_prepared_cast_copy(draft, request, ctx, domain_payment, domain_slot)?;
        }
        Ok(payment)
    }

    fn validate_sudden_and_instant_metamagic(
        &self,
        draft: &CharacterDraft,
        request: &CastRequest,
        ctx: &CastAccessContext<'_>,
        stats: &CasterStatsContext,
        slot: u32,
    ) -> EngineResult<()> {
        if request
            .sudden
            .iter()
            .any(|r| !request.metamagic.contains(r))
            || request
                .sudden
                .iter()
                .enumerate()
                .any(|(i, r)| request.sudden[..i].contains(r))
        {
            return Err(EngineError::invalid_input(
                "Sudden metamagic must identify unique applied feats",
            ));
        }
        if let Some(rule) = request.instant_metamagic {
            if !request.metamagic.contains(&rule) || request.sudden.contains(&rule) {
                return Err(EngineError::invalid_input(
                    "Instant Metamagic must identify one applied feat",
                ));
            }
            let uses = crate::class_features::instant_uses(self.pack(), draft);
            if request.instant_spent >= uses {
                return Err(EngineError::rule_failure(
                    "Instant Metamagic is unavailable or exhausted",
                ));
            }
            let metamagic_cost =
                crate::metamagic::cost(self.pack(), rule).map_err(EngineError::rule_data)?;
            let adjusted = slot
                + crate::class_features::improved_cost(
                    self.pack(),
                    draft,
                    metamagic_cost.slot_increase,
                );
            let highest = stats
                .snapshot
                .spell_slots
                .iter()
                .filter(|(_, count)| **count > 0)
                .filter_map(|(key, _)| {
                    key.strip_prefix(&format!("{}|", ctx.class.id))
                        .and_then(|n| n.parse::<u32>().ok())
                })
                .filter(|n| *n as i32 <= stats.score - 10)
                .max()
                .ok_or_else(|| EngineError::missing_evidence("Maximum slot level unavailable"))?;
            if adjusted > highest {
                return Err(EngineError::rule_failure(
                    "Instant Metamagic exceeds the highest castable slot",
                ));
            }
        }
        Ok(())
    }

    fn validate_slot_capacity(
        &self,
        draft: &CharacterDraft,
        request: &CastRequest,
        ctx: &CastAccessContext<'_>,
        modifier: i32,
        payment: SlotPayment,
        options: CastPreviewOptions<'_>,
    ) -> EngineResult<()> {
        let SlotPayment {
            paid_slot_level,
            paid_slots,
        } = payment;
        let CastPreviewOptions {
            stolen_energy,
            domain_payment,
            domain_slot,
            ..
        } = options;
        let progression = casting_levels(self.pack(), draft, &mut Vec::new());
        let track_level = progression.get(&ctx.class.id).ok_or_else(|| {
            EngineError::rule_failure("Character does not have this casting track")
        })?;
        let table = ctx
            .class
            .spell_slots
            .get(track_level)
            .ok_or_else(|| EngineError::rule_data("Missing slot table"))?;
        let base = *table.get(paid_slot_level as usize).ok_or_else(|| {
            EngineError::rule_failure("Requested slot level has not been acquired")
        })?;
        let trickster = ctx.class.id.eq_ignore_ascii_case("Spellthief")
            && draft
                .spellthief_substitutions
                .contains(&pcgen_core::spelltheft::SpellthiefSubstitution::Trickster);
        if !trickster
            && paid_slot_level
                < self
                    .class_magic(&ctx.class.id)
                    .map(|m| m.first_spell_level)
                    .unwrap_or(0)
        {
            return Err(EngineError::rule_failure(
                "This class has no slots of that spell level",
            ));
        }
        let bonus = if paid_slot_level > 0 && modifier >= paid_slot_level as i32 {
            1 + (modifier - paid_slot_level as i32) as u32 / 4
        } else {
            0
        };
        let spent = request
            .slots_spent
            .get(&paid_slot_level)
            .copied()
            .unwrap_or(0);
        if domain_slot {
            if !ctx.class.id.eq_ignore_ascii_case("Cleric")
                || domain_payment.is_some()
                || paid_slots != 1
                || paid_slot_level == 0
                || base == 0
                || draft
                    .class_play
                    .divine
                    .cleric_domain_slots_spent
                    .get(&paid_slot_level)
                    .copied()
                    .unwrap_or(0)
                    >= 1
            {
                return Err(EngineError::rule_failure(
                    "Require one unspent additional Cleric domain slot at an acquired nonzero spell level",
                ));
            }
        } else if let Some(energy) = stolen_energy {
            if !ctx.class.id.eq_ignore_ascii_case("Spellthief")
                || draft.level_in_class("Spellthief") < 4
                || paid_slots != 1
                || paid_slot_level > energy
            {
                return Err(EngineError::rule_failure(
                    "Stolen energy funds one known Spellthief spell of the same level or lower, from class level four",
                ));
            }
        } else if spent > base + bonus || paid_slots > base + bonus - spent {
            return Err(EngineError::rule_failure("Insufficient spell slots"));
        }
        Ok(())
    }

    fn validate_prepared_cast_copy(
        &self,
        draft: &CharacterDraft,
        request: &CastRequest,
        ctx: &CastAccessContext<'_>,
        domain_payment: Option<&crate::spontaneous_domain::DomainConversionPayment>,
        domain_slot: bool,
    ) -> EngineResult<()> {
        if domain_payment.is_none()
            && (!request.metamagic.is_empty() || request.heighten_to.is_some() || request.versatile)
        {
            return Err(EngineError::missing_evidence(
                "Prepared metamagic needs a recorded prepared variant; spontaneous payment is not applicable",
            ));
        }
        let payment_spell = domain_payment
            .map(|payment| payment.preparation.spell.as_str())
            .unwrap_or(&ctx.spell.name);
        let copies = draft
            .prepared_copies(&ctx.class.id, payment_spell)
            .map_err(EngineError::from_legacy)?;
        let key = format!(
            "{}|{}",
            ctx.class.id.to_ascii_lowercase(),
            payment_spell.to_ascii_lowercase()
        );
        let used = draft
            .class_play
            .scene
            .resources
            .prepared_spent
            .get(&key)
            .copied()
            .unwrap_or(0);
        if copies <= used {
            return Err(EngineError::rule_failure(
                "No unspent prepared copy of this spell",
            ));
        }
        if ctx.class.id.eq_ignore_ascii_case("Cleric") && domain_payment.is_none() && !domain_slot {
            if let Some(record) = draft.class_play.divine.cleric_preparation_kinds.get(&key) {
                let classified = record
                    .ordinary_spent
                    .checked_add(record.domain_spent)
                    .ok_or_else(|| {
                        EngineError::overflow("Classified preparation spending overflow")
                    })?;
                let unknown = used.checked_sub(classified).ok_or_else(|| {
                    EngineError::rule_failure(
                        "Classified spending exceeds actual prepared expenditure",
                    )
                })?;
                if record.copies != copies
                    || record.ordinary.checked_add(record.domain) != Some(copies)
                    || record.level != ctx.access.level
                    || record
                        .ordinary_spent
                        .checked_add(unknown)
                        .is_none_or(|spent| spent >= record.ordinary)
                {
                    return Err(EngineError::rule_failure(
                        "No provably available same-level ordinary Cleric preparation; use the explicit domain-slot path for a domain copy",
                    ));
                }
            }
        }
        Ok(())
    }
}
