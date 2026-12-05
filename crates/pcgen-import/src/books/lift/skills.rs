//! Stateless skill name, rank `(h, c)`, class-skill, and modifier coalescing lifts.
//!
//! Normalizes 3.0e, 3.5e, and Pathfinder 1e authored skill references into
//! coordinate-free [`FacetMask`] bitmasks and [`SkillCoord`] `(h, c)` coordinates
//! while coalescing same-source, same-value racial/entity bonuses (such as Elf
//! `+2 Listen / +2 Search / +2 Spot` -> single unified `FacetMask::PERCEPTION` `+2`)
//! to eliminate double-stacking across consolidated skill cuts.

use pcgen_core::coords::SkillCoord;
use pcgen_core::facet_mask::{CutSpec, FacetMask, ModifierClassification, OpenSubTrackKind};
use pcgen_core::rational::Rational;
use pcgen_core::{
    Effect, EffectAction, EffectPhase, Modifier, ModifierOperation, Predicate, Provenance,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Sourcebook edition dialect for stateless normalization (`Lift_d: TOML_d -> U`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceDialect {
    Dnd30,
    Dnd35,
    Pf1,
}

impl SourceDialect {
    /// Infer the sourcebook dialect from a `book.toml` `edition` string.
    pub fn from_edition_str(edition: &str) -> Self {
        let lower = edition.trim().to_ascii_lowercase();
        if lower.starts_with("3.0") || lower == "dnd30" {
            Self::Dnd30
        } else if lower.starts_with("pf1") || lower.contains("pathfinder") {
            Self::Pf1
        } else {
            Self::Dnd35
        }
    }
}

/// Coordinate-free lifted reference to a skill or open sub-track.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct LiftedSkillRef {
    pub mask: FacetMask,
    pub sub_track: Option<(OpenSubTrackKind, String)>,
    pub source_name: String,
}

/// Coordinate-free lifted class-skill grant set for a class or variant.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct LiftedClassSkills {
    pub mask: FacetMask,
    pub open_sub_tracks: Vec<(OpenSubTrackKind, String)>,
    pub unrecognized: Vec<String>,
}

/// Coordinate-free lifted skill rank allocation over `(FacetMask, SkillCoord)`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct LiftedSkillRank {
    pub mask: FacetMask,
    pub coord: SkillCoord,
    pub sub_track: Option<(OpenSubTrackKind, String)>,
}

/// Coalesced coordinate-free skill modifier over [`FacetMask`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LiftedSkillBonus {
    pub phase: EffectPhase,
    pub mask: FacetMask,
    pub sub_track: Option<(OpenSubTrackKind, String)>,
    pub operation: ModifierOperation,
    pub value: Rational,
    pub bonus_type: Option<String>,
    pub stack_key: Option<String>,
    pub condition: Option<Predicate>,
    pub effect_condition: Option<Predicate>,
    pub source: Provenance,
    pub coalesced_from: Vec<String>,
}

/// Projection of a [`LiftedSkillBonus`] onto a concrete [`CutSpec`] skill entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectedSkillBonus {
    pub skill_id: String,
    pub classification: ModifierClassification,
    pub value: Rational,
    pub bonus_type: Option<String>,
}

const ALL_KNOWLEDGE_MASK: FacetMask = FacetMask::from_bits(
    FacetMask::KNOWLEDGE_ARCANA.bits()
        | FacetMask::KNOWLEDGE_DUNGEONEERING.bits()
        | FacetMask::KNOWLEDGE_ENGINEERING.bits()
        | FacetMask::KNOWLEDGE_GEOGRAPHY.bits()
        | FacetMask::KNOWLEDGE_HISTORY.bits()
        | FacetMask::KNOWLEDGE_LOCAL.bits()
        | FacetMask::KNOWLEDGE_NATURE.bits()
        | FacetMask::KNOWLEDGE_NOBILITY.bits()
        | FacetMask::KNOWLEDGE_PLANES.bits()
        | FacetMask::KNOWLEDGE_RELIGION.bits()
        | FacetMask::KNOWLEDGE_PSIONICS.bits()
        | FacetMask::KNOWLEDGE_OTHER.bits(),
);

fn parse_parenthesized(raw: &str) -> (&str, Option<&str>) {
    let trimmed = raw.trim();
    if let Some((head, rest)) = trimmed.split_once('(') {
        if let Some(inner) = rest.strip_suffix(')') {
            let sub = inner.trim();
            if !sub.is_empty() {
                return (head.trim(), Some(sub));
            }
        }
    }
    (trimmed, None)
}

fn lift_knowledge_subtrack(sub: Option<&str>) -> (FacetMask, Option<(OpenSubTrackKind, String)>) {
    let Some(detail) = sub else {
        return (ALL_KNOWLEDGE_MASK, None);
    };
    let lower = detail.trim().to_ascii_lowercase();
    match lower.as_str() {
        "all" | "all skills" | "any" => (ALL_KNOWLEDGE_MASK, None),
        "arcana" | "arcane" => (FacetMask::KNOWLEDGE_ARCANA, None),
        "dungeoneering" => (FacetMask::KNOWLEDGE_DUNGEONEERING, None),
        "engineering"
        | "architecture"
        | "architecture and engineering"
        | "architecture & engineering" => (FacetMask::KNOWLEDGE_ENGINEERING, None),
        "geography" => (FacetMask::KNOWLEDGE_GEOGRAPHY, None),
        "history" => (FacetMask::KNOWLEDGE_HISTORY, None),
        "local" => (FacetMask::KNOWLEDGE_LOCAL, None),
        "nature" => (FacetMask::KNOWLEDGE_NATURE, None),
        "nobility" | "nobility and royalty" | "nobility & royalty" => {
            (FacetMask::KNOWLEDGE_NOBILITY, None)
        }
        "planes" | "the planes" => (FacetMask::KNOWLEDGE_PLANES, None),
        "religion" => (FacetMask::KNOWLEDGE_RELIGION, None),
        "psionics" => (FacetMask::KNOWLEDGE_PSIONICS, None),
        _ => (
            FacetMask::KNOWLEDGE_OTHER,
            Some((OpenSubTrackKind::Knowledge, detail.to_string())),
        ),
    }
}

fn lift_open_family(
    dialect: SourceDialect,
    head_lower: &str,
    sub: Option<&str>,
) -> Option<(FacetMask, Option<(OpenSubTrackKind, String)>)> {
    let normalized_head = head_lower.strip_prefix("type.").unwrap_or(head_lower);
    match normalized_head {
        "craft" => {
            let sub_track = sub.map(|s| (OpenSubTrackKind::Craft, s.to_string()));
            let is_alchemy = sub.is_some_and(|s| s.eq_ignore_ascii_case("alchemy"));
            let mask = if is_alchemy && dialect != SourceDialect::Dnd30 {
                FacetMask::CRAFT | FacetMask::ALCHEMY
            } else {
                FacetMask::CRAFT
            };
            Some((mask, sub_track))
        }
        "perform" => {
            let sub_track = sub.map(|s| (OpenSubTrackKind::Perform, s.to_string()));
            Some((FacetMask::PERFORM, sub_track))
        }
        "profession" => {
            let sub_track = sub.map(|s| (OpenSubTrackKind::Profession, s.to_string()));
            Some((FacetMask::PROFESSION, sub_track))
        }
        "knowledge" => Some(lift_knowledge_subtrack(sub)),
        _ => None,
    }
}

fn lift_named_skill_mask(dialect: SourceDialect, lower: &str) -> Option<FacetMask> {
    match lower {
        "appraise" => Some(FacetMask::APPRAISE),
        "autohypnosis" => Some(FacetMask::AUTOHYPNOSIS),
        "balance" => Some(FacetMask::BALANCE),
        "bluff" => Some(match dialect {
            SourceDialect::Dnd30 => FacetMask::BLUFF,
            SourceDialect::Dnd35 | SourceDialect::Pf1 => FacetMask::BLUFF | FacetMask::INNUENDO,
        }),
        "climb" => Some(FacetMask::CLIMB),
        "concentration" => Some(FacetMask::CONCENTRATION),
        "decipher script" | "decipher_script" => Some(FacetMask::DECIPHER_SCRIPT),
        "diplomacy" => Some(match dialect {
            SourceDialect::Pf1 => FacetMask::PF1_DIPLOMACY,
            SourceDialect::Dnd30 | SourceDialect::Dnd35 => FacetMask::DIPLOMACY,
        }),
        "disable device" | "disable_device" => Some(match dialect {
            SourceDialect::Pf1 => FacetMask::PF1_DISABLE_DEVICE,
            SourceDialect::Dnd30 | SourceDialect::Dnd35 => FacetMask::DISABLE_DEVICE,
        }),
        "disguise" => Some(FacetMask::DISGUISE),
        "escape artist" | "escape_artist" => Some(FacetMask::ESCAPE_ARTIST),
        "fly" => Some(FacetMask::FLY),
        "forgery" => Some(FacetMask::FORGERY),
        "gather information" | "gather_information" => Some(FacetMask::GATHER_INFORMATION),
        "handle animal" | "handle_animal" => Some(FacetMask::HANDLE_ANIMAL),
        "heal" => Some(FacetMask::HEAL),
        "hide" => Some(FacetMask::HIDE),
        "intimidate" => Some(FacetMask::INTIMIDATE),
        "jump" => Some(FacetMask::JUMP),
        "listen" => Some(FacetMask::LISTEN),
        "move silently" | "move_silently" => Some(FacetMask::MOVE_SILENTLY),
        "open lock" | "open_lock" => Some(FacetMask::OPEN_LOCK),
        "psicraft" => Some(FacetMask::PSICRAFT),
        "ride" => Some(FacetMask::RIDE),
        "search" => Some(FacetMask::SEARCH),
        "sense motive" | "sense_motive" => Some(FacetMask::SENSE_MOTIVE),
        "sleight of hand" | "sleight_of_hand" | "pick pocket" | "pick_pocket" => {
            Some(FacetMask::SLEIGHT_OF_HAND)
        }
        "speak language" | "speak_language" => Some(FacetMask::SPEAK_LANGUAGE),
        "spellcraft" => Some(FacetMask::SPELLCRAFT),
        "spot" => Some(match dialect {
            SourceDialect::Dnd30 => FacetMask::SPOT,
            SourceDialect::Dnd35 | SourceDialect::Pf1 => FacetMask::SPOT | FacetMask::READ_LIPS,
        }),
        "survival" => Some(match dialect {
            SourceDialect::Dnd30 => FacetMask::SURVIVAL,
            SourceDialect::Dnd35 | SourceDialect::Pf1 => {
                FacetMask::SURVIVAL | FacetMask::INTUIT_DIRECTION
            }
        }),
        "wilderness lore" | "wilderness_lore" => Some(FacetMask::SURVIVAL),
        "swim" => Some(FacetMask::SWIM),
        "tumble" => Some(FacetMask::TUMBLE),
        "use magic device" | "use_magic_device" => Some(FacetMask::USE_MAGIC_DEVICE),
        "use psionic device" | "use_psionic_device" => Some(FacetMask::USE_PSIONIC_DEVICE),
        "use rope" | "use_rope" => Some(FacetMask::USE_ROPE),
        "intuit direction" | "intuit_direction" => Some(FacetMask::INTUIT_DIRECTION),
        "animal empathy" | "animal_empathy" => Some(FacetMask::ANIMAL_EMPATHY),
        "innuendo" => Some(FacetMask::INNUENDO),
        "read lips" | "read_lips" => Some(FacetMask::READ_LIPS),
        "scry" => Some(FacetMask::SCRY),
        "alchemy" => Some(FacetMask::ALCHEMY),
        "iaijutsu focus" | "iaijutsu_focus" => Some(FacetMask::IAIJUTSU_FOCUS),
        "martial lore" | "martial_lore" => Some(FacetMask::MARTIAL_LORE),
        "truespeak" => Some(FacetMask::TRUESPEAK),
        "control shape" | "control_shape" | "control shape (3.0e)" => {
            Some(FacetMask::CONTROL_SHAPE)
        }
        "acrobatics" => Some(FacetMask::ACROBATICS),
        "perception" => Some(FacetMask::PERCEPTION),
        "stealth" => Some(FacetMask::STEALTH),
        "linguistics" => Some(FacetMask::LINGUISTICS),
        _ => FacetMask::from_canonical_name(lower),
    }
}

/// Lift a single dialect skill name into a coordinate-free [`LiftedSkillRef`].
pub fn lift_skill_name(dialect: SourceDialect, raw_name: &str) -> Option<LiftedSkillRef> {
    let trimmed = raw_name.trim();
    if trimmed.is_empty() {
        return None;
    }
    let (head, sub) = parse_parenthesized(trimmed);
    let head_lower = head.to_ascii_lowercase();
    if let Some((mask, sub_track)) = lift_open_family(dialect, &head_lower, sub) {
        return Some(LiftedSkillRef {
            mask,
            sub_track,
            source_name: trimmed.to_string(),
        });
    }
    let full_lower = trimmed.to_ascii_lowercase();
    let mask = lift_named_skill_mask(dialect, &full_lower)
        .or_else(|| lift_named_skill_mask(dialect, &head_lower))?;
    Some(LiftedSkillRef {
        mask,
        sub_track: None,
        source_name: trimmed.to_string(),
    })
}

/// Lift an authored list of class skills into a unified [`FacetMask`] and open sub-tracks.
pub fn lift_class_skills(dialect: SourceDialect, skills: &[String]) -> LiftedClassSkills {
    let mut mask = FacetMask::EMPTY;
    let mut sub_tracks = BTreeSet::new();
    let mut unrecognized = Vec::new();
    for raw in skills {
        match lift_skill_name(dialect, raw) {
            Some(lifted) => {
                mask |= lifted.mask;
                if let Some(st) = lifted.sub_track {
                    sub_tracks.insert(st);
                }
            }
            None => unrecognized.push(raw.clone()),
        }
    }
    LiftedClassSkills {
        mask,
        open_sub_tracks: sub_tracks.into_iter().collect(),
        unrecognized,
    }
}

/// Project a granted class-skill [`FacetMask`] back onto a [`CutSpec`], returning matching skill IDs.
pub fn project_class_skills(cut: &CutSpec, granted: FacetMask) -> Vec<String> {
    cut.skills
        .iter()
        .filter(|entry| FacetMask::is_class_skill(granted, entry.mask))
        .map(|entry| entry.id.clone())
        .collect()
}

/// Lift a scalar skill rank in `dialect` into 2D `(h, c)` coordinates (`SkillCoord`).
pub fn lift_rank(dialect: SourceDialect, ranks: Rational) -> SkillCoord {
    match dialect {
        SourceDialect::Dnd30 | SourceDialect::Dnd35 => SkillCoord::lift_35(ranks),
        SourceDialect::Pf1 => SkillCoord::lift_pf1(ranks),
    }
}

/// Project a 2D `(h, c)` [`SkillCoord`] back into dialect `d` ranks (`pi_d`).
pub fn project_rank(dialect: SourceDialect, coord: SkillCoord) -> Rational {
    match dialect {
        SourceDialect::Dnd30 | SourceDialect::Dnd35 => coord.project_35(),
        SourceDialect::Pf1 => coord.project_pf1(),
    }
}

/// Lift a table of authored `(skill_name, ranks)` pairs into coordinate-free [`LiftedSkillRank`]s.
pub fn lift_skill_ranks(
    dialect: SourceDialect,
    ranks: &[(String, Rational)],
) -> Vec<LiftedSkillRank> {
    ranks
        .iter()
        .filter_map(|(name, rank)| {
            let lifted = lift_skill_name(dialect, name)?;
            Some(LiftedSkillRank {
                mask: lifted.mask,
                coord: lift_rank(dialect, *rank),
                sub_track: lifted.sub_track,
            })
        })
        .collect()
}

/// Project coordinate-free [`LiftedSkillRank`] entries onto a concrete [`CutSpec`] in `dialect`.
///
/// For each cut skill, takes the maximum projected rank among intersecting lifted entries
/// (`pi_d(max_{m & q != 0} coord)`), satisfying `pi_d o Lift_d == id_d` for every cut skill.
pub fn project_skill_ranks(
    dialect: SourceDialect,
    cut: &CutSpec,
    lifted: &[LiftedSkillRank],
) -> BTreeMap<String, Rational> {
    let mut out = BTreeMap::new();
    for entry in &cut.skills {
        let mut best: Option<Rational> = None;
        for item in lifted {
            if item.mask.intersects(entry.mask) {
                let projected = project_rank(dialect, item.coord);
                if best.is_none_or(|cur| projected > cur) {
                    best = Some(projected);
                }
            }
        }
        if let Some(rank) = best {
            out.insert(entry.id.clone(), rank);
        }
    }
    out
}

fn can_coalesce_bonus(
    existing: &LiftedSkillBonus,
    phase: EffectPhase,
    modifier: &Modifier,
    effect_condition: &Option<Predicate>,
    sub_track: &Option<(OpenSubTrackKind, String)>,
    mask: FacetMask,
) -> bool {
    let same_bonus_type = match (&existing.bonus_type, &modifier.bonus_type) {
        (Some(a), Some(b)) => a.eq_ignore_ascii_case(b),
        (None, None) => true,
        _ => false,
    };
    let safe_to_merge_overlap = existing.bonus_type.is_some() || !existing.mask.intersects(mask);
    existing.phase == phase
        && existing.operation == modifier.operation
        && existing.value == modifier.value
        && same_bonus_type
        && safe_to_merge_overlap
        && existing.source == modifier.source
        && existing.stack_key == modifier.stack_key
        && existing.sub_track == *sub_track
        && existing.condition == modifier.condition
        && existing.effect_condition == *effect_condition
}

/// Extract, lift, and coalesce skill modifiers from entity effects into unified [`FacetMask`] bonuses.
///
/// Multiple per-skill grants of identical phase/operation/value/bonus-type/provenance/conditions
/// on the same entity (e.g. Elf `+2 Listen`, `+2 Search`, `+2 Spot`) coalesce into a single unified
/// `FacetMask` bonus (e.g. `FacetMask::PERCEPTION` `+2`) so consolidated skill cuts never
/// double-stack overlapping modifiers, while distinct-source or overlapping untyped bonuses stay
/// separate and preserve provenance.
pub fn lift_and_coalesce_skill_bonuses(
    dialect: SourceDialect,
    effects: &[Effect],
) -> Vec<LiftedSkillBonus> {
    let mut coalesced: Vec<LiftedSkillBonus> = Vec::new();
    for effect in effects {
        let EffectAction::Modify { modifier } = &effect.action else {
            continue;
        };
        let Some(prefix) = modifier.target.get(..6) else {
            continue;
        };
        if !prefix.eq_ignore_ascii_case("SKILL.") {
            continue;
        }
        let Some(skill_list) = modifier.target.get(6..) else {
            continue;
        };
        for raw_skill in skill_list.split(',') {
            let Some(lifted) = lift_skill_name(dialect, raw_skill) else {
                continue;
            };
            if let Some(existing) = coalesced.iter_mut().find(|entry| {
                can_coalesce_bonus(
                    entry,
                    effect.phase,
                    modifier,
                    &effect.condition,
                    &lifted.sub_track,
                    lifted.mask,
                )
            }) {
                existing.mask |= lifted.mask;
                if !existing.coalesced_from.contains(&lifted.source_name) {
                    existing.coalesced_from.push(lifted.source_name);
                    existing.coalesced_from.sort();
                }
            } else {
                coalesced.push(LiftedSkillBonus {
                    phase: effect.phase,
                    mask: lifted.mask,
                    sub_track: lifted.sub_track,
                    operation: modifier.operation.clone(),
                    value: modifier.value,
                    bonus_type: modifier.bonus_type.clone(),
                    stack_key: modifier.stack_key.clone(),
                    condition: modifier.condition.clone(),
                    effect_condition: effect.condition.clone(),
                    source: modifier.source.clone(),
                    coalesced_from: vec![lifted.source_name],
                });
            }
        }
    }
    coalesced
}

/// Project coalesced [`LiftedSkillBonus`] entries onto a concrete [`CutSpec`].
pub fn project_skill_bonuses(
    cut: &CutSpec,
    bonuses: &[LiftedSkillBonus],
) -> Vec<ProjectedSkillBonus> {
    let mut out = Vec::new();
    for entry in &cut.skills {
        for bonus in bonuses {
            let classification = FacetMask::classify_modifier(bonus.mask, entry.mask);
            if classification != ModifierClassification::Disjoint {
                out.push(ProjectedSkillBonus {
                    skill_id: entry.id.clone(),
                    classification,
                    value: bonus.value,
                    bonus_type: bonus.bonus_type.clone(),
                });
            }
        }
    }
    out
}
