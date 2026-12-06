//! Resumable `MechanismVM` (`AwaitRoll | Complete`), 4-hook roll pipeline, and 6-stage damage pipeline.
//!
//! Also re-exports `pcgen_engine_core::mechanism_eval` so upper crates (`pcgen-web`) can
//! render static mechanism cards and resumable roll continuations through `pcgen-engine`.

pub mod damage_pipeline;
pub mod roll_pipeline;
pub mod vm;

pub use pcgen_engine_core::mechanism_eval::{
    collect_open_riders, evaluate_concurrency_status, evaluate_mechanism_card,
    evaluate_mechanism_desk, validate_flex_chain, ActiveLeaseSummary, AuraConsentCard,
    CardParamSchema, ConcurrencyResolutionMode, ConcurrencyStatusView, ConditionStatusView,
    FlexChoiceOption, MechanismAvailability, MechanismCard, MechanismDeskView,
    MechanismEvalContext, PoolStatusView, ProjectedRiderView, SelectChoiceView,
};

pub use damage_pipeline::{
    resolve_damage_pipeline, resolve_rage_end_hp, ComponentDamageTrace, DamagePipelineReport,
    DamagePipelineRequest, DamageSplitRule, RageEndHpOutcome, RawDamageComponent,
    SaveMitigationInput, SplitDamageTransfer, TargetHpState,
};
pub use roll_pipeline::{
    d20_meets_dc, enforce_once_only_reroll, evaluate_d20_check, resolve_check_through_pipeline,
    resolve_concentration_check, resolve_concentration_with_roll_hooks, resolve_save_vs_dc,
    resolve_save_with_roll_hooks, resolve_single_d20_pipeline, resolve_sr_check,
    resolve_sr_with_roll_hooks, save_natural_rule, spell_penetration_feat_bonus, validate_d20_die,
    validate_target_present, validate_touch_geometry, ConcealmentGateConfig,
    ConcentrationCheckRequest, ConcentrationOutcome, D20CheckOutcome, D20CheckSpec, D20NaturalRule,
    HookedRollInput, PostRollEvent, PostRollInterruptConfig, PreRollPoolConfig, RollAnswer,
    RollOutcome, RollPipelineConfig, RollPipelineState, RollPurpose, RollRequest, RollStep,
    SaveCheckRequest, SaveOutcome, SrCheckRequest, SrOutcome, TouchWillingness,
};
pub use vm::{
    DamageDefenseContext, InvocationParams, MechanismVm, PendingDamageSpec, VmContinuation,
    VmEvent, VmInvokeRequest, VmOutcome, VmStep,
};
