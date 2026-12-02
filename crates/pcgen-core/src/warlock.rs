//! Native Complete Arcane crafting prerequisite substitutions, independent of item output.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InvocationGrade {
    Least,
    Lesser,
    Greater,
    Dark,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlastShape {
    EldritchSpear,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlastEssence {
    SickeningBlast,
    FrightfulBlast,
    HellrimeBlast,
    BeshadowedBlast,
    BrimstoneBlast,
    BewitchingBlast,
    NoxiousBlast,
    VitriolicBlast,
    UtterdarkBlast,
    RepellingBlast,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BlastParameters {
    pub range_feet: u32,
    pub equivalent_level: u32,
    pub shape: Option<BlastShape>,
    #[serde(default)]
    pub essence: Option<BlastEssence>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InvocationReplacement {
    pub old: String,
    pub new: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InvocationAcquisition {
    pub learned: String,
    pub replacement: Option<InvocationReplacement>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActiveSkillInvocation {
    pub caster_level: u32,
    pub expires: u64,
    #[serde(default)]
    pub save: Option<crate::magic::SaveKind>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InvocationInjury {
    pub hit_id: String,
    pub die: u32,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InvocationVisionRequest {
    pub target: String,
    pub otherwise_visible: bool,
    pub unlit: bool,
    pub magical_darkness: bool,
    pub invisible: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EldritchBlastDelivery {
    #[serde(default)]
    pub repelling: Option<RepellingImpact>,
    pub casting: String,
    pub attack_die: u32,
    pub confirmation: Option<u32>,
    pub target_in_melee: bool,
    pub concealment: u32,
    pub concealment_die: Option<u32>,
    #[serde(default)]
    pub incorporeal_die: Option<u32>,
    pub defense: crate::class_play::DefenseRequest,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SkillInvocationActivation {
    pub name: String,
    #[serde(default)]
    pub blast_shape: Option<BlastShape>,
    #[serde(default)]
    pub blast_essence: Option<BlastEssence>,
    #[serde(default)]
    pub save: Option<crate::magic::SaveKind>,
    pub armor: crate::magic::ArmorContext,
    pub standard_available: bool,
    pub somatic_available: bool,
    pub defensive_die: Option<u32>,
    pub failure_die: Option<u32>,
    #[serde(default)]
    pub injuries: Vec<InvocationInjury>,
}
pub const INVOCATION_LEVELS: [u32; 12] = [1, 2, 4, 6, 8, 10, 11, 13, 15, 16, 18, 20];
pub fn invocation_grade_limit(level: u32) -> InvocationGrade {
    match level {
        0..=5 => InvocationGrade::Least,
        6..=10 => InvocationGrade::Lesser,
        11..=15 => InvocationGrade::Greater,
        _ => InvocationGrade::Dark,
    }
}
/// CAr pp.8-10, 131: selection catalogue only; names do not execute effects.
pub fn invocation_catalog() -> Vec<(&'static str, InvocationGrade)> {
    let mut result = vec![];
    for (grade, names) in [
        (
            InvocationGrade::Least,
            &[
                "Baleful Utterance",
                "Beguiling Influence",
                "Breath of the Night",
                "Dark One's Own Luck",
                "Darkness",
                "Devil's Sight",
                "Earthen Grasp",
                "Eldritch Spear",
                "Entropic Warding",
                "Frightful Blast",
                "Hideous Blow",
                "Leaps and Bounds",
                "Miasmic Cloud",
                "See the Unseen",
                "Sickening Blast",
                "Spiderwalk",
                "Summon Swarm",
            ][..],
        ),
        (
            InvocationGrade::Lesser,
            &[
                "Beshadowed Blast",
                "Brimstone Blast",
                "Charm",
                "Curse of Despair",
                "The Dead Walk",
                "Eldritch Chain",
                "Fell Flight",
                "Flee the Scene",
                "Hellrime Blast",
                "Hungry Darkness",
                "Stony Grasp",
                "Voidsense",
                "Voracious Dispelling",
                "Walk Unseen",
                "Wall of Gloom",
            ][..],
        ),
        (
            InvocationGrade::Greater,
            &[
                "Bewitching Blast",
                "Chilling Tentacles",
                "Devour Magic",
                "Eldritch Cone",
                "Enervating Shadow",
                "Noxious Blast",
                "Repelling Blast",
                "Tenacious Plague",
                "Vitriolic Blast",
                "Wall of Perilous Flame",
                "Warlock's Call",
            ][..],
        ),
        (
            InvocationGrade::Dark,
            &[
                "Dark Discorporation",
                "Dark Foresight",
                "Eldritch Doom",
                "Path of Shadow",
                "Retributive Invisibility",
                "Utterdark Blast",
                "Word of Changing",
            ][..],
        ),
    ] {
        result.extend(names.iter().map(|name| (*name, grade)));
    }
    result
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImbueSpellRequest {
    pub project: String,
    pub creation_feat: String,
    pub spell: String,
    pub spell_level: u32,
    pub divine: bool,
    pub die: Option<u32>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImbueSpellAttempt {
    pub project: String,
    pub creation_feat: String,
    pub spell: String,
    pub spell_level: u32,
    pub divine: bool,
    pub character_level: u32,
    pub total: i64,
    pub dc: i64,
    pub succeeded: bool,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ImbueItemLedger {
    pub attempts: Vec<ImbueSpellAttempt>,
    pub failed_at_level: BTreeMap<String, u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BrimstoneBurn {
    pub target: String,
    pub next_tick: u64,
    pub expires: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VitriolicAcid {
    pub target: String,
    pub next_tick: u64,
    pub expires: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RepellingImpact {
    pub distance_die: u32,
    pub travelled_feet: u32,
    pub destination_x: i32,
    pub destination_y: i32,
    pub directly_away: bool,
    pub solid_collision: bool,
    pub collision_dice: Vec<u32>,
}

/// Declarative invocation definition (`[[invocations]]` in RAW TOML).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InvocationDefinition {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub classes: Vec<String>,
    pub grade: InvocationGrade,
    #[serde(default)]
    pub equivalent_level: u32,
    #[serde(default)]
    pub blast_shape: Option<BlastShape>,
    #[serde(default)]
    pub blast_essence: Option<BlastEssence>,
    #[serde(default)]
    pub breath_effect: bool,
    #[serde(default)]
    pub duration: String,
    #[serde(default)]
    pub saving_throw: Option<String>,
    #[serde(default)]
    pub spell_resistance: bool,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub page: Option<u32>,
}

/// Declarative invocation-using class progression metadata on `ClassMagic`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InvocationClass {
    #[serde(default)]
    pub ability: Option<String>,
    #[serde(default)]
    pub known_by_level: BTreeMap<String, u32>,
    #[serde(default)]
    pub max_grade_by_level: BTreeMap<String, InvocationGrade>,
    #[serde(default)]
    pub eldritch_blast_dice_by_level: BTreeMap<String, u32>,
    #[serde(default)]
    pub breath_weapon_dice_by_level: BTreeMap<String, u32>,
}
