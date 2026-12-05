//! Shared casting progression, access, entry checks, query-driven prestige
//! advancement, `ArcanistHybrid` (*Quick Study* + *Metamixing*),
//! `SpontaneousConversionRule`, Magus *Spellstrike*/*Spell Combat*, and spell transformations.

pub mod arcanist_and_conversion;
mod entry;
mod preview;
mod preview_effects;
mod preview_metamagic;
mod preview_validation;
pub mod schools;
pub mod spellstrike;
pub mod track_advancement;

pub use arcanist_and_conversion::{
    cleric_spontaneous_conversion_rule, druid_spontaneous_sna_rule, register_arcane_reservoir,
    register_spell_kenning_pool, skald_spell_kenning_rule,
    wizard_greater_spell_specialization_rule, ArcanistCastOutcome, ArcanistCastRequest,
    ArcanistHybridDeck, ArcanistPreparedEntry, QuickStudyOutcome, QuickStudyRequest,
    SpontaneousConversionKind, SpontaneousConversionOutcome, SpontaneousConversionRequest,
    ARCANE_RESERVOIR_POOL_ID, QUICK_STUDY_OVERLAY_KIND, SPELL_KENNING_POOL_ID,
};
pub use entry::{EntryReport, EntryRequirement};
pub use pcgen_engine_core::magic::{
    base_armored_casting_rank, casting_levels, class_magic, class_magic_with_index, find_class,
    has_battle_caster, native_prohibited_schools, policy_dc_ability, psionic_levels,
    resolve_arcane_failure_percent, serde_rule_name, AccessibleSpell, ArcaneFailureInput,
};
pub(crate) use preview::CastPreviewOptions;
pub use preview::CastResolution;
pub use schools::{
    parse_pf1_wizard_school_choices, validate_pf1_school_selection, ConcentrationCheckOutcome,
    WizardSchoolAccess, WizardSchoolPolicy, PF1_WIZARD_OPPOSITION_CHOICE_KEY,
    PF1_WIZARD_SCHOOL_CHOICE_KEY,
};
pub use spellstrike::{
    eldritch_archer_spellstrike_adapter, magus_spellstrike_adapter, SpellCombatRequest,
    SpellCombatResolution, SpellstrikeRequest, SpellstrikeResolution,
};
pub use track_advancement::{
    dragon_disciple_slot_tree, eldritch_scion_slot_patch, mystic_theurge_slot_tree,
    ClassTrackPrepModel, PrestigeAdvancementReport,
};
