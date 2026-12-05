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
        let mut slot_adjustments = Vec::new();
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
            let base_cost = crate::metamagic::transform(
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
            let per_feat = crate::metamagic::per_feat_metamagic_adjustment(
                self.pack(),
                draft,
                *rule,
                base_cost,
            );
            let adjustment = per_feat.effective_delta().max(0) as u32;
            if (sudden || instant) && request.divine_metamagic == Some(*rule) {
                return Err(EngineError::invalid_input(
                    "Choose only one payment method for each metamagic application",
                ));
            }
            if request.divine_metamagic == Some(*rule) {
                self.validate_divine_metamagic_binding(draft, &ctx.state, ctx.access.power, *rule)?;
                *accum.turning_cost = 1 + adjustment;
            } else if !sudden && !instant {
                slot_adjustments.push(per_feat);
            }
        }
        if !slot_adjustments.is_empty() {
            let spell_reduction =
                crate::metamagic::collect_spell_metamagic_reduction(draft, &ctx.spell.name);
            let eval = crate::metamagic::evaluate_two_floor_metamagic(
                *accum.slot,
                &slot_adjustments,
                spell_reduction,
            );
            *accum.slot = eval.effective_slot_level;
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
        let unlimited_cantrip = self.cantrips_are_unlimited(draft)
            && transformed.slot == 0
            && !request.versatile
            && domain_payment.is_none()
            && !domain_slot;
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
        } else if unlimited_cantrip {
            (0, 0)
        } else if self.is_pf1_casting_rules(draft) && ctx.class.id.eq_ignore_ascii_case("Wizard") {
            let cost = self.wizard_preparation_slot_cost(draft, &ctx.spell.school)?;
            (transformed.slot, cost)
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
            self.validate_prepared_cast_copy(
                draft,
                request,
                ctx,
                domain_payment,
                domain_slot,
                unlimited_cantrip,
            )?;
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
        } else if paid_slots == 0 && paid_slot_level == 0 {
            if base == 0 {
                return Err(EngineError::rule_failure(
                    "Character has no 0-level cantrip or orison slots on this casting track",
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
        unlimited_cantrip: bool,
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
        if unlimited_cantrip {
            if copies == 0 {
                return Err(EngineError::rule_failure(
                    "Prepare this 0-level cantrip or orison before casting it at will",
                ));
            }
        } else if copies <= used {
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

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_core::advancement::{AdvancementFrame, AdvancementLane};
    use pcgen_core::rule_lens::HorizonLens;
    use pcgen_core::{
        ClassDefinition, ClassProgression, CompiledEntity, CompiledRulePack, CreatureTraits,
        DraftSpell, EntityCategory, EntityId, EntityMetadata, SpellDefinition,
    };
    use std::collections::BTreeMap;

    fn add_class_levels(draft: &mut CharacterDraft, class_id: &str, hit_die: i32, count: u32) {
        let start_total = draft.total_level();
        let start_class = draft.level_in_class(class_id);
        for step in 1..=count {
            draft.advancement.push(AdvancementFrame::new(
                start_total + step,
                vec![AdvancementLane::primary(
                    class_id,
                    start_class + step,
                    hit_die,
                    0,
                )],
            ));
        }
    }

    fn cantrip_and_school_pack() -> CompiledRulePack {
        let mut pack = CompiledRulePack::default();

        let mut wizard = ClassDefinition::new("Wizard", "Wizard");
        wizard.casting_type = CastingType::Prepared;
        wizard.spell_power = SpellPowerType::Arcane;
        wizard.spellcasting_ability = Some("INT".to_string());
        wizard.spell_slots.insert(3, vec![4, 2, 1]);
        pack.classes.insert("Wizard".to_string(), wizard);

        let mut sorcerer = ClassDefinition::new("Sorcerer", "Sorcerer");
        sorcerer.casting_type = CastingType::Spontaneous;
        sorcerer.spell_power = SpellPowerType::Arcane;
        sorcerer.spellcasting_ability = Some("CHA".to_string());
        sorcerer.spell_slots.insert(3, vec![5, 5]);
        pack.classes.insert("Sorcerer".to_string(), sorcerer);

        let arcane_prog = ClassProgression {
            base_attack_bonus: vec![0, 1, 1],
            fortitude: vec![0, 0, 1],
            reflex: vec![0, 0, 1],
            will: vec![2, 3, 3],
            skill_points_per_level: 2,
            first_level_skill_points: 8,
            hit_die: "d4".to_string(),
            skill_multiplier: 4,
            levels_per_feat: 3,
            ..ClassProgression::default()
        };
        pack.progressions
            .insert("Wizard".to_string(), arcane_prog.clone());
        pack.progressions
            .insert("Sorcerer".to_string(), arcane_prog);

        let mut ray = SpellDefinition::new("ray_of_frost", "Ray of Frost");
        ray.school = "Evocation".to_string();
        ray.class_levels.insert("Wizard".to_string(), 0);
        ray.class_levels.insert("Sorcerer".to_string(), 0);
        ray.profile.verbal = Some(true);
        ray.profile.somatic = Some(true);
        pack.spells.insert("ray_of_frost".to_string(), ray);

        let mut ray_enfeeb = SpellDefinition::new("ray_of_enfeeblement", "Ray of Enfeeblement");
        ray_enfeeb.school = "Necromancy".to_string();
        ray_enfeeb.class_levels.insert("Wizard".to_string(), 1);
        ray_enfeeb.profile.verbal = Some(true);
        ray_enfeeb.profile.somatic = Some(true);
        pack.spells
            .insert("ray_of_enfeeblement".to_string(), ray_enfeeb);

        let meta = EntityMetadata {
            spell_rule: Some(SpellRule::Silent),
            metamagic_cost: Some(pcgen_core::magic::MetamagicCost {
                slot_increase: 1,
                casting_only: false,
            }),
            ..EntityMetadata::default()
        };
        pack.entities.push(CompiledEntity {
            id: EntityId::new("pf1", "core", "feat", "silent_spell"),
            category: EntityCategory::Feat,
            name: "Silent Spell".to_string(),
            type_tags: vec!["Metamagic".to_string()],
            effects: Vec::new(),
            requirements: Vec::new(),
            legacy_tags: Vec::new(),
            unsupported_tags: Vec::new(),
            source: "test".to_string(),
            ability_category: None,
            temporary_value: None,
            facts: BTreeMap::new(),
            traits: CreatureTraits::default(),
            metadata: meta,
        });

        pack
    }

    #[test]
    fn pf1_cantrips_are_unlimited_while_35e_cantrips_consume_slots() {
        let engine = Engine::new(cantrip_and_school_pack());

        // PF1 Wizard prepares 1 copy of Ray of Frost and casts it even after spending copies/slots.
        let mut pf1_wiz = CharacterDraft {
            horizon_lens: Some(HorizonLens::pf1_core()),
            ..Default::default()
        };
        pf1_wiz.stats.insert("INT".to_string(), 16);
        add_class_levels(&mut pf1_wiz, "Wizard", 4, 3);
        let ray_entry = DraftSpell {
            name: "Ray of Frost".to_string(),
            level: 0,
            class_id: Some("Wizard".to_string()),
            times_memorized: 1,
            book: None,
        };
        pf1_wiz.spells.push(ray_entry.clone());
        pf1_wiz.preparations.push(ray_entry);
        pf1_wiz
            .class_play
            .scene
            .resources
            .prepared_spent
            .insert("wizard|ray of frost".to_string(), 5);

        let req = CastRequest {
            class_id: "Wizard".to_string(),
            spell: "Ray of Frost".to_string(),
            slots_spent: BTreeMap::from([(0, 4)]),
            ..Default::default()
        };
        let pf1_res = match engine.cast_preview(&pf1_wiz, &req) {
            Ok(res) => res,
            Err(err) => panic!("PF1 unlimited cantrip should succeed: {err}"),
        };
        assert_eq!(pf1_res.paid_slot_level, 0);
        assert_eq!(pf1_res.paid_slots, 0);

        // Same setup under 3.5e fails because 0-level slots are exhausted.
        let mut dnd35_wiz = pf1_wiz;
        dnd35_wiz.horizon_lens = Some(HorizonLens::dnd35());
        assert!(engine.cast_preview(&dnd35_wiz, &req).is_err());

        // PF1 spontaneous Sorcerer applying Silent Spell (+1) to a 0-level cantrip pays a level-1 slot!
        let mut pf1_sorc = CharacterDraft {
            horizon_lens: Some(HorizonLens::pf1_core()),
            ..Default::default()
        };
        pf1_sorc.stats.insert("CHA".to_string(), 16);
        add_class_levels(&mut pf1_sorc, "Sorcerer", 4, 3);
        pf1_sorc
            .abilities
            .push(("feat".to_string(), "Silent Spell".to_string()));
        pf1_sorc.spells.push(DraftSpell {
            name: "Ray of Frost".to_string(),
            level: 0,
            class_id: Some("Sorcerer".to_string()),
            times_memorized: 0,
            book: None,
        });
        let silent_req = CastRequest {
            class_id: "Sorcerer".to_string(),
            spell: "Ray of Frost".to_string(),
            metamagic: vec![SpellRule::Silent],
            ..Default::default()
        };
        let silent_res = match engine.cast_preview(&pf1_sorc, &silent_req) {
            Ok(res) => res,
            Err(err) => panic!("Metamagicked cantrip should use a 1st-level slot: {err}"),
        };
        assert_eq!(silent_res.paid_slot_level, 1);
        assert_eq!(silent_res.paid_slots, 1);
    }

    #[test]
    fn pf1_opposition_school_casts_for_two_slots_while_35e_prohibited_blocks() {
        let engine = Engine::new(cantrip_and_school_pack());

        // PF1 Wizard Evoker opposing Necromancy + Enchantment:
        // Level 3 Wizard with INT 16 (+3) has 2 base + 1 bonus = 3 level-1 slots.
        let mut pf1_wiz = CharacterDraft {
            horizon_lens: Some(HorizonLens::pf1_core()),
            ..Default::default()
        };
        pf1_wiz.stats.insert("INT".to_string(), 16);
        add_class_levels(&mut pf1_wiz, "Wizard", 4, 3);
        pf1_wiz = match engine.select_pf1_arcane_school(
            &pf1_wiz,
            Some("Evocation"),
            &["Necromancy".to_string(), "Enchantment".to_string()],
        ) {
            Ok(d) => d,
            Err(err) => panic!("PF1 Arcane School selection failed: {err}"),
        };
        let enfeeb = DraftSpell {
            name: "Ray of Enfeeblement".to_string(),
            level: 1,
            class_id: Some("Wizard".to_string()),
            times_memorized: 1,
            book: None,
        };
        pf1_wiz.spells.push(enfeeb.clone());
        pf1_wiz.preparations.push(enfeeb.clone());

        let ok_req = CastRequest {
            class_id: "Wizard".to_string(),
            spell: "Ray of Enfeeblement".to_string(),
            slots_spent: BTreeMap::from([(1, 1)]), // 2 remaining -> enough for 2-slot cost
            ..Default::default()
        };
        let res = match engine.cast_preview(&pf1_wiz, &ok_req) {
            Ok(r) => r,
            Err(err) => panic!("PF1 opposition spell with 2 free slots should succeed: {err}"),
        };
        assert_eq!(res.paid_slot_level, 1);
        assert_eq!(res.paid_slots, 2);

        // With only 1 remaining level-1 slot (spent = 2 of 3), 2-slot opposition spell fails.
        let tight_req = CastRequest {
            slots_spent: BTreeMap::from([(1, 2)]),
            ..ok_req
        };
        assert!(engine.cast_preview(&pf1_wiz, &tight_req).is_err());

        // Under 3.5e, Necromancy as a prohibited school is completely blocked even with full slots.
        let mut dnd35_wiz = CharacterDraft {
            horizon_lens: Some(HorizonLens::dnd35()),
            ..Default::default()
        };
        dnd35_wiz.stats.insert("INT".to_string(), 16);
        add_class_levels(&mut dnd35_wiz, "Wizard", 4, 1);
        dnd35_wiz = match engine.select_wizard_specialization(
            &dnd35_wiz,
            Some("Evocation"),
            &["Necromancy".to_string(), "Enchantment".to_string()],
            "PHB p.57",
            true,
        ) {
            Ok(d) => d,
            Err(err) => panic!("3.5e specialization failed: {err}"),
        };
        add_class_levels(&mut dnd35_wiz, "Wizard", 4, 2);
        dnd35_wiz.spells.push(enfeeb.clone());
        dnd35_wiz.preparations.push(enfeeb);
        let dnd35_req = CastRequest {
            class_id: "Wizard".to_string(),
            spell: "Ray of Enfeeblement".to_string(),
            ..Default::default()
        };
        assert!(engine.cast_preview(&dnd35_wiz, &dnd35_req).is_err());
    }
}
