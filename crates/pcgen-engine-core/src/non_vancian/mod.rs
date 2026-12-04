//! Pure, stateless snapshot evaluation for the five non-Vancian subsystems:
//! Tome of Magic (Pact Binding, Shadow Magic, Truenaming), Tome of Battle
//! (Martial Adepts), and Magic of Incarnum (Soulmelds, Chakra Binds, Essentia).

pub mod evaluate;

pub use evaluate::{
    evaluate_non_vancian, BoundVestigeSnapshot, IncarnumSnapshot, MartialAdeptSnapshot,
    MartialTrackSnapshot, NonVancianEvalContext, NonVancianSnapshots, PactBindingSnapshot,
    ShadowMagicSnapshot, TruenamingSnapshot,
};
