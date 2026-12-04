//! Shared physical mitigation and source-tracked spell state. No caller-supplied final damage.

mod concealment;
mod conditions;
mod confusion;
mod reductions;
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
#[allow(unused_imports)]
pub(crate) use confusion::confusion_devoted_to;
pub(crate) use confusion::{
    active_confusion_sources, confusion_behavior_current, confusion_caster, note_confusion_attack,
    require_confused_opportunity, require_confused_spell_target, require_confused_weapon_target,
    require_confusion_nonattack_action, require_confusion_spell_allowed,
};
pub(crate) use reductions::{native_class_reductions, physical_after_dr};
pub(crate) use stench::refresh_stench;
pub(crate) use temporary_hp::{apply_spell_temporary, apply_temporary, consume_temporary, expire};
