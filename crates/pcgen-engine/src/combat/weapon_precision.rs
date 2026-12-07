//! Phase 5: Precision damage resolution (Scout Skirmish, Ninja Sudden Strike,
//! Rogue/Lurk Sneak Attack), Spellthief die-forgoing theft & Hamper Magic
//! substitutions, and Ambush feat precision-dice substitutions.

use super::conditions::immune;
use super::reductions::{resolve_physical_damage_six_stage, DrEditionClosure};
use super::weapon_attack::{PreparedWeaponAttack, WeaponDeliveryContext};
use super::weapon_roll::AttackCommitOutcome;
use crate::mechanism_vm::{
    DamagePipelineReport, DamagePipelineRequest, DamageSplitRule, RawDamageComponent,
    SaveMitigationInput, TargetHpState,
};
use crate::{CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::abstract_values::{D20Mult, DiceTerm};
use pcgen_core::ambush::AmbushPrecisionPool;
use pcgen_core::class_play::BodyImmunity;
use pcgen_core::mechanisms::{DamageKindTag, DrRule};
use pcgen_core::rule_lens::DrClosureLens;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub(super) type BurningLinkPacket = (String, [u32; 2], i64);

pub(super) struct PrecisionOutcome {
    pub skirmish: i64,
    pub sudden_strike: i64,
    pub sneak_attack: i64,
    pub qualified_sneak_attack: i64,
    pub lacerate_paid: Option<[u32; 3]>,
    pub burning_link_packet: Option<BurningLinkPacket>,
}

struct AmbushSubstitutionsOutcome {
    lacerate_paid: Option<[u32; 3]>,
    burning_link_packet: Option<BurningLinkPacket>,
}

struct PrecisionPools<'a> {
    sneak_dice: &'a [u32],
    sudden_dice: &'a [u32],
    skirmish_dice: &'a [u32],
    spent: [usize; 3],
    sneak: i64,
    sudden: i64,
    skirmish: i64,
    qualified_sneak: i64,
}

impl<'a> PrecisionPools<'a> {
    fn remaining(&self, pool: AmbushPrecisionPool) -> (&'a [u32], i64) {
        match pool {
            AmbushPrecisionPool::SneakAttack => (
                self.sneak_dice.get(self.spent[0]..).unwrap_or(&[]),
                self.sneak,
            ),
            AmbushPrecisionPool::SuddenStrike => (
                self.sudden_dice.get(self.spent[1]..).unwrap_or(&[]),
                self.sudden,
            ),
            AmbushPrecisionPool::Skirmish => (
                self.skirmish_dice.get(self.spent[2]..).unwrap_or(&[]),
                self.skirmish,
            ),
        }
    }

    fn remaining_for_eldritch(&self, pool: AmbushPrecisionPool) -> (&'a [u32], i64) {
        match pool {
            AmbushPrecisionPool::SneakAttack => (
                self.sneak_dice.get(self.spent[0]..).unwrap_or(&[]),
                self.qualified_sneak,
            ),
            AmbushPrecisionPool::SuddenStrike => (self.sudden_dice, self.sudden),
            AmbushPrecisionPool::Skirmish => (self.skirmish_dice, self.skirmish),
        }
    }

    fn deduct(&mut self, pool: AmbushPrecisionPool, dice_paid: usize, damage_forgone: i64) {
        match pool {
            AmbushPrecisionPool::SneakAttack => {
                self.spent[0] += dice_paid;
                self.sneak -= damage_forgone;
            }
            AmbushPrecisionPool::SuddenStrike => {
                self.spent[1] += dice_paid;
                self.sudden -= damage_forgone;
            }
            AmbushPrecisionPool::Skirmish => {
                self.spent[2] += dice_paid;
                self.skirmish -= damage_forgone;
            }
        }
    }

    fn zero_out(&mut self, pool: AmbushPrecisionPool) {
        match pool {
            AmbushPrecisionPool::SneakAttack => self.sneak = 0,
            AmbushPrecisionPool::SuddenStrike => self.sudden = 0,
            AmbushPrecisionPool::Skirmish => self.skirmish = 0,
        }
    }
}

fn resolve_base_precision_damage(
    d: &CharacterDraft,
    ctx: &WeaponDeliveryContext<'_>,
    prepared: &PreparedWeaponAttack,
    commit: &mut AttackCommitOutcome,
) -> EngineResult<(i64, i64, i64)> {
    let target = &ctx.strike.target;
    let skirmish = if let Some(queued) = commit
        .queued
        .skirmish
        .as_ref()
        .filter(|queued| queued.target == *target)
    {
        crate::scout::skirmish_damage(d, &prepared.snap.equipment, queued)?
    } else {
        0
    };
    if commit.queued.skirmish.is_some() {
        commit.facts.push(format!(
            "Skirmish extra damage {skirmish}; queued attack consumed. Extra dice are not multiplied by critical hits."
        ));
    }

    let sudden_strike = if let Some(queued) = commit
        .queued
        .sudden_strike
        .as_ref()
        .filter(|queued| queued.target == *target)
    {
        if prepared.nonlethal_weapon {
            0
        } else if let Some(terms) = ctx.ranged {
            let total = crate::ninja::ranged_sudden_strike_damage(d, queued)?;
            if terms.sudden_strike_cost == 0 {
                total
            } else if !(1..=3).contains(&terms.sudden_strike_cost)
                || terms.sudden_strike_cost as usize >= queued.dice.len()
            {
                return Err(EngineError::invalid_input(
                    "Invalid distinct Sudden Strike dice payment",
                ));
            } else if total == 0 {
                0
            } else {
                total
                    - queued
                        .dice
                        .iter()
                        .take(terms.sudden_strike_cost as usize)
                        .map(|die| i64::from(*die))
                        .sum::<i64>()
            }
        } else {
            crate::ninja::sudden_strike_damage(d, queued)?
        }
    } else {
        0
    };
    if commit.queued.sudden_strike.is_some() {
        commit.facts.push(format!(
            "Sudden Strike extra damage {sudden_strike}; one queued attack consumed. Flanking alone never qualifies; extra dice do not multiply on a critical."
        ));
    }

    let mut precision_context = d.clone();
    precision_context.class_play = commit.state.clone();
    precision_context.encounter_ledger = commit.ledger.clone();
    precision_context
        .encounter_ledger
        .set_lurk_deceptive_strike(commit.lurk.deceptive.take());
    precision_context
        .encounter_ledger
        .set_lurk_sneak_constructs(commit.lurk.sneak_constructs.take());
    precision_context
        .encounter_ledger
        .set_lurk_sneak_undead(commit.lurk.sneak_undead.take());
    precision_context.class_play.psionics.lurk_extra_sneak = commit.lurk.extra_sneak.take();
    if !crate::psionic_focus::focused(&commit.state) {
        if let Some(queued) = commit.queued.sneak_attack.as_mut() {
            queued
                .dice
                .truncate(crate::rogue_strike::native_sneak_dice(&precision_context) as usize);
        }
    }
    if let Some(terms) = ctx.ranged {
        if let Some(queued) = commit.queued.sneak_attack.as_mut() {
            queued.target_has_concealment |= terms.visual_concealment > 0;
        }
    }
    let sneak_attack = if let Some(queued) = commit
        .queued
        .sneak_attack
        .as_ref()
        .filter(|queued| queued.target == *target)
    {
        let supported_nonlethal = ctx.eq.name.eq_ignore_ascii_case("Sap")
            || ctx.eq.name.eq_ignore_ascii_case("Sap (Blackjack)")
            || ctx.eq.name.eq_ignore_ascii_case("Unarmed Strike")
            || ctx
                .eq
                .type_tags
                .iter()
                .any(|tag| tag.eq_ignore_ascii_case("Unarmed"));
        if prepared.nonlethal_weapon
            && (!supported_nonlethal
                || !prepared.default_nonlethal && !prepared.monk_unarmed
                || immune(&commit.state, target, BodyImmunity::NonlethalDamage))
        {
            0
        } else {
            crate::rogue_strike::sneak_damage_for_delivery(
                &precision_context,
                queued,
                ctx.ranged.is_some(),
            )?
        }
    } else {
        0
    };
    if commit.queued.sneak_attack.is_some() {
        commit.facts.push(format!(
            "Rogue Sneak Attack extra damage {sneak_attack}; one queued attack consumed. Dice stack with qualifying Sudden Strike and do not multiply on criticals. Native nonlethal Sap/Unarmed attacks apply their eligible Sneak Attack dice to nonlethal damage; other weapon conversions require separate rules."
        ));
    }

    Ok((skirmish, sudden_strike, sneak_attack))
}

#[derive(Debug, Clone, Copy)]
struct SneakSubstitutionState {
    dice_forgone: usize,
    qualified_damage: i64,
    remaining_damage: i64,
}

impl Engine {
    fn apply_hamper_magic_substitution(
        &self,
        d: &CharacterDraft,
        ctx: &WeaponDeliveryContext<'_>,
        prepared: &PreparedWeaponAttack,
        commit: &mut AttackCommitOutcome,
        sneak: SneakSubstitutionState,
    ) -> EngineResult<(usize, i64)> {
        let SneakSubstitutionState {
            dice_forgone: sneak_dice_forgone,
            qualified_damage: qualified_sneak_attack,
            remaining_damage: sneak_attack,
        } = sneak;
        let target = &ctx.strike.target;
        let Some(hamper) = commit
            .queued
            .hamper_magic
            .as_ref()
            .filter(|request| request.target == *target && qualified_sneak_attack > 0)
        else {
            return Ok((sneak_dice_forgone, sneak_attack));
        };
        let level = d.level_in_class("Spellthief");
        if level < 3
            || !d
                .spellthief_substitutions
                .contains(&pcgen_core::spelltheft::SpellthiefSubstitution::HamperMagic)
        {
            return Err(EngineError::rule_failure(
                "Hamper Magic replacement is no longer available",
            ));
        }
        if commit
            .state
            .martial_stealth
            .hampered_magic
            .get(target)
            .is_some_and(|effect| effect.expires > commit.state.scene.encounter.seconds)
        {
            return Err(EngineError::needs_ruling(
                "Resolve overlapping Hamper Magic externally before applying another native effect",
            ));
        }
        let end = sneak_dice_forgone
            .checked_add(hamper.dice_forgone as usize)
            .ok_or_else(|| EngineError::overflow("Forgone dice overflow"))?;
        let dice = commit
            .queued
            .sneak_attack
            .as_ref()
            .and_then(|sneak| sneak.dice.get(sneak_dice_forgone..end))
            .ok_or_else(|| {
                EngineError::rule_failure(
                    "Hamper Magic needs distinct Sneak Attack dice after other substitutions",
                )
            })?;
        let forgone = dice.iter().map(|die| i64::from(*die)).sum::<i64>();
        let charisma = (*prepared
            .snap
            .stats
            .get("CHA")
            .ok_or_else(|| EngineError::missing_evidence("Charisma unavailable"))?
            - 10)
            .div_euclid(2);
        let dc = 10i64 + i64::from(charisma) + i64::from(level / 2);
        let mut saving_context = d.clone();
        saving_context.class_play = commit.state.clone();
        let will_bonus =
            self.effective_save_bonus(&saving_context, target, pcgen_core::magic::SaveKind::Will)?;
        let saved = crate::feature_resolution::saving_throw_succeeds(
            &saving_context,
            target,
            hamper.will_die,
            will_bonus,
            dc,
        );
        let expires = commit
            .state
            .scene
            .encounter
            .seconds
            .checked_add(u64::from(level) * 6)
            .ok_or_else(|| EngineError::overflow("Hamper Magic duration overflow"))?;
        commit.state.martial_stealth.hampered_magic.insert(
            target.clone(),
            pcgen_core::spelltheft::HamperMagicEffect {
                caster_level_reduction: level / 3,
                supernatural_blocked: !saved,
                expires,
                adjudication: hamper.adjudication.clone(),
            },
        );
        self.reopen_class_immune_stench(d, &mut commit.state)?;
        commit.facts.push(format!(
            "Hamper Magic forgoes {}d6 ({forgone} damage): spell/SLA caster level -{} until second {expires}; Will {}+{will_bonus} vs DC {dc}, saved {saved}; supernatural use blocked {}. Type/SR adjudication: {}.",
            hamper.dice_forgone,
            level / 3,
            hamper.will_die,
            !saved,
            hamper.adjudication
        ));
        Ok((end, sneak_attack - forgone))
    }

    fn resolve_spellthief_substitutions(
        &self,
        d: &CharacterDraft,
        ctx: &WeaponDeliveryContext<'_>,
        prepared: &PreparedWeaponAttack,
        commit: &mut AttackCommitOutcome,
        qualified_sneak_attack: i64,
        mut sneak_attack: i64,
    ) -> EngineResult<(usize, i64)> {
        let target = &ctx.strike.target;
        let suppressed = d
            .class_play
            .combat
            .tactics
            .spellthief_supernatural_suppressed;
        let mut sneak_dice_forgone = 0usize;

        if let Some(theft) = commit
            .queued
            .spell_theft
            .as_ref()
            .filter(|theft| theft.target == *target && sneak_attack > 0 && !suppressed)
        {
            let forgone = commit
                .queued
                .sneak_attack
                .as_ref()
                .and_then(|sneak| sneak.dice.first())
                .copied()
                .ok_or_else(|| {
                    EngineError::rule_failure("Steal Spell requires a Sneak Attack die to forgo")
                })?;
            let mut working = d.clone();
            working.class_play = commit.state.clone();
            let transfer = self.steal_hostile_spell(&working, theft)?;
            commit.state = transfer.state;
            commit.facts.extend(transfer.facts);
            sneak_dice_forgone += 1;
            commit.facts.push(format!(
                "Steal Spell forgoes the first Sneak Attack d6 result {forgone}; theft itself adds no action or save. Any elected Spelleater consumption spends its separate swift action. Resource theft resolves from the qualifying hit, independently of physical DR."
            ));
            sneak_attack -= i64::from(forgone);
        }

        if let Some(theft) =
            commit.queued.energy_theft.as_ref().filter(|theft| {
                theft.target == *target && qualified_sneak_attack > 0 && !suppressed
            })
        {
            let forgone = commit
                .queued
                .sneak_attack
                .as_ref()
                .and_then(|sneak| sneak.dice.get(sneak_dice_forgone))
                .copied()
                .ok_or_else(|| {
                    EngineError::rule_failure(
                        "Each declared theft requires a separate Sneak Attack d6; not enough dice remain",
                    )
                })?;
            let mut working = d.clone();
            working.class_play = commit.state.clone();
            let transfer = self.steal_hostile_energy_resistance(&working, theft)?;
            commit.state = transfer.state;
            commit.facts.extend(transfer.facts);
            commit.facts.push(format!(
                "Energy theft forgoes Sneak Attack d6 #{} result {forgone}; no additional action or save, and no additional physical damage requirement.",
                sneak_dice_forgone + 1
            ));
            sneak_dice_forgone += 1;
            sneak_attack -= i64::from(forgone);
        }

        if let Some(theft) =
            commit.queued.sr_theft.as_ref().filter(|theft| {
                theft.target == *target && qualified_sneak_attack > 0 && !suppressed
            })
        {
            let dice = commit
                .queued
                .sneak_attack
                .as_ref()
                .and_then(|sneak| sneak.dice.get(sneak_dice_forgone..sneak_dice_forgone + 3))
                .ok_or_else(|| {
                    EngineError::rule_failure(
                        "SR theft needs three separate Sneak Attack dice after other theft substitutions",
                    )
                })?;
            let forgone = dice.iter().map(|die| i64::from(*die)).sum::<i64>();
            let mut working = d.clone();
            working.class_play = commit.state.clone();
            let transfer = self.steal_hostile_spell_resistance(&working, theft)?;
            commit.state = transfer.state;
            commit.facts.extend(transfer.facts);
            commit.facts.push(format!(
                "SR theft forgoes three Sneak Attack d6, total {forgone}; no extra action or save. Other substitutions use different dice."
            ));
            sneak_dice_forgone += 3;
            sneak_attack -= forgone;
        }

        if let Some(theft) =
            commit.queued.sla_theft.as_ref().filter(|theft| {
                theft.target == *target && qualified_sneak_attack > 0 && !suppressed
            })
        {
            let forgone = commit
                .queued
                .sneak_attack
                .as_ref()
                .and_then(|sneak| sneak.dice.get(sneak_dice_forgone))
                .copied()
                .ok_or_else(|| {
                    EngineError::rule_failure(
                        "SLA theft needs a separate Sneak Attack d6 after other substitutions",
                    )
                })?;
            let mut working = d.clone();
            working.class_play = commit.state.clone();
            let transfer = self.steal_hostile_spell_like(&working, theft)?;
            commit.state = transfer.state;
            commit.facts.extend(transfer.facts);
            commit.facts.push(format!(
                "SLA theft forgoes Sneak Attack d6 #{} result {forgone}; theft itself adds no action or save, and no additional physical damage requirement. Any elected Spelleater consumption spends its separate swift action.",
                sneak_dice_forgone + 1
            ));
            sneak_dice_forgone += 1;
            sneak_attack -= i64::from(forgone);
        }

        if let Some(theft) =
            commit.queued.effect_theft.as_ref().filter(|theft| {
                theft.target == *target && qualified_sneak_attack > 0 && !suppressed
            })
        {
            let forgone = commit
                .queued
                .sneak_attack
                .as_ref()
                .and_then(|sneak| sneak.dice.get(sneak_dice_forgone))
                .copied()
                .ok_or_else(|| {
                    EngineError::rule_failure(
                        "Spell-effect theft needs a distinct Sneak Attack d6 after other substitutions",
                    )
                })?;
            let mut working = d.clone();
            working.class_play = commit.state.clone();
            let transfer = self.steal_hostile_spell_effect(&working, theft)?;
            commit.state = transfer.state;
            commit.facts.extend(transfer.facts);
            commit.facts.push(format!(
                "Spell-effect theft forgoes Sneak Attack d6 #{} result {forgone}; successful-hit substitution with no additional action or save.",
                sneak_dice_forgone + 1
            ));
            sneak_dice_forgone += 1;
            sneak_attack -= i64::from(forgone);
        }

        self.apply_hamper_magic_substitution(
            d,
            ctx,
            prepared,
            commit,
            SneakSubstitutionState {
                dice_forgone: sneak_dice_forgone,
                qualified_damage: qualified_sneak_attack,
                remaining_damage: sneak_attack,
            },
        )
    }

    fn resolve_ambush_substitutions(
        &self,
        d: &CharacterDraft,
        ctx: &WeaponDeliveryContext<'_>,
        prepared: &PreparedWeaponAttack,
        commit: &mut AttackCommitOutcome,
        pools: &mut PrecisionPools<'_>,
    ) -> EngineResult<AmbushSubstitutionsOutcome> {
        let target = &ctx.strike.target;
        if let Some(declaration) = commit.queued.eldritch_erosion.as_ref() {
            let (remaining, qualified) = pools.remaining_for_eldritch(declaration.precision);
            let forgone = self.resolve_eldritch_erosion(
                d,
                &mut commit.state,
                declaration,
                crate::ambush::AmbushPrecisionContext {
                    target,
                    remaining_dice: remaining,
                    qualified_damage: qualified,
                },
                &mut commit.facts,
            )?;
            let paid = if forgone > 0 { 2 } else { 0 };
            pools.deduct(declaration.precision, paid, forgone);
        }

        if let Some(declaration) = commit.queued.hinder.as_ref() {
            let (remaining, qualified) = pools.remaining(AmbushPrecisionPool::Skirmish);
            let forgone = self.resolve_hinder(
                d,
                &mut commit.state,
                declaration,
                crate::ambush::AmbushPrecisionContext {
                    target,
                    remaining_dice: remaining,
                    qualified_damage: qualified,
                },
                &mut commit.facts,
            )?;
            pools.deduct(
                AmbushPrecisionPool::Skirmish,
                usize::from(forgone > 0),
                forgone,
            );
        }

        if let Some(declaration) = commit.queued.dazzling.as_ref() {
            let (remaining, qualified) = pools.remaining(declaration.precision);
            let forgone = self.resolve_dazzling_strike(
                d,
                &mut commit.state,
                declaration,
                crate::ambush::AmbushPrecisionContext {
                    target,
                    remaining_dice: remaining,
                    qualified_damage: qualified,
                },
                &mut commit.facts,
            )?;
            let paid = if forgone > 0 {
                declaration.dice_forgone as usize
            } else {
                0
            };
            pools.deduct(declaration.precision, paid, forgone);
        }

        if let Some(declaration) = commit.queued.ring.as_ref() {
            let (remaining, qualified) = pools.remaining(declaration.precision);
            let forgone = self.resolve_ring_the_ear(
                d,
                &mut commit.state,
                declaration,
                crate::ambush::AmbushPrecisionContext {
                    target,
                    remaining_dice: remaining,
                    qualified_damage: qualified,
                },
                prepared.unarmed,
                &mut commit.facts,
            )?;
            pools.deduct(declaration.precision, usize::from(forgone > 0), forgone);
        }

        if let Some(declaration) = commit.queued.painful.as_ref() {
            let (remaining, qualified) = pools.remaining(declaration.precision);
            let forgone = self.resolve_painful_strike(
                d,
                &mut commit.state,
                declaration,
                crate::ambush::AmbushPrecisionContext {
                    target,
                    remaining_dice: remaining,
                    qualified_damage: qualified,
                },
                &mut commit.facts,
            )?;
            let paid = if forgone > 0 { 2 } else { 0 };
            pools.deduct(declaration.precision, paid, forgone);
        }

        let mut lacerate_paid = None;
        if let Some(declaration) = commit.queued.lacerate.as_ref() {
            let (remaining, qualified) = pools.remaining(declaration.precision);
            lacerate_paid = self.pay_lacerate(d, declaration, target, remaining, qualified)?;
            if let Some(dice) = lacerate_paid {
                let cost = dice.iter().map(|die| i64::from(*die)).sum::<i64>();
                pools.deduct(declaration.precision, 3, cost);
                commit.facts.push(format!(
                    "Lacerate pays three distinct precision dice {dice:?}; their {cost} damage is removed before target damage and its DC."
                ));
            }
        }

        if let Some(declaration) = commit.queued.weaken.as_ref() {
            let (remaining, qualified) = pools.remaining(declaration.precision);
            let forgone = self.resolve_weaken_heart(
                d,
                &mut commit.state,
                declaration,
                crate::ambush::AmbushPrecisionContext {
                    target,
                    remaining_dice: remaining,
                    qualified_damage: qualified,
                },
                &mut commit.facts,
            )?;
            let paid = if forgone > 0 { 2 } else { 0 };
            pools.deduct(declaration.precision, paid, forgone);
        }

        let mut burning_link_packet = None;
        if let Some(declaration) = commit.queued.burning_link.as_ref() {
            let (remaining, qualified) = pools.remaining(declaration.precision);
            burning_link_packet =
                self.burning_link_packet(d, declaration, target, remaining, qualified)?;
            if burning_link_packet.is_some() {
                pools.zero_out(declaration.precision);
            }
        }

        Ok(AmbushSubstitutionsOutcome {
            lacerate_paid,
            burning_link_packet,
        })
    }

    pub(super) fn resolve_weapon_precision(
        &self,
        d: &CharacterDraft,
        ctx: &WeaponDeliveryContext<'_>,
        prepared: &PreparedWeaponAttack,
        commit: &mut AttackCommitOutcome,
    ) -> EngineResult<PrecisionOutcome> {
        let (skirmish, sudden_strike, sneak_attack) =
            resolve_base_precision_damage(d, ctx, prepared, commit)?;
        let qualified_sneak_attack = sneak_attack;
        let (sneak_dice_forgone, sneak_attack) = self.resolve_spellthief_substitutions(
            d,
            ctx,
            prepared,
            commit,
            qualified_sneak_attack,
            sneak_attack,
        )?;

        let sneak_dice = commit
            .queued
            .sneak_attack
            .as_ref()
            .map(|s| s.dice.clone())
            .unwrap_or_default();
        let sudden_dice = commit
            .queued
            .sudden_strike
            .as_ref()
            .map(|s| s.dice.clone())
            .unwrap_or_default();
        let skirmish_dice = commit
            .queued
            .skirmish
            .as_ref()
            .map(|s| s.dice.clone())
            .unwrap_or_default();
        let mut pools = PrecisionPools {
            sneak_dice: &sneak_dice,
            sudden_dice: &sudden_dice,
            skirmish_dice: &skirmish_dice,
            spent: [sneak_dice_forgone, 0, 0],
            sneak: sneak_attack,
            sudden: sudden_strike,
            skirmish,
            qualified_sneak: qualified_sneak_attack,
        };
        let AmbushSubstitutionsOutcome {
            lacerate_paid,
            burning_link_packet,
        } = self.resolve_ambush_substitutions(d, ctx, prepared, commit, &mut pools)?;

        let qualified_sneak_attack = if burning_link_packet.is_some()
            && commit
                .queued
                .burning_link
                .as_ref()
                .is_some_and(|attack| attack.precision == AmbushPrecisionPool::SneakAttack)
        {
            0
        } else {
            qualified_sneak_attack
        };

        Ok(PrecisionOutcome {
            skirmish: pools.skirmish,
            sudden_strike: pools.sudden,
            sneak_attack: pools.sneak,
            qualified_sneak_attack,
            lacerate_paid,
            burning_link_packet,
        })
    }

    /// Resolve a physical weapon strike + optional precision dice (Sneak Attack / Skirmish /
    /// Sudden Strike) + optional bonus energy riders through the canonical 6-stage damage pipeline.
    pub fn resolve_weapon_and_precision_six_stage(
        &self,
        req: &WeaponPrecisionPipelineRequest,
    ) -> EngineResult<DamagePipelineReport> {
        resolve_weapon_and_precision_six_stage(req)
    }
}

/// Request for resolving a weapon hit with optional precision damage and energy riders
/// through the canonical 6-stage damage pipeline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WeaponPrecisionPipelineRequest {
    pub weapon_label: String,
    pub weapon_dice: DiceTerm,
    /// Total rolled base weapon dice (already summed across `crit_multiplier` rolls if critical).
    pub weapon_rolled_dice_sum: i32,
    pub crit_multiplier: D20Mult,
    pub weapon_empowered: bool,
    pub weapon_maximized: bool,
    pub bypass_traits: BTreeSet<String>,
    pub weapon_enhancement: i32,
    pub edition_closure: DrEditionClosure,
    /// True when an active Paladin *Smite Evil* / *Mark of Justice* mark bypasses all DR.
    pub bypass_all_dr: bool,
    /// Optional precision damage dice (NEVER multiplied on critical hits; zeroed if target has
    /// `DamageKindTag::Precision` immunity; shares physical DR with the weapon strike).
    pub precision_dice: Option<(DiceTerm, i32)>,
    #[serde(default)]
    pub energy_riders: Vec<RawDamageComponent>,
    pub save: Option<SaveMitigationInput>,
    #[serde(default)]
    pub vulnerabilities: BTreeSet<DamageKindTag>,
    #[serde(default)]
    pub immunities: BTreeSet<DamageKindTag>,
    #[serde(default)]
    pub absorb_pools: BTreeMap<DamageKindTag, u32>,
    #[serde(default)]
    pub dr_entries: Vec<DrRule>,
    #[serde(default)]
    pub energy_resistances: BTreeMap<DamageKindTag, u32>,
    #[serde(default)]
    pub splits: Vec<DamageSplitRule>,
    pub target_hp: TargetHpState,
}

/// Execute the canonical 6-stage damage pipeline for a weapon strike carrying optional
/// precision damage and energy riders.
///
/// Exact tabletop physics:
/// - Base weapon dice & attached flat damage multiply by `crit_multiplier` (`D20Mult`);
/// - Precision dice NEVER multiply on critical hits and are blocked by `DamageKindTag::Precision` immunity;
/// - Surviving physical precision damage pools with the physical weapon damage before DR applies once
///   (or bypasses DR completely when `bypass_all_dr` is true, e.g. Smite Evil);
/// - Energy riders pass independently through Vulnerability -> Immunity/Absorb -> Energy Resist;
/// - All surviving damage enters Stage 6a Split (*Shield Other*) and Stage 6b TempHP / Lethal HP.
pub fn resolve_weapon_and_precision_six_stage(
    req: &WeaponPrecisionPipelineRequest,
) -> EngineResult<DamagePipelineReport> {
    let mult = req.crit_multiplier.factor();
    let crit_weapon_dice = DiceTerm::new(
        req.weapon_dice.count.saturating_mul(mult),
        req.weapon_dice.sides,
        req.crit_multiplier.apply(req.weapon_dice.flat_attached),
    );
    let weapon_raw = crit_weapon_dice
        .resolve_empower_maximize(
            req.weapon_rolled_dice_sum,
            req.weapon_empowered,
            req.weapon_maximized,
        )
        .max(0);

    let precision_raw = match req.precision_dice {
        Some((term, rolled)) if !req.immunities.contains(&DamageKindTag::Precision) => {
            term.resolve_empower_maximize(rolled, false, false).max(0)
        }
        _ => 0,
    };

    let combined_physical_flat =
        i32::try_from(weapon_raw.saturating_add(precision_raw)).unwrap_or(i32::MAX);
    let mut components = vec![RawDamageComponent {
        label: if precision_raw > 0 {
            format!("{} (+Precision)", req.weapon_label)
        } else {
            req.weapon_label.clone()
        },
        dice: DiceTerm::new(0, 0, combined_physical_flat),
        rolled_dice_sum: 0,
        empowered: false,
        maximized: false,
        kind: DamageKindTag::Physical,
        bypass_traits: req.bypass_traits.clone(),
        weapon_enhancement: req.weapon_enhancement,
        dr_closure: DrClosureLens::Dnd35Strict,
    }];
    components.extend(req.energy_riders.iter().cloned());

    let pipeline_req = DamagePipelineRequest {
        components,
        save: req.save,
        vulnerabilities: req.vulnerabilities.clone(),
        immunities: req.immunities.clone(),
        absorb_pools: req.absorb_pools.clone(),
        dr_entries: req.dr_entries.clone(),
        energy_resistances: req.energy_resistances.clone(),
        splits: req.splits.clone(),
        target_hp: req.target_hp,
    };
    resolve_physical_damage_six_stage(&pipeline_req, req.edition_closure, req.bypass_all_dr)
}

#[cfg(test)]
mod precision_pipeline_tests {
    use super::*;
    use pcgen_core::abstract_values::BypassFormula;
    use pcgen_core::mechanisms::ActorId;

    #[test]
    fn critical_weapon_plus_non_multiplied_precision_and_flaming_rider_through_six_stages() {
        let hp = TargetHpState {
            max_hp: 80,
            current_hp: 80,
            current_temp_hp: 6,
            con_score: 14,
            rage_hp_mode: None,
        };
        // Critical x2 Rapier (1d6+4 -> 2d6+8, rolled 9 -> 17) + 3d6 Sneak Attack (rolled 12, NOT multiplied)
        // Combined physical = 29 vs DR 10/cold_iron and good:
        //   - Under 3.5e strict with +5 Rapier: DR 10 applies ONCE -> 19 physical.
        //   - Plus 1d6 Flaming Fire (rolled 6) vs Fire Vulnerability (x1.5 -> 9) and Fire Absorb 4 -> 5 fire.
        // Total pre-split = 19 + 5 = 24; Shield Other 1/2 -> 12 transferred, 12 to target;
        // Temp HP 6 absorbs 6 -> 6 lethal HP applied (80 -> 74)!
        let req = WeaponPrecisionPipelineRequest {
            weapon_label: "+5 Flaming Rapier".to_string(),
            weapon_dice: DiceTerm::new(1, 6, 4),
            weapon_rolled_dice_sum: 9,
            crit_multiplier: D20Mult::DOUBLE,
            weapon_empowered: false,
            weapon_maximized: false,
            bypass_traits: BTreeSet::from(["piercing".to_string()]),
            weapon_enhancement: 5,
            edition_closure: DrEditionClosure::Dnd35Strict,
            bypass_all_dr: false,
            precision_dice: Some((DiceTerm::dice_only(3, 6), 12)),
            energy_riders: vec![RawDamageComponent {
                label: "Flaming".to_string(),
                dice: DiceTerm::dice_only(1, 6),
                rolled_dice_sum: 6,
                empowered: false,
                maximized: false,
                kind: DamageKindTag::Fire,
                bypass_traits: BTreeSet::new(),
                weapon_enhancement: 0,
                dr_closure: DrClosureLens::Dnd35Strict,
            }],
            save: None,
            vulnerabilities: BTreeSet::from([DamageKindTag::Fire]),
            immunities: BTreeSet::new(),
            absorb_pools: BTreeMap::from([(DamageKindTag::Fire, 4)]),
            dr_entries: vec![DrRule::new(
                10,
                BypassFormula::All(vec![
                    BypassFormula::atom("cold_iron"),
                    BypassFormula::atom("good"),
                ]),
            )],
            energy_resistances: BTreeMap::new(),
            splits: vec![DamageSplitRule {
                linked_actor: ActorId::new("cleric"),
                fraction_numerator: 1,
                fraction_denominator: 2,
                label: "Shield Other".to_string(),
            }],
            target_hp: hp,
        };

        let rep_35 = match resolve_weapon_and_precision_six_stage(&req) {
            Ok(r) => r,
            Err(err) => panic!("3.5e precision pipeline failed: {err}"),
        };
        assert_eq!(rep_35.component_traces[0].stage_1_raw, 29);
        assert_eq!(rep_35.component_traces[0].dr_reduced, 10);
        assert_eq!(rep_35.component_traces[0].stage_5_after_dr_resist, 19);
        assert_eq!(rep_35.component_traces[1].stage_3_after_vulnerability, 9);
        assert_eq!(rep_35.component_traces[1].absorbed_amount, 4);
        assert_eq!(rep_35.component_traces[1].stage_5_after_dr_resist, 5);
        assert_eq!(rep_35.pre_split_total, 24);
        assert_eq!(rep_35.split_transfers[0].amount, 12);
        assert_eq!(rep_35.temp_hp_absorbed, 6);
        assert_eq!(rep_35.lethal_hp_applied, 6);
        assert_eq!(rep_35.resulting_hp.current_hp, 74);

        // Precision immunity (Construct / Elemental / Ooze) zeroes Sneak Attack while keeping weapon + flaming!
        let mut immune_req = req;
        immune_req.immunities.insert(DamageKindTag::Precision);
        immune_req.edition_closure = DrEditionClosure::Pf1EnhancementClosure;
        let rep_immune = match resolve_weapon_and_precision_six_stage(&immune_req) {
            Ok(r) => r,
            Err(err) => panic!("PF1 precision-immune pipeline failed: {err}"),
        };
        // Weapon only = 17 (Sneak Attack 12 blocked!), PF1 +5 bypasses DR 10/cold_iron and good -> DR 0!
        assert_eq!(rep_immune.component_traces[0].stage_1_raw, 17);
        assert_eq!(rep_immune.component_traces[0].dr_reduced, 0);
        assert_eq!(rep_immune.pre_split_total, 22); // 17 physical + 5 fire
    }
}
