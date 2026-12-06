//! 3-stratum acyclic `SubordinateEntity` and `RacialHd` progression builders for
//! Animal Companions, Familiars, Eidolons, Mounts, and Phantoms.
//!
//! Connects PF1/3.5e subordinate evaluation directly to `pcgen-core`'s 3-stratum
//! acyclic model (`MasterBase -> Subordinate -> MasterFinal`), `ScalingTrackId`
//! with `PerFrameRateCap = 1` (preventing *Sacred Huntsmaster + Ravener Hunter*
//! `2xLvl` pet scaling), *Boon Companion* HD clamping (`max(raw, min(hd, raw + 4))`),
//! and `ContainerKind::RacialHd` chassis progressions.

#[path = "bond_lifecycle.rs"]
pub(crate) mod bond_lifecycle;

pub use bond_lifecycle::{
    derive_familiar_better_saves, derive_familiar_growth_row, derive_familiar_sr,
    familiar_half_master_hp, map_ledger_error, path_has_loe, year_and_day_lockout_seconds,
    ShareSpellLedgerRequest, SubordinateBondLedger, TouchChargeTransferRequest,
    AUGMENT_FAMILIAR_OVERLAY_KIND, COMPANION_CEREMONY_LOCKOUT_KIND, DARK_COMPANION_AURA_PREFIX,
    DARK_COMPANION_DISPEL_LOCKOUT_KIND, DELIVER_TOUCH_MARK_KIND, DELIVER_TOUCH_POOL_ID,
    FAMILIAR_ALERTNESS_AURA_PREFIX, FAMILIAR_REPLACEMENT_LOCKOUT_KIND, SECONDS_PER_DAY,
    SHARE_SPELLS_MARK_KIND, SHARE_SPELLS_MAX_FEET, SHARE_SPELLS_OVERLAY_KIND,
};

use crate::{CharacterDraft, Engine, EngineError, EngineResult};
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

fn build_own_hd_subordinate(
    kind: SubordinateKind,
    config: &SubordinateChassisConfig,
    racial_hd: u32,
    hit_die_sides: u32,
    stat_dag: StatDag,
) -> SubordinateEntity {
    let rolled_hp = (racial_hd as i32).saturating_mul(config.rolled_hp_per_hd.max(1));
    SubordinateEntity {
        id: config.id.clone(),
        name: config.name.clone(),
        kind,
        is_active: true,
        within_master_reach: config.within_master_reach,
        scaling_track: Some(track_id_for_kind(kind)),
        level_offset: config.level_offset,
        hp_rule: SubordinateHpRule::OwnHitDice {
            racial_hd_count: racial_hd,
            hit_die_sides,
            rolled_hp,
            flat_bonus_hp: 0,
        },
        share_master_bab: false,
        share_master_base_saves: false,
        stat_dag,
        master_grants: Vec::new(),
        nested_subordinates: Vec::new(),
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

    fn effective_subordinate_level(
        &self,
        draft: &CharacterDraft,
        kind: SubordinateKind,
        level_offset: i32,
        extra_boosts: &[TrackBoost],
        err_msg: &str,
    ) -> EngineResult<u32> {
        let track = self.evaluate_subordinate_track_level(draft, kind, extra_boosts);
        let eff_lvl = track.effective_floor.saturating_add(level_offset);
        if eff_lvl <= 0 {
            return Err(EngineError::rule_failure(err_msg));
        }
        Ok(eff_lvl as u32)
    }

    /// Build a PF1 Animal Companion [`SubordinateEntity`] backed by `ContainerKind::RacialHd`
    /// and coalesced `track.animal_companion` scaling.
    pub fn build_pf1_animal_companion_subordinate(
        &self,
        draft: &CharacterDraft,
        config: &SubordinateChassisConfig,
        extra_boosts: &[TrackBoost],
    ) -> EngineResult<SubordinateEntity> {
        let eff_lvl = self.effective_subordinate_level(
            draft,
            SubordinateKind::AnimalCompanion,
            config.level_offset,
            extra_boosts,
            "Effective Animal Companion level must be at least 1 after level offset",
        )?;
        let row = pf1_animal_companion_row(eff_lvl);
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
        Ok(build_own_hd_subordinate(
            SubordinateKind::AnimalCompanion,
            config,
            row.racial_hd,
            8,
            stat_dag,
        ))
    }

    /// Build a PF1 Paladin/Cavalier Mount [`SubordinateEntity`] backed by `ContainerKind::RacialHd`.
    pub fn build_pf1_mount_subordinate(
        &self,
        draft: &CharacterDraft,
        config: &SubordinateChassisConfig,
        divine_bond_int_floor: bool,
        extra_boosts: &[TrackBoost],
    ) -> EngineResult<SubordinateEntity> {
        let eff_lvl = self.effective_subordinate_level(
            draft,
            SubordinateKind::Mount,
            config.level_offset,
            extra_boosts,
            "Effective Mount level must be at least 1",
        )?;
        let row = pf1_animal_companion_row(eff_lvl);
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
        Ok(build_own_hd_subordinate(
            SubordinateKind::Mount,
            config,
            row.racial_hd,
            8,
            stat_dag,
        ))
    }

    /// Build a PF1 Summoner Eidolon [`SubordinateEntity`] backed by Outsider `RacialHd`.
    pub fn build_pf1_eidolon_subordinate(
        &self,
        draft: &CharacterDraft,
        config: &SubordinateChassisConfig,
        form: EidolonBaseForm,
        extra_boosts: &[TrackBoost],
    ) -> EngineResult<SubordinateEntity> {
        let eff_lvl = self.effective_subordinate_level(
            draft,
            SubordinateKind::Eidolon,
            config.level_offset,
            extra_boosts,
            "Effective Eidolon level must be at least 1",
        )?;
        let row = pf1_eidolon_row(eff_lvl, form);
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
        Ok(build_own_hd_subordinate(
            SubordinateKind::Eidolon,
            config,
            row.racial_hd,
            10,
            stat_dag,
        ))
    }

    /// Build a PF1 Spiritualist Phantom [`SubordinateEntity`] backed by Outsider `RacialHd`.
    pub fn build_pf1_phantom_subordinate(
        &self,
        draft: &CharacterDraft,
        config: &SubordinateChassisConfig,
        manifestation: PhantomManifestation,
        extra_boosts: &[TrackBoost],
    ) -> EngineResult<SubordinateEntity> {
        let eff_lvl = self.effective_subordinate_level(
            draft,
            SubordinateKind::Phantom,
            config.level_offset,
            extra_boosts,
            "Effective Phantom level must be at least 1",
        )?;
        let row = pf1_phantom_row(eff_lvl, manifestation);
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
        Ok(build_own_hd_subordinate(
            SubordinateKind::Phantom,
            config,
            row.racial_hd,
            10,
            stat_dag,
        ))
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
    ) -> EngineResult<CharacterDraft> {
        if entity.id.trim().is_empty() || entity.name.trim().is_empty() {
            return Err(EngineError::invalid_input(
                "Subordinate requires a non-empty id and name",
            ));
        }
        let mut next = draft.clone();
        next.subordinates
            .retain(|existing| existing.id != entity.id);
        next.subordinates.push(entity);
        bond_lifecycle::bump_revision(&mut next.class_play)?;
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
    ) -> EngineResult<ThreeStratumEvaluation> {
        self.evaluate_subordinates_with_tracks(
            draft,
            &draft.subordinates,
            encounter_overlay,
            extra_boosts,
        )
        .map_err(|err| EngineError::rule_failure(err.to_string()))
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

    #[test]
    fn unified_bond_ledger_share_spells_deliver_touch_auras_and_lockouts() {
        use pcgen_core::build::DecisionStatus;
        use pcgen_core::class_play::{SceneActor, TargetBody, TargetPath};
        use pcgen_core::coords::AuraSourceKey;
        use pcgen_core::druid::CompanionSpellMode;
        use pcgen_core::encounter_ledger::{
            EncounterLedger, LedgerError, LockoutKey, PoolKey, RelationalMarkKey,
        };
        use pcgen_core::mechanisms::{ActorId, ChannelDelta, PoolId};

        let engine = test_engine();
        let mut familiar =
            engine.build_familiar_subordinate("fam:owl", "Hoot", false, true, Vec::new());
        let mut ledger = EncounterLedger::new();

        // 1. Scene presence sync: alive & within 5 ft -> active; blocked LoE -> out of reach; dead -> inactive.
        let mut state = pcgen_core::class_play::ClassPlay::default();
        let base_actor = |x: i32, path: TargetPath, dead: bool| SceneActor {
            body: TargetBody::Living,
            creature_type: "magical beast".into(),
            dead,
            allied: true,
            willing: true,
            unconscious: false,
            x,
            y: 0,
            space: 1,
            touch_reach_feet: 5,
            path,
        };
        state
            .scene
            .actors
            .insert("self".into(), base_actor(0, TargetPath::Clear, false));
        state
            .scene
            .actors
            .insert("fam:owl".into(), base_actor(1, TargetPath::Clear, false));
        assert_eq!(
            SubordinateBondLedger::sync_scene_presence(&mut familiar, &state, "self", "fam:owl", 5),
            Ok(true)
        );
        assert!(familiar.within_master_reach);

        if let Some(actor) = state.scene.actors.get_mut("fam:owl") {
            actor.path = TargetPath::Solid;
        }
        assert_eq!(
            SubordinateBondLedger::sync_scene_presence(&mut familiar, &state, "self", "fam:owl", 5),
            Ok(false)
        );
        assert!(!familiar.within_master_reach);
        if let Some(actor) = state.scene.actors.get_mut("fam:owl") {
            actor.path = TargetPath::Clear;
        }
        assert_eq!(
            SubordinateBondLedger::sync_scene_presence(&mut familiar, &state, "self", "fam:owl", 5),
            Ok(true)
        );

        // 2. Bind mark + Alertness & Dark Companion auras + Augment Familiar overlay.
        assert!(SubordinateBondLedger::bind_subordinate_mark(
            &mut ledger,
            "self",
            &familiar,
            vec![ChannelDelta::new("skill.perception", "untyped", 2)],
        )
        .is_ok());
        SubordinateBondLedger::sync_familiar_alertness_aura(&mut ledger, &familiar);
        let alertness_key = AuraSourceKey::new(format!("{FAMILIAR_ALERTNESS_AURA_PREFIX}:fam:owl"));
        assert!(ledger
            .active_auras
            .get(&alertness_key)
            .is_some_and(|a| a.active && a.radius_feet == 5));
        SubordinateBondLedger::sync_dark_companion_aura(&mut ledger, "self", true);
        let dark_key = AuraSourceKey::new(format!("{DARK_COMPANION_AURA_PREFIX}:self"));
        assert!(ledger
            .active_auras
            .get(&dark_key)
            .is_some_and(|a| a.active && a.radius_feet == 5));
        let aug_lease = SubordinateBondLedger::record_augment_familiar_overlay(
            &mut ledger,
            "fam:owl",
            "cast-aug-1",
            10,
        );
        assert!(aug_lease.is_ok());

        // 3. Share Spells validation & 5-foot leash expiration sync.
        let bad_personal = ShareSpellLedgerRequest {
            master_id: "self".into(),
            casting_id: "cast-bad".into(),
            spell_name: "Mage Armor".into(),
            mode: CompanionSpellMode::PersonalInstead,
            is_personal_spell: false,
            is_area_damage: false,
            duration_rounds: 600,
            distance_feet: 5,
            master_touch_reach_feet: 5,
            same_plane: true,
            path: TargetPath::Clear,
            willing: true,
        };
        assert!(matches!(
            SubordinateBondLedger::register_share_spell(&mut ledger, &familiar, &bad_personal),
            Err(EngineError::RuleFailure(_))
        ));

        let share_self_req = ShareSpellLedgerRequest {
            master_id: "self".into(),
            casting_id: "cast-shield".into(),
            spell_name: "Shield".into(),
            mode: CompanionSpellMode::ShareSelf,
            is_personal_spell: true,
            is_area_damage: false,
            duration_rounds: 10,
            distance_feet: 5,
            master_touch_reach_feet: 5,
            same_plane: true,
            path: TargetPath::Clear,
            willing: true,
        };
        let share_lease = match SubordinateBondLedger::register_share_spell(
            &mut ledger,
            &familiar,
            &share_self_req,
        ) {
            Ok(id) => id,
            Err(err) => panic!("register_share_spell failed: {err}"),
        };
        assert!(ledger.timed_overlays.contains_key(&share_lease));
        let share_mark = RelationalMarkKey::new(
            ActorId::new("self"),
            SHARE_SPELLS_MARK_KIND,
            ActorId::new("fam:owl"),
        );
        assert!(ledger.relational_marks.contains_key(&share_mark));

        // Staying within 5 ft retains lease; moving to 10 ft expires it and clears mark.
        assert_eq!(
            SubordinateBondLedger::sync_share_spells_expiration(
                &mut ledger,
                "self",
                &familiar,
                5,
                true,
                TargetPath::Clear,
            ),
            0
        );
        assert_eq!(
            SubordinateBondLedger::sync_share_spells_expiration(
                &mut ledger,
                "self",
                &familiar,
                10,
                true,
                TargetPath::Clear,
            ),
            1
        );
        assert!(!ledger.timed_overlays.contains_key(&share_lease));
        assert!(!ledger.relational_marks.contains_key(&share_mark));

        // 4. Deliver Touch Spells charge transfer, miss preservation, hit depletion.
        let low_lvl_touch = TouchChargeTransferRequest {
            master_id: "self".into(),
            casting_id: "cast-shock".into(),
            effective_familiar_level: 2,
            charges: 2,
            distance_feet: 5,
            master_touch_reach_feet: 5,
            same_plane: true,
            path: TargetPath::Clear,
            is_touch_range_spell: true,
        };
        assert!(matches!(
            SubordinateBondLedger::transfer_touch_charge(&mut ledger, &familiar, &low_lvl_touch),
            Err(EngineError::RuleFailure(_))
        ));

        let mut valid_touch = low_lvl_touch;
        valid_touch.effective_familiar_level = 5;
        assert!(
            SubordinateBondLedger::transfer_touch_charge(&mut ledger, &familiar, &valid_touch)
                .is_ok()
        );
        let pool_key = PoolKey::new(ActorId::new("fam:owl"), PoolId::new(DELIVER_TOUCH_POOL_ID));
        assert_eq!(ledger.pools.get(&pool_key).map(|p| p.remaining()), Some(2));
        // Miss does not consume charge.
        assert_eq!(
            SubordinateBondLedger::resolve_touch_charge(&mut ledger, "self", &familiar, false),
            Ok(2)
        );
        // First contact spends 1 charge (1 remains).
        assert_eq!(
            SubordinateBondLedger::resolve_touch_charge(&mut ledger, "self", &familiar, true),
            Ok(1)
        );
        // Second contact exhausts pool and clears relational mark.
        assert_eq!(
            SubordinateBondLedger::resolve_touch_charge(&mut ledger, "self", &familiar, true),
            Ok(0)
        );
        assert!(!ledger.pools.contains_key(&pool_key));

        // 5. Dismissal / death tears down active effects and enforces cooldown lockout.
        let wait_secs = match year_and_day_lockout_seconds(365) {
            Ok(secs) => secs,
            Err(err) => panic!("year_and_day_lockout_seconds failed: {err}"),
        };
        assert_eq!(wait_secs, 366 * SECONDS_PER_DAY);
        let expires = match SubordinateBondLedger::dismiss_or_kill_subordinate(
            &mut ledger,
            &mut familiar,
            "self",
            FAMILIAR_REPLACEMENT_LOCKOUT_KIND,
            wait_secs,
            "familiar slain in combat",
        ) {
            Ok(ts) => ts,
            Err(err) => panic!("dismiss_or_kill_subordinate failed: {err}"),
        };
        assert!(!familiar.is_active);
        assert!(!familiar.within_master_reach);
        assert!(ledger
            .active_auras
            .get(&alertness_key)
            .is_some_and(|a| !a.active));
        assert!(matches!(
            SubordinateBondLedger::require_summon_allowed(
                &ledger,
                "self",
                FAMILIAR_REPLACEMENT_LOCKOUT_KIND,
                "Familiar replacement",
            ),
            Err(EngineError::RuleFailure(_))
        ));
        assert!(ledger.advance_seconds(expires).is_ok());
        assert!(SubordinateBondLedger::require_summon_allowed(
            &ledger,
            "self",
            FAMILIAR_REPLACEMENT_LOCKOUT_KIND,
            "Familiar replacement",
        )
        .is_ok());

        // 6. LedgerError -> EngineError mapping & DecisionStatus coverage.
        let overflow_err = map_ledger_error(LedgerError::Overflow("test overflow".into()));
        assert!(matches!(overflow_err, EngineError::ArithmeticOverflow(_)));
        assert_eq!(overflow_err.decision_status(), DecisionStatus::Failed);
        let lockout_key =
            LockoutKey::self_only(ActorId::new("self"), COMPANION_CEREMONY_LOCKOUT_KIND);
        assert!(SubordinateBondLedger::record_lockout(
            &mut ledger,
            lockout_key.clone(),
            SECONDS_PER_DAY,
            "24h druid prayer",
        )
        .is_ok());
        assert!(SubordinateBondLedger::require_not_locked_out(
            &ledger,
            &lockout_key,
            "Animal Companion",
        )
        .is_err());
    }

    #[test]
    fn companion_modules_engine_error_variants_and_derivation_helpers() {
        use pcgen_core::build::DecisionStatus;

        let engine = test_engine();
        let draft = CharacterDraft::default();

        // subordinates.rs: InvalidInput vs RuleFailure.
        let empty_sub = engine.build_familiar_subordinate("", "Nameless", false, true, Vec::new());
        let reg_err = match engine.register_subordinate(&draft, empty_sub) {
            Ok(_) => panic!("empty subordinate id must fail"),
            Err(err) => err,
        };
        assert!(matches!(reg_err, EngineError::InvalidInput(_)));
        assert_eq!(reg_err.decision_status(), DecisionStatus::Failed);

        let cfg = SubordinateChassisConfig::new("ac:wolf", "Wolf", [13, 15, 15, 2, 12, 6]);
        let build_err = match engine.build_pf1_animal_companion_subordinate(&draft, &cfg, &[]) {
            Ok(_) => panic!("0-level companion build must fail"),
            Err(err) => err,
        };
        assert!(matches!(build_err, EngineError::RuleFailure(_)));

        // Shared familiar derivation helpers.
        assert_eq!(derive_familiar_growth_row(1), Ok((6, 1)));
        assert_eq!(derive_familiar_growth_row(5), Ok((8, 3)));
        assert_eq!(derive_familiar_growth_row(20), Ok((15, 10)));
        let epic_err = match derive_familiar_growth_row(21) {
            Ok(_) => panic!("epic familiar level must be NotImplemented"),
            Err(err) => err,
        };
        assert!(matches!(epic_err, EngineError::NotImplemented(_)));
        assert_eq!(epic_err.decision_status(), DecisionStatus::NotImplemented);

        assert_eq!(derive_familiar_sr(10), Ok(0));
        assert_eq!(derive_familiar_sr(11), Ok(16));
        assert_eq!(familiar_half_master_hp(41), Ok(20));
        assert!(matches!(
            familiar_half_master_hp(1),
            Err(EngineError::RuleFailure(_))
        ));
        assert_eq!(
            derive_familiar_better_saves([4, 1, 5], [2, 2, 0], [1, 3, -1]),
            Ok(([4, 2, 5], [5, 5, 4]))
        );

        // Typed EngineResult coverage across all 6 refactored companion modules.
        let sync_err = engine
            .synchronize_animal_companion(&draft)
            .expect_err("synchronize without companion must fail");
        assert!(matches!(sync_err, EngineError::RuleFailure(_)));
        assert_eq!(sync_err.decision_status(), DecisionStatus::Failed);

        let feat_checked = engine.select_companion_feat(&draft, 3, "Toughness");
        assert!(matches!(feat_checked, Err(EngineError::RuleFailure(_))));

        let dark_checked = engine.record_dark_companion_magic_cause(
            &draft,
            "bogus",
            "cause-1",
            "test source",
            true,
        );
        assert!(matches!(dark_checked, Err(EngineError::RuleFailure(_))));

        let aug_checked = engine.resolve_augment_familiar_injury(&draft, "cast-1", 0, 25);
        assert!(matches!(aug_checked, Err(EngineError::InvalidInput(_))));

        let fam_terms_checked = engine.familiar_save_terms(&draft, "fam");
        assert!(matches!(
            fam_terms_checked,
            Err(EngineError::MissingEvidence(_))
        ));
        if let Err(err) = fam_terms_checked {
            assert_eq!(err.decision_status(), DecisionStatus::MissingEvidence);
        }

        // Augment Familiar duration metamagic guards.
        assert!(matches!(
            crate::augment_familiar::require_duration_metamagic(
                "Augment Familiar",
                &[pcgen_core::magic::SpellRule::Extend],
            ),
            Err(EngineError::RuleFailure(_))
        ));
        assert!(matches!(
            crate::augment_familiar::require_duration_metamagic(
                "Augment Familiar",
                &[pcgen_core::magic::SpellRule::Persistent],
            ),
            Err(EngineError::RuleFailure(_))
        ));
        assert!(crate::augment_familiar::require_duration_metamagic(
            "Augment Familiar",
            &[pcgen_core::magic::SpellRule::Still],
        )
        .is_ok());
    }

    #[test]
    fn dark_companion_and_animal_companion_ceremony_lifecycle_checked() {
        use pcgen_core::class_play::{SceneActor, TargetBody, TargetPath};
        use pcgen_core::druid::AnimalCompanionSelection;

        let mut pack = CompiledRulePack::default();
        for (name, hd, sp) in [("Hexblade", "10", 2), ("Druid", "8", 4)] {
            let mut cls = ClassDefinition::new(name, name);
            cls.hit_die = hd.into();
            cls.skill_points_per_level = sp;
            pack.classes.insert(name.into(), cls);
        }
        let engine = Engine::new(pack);

        let actor = |x: i32, y: i32, allied: bool, ctype: &str| SceneActor {
            body: TargetBody::Living,
            creature_type: ctype.into(),
            dead: false,
            allied,
            willing: allied,
            unconscious: false,
            x,
            y,
            space: 1,
            touch_reach_feet: 5,
            path: TargetPath::Clear,
        };

        // 1. Hexblade 4 Dark Companion select -> create -> adjacent penalty -> dispel -> reform -> recall.
        let mut hex = CharacterDraft {
            alignment: "Neutral Evil".into(),
            ..CharacterDraft::default()
        };
        for lvl in 1..=4 {
            hex.advancement.push(AdvancementFrame::new(
                lvl,
                vec![AdvancementLane::primary("Hexblade", lvl, 6, 0)],
            ));
        }
        hex.class_play
            .scene
            .actors
            .insert("self".into(), actor(0, 0, true, "humanoid"));
        hex.class_play
            .scene
            .actors
            .insert("foe".into(), actor(2, 0, false, "humanoid"));

        let r = match engine.select_dark_companion(&hex, "PHB II p.47", false) {
            Ok(v) => v,
            Err(err) => panic!("select_dark_companion failed: {err}"),
        };
        hex.class_play = r.state;
        let r = match engine.begin_dark_companion_creation(&hex, "100 gp paid", true) {
            Ok(v) => v,
            Err(err) => panic!("begin_dark_companion_creation failed: {err}"),
        };
        hex.class_play = r.state;

        // Completing before 24 hours elapse must fail.
        assert!(matches!(
            engine.complete_dark_companion_creation(&hex, [1, 0], "ritual done", true),
            Err(EngineError::RuleFailure(_))
        ));

        hex.class_play.scene.encounter.seconds += SECONDS_PER_DAY;
        let r = match engine.complete_dark_companion_creation(&hex, [1, 0], "ritual done", true) {
            Ok(v) => v,
            Err(err) => panic!("complete_dark_companion_creation failed: {err}"),
        };
        hex.class_play = r.state;
        // Companion at (1,0), foe at (2,0) => adjacent 5 ft => -2 penalty!
        assert_eq!(crate::dark_companion::penalty(&hex, "foe"), 2);

        // Dispel removes position & starts 24h mandatory reform timer.
        let r = match engine.record_dark_companion_magic_cause(
            &hex,
            "dispel",
            "enemy-dispel",
            "Dispel Magic",
            true,
        ) {
            Ok(v) => v,
            Err(err) => panic!("dispel failed: {err}"),
        };
        hex.class_play = r.state;
        assert_eq!(crate::dark_companion::penalty(&hex, "foe"), 0);
        assert!(matches!(
            engine.reform_dark_companion(&hex, [1, 0], "early reform", true),
            Err(EngineError::RuleFailure(_))
        ));

        hex.class_play.scene.encounter.seconds += SECONDS_PER_DAY;
        let r = match engine.reform_dark_companion(&hex, [1, 0], "24h elapsed", true) {
            Ok(v) => v,
            Err(err) => panic!("reform_dark_companion failed: {err}"),
        };
        hex.class_play = r.state;
        assert_eq!(crate::dark_companion::penalty(&hex, "foe"), 2);

        // 2. Druid 4 Animal Companion 24-hour ceremony lifecycle.
        let mut druid = CharacterDraft {
            alignment: "Neutral".into(),
            ..CharacterDraft::default()
        };
        for lvl in 1..=4 {
            druid.advancement.push(AdvancementFrame::new(
                lvl,
                vec![AdvancementLane::primary("Druid", lvl, 5, 0)],
            ));
        }
        druid
            .class_play
            .scene
            .actors
            .insert("self".into(), actor(0, 0, true, "humanoid"));
        druid
            .class_play
            .scene
            .actors
            .insert("wolf".into(), actor(1, 0, true, "animal"));

        let selection = AnimalCompanionSelection {
            species: "Wolf".into(),
            race_id: None,
            aquatic_campaign: false,
            actor_id: Some("wolf".into()),
            bonus_tricks: Vec::new(),
            base_profile: None,
        };
        let r = match engine.begin_companion_ceremony(&druid, selection) {
            Ok(v) => v,
            Err(err) => panic!("begin_companion_ceremony failed: {err}"),
        };
        druid.class_play = r.state;
        assert!(matches!(
            engine.complete_companion_ceremony(&druid, true),
            Err(EngineError::RuleFailure(_))
        ));
        druid.class_play.scene.encounter.seconds += SECONDS_PER_DAY;
        let completed = match engine.complete_companion_ceremony(&druid, true) {
            Ok(v) => v,
            Err(err) => panic!("complete_companion_ceremony failed: {err}"),
        };
        assert!(!completed.class_play.companions.animal_companion_retired);
        assert_eq!(
            completed
                .animal_companion
                .as_ref()
                .and_then(|s| s.actor_id.as_deref()),
            Some("wolf")
        );
    }
}
