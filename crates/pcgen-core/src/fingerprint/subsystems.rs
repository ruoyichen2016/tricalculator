//! Canonical encoders for non-Vancian and alternate subsystem class rules
//! (incarnum, martial adepts, psionics, invocations, pact binding, shadow magic,
//! and truenaming).

use super::hasher::{canonical_enum, canonical_struct};
use crate::incarnum::{IncarnumClass, IncarnumLevel};
use crate::martial::{MartialClass, MartialLevel};
use crate::pact_binding::PactBindingClass;
use crate::psionics::{PsionicClass, PsionicRepertoireMode};
use crate::shadow_magic::ShadowMagicClass;
use crate::truenaming::TruenamingClass;
use crate::warlock::{InvocationClass, InvocationGrade};

canonical_struct!(IncarnumLevel {
    essentia,
    soulmelds,
    binds,
    chakras,
    totem_capacity_bonus,
});

canonical_struct!(IncarnumClass {
    entry_essentia,
    levels,
    investments,
});

canonical_struct!(MartialLevel {
    known,
    readied,
    stances,
    granted,
});

canonical_struct!(MartialClass {
    disciplines,
    prestige,
    levels,
});

canonical_enum!(PsionicRepertoireMode {
    ClassList,
    KnownList,
    Discipline,
    Mantle,
});

canonical_struct!(PsionicClass {
    ability,
    power_points_by_level,
    powers_known_by_level,
    max_power_level_by_level,
    manifester_level_offset,
    bonus_pp_wild_talent,
    repertoire_mode,
});

canonical_enum!(InvocationGrade {
    Least,
    Lesser,
    Greater,
    Dark,
});

canonical_struct!(InvocationClass {
    ability,
    known_by_level,
    max_grade_by_level,
    eldritch_blast_dice_by_level,
    breath_weapon_dice_by_level,
});

canonical_struct!(PactBindingClass {
    max_vestige_level_by_level,
    simultaneous_vestiges_by_level,
    pact_augmentations_by_level,
    soul_guardian_immunities,
});

canonical_struct!(ShadowMagicClass {
    ability,
    fundamentals_known_by_level,
    mysteries_known_by_level,
    uses_per_mystery_by_level,
    max_mystery_level_by_level,
    grade_cast_mode,
});

canonical_struct!(TruenamingClass {
    ability,
    evolving_mind_known_by_level,
    crafted_tool_known_by_level,
    perfected_map_known_by_level,
    max_level_by_lexicon_and_level,
    law_of_resistance,
    law_of_sequence,
});
