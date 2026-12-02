//! Independent spell-resource identities for Complete Adventurer spell theft.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TheftSpell {
    /// Original casting track, retained through theft and absorption.
    #[serde(default)]
    pub source_class: Option<String>,
    pub spell: String,
    pub level: u32,
    pub caster_level: u32,
    pub save_dc: i32,
    pub arcane: bool,
    pub prepared_metamagic: Vec<String>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SpellResources {
    Prepared {
        spells: BTreeMap<String, TheftSpell>,
    },
    Spontaneous {
        known: BTreeMap<String, TheftSpell>,
        slots: BTreeMap<u32, u32>,
        blocked_until: BTreeMap<String, u64>,
    },
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CasterLedger {
    pub source: String,
    pub resources: SpellResources,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StolenSpell {
    pub owner: String,
    pub spell: TheftSpell,
    pub stolen_at: u64,
    pub expires: u64,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExternalSpellAttempt {
    pub actor: String,
    pub resource: String,
    pub spell: TheftSpell,
    pub seconds: u64,
    pub succeeded: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpellthiefReplacement {
    pub old_spell: String,
    pub new_spell: String,
    pub level: u32,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EnergyResistanceTheft {
    pub target: String,
    pub energy: crate::magic::Energy,
    pub amount: u32,
    pub expires: u64,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StealEnergyAttack {
    pub target: String,
    pub energy: Option<crate::magic::Energy>,
    pub random_roll: Option<u32>,
    pub source: String,
    pub source_expires: Option<u64>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpellResistanceTheft {
    pub target: String,
    pub original: u32,
    pub gained: u32,
    pub expires: u64,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StealSpellResistanceAttack {
    pub target: String,
    pub source: String,
    pub source_expires: Option<u64>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AbsorbSpellRequest {
    pub spell_level: u32,
    pub arcane: bool,
    pub targeted_not_area: bool,
    pub die: u32,
    pub discard: Vec<String>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImmediateAbsorption {
    pub spell_id: String,
    pub available_revision: u64,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StolenSpellEffect {
    pub target: String,
    pub casting: String,
    pub returns_at: u64,
    pub gained: bool,
    pub original: std::collections::BTreeMap<String, crate::combat::ActiveSpell>,
    pub borrowed_keys: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub original_stench: std::collections::BTreeMap<String, crate::combat::StenchAura>,
    #[serde(default)]
    pub stench_exposures: std::collections::BTreeMap<String, crate::combat::StenchExposure>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StealSpellEffectAttack {
    pub target: String,
    pub casting: String,
    pub random_roll: Option<u32>,
    pub can_affect_self: bool,
    pub dispelable: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StealSpellLikeAttack {
    pub target: String,
    pub ability_id: String,
    pub random_roll: Option<u32>,
    /// Dragon 353: spend the newly stolen use immediately instead of retaining it.
    #[serde(default)]
    pub consume: Option<SpelleaterConsumption>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpellLikeActivationInjury {
    pub hit_id: String,
    pub die: u32,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpellLikeEnvironmentCheck {
    pub kind: crate::tactics::DetectionEnvironment,
    pub die: u32,
    pub source: String,
    pub actual_during_activation: bool,
    #[serde(default)]
    pub spell: Option<SpellLikeDistractionSource>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpellLikeDistractionSource {
    pub casting: String,
    pub round: u32,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpellLikeSource {
    pub source: String,
    pub spell: String,
    pub spell_level: u32,
    pub caster_level: u32,
    pub save_dc: i32,
    pub remaining: Option<u32>,
    pub currently_available: bool,
    pub action: crate::magic::SpellCastingTime,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpellLikeOwnerSnapshot {
    pub seconds: u64,
    pub body: crate::class_play::TargetBody,
    pub creature_type: String,
    pub incorporeal: bool,
    pub spirit: Option<bool>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StolenSpellLike {
    #[serde(default)]
    pub owner_snapshot: Option<SpellLikeOwnerSnapshot>,
    pub owner: String,
    #[serde(default)]
    pub owner_creature_type: String,
    pub ability_id: String,
    pub ability: SpellLikeSource,
    pub expires: u64,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StealSpellAttack {
    pub target: String,
    pub requested: String,
    pub random_roll: Option<u32>,
    pub discard: Vec<String>,
    /// Immediate Spelleater consumption does not occupy stolen-spell storage.
    #[serde(default)]
    pub consume: Option<SpelleaterConsumption>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StolenSpellCast {
    #[serde(default)]
    pub immediate_absorption: bool,
    pub subsequent_turn: bool,
    pub action_available: bool,
    pub components_available: bool,
    pub armor_failure: u32,
    pub shield_failure: u32,
    pub failure_die: Option<u32>,
    pub deaf_die: Option<u32>,
    pub defensive_die: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExternalRangedDelivery {
    pub target: String,
    pub hit: bool,
    pub path: crate::class_play::TargetPath,
}

/// Original Dragon 353 options, independently identified before activation logic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpellthiefSubstitution {
    CursedBlow,
    HamperMagic,
    Spelleater,
    Spellskill,
    Trickster,
}
impl SpellthiefSubstitution {
    pub fn name(self) -> &'static str {
        match self {
            Self::CursedBlow => "Cursed Blow",
            Self::HamperMagic => "Hamper Magic",
            Self::Spelleater => "Spelleater",
            Self::Spellskill => "Spellskill",
            Self::Trickster => "Trickster",
        }
    }
    /// Replacement collisions established by the original article's lost features.
    /// This does not authorize selecting an otherwise unimplemented option.
    pub fn conflicts_with(self, other: Self) -> bool {
        use SpellthiefSubstitution::*;
        matches!(
            (self, other),
            (Trickster, Spellskill)
                | (Spellskill, Trickster)
                | (Trickster, CursedBlow)
                | (CursedBlow, Trickster)
        )
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpellthiefSubstitutionDefinition {
    pub option: SpellthiefSubstitution,
    pub selection_level: u32,
    pub printed_pages: Vec<u32>,
    pub replaced_rules: Vec<String>,
    pub rule_summary: String,
    pub unresolved_rules: Vec<String>,
    pub source_url: String,
    pub source_title: String,
    pub source_author: String,
    pub source_issue: u32,
}
/// Source records only: their presence grants no variant or changes to a draft.
pub fn dragon_353_substitutions() -> Vec<SpellthiefSubstitutionDefinition> {
    use SpellthiefSubstitution::*;
    let source = "https://archive.org/details/DragonMagazine260_201801/DragonMagazine353/";
    [
        (CursedBlow,5,vec![84,85],vec!["The Spellthief Sneak Attack increase at level 5; subsequent Spellthief Sneak Attack stays one die lower"],
            "A damaging Sneak Attack may spend a spell slot up to level 4 as a free action for a nonstacking attack/save/skill penalty. Duration uses Spellthief rounds; Will DC uses Charisma and caster level, bypassing SR.",
            vec!["The printed successful-save penalty equals the original slot-level penalty; no numerical correction is established","The printed level-7 example uses one minute, conflicting with the per-level-round duration","Native selection, replacement cost and immediate damaging-hit completion using spontaneous slots or ordinary prepared copies are implemented but unverified; literal save/duration policy requires adjudication","Historical acquisition, domain-only/prepared metamagic payment, complete external skill/attack consumers, ability classification and authoritative errata remain incomplete"]),
        (HamperMagic,3,vec![85],vec!["Steal Energy Resistance, including its later improvements","Steal Spell-Like Ability acquired at level 5"],
            "A Sneak Attack may forgo at least one die to reduce spell/SLA caster level by one per three Spellthief levels. A separate Will save can prevent a temporary inability to use supernatural abilities; duration is Spellthief rounds.",
            vec!["New stolen-spell and stolen-SLA uses apply the current user's caster-level reduction once while preserving original donor provenance; conversion to an own known spell reuses the already-adjusted preview","This transferred-energy combination is an explicit reading of CAd and Dragon 353, not published errata; existing effects retain their frozen caster level","Ability classification, SR interaction, overlapping applications and unsupported effect consumers remain incomplete"]),
        (Spelleater,7,vec![85],vec!["Absorb Spell"],
            "Spend a stolen spell or SLA as a swift action to heal twice its spell level, immediately or while stored. At Spellthief 12, consuming a stolen spell of level 5 or higher may instead reproduce Neutralize Poison, Remove Disease or Restoration on self at Spellthief caster level.",
            vec!["Advanced restorative replacement names a stolen spell; SLA eligibility for that replacement is not explicit","Atomic immediate consumption at willing/hostile theft, including full-storage spell theft, is implemented but unverified; no retained capacity or second source expenditure is charged","Restoration has native damage, single-ability drain, negative-level, recognized magical-penalty and fatigue recovery; historical experience-level recovery and unrecognized sources remain incomplete","Neutralize Poison ends temporary encounter conditions explicitly linked to recorded poison exposures; unbound flags, independent spell effects and complete native toxin resolution remain incomplete","Ability classification remains unresolved; consumed SLA energy ends the native held-use lockout, an explicit source interpretation rather than printed errata"]),
        (Spellskill,4,vec![85],vec!["Spellthief spells per day and spells known"],
            "Retain stolen-spell casting but replace native Spellthief casting with temporary enhancement bonuses to one skill pair. Bonus is floor(level/3), daily uses floor(level/2), duration level minutes. Pairs unlock at levels 4, 8, 11 and 14: Hide/Move Silently, Disable Device/Open Lock, Search/Spot, Jump/Tumble.",
            vec!["Activation action and ability classification are not stated in the article; explicit action rulings are recorded without assigning a printed default or Ex/Su/Sp type","Native adjudicated action expenditure, daily-use consumption, single-pair replacement and timed typed bonuses are implemented but unverified; externally resolved compatibility avoids double charging an already completed action","Sourced suppression/resumption removes or restores only the current effect before its original expiry; automatic classification-dependent suppression, interruption handling and historical acquisition remain incomplete","The bonus applies to eligible checks throughout class-level minutes; no next-check discharge, one-minute limit, spell-slot payment or stolen-energy payment is imposed"]),
        (Trickster,1,vec![85],vec!["Two skill points per Spellthief level, including first-level multiplication","Appraise, Bluff, Disable Device, Escape Artist, Hide, Jump, Move Silently, Open Lock, Search, Swim and Tumble as Spellthief class skills","Trapfinding","Spellthief Sneak Attack increases after the initial die","Baseline Spellthief casting progression"],
            "Use Bard spells-per-day and spells-known progression at Spellthief level, full Spellthief caster level, and the union of Bard and Spellthief spell lists. Spellthief Sneak Attack remains one die; other classes retain their own progression.",
            vec!["Replacement conflicts with Spellskill casting removal and the Sneak Attack increment surrendered by Cursed Blow","Native creation selection, casting capacities including acquired zero-base-slot entry levels with Charisma bonus slots, combined-list learning, class skills, skill budget, initial-only Sneak Attack and Trapfinding loss are implemented but unverified","Historical selection, later multiclass acquisition, retraining, complete spell definitions and unrecognized compatibility grants remain incomplete"]),
    ].into_iter().map(|(option,selection_level,printed_pages,replaced,summary,unresolved)|SpellthiefSubstitutionDefinition {
        option,selection_level,printed_pages,replaced_rules:replaced.into_iter().map(str::to_owned).collect(),rule_summary:summary.into(),
        unresolved_rules:unresolved.into_iter().map(str::to_owned).collect(),source_url:source.into(),
        source_title:"Spellthief Substitutions".into(),source_author:"Owen K. C. Stephens".into(),source_issue:353,
    }).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpelleaterRemedy {
    NeutralizePoison,
    RemoveDisease,
}

/// Dragon 353 p.85: a disposition of stolen energy, not a new casting track.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SpelleaterConsumption {
    Healing,
    NeutralizePoison,
    RemoveDisease,
    Restoration {
        #[serde(default)]
        drained_ability: Option<String>,
        #[serde(default)]
        other_components_resolved: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpellskillPair {
    Stealth,
    Mechanisms,
    Observation,
    Acrobatics,
}
impl SpellskillPair {
    pub fn minimum_level(self) -> u32 {
        match self {
            Self::Stealth => 4,
            Self::Mechanisms => 8,
            Self::Observation => 11,
            Self::Acrobatics => 14,
        }
    }
    pub fn skills(self) -> [&'static str; 2] {
        match self {
            Self::Stealth => ["Hide", "Move Silently"],
            Self::Mechanisms => ["Disable Device", "Open Lock"],
            Self::Observation => ["Search", "Spot"],
            Self::Acrobatics => ["Jump", "Tumble"],
        }
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpellskillEffect {
    pub pair: SpellskillPair,
    pub bonus: u32,
    pub expires: u64,
    /// The article does not specify an activation action or ability type.
    pub activation_source: String,
    #[serde(default)]
    pub activation_action: SpellskillActivationAction,
    /// Absent on older records whose exact activation second was not retained.
    #[serde(default)]
    pub started: Option<u64>,
    #[serde(default)]
    pub suppression_changes: Vec<SpellskillSuppressionChange>,
}
impl SpellskillEffect {
    pub fn suppressed(&self) -> bool {
        self.suppression_changes
            .last()
            .is_some_and(|change| change.suppressed)
    }
}

/// A separately sourced ruling, not an action assigned by Dragon #353.
/// ExternallyResolved records a completed activation without charging twice.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpellskillActivationAction {
    #[default]
    ExternallyResolved,
    Free,
    Swift,
    Immediate,
    Move,
    Standard,
    FullRound,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpellskillSuppressionChange {
    pub seconds: u64,
    pub suppressed: bool,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HamperMagicAttack {
    pub target: String,
    pub dice_forgone: u32,
    pub will_die: u32,
    /// Legacy input retained for saved declarations; resolution derives the
    /// actual target bonus from the registered encounter defenses.
    #[serde(default)]
    pub will_bonus: i32,
    /// Explicit external adjudication of article-silent SR/type interactions.
    pub adjudication: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HamperMagicEffect {
    pub caster_level_reduction: u32,
    pub supernatural_blocked: bool,
    pub expires: u64,
    pub adjudication: String,
}

/// A native damaging Sneak Attack, not a caller-declared hit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CursedBlowOpportunity {
    pub target: String,
    pub seconds: u64,
    pub sneak_damage: i64,
    pub physical_damage: i64,
    /// Only the immediately resulting state can complete this free-action rider.
    pub available_revision: u64,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CursedBlowEffect {
    pub target: String,
    pub penalty: u32,
    pub expires: u64,
    pub saved: bool,
    pub dc: i64,
    pub adjudication: String,
}

/// Captures the source baseline and the recipient's new-casting reduction.
/// Later Hamper Magic changes do not rewrite this already-created effect.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TransferredCastingLevel {
    pub resource: String,
    pub owner: String,
    pub donor_spell: String,
    pub donor_caster_level: u32,
    /// Actual actor attempting the new use, even for original-possessor SLAs.
    pub actor: String,
    /// Donor CL for direct use; self's pre-reduction own CL for conversion.
    pub base_caster_level: i32,
    pub effective_caster_level: i32,
    pub seconds: u64,
    pub hamper_magic: Option<HamperMagicEffect>,
    pub converted_own_spell: bool,
}
