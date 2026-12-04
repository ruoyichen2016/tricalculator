use crate::{CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::magic::{CastRequest, SpellRange, SpellRule};
use pcgen_core::SpellPowerType;
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
pub(crate) struct CastPreviewOptions<'a> {
    pub(crate) stolen_energy: Option<u32>,
    pub(crate) immediate_override: bool,
    pub(crate) action_override: Option<pcgen_core::actions::ActionCost>,
    pub(crate) domain_payment: Option<&'a crate::spontaneous_domain::DomainConversionPayment>,
    pub(crate) domain_slot: bool,
}

#[derive(Debug, Serialize)]
pub struct CastResolution {
    pub cloaked_casting: Option<pcgen_core::class_play::CloakedCastingTarget>,
    pub immediate_action: bool,
    pub action_cost: Option<pcgen_core::actions::ActionCost>,
    pub feature_costs: BTreeMap<String, u32>,
    pub penetration_bonus: i32,
    pub bypass_sr: bool,
    pub damage: Option<crate::class_actions::DamageResolution>,
    pub area_multiplier: u32,
    pub instant_uses_remaining: u32,
    pub warmage_edge: Option<i32>,
    pub arcane_failure_percent: Option<u32>,
    pub material_cost_gp: Option<u32>,
    pub xp_cost: Option<u32>,
    pub effect_timing: String,
    pub applied_metamagic: Vec<SpellRule>,
    pub spell: String,
    pub class_id: String,
    pub power: SpellPowerType,
    pub base_level: u32,
    pub effective_level: i32,
    pub required_slot_level: u32,
    pub paid_slot_level: u32,
    pub paid_slots: u32,
    pub caster_level: i32,
    pub save_dc: i32,
    pub turning_cost: u32,
    pub turning_remaining: u32,
    pub duration: Option<String>,
    pub range: SpellRange,
    pub range_multiplier: u32,
    pub range_feet: Option<u32>,
    pub tapestry: bool,
    pub quiescent_capacity: Option<u32>,
    pub casting_time_note: String,
    pub adjudications: Vec<String>,
}

impl Engine {
    pub fn cast_preview(
        &self,
        draft: &CharacterDraft,
        request: &CastRequest,
    ) -> EngineResult<CastResolution> {
        self.cast_preview_energy(draft, request, None, false)
    }

    pub(crate) fn cast_preview_energy(
        &self,
        draft: &CharacterDraft,
        request: &CastRequest,
        stolen_energy: Option<u32>,
        immediate_override: bool,
    ) -> EngineResult<CastResolution> {
        self.cast_preview_energy_action(draft, request, stolen_energy, immediate_override, None)
    }

    /// A native combined class action supplies its own action cost. This is
    /// internal and cannot be selected by an ordinary casting request.
    pub(crate) fn cast_preview_energy_action(
        &self,
        draft: &CharacterDraft,
        request: &CastRequest,
        stolen_energy: Option<u32>,
        immediate_override: bool,
        action_override: Option<pcgen_core::actions::ActionCost>,
    ) -> EngineResult<CastResolution> {
        self.cast_preview_domain_payment(
            draft,
            request,
            CastPreviewOptions {
                stolen_energy,
                immediate_override,
                action_override,
                domain_payment: None,
                domain_slot: false,
            },
        )
    }

    pub(crate) fn cast_preview_domain_payment(
        &self,
        draft: &CharacterDraft,
        request: &CastRequest,
        options: CastPreviewOptions<'_>,
    ) -> EngineResult<CastResolution> {
        let CastPreviewOptions {
            action_override,
            domain_payment,
            domain_slot,
            ..
        } = options;
        crate::monk_actions::require_action_available(draft).map_err(EngineError::rule_failure)?;
        crate::rogue_strike::require_synaptic_access(&draft.class_play, "self")
            .map_err(EngineError::rule_failure)?;
        crate::combat::require_attention(draft).map_err(EngineError::rule_failure)?;
        crate::combat::require_confusion_spell_allowed(draft).map_err(EngineError::rule_failure)?;
        if draft.build_history.is_some() {
            let materialized = draft.materialized().map_err(EngineError::from_legacy)?;
            return self.cast_preview_domain_payment(&materialized, request, options);
        }

        let spirit_retrieved = self.validate_cast_preconditions(draft, request)?;
        let ctx = self.resolve_cast_access_and_components(
            draft,
            request,
            spirit_retrieved,
            domain_payment,
            domain_slot,
        )?;
        let stats = self.compute_caster_stats_and_level(draft, &ctx.class, ctx.spell)?;
        let transformed =
            self.apply_metamagic_and_transformations(draft, request, &ctx, &stats, domain_payment)?;
        let payment = self.validate_slot_and_preparation_payment(
            draft,
            request,
            &ctx,
            &stats,
            &transformed,
            options,
        )?;
        let levels = crate::engine::effective_class_levels(self.pack(), draft);
        let targeting = self.resolve_tapestry_and_targeting(
            draft,
            request,
            &ctx,
            &stats,
            &transformed,
            &levels,
        )?;
        let action = self.resolve_cloaked_and_action_economy(
            draft,
            request,
            &ctx,
            &stats,
            &transformed,
            options,
        )?;
        Ok(self.assemble_cast_resolution(
            draft,
            request,
            super::preview_effects::CastAssemblyInputs {
                ctx: &ctx,
                stats: &stats,
                transformed: &transformed,
                payment: &payment,
                targeting,
                action,
                action_override,
            },
        ))
    }
}
