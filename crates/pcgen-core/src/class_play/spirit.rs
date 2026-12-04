//! Spirit Shaman spirit form, detection, blessings, wardings, favored spirits, ghost warrior, possessions, recall spirit, and exorcisms.
use std::collections::BTreeMap;

define_play_section! {
    /// Spirit Shaman spirit form, detection, blessings, wardings, favored spirits, ghost warrior, possessions, recall spirit, and exorcisms.
    pub struct SpiritPlay {
        pub spirit_forms: Vec<crate::spirit_shaman::SpiritForm>,
        pub spirit_form_travel: Vec<crate::spirit_shaman::SpiritFormTravel>,
        pub spirit_form_touches: Vec<crate::spirit_shaman::SpiritFormTouchOutcome>,
        pub spirit_form_spell_checks: BTreeMap<String, crate::spirit_shaman::SpiritFormSpellCheck>,
        pub invalidated_spirit_form_spell_checks: Vec<crate::spirit_shaman::SpiritFormSpellCheck>,
        pub spirit_meditation: Option<crate::spirit_shaman::SpiritMeditation>,
        pub spirit_detection: Option<crate::spirit_shaman::SpiritDetection>,
        pub guide_magic_suppressions: Vec<crate::spirit_shaman::GuideMagicSuppression>,
        pub spirit_detection_dispels: BTreeMap<String, crate::spirit_shaman::SpiritDetectionDispel>,
        pub spirit_blessing_dispels: BTreeMap<String, crate::spirit_shaman::SpiritBlessingDispel>,
        pub spirit_warding_dispels: BTreeMap<String, crate::spirit_shaman::SpiritWardingDispel>,
        pub spirit_residual_auras: BTreeMap<String, crate::spirit_shaman::SpiritResidualAura>,
        pub spirit_blessing_rites: Vec<crate::spirit_shaman::SpiritBlessingRite>,
        pub spirit_blessing: Option<crate::spirit_shaman::SpiritBlessing>,
        pub spirit_warding_rites: Vec<crate::spirit_shaman::SpiritWardingRite>,
        pub spirit_wardings: Vec<crate::spirit_shaman::SpiritWarding>,
        pub favored_spirit_rites: Vec<crate::spirit_shaman::FavoredSpiritRite>,
        pub favored_spirit_protections: Vec<crate::spirit_shaman::FavoredSpiritProtection>,
        pub spirit_circle_save_baselines: BTreeMap<String, crate::spirit_shaman::SpiritWardSaveBaseline>,
        pub spirit_circle_ac_baselines: BTreeMap<String, crate::spirit_shaman::SpiritWardAcBaseline>,
        pub past_spirit_blessings: Vec<crate::spirit_shaman::SpiritBlessing>,
        pub spirit_category_evidence: BTreeMap<String, crate::spirit_shaman::SpiritCategoryEvidence>,
        pub spirit_ward_save_baseline: Option<crate::spirit_shaman::SpiritWardSaveBaseline>,
        pub spirit_ward_ac_baseline: Option<crate::spirit_shaman::SpiritWardAcBaseline>,
        pub weakened_spirits: Vec<crate::spirit_shaman::WeakenedSpirit>,
        pub follow_guide_retries: BTreeMap<String, crate::rogue::SlipperyMindRetry>,
        pub ghost_warrior_touches: BTreeMap<String, crate::spirit_shaman::GhostWarriorTouch>,
        pub ghost_warrior_weapon: Option<crate::spirit_shaman::GhostWarriorWeapon>,
        pub spirit_possessions: BTreeMap<String, crate::spirit_shaman::SpiritPossession>,
        pub ended_spirit_possessions: Vec<crate::spirit_shaman::EndedSpiritPossession>,
        pub recorded_deaths: BTreeMap<String, crate::spirit_shaman::RecordedDeath>,
        pub recall_spirit_uses: Vec<crate::spirit_shaman::RecallSpiritUse>,
        pub spirit_exorcisms: BTreeMap<String, crate::spirit_shaman::SpiritExorcism>,
        pub spirit_possession_bans: BTreeMap<String, BTreeMap<String, u64>>,
        pub next_incorporeal_melee: Option<(String, u64, u32)>,
    }
}
