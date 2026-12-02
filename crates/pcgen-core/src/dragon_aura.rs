//! PHB II pp.12-13: independently modeled Draconic Aura choices.
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DraconicAura {
    EnergyShield,
    Power,
    Presence,
    Resistance,
    Senses,
    Toughness,
    Vigor,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EnergyShieldContact {
    NaturalWeapon,
    NonreachMeleeWeapon,
    ReachMeleeWeapon,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EnergyShieldHit {
    pub energy: crate::magic::Energy,
    pub damage: u32,
    pub resolved: bool,
}

/// PHB II p.13: exact current-totem adaptation, separate from active auras.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DraconicAdaptation {
    UnderwaterBreathing,
    Ventriloquism,
    EndureElements,
    SpiderClimb,
    FeatherFall,
    RedSkillBonus,
    IceWalking,
}
impl DraconicAdaptation {
    pub fn spell_like(self) -> Option<(&'static str, bool)> {
        match self {
            Self::Ventriloquism => Some(("Ventriloquism", false)),
            Self::EndureElements => Some(("Endure Elements", true)),
            Self::SpiderClimb => Some(("Spider Climb", true)),
            Self::FeatherFall => Some(("Feather Fall", true)),
            _ => None,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SharedDraconicAdaptation {
    pub adaptation: DraconicAdaptation,
    pub recipients: std::collections::BTreeSet<String>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DraconicAdaptationEffect {
    pub adaptation: DraconicAdaptation,
    pub expires: u64,
    #[serde(default = "self_target")]
    pub target: String,
    #[serde(default)]
    pub shared_from: Option<String>,
    #[serde(default)]
    pub sharing_rescinded: bool,
}
fn self_target() -> String {
    "self".into()
}
/// Source-bound descent progress; elapsed travel is settled with the clock.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DraconicFeatherDescent {
    pub casting: String,
    pub started: u64,
    pub settled_at: u64,
    pub height_feet: u32,
    pub remaining_feet: u32,
    pub ended: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DraconicAdaptationActivation {
    pub adaptation: DraconicAdaptation,
    pub seconds: u64,
    pub class_level: u32,
    pub caster_level: i32,
    pub save_dc: i32,
    pub defensive_die: Option<u32>,
    pub threats_resolved: bool,
    pub injuries: Vec<crate::spelltheft::SpellLikeActivationInjury>,
    pub environment: Vec<crate::spelltheft::SpellLikeEnvironmentCheck>,
    pub recipients: std::collections::BTreeSet<String>,
    #[serde(default)]
    pub immediate_action_spent: bool,
    pub standard_action_spent: bool,
    pub swift_action_spent: bool,
    pub passed: bool,
    pub castings: Vec<String>,
    pub facts: Vec<String>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TotemRitualDay {
    pub seconds: u64,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TotemRitual {
    pub old_totem: String,
    pub new_totem: String,
    pub mentor: String,
    pub mentor_level: u32,
    pub mentor_source: String,
    pub started: u64,
    pub days: Vec<TotemRitualDay>,
    pub ended: Option<String>,
    pub completed: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VentriloquismProjection {
    pub x: i32,
    pub y: i32,
    pub expires: u64,
    pub suppressed: bool,
    #[serde(default)]
    pub suppression_sources: std::collections::BTreeSet<String>,
    pub heard: std::collections::BTreeSet<String>,
    pub disbelief: std::collections::BTreeMap<String, bool>,
    pub utterances: Vec<String>,
    #[serde(default)]
    pub proof_evidence: Vec<IllusionProof>,
    #[serde(default)]
    pub warnings: std::collections::BTreeMap<String, IllusionWarning>,
    #[serde(default)]
    pub warning_saves: std::collections::BTreeSet<String>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IllusionProof {
    pub listener: String,
    pub source: String,
    pub prior_disbelief: Option<bool>,
    pub seconds: u64,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IllusionWarning {
    pub from: String,
    pub source: String,
    pub seconds: u64,
}
