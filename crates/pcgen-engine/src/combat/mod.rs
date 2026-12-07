//! Shared physical mitigation and source-tracked spell state. No caller-supplied final damage.

mod concealment;
mod conditions;
mod confusion;
pub mod ledger;
mod polymorph;
mod reductions;
mod relational_marks;
mod stench;
mod temporary_hp;
mod weapon_attack;
mod weapon_damage;
mod weapon_precision;
mod weapon_riders;
mod weapon_roll;

pub(crate) use concealment::{blind_melee_missed, ranged_concealment};
pub(crate) use conditions::{
    ability_check_condition_penalty, attack_condition_penalty, blinded, blinded_ac_delta,
    condition, deafened, helpless, helpless_ac_delta, helpless_melee_bonus, immune, modified_score,
    modified_score_for_character, precision_damage_immune, prone_ac_delta, prone_melee_penalty,
    require_attention, require_patient_attention, stunned_ac_delta,
};
pub use conditions::{
    apply_condition_suppression, effective_attack_condition_penalty, effective_condition_active,
    effective_negative_level_penalty, ConditionSuppressionPreset,
};
pub(crate) use confusion::{
    active_confusion_sources, confusion_behavior_current, confusion_caster, note_confusion_attack,
    require_confused_opportunity, require_confused_spell_target, require_confused_weapon_target,
    require_confusion_nonattack_action, require_confusion_spell_allowed,
};
pub use polymorph::{EffectiveSizeSnapshot, PolymorphSizeTracker, SizeEffectKind, TimedSizeEffect};
pub(crate) use reductions::physical_after_dr;
pub use reductions::{
    parse_dr_rule_formula, physical_reduction_to_dr_rule, resolve_physical_damage_six_stage,
    weapon_traits_to_bypass_atoms, DrEditionClosure,
};
pub use relational_marks::{
    active_evil_eye_penalty, apply_mark_of_justice, apply_pf1_smite_evil, apply_witch_hex,
    build_pf1_smite_evil_mechanism, cackle_extend_hexes, evaluate_smite_combat_bonus,
    pf1_smite_evil_daily_uses, pre_roll_pool_for_actor, CackleOutcome, EvilEyeFacet,
    MarkOfJusticeOutcome, MarkOfJusticeRequest, Pf1SmiteEvilOutcome, Pf1SmiteEvilRequest,
    SmiteCombatEvaluation, WitchHexKind, WitchHexOutcome, WitchHexRequest,
};
pub(crate) use stench::refresh_stench;
pub(crate) use temporary_hp::{apply_spell_temporary, apply_temporary, consume_temporary, expire};
pub(crate) use weapon_attack::WeaponDeliveryContext;
pub use weapon_precision::{
    resolve_weapon_and_precision_six_stage, WeaponPrecisionPipelineRequest,
};
