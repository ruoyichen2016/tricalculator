//! Persisted encounter state for non-Vancian subsystems:
//! Tome of Magic (Pact Binding, Shadow Magic, Truenaming),
//! Tome of Battle (Martial Adepts), and Magic of Incarnum (Soulmelds & Essentia).

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Outcome quality of a Pact Binding soul-binding check (Tome of Magic, p. 11).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PactQuality {
    /// Binding check met or exceeded the vestige's binding DC; binder avoids influence
    /// and may suppress the vestige's physical sign (at Binder 2+).
    #[default]
    Good,
    /// Binding check fell below the vestige's binding DC; vestige is still bound,
    /// its physical sign cannot be suppressed, and its influence applies.
    Poor,
}

/// Active vestige pact recorded during play.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoundVestige {
    /// Canonical vestige ID from `CompiledRulePack.vestiges`.
    pub vestige_id: String,
    /// Total binding check result (d20 + effective binder level + CHA modifier + misc).
    pub binding_check: i32,
    /// Good or Poor pact result.
    pub pact_quality: PactQuality,
    /// Whether the vestige's physical sign is currently displayed.
    #[serde(default)]
    pub sign_shown: bool,
    /// Optional per-ability cooldown timers in rounds remaining.
    #[serde(default)]
    pub ability_cooldowns: BTreeMap<String, u32>,
}

define_play_section! {
    /// Encounter state for Pact Binding, Shadow Magic, Truenaming, Martial Adepts, and Incarnum.
    pub struct NonVancianPlay {
        /// Currently bound vestiges with binding check results, pact quality, sign, and cooldowns.
        pub bound_vestiges: Vec<BoundVestige>,
        /// Shadow Magic mysteries cast today: canonical mystery ID -> uses spent today.
        pub mysteries_cast_today: BTreeMap<String, u32>,
        /// Truenaming utterances successfully spoken today: canonical utterance ID -> successes
        /// (drives the Law of Resistance +2 Truespeak DC escalation per prior success).
        pub utterances_spoken_today: BTreeMap<String, u32>,
        /// Martial Adept maneuvers currently readied for the encounter.
        pub martial_readied_maneuvers: Vec<String>,
        /// Martial Adept maneuvers currently expended in the encounter.
        pub martial_expended_maneuvers: BTreeSet<String>,
        /// Martial Adept stance currently active.
        pub martial_active_stance: Option<String>,
        /// Incarnum soulmelds currently shaped.
        pub incarnum_shaped_soulmelds: Vec<String>,
        /// Incarnum active chakra binds: chakra name -> canonical soulmeld ID.
        pub incarnum_chakra_binds: BTreeMap<String, String>,
        /// Incarnum essentia currently invested: receptacle (soulmeld or feature) -> points.
        pub incarnum_invested_essentia: BTreeMap<String, u32>,
    }
}
