//! 3-stratum acyclic `SubordinateEntity` and `RacialHd` progression builders for
//! Animal Companions, Familiars, Eidolons, Mounts, and Phantoms.
//!
//! Connects PF1/3.5e subordinate evaluation directly to `pcgen-core`'s 3-stratum
//! acyclic model (`MasterBase -> Subordinate -> MasterFinal`), `ScalingTrackId`
//! with `PerFrameRateCap = 1` (preventing *Sacred Huntsmaster + Ravener Hunter*
//! `2xLvl` pet scaling), *Boon Companion* HD clamping (`max(raw, min(hd, raw + 4))`),
//! and `ContainerKind::RacialHd` chassis progressions.

use crate::{CharacterDraft, Engine};
use pcgen_core::abstract_values::{BabGrade, SaveGrade};
use pcgen_core::coords::{ChannelId, ScalingTrackId};
use pcgen_core::stat_dag::{
    AbilityBlock, AbilityKind, BonusType, ChannelModifier, ChannelSpec, ScalingTrackSnapshot,
    StatDag, StatDagOverlay, TrackBoost, CHANNEL_AC, CHANNEL_BAB,
};
use pcgen_core::subordinates::{
    SubordinateEntity, SubordinateHpRule, SubordinateKind, SubordinateMasterGrant,
    ThreeStratumEvaluation,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const CHANNEL_FORT_BASE: &str = "save.fort.base";
const CHANNEL_REFLEX_BASE: &str = "save.reflex.base";
const CHANNEL_WILL_BASE: &str = "save.will.base";

/// PF1 Table 3-8 Animal Companion / Mount progression milestone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AnimalCompanionRow {
    pub effective_level: u32,
    pub racial_hd: u32,
    pub bab: i32,
    pub fort: i32,
    pub reflex: i32,
    pub will: i32,
    pub natural_armor_bonus: i32,
    pub str_dex_bonus: i32,
    pub bonus_tricks: u32,
    pub evasion: bool,
    pub devotion: bool,
    pub multiattack: bool,
    pub improved_evasion: bool,
}

/// Base body form determining an Eidolon's good `RacialHd` saving throws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EidolonBaseForm {
    Biped,
    Quadruped,
    Serpentine,
    Aquatic,
}

impl EidolonBaseForm {
    /// Save grades `(fort, reflex, will)` for Outsider `RacialHd` levels.
    pub const fn save_grades(self) -> (SaveGrade, SaveGrade, SaveGrade) {
        match self {
            Self::Biped => (SaveGrade::Good, SaveGrade::Poor, SaveGrade::Good),
            Self::Quadruped | Self::Aquatic => (SaveGrade::Good, SaveGrade::Good, SaveGrade::Poor),
            Self::Serpentine => (SaveGrade::Poor, SaveGrade::Good, SaveGrade::Good),
        }
    }
}

/// PF1 APG Eidolon `RacialHd` progression milestone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct EidolonRow {
    pub effective_level: u32,
    pub racial_hd: u32,
    pub bab: i32,
    pub fort: i32,
    pub reflex: i32,
    pub will: i32,
    pub armor_bonus: i32,
    pub str_dex_bonus: i32,
    pub evolution_pool: u32,
    pub max_attacks: u32,
    pub devotion: bool,
    pub evasion: bool,
}

/// Manifestation mode for a Spiritualist's Phantom.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PhantomManifestation {
    Ectoplasmic,
    Incorporeal,
}

/// PF1 Occult Adventures Phantom `RacialHd` progression milestone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PhantomRow {
    pub effective_level: u32,
    pub racial_hd: u32,
    pub bab: i32,
    pub fort: i32,
    pub reflex: i32,
    pub will: i32,
    pub manifestation: PhantomManifestation,
    pub natural_armor_bonus: i32,
    pub deflection_bonus: i32,
    pub str_dex_bonus: i32,
    pub devotion: bool,
}

/// Base attributes for building a `RacialHd` Animal Companion, Mount, Eidolon, or Phantom.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubordinateChassisConfig {
    pub id: String,
    pub name: String,
    pub base_abilities: [i32; 6],
    pub rolled_hp_per_hd: i32,
    pub level_offset: i32,
    pub within_master_reach: bool,
}

impl SubordinateChassisConfig {
    pub fn new(id: impl Into<String>, name: impl Into<String>, base_abilities: [i32; 6]) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            base_abilities,
            rolled_hp_per_hd: 5,
            level_offset: 0,
            within_master_reach: true,
        }
    }
}

/// PF1 CRB Table 3-8 Animal Companion `RacialHd` count for effective druid level `1..=20`.
pub const fn pf1_animal_companion_hd(effective_level: u32) -> u32 {
    const TABLE: [u32; 20] = [
        2, 3, 3, 4, 5, 6, 6, 7, 8, 9, 9, 10, 11, 12, 12, 13, 14, 15, 15, 16,
    ];
    if effective_level == 0 {
        return 0;
    }
    let idx = if effective_level > 20 {
        19
    } else {
        (effective_level - 1) as usize
    };
    TABLE[idx]
}

/// PF1 APG / Occult Adventures Outsider `RacialHd` count for Eidolon / Phantom levels `1..=20`.
pub const fn pf1_outsider_subordinate_hd(effective_level: u32) -> u32 {
    const TABLE: [u32; 20] = [
        1, 2, 3, 3, 4, 5, 6, 6, 7, 8, 9, 9, 10, 11, 12, 12, 13, 14, 15, 15,
    ];
    if effective_level == 0 {
        return 0;
    }
    let idx = if effective_level > 20 {
        19
    } else {
        (effective_level - 1) as usize
    };
    TABLE[idx]
}

/// Derive a PF1 Animal Companion / Mount progression row using `ContainerKind::RacialHd`.
pub fn pf1_animal_companion_row(effective_level: u32) -> AnimalCompanionRow {
    let clamped = effective_level.min(20);
    let racial_hd = pf1_animal_companion_hd(clamped);
    let proj = pcgen_engine_core::Engine::evaluate_racial_hd_progression(
        racial_hd,
        BabGrade::Medium,
        SaveGrade::Good,
        SaveGrade::Good,
        SaveGrade::Poor,
    );
    // PF1 CRB Table 3-8 Natural Armor: L1-2 (+0), L3-5 (+2), L6-8 (+4), L9-11 (+6), ..., L18-20 (+12).
    let natural_armor_bonus = (clamped / 3) as i32 * 2;
    let str_dex_exact = match clamped {
        0 | 1 => 0,
        2 | 3 => 1,
        4 | 5 => 2,
        6..=8 => 3,
        9 | 10 => 4,
        11..=13 => 5,
        14 | 15 => 6,
        16..=18 => 7,
        _ => 8,
    };
    let bonus_tricks = if clamped == 0 { 0 } else { 1 + clamped / 3 };

    AnimalCompanionRow {
        effective_level: clamped,
        racial_hd,
        bab: proj.bab,
        fort: proj.fortitude,
        reflex: proj.reflex,
        will: proj.will,
        natural_armor_bonus,
        str_dex_bonus: str_dex_exact,
        bonus_tricks,
        evasion: clamped >= 3,
        devotion: clamped >= 6,
        multiattack: clamped >= 9,
        improved_evasion: clamped >= 15,
    }
}

/// Derive a PF1 Eidolon `RacialHd` progression row using `ContainerKind::RacialHd`.
pub fn pf1_eidolon_row(effective_level: u32, form: EidolonBaseForm) -> EidolonRow {
    let clamped = effective_level.min(20);
    let racial_hd = pf1_outsider_subordinate_hd(clamped);
    let (fort_g, ref_g, will_g) = form.save_grades();
    let proj = pcgen_engine_core::Engine::evaluate_racial_hd_progression(
        racial_hd,
        BabGrade::Full,
        fort_g,
        ref_g,
        will_g,
    );
    const ARMOR: [i32; 20] = [
        0, 2, 2, 2, 4, 4, 6, 6, 6, 8, 8, 10, 10, 10, 12, 12, 14, 14, 14, 16,
    ];
    const STR_DEX: [i32; 20] = [0, 1, 1, 1, 2, 2, 3, 3, 3, 4, 4, 5, 5, 5, 6, 6, 7, 7, 7, 8];
    const EVO_POOL: [u32; 20] = [
        3, 4, 5, 7, 8, 9, 10, 11, 13, 14, 15, 16, 17, 19, 20, 21, 22, 23, 25, 26,
    ];
    const MAX_ATK: [u32; 20] = [3, 3, 3, 4, 4, 4, 4, 4, 5, 5, 5, 5, 5, 6, 6, 6, 6, 6, 7, 7];
    let (armor_bonus, str_dex_bonus, evolution_pool, max_attacks) = if clamped == 0 {
        (0, 0, 0, 0)
    } else {
        let i = (clamped - 1) as usize;
        (ARMOR[i], STR_DEX[i], EVO_POOL[i], MAX_ATK[i])
    };
    EidolonRow {
        effective_level: clamped,
        racial_hd,
        bab: proj.bab,
        fort: proj.fortitude,
        reflex: proj.reflex,
        will: proj.will,
        armor_bonus,
        str_dex_bonus,
        evolution_pool,
        max_attacks,
        devotion: clamped >= 6,
        evasion: clamped >= 1,
    }
}

/// Derive a PF1 Spiritualist Phantom `RacialHd` progression row using `ContainerKind::RacialHd`.
pub fn pf1_phantom_row(effective_level: u32, manifestation: PhantomManifestation) -> PhantomRow {
    let clamped = effective_level.min(20);
    let racial_hd = pf1_outsider_subordinate_hd(clamped);
    let proj = pcgen_engine_core::Engine::evaluate_racial_hd_progression(
        racial_hd,
        BabGrade::Medium,
        SaveGrade::Good,
        SaveGrade::Poor,
        SaveGrade::Good,
    );
    let armor_step = if clamped >= 2 {
        ((clamped + 1) / 3) as i32 * 2
    } else {
        0
    };
    let str_dex_bonus = match clamped {
        0 | 1 => 0,
        2..=4 => 1,
        5..=6 => 2,
        7..=9 => 3,
        10..=11 => 4,
        12..=14 => 5,
        15..=16 => 6,
        17..=19 => 7,
        _ => 8,
    };
    let (natural_armor_bonus, deflection_bonus) = match manifestation {
        PhantomManifestation::Ectoplasmic => (armor_step.max(2), 0),
        PhantomManifestation::Incorporeal => (0, (armor_step / 2).max(1)),
    };
    PhantomRow {
        effective_level: clamped,
        racial_hd,
        bab: proj.bab,
        fort: proj.fortitude,
        reflex: proj.reflex,
        will: proj.will,
        manifestation,
        natural_armor_bonus,
        deflection_bonus,
        str_dex_bonus,
        devotion: clamped >= 6,
    }
}

fn build_racial_hd_stat_dag(
    racial_hd: u32,
    abilities: [i32; 6],
    bab: i32,
    saves: (i32, i32, i32),
    natural_armor: i32,
    deflection: i32,
    flags: &[&str],
) -> StatDag {
    let mut dag = StatDag {
        character_hd: racial_hd,
        abilities: AbilityBlock::from_scores(
            abilities[0],
            abilities[1],
            abilities[2],
            abilities[3],
            abilities[4],
            abilities[5],
        ),
        ..StatDag::default()
    };
    dag.define_channel(ChannelSpec::constant(ChannelId::new(CHANNEL_BAB), bab));
    dag.define_channel(ChannelSpec::constant(
        ChannelId::new(CHANNEL_FORT_BASE),
        saves.0,
    ));
    dag.define_channel(ChannelSpec::constant(
        ChannelId::new(CHANNEL_REFLEX_BASE),
        saves.1,
    ));
    dag.define_channel(ChannelSpec::constant(
        ChannelId::new(CHANNEL_WILL_BASE),
        saves.2,
    ));
    if natural_armor > 0 {
        dag.add_modifier(
            ChannelId::new(CHANNEL_AC),
            ChannelModifier::new(
                "subordinate:natural_armor",
                "Racial Natural Armor",
                BonusType::NaturalArmorBase,
                natural_armor,
            ),
        );
    }
    if deflection > 0 {
        dag.add_modifier(
            ChannelId::new(CHANNEL_AC),
            ChannelModifier::new(
                "subordinate:deflection",
                "Subordinate Deflection",
                BonusType::Deflection,
                deflection,
            ),
        );
    }
    for flag in flags {
        dag.flags.insert((*flag).to_string());
    }
    dag
}

fn track_id_for_kind(kind: SubordinateKind) -> ScalingTrackId {
    match kind {
        SubordinateKind::AnimalCompanion => ScalingTrackId::new("track.animal_companion"),
        SubordinateKind::Familiar => ScalingTrackId::new("track.familiar"),
        SubordinateKind::Eidolon => ScalingTrackId::new("track.eidolon"),
        SubordinateKind::Mount => ScalingTrackId::new("track.mount"),
        SubordinateKind::Phantom => ScalingTrackId::new("track.phantom"),
        SubordinateKind::Cohort => ScalingTrackId::new("track.cohort"),
        SubordinateKind::BondedWeapon => ScalingTrackId::new("track.bonded_weapon"),
    }
}

impl Engine {
    /// Evaluate a subordinate kind's effective scaling level via `ScalingTrackId`
    /// (`PerFrameRateCap = 1` + *Boon Companion* HD clamp `max(raw, min(hd, raw + 4))`).
    pub fn evaluate_subordinate_track_level(
        &self,
        draft: &CharacterDraft,
        kind: SubordinateKind,
        extra_boosts: &[TrackBoost],
    ) -> ScalingTrackSnapshot {
        let track_id = track_id_for_kind(kind);
        self.evaluate_companion_scaling_track(draft, &track_id, extra_boosts)
    }

    /// Build a PF1 Animal Companion [`SubordinateEntity`] backed by `ContainerKind::RacialHd`
    /// and coalesced `track.animal_companion` scaling.
    pub fn build_pf1_animal_companion_subordinate(
        &self,
        draft: &CharacterDraft,
        config: &SubordinateChassisConfig,
        extra_boosts: &[TrackBoost],
    ) -> Result<SubordinateEntity, String> {
        let track = self.evaluate_subordinate_track_level(
            draft,
            SubordinateKind::AnimalCompanion,
            extra_boosts,
        );
        let eff_lvl = track.effective_floor.saturating_add(config.level_offset);
        if eff_lvl <= 0 {
            return Err(
                "Effective Animal Companion level must be at least 1 after level offset".into(),
            );
        }
        let row = pf1_animal_companion_row(eff_lvl as u32);
        let mut abilities = config.base_abilities;
        abilities[0] = abilities[0].saturating_add(row.str_dex_bonus);
        abilities[1] = abilities[1].saturating_add(row.str_dex_bonus);
        let mut flags = vec!["companion.link", "companion.share_spells"];
        if row.evasion {
            flags.push("companion.evasion");
        }
        if row.devotion {
            flags.push("companion.devotion");
        }
        if row.multiattack {
            flags.push("companion.multiattack");
        }
        if row.improved_evasion {
            flags.push("companion.improved_evasion");
        }
        let stat_dag = build_racial_hd_stat_dag(
            row.racial_hd,
            abilities,
            row.bab,
            (row.fort, row.reflex, row.will),
            row.natural_armor_bonus,
            0,
            &flags,
        );
        let rolled_hp = (row.racial_hd as i32).saturating_mul(config.rolled_hp_per_hd.max(1));
        let mut entity = SubordinateEntity::animal_companion(
            config.id.clone(),
            config.name.clone(),
            track_id_for_kind(SubordinateKind::AnimalCompanion),
            SubordinateHpRule::OwnHitDice {
                racial_hd_count: row.racial_hd,
                hit_die_sides: 8,
                rolled_hp,
                flat_bonus_hp: 0,
            },
            stat_dag,
        );
        entity.level_offset = config.level_offset;
        entity.within_master_reach = config.within_master_reach;
        Ok(entity)
    }

    /// Build a PF1 Paladin/Cavalier Mount [`SubordinateEntity`] backed by `ContainerKind::RacialHd`.
    pub fn build_pf1_mount_subordinate(
        &self,
        draft: &CharacterDraft,
        config: &SubordinateChassisConfig,
        divine_bond_int_floor: bool,
        extra_boosts: &[TrackBoost],
    ) -> Result<SubordinateEntity, String> {
        let track =
            self.evaluate_subordinate_track_level(draft, SubordinateKind::Mount, extra_boosts);
        let eff_lvl = track.effective_floor.saturating_add(config.level_offset);
        if eff_lvl <= 0 {
            return Err("Effective Mount level must be at least 1".into());
        }
        let row = pf1_animal_companion_row(eff_lvl as u32);
        let mut abilities = config.base_abilities;
        abilities[0] = abilities[0].saturating_add(row.str_dex_bonus);
        abilities[1] = abilities[1].saturating_add(row.str_dex_bonus);
        if divine_bond_int_floor && abilities[3] < 6 {
            abilities[3] = 6;
        }
        let mut flags = vec!["mount.link", "mount.share_spells"];
        if row.devotion {
            flags.push("mount.devotion");
        }
        if divine_bond_int_floor && eff_lvl >= 11 {
            flags.push("mount.celestial_template");
        }
        let stat_dag = build_racial_hd_stat_dag(
            row.racial_hd,
            abilities,
            row.bab,
            (row.fort, row.reflex, row.will),
            row.natural_armor_bonus,
            0,
            &flags,
        );
        let rolled_hp = (row.racial_hd as i32).saturating_mul(config.rolled_hp_per_hd.max(1));
        Ok(SubordinateEntity {
            id: config.id.clone(),
            name: config.name.clone(),
            kind: SubordinateKind::Mount,
            is_active: true,
            within_master_reach: config.within_master_reach,
            scaling_track: Some(track_id_for_kind(SubordinateKind::Mount)),
            level_offset: config.level_offset,
            hp_rule: SubordinateHpRule::OwnHitDice {
                racial_hd_count: row.racial_hd,
                hit_die_sides: 8,
                rolled_hp,
                flat_bonus_hp: 0,
            },
            share_master_bab: false,
            share_master_base_saves: false,
            stat_dag,
            master_grants: Vec::new(),
            nested_subordinates: Vec::new(),
        })
    }

    /// Build a PF1 Summoner Eidolon [`SubordinateEntity`] backed by Outsider `RacialHd`.
    pub fn build_pf1_eidolon_subordinate(
        &self,
        draft: &CharacterDraft,
        config: &SubordinateChassisConfig,
        form: EidolonBaseForm,
        extra_boosts: &[TrackBoost],
    ) -> Result<SubordinateEntity, String> {
        let track =
            self.evaluate_subordinate_track_level(draft, SubordinateKind::Eidolon, extra_boosts);
        let eff_lvl = track.effective_floor.saturating_add(config.level_offset);
        if eff_lvl <= 0 {
            return Err("Effective Eidolon level must be at least 1".into());
        }
        let row = pf1_eidolon_row(eff_lvl as u32, form);
        let mut abilities = config.base_abilities;
        abilities[0] = abilities[0].saturating_add(row.str_dex_bonus);
        abilities[1] = abilities[1].saturating_add(row.str_dex_bonus);
        let mut flags = vec!["eidolon.link", "eidolon.share_spells", "eidolon.darkvision"];
        if row.evasion {
            flags.push("eidolon.evasion");
        }
        if row.devotion {
            flags.push("eidolon.devotion");
        }
        let mut stat_dag = build_racial_hd_stat_dag(
            row.racial_hd,
            abilities,
            row.bab,
            (row.fort, row.reflex, row.will),
            row.armor_bonus,
            0,
            &flags,
        );
        stat_dag.define_channel(ChannelSpec::constant(
            ChannelId::new("eidolon.evolution_pool"),
            row.evolution_pool as i32,
        ));
        stat_dag.define_channel(ChannelSpec::constant(
            ChannelId::new("eidolon.max_attacks"),
            row.max_attacks as i32,
        ));
        let rolled_hp = (row.racial_hd as i32).saturating_mul(config.rolled_hp_per_hd.max(1));
        Ok(SubordinateEntity {
            id: config.id.clone(),
            name: config.name.clone(),
            kind: SubordinateKind::Eidolon,
            is_active: true,
            within_master_reach: config.within_master_reach,
            scaling_track: Some(track_id_for_kind(SubordinateKind::Eidolon)),
            level_offset: config.level_offset,
            hp_rule: SubordinateHpRule::OwnHitDice {
                racial_hd_count: row.racial_hd,
                hit_die_sides: 10,
                rolled_hp,
                flat_bonus_hp: 0,
            },
            share_master_bab: false,
            share_master_base_saves: false,
            stat_dag,
            master_grants: Vec::new(),
            nested_subordinates: Vec::new(),
        })
    }

    /// Build a PF1 Spiritualist Phantom [`SubordinateEntity`] backed by Outsider `RacialHd`.
    pub fn build_pf1_phantom_subordinate(
        &self,
        draft: &CharacterDraft,
        config: &SubordinateChassisConfig,
        manifestation: PhantomManifestation,
        extra_boosts: &[TrackBoost],
    ) -> Result<SubordinateEntity, String> {
        let track =
            self.evaluate_subordinate_track_level(draft, SubordinateKind::Phantom, extra_boosts);
        let eff_lvl = track.effective_floor.saturating_add(config.level_offset);
        if eff_lvl <= 0 {
            return Err("Effective Phantom level must be at least 1".into());
        }
        let row = pf1_phantom_row(eff_lvl as u32, manifestation);
        let mut abilities = config.base_abilities;
        abilities[0] = abilities[0].saturating_add(row.str_dex_bonus);
        abilities[1] = abilities[1].saturating_add(row.str_dex_bonus);
        let mut flags = vec!["phantom.link", "phantom.share_spells"];
        match manifestation {
            PhantomManifestation::Ectoplasmic => flags.push("phantom.ectoplasmic"),
            PhantomManifestation::Incorporeal => flags.push("phantom.incorporeal"),
        }
        if row.devotion {
            flags.push("phantom.devotion");
        }
        let stat_dag = build_racial_hd_stat_dag(
            row.racial_hd,
            abilities,
            row.bab,
            (row.fort, row.reflex, row.will),
            row.natural_armor_bonus,
            row.deflection_bonus,
            &flags,
        );
        let rolled_hp = (row.racial_hd as i32).saturating_mul(config.rolled_hp_per_hd.max(1));
        Ok(SubordinateEntity {
            id: config.id.clone(),
            name: config.name.clone(),
            kind: SubordinateKind::Phantom,
            is_active: true,
            within_master_reach: config.within_master_reach,
            scaling_track: Some(track_id_for_kind(SubordinateKind::Phantom)),
            level_offset: config.level_offset,
            hp_rule: SubordinateHpRule::OwnHitDice {
                racial_hd_count: row.racial_hd,
                hit_die_sides: 10,
                rolled_hp,
                flat_bonus_hp: 0,
            },
            share_master_bab: false,
            share_master_base_saves: false,
            stat_dag,
            master_grants: Vec::new(),
            nested_subordinates: Vec::new(),
        })
    }

    /// Build a Familiar [`SubordinateEntity`] reading strictly Stratum 1 `HalfMasterBaseHp`
    /// with optional passive master grants (such as Toad `+3 HP` and proximity-gated *Alertness*).
    pub fn build_familiar_subordinate(
        &self,
        id: impl Into<String>,
        name: impl Into<String>,
        is_toad: bool,
        within_master_reach: bool,
        extra_grants: Vec<SubordinateMasterGrant>,
    ) -> SubordinateEntity {
        let mut entity = if is_toad {
            SubordinateEntity::toad_familiar(id, name)
        } else {
            let sub_id = id.into();
            SubordinateEntity {
                id: sub_id.clone(),
                name: name.into(),
                kind: SubordinateKind::Familiar,
                is_active: true,
                within_master_reach,
                scaling_track: Some(track_id_for_kind(SubordinateKind::Familiar)),
                level_offset: 0,
                hp_rule: SubordinateHpRule::HalfMasterBaseHp,
                share_master_bab: true,
                share_master_base_saves: true,
                stat_dag: StatDag {
                    character_hd: 1,
                    ..StatDag::default()
                },
                master_grants: vec![SubordinateMasterGrant {
                    id: format!("{sub_id}:alertness"),
                    label: "Familiar Alertness".into(),
                    requires_proximity: true,
                    channel_modifiers: vec![
                        (
                            ChannelId::new("skill.perception"),
                            ChannelModifier::new(
                                format!("familiar:{sub_id}:alertness"),
                                "Alertness (Familiar)",
                                BonusType::Untyped,
                                2,
                            )
                            .with_stack_key("feat:alertness"),
                        ),
                        (
                            ChannelId::new("skill.sense_motive"),
                            ChannelModifier::new(
                                format!("familiar:{sub_id}:alertness"),
                                "Alertness (Familiar)",
                                BonusType::Untyped,
                                2,
                            )
                            .with_stack_key("feat:alertness"),
                        ),
                    ],
                    amplifiers: Vec::new(),
                    granted_flags: vec!["feat.alertness".into()],
                    granted_nodes: Vec::new(),
                }],
                nested_subordinates: Vec::new(),
            }
        };
        entity.within_master_reach = within_master_reach;
        entity.master_grants.extend(extra_grants);
        entity
    }

    /// Attach or replace a [`SubordinateEntity`] on `draft` by its unique `id`.
    pub fn register_subordinate(
        &self,
        draft: &CharacterDraft,
        entity: SubordinateEntity,
    ) -> Result<CharacterDraft, String> {
        if entity.id.trim().is_empty() || entity.name.trim().is_empty() {
            return Err("Subordinate requires a non-empty id and name".into());
        }
        let mut next = draft.clone();
        next.subordinates
            .retain(|existing| existing.id != entity.id);
        next.subordinates.push(entity);
        next.class_play.revision = next
            .class_play
            .revision
            .checked_add(1)
            .ok_or("Revision overflow")?;
        Ok(next)
    }

    /// Evaluate all registered [`SubordinateEntity`] entries on `draft` via the 3-stratum
    /// acyclic evaluator, injecting coalesced `ScalingTrackSpec`s and an optional live
    /// encounter overlay (e.g. Barbarian Rage CON / Unchained Temp HP).
    pub fn evaluate_companions_three_stratum(
        &self,
        draft: &CharacterDraft,
        encounter_overlay: &StatDagOverlay,
        extra_boosts: &BTreeMap<ScalingTrackId, Vec<TrackBoost>>,
    ) -> Result<ThreeStratumEvaluation, String> {
        self.evaluate_subordinates_with_tracks(
            draft,
            &draft.subordinates,
            encounter_overlay,
            extra_boosts,
        )
        .map_err(|err| err.to_string())
    }

    /// Build a live Barbarian Rage Stratum 3 [`StatDagOverlay`] (`+str_bonus` STR,
    /// `+con_bonus` CON, `+temp_hp` Unchained Temp HP) for testing and encounter play.
    pub fn rage_encounter_overlay(str_bonus: i32, con_bonus: i32, temp_hp: i32) -> StatDagOverlay {
        let mut overlay = StatDagOverlay::default();
        if str_bonus != 0 {
            overlay.add_modifier(
                AbilityKind::Str.score_channel_id(),
                ChannelModifier::new("rage:str", "Barbarian Rage", BonusType::Morale, str_bonus),
            );
        }
        if con_bonus != 0 {
            overlay.add_modifier(
                AbilityKind::Con.score_channel_id(),
                ChannelModifier::new("rage:con", "Barbarian Rage", BonusType::Morale, con_bonus),
            );
        }
        if temp_hp > 0 {
            overlay.add_modifier(
                ChannelId::new(pcgen_core::stat_dag::CHANNEL_HP_TEMP),
                ChannelModifier::new(
                    "rage:temp_hp",
                    "Unchained Rage Temp HP",
                    BonusType::Untyped,
                    temp_hp,
                ),
            );
        }
        overlay
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_core::advancement::{AdvancementFrame, AdvancementLane};
    use pcgen_core::domain::ClassDefinition;
    use pcgen_core::CompiledRulePack;

    fn test_engine() -> Engine {
        let mut pack = CompiledRulePack::default();
        for (name, hd, sp) in [
            ("Barbarian", "12", 4),
            ("Inquisitor", "8", 6),
            ("Ranger", "10", 6),
            ("Summoner", "8", 2),
            ("Paladin", "10", 2),
            ("Spiritualist", "8", 4),
        ] {
            let mut cls = ClassDefinition::new(name, name);
            cls.hit_die = hd.into();
            cls.skill_points_per_level = sp;
            pack.classes.insert(name.into(), cls);
        }
        Engine::new(pack)
    }

    #[test]
    fn sacred_huntsmaster_ravener_hunter_pet_and_boon_companion_hd_clamp() {
        let engine = test_engine();
        let mut inq = CharacterDraft::default();
        inq.decisions.push(
            pcgen_core::decisions::DecisionRecord::permanent(
                "features.inquisitor.archetype.primary",
                1,
                "pf1_crb:archetype:sacred_huntsmaster",
            )
            .with_owner_class("Inquisitor"),
        );
        inq.decisions.push(
            pcgen_core::decisions::DecisionRecord::permanent(
                "features.inquisitor.archetype.secondary",
                1,
                "pf1_crb:archetype:ravener_hunter",
            )
            .with_owner_class("Inquisitor"),
        );
        for lvl in 1..=6 {
            let mut lane = AdvancementLane::primary("Inquisitor", lvl, 6, 0);
            lane.archetype = Some("Sacred Huntsmaster + Ravener Hunter".into());
            inq.advancement.push(AdvancementFrame::new(lvl, vec![lane]));
        }

        let cfg = SubordinateChassisConfig::new("ac:wolf", "Fenris", [13, 15, 15, 2, 12, 6]);
        let wolf = match engine.build_pf1_animal_companion_subordinate(&inq, &cfg, &[]) {
            Ok(w) => w,
            Err(err) => panic!("build animal companion failed: {err}"),
        };
        let inq = match engine.register_subordinate(&inq, wolf) {
            Ok(d) => d,
            Err(err) => panic!("register wolf failed: {err}"),
        };
        let eval = match engine.evaluate_companions_three_stratum(
            &inq,
            &StatDagOverlay::default(),
            &BTreeMap::new(),
        ) {
            Ok(v) => v,
            Err(err) => panic!("evaluate_companions_three_stratum failed: {err}"),
        };
        let snap = match eval.stratum_2_subordinates.get("ac:wolf") {
            Some(s) => s,
            None => panic!("missing wolf snapshot"),
        };
        // Effective level coalesces to 6 (never 12!): 6 RHD, Medium BAB +4, Fort +5, Ref +5, Will +2
        assert_eq!(snap.effective_level, 6);
        assert_eq!(snap.effective_bab, 4);
        assert_eq!(snap.effective_base_saves.fort, 5);
        assert_eq!(snap.effective_base_saves.reflex, 5);
        assert_eq!(snap.effective_base_saves.will, 2);
        // Wolf HP: 6 * 5 rolled + 6 * (+2 CON) = 42
        assert_eq!(snap.effective_hp, 42);
        // PF1 CRB Table 3-8 Natural Armor: L2 +0, L3 +2, L6 +4, L9 +6, L18 +12; wired onto CHANNEL_AC!
        assert_eq!(pf1_animal_companion_row(2).natural_armor_bonus, 0);
        assert_eq!(pf1_animal_companion_row(3).natural_armor_bonus, 2);
        assert_eq!(pf1_animal_companion_row(6).natural_armor_bonus, 4);
        assert_eq!(pf1_animal_companion_row(9).natural_armor_bonus, 6);
        assert_eq!(pf1_animal_companion_row(18).natural_armor_bonus, 12);
        assert_eq!(snap.stat_snapshot.ac_projection.natural_armor.total, 4);
        let projected =
            pcgen_engine_core::subordinate_eval::project_subordinate_to_companion_snapshot(snap);
        assert_eq!(projected.armor_class_bonus, 4);

        // Ranger 6 (raw 3) + Boon Companion -> clamps to HD 6!
        let mut ranger = CharacterDraft::default();
        for lvl in 1..=6 {
            ranger.advancement.push(AdvancementFrame::new(
                lvl,
                vec![AdvancementLane::primary("Ranger", lvl, 7, 0)],
            ));
        }
        ranger
            .abilities
            .push(("FEAT".into(), "Boon Companion".into()));
        let boon_wolf = match engine.build_pf1_animal_companion_subordinate(&ranger, &cfg, &[]) {
            Ok(w) => w,
            Err(err) => panic!("build ranger boon wolf failed: {err}"),
        };
        let ranger = match engine.register_subordinate(&ranger, boon_wolf) {
            Ok(d) => d,
            Err(err) => panic!("register ranger wolf failed: {err}"),
        };
        let r_eval = match engine.evaluate_companions_three_stratum(
            &ranger,
            &StatDagOverlay::default(),
            &BTreeMap::new(),
        ) {
            Ok(v) => v,
            Err(err) => panic!("evaluate ranger wolf failed: {err}"),
        };
        let r_wolf = match r_eval.stratum_2_subordinates.get("ac:wolf") {
            Some(s) => s,
            None => panic!("missing ranger wolf"),
        };
        assert_eq!(r_wolf.effective_level, 6);
    }

    #[test]
    fn eidolon_mount_phantom_and_toad_familiar_barbarian_rage_acyclicity() {
        let engine = test_engine();

        // 1. Summoner 5 Biped Eidolon (4 RHD, Full BAB +4, Good Fort/Will +4, Poor Ref +1, Evo Pool 8)
        let mut summoner = CharacterDraft::default();
        for lvl in 1..=5 {
            summoner.advancement.push(AdvancementFrame::new(
                lvl,
                vec![AdvancementLane::primary("Summoner", lvl, 6, 0)],
            ));
        }
        let eid_cfg = SubordinateChassisConfig::new("eid:valk", "Valkyr", [16, 12, 13, 7, 10, 11]);
        let eid = match engine.build_pf1_eidolon_subordinate(
            &summoner,
            &eid_cfg,
            EidolonBaseForm::Biped,
            &[],
        ) {
            Ok(e) => e,
            Err(err) => panic!("build eidolon failed: {err}"),
        };
        assert_eq!(eid.kind, SubordinateKind::Eidolon);
        assert_eq!(eid.stat_dag.character_hd, 4);
        assert_eq!(
            eid.stat_dag
                .evaluate_base()
                .map(|s| s.channel_total(&ChannelId::new("eidolon.evolution_pool"))),
            Ok(8)
        );

        // 2. Paladin 5 Divine Bond Mount (INT floor 6, effective level 5 -> 5 RHD)
        //    and Paladin 11 Divine Bond Mount (effective level 11 -> 9 RHD + Celestial template).
        let mut paladin = CharacterDraft::default();
        for lvl in 1..=5 {
            paladin.advancement.push(AdvancementFrame::new(
                lvl,
                vec![AdvancementLane::primary("Paladin", lvl, 7, 0)],
            ));
        }
        let mnt_cfg =
            SubordinateChassisConfig::new("mnt:horse", "Bellerophon", [16, 13, 15, 2, 12, 6]);
        let mount = match engine.build_pf1_mount_subordinate(&paladin, &mnt_cfg, true, &[]) {
            Ok(m) => m,
            Err(err) => panic!("build mount failed: {err}"),
        };
        assert_eq!(mount.kind, SubordinateKind::Mount);
        assert_eq!(mount.stat_dag.character_hd, 5);
        assert!(!mount.stat_dag.flags.contains("mount.celestial_template"));
        assert_eq!(
            mount
                .stat_dag
                .abilities
                .get(AbilityKind::Int)
                .effective_score(),
            Some(6)
        );
        for lvl in 6..=11 {
            paladin.advancement.push(AdvancementFrame::new(
                lvl,
                vec![AdvancementLane::primary("Paladin", lvl, 7, 0)],
            ));
        }
        let mount11 = match engine.build_pf1_mount_subordinate(&paladin, &mnt_cfg, true, &[]) {
            Ok(m) => m,
            Err(err) => panic!("build paladin 11 mount failed: {err}"),
        };
        assert_eq!(mount11.stat_dag.character_hd, 9);
        assert!(mount11.stat_dag.flags.contains("mount.celestial_template"));

        // 3. Spiritualist 5 Incorporeal & Ectoplasmic Phantoms:
        //    Incorporeal Touch AC includes Deflection (and 0 NA); Ectoplasmic excludes NA from Touch AC.
        let mut spirit = CharacterDraft::default();
        for lvl in 1..=5 {
            spirit.advancement.push(AdvancementFrame::new(
                lvl,
                vec![AdvancementLane::primary("Spiritualist", lvl, 6, 0)],
            ));
        }
        let ph_cfg = SubordinateChassisConfig::new("ph:echo", "Echo", [12, 14, 13, 7, 10, 14]);
        let phantom = match engine.build_pf1_phantom_subordinate(
            &spirit,
            &ph_cfg,
            PhantomManifestation::Incorporeal,
            &[],
        ) {
            Ok(p) => p,
            Err(err) => panic!("build phantom failed: {err}"),
        };
        assert_eq!(phantom.kind, SubordinateKind::Phantom);
        assert!(phantom.stat_dag.flags.contains("phantom.incorporeal"));
        let incorp_snap = match phantom.stat_dag.evaluate_base() {
            Ok(s) => s,
            Err(err) => panic!("evaluate incorporeal phantom failed: {err}"),
        };
        // L5 phantom: DEX 14 + 2 = 16 (+3), armor_step = 4 => Incorporeal Deflection +2, NA 0.
        assert_eq!(incorp_snap.ac_projection.natural_armor.total, 0);
        assert_eq!(incorp_snap.ac_projection.touch, 15); // 10 + 3 (DEX) + 2 (Deflection)
        assert_eq!(incorp_snap.ac_projection.total, 15);

        let ecto_phantom = match engine.build_pf1_phantom_subordinate(
            &spirit,
            &ph_cfg,
            PhantomManifestation::Ectoplasmic,
            &[],
        ) {
            Ok(p) => p,
            Err(err) => panic!("build ectoplasmic phantom failed: {err}"),
        };
        let ecto_snap = match ecto_phantom.stat_dag.evaluate_base() {
            Ok(s) => s,
            Err(err) => panic!("evaluate ectoplasmic phantom failed: {err}"),
        };
        // Ectoplasmic: NA +4 excluded from Touch AC (10 + 3 DEX = 13), included in Total AC (17).
        assert_eq!(ecto_snap.ac_projection.natural_armor.total, 4);
        assert_eq!(ecto_snap.ac_projection.touch, 13);
        assert_eq!(ecto_snap.ac_projection.total, 17);

        // 4. Barbarian 4 + Toad Familiar + Rage overlay: strict Stratum 1 -> 2 -> 3 acyclicity!
        let mut barb = CharacterDraft {
            name: "Thok".into(),
            stats: BTreeMap::from([
                ("STR".into(), 18),
                ("DEX".into(), 14),
                ("CON".into(), 14),
                ("INT".into(), 10),
                ("WIS".into(), 10),
                ("CHA".into(), 10),
            ]),
            ..CharacterDraft::default()
        };
        for lvl in 1..=4 {
            barb.advancement.push(AdvancementFrame::new(
                lvl,
                vec![AdvancementLane::primary("Barbarian", lvl, 8, 0)],
            ));
        }
        let toad = engine.build_familiar_subordinate("fam:toad", "Croak", true, true, Vec::new());
        let barb = match engine.register_subordinate(&barb, toad) {
            Ok(d) => d,
            Err(err) => panic!("register toad failed: {err}"),
        };
        let rage = Engine::rage_encounter_overlay(4, 4, 8);
        let eval = match engine.evaluate_companions_three_stratum(&barb, &rage, &BTreeMap::new()) {
            Ok(v) => v,
            Err(err) => panic!("evaluate toad+rage failed: {err}"),
        };
        // Stratum 1 base = 40; Toad = floor(40/2) = 20 (ZERO feedback from +3 Toad or +8 Rage CON!)
        // Stratum 3 master = 40 + 8 (Rage CON) + 3 (Toad) = 51 HP + 8 Temp HP!
        assert_eq!(eval.stratum_1_master_base.master_base_hp, 40);
        let toad_snap = match eval.stratum_2_subordinates.get("fam:toad") {
            Some(s) => s,
            None => panic!("missing toad snap"),
        };
        assert_eq!(toad_snap.effective_hp, 20);
        assert_eq!(eval.stratum_3_master_effective_hp, 51);
        assert_eq!(eval.stratum_3_master_temp_hp, 8);
    }
}
