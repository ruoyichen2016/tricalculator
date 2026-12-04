//! Controlled spells, ordinary casting checks, Wizard/spontaneous spellbooks, scrolls/inscriptions/Read Magic, Duskblade Arcane Attunement, Wu Jen, and Hexblade curses.
use super::EncounterPlane;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

define_play_section! {
    /// Controlled spells, ordinary casting checks, Wizard/spontaneous spellbooks, scrolls/inscriptions/Read Magic, Duskblade Arcane Attunement, Wu Jen, and Hexblade curses.
    pub struct ArcanePlay {
        pub spells: BTreeMap<String, ControlledSpell>,
        pub ordinary_defensive_casting: Option<crate::ordinary_casting::DefensiveCastingDeclaration>,
        pub ordinary_defensive_outcomes: Vec<crate::ordinary_casting::DefensiveCastingOutcome>,
        pub ordinary_casting_injuries: Vec<crate::ordinary_casting::OrdinaryCastingInjury>,
        pub ordinary_injury_outcomes: Vec<crate::ordinary_casting::OrdinaryInjuryOutcome>,
        pub ordinary_distractions: Vec<crate::ordinary_casting::OrdinaryDistraction>,
        pub ordinary_distraction_outcomes: Vec<crate::ordinary_casting::OrdinaryDistractionOutcome>,
        pub wizard_initial_book: Option<WizardInitialBook>,
        pub wizard_level_books: BTreeMap<u32, WizardLevelBook>,
        pub wizard_specialization: Option<WizardSpecialization>,
        pub core_spontaneous_acquisitions: Vec<CoreSpontaneousAcquisition>,
        pub magic_domain_scrolls: BTreeMap<String, MagicDomainScroll>,
        pub scroll_decipher_attempts: Vec<ScrollDecipherAttempt>,
        pub scroll_creator_readings: Vec<ScrollCreatorReading>,
        pub magical_inscriptions: BTreeMap<String, MagicalInscription>,
        pub read_magic_sessions: BTreeMap<String, ReadMagicSession>,
        pub read_magic_readings: BTreeMap<String, ReadMagicReading>,
        pub read_magic_ward_checks: BTreeMap<String, ReadMagicWardCheck>,
        pub dancing_lights: BTreeMap<String, DancingLights>,
        pub ghost_sounds: BTreeMap<String, GhostSound>,
        pub ghost_sound_listen_checks: BTreeMap<String, GhostSoundListenCheck>,
        pub hail_of_stone_areas: BTreeMap<String, crate::magic::HailOfStoneArea>,
        pub one_round_castings: BTreeMap<String, crate::magic::OneRoundCasting>,
        /// Spellbook labels normalized to lowercase; knowledge and preparations stay separate.
        pub wu_jen_book_access: BTreeMap<String, crate::magic::WuJenBookAccess>,
        pub wu_jen_writings: BTreeMap<String, crate::magic::WuJenWriting>,
        pub wu_jen_borrowed_preparations: Vec<crate::magic::BorrowedBookPreparation>,
        pub spellbook_ink: crate::magic::SpellbookInkStock,
        pub wu_jen_book_reconstructions: BTreeMap<String, crate::magic::WuJenBookReconstruction>,
        pub guardian_spirit_save: Option<crate::magic::GuardianSpiritSave>,
        pub wu_jen_taboo_breaches: BTreeMap<String, crate::magic::WuJenTabooBreach>,
        pub watchful_spirit_initiative: BTreeMap<String, crate::magic::WatchfulSpiritInitiative>,
        pub hexblade_curse_turn: Option<u64>,
        pub hexblade_curse_endings: Vec<crate::hexblade::HexbladeCurseEnd>,
        pub hexblade_fall: Option<String>,
        pub hexblade_supernatural_suppressed: bool,
        pub hexblade_curses: Vec<crate::hexblade::HexbladeCurse>,
        pub hexblade_curse_save_immunity: BTreeMap<String, u64>,
        pub hexblade_unluck_until: Option<u64>,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ControlledSpell {
    pub spell: String,
    pub original_caster: String,
    pub original_caster_level: u32,
    pub spell_level: u32,
    pub original_divine: bool,
    pub concentration: bool,
    pub controllable: bool,
    pub dismissible: bool,
    /// None means no fixed duration limit; the concentration/tail rule still applies.
    pub remaining_rounds: Option<u32>,
    pub concentration_tail_rounds: u32,
    pub tail_remaining: Option<u32>,
    /// Variables fixed at original casting, never recomputed for the new controller.
    pub variables: BTreeMap<String, String>,
    pub controller: SpellController,
    pub control_mode: Option<ControlMode>,
    pub awaiting_reassertion: bool,
    pub ended: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpellController {
    Original,
    Incantatrix,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ControlMode {
    Seize,
    Snatch,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case", deny_unknown_fields)]
pub enum ControlEvent {
    Acquire {
        mode: ControlMode,
        track: String,
        distance_feet: u32,
        willing: bool,
        roll: u32,
        original_roll: u32,
    },
    Maintain,
    Lapse,
    Reassert {
        roll: u32,
    },
    DeclineReassertion,
    Dismiss {
        track: String,
        roll: u32,
        original_roll: u32,
    },
    AdvanceTime {
        rounds: u32,
    },
    Dispel,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReadMagicSession {
    pub started: u64,
    pub expires: u64,
    pub caster_level: i32,
    pub source: String,
    pub ended: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReadMagicReading {
    pub session: String,
    pub writing: String,
    pub started: u64,
    pub completed: u64,
    pub pages: u32,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MagicalInscription {
    /// Identity of this exact physical inscription, including folio/section.
    pub document: String,
    pub pages: u32,
    pub source: String,
    pub deciphered: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReadMagicWardCheck {
    pub session: String,
    pub inscription: String,
    pub document: String,
    pub kind: String,
    pub spell_level: Option<u32>,
    pub seconds: u64,
    pub die: u32,
    pub total: i64,
    pub dc: u32,
    pub passed: bool,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DancingLightPoint {
    pub position: [i32; 2],
    pub ended: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DancingLights {
    #[serde(default)]
    pub moves: Vec<DancingLightMove>,
    pub started: u64,
    pub expires: u64,
    pub range_feet: u32,
    pub plane: EncounterPlane,
    pub points: Vec<DancingLightPoint>,
    pub source: String,
    pub ended: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DancingLightMove {
    pub seconds: u64,
    pub round: u64,
    pub positions: Vec<[i32; 2]>,
    pub path_feet: Vec<u32>,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GhostSound {
    #[serde(default)]
    pub proofs: BTreeMap<String, String>,
    #[serde(default)]
    pub warnings: BTreeMap<String, GhostSoundWarning>,
    #[serde(default)]
    pub warning_disbelief: BTreeMap<String, GhostSoundDisbelief>,
    pub position: [i32; 2],
    pub plane: EncounterPlane,
    pub started: u64,
    pub expires: u64,
    pub character: String,
    pub human_volume: u32,
    pub save_dc: i32,
    pub source: String,
    pub ended: Option<String>,
    pub heard: BTreeMap<String, String>,
    pub disbelief: BTreeMap<String, GhostSoundDisbelief>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GhostSoundDisbelief {
    pub seconds: u64,
    pub die: u32,
    pub bonus: i32,
    pub passed: bool,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GhostSoundWarning {
    pub from: String,
    pub seconds: u64,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GhostSoundListenCheck {
    #[serde(default)]
    pub listener_position: Option<[i32; 2]>,
    #[serde(default)]
    pub revision: u64,
    #[serde(default)]
    pub reactive_from_movement: bool,
    pub casting: String,
    pub listener: String,
    pub seconds: u64,
    pub die: u32,
    pub total: i64,
    pub base_dc: i32,
    pub distance_feet: u32,
    pub doors: u32,
    pub walls: u32,
    pub distracted: bool,
    pub dc: i64,
    pub passed: bool,
    pub retry: bool,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MagicDomainScroll {
    pub document: String,
    pub spell: String,
    pub spell_level: u32,
    pub caster_level: u32,
    pub source: String,
    pub registered: u64,
    pub consumed: bool,
}

/// A physical-writing check; successful reading is not scroll activation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScrollDecipherAttempt {
    pub document: String,
    pub scroll: String,
    pub seconds: u64,
    pub die: u32,
    pub total: i64,
    pub dc: u32,
    pub school_modifier: i32,
    #[serde(default)]
    pub included_school_modifier: bool,
    pub scroll_synergy: i32,
    #[serde(default)]
    pub included_scroll_synergy: bool,
    #[serde(default)]
    pub take_ten: bool,
    #[serde(default)]
    pub threatened_or_distracted: bool,
    pub source: String,
    pub success: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScrollCreatorReading {
    pub document: String,
    pub scroll: String,
    pub creator: String,
    pub seconds: u64,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CoreSpontaneousAcquisition {
    pub class_id: String,
    pub class_level: u32,
    pub spell: String,
    pub spell_level: u32,
    pub replaced: Option<String>,
    pub seconds: u64,
    pub source: String,
    #[serde(default)]
    pub charisma: Option<i32>,
    #[serde(default)]
    pub known_limit: Option<u32>,
    #[serde(default)]
    pub highest_castable: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WizardInitialBook {
    pub book: String,
    pub intelligence: i32,
    pub spells: Vec<crate::DraftSpell>,
    pub source: String,
    pub seconds: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WizardLevelBook {
    pub class_level: u32,
    pub book: String,
    pub intelligence: i32,
    pub highest_castable: u32,
    pub spells: Vec<crate::DraftSpell>,
    pub source: String,
    pub seconds: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WizardSpecialization {
    pub school: Option<String>,
    pub prohibited: Vec<String>,
    pub source: String,
    pub seconds: u64,
}
