//! Native Spirit Shaman daily meditation records; no reference tag format.
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpiritWardAcBaseline {
    pub included: u32,
    pub totals: [i32; 2],
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpiritCategoryEvidence {
    pub kind: SpiritEvidenceKind,
    pub source: String,
    pub expires: Option<u64>,
    pub creature_type: String,
    pub body: crate::class_play::TargetBody,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpiritWardSaveBaseline {
    pub included: [u32; 3],
    pub totals: [i32; 3],
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpiritBlessingRite {
    pub started: u64,
    pub ready_at: u64,
    pub caster_level: u32,
    pub source: String,
    pub ended: Option<(u64, String)>,
    pub completed: bool,
    pub injuries: Vec<SpiritRiteInjury>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpiritRiteInjury {
    pub seconds: u64,
    pub damage: i64,
    pub continuous: bool,
    pub die: Option<u32>,
    pub total: Option<i64>,
    pub passed: Option<bool>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpiritBlessing {
    /// None identifies legacy records with no trustworthy suppression history.
    #[serde(default)]
    pub status_history: Option<Vec<SpiritBlessingStatus>>,
    pub created: u64,
    pub caster_level: u32,
    pub source: String,
    pub ended: Option<(u64, String)>,
    pub suppressed: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpiritBlessingStatus {
    pub seconds: u64,
    pub active: bool,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpiritResidualAura {
    pub x: i32,
    pub y: i32,
    pub plane: crate::class_play::EncounterPlane,
    pub original_power: u32,
    pub ended_at: u64,
    pub expires: u64,
    pub die: u32,
    pub source: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpiritEvidenceKind {
    AstralFormOrBody,
    SpiritFolk,
    Telthor,
    SpellCreatedSpirit,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpiritObservation {
    pub target: String,
    pub source: String,
    pub within_cone: bool,
    pub in_line_of_sight: bool,
    pub stone_inches: u32,
    pub metal_inches: u32,
    pub wood_or_dirt_inches: u32,
    pub lead_sheet: bool,
    pub additional: Option<(SpiritEvidenceKind, String)>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpiritDetection {
    #[serde(default)]
    pub guide_source: Option<String>,
    pub area: String,
    pub caster_level: u32,
    pub expires: u64,
    pub next_study: u64,
    pub concentration_until: u64,
    pub rounds: u32,
    pub injuries: Vec<crate::tactics::DetectionConcentrationDamage>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpiritDetectionDispel {
    #[serde(default)]
    pub greater: bool,
    pub attacker: String,
    pub seconds: u64,
    pub caster_level: u32,
    pub die: u32,
    pub total: i64,
    pub dc: i64,
    pub dispelled: bool,
    pub source: String,
    pub detection: SpiritDetection,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpiritBlessingDispel {
    pub attacker: String,
    pub seconds: u64,
    pub caster_level: u32,
    pub greater: bool,
    pub die: u32,
    pub total: i64,
    pub dc: i64,
    pub dispelled: bool,
    pub source: String,
    pub blessing: SpiritBlessing,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecallSpiritUse {
    pub target: String,
    pub seconds: u64,
    pub source: String,
    pub succeeded: bool,
    #[serde(default)]
    pub resistance: Option<RecallSpiritResistance>,
    #[serde(default)]
    pub ability_damage_restored: std::collections::BTreeMap<String, u32>,
    #[serde(default)]
    pub cured_disease_sources: Vec<String>,
    #[serde(default)]
    pub injury_checks: Vec<RecallSpiritInjury>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecallSpiritInjury {
    pub hit: String,
    pub damage: i64,
    #[serde(default)]
    pub continuous: bool,
    pub die: u32,
    pub total: i64,
    pub dc: i64,
    pub passed: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecallSpiritResistance {
    pub die: u32,
    pub caster_level: i32,
    pub penetration_bonus: i32,
    pub resistance: u32,
    pub total: i64,
    pub passed: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecordedDeath {
    pub seconds: u64,
    pub source: String,
    pub revived: Option<u64>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpiritPossession {
    pub possessor: String,
    pub source: String,
    pub recorded_at: u64,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EndedSpiritPossession {
    pub host: String,
    pub possession: SpiritPossession,
    pub ended: u64,
    pub source: String,
    /// Only a resolved native Exorcism creates its same-host 24-hour ban.
    pub exorcism: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpiritExorcism {
    pub host: String,
    pub possessor: String,
    pub seconds: u64,
    pub die: u32,
    pub total: i64,
    pub dc: i64,
    pub expelled: bool,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GhostWarriorWeapon {
    pub equipment: String,
    pub held: bool,
    pub suppressed: bool,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GhostWarriorTouch {
    pub attacker: String,
    pub seconds: u64,
    pub die: u32,
    pub attack_bonus: i32,
    pub normal_ac: i32,
    pub contact: bool,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WeakenedSpirit {
    pub target: String,
    pub source: String,
    pub expires: u64,
    pub rounds: u32,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpiritMeditation {
    pub scheduled_second: u32,
    pub sessions: Vec<SpiritMeditationSession>,
    #[serde(default)]
    pub cast_tracking_started: Option<u64>,
    #[serde(default)]
    pub expenditures: Vec<SpiritSlotExpenditure>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpiritSlotExpenditure {
    pub seconds: u64,
    pub level: u32,
    pub count: u32,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpiritMeditationSession {
    pub day: u64,
    pub started: u64,
    pub class_level: u32,
    pub source: String,
    pub completed: Option<u64>,
    pub interrupted: Option<(u64, String)>,
    /// Retrieval will consume this completed meditation once, not every spell.
    pub retrieval_committed: bool,
    #[serde(default)]
    pub recovery_applied: bool,
    #[serde(default)]
    pub retrieved: Vec<RetrievedSpiritSpell>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RetrievedSpiritSpell {
    pub spell: String,
    pub base_level: u32,
    pub retrieval_level: u32,
    pub metamagic: Vec<crate::magic::SpellRule>,
    #[serde(default)]
    pub heighten_to: Option<u32>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpiritRetrievalChoice {
    pub spell: String,
    #[serde(default)]
    pub metamagic: Vec<crate::magic::SpellRule>,
    #[serde(default)]
    pub heighten_to: Option<u32>,
}

/// A native temporary form; base creature subtype evidence is never overwritten.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpiritForm {
    #[serde(default)]
    pub suppression_history: Vec<SpiritFormSuppression>,
    /// Actual grapple/pin conditions released when corporeality is lost.
    #[serde(default)]
    pub released_grapples: Vec<crate::class_play::EncounterCondition>,
    #[serde(default)]
    pub inside_solid: bool,
    pub started: u64,
    pub expires: u64,
    pub source: String,
    pub ended: Option<(u64, String)>,
    pub suppressed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpiritFormTouch {
    pub target: String,
    pub attack_die: u32,
    pub confirmation: Option<u32>,
    pub damage_dice: Vec<u32>,
    pub concealment: u32,
    pub concealment_die: Option<u32>,
    pub concealment_retry: Option<u32>,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpiritFormTouchOutcome {
    pub request: SpiritFormTouch,
    pub seconds: u64,
    pub attack_bonus: i32,
    pub armor_class: i32,
    pub hit: bool,
    pub critical: bool,
    pub damage: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpiritFormWeaponDefense {
    pub seconds: u64,
    pub source_incorporeal: bool,
    pub weakened: bool,
    pub resolved: bool,
    pub immune: bool,
    pub ignored: bool,
    pub ghost_touch: Option<bool>,
    pub die: Option<u32>,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpiritFormSpellCheck {
    #[serde(default)]
    pub form_sequence: u64,
    #[serde(default)]
    pub form_epoch: u64,
    pub casting: String,
    pub spell: String,
    pub outcome: String,
    pub seconds: u64,
    pub form_started: u64,
    pub die: u32,
    pub ignored: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpiritFormMove {
    pub x: i32,
    pub y: i32,
    pub path_feet: u32,
    pub largest_crossed_object_space: u32,
    pub destination_inside: bool,
    pub adjacent_to_exterior: bool,
    pub force_path_clear: bool,
    pub opportunities_resolved: bool,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpiritFormTravel {
    pub seconds: u64,
    pub from: [i32; 2],
    pub movement: SpiritFormMove,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpiritFormSuppression {
    pub seconds: u64,
    pub suppressed: bool,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GuideMagicSuppression {
    #[serde(default)]
    pub interrupted_magic: Vec<crate::tactics::SpellthiefDetectMagic>,
    #[serde(default)]
    pub interrupted_evil: Vec<crate::tactics::EvilDetection>,
    #[serde(default)]
    pub interrupted_augments: Vec<(String, crate::hexblade::AugmentFamiliarSession)>,
    pub event: String,
    pub started: u64,
    pub source: String,
    pub ended: Option<(u64, String)>,
    pub interrupted_detections: Vec<SpiritDetection>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpiritWardingRite {
    pub center: String,
    pub rite: SpiritBlessingRite,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpiritWarding {
    pub center: String,
    pub created: u64,
    pub caster_level: u32,
    pub expires: u64,
    pub source: String,
    pub ended: Option<(u64, String)>,
    pub suppressed: bool,
    pub paths: std::collections::BTreeMap<String, SpiritWardingPath>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpiritWardingPath {
    pub center_plane: crate::class_play::EncounterPlane,
    pub target_plane: crate::class_play::EncounterPlane,
    pub center_position: [i32; 2],
    pub target_position: [i32; 2],
    pub path: crate::class_play::TargetPath,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpiritWardingDispel {
    pub ward_index: usize,
    pub ward: SpiritWarding,
    pub attacker: String,
    pub seconds: u64,
    pub caster_level: u32,
    pub greater: bool,
    pub path: crate::class_play::TargetPath,
    pub die: u32,
    pub total: i64,
    pub dc: i64,
    pub dispelled: bool,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FavoredSpiritRite {
    pub rite: SpiritBlessingRite,
    pub xp_event: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FavoredSpiritProtection {
    pub rite_index: usize,
    pub created: u64,
    pub source: String,
    pub ended: Option<(u64, String)>,
    pub suppressed: bool,
    pub trigger: Option<FavoredSpiritTrigger>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FavoredSpiritTrigger {
    pub seconds: u64,
    pub caster_level: u32,
    pub hp_before: i64,
    pub hp_after: i64,
    pub zero_scores: Vec<String>,
    pub source: String,
}
