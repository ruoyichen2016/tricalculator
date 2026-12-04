//! Pure, stateless snapshot evaluation for the five non-Vancian subsystems:
//! - Tome of Magic: Pact Binding (Vestiges), Shadow Magic (Mysteries), Truenaming (Utterances)
//! - Tome of Battle: Martial Adepts (Maneuvers & Stances)
//! - Magic of Incarnum: Soulmelds, Chakra Binds, and Essentia
//!
//! Kept strictly dependent only on `pcgen-core` and core `Engine` evaluation state
//! (`pack()`, `effects`, `stats`, `skills`) with zero encounter-action dependencies
//! so it can move cleanly into `pcgen-engine-core`.

use crate::draft::{CharacterDraft, ClassLevelSummary};
use crate::effects::EffectState;
use crate::engine::Engine;
use pcgen_core::class_play::{NonVancianPlay, PactQuality};
use pcgen_core::incarnum::SoulmeldDefinition;
use pcgen_core::martial::{Maneuver, MartialClass, MartialLevel};
use pcgen_core::pact_binding::VestigeDefinition;
use pcgen_core::shadow_magic::{MysteryDefinition, MysteryGrade, ShadowMagicClass};
use pcgen_core::truenaming::{UtteranceDefinition, UtteranceLexicon};
use pcgen_core::{CompiledRulePack, EffectAction, EntityCategory};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Inputs from core evaluation needed to compute non-Vancian snapshot summaries.
pub struct NonVancianEvalContext<'a> {
    pub draft: &'a CharacterDraft,
    pub class_levels: &'a [ClassLevelSummary],
    pub effect_state: &'a EffectState,
    pub stats: &'a BTreeMap<String, i32>,
    pub stat_mods: &'a BTreeMap<String, i32>,
    pub skills: &'a BTreeMap<String, i32>,
    pub total_level: u32,
}

/// Combined non-Vancian snapshot outputs attached to [`crate::CharacterSnapshot`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NonVancianSnapshots {
    pub pact_binding: Option<PactBindingSnapshot>,
    pub shadow_magic: Option<ShadowMagicSnapshot>,
    pub truenaming: Option<TruenamingSnapshot>,
    pub martial_adept: Option<MartialAdeptSnapshot>,
    pub incarnum: Option<IncarnumSnapshot>,
}

/// Hydrated view of one currently bound vestige, combining encounter pact state
/// with rule-pack metadata from `CompiledRulePack.vestiges`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoundVestigeSnapshot {
    pub vestige_id: String,
    pub name: String,
    pub level: u32,
    pub binding_dc: u32,
    pub binding_check: i32,
    pub pact_quality: PactQuality,
    pub sign_shown: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sign: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub influence: String,
    #[serde(default)]
    pub granted_abilities: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ability_cooldowns: BTreeMap<String, u32>,
}

/// Derived Pact Binding summary for characters with Binder or soul-binding progression.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PactBindingSnapshot {
    pub effective_binder_level: u32,
    pub binding_check_bonus: i32,
    pub max_vestige_level: u32,
    pub max_simultaneous_vestiges: u32,
    pub pact_augmentations: u32,
    #[serde(default)]
    pub soul_guardian_immunities: Vec<String>,
    #[serde(default)]
    pub bound_vestiges: Vec<BoundVestigeSnapshot>,
}

/// Derived Shadow Magic summary for Shadowcasters, Shadowsmiths, and mystery advancers.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShadowMagicSnapshot {
    pub effective_shadowcaster_level: u32,
    pub casting_ability: String,
    pub save_dc_ability: String,
    pub save_dc_base: i32,
    pub max_mystery_level: u32,
    pub max_mystery_grade: MysteryGrade,
    pub fundamentals_known_limit: u32,
    pub mysteries_known_limit: u32,
    pub fundamentals_at_will: bool,
    #[serde(default)]
    pub casting_classes: Vec<String>,
    #[serde(default)]
    pub uses_per_mystery_by_grade: BTreeMap<MysteryGrade, u32>,
    #[serde(default)]
    pub cast_mode_by_grade: BTreeMap<MysteryGrade, String>,
    #[serde(default)]
    pub mysteries_cast_today: BTreeMap<String, u32>,
    #[serde(default)]
    pub mystery_uses_remaining: BTreeMap<String, u32>,
}

/// Derived Truenaming summary for Truenamers and utterance-advancing prestige classes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TruenamingSnapshot {
    pub effective_truenamer_level: u32,
    pub truespeak_bonus: i32,
    pub save_dc_ability: String,
    pub save_dc_base: i32,
    pub evolving_mind_known_limit: u32,
    pub crafted_tool_known_limit: u32,
    pub perfected_map_known_limit: u32,
    #[serde(default)]
    pub max_level_by_lexicon: BTreeMap<UtteranceLexicon, u32>,
    pub law_of_resistance: bool,
    pub law_of_sequence: bool,
    #[serde(default)]
    pub utterances_spoken_today: BTreeMap<String, u32>,
    #[serde(default)]
    pub law_of_resistance_modifiers: BTreeMap<String, u32>,
}

/// Derived initiator progression for one martial adept class track.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MartialTrackSnapshot {
    pub class_id: String,
    pub initiator_level: u32,
    pub max_maneuver_level: u32,
    #[serde(default)]
    pub disciplines: Vec<String>,
    pub maneuvers_known_limit: u32,
    pub maneuvers_readied_limit: u32,
    pub stances_known_limit: u32,
    pub granted_maneuvers: u32,
    #[serde(default)]
    pub known_maneuvers: Vec<String>,
    #[serde(default)]
    pub known_stances: Vec<String>,
}

/// Derived Tome of Battle Martial Adept summary.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MartialAdeptSnapshot {
    #[serde(default)]
    pub tracks: Vec<MartialTrackSnapshot>,
    #[serde(default)]
    pub disciplines: Vec<String>,
    pub highest_initiator_level: u32,
    pub max_maneuver_level: u32,
    pub total_readied_limit: u32,
    #[serde(default)]
    pub readied_maneuvers: Vec<String>,
    #[serde(default)]
    pub expended_maneuvers: Vec<String>,
    #[serde(default)]
    pub available_maneuvers: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_stance: Option<String>,
}

/// Derived Magic of Incarnum summary for meldshapers and essentia-bearing characters.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct IncarnumSnapshot {
    pub meldshaper_level: u32,
    pub essentia_pool: u32,
    pub invested_essentia_total: u32,
    pub uninvested_essentia: u32,
    pub max_soulmelds: u32,
    pub max_chakra_binds: u32,
    #[serde(default)]
    pub unlocked_chakras: Vec<String>,
    pub base_essentia_capacity: u32,
    pub soulmeld_capacity_bonus: u32,
    pub totem_capacity_bonus: u32,
    #[serde(default)]
    pub meldshaping_classes: Vec<String>,
    #[serde(default)]
    pub receptacle_capacities: BTreeMap<String, u32>,
    #[serde(default)]
    pub shaped_soulmelds: Vec<String>,
    /// Active chakra binds keyed by chakra name -> canonical soulmeld ID.
    #[serde(default)]
    pub chakra_binds: BTreeMap<String, String>,
    /// Invested essentia keyed by target receptacle -> points invested.
    #[serde(default)]
    pub invested_essentia: BTreeMap<String, u32>,
}

const PERMANENT_ESSENTIA_VARIABLES: &[&str] = &[
    "CobaltRageBonusEssentia",
    "AzureToughnessBonusEssentia",
    "CobaltPowerBonusEssentia",
    "MidnightAugmentationBonusEssentia",
    "MidnightMetamagicBonusEssentia",
    "CobaltExpertiseBonusEssentia",
    "SapphireSmiteBonusEssentia",
    "CobaltChargeBonusEssentia",
    "IncarnumSpellshapingBonusEssentia",
];

/// Evaluate all five non-Vancian subsystems from core engine state.
pub fn evaluate_non_vancian(
    engine: &Engine,
    ctx: &NonVancianEvalContext<'_>,
) -> NonVancianSnapshots {
    let play = &ctx.draft.class_play.non_vancian;
    NonVancianSnapshots {
        pact_binding: evaluate_pact_binding(engine, ctx, play),
        shadow_magic: evaluate_shadow_magic(engine, ctx, play),
        truenaming: evaluate_truenaming(engine, ctx, play),
        martial_adept: evaluate_martial_adept(engine, ctx, play),
        incarnum: evaluate_incarnum(engine, ctx, play),
    }
}

pub fn find_vestige<'a>(
    pack: &'a CompiledRulePack,
    id_or_name: &str,
) -> Option<&'a VestigeDefinition> {
    pack.vestiges.get(id_or_name).or_else(|| {
        pack.vestiges.values().find(|v| {
            v.id.eq_ignore_ascii_case(id_or_name) || v.name.eq_ignore_ascii_case(id_or_name)
        })
    })
}

pub fn find_mystery<'a>(
    pack: &'a CompiledRulePack,
    id_or_name: &str,
) -> Option<&'a MysteryDefinition> {
    pack.mysteries.get(id_or_name).or_else(|| {
        pack.mysteries.values().find(|m| {
            m.id.eq_ignore_ascii_case(id_or_name) || m.name.eq_ignore_ascii_case(id_or_name)
        })
    })
}

pub fn find_utterance<'a>(
    pack: &'a CompiledRulePack,
    id_or_name: &str,
) -> Option<&'a UtteranceDefinition> {
    pack.utterances.get(id_or_name).or_else(|| {
        pack.utterances.values().find(|u| {
            u.id.eq_ignore_ascii_case(id_or_name) || u.name.eq_ignore_ascii_case(id_or_name)
        })
    })
}

pub fn find_maneuver<'a>(pack: &'a CompiledRulePack, id_or_name: &str) -> Option<&'a Maneuver> {
    pack.maneuvers.get(id_or_name).or_else(|| {
        pack.maneuvers
            .iter()
            .find(|(k, m)| {
                k.eq_ignore_ascii_case(id_or_name) || m.name.eq_ignore_ascii_case(id_or_name)
            })
            .map(|(_, m)| m)
    })
}

pub fn find_soulmeld<'a>(
    pack: &'a CompiledRulePack,
    id_or_name: &str,
) -> Option<&'a SoulmeldDefinition> {
    pack.soulmelds.get(id_or_name).or_else(|| {
        pack.soulmelds.values().find(|s| {
            s.id.eq_ignore_ascii_case(id_or_name) || s.name.eq_ignore_ascii_case(id_or_name)
        })
    })
}

fn has_feat(draft: &CharacterDraft, name: &str) -> bool {
    draft
        .abilities
        .iter()
        .any(|(_, entry)| entry.eq_ignore_ascii_case(name))
}

fn count_feat(draft: &CharacterDraft, name: &str) -> u32 {
    draft
        .abilities
        .iter()
        .filter(|(_, entry)| entry.eq_ignore_ascii_case(name))
        .count() as u32
}

fn lookup_level_u32(table: &BTreeMap<String, u32>, level: u32) -> u32 {
    if level == 0 {
        return 0;
    }
    if let Some(&value) = table.get(&level.to_string()) {
        return value;
    }
    table
        .iter()
        .filter_map(|(k, &v)| {
            k.parse::<u32>()
                .ok()
                .filter(|&lvl| lvl <= level)
                .map(|lvl| (lvl, v))
        })
        .max_by_key(|(lvl, _)| *lvl)
        .map(|(_, v)| v)
        .unwrap_or(0)
}

fn lookup_level_strings(table: &BTreeMap<String, Vec<String>>, level: u32) -> Vec<String> {
    if level == 0 {
        return Vec::new();
    }
    if let Some(values) = table.get(&level.to_string()) {
        return values.clone();
    }
    table
        .iter()
        .filter_map(|(k, v)| {
            k.parse::<u32>()
                .ok()
                .filter(|&lvl| lvl <= level)
                .map(|lvl| (lvl, v))
        })
        .max_by_key(|(lvl, _)| *lvl)
        .map(|(_, v)| v.clone())
        .unwrap_or_default()
}

fn lookup_martial_row(class: &MartialClass, level: u32) -> Option<&MartialLevel> {
    if level == 0 {
        return None;
    }
    class.at_level(level).or_else(|| {
        class
            .levels
            .iter()
            .filter_map(|(k, v)| {
                k.parse::<u32>()
                    .ok()
                    .filter(|&lvl| lvl <= level)
                    .map(|lvl| (lvl, v))
            })
            .max_by_key(|(lvl, _)| *lvl)
            .map(|(_, v)| v)
    })
}

fn class_touches_variable(pack: &CompiledRulePack, class_id: &str, var_name: &str) -> bool {
    pack.entities.iter().any(|entity| {
        entity.category == EntityCategory::Class
            && (entity.name.eq_ignore_ascii_case(class_id)
                || entity.id.key.eq_ignore_ascii_case(class_id))
            && entity.effects.iter().any(|effect| match &effect.action {
                EffectAction::DefineVariable { name, .. } => name == var_name,
                EffectAction::ModifyVariable { names, .. } => {
                    names.iter().any(|name| name == var_name)
                }
                _ => false,
            })
    })
}

fn evaluate_pact_binding(
    engine: &Engine,
    ctx: &NonVancianEvalContext<'_>,
    play: &NonVancianPlay,
) -> Option<PactBindingSnapshot> {
    let mut direct_level = 0u32;
    let mut direct_table = None;
    let mut has_pact_class = false;

    for summary in ctx.class_levels {
        if let Some(pact) = engine
            .class_magic(&summary.class_id)
            .and_then(|m| m.pact_binding.as_ref())
        {
            has_pact_class = true;
            direct_level = direct_level.saturating_add(summary.level);
            if direct_table.is_none() {
                direct_table = Some(pact);
            }
        } else if class_touches_variable(
            engine.pack(),
            &summary.class_id,
            "SoulBindingEffectiveLevel",
        ) {
            has_pact_class = true;
        }
    }

    if !has_pact_class {
        return None;
    }

    let soul_var = ctx
        .effect_state
        .variables
        .get("SoulBindingEffectiveLevel")
        .copied()
        .unwrap_or(0)
        .max(0) as u32;
    let improved_binding = has_feat(ctx.draft, "Improved Binding");

    // In pact_magic.toml, Improved Binding adds +2 to SoulBindingEffectiveLevel so prestige
    // class entry checks see the boosted qualification level. Per Tome of Magic p. 74, that +2
    // raises max vestige level only, not binding checks or simultaneous vestige capacity.
    let (effective_binder_level, max_vestige_qual_level) = if soul_var > 0 {
        if improved_binding && soul_var >= 2 {
            let eff = soul_var.saturating_sub(2).max(direct_level);
            (eff, eff.saturating_add(2))
        } else {
            let eff = soul_var.max(direct_level);
            let qual = if improved_binding {
                eff.saturating_add(2)
            } else {
                eff
            };
            (eff, qual)
        }
    } else {
        let qual = if improved_binding {
            direct_level.saturating_add(2)
        } else {
            direct_level
        };
        (direct_level, qual)
    };

    if effective_binder_level == 0 && max_vestige_qual_level == 0 {
        return None;
    }

    let table = direct_table.or_else(|| {
        engine
            .class_magic("Binder")
            .and_then(|m| m.pact_binding.as_ref())
    });
    let max_vestige_level = table
        .map(|t| lookup_level_u32(&t.max_vestige_level_by_level, max_vestige_qual_level))
        .unwrap_or(0);
    let max_simultaneous_vestiges = table
        .map(|t| lookup_level_u32(&t.simultaneous_vestiges_by_level, effective_binder_level))
        .unwrap_or(1);
    let pact_augmentations = ctx
        .effect_state
        .variables
        .get("PactAugmentationCount")
        .copied()
        .map(|v| v.max(0) as u32)
        .unwrap_or_else(|| {
            table
                .map(|t| lookup_level_u32(&t.pact_augmentations_by_level, direct_level))
                .unwrap_or(0)
        });
    let soul_guardian_immunities = table
        .map(|t| lookup_level_strings(&t.soul_guardian_immunities, direct_level))
        .unwrap_or_default();

    let cha_mod = ctx.stat_mods.get("CHA").copied().unwrap_or(0);
    let binding_check_bonus = effective_binder_level as i32 + cha_mod;

    let bound_vestiges = play
        .bound_vestiges
        .iter()
        .map(|bound| {
            if let Some(def) = find_vestige(engine.pack(), &bound.vestige_id) {
                BoundVestigeSnapshot {
                    vestige_id: def.id.clone(),
                    name: def.name.clone(),
                    level: def.level,
                    binding_dc: def.binding_dc,
                    binding_check: bound.binding_check,
                    pact_quality: bound.pact_quality,
                    sign_shown: bound.sign_shown,
                    sign: def.sign.clone(),
                    influence: def.influence.clone(),
                    granted_abilities: def.granted_abilities.clone(),
                    ability_cooldowns: bound.ability_cooldowns.clone(),
                }
            } else {
                BoundVestigeSnapshot {
                    vestige_id: bound.vestige_id.clone(),
                    name: bound.vestige_id.clone(),
                    level: 0,
                    binding_dc: 0,
                    binding_check: bound.binding_check,
                    pact_quality: bound.pact_quality,
                    sign_shown: bound.sign_shown,
                    sign: String::new(),
                    influence: String::new(),
                    granted_abilities: Vec::new(),
                    ability_cooldowns: bound.ability_cooldowns.clone(),
                }
            }
        })
        .collect();

    Some(PactBindingSnapshot {
        effective_binder_level,
        binding_check_bonus,
        max_vestige_level,
        max_simultaneous_vestiges,
        pact_augmentations,
        soul_guardian_immunities,
        bound_vestiges,
    })
}

fn evaluate_shadow_magic(
    engine: &Engine,
    ctx: &NonVancianEvalContext<'_>,
    play: &NonVancianPlay,
) -> Option<ShadowMagicSnapshot> {
    let mut primary_level = 0u32;
    let mut primary_table: Option<&ShadowMagicClass> = None;
    let mut primary_save_ability: Option<String> = None;
    let mut standalone_level = 0u32;
    let mut standalone_table: Option<&ShadowMagicClass> = None;
    let mut standalone_save_ability: Option<String> = None;
    let mut casting_classes = Vec::new();
    let mut has_shadowcaster_advancer = false;

    for summary in ctx.class_levels {
        if let Some(magic) = engine.class_magic(&summary.class_id) {
            if let Some(shadow) = magic.shadow_magic.as_ref() {
                casting_classes.push(summary.class_id.clone());
                if !shadow.fundamentals_known_by_level.is_empty()
                    || summary.class_id.eq_ignore_ascii_case("Shadowcaster")
                {
                    primary_level = primary_level.saturating_add(summary.level);
                    if primary_table.is_none() {
                        primary_table = Some(shadow);
                        primary_save_ability = magic.save_dc_ability.clone();
                    }
                } else {
                    standalone_level = standalone_level.saturating_add(summary.level);
                    if standalone_table.is_none() {
                        standalone_table = Some(shadow);
                        standalone_save_ability = magic.save_dc_ability.clone();
                    }
                }
            }
        }
        if class_touches_variable(engine.pack(), &summary.class_id, "ShadowcasterMysteryLevel") {
            has_shadowcaster_advancer = true;
            if !casting_classes
                .iter()
                .any(|c| c.eq_ignore_ascii_case("Shadowcaster"))
            {
                casting_classes.push("Shadowcaster".to_string());
            }
        }
    }

    let mystery_var = ctx
        .effect_state
        .variables
        .get("ShadowcasterMysteryLevel")
        .copied()
        .unwrap_or(0)
        .max(0) as u32;

    let (effective_shadowcaster_level, table, save_dc_ability) =
        if primary_level > 0 || (has_shadowcaster_advancer && mystery_var > 0) {
            let eff = primary_level.max(mystery_var);
            let tbl = primary_table.or_else(|| {
                engine
                    .class_magic("Shadowcaster")
                    .and_then(|m| m.shadow_magic.as_ref())
            });
            let save_ab = primary_save_ability
                .or_else(|| {
                    engine
                        .class_magic("Shadowcaster")
                        .and_then(|m| m.save_dc_ability.clone())
                })
                .unwrap_or_else(|| "CHA".to_string());
            (eff, tbl, save_ab)
        } else if standalone_level > 0 {
            let tbl = standalone_table;
            let save_ab = standalone_save_ability
                .or_else(|| tbl.map(|t| t.ability.clone()).filter(|s| !s.is_empty()))
                .unwrap_or_else(|| "INT".to_string());
            (standalone_level, tbl, save_ab)
        } else {
            return None;
        };

    if effective_shadowcaster_level == 0 {
        return None;
    }

    let casting_ability = table
        .map(|t| t.ability.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("INT")
        .to_string();
    let save_dc_base = 10 + ctx.stat_mods.get(&save_dc_ability).copied().unwrap_or(0);

    let max_mystery_level = table
        .map(|t| lookup_level_u32(&t.max_mystery_level_by_level, effective_shadowcaster_level))
        .unwrap_or(0);
    let max_mystery_grade = if max_mystery_level >= 7 {
        MysteryGrade::Master
    } else if max_mystery_level >= 4 {
        MysteryGrade::Initiate
    } else if max_mystery_level >= 1 {
        MysteryGrade::Apprentice
    } else {
        MysteryGrade::Fundamental
    };

    let has_fundamentals = table.is_some_and(|t| !t.fundamentals_known_by_level.is_empty());
    let fundamentals_known_limit = table
        .map(|t| lookup_level_u32(&t.fundamentals_known_by_level, effective_shadowcaster_level))
        .unwrap_or(0);
    let mysteries_known_limit = table
        .map(|t| lookup_level_u32(&t.mysteries_known_by_level, effective_shadowcaster_level))
        .unwrap_or(0);
    let fundamentals_at_will = has_fundamentals && effective_shadowcaster_level >= 14;

    let apprentice_uses = table
        .map(|t| lookup_level_u32(&t.uses_per_mystery_by_level, effective_shadowcaster_level))
        .unwrap_or(1);

    let mut uses_per_mystery_by_grade = BTreeMap::new();
    let mut cast_mode_by_grade = BTreeMap::new();
    let evolving_tiers = table.is_some_and(|t| {
        t.grade_cast_mode
            .get("apprentice")
            .is_some_and(|m| m.contains("sla_7") || m.contains("supernatural_13"))
    });

    if has_fundamentals {
        uses_per_mystery_by_grade.insert(MysteryGrade::Fundamental, 3);
        cast_mode_by_grade.insert(MysteryGrade::Fundamental, "supernatural".to_string());
    }
    if max_mystery_level >= 1 {
        uses_per_mystery_by_grade.insert(MysteryGrade::Apprentice, apprentice_uses.max(1));
        let mode = if evolving_tiers && effective_shadowcaster_level >= 13 {
            "supernatural"
        } else if evolving_tiers && effective_shadowcaster_level >= 7 {
            "spell_like"
        } else {
            "arcane_spell"
        };
        cast_mode_by_grade.insert(MysteryGrade::Apprentice, mode.to_string());
    }
    if max_mystery_level >= 4 {
        uses_per_mystery_by_grade.insert(
            MysteryGrade::Initiate,
            apprentice_uses.saturating_sub(1).max(1),
        );
        let mode = if evolving_tiers && effective_shadowcaster_level >= 13 {
            "spell_like"
        } else {
            "arcane_spell"
        };
        cast_mode_by_grade.insert(MysteryGrade::Initiate, mode.to_string());
    }
    if max_mystery_level >= 7 {
        uses_per_mystery_by_grade.insert(
            MysteryGrade::Master,
            apprentice_uses.saturating_sub(2).max(1),
        );
        cast_mode_by_grade.insert(MysteryGrade::Master, "arcane_spell".to_string());
    }

    let mysteries_cast_today = play.mysteries_cast_today.clone();
    let mut mystery_uses_remaining = BTreeMap::new();
    for (mystery_id, &spent) in &mysteries_cast_today {
        let grade = find_mystery(engine.pack(), mystery_id)
            .map(|m| m.grade)
            .unwrap_or(MysteryGrade::Apprentice);
        let remaining = if grade == MysteryGrade::Fundamental && fundamentals_at_will {
            uses_per_mystery_by_grade
                .get(&MysteryGrade::Fundamental)
                .copied()
                .unwrap_or(3)
        } else {
            uses_per_mystery_by_grade
                .get(&grade)
                .copied()
                .unwrap_or(0)
                .saturating_sub(spent)
        };
        mystery_uses_remaining.insert(mystery_id.clone(), remaining);
    }

    casting_classes.sort();
    casting_classes.dedup();

    Some(ShadowMagicSnapshot {
        effective_shadowcaster_level,
        casting_ability,
        save_dc_ability,
        save_dc_base,
        max_mystery_level,
        max_mystery_grade,
        fundamentals_known_limit,
        mysteries_known_limit,
        fundamentals_at_will,
        casting_classes,
        uses_per_mystery_by_grade,
        cast_mode_by_grade,
        mysteries_cast_today,
        mystery_uses_remaining,
    })
}

fn evaluate_truenaming(
    engine: &Engine,
    ctx: &NonVancianEvalContext<'_>,
    play: &NonVancianPlay,
) -> Option<TruenamingSnapshot> {
    let mut direct_level = 0u32;
    let mut direct_table = None;
    let mut direct_save_ability = None;
    let mut has_truenaming_class = false;

    for summary in ctx.class_levels {
        if let Some(magic) = engine.class_magic(&summary.class_id) {
            if let Some(tn) = magic.truenaming.as_ref() {
                has_truenaming_class = true;
                direct_level = direct_level.saturating_add(summary.level);
                if direct_table.is_none() {
                    direct_table = Some(tn);
                    direct_save_ability = magic.save_dc_ability.clone();
                }
            }
        }
        if class_touches_variable(
            engine.pack(),
            &summary.class_id,
            "TruenamerEvolvingMindKnown",
        ) {
            has_truenaming_class = true;
        }
    }

    if !has_truenaming_class {
        return None;
    }

    let em_var = ctx
        .effect_state
        .variables
        .get("TruenamerEvolvingMindKnown")
        .copied()
        .unwrap_or(0)
        .max(0) as u32;
    let effective_truenamer_level = direct_level.max(em_var);
    if effective_truenamer_level == 0 {
        return None;
    }

    let table = direct_table.or_else(|| {
        engine
            .class_magic("Truenamer")
            .and_then(|m| m.truenaming.as_ref())
    });
    let key_ability = table
        .map(|t| t.ability.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("INT");
    let save_dc_ability = direct_save_ability
        .or_else(|| {
            engine
                .class_magic("Truenamer")
                .and_then(|m| m.save_dc_ability.clone())
        })
        .unwrap_or_else(|| "CHA".to_string());
    let save_dc_base = 10 + ctx.stat_mods.get(&save_dc_ability).copied().unwrap_or(0);

    let truespeak_bonus = ctx
        .skills
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("Truespeak"))
        .map(|(_, &val)| val)
        .unwrap_or_else(|| ctx.stat_mods.get(key_ability).copied().unwrap_or(0));

    let evolving_mind_known_limit = em_var.max(
        table
            .map(|t| lookup_level_u32(&t.evolving_mind_known_by_level, effective_truenamer_level))
            .unwrap_or(0),
    );
    let crafted_tool_var = ctx
        .effect_state
        .variables
        .get("TruenamerCraftedToolKnown")
        .copied()
        .unwrap_or(0)
        .max(0) as u32;
    let crafted_tool_known_limit = crafted_tool_var.max(
        table
            .map(|t| lookup_level_u32(&t.crafted_tool_known_by_level, direct_level))
            .unwrap_or(0),
    );
    let perfected_map_var = ctx
        .effect_state
        .variables
        .get("TruenamerPerfectedMapKnown")
        .copied()
        .unwrap_or(0)
        .max(0) as u32;
    let perfected_map_known_limit = perfected_map_var.max(
        table
            .map(|t| lookup_level_u32(&t.perfected_map_known_by_level, direct_level))
            .unwrap_or(0),
    );

    let mut max_level_by_lexicon = BTreeMap::new();
    if let Some(t) = table {
        if let Some(em_table) = t.max_level_by_lexicon_and_level.get("evolving_mind") {
            max_level_by_lexicon.insert(
                UtteranceLexicon::EvolvingMind,
                lookup_level_u32(em_table, effective_truenamer_level),
            );
        }
        if let Some(ct_table) = t.max_level_by_lexicon_and_level.get("crafted_tool") {
            max_level_by_lexicon.insert(
                UtteranceLexicon::CraftedTool,
                lookup_level_u32(ct_table, direct_level),
            );
        }
        if let Some(pm_table) = t.max_level_by_lexicon_and_level.get("perfected_map") {
            max_level_by_lexicon.insert(
                UtteranceLexicon::PerfectedMap,
                lookup_level_u32(pm_table, direct_level),
            );
        }
    }

    let law_of_resistance = table.is_none_or(|t| t.law_of_resistance);
    let law_of_sequence = table.is_none_or(|t| t.law_of_sequence);

    let utterances_spoken_today = play.utterances_spoken_today.clone();
    let mut law_of_resistance_modifiers = BTreeMap::new();
    if law_of_resistance {
        for (utterance_id, &count) in &utterances_spoken_today {
            if count > 0 {
                law_of_resistance_modifiers.insert(utterance_id.clone(), count.saturating_mul(2));
            }
        }
    }

    Some(TruenamingSnapshot {
        effective_truenamer_level,
        truespeak_bonus,
        save_dc_ability,
        save_dc_base,
        evolving_mind_known_limit,
        crafted_tool_known_limit,
        perfected_map_known_limit,
        max_level_by_lexicon,
        law_of_resistance,
        law_of_sequence,
        utterances_spoken_today,
        law_of_resistance_modifiers,
    })
}

fn evaluate_martial_adept(
    engine: &Engine,
    ctx: &NonVancianEvalContext<'_>,
    play: &NonVancianPlay,
) -> Option<MartialAdeptSnapshot> {
    let mut base_classes: Vec<(&str, u32, &MartialClass)> = Vec::new();
    let mut prestige_classes: Vec<(&str, u32, &MartialClass)> = Vec::new();

    for summary in ctx.class_levels {
        if let Some(martial) = engine
            .class_magic(&summary.class_id)
            .and_then(|m| m.martial.as_ref())
        {
            if martial.prestige {
                prestige_classes.push((summary.class_id.as_str(), summary.level, martial));
            } else {
                base_classes.push((summary.class_id.as_str(), summary.level, martial));
            }
        }
    }

    if base_classes.is_empty() && prestige_classes.is_empty() {
        return None;
    }

    let total_class_levels: u32 = ctx.class_levels.iter().map(|c| c.level).sum();
    let prestige_levels: u32 = prestige_classes.iter().map(|(_, lvl, _)| *lvl).sum();

    let mut prestige_known_awards = 0u32;
    let mut prestige_readied_awards = 0u32;
    let mut prestige_stance_awards = 0u32;
    let mut prestige_disciplines = BTreeSet::new();
    for &(_, lvl, meta) in &prestige_classes {
        prestige_disciplines.extend(meta.disciplines.iter().cloned());
        for step in 1..=lvl {
            if let Some(row) = meta.at_level(step) {
                prestige_known_awards = prestige_known_awards.saturating_add(row.known);
                prestige_readied_awards = prestige_readied_awards.saturating_add(row.readied);
                prestige_stance_awards = prestige_stance_awards.saturating_add(row.stances);
            }
        }
    }

    // Collect known maneuvers & stances from draft.martial_training if populated.
    let mut known_by_track: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut stances_by_track: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut prestige_acq_known: BTreeMap<String, u32> = BTreeMap::new();
    let mut prestige_acq_stances: BTreeMap<String, u32> = BTreeMap::new();
    let mut rows: Vec<(usize, &pcgen_core::martial::ManeuverAcquisition)> = ctx
        .draft
        .martial_training
        .acquisitions
        .iter()
        .enumerate()
        .collect();
    rows.sort_by_key(|(idx, acq)| (acq.character_level, *idx));
    for (_, acq) in rows {
        let is_stance = find_maneuver(engine.pack(), &acq.maneuver).is_some_and(|m| m.stance);
        let is_prestige_source = engine
            .class_magic(&acq.source_class)
            .and_then(|m| m.martial.as_ref())
            .is_some_and(|m| m.prestige);
        if let Some(old) = &acq.replaces {
            if let Some(set) = known_by_track.get_mut(&acq.track) {
                set.remove(old);
            }
        } else if is_prestige_source {
            if is_stance {
                *prestige_acq_stances.entry(acq.track.clone()).or_insert(0) += 1;
            } else {
                *prestige_acq_known.entry(acq.track.clone()).or_insert(0) += 1;
            }
        }
        if is_stance {
            stances_by_track
                .entry(acq.track.clone())
                .or_default()
                .insert(acq.maneuver.clone());
        } else {
            known_by_track
                .entry(acq.track.clone())
                .or_default()
                .insert(acq.maneuver.clone());
        }
    }

    let explicit_training = !ctx.draft.martial_training.acquisitions.is_empty()
        || !ctx.draft.martial_training.readied_advances.is_empty();
    let mut tracks = Vec::new();
    let mut all_disciplines = prestige_disciplines.clone();

    if !base_classes.is_empty() {
        let single_base = base_classes.len() == 1;
        for &(class_id, own_level, meta) in &base_classes {
            let non_track_levels = total_class_levels
                .saturating_sub(own_level)
                .saturating_sub(prestige_levels);
            let initiator_level = own_level + prestige_levels + non_track_levels / 2;
            let max_maneuver_level = initiator_level.div_ceil(2).min(9);
            let row = lookup_martial_row(meta, own_level);

            let mut disciplines: BTreeSet<String> = meta.disciplines.iter().cloned().collect();
            all_disciplines.extend(meta.disciplines.iter().cloned());
            if single_base {
                disciplines.extend(prestige_disciplines.iter().cloned());
            }

            let mut known_limit = row.map_or(0, |r| r.known);
            let mut readied_limit = row.map_or(0, |r| r.readied);
            let mut stances_limit = row.map_or(0, |r| r.stances);
            let mut granted = row.map_or(0, |r| r.granted);

            if explicit_training {
                known_limit += prestige_acq_known.get(class_id).copied().unwrap_or(0);
                stances_limit += prestige_acq_stances.get(class_id).copied().unwrap_or(0);
                let readied_adds = ctx
                    .draft
                    .martial_training
                    .readied_advances
                    .values()
                    .filter(|t| t.eq_ignore_ascii_case(class_id))
                    .count() as u32;
                readied_limit += readied_adds;
                if class_id.eq_ignore_ascii_case("Crusader") {
                    granted += readied_adds;
                }
            } else if single_base {
                known_limit += prestige_known_awards;
                readied_limit += prestige_readied_awards;
                stances_limit += prestige_stance_awards;
                if class_id.eq_ignore_ascii_case("Crusader") {
                    granted += prestige_readied_awards;
                }
            }

            tracks.push(MartialTrackSnapshot {
                class_id: class_id.to_string(),
                initiator_level,
                max_maneuver_level,
                disciplines: disciplines.into_iter().collect(),
                maneuvers_known_limit: known_limit,
                maneuvers_readied_limit: readied_limit,
                stances_known_limit: stances_limit,
                granted_maneuvers: granted,
                known_maneuvers: known_by_track
                    .remove(class_id)
                    .map(|s| s.into_iter().collect())
                    .unwrap_or_default(),
                known_stances: stances_by_track
                    .remove(class_id)
                    .map(|s| s.into_iter().collect())
                    .unwrap_or_default(),
            });
        }
    } else {
        for &(class_id, own_level, meta) in &prestige_classes {
            let non_track_levels = total_class_levels.saturating_sub(own_level);
            let initiator_level = own_level + non_track_levels / 2;
            let max_maneuver_level = initiator_level.div_ceil(2).min(9);
            let mut known_limit = 0u32;
            let mut readied_limit = 0u32;
            let mut stances_limit = 0u32;
            for step in 1..=own_level {
                if let Some(row) = meta.at_level(step) {
                    known_limit += row.known;
                    readied_limit += row.readied;
                    stances_limit += row.stances;
                }
            }
            let mut disciplines = meta.disciplines.clone();
            disciplines.sort();
            disciplines.dedup();
            tracks.push(MartialTrackSnapshot {
                class_id: class_id.to_string(),
                initiator_level,
                max_maneuver_level,
                disciplines,
                maneuvers_known_limit: known_limit,
                maneuvers_readied_limit: readied_limit,
                stances_known_limit: stances_limit,
                granted_maneuvers: 0,
                known_maneuvers: known_by_track
                    .remove(class_id)
                    .map(|s| s.into_iter().collect())
                    .unwrap_or_default(),
                known_stances: stances_by_track
                    .remove(class_id)
                    .map(|s| s.into_iter().collect())
                    .unwrap_or_default(),
            });
        }
    }

    let highest_initiator_level = tracks.iter().map(|t| t.initiator_level).max().unwrap_or(0);
    let max_maneuver_level = tracks
        .iter()
        .map(|t| t.max_maneuver_level)
        .max()
        .unwrap_or(0);
    let total_readied_limit = tracks.iter().map(|t| t.maneuvers_readied_limit).sum();
    let readied_maneuvers = play.martial_readied_maneuvers.clone();
    let expended_maneuvers: Vec<String> = play.martial_expended_maneuvers.iter().cloned().collect();
    let available_maneuvers = readied_maneuvers
        .iter()
        .filter(|m| {
            !play
                .martial_expended_maneuvers
                .iter()
                .any(|exp| exp.eq_ignore_ascii_case(m))
        })
        .cloned()
        .collect();

    Some(MartialAdeptSnapshot {
        tracks,
        disciplines: all_disciplines.into_iter().collect(),
        highest_initiator_level,
        max_maneuver_level,
        total_readied_limit,
        readied_maneuvers,
        expended_maneuvers,
        available_maneuvers,
        active_stance: play.martial_active_stance.clone(),
    })
}

fn evaluate_incarnum(
    engine: &Engine,
    ctx: &NonVancianEvalContext<'_>,
    play: &NonVancianPlay,
) -> Option<IncarnumSnapshot> {
    let con = ctx.stats.get("CON").copied().unwrap_or(10);
    let con_soulmeld_cap = con.saturating_sub(10).max(0) as u32;
    let base_essentia_capacity: u32 = match ctx.total_level {
        0 => 0,
        1..=5 => 1,
        6..=11 => 2,
        12..=17 => 3,
        _ => 4,
    };

    let mut has_incarnum_class = false;
    let mut meldshaper_level = 0u32;
    let mut essentia_pool = 0u32;
    let mut max_soulmelds = 0u32;
    let mut max_chakra_binds = 0u32;
    let mut totem_capacity_bonus = 0u32;
    let mut soulmeld_capacity_bonus = 0u32;
    let mut unlocked_chakras = BTreeSet::new();
    let mut meldshaping_classes = Vec::new();
    let mut receptacle_capacities = BTreeMap::new();

    for summary in ctx.class_levels {
        if let Some(inc) = engine
            .class_magic(&summary.class_id)
            .and_then(|m| m.incarnum.as_ref())
        {
            has_incarnum_class = true;
            let row = inc.at_level(summary.level).or_else(|| {
                inc.levels
                    .iter()
                    .filter_map(|(k, v)| {
                        k.parse::<u32>()
                            .ok()
                            .filter(|&lvl| lvl <= summary.level)
                            .map(|lvl| (lvl, v))
                    })
                    .max_by_key(|(lvl, _)| *lvl)
                    .map(|(_, v)| v)
            });
            if let Some(row) = row {
                essentia_pool = essentia_pool.saturating_add(row.essentia);
                if row.soulmelds > 0 {
                    max_soulmelds =
                        max_soulmelds.saturating_add(row.soulmelds.min(con_soulmeld_cap));
                    max_chakra_binds = max_chakra_binds.saturating_add(row.binds);
                    let ml_add = if summary.class_id.eq_ignore_ascii_case("Soulborn") {
                        summary.level / 2
                    } else {
                        summary.level
                    };
                    meldshaper_level = meldshaper_level.saturating_add(ml_add);
                    totem_capacity_bonus = totem_capacity_bonus.max(row.totem_capacity_bonus);
                    unlocked_chakras.extend(row.chakras.iter().cloned());
                    meldshaping_classes.push(summary.class_id.clone());
                }
            }
            if summary.class_id.eq_ignore_ascii_case("Incarnate") {
                let inc_cap = if summary.level >= 15 {
                    2
                } else if summary.level >= 3 {
                    1
                } else {
                    0
                };
                soulmeld_capacity_bonus = soulmeld_capacity_bonus.max(inc_cap);
            }
            for (feature, &unlock_lvl) in &inc.investments {
                if summary.level >= unlock_lvl {
                    receptacle_capacities.insert(feature.clone(), base_essentia_capacity);
                }
            }
        }
    }

    // Racial essentia pool grants (Azurin, Duskling).
    if ctx
        .effect_state
        .active_abilities
        .iter()
        .any(|a| a.eq_ignore_ascii_case("Essentia Pool +1 (Ex)"))
    {
        essentia_pool = essentia_pool.saturating_add(1);
    }

    // Bonus Essentia feat (non-repeatable; CON 13, character level 6).
    if has_feat(ctx.draft, "Bonus Essentia") && con >= 13 && ctx.total_level >= 6 {
        essentia_pool = essentia_pool.saturating_add(if meldshaper_level > 0 { 2 } else { 1 });
    }

    // Permanent bonus essentia variables from Incarnum feats (CON 13).
    if con >= 13 {
        let permanent: u32 = PERMANENT_ESSENTIA_VARIABLES
            .iter()
            .map(|name| {
                ctx.effect_state
                    .variables
                    .get(*name)
                    .copied()
                    .unwrap_or(0)
                    .max(0) as u32
            })
            .sum();
        essentia_pool = essentia_pool.saturating_add(permanent);
    }

    // Shape Soulmeld feat grants +1 soulmeld shaped (CON 11+).
    let shape_soulmeld_count = count_feat(ctx.draft, "Shape Soulmeld");
    if shape_soulmeld_count > 0 && con >= 11 {
        max_soulmelds = max_soulmelds.saturating_add(shape_soulmeld_count);
    }

    if !has_incarnum_class && essentia_pool == 0 && max_soulmelds == 0 {
        return None;
    }

    // Compute per-meld capacities for all currently shaped soulmelds.
    for meld in &play.incarnum_shaped_soulmelds {
        let bound_to_totem = play
            .incarnum_chakra_binds
            .iter()
            .any(|(chakra, bound_meld)| {
                chakra.eq_ignore_ascii_case("Totem") && bound_meld.eq_ignore_ascii_case(meld)
            });
        let is_incarnate_meld = find_soulmeld(engine.pack(), meld).is_none_or(|def| {
            def.classes.is_empty()
                || def
                    .classes
                    .iter()
                    .any(|c| c.eq_ignore_ascii_case("Incarnate"))
        });
        let mut cap = base_essentia_capacity;
        if bound_to_totem {
            cap = cap.saturating_add(totem_capacity_bonus);
        }
        if soulmeld_capacity_bonus > 0 && is_incarnate_meld {
            cap = cap.saturating_add(soulmeld_capacity_bonus);
        }
        receptacle_capacities.insert(meld.clone(), cap);
    }

    let invested_essentia = play.incarnum_invested_essentia.clone();
    let invested_essentia_total: u32 = invested_essentia
        .values()
        .copied()
        .fold(0u32, u32::saturating_add);
    let uninvested_essentia = essentia_pool.saturating_sub(invested_essentia_total);

    meldshaping_classes.sort();
    meldshaping_classes.dedup();

    Some(IncarnumSnapshot {
        meldshaper_level,
        essentia_pool,
        invested_essentia_total,
        uninvested_essentia,
        max_soulmelds,
        max_chakra_binds,
        unlocked_chakras: unlocked_chakras.into_iter().collect(),
        base_essentia_capacity,
        soulmeld_capacity_bonus,
        totem_capacity_bonus,
        meldshaping_classes,
        receptacle_capacities,
        shaped_soulmelds: play.incarnum_shaped_soulmelds.clone(),
        chakra_binds: play.incarnum_chakra_binds.clone(),
        invested_essentia,
    })
}
