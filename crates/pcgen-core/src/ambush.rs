//! Source-specific ambush declarations and effects; Dragon #344 is not merged
//! with later similarly named feats from other publications.
use crate::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShurikenStock {
    pub equipment: String,
    pub available: u32,
    pub source: String,
    pub uses: Vec<ShurikenUse>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShurikenAttack {
    pub stock: String,
    pub event: String,
    pub setup: crate::combat::WeaponSetup,
    pub strike: crate::tactics::MeleeStrike,
    pub terms: crate::combat::RangedWeaponTerms,
    pub loss_die: Option<u32>,
    pub opportunities_resolved: bool,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShurikenUse {
    pub event: String,
    pub target: String,
    pub hit: bool,
    pub loss_die: Option<u32>,
    pub destroyed_or_lost: bool,
    pub recovered: bool,
    pub seconds: u64,
    pub source: String,
}
impl ShurikenStock {
    /// Call only at the actual throw event, not declaration or planning. A
    /// surviving miss is on the ground, not automatically back in inventory.
    pub fn record_throw(&mut self, event: ShurikenUse) -> CoreResult<()> {
        if self.available == 0
            || event.event.trim().is_empty()
            || event.event.len() > 200
            || event.target.trim().is_empty()
            || event.target.len() > 200
            || event.source.trim().is_empty()
            || event.source.len() > 4000
            || event.recovered
            || self.uses.iter().any(|old| old.event == event.event)
        {
            return Err(CoreError::invalid_input("Record a unique actual sourced throw from nonempty shuriken stock without automatic recovery"));
        }
        let lost = if event.hit {
            if event.loss_die.is_some() {
                return Err(CoreError::rule_violation(
                    "A hit destroys shuriken without a recovery chance roll",
                ));
            }
            true
        } else {
            let die = event
                .loss_die
                .filter(|die| (1..=100).contains(die))
                .ok_or_else(|| {
                    CoreError::invalid_input(
                        "Supply the actual miss loss d100; 1-50 is destroyed or lost",
                    )
                })?;
            die <= 50
        };
        if event.destroyed_or_lost != lost {
            return Err(CoreError::rule_violation(
                "Shuriken disposition contradicts its actual hit or fifty-percent miss loss roll",
            ));
        }
        self.available -= 1;
        self.uses.push(event);
        Ok(())
    }
    pub fn recover_miss(&mut self, event: &str, source: &str) -> CoreResult<()> {
        if source.trim().is_empty() || source.len() > 4000 {
            return Err(CoreError::invalid_input(
                "Record the actual retrieval source after reaching the surviving shuriken",
            ));
        }
        let index = self
            .uses
            .iter()
            .position(|record| record.event == event)
            .ok_or_else(|| {
                CoreError::invalid_input("No recorded shuriken throw with that event identity")
            })?;
        let record = &self.uses[index];
        if record.hit || record.destroyed_or_lost || record.recovered {
            return Err(CoreError::rule_violation(
                "Only an unrecovered surviving missed shuriken can return to stock",
            ));
        }
        let available = self
            .available
            .checked_add(1)
            .ok_or_else(|| CoreError::overflow("Shuriken quantity overflow"))?;
        self.available = available;
        self.uses[index].recovered = true;
        self.uses[index]
            .source
            .push_str(&format!("; recovered: {}", source.trim()));
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThrowsPenaltyReading {
    /// Apply the feat's -2 in addition to Rapid Shot's normal -2.
    AdditionalToRapidShot,
    /// Follow the printed Ninja example's combined -3 instead.
    PrintedExample,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThrowsAttackKind {
    Iterative,
    RapidShot,
    FlurryOfThrows,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThrowsAttackSlot {
    pub kind: ThrowsAttackKind,
    pub base_attack: i32,
    pub requires_shuriken: bool,
    pub sudden_strike_dice: Option<u32>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThrowsAttackPlan {
    pub slots: Vec<ThrowsAttackSlot>,
    pub extra_targets: Vec<crate::tactics::NinjaSuddenStrike>,
    pub precision_packets: Vec<ThrowsPrecisionPacket>,
    pub sacrificed: u32,
    pub penalty_reading: ThrowsPenaltyReading,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ThrowsSequenceAttack {
    Forfeit,
    Shuriken {
        attack: ShurikenAttack,
        precision: Option<crate::tactics::NinjaSuddenStrike>,
    },
    Melee {
        setup: crate::combat::WeaponSetup,
        strike: crate::tactics::MeleeStrike,
    },
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FlurryThrowsRequest {
    /// Before the zero-based attack slot; attacks.len() means after the last.
    #[serde(default)]
    pub steps: std::collections::BTreeMap<usize, crate::movement::FiveFootStepRequest>,
    pub sequence: String,
    pub sacrificed: u32,
    pub penalty_reading: ThrowsPenaltyReading,
    pub rapid_shot_precision: bool,
    pub rapid_shot_distinct: bool,
    pub attacks: Vec<ThrowsSequenceAttack>,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThrowsRound {
    #[serde(default)]
    pub forfeited_slots: Vec<usize>,
    #[serde(default)]
    pub penalty_reading: Option<ThrowsPenaltyReading>,
    #[serde(default)]
    pub rapid_shot_precision: Option<bool>,
    #[serde(default)]
    pub rapid_shot_distinct: Option<bool>,
    #[serde(default)]
    pub sacrificed: Option<u32>,
    pub sequence: String,
    pub turn: u64,
    pub penalty: i32,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThrowsPrecisionPacket {
    pub target: String,
    pub forgone_dice: Vec<u32>,
    pub retained_dice: Vec<u32>,
    pub damage: i64,
}

/// Split actual rolled dice once. This is precision damage only: a critical
/// multiplier, Strength and weapon damage must never multiply this packet.
pub fn throws_precision_packet(
    target: &str,
    dice: &[u32],
    sacrificed: u32,
) -> CoreResult<ThrowsPrecisionPacket> {
    if target.trim().is_empty()
        || target.len() > 200
        || !(1..=3).contains(&sacrificed)
        || dice.len() < 4
        || dice.len() > 1000
        || sacrificed as usize >= dice.len()
        || dice.iter().any(|die| !(1..=6).contains(die))
    {
        return Err(CoreError::invalid_input("Supply a bounded actual target and individual Sudden Strike d6 rolls, sacrificing one to three dice while retaining damage"));
    }
    let (forgone, retained) = dice.split_at(sacrificed as usize);
    Ok(ThrowsPrecisionPacket {
        target: target.into(),
        forgone_dice: forgone.to_vec(),
        retained_dice: retained.to_vec(),
        damage: retained.iter().map(|die| i64::from(*die)).sum(),
    })
}

/// Source-specific scheduling only. This neither proves feat ownership nor
/// spends actions/ammunition, selects targets or resolves an attack.
pub fn flurry_of_throws_schedule(
    base_attack_bonus: i32,
    sudden_strike_dice: u32,
    sacrificed: u32,
    reading: ThrowsPenaltyReading,
) -> CoreResult<Vec<ThrowsAttackSlot>> {
    if !(1..=1000).contains(&base_attack_bonus)
        || sudden_strike_dice < 4
        || !(1..=3).contains(&sacrificed)
        || sacrificed >= sudden_strike_dice
    {
        return Err(CoreError::invalid_input("Flurry of Throws scheduling requires positive BAB, at least four Sudden Strike dice and one to three sacrificed dice while retaining one"));
    }
    let penalty = match reading {
        ThrowsPenaltyReading::AdditionalToRapidShot => 4,
        ThrowsPenaltyReading::PrintedExample => 3,
    };
    let mut slots = Vec::new();
    // Ordinary BAB progression caps at four iterative attacks even at epic BAB.
    for index in 0..(1 + (base_attack_bonus - 1) / 5).min(4) {
        slots.push(ThrowsAttackSlot {
            kind: ThrowsAttackKind::Iterative,
            base_attack: base_attack_bonus - index * 5 - penalty,
            requires_shuriken: false,
            sudden_strike_dice: Some(0),
        });
    }
    slots.push(ThrowsAttackSlot {
        kind: ThrowsAttackKind::RapidShot,
        base_attack: base_attack_bonus - penalty,
        requires_shuriken: true,
        sudden_strike_dice: None,
    });
    for _ in 0..sacrificed {
        slots.push(ThrowsAttackSlot {
            kind: ThrowsAttackKind::FlurryOfThrows,
            base_attack: base_attack_bonus - penalty,
            requires_shuriken: true,
            sudden_strike_dice: Some(sudden_strike_dice - sacrificed),
        });
    }
    Ok(slots)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BurningLinkBenefit {
    HitDice,
    HitPoints,
    Abilities,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BurningLinkConnection {
    #[serde(default)]
    pub native_familiar_level: Option<u32>,
    #[serde(default)]
    pub native_health_master: Option<String>,
    #[serde(default)]
    pub native_hexblade_ritual: Option<usize>,
    #[serde(default)]
    pub native_companion_species: Option<String>,
    #[serde(default)]
    pub native_companion_level: Option<u32>,
    #[serde(default)]
    pub native_mount_source: Option<String>,
    pub id: String,
    pub master: String,
    pub recipient: String,
    pub class_id: String,
    pub class_level: u32,
    pub benefit: BurningLinkBenefit,
    pub master_body: crate::class_play::TargetBody,
    pub master_type: String,
    pub recipient_body: crate::class_play::TargetBody,
    pub recipient_type: String,
    pub started: u64,
    pub ended: Option<u64>,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BurningLinkAttack {
    pub target: String,
    pub connection: String,
    pub precision: AmbushPrecisionPool,
    pub massive_roll: Option<u32>,
    pub declared: u64,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BurningLinkOutcome {
    pub attack: BurningLinkAttack,
    pub recipient: String,
    pub seconds: u64,
    pub forgone_dice: [u32; 2],
    pub transferred_precision: i64,
    pub applied_damage: i64,
    pub nonlethal: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AmbushPrecisionPool {
    #[default]
    SneakAttack,
    SuddenStrike,
    Skirmish,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EldritchErosionAttack {
    pub target: String,
    /// The chosen qualifying precision pool pays the two dice on this attack.
    #[serde(default)]
    pub precision: AmbushPrecisionPool,
    pub declared: u64,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EldritchErosionEffect {
    #[serde(default)]
    pub precision: AmbushPrecisionPool,
    pub started: u64,
    pub expires: u64,
    pub source: String,
    pub forgone_dice: [u32; 2],
}
