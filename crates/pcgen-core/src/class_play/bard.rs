//! Bardic music performances, Bardic Knack/Knowledge, and tracked morale/competence inclusions.
use std::collections::{BTreeMap, BTreeSet};

define_play_section! {
    /// Bardic music performances, Bardic Knack/Knowledge, and tracked morale/competence inclusions.
    pub struct BardPlay {
        pub bardic_knack_source: Option<String>,
        pub bardic_knowledge_events: BTreeMap<String, crate::bard::BardicKnowledgeEvent>,
        /// Positive competence components already included in recorded totals.
        pub attack_competence_included: BTreeMap<String, i32>,
        pub fortitude_competence_included: BTreeMap<String, i32>,
        pub greatness: Vec<crate::bard::GreatnessPerformance>,
        pub song_of_freedom: Option<crate::bard::FreedomPerformance>,
        pub heroics: Vec<crate::bard::HeroicsPerformance>,
        pub bard_suggestions: BTreeMap<String, crate::bard::BardSuggestion>,
        pub bard_suggestion_sources: BTreeMap<String, crate::bard::BardSuggestionSource>,
        pub bard_suggestion_suppressions: BTreeMap<String, BTreeSet<String>>,
        pub performance_injuries: Vec<crate::bard::PerformanceInjury>,
        pub fascinate: Option<crate::bard::FascinatePerformance>,
        pub fascinate_immunity: BTreeMap<String, u64>,
        /// Casting -> listener -> countersong round expiration already retried.
        pub countersong_retries: BTreeMap<String, BTreeMap<String, u64>>,
        pub countersong: Option<crate::bard::CountersongPerformance>,
        pub competence: Option<crate::bard::CompetencePerformance>,
        /// Positive morale components already included in recorded save totals.
        pub save_morale_included: BTreeMap<String, BTreeMap<String, i32>>,
        pub courage: Option<crate::bard::CouragePerformance>,
        /// Previous performances whose listener-specific lingering effects remain.
        pub lingering_courage: Vec<crate::bard::CouragePerformance>,
    }
}
