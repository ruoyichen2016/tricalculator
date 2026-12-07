//! Phase 2 (target AC, Smite Evil, and attack bonus assembly) and Phase 3
//! (attack commitment, one-shot queue/augment consumption, poisoned natural-1
//! handling, and concealment/incorporeal hit defenses).

use super::concealment::{blind_melee_missed, ranged_concealment_with_lurk};
use super::conditions::{
    blinded_ac_delta, effective_attack_condition_penalty, helpless_ac_delta, helpless_melee_bonus,
    prone_ac_delta, prone_melee_penalty, stunned_ac_delta,
};
use super::relational_marks::draft_active_smite_against;
use super::weapon_attack::{PreparedWeaponAttack, WeaponDeliveryContext};
use crate::{CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{class_play::*, combat::*, tactics::*};

pub(super) struct SmiteTerms {
    pub smiting: bool,
    pub effective: bool,
    pub attack: i32,
    pub damage: u32,
    pub bypass_dr: bool,
}

pub(super) struct AttackModifiers {
    pub ac: i32,
    pub bonus: i32,
    pub target_damage: i32,
    pub point_blank: i32,
    pub smite: SmiteTerms,
    pub flank_delta: i32,
    pub ascetic_bonus: i32,
    pub kiai_bonus: i32,
    pub finesse_delta: i32,
    pub power_penalty: i32,
    pub power_damage: i32,
    pub lurk_delivery: bool,
    pub deceptive_denied: bool,
    pub deceptive_ac: i32,
    pub force_aura: bool,
}

pub(super) struct LurkAttackAugments {
    pub extra_sneak: Option<LurkExtraSneak>,
    pub stygian: Option<LurkStygian>,
    pub drain: Option<LurkPowerDrain>,
    pub synaptic: Option<LurkSynaptic>,
    pub stunning: Option<LurkStunning>,
    pub unfocusing: Option<LurkUnfocusing>,
    pub planar: Option<LurkPlanarAttack>,
    pub solid_damage: i32,
    pub deceptive: Option<LurkDeceptiveStrike>,
    pub sneak_constructs: Option<LurkSneakConstructs>,
    pub sneak_undead: Option<LurkSneakUndead>,
    pub ghost_touch: bool,
    pub aligned: Option<LurkAlignedAttack>,
    pub mental_assault: Option<LurkMentalAssault>,
}

pub(super) struct QueuedHitDeclarations {
    pub skirmish: Option<SkirmishStrike>,
    pub sudden_strike: Option<NinjaSuddenStrike>,
    pub sneak_attack: Option<RogueSneakAttack>,
    pub eldritch_erosion: Option<pcgen_core::ambush::EldritchErosionAttack>,
    pub hinder: Option<pcgen_core::ambush_hinder::HinderAttack>,
    pub dazzling: Option<pcgen_core::sensory_ambush::DazzlingStrikeAttack>,
    pub ring: Option<pcgen_core::sensory_ambush::RingTheEarAttack>,
    pub painful: Option<pcgen_core::painful_strike::PainfulStrikeAttack>,
    pub weaken: Option<pcgen_core::weaken_heart::WeakenHeartAttack>,
    pub lacerate: Option<pcgen_core::painful_strike::LacerateAttack>,
    pub burning_link: Option<pcgen_core::ambush::BurningLinkAttack>,
    pub spell_theft: Option<pcgen_core::spelltheft::StealSpellAttack>,
    pub energy_theft: Option<pcgen_core::spelltheft::StealEnergyAttack>,
    pub sr_theft: Option<pcgen_core::spelltheft::StealSpellResistanceAttack>,
    pub sla_theft: Option<pcgen_core::spelltheft::StealSpellLikeAttack>,
    pub effect_theft: Option<pcgen_core::spelltheft::StealSpellEffectAttack>,
    pub hamper_magic: Option<pcgen_core::spelltheft::HamperMagicAttack>,
    pub inquisitor_save: Option<DevotedInquisitorSave>,
}

pub(super) struct AttackCommitOutcome {
    pub state: ClassPlay,
    pub ledger: pcgen_core::encounter_ledger::EncounterLedger,
    pub facts: Vec<String>,
    pub bonus: i32,
    pub fate_attack: i32,
    pub attack_roll: u32,
    pub lucky: Option<NativeLuckyAttack>,
    pub lurk: LurkAttackAugments,
    pub queued: QueuedHitDeclarations,
    pub incorporeal_percentile: Option<(String, u64, u32)>,
}

pub(super) struct HitResolution {
    pub hit: bool,
    pub target_incorporeal: bool,
    pub ghost_strike: bool,
}

fn snapshot_lurk_augments(
    state: &ClassPlay,
    ledger: &pcgen_core::encounter_ledger::EncounterLedger,
    lurk_delivery: bool,
    is_ranged: bool,
    target_body: TargetBody,
) -> (LurkAttackAugments, bool) {
    let creature = target_body != TargetBody::Object;
    let lurk_solid_active = crate::rogue_strike::solid_strike_active(state);
    let augments = LurkAttackAugments {
        extra_sneak: if lurk_delivery && crate::rogue_strike::extra_sneak_dice(state) > 0 {
            state.psionics.lurk_extra_sneak.clone()
        } else {
            None
        },
        stygian: if !is_ranged && creature && crate::lurk_drain::stygian_active(state) {
            state.psionics.lurk_stygian.clone()
        } else {
            None
        },
        drain: if !is_ranged && creature && crate::lurk_drain::active(state, ledger) {
            ledger.lurk_power_drain()
        } else {
            None
        },
        synaptic: if lurk_delivery && creature && crate::rogue_strike::lurk_synaptic_active(state) {
            state.psionics.lurk_synaptic.clone()
        } else {
            None
        },
        stunning: if !is_ranged && creature && crate::rogue_strike::lurk_stunning_active(state) {
            state.psionics.lurk_stunning.clone()
        } else {
            None
        },
        unfocusing: if !is_ranged && creature && crate::rogue_strike::lurk_unfocusing_active(state)
        {
            state.psionics.lurk_unfocusing.clone()
        } else {
            None
        },
        planar: if lurk_delivery && creature && crate::rogue_strike::lurk_planar_active(state) {
            state.psionics.lurk_planar_attack.clone()
        } else {
            None
        },
        solid_damage: 0,
        deceptive: if lurk_delivery {
            ledger.lurk_deceptive_strike()
        } else {
            None
        },
        sneak_constructs: if lurk_delivery
            && crate::rogue_strike::lurk_sneak_constructs_active(state, ledger)
        {
            ledger.lurk_sneak_constructs()
        } else {
            None
        },
        sneak_undead: if lurk_delivery
            && crate::rogue_strike::lurk_sneak_undead_active(state, ledger)
        {
            ledger.lurk_sneak_undead()
        } else {
            None
        },
        ghost_touch: lurk_delivery && crate::rogue_strike::lurk_ghost_touch_active(state, ledger),
        aligned: if lurk_delivery && crate::rogue_strike::lurk_aligned_attack_active(state) {
            state.psionics.lurk_aligned_attack.clone()
        } else {
            None
        },
        mental_assault: if lurk_delivery && crate::rogue_strike::mental_assault_active(state) {
            state.psionics.lurk_mental_assault.clone()
        } else {
            None
        },
    };
    (augments, lurk_solid_active)
}

fn consume_weapon_finesse_declarations(
    state: &mut ClassPlay,
    eq_id: &str,
    finesse_delta: i32,
    facts: &mut Vec<String>,
) {
    if let Some(sequence) = state
        .combat
        .tactics
        .weapon_finesse_sequences
        .get_mut(eq_id)
        .filter(|sequence| !sequence.is_empty())
    {
        let choice = sequence.remove(0);
        let remaining = sequence.len();
        facts.push(format!(
            "Ordered weapon ability choice consumed: {}, attack/confirmation delta {finesse_delta}, {remaining} matching attacks remain. Strength-based damage is unchanged.",
            if choice.is_some() { "DEX" } else { "STR" }
        ));
        if let Some(choice) = choice {
            facts.push(format!(
                "Actual finesse shield penalty -{}; source: {}",
                choice.shield_check_penalty, choice.source
            ));
        }
        if remaining == 0 {
            state.combat.tactics.weapon_finesse_sequences.remove(eq_id);
        }
    } else if let Some(choice) = state.combat.tactics.next_weapon_finesse.remove(eq_id) {
        facts.push(format!(
            "Weapon Finesse declaration consumed: attack and confirmation delta {finesse_delta}, actual shield check penalty -{}. Strength-based damage remains unchanged. Source: {}",
            choice.shield_check_penalty, choice.source
        ));
    }
}

fn take_queued_hit_declarations(
    state: &mut ClassPlay,
    target: &str,
    deceptive_denied: bool,
) -> QueuedHitDeclarations {
    let skirmish = state.combat.tactics.skirmish_strike.take();
    let mut sudden_strike = state.combat.tactics.sudden_strike.take();
    if deceptive_denied {
        if let Some(queued) = sudden_strike.as_mut().filter(|q| q.target == target) {
            queued.denied_dexterity = true;
        }
    }
    let sneak_attack = state.combat.tactics.rogue_sneak_attack.take();
    let eldritch_erosion = state.martial_stealth.eldritch_erosion_attack.take();
    let hinder = state.martial_stealth.hinder_attack.take();
    let dazzling = state.martial_stealth.dazzling_strike_attack.take();
    let ring = state.martial_stealth.ring_the_ear_attack.take();
    let painful = state.martial_stealth.painful_strike_attack.take();
    let weaken = state.martial_stealth.weaken_heart_attack.take();
    let lacerate = state.martial_stealth.lacerate_attack.take();
    let burning_link = state.martial_stealth.burning_link_attack.take();
    let spell_theft = state.combat.tactics.steal_spell_attack.take();
    let energy_theft = state.combat.tactics.steal_energy_attack.take();
    let sr_theft = state.combat.tactics.steal_sr_attack.take();
    let sla_theft = state.combat.tactics.steal_sla_attack.take();
    let effect_theft = state.combat.tactics.steal_effect_attack.take();
    state.martial_stealth.cursed_blow_opportunity = None;
    let hamper_magic = state.martial_stealth.hamper_magic_attack.take();

    QueuedHitDeclarations {
        skirmish,
        sudden_strike,
        sneak_attack,
        eldritch_erosion,
        hinder,
        dazzling,
        ring,
        painful,
        weaken,
        lacerate,
        burning_link,
        spell_theft,
        energy_theft,
        sr_theft,
        sla_theft,
        effect_theft,
        hamper_magic,
        inquisitor_save: None,
    }
}

impl Engine {
    fn compute_target_ac(
        &self,
        d: &CharacterDraft,
        ctx: &WeaponDeliveryContext<'_>,
        invisible_ac: i32,
        invisible_denied: bool,
        deceptive_ac: i32,
        deceptive_denied: bool,
    ) -> EngineResult<i32> {
        let target = &ctx.strike.target;
        let is_ranged = ctx.ranged.is_some();
        let ac = d
            .class_play
            .combat
            .tactics
            .actors
            .get(target)
            .ok_or_else(|| EngineError::missing_evidence("Record target normal AC"))?
            .armor_class
            - crate::dark_companion::penalty(d, target)
            + invisible_ac
            + deceptive_ac
            + if !is_ranged {
                crate::feature_resolution::feint_ac_delta(d, target, invisible_denied)?
            } else {
                0
            }
            + ctx.ranged.map_or(0, |terms| terms.cover_bonus as i32)
            + self.spirit_circle_recipient_ac_delta(
                d,
                target,
                self.spirit_shaman_target_eligibility(d, "self", None).ok(),
            )?
            + stunned_ac_delta(&d.class_play, target)?
            + helpless_ac_delta(&d.class_play, target)?
            + blinded_ac_delta(&d.class_play, target)?
            + prone_ac_delta(&d.class_play, target, !is_ranged)
            + crate::necromancy::ability_delta(&d.class_play, target, "DEX")?
            + self.inspire_heroics_ac_bonus(
                d,
                target,
                if is_ranged {
                    deceptive_denied || invisible_denied
                } else {
                    deceptive_denied
                        || invisible_denied
                        || crate::feature_resolution::feint_applies(d, target)
                },
            );
        Ok(ac)
    }

    fn resolve_smite_evil(
        &self,
        d: &CharacterDraft,
        ctx: &WeaponDeliveryContext<'_>,
        prepared: &PreparedWeaponAttack,
    ) -> EngineResult<SmiteTerms> {
        let smiting = ctx.ranged.is_none()
            && d.encounter_ledger.pending_smite_target() == Some(ctx.strike.target.as_str());
        let paladin_level = d.level_in_class("Paladin");
        let effective = if smiting {
            crate::spellthief::require_supernatural_use(d, "self")?;
            if paladin_level == 0 || !crate::paladin::active(d) {
                return Err(EngineError::rule_failure(
                    "Smite Evil is no longer available",
                ));
            }
            if d.class_play
                .scene
                .resources
                .daily
                .get("paladin_smite_evil")
                .copied()
                .unwrap_or(0)
                >= (1 + paladin_level / 5).min(5)
            {
                return Err(EngineError::rule_failure("No Smite Evil uses remain"));
            }
            *d.class_play
                .scene
                .actor_evil
                .get(&ctx.strike.target)
                .ok_or_else(|| EngineError::missing_evidence("Target evil alignment is unknown"))?
        } else {
            false
        };
        let attack = if effective {
            ((*prepared
                .snap
                .stats
                .get("CHA")
                .ok_or_else(|| EngineError::missing_evidence("Charisma unavailable"))?
                - 10)
                .div_euclid(2))
            .max(0)
        } else {
            0
        };
        let damage = if effective {
            self.devoted_smite_damage_level(d)
        } else {
            0
        };
        if !smiting {
            let mark_eval = draft_active_smite_against(d, &ctx.strike.target);
            if mark_eval.active {
                return Ok(SmiteTerms {
                    smiting: false,
                    effective: true,
                    attack: mark_eval.attack_bonus,
                    damage: u32::try_from(mark_eval.damage_bonus.max(0)).unwrap_or(0),
                    bypass_dr: mark_eval.bypass_dr,
                });
            }
        }
        Ok(SmiteTerms {
            smiting,
            effective,
            attack,
            damage,
            bypass_dr: false,
        })
    }

    fn compute_ranged_weapon_focus(
        &self,
        d: &CharacterDraft,
        ctx: &WeaponDeliveryContext<'_>,
        prepared: &PreparedWeaponAttack,
    ) -> i32 {
        if ctx.ranged.is_none() {
            return 0;
        }
        let native_focus_matches = self.favored_soul_weapon_focus_levels().iter().any(|slot| {
            d.class_play
                .divine
                .favored_soul_weapon_feats
                .get(slot)
                .is_some_and(|record| {
                    record.weapon.eq_ignore_ascii_case(&ctx.eq.name)
                        || ctx
                            .eq
                            .proficiency
                            .as_ref()
                            .is_some_and(|name| name.eq_ignore_ascii_case(&record.weapon))
                })
        });
        if native_focus_matches {
            self.favored_soul_weapon_focus_bonus(d, ctx.eq, prepared.snap.base_attack_bonus)
        } else {
            prepared
                .snap
                .attack_bonuses
                .get(&format!("WEAPONPROF={}.TOHIT", ctx.eq.name))
                .copied()
                .unwrap_or_else(|| {
                    i32::from(
                        prepared
                            .snap
                            .choice_bindings
                            .get("weapon_focus")
                            .is_some_and(|choices| {
                                choices
                                    .iter()
                                    .any(|choice| choice.trim().eq_ignore_ascii_case(&ctx.eq.name))
                            })
                            && self.pack().entities.iter().any(|entity| {
                                entity.name.eq_ignore_ascii_case("Weapon Focus")
                                    && crate::effects::ability_matches_draft(self.pack(), d, entity)
                            }),
                    )
                })
        }
    }

    fn compute_base_weapon_attack_terms(
        &self,
        d: &CharacterDraft,
        ctx: &WeaponDeliveryContext<'_>,
        prepared: &PreparedWeaponAttack,
    ) -> (bool, bool, i32, i32, i32) {
        let is_ranged = ctx.ranged.is_some();
        let masterwork =
            ctx.setup.masterwork || matches!(ctx.setup.material, WeaponMaterial::Adamantine);
        let effects = self.apply_effects(d);
        let normalized = |s: &str| s.trim().to_ascii_lowercase().replace(' ', "_");
        let proficient = is_ranged
            && d.level_in_class("Ninja") > 0
            && ctx.eq.name.eq_ignore_ascii_case("Shuriken")
            || ctx.natural.is_some()
            || effects.weapon_proficiencies.contains(&normalized(
                ctx.eq.proficiency.as_deref().unwrap_or(&ctx.eq.name),
            ))
            || effects
                .weapon_proficiencies
                .contains(&normalized(&ctx.eq.name));
        let global_attack: [&str; 5] = [
            "ALL",
            "COMBAT.TOHIT",
            if is_ranged {
                "COMBAT.TOHIT.RANGED"
            } else {
                "COMBAT.TOHIT.MELEE"
            },
            "TOHIT",
            if is_ranged {
                "TOHIT.RANGED"
            } else {
                "TOHIT.MELEE"
            },
        ];
        let attack_bonus: i32 = global_attack
            .iter()
            .map(|key| prepared.snap.attack_bonuses.get(*key).copied().unwrap_or(0))
            .sum();
        let point_blank = if is_ranged
            && prepared.distance_feet <= 30
            && self.pack().entities.iter().any(|entity| {
                entity.name.eq_ignore_ascii_case("Point Blank Shot")
                    && crate::effects::ability_matches_draft(self.pack(), d, entity)
            }) {
            1
        } else {
            0
        };
        let ranged_penalty = if let Some(terms) = ctx.ranged {
            let precise = self.pack().entities.iter().any(|entity| {
                entity.name.eq_ignore_ascii_case("Precise Shot")
                    && crate::effects::ability_matches_draft(self.pack(), d, entity)
            });
            (prepared.distance_feet / terms.range_increment * 2) as i32
                + if terms.target_in_melee && !precise {
                    4
                } else {
                    0
                }
        } else {
            0
        };
        (
            masterwork,
            proficient,
            attack_bonus,
            point_blank,
            ranged_penalty,
        )
    }

    pub(super) fn compute_attack_modifiers(
        &self,
        d: &CharacterDraft,
        ctx: &WeaponDeliveryContext<'_>,
        prepared: &PreparedWeaponAttack,
    ) -> EngineResult<AttackModifiers> {
        let target = &ctx.strike.target;
        let is_ranged = ctx.ranged.is_some();
        let (invisible_attack, invisible_ac, invisible_denied) = if is_ranged {
            crate::ninja_ghost::invisible_ranged_terms(d, target)?
        } else {
            crate::ninja_ghost::invisible_melee_terms(d, target)?
        };
        let lurk_delivery = !is_ranged || self.lurk_ranged_delivery(d, target);
        if is_ranged
            && !lurk_delivery
            && crate::rogue_strike::extra_sneak_dice(&d.class_play) > 0
            && d.class_play.combat.tactics.rogue_sneak_attack.is_some()
        {
            return Err(EngineError::rule_failure("A pending Additional Sneak Attack declaration cannot be reassigned to ranged delivery without its feat/range eligibility. Clear the precision declaration or explicitly end and redeclare the augment before this attack; no attack committed"));
        }
        let deceptive_denied =
            lurk_delivery && crate::rogue_strike::lurk_deceptive_denies(d, target)?;
        let deceptive_ac = if lurk_delivery {
            crate::rogue_strike::lurk_deceptive_ac_delta(
                d,
                target,
                invisible_denied
                    || !is_ranged && crate::feature_resolution::feint_applies(d, target),
            )?
        } else {
            0
        };
        let ac = self.compute_target_ac(
            d,
            ctx,
            invisible_ac,
            invisible_denied,
            deceptive_ac,
            deceptive_denied,
        )?;
        let (masterwork, proficient, attack_bonus, point_blank, ranged_penalty) =
            self.compute_base_weapon_attack_terms(d, ctx, prepared);
        let ranged_weapon_focus = self.compute_ranged_weapon_focus(d, ctx, prepared);
        let courage =
            crate::bard::courage_bonus(d, "self").max(crate::divine_mind::basic_aura_bonus(
                d,
                "self",
                pcgen_core::magic::DivineMindAura::Attack,
            ));
        let target_attack = prepared
            .snap
            .attack_bonuses
            .get(&format!("TARGET.{target}.TOHIT.MORALE"))
            .copied()
            .unwrap_or(0)
            .max(courage);
        let target_damage = prepared
            .snap
            .attack_bonuses
            .get(&format!("TARGET.{target}.DAMAGE.MORALE"))
            .copied()
            .unwrap_or(0)
            .max(courage);
        let smite = self.resolve_smite_evil(d, ctx, prepared)?;
        let flank_delta = if !is_ranged {
            crate::swashbuckler::melee_flank_delta(d, target)?
        } else {
            0
        };
        let ascetic_bonus = if prepared.unarmed {
            self.ascetic_mage_strike_bonus(d)
        } else {
            0
        };
        let kiai_bonus = crate::samurai::kiai_bonus(d);
        let finesse_delta = if !is_ranged {
            crate::weapon_finesse::attack_delta(d, &prepared.snap, ctx.eq, ctx.natural.is_some())?
        } else {
            0
        };
        let (power_penalty, power_damage) = if !is_ranged {
            crate::object_sunder::power_attack_modifiers(
                self,
                d,
                &prepared.snap,
                ctx.eq,
                ctx.setup.two_handed
                    && !ctx.manufactured_off_hand
                    && !crate::weapon_finesse::is_two_hand_power_ineligible_equipment(ctx.eq),
                ctx.natural.is_some(),
            )
        } else {
            (0, 0)
        };
        let bonus = crate::divine_mind::justice_attack_bonus(d, "self", target)
            + finesse_delta
            + kiai_bonus
            + ascetic_bonus
            + invisible_attack
            + smite.attack
            + if is_ranged {
                prepared.snap.ranged_attack
            } else {
                prepared.snap.melee_attack
            }
            + attack_bonus
            + target_attack
            + flank_delta
            + point_blank
            + ranged_weapon_focus
            - prepared.mode_penalty
            - power_penalty
            - ranged_penalty
            + crate::native_charge::attack_bonus(d, target)
            + crate::feature_resolution::knight_code_delta(d, "self")
            + crate::paladin::mount_death_penalty(d)
            + if ctx.natural.is_none() {
                self.knight_lance_focus_bonus(d, &ctx.eq.name)
                    .max(if !is_ranged {
                        self.favored_soul_weapon_focus_bonus(
                            d,
                            ctx.eq,
                            prepared.snap.base_attack_bonus,
                        )
                    } else {
                        0
                    })
            } else {
                0
            }
            - d.class_play
                .combat
                .tactics
                .flurry
                .as_ref()
                .filter(|round| round.expires > d.class_play.scene.encounter.seconds)
                .map_or(0, |round| round.penalty)
            + crate::bard_greatness::attack_delta(&d.class_play, "self")
            - if proficient { 0 } else { 4 }
            + ctx.setup.enhancement.max(u32::from(masterwork)) as i32
            - ctx.iterative
            - effective_attack_condition_penalty(d, "self")
            - if !is_ranged {
                prone_melee_penalty(&d.class_play, "self")
            } else {
                0
            }
            + if !is_ranged {
                helpless_melee_bonus(&d.class_play, target)
            } else {
                0
            };
        // Must sample force aura availability before challenge/confusion attack recording consumes it.
        let force_aura = crate::divine_mind::force_attack_available(d, "self");

        Ok(AttackModifiers {
            ac,
            bonus,
            target_damage,
            point_blank,
            smite,
            flank_delta,
            ascetic_bonus,
            kiai_bonus,
            finesse_delta,
            power_penalty,
            power_damage,
            lurk_delivery,
            deceptive_denied,
            deceptive_ac,
            force_aura,
        })
    }

    fn handle_poisoned_natural_one(
        &self,
        d: &CharacterDraft,
        state: &mut ClassPlay,
        ctx: &WeaponDeliveryContext<'_>,
        attack_roll: u32,
        poison_reflex: Option<u32>,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        if attack_roll != 1
            || ctx.natural.is_some()
            || !state
                .combat
                .tactics
                .weapon_poisons
                .contains_key(&ctx.setup.equipment)
        {
            return Ok(());
        }
        let roll = poison_reflex
            .filter(|roll| (1..=20).contains(roll))
            .ok_or_else(|| {
                EngineError::missing_evidence(
                    "Queue the poisoned natural-1 attack's Reflex d20 before resolving this attack",
                )
            })?;
        let bonus = self.effective_save_bonus(d, "self", pcgen_core::magic::SaveKind::Reflex)?;
        let avoided = crate::feature_resolution::saving_throw_succeeds(d, "self", roll, bonus, 15);
        facts.push(format!(
            "Poisoned natural-1 attack: Reflex {roll} + {bonus} vs DC 15; self-exposure avoided {avoided}. Ninja application safety does not waive this check."
        ));
        if !avoided {
            let poison = state
                .combat
                .tactics
                .weapon_poisons
                .remove(&ctx.setup.equipment)
                .ok_or_else(|| EngineError::missing_evidence("Weapon poison unavailable"))?;
            crate::poison_use::expose(
                state,
                poison,
                "self",
                "Accidental exposure on a natural-1 poisoned weapon attack",
            );
        }
        Ok(())
    }

    pub(super) fn commit_weapon_attack_roll(
        &self,
        d: &CharacterDraft,
        ctx: &WeaponDeliveryContext<'_>,
        prepared: &PreparedWeaponAttack,
        modifiers: &AttackModifiers,
    ) -> EngineResult<AttackCommitOutcome> {
        let target = &ctx.strike.target;
        let is_ranged = ctx.ranged.is_some();
        let mut facts = vec![format!(
            "{target}: {} d20 {} + {} vs normal AC {}",
            ctx.eq.name, ctx.strike.roll, modifiers.bonus, modifiers.ac
        )];
        facts.push(format!(
            "Current Power Attack choice: melee attack -{}, eligible physical damage +{}; no separate action or repeated declaration payment.",
            modifiers.power_penalty, modifiers.power_damage
        ));
        facts.push(format!(
            "Physical damage mode: {}; conversion attack penalty -{}; Monk unarmed exception {}.",
            if prepared.nonlethal_weapon {
                "nonlethal"
            } else {
                "lethal"
            },
            prepared.mode_penalty,
            prepared.monk_unarmed
        ));
        let event = self.record_challenge_attack(d, "self", target)?;
        let mut state = event.state;
        let mut ledger = event.ledger.unwrap_or_else(|| d.encounter_ledger.clone());
        if modifiers.lurk_delivery
            && crate::rogue_strike::lurk_deceptive_active(&d.class_play, &d.encounter_ledger)
        {
            facts.push(format!(
                "Deceptive Strike on this attack: Dexterity denied {}, additional AC adjustment {}. Current sourced Uncanny Dodge/effective Rogue level applied; other denial sources are not charged twice. The next-attack activation is consumed even on a miss.",
                modifiers.deceptive_denied, modifiers.deceptive_ac
            ));
        }
        let fate_attack = if !is_ranged {
            self.consume_divine_mind_fate(
                d,
                &mut state,
                crate::mantle_fate::DivineMindFateCheck {
                    recipient: "self",
                    roll: pcgen_core::magic::FateAuraRoll::MeleeAttack,
                    subject: target,
                    die: ctx.strike.roll,
                    event: &format!("melee:{}:{target}", d.class_play.revision),
                    save: None,
                },
                &mut facts,
            )?
        } else {
            0
        };
        let bonus = modifiers.bonus + fate_attack + prepared.granted_fate;
        if prepared.granted_fate > 0 {
            facts.push(format!(
                "Fate granted ability: +{} on this attack d20 only. Focus and today's use spent before deriving attack modifiers; confirmation does not inherit this bonus. A miss still spends the use.",
                prepared.granted_fate
            ));
        }
        if !is_ranged {
            crate::feature_resolution::consume_feint(&mut state, &mut ledger, target, &mut facts);
        }
        consume_weapon_finesse_declarations(
            &mut state,
            &ctx.eq.id,
            modifiers.finesse_delta,
            &mut facts,
        );
        if ledger.take_samurai_kiai_bonus().is_some() {
            facts.push(format!(
                "Kiai Smite next attack consumed: +{} attack and damage; miss also consumes the benefit.",
                modifiers.kiai_bonus
            ));
        }
        state.combat.tactics.pending_charge_attack = None;
        let lucky = state.combat.tactics.next_lucky_attack.take();
        let attack_roll = crate::swashbuckler::lucky_attack_roll(
            d,
            &mut state,
            crate::swashbuckler::LuckyAttackRoll {
                queued: lucky.as_ref(),
                target,
                phase: LuckyAttackPhase::Attack,
                original: ctx.strike.roll,
                bonus,
                ac: modifiers.ac,
            },
            &mut facts,
        )?;
        let (mut lurk, lurk_solid_active) = snapshot_lurk_augments(
            &state,
            &ledger,
            modifiers.lurk_delivery,
            is_ranged,
            prepared.target_body,
        );
        let lurk_solid = state.psionics.lurk_solid_strike.take();
        crate::object_sunder::note_attack_roll(&mut state, &mut ledger);
        if let Some(flank) = if !is_ranged {
            state.combat.tactics.next_melee_flank.take()
        } else {
            None
        } {
            facts.push(format!(
                "Queued melee flank {} consumed; attack adjustment {}, previously included {}. This same adjustment applies to critical confirmation.",
                flank.target, modifiers.flank_delta, flank.included_bonus
            ));
        }
        state.combat.tactics.confusion_opportunity_target = None;
        if !is_ranged {
            state.combat.tactics.last_other_melee_damage = None;
        }
        facts.extend(event.facts);
        if !is_ranged {
            crate::ninja_ghost::consume_strike(&mut state, &mut facts);
        }
        if prepared.target_body != TargetBody::Object {
            crate::warlock_skill_invocations::break_walk_unseen(&mut state, &mut facts);
        }
        let queued_skirmish = state.combat.tactics.skirmish_strike.take();
        lurk.solid_damage = lurk_solid
            .as_ref()
            .filter(|_| modifiers.lurk_delivery && lurk_solid_active)
            .map_or(0, |augment| augment.damage);
        if let Some(augment) = lurk_solid {
            facts.push(format!(
                "Solid Strike's next weapon attack consumed its activation: eligible flat damage {}; originally spent {} PP. An ineligible ranged delivery, expired effect or miss grants no damage and no refund.",
                lurk.solid_damage, augment.power_points
            ));
        }
        let incorporeal_percentile = if !is_ranged {
            ledger.take_next_incorporeal_melee()
        } else {
            None
        };
        let mut queued =
            take_queued_hit_declarations(&mut state, target, modifiers.deceptive_denied);
        queued.skirmish = queued_skirmish;
        let poison_reflex = state.combat.tactics.next_poison_attack_reflex.take();
        self.handle_poisoned_natural_one(
            d,
            &mut state,
            ctx,
            attack_roll,
            poison_reflex,
            &mut facts,
        )?;
        crate::bard::break_fascination(&mut state, target, &mut facts);
        if modifiers.smite.smiting {
            queued.inquisitor_save = state.combat.tactics.devoted_inquisitor_save.take();
            *state
                .scene
                .resources
                .daily
                .entry("paladin_smite_evil".into())
                .or_default() += 1;
            ledger.set_pending_smite_target(None);
            facts.push(format!(
                "Smite Evil consumed: attack +{}, damage +{}",
                modifiers.smite.attack, modifiers.smite.damage
            ));
        }

        Ok(AttackCommitOutcome {
            state,
            ledger,
            facts,
            bonus,
            fate_attack,
            attack_roll,
            lucky,
            lurk,
            queued,
            incorporeal_percentile,
        })
    }

    pub(super) fn resolve_hit_defenses(
        &self,
        d: &CharacterDraft,
        ctx: &WeaponDeliveryContext<'_>,
        modifiers: &AttackModifiers,
        commit: &mut AttackCommitOutcome,
    ) -> EngineResult<HitResolution> {
        let target = &ctx.strike.target;
        let is_ranged = ctx.ranged.is_some();
        let attack_hit = commit.attack_roll != 1
            && (commit.attack_roll == 20
                || i64::from(commit.attack_roll) + i64::from(commit.bonus)
                    >= i64::from(modifiers.ac));
        let blind_miss = if let Some(terms) = ctx.ranged {
            let ignore_visual = modifiers.lurk_delivery
                && crate::rogue_strike::lurk_ignore_concealment_active(
                    &d.class_play,
                    &d.encounter_ledger,
                );
            let chance = ranged_concealment_with_lurk(
                self,
                d,
                target,
                terms.visual_concealment,
                terms.nonvisual_concealment,
                ignore_visual,
                &mut commit.facts,
            )?;
            attack_hit
                && chance > 0
                && terms.concealment_die.ok_or_else(|| {
                    EngineError::missing_evidence(
                        "Supply an independent ranged concealment percentile",
                    )
                })? <= chance
        } else {
            blind_melee_missed(
                self,
                d,
                &mut commit.state,
                target,
                attack_hit,
                &mut commit.facts,
            )?
        };
        let target_incorporeal = crate::spirit_form::incorporeal(&d.class_play, target);
        let ghost_strike = !is_ranged && crate::ninja_ghost::strike_active(&d.class_play);
        let ghost_touch = commit.lurk.ghost_touch
            || !is_ranged
                && ctx.natural.is_none()
                && crate::spirit_shaman::ghost_touch_weapon(d, &ctx.setup.equipment);
        let source_incorporeal = crate::spirit_form::incorporeal(&d.class_play, "self");
        let magical_weapon = ctx.setup.enhancement > 0;
        let incorporeal_miss = if attack_hit
            && !blind_miss
            && target_incorporeal
            && !source_incorporeal
            && !ghost_strike
            && !ghost_touch
            && !crate::spirit_shaman::weakened(&d.class_play, target)
        {
            if !magical_weapon {
                commit.facts.push("Incorporeal target is immune to this nonmagical physical weapon; no weapon/spell contact is delivered.".into());
                true
            } else if modifiers.force_aura {
                commit.facts.push("Force aura next-attack grant negates this hit's incorporeal 50% damage-ignore; normal concealment remains separate.".into());
                false
            } else {
                let die = if let Some(terms) = ctx.ranged {
                    terms.incorporeal_die.ok_or_else(|| {
                        EngineError::missing_evidence(
                            "Supply a separate ranged incorporeal percentile",
                        )
                    })?
                } else {
                    commit
                        .incorporeal_percentile
                        .as_ref()
                        .filter(|(t, seconds, _)| {
                            t == target && *seconds == d.class_play.scene.encounter.seconds
                        })
                        .ok_or_else(|| {
                            EngineError::missing_evidence(
                                "Queue a separate current melee incorporeal damage-ignore percentile",
                            )
                        })?
                        .2
                };
                let ignored = die <= 50;
                commit.facts.push(format!(
                    "Separate incorporeal damage-ignore percentile {die}: ignored {ignored}. Concealment and Blind-Fight are independent."
                ));
                ignored
            }
        } else {
            false
        };
        if target_incorporeal && ghost_touch {
            commit.facts.push("Source-qualified ghost touch applies to this eligible weapon attack; ordinary incorporeal weapon immunity/damage-ignore do not apply. No magic enhancement or unrelated DR bypass is added.".into());
        }
        Ok(HitResolution {
            hit: attack_hit && !blind_miss && !incorporeal_miss,
            target_incorporeal,
            ghost_strike,
        })
    }
}
