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
    enforce_once_only_reroll, ConcealmentGateConfig, PostRollEvent, PostRollInterruptConfig,
    PreRollPoolConfig, RollAnswer, RollOutcome, RollPipelineConfig, RollPipelineState, RollPurpose,
    RollRequest, RollStep,
};
pub use vm::{
    DamageDefenseContext, InvocationParams, MechanismVm, PendingDamageSpec, VmContinuation,
    VmEvent, VmInvokeRequest, VmOutcome, VmStep,
};
