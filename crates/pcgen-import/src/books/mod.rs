//! Native RAW TOML rulebook, campaign-profile, edition-conversion, and variant compiler.
//!
//! Compiles modular per-book TOML definitions (`gladius.book` + `gladius.module`) and
//! source-tiered campaign profiles (`gladius.profile`) directly into [`CompiledRulePack`].
//!
//! Core guarantees:
//! - Source governance distinguishes Official WotC 3.5e/3.0e & Dragon Magazine from
//!   Licensed, Third-Party OGL, and Homebrew sources without excluding opt-in profiles.
//! - Official 3.0e -> 3.5e skill/DR migrations apply automatically unless running in
//!   `LegacyPrimary` mode.
//! - Superseded 3.0e or pre-compendium printings are preserved under `SupersedeToVariant`
//!   as explicit edition variants rather than silently overwriting or disappearing.

mod compile;
mod entity_schema;
mod expand_monsters;
pub mod extension_loader;
pub mod lift;
mod loader;
mod lower_classes;
mod lower_entities;
mod lower_magic;
mod lower_world;
mod manifest_schema;
mod migrate;
pub mod presets;
mod supersede;
mod validate;

#[cfg(test)]
mod tests;

pub use entity_schema::{
    TomlBonusFeatTrack, TomlClass, TomlClassFeature, TomlClassKind, TomlCompanionMod,
    TomlDamageReduction, TomlDeity, TomlDomain, TomlDragonAgeEffect, TomlDragonAgeTierSpec,
    TomlEquipMod, TomlEquipment, TomlFeat, TomlInvocation, TomlManeuver, TomlMonsterTierEntry,
    TomlMystery, TomlParametricHydra, TomlParametricSpecies, TomlPower, TomlRace, TomlSkill,
    TomlSoulmeld, TomlSpell, TomlSpellListExtension, TomlTemplate, TomlTierScopedEffect,
    TomlTieredSpecies, TomlTrueDragonSpecies, TomlUtterance, TomlVariantGrant, TomlVariantPatch,
    TomlVestige,
};
pub use loader::{
    collect_toml_paths, compile_toml_source, discover_book_manifests,
    read_book_manifest_with_modules,
};
pub(crate) use loader::{
    collect_toml_paths_typed, compile_toml_source_typed, compile_toml_source_with_loader,
};
pub use manifest_schema::{
    BookManifestFile, BookModuleFile, CampaignProfileFile, CatalogBookEntry, ConversionTableFile,
    DrMigrationRule, SkillMigrationRule, SourceCatalogFile,
};
pub use validate::{validate_book_integrity, validate_catalog_parity};
