//! Non-Vancian subsystems: Tome of Magic (Pact Binding, Shadow Magic, Truenaming),
//! Tome of Battle (Martial Adepts), and Magic of Incarnum (Soulmelds, Chakra Binds, Essentia).
//!
//! Pure snapshot types and evaluation live in `pcgen-engine-core::non_vancian` and
//! are re-exported here alongside the encounter action methods in [`actions`].

pub mod actions;
pub use pcgen_engine_core::non_vancian::{
    evaluate, evaluate_non_vancian, BoundVestigeSnapshot, IncarnumSnapshot, MartialAdeptSnapshot,
    MartialTrackSnapshot, NonVancianEvalContext, NonVancianSnapshots, PactBindingSnapshot,
    ShadowMagicSnapshot, TruenamingSnapshot,
};
