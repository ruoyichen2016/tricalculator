//! Eldritch Blast ray delivery: validation, attack/touch-AC calculation,
//! concealment/incorporeal/critical resolution, and spell-damage handoff.

use crate::mechanism_vm::{
    resolve_damage_pipeline, DamageDefenseContext, DamagePipelineReport, DamagePipelineRequest,
    DamageSplitRule, InvocationParams, MechanismVm, RawDamageComponent, RollPipelineConfig,
    SaveMitigationInput, TargetHpState, VmInvokeRequest, VmStep,
};
use crate::{
    class_play::PlayResult, CharacterDraft, CharacterSnapshot, Engine, EngineError, EngineResult,
};
use pcgen_core::abstract_values::DiceTerm;
use pcgen_core::encounter_ledger::EncounterLedger;
use pcgen_core::mechanisms::{
    ActionEconomyCost, ActorId, DamageKindTag, DamageStageHook, DamageTransformSpec, MechanismAtom,
    MechanismSpec,
};
use pcgen_core::rule_lens::DrClosureLens;
use pcgen_core::{
    class_play::*,
    warlock::{BlastEssence, EldritchBlastDelivery},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Map a Warlock Eldritch Essence to its canonical 6-stage [`DamageKindTag`].
pub const fn warlock_blast_damage_kind(essence: Option<BlastEssence>) -> DamageKindTag {
    match essence {
        Some(BlastEssence::BrimstoneBlast) => DamageKindTag::Fire,
        Some(BlastEssence::HellrimeBlast) => DamageKindTag::Cold,
        Some(BlastEssence::VitriolicBlast) => DamageKindTag::Acid,
        Some(BlastEssence::UtterdarkBlast) => DamageKindTag::Negative,
        _ => DamageKindTag::Untyped,
    }
}

/// Request to resolve a Warlock Eldritch Blast (including orthogonal *Empower* + *Maximize*
/// SLA metamagic) through the canonical 6-stage damage pipeline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WarlockBlastPipelineRequest {
    pub label: String,
    pub essence: Option<BlastEssence>,
    pub dice: DiceTerm,
    pub rolled_dice_sum: i32,
    pub empowered: bool,
    pub maximized: bool,
    pub save: Option<SaveMitigationInput>,
    #[serde(default)]
    pub vulnerabilities: BTreeSet<DamageKindTag>,
    #[serde(default)]
    pub immunities: BTreeSet<DamageKindTag>,
    #[serde(default)]
    pub absorb_pools: BTreeMap<DamageKindTag, u32>,
    #[serde(default)]
    pub energy_resistances: BTreeMap<DamageKindTag, u32>,
    #[serde(default)]
    pub splits: Vec<DamageSplitRule>,
    pub target_hp: TargetHpState,
}

/// Request to launch a resumable 4-hook roll + 6-stage damage Eldritch Blast via [`MechanismVm`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WarlockBlastVmRequest {
    pub caster: ActorId,
    pub target: ActorId,
    pub label: String,
    pub essence: Option<BlastEssence>,
    pub dice: DiceTerm,
    pub empowered: bool,
    pub maximized: bool,
    pub roll_config: RollPipelineConfig,
    pub damage_defense: DamageDefenseContext,
}

/// Resolve an Eldritch Blast damage packet through all 6 canonical damage stages
/// (`Raw [orthogonal Empower+Maximize] -> Save/Evasion -> Vulnerability ->
/// Immunity/Absorb -> DR/Energy Resist -> Split -> TempHP/Lethal`).
pub fn resolve_eldritch_blast_six_stage(
    req: &WarlockBlastPipelineRequest,
) -> EngineResult<DamagePipelineReport> {
    let kind = warlock_blast_damage_kind(req.essence);
    let pipeline_req = DamagePipelineRequest {
        components: vec![RawDamageComponent {
            label: req.label.clone(),
            dice: req.dice,
            rolled_dice_sum: req.rolled_dice_sum,
            empowered: req.empowered,
            maximized: req.maximized,
            kind,
            bypass_traits: BTreeSet::from(["magic".to_string()]),
            weapon_enhancement: 0,
            dr_closure: DrClosureLens::Dnd35Strict,
        }],
        save: req.save,
        vulnerabilities: req.vulnerabilities.clone(),
        immunities: req.immunities.clone(),
        absorb_pools: req.absorb_pools.clone(),
        dr_entries: Vec::new(),
        energy_resistances: req.energy_resistances.clone(),
        splits: req.splits.clone(),
        target_hp: req.target_hp,
    };
    resolve_damage_pipeline(&pipeline_req)
}

/// Launch a resumable Eldritch Blast through [`MechanismVm`], combining the 4-hook roll
/// pipeline (PreRollPool / ConcealmentGate / Roll / PostRollInterrupt) with orthogonal
/// *Empower + Maximize* 6-stage damage resolution.
pub fn start_eldritch_blast_vm(
    ledger: &EncounterLedger,
    req: &WarlockBlastVmRequest,
) -> EngineResult<VmStep> {
    let kind = warlock_blast_damage_kind(req.essence);
    let mut spec = MechanismSpec::new(
        "warlock_eldritch_blast",
        req.label.clone(),
        ActionEconomyCost::Standard,
    );
    spec.atoms
        .push(MechanismAtom::DamageTransform(DamageTransformSpec {
            transform_id: "eldritch_blast_raw".to_string(),
            stage: DamageStageHook::RawDice {
                term: req.dice,
                empowered: req.empowered,
                maximized: req.maximized,
                damage_kind: kind,
                bypass_traits: BTreeSet::from(["magic".to_string()]),
                weapon_enhancement: 0,
            },
        }));
    MechanismVm::start(
        ledger,
        VmInvokeRequest {
            actor: req.caster.clone(),
            spec,
            open_riders: Vec::new(),
            owned_features: BTreeSet::new(),
            flex_catalog: Vec::new(),
            params: InvocationParams {
                target: Some(req.target.clone()),
                roll_config: Some(req.roll_config.clone()),
                damage_defense: Some(req.damage_defense.clone()),
                ..InvocationParams::default()
            },
        },
    )
}

struct ValidatedBlastDelivery<'a> {
    cast: &'a CastEffect,
    observer: &'a SceneActor,
    target: &'a SceneActor,
    snapshot: CharacterSnapshot,
}

struct BlastAttackTerms {
    attack: i32,
    ac: i32,
    melee_penalty: i32,
    kiai_bonus: i32,
}

struct BlastHitState {
    current: CharacterDraft,
    facts: Vec<String>,
    kiai_bonus: i32,
    critical: bool,
}

enum BlastAttackOutcome {
    Missed(Box<PlayResult>),
    Hit(Box<BlastHitState>),
}

pub(super) fn validate_blast_delivery_inputs(
    attack_die: u32,
    concealment: u32,
    visual: u32,
    nonvisual: u32,
) -> EngineResult<()> {
    if !(1..=20).contains(&attack_die) || concealment > 50 || visual > 50 || nonvisual > 50 {
        return Err(EngineError::invalid_input(
            "Supply an attack d20 and concealment components 0-50",
        ));
    }
    Ok(())
}

impl Engine {
    pub fn deliver_eldritch_blast(
        &self,
        d: &CharacterDraft,
        r: &EldritchBlastDelivery,
    ) -> EngineResult<PlayResult> {
        self.deliver_eldritch_blast_with_concealment_components(d, r, 0, r.concealment)
    }

    /// Resolve a Warlock Eldritch Blast damage packet (supporting orthogonal Empower + Maximize)
    /// through the canonical 6-stage damage pipeline.
    pub fn resolve_eldritch_blast_six_stage(
        &self,
        req: &WarlockBlastPipelineRequest,
    ) -> EngineResult<DamagePipelineReport> {
        resolve_eldritch_blast_six_stage(req)
    }

    /// Start a resumable 4-hook roll + 6-stage damage Eldritch Blast via `MechanismVm`.
    pub fn start_eldritch_blast_vm(
        &self,
        ledger: &EncounterLedger,
        req: &WarlockBlastVmRequest,
    ) -> EngineResult<VmStep> {
        start_eldritch_blast_vm(ledger, req)
    }

    pub fn deliver_eldritch_blast_with_concealment_components(
        &self,
        d: &CharacterDraft,
        r: &EldritchBlastDelivery,
        visual: u32,
        nonvisual: u32,
    ) -> EngineResult<PlayResult> {
        let validated = self.validate_blast_delivery(d, r, visual, nonvisual)?;
        let terms = self.compute_blast_attack_and_ac(d, r, validated.cast, &validated.snapshot)?;
        let mut hit =
            match self.resolve_blast_attack_roll(d, r, validated.cast, terms, visual, nonvisual)? {
                BlastAttackOutcome::Missed(result) => return Ok(*result),
                BlastAttackOutcome::Hit(hit) => *hit,
            };

        hit.current
            .class_play
            .scene
            .cast_effects
            .get_mut(&r.casting)
            .ok_or_else(|| EngineError::rule_failure("Blast event unavailable"))?
            .bound_target = Some(r.defense.target.clone());
        crate::samurai::attach_kiai_damage(&mut hit.current.class_play, &r.casting, hit.kiai_bonus);

        let mut result =
            self.resolve_delivered_spell(&hit.current, &r.casting, &r.defense, hit.critical)?;
        crate::swashbuckler::spell_critical_abilities(
            d,
            &mut result.state,
            &r.casting,
            &r.defense.target,
            hit.critical,
            &mut hit.facts,
        )?;

        self.apply_blast_essence(
            &super::essences::BlastEssenceContext {
                draft: d,
                current: &hit.current,
                delivery: r,
                cast: validated.cast,
                observer: validated.observer,
                target: validated.target,
            },
            &mut result.state,
            &mut hit.facts,
        )?;

        result
            .state
            .scene
            .cast_effects
            .get_mut(&r.casting)
            .ok_or_else(|| EngineError::rule_failure("Blast event unavailable"))?
            .ended = true;
        hit.facts.extend(result.facts);
        result.facts = hit.facts;
        Ok(result)
    }

    fn validate_blast_delivery<'a>(
        &self,
        d: &'a CharacterDraft,
        r: &EldritchBlastDelivery,
        visual: u32,
        nonvisual: u32,
    ) -> EngineResult<ValidatedBlastDelivery<'a>> {
        crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_attention(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_confused_spell_target(d, &r.defense.target)
            .map_err(EngineError::from_legacy)?;
        let cast = d
            .class_play
            .scene
            .cast_effects
            .get(&r.casting)
            .ok_or_else(|| EngineError::invalid_input("Unknown blast activation"))?;
        if cast.ended
            || cast.spell != "Eldritch Blast"
            || !cast.native_ranged_attack_required
            || cast.source_class.as_deref() != Some("Warlock")
            || d.class_play
                .combat
                .tactics
                .pending_eldritch_blasts
                .get(&r.casting)
                != Some(&d.class_play.scene.encounter.seconds)
        {
            return Err(EngineError::rule_failure(
                "Deliver an unresolved native blast in its activation second; a blast cannot be stored for a later round",
            ));
        }
        validate_blast_delivery_inputs(r.attack_die, r.concealment, visual, nonvisual)?;
        let observer = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        let target = d
            .class_play
            .scene
            .actors
            .get(&r.defense.target)
            .ok_or_else(|| EngineError::missing_evidence("Register blast target"))?;
        if r.defense.target == "self"
            || target.dead
            || observer.dead
            || observer.unconscious
            || crate::bard::fascinated(d, "self")
            || ["paralyzed", "panicked"]
                .iter()
                .any(|condition| crate::combat::condition(&d.class_play, "self", condition))
        {
            return Err(EngineError::rule_failure(
                "Require a capable conscious attacker and another valid target",
            ));
        }
        if target.body == TargetBody::Object {
            return Err(EngineError::not_implemented(
                "Blast object half-damage and object HP delivery are not yet supported",
            ));
        }
        let range = cast
            .native_blast
            .as_ref()
            .map(|blast| blast.range_feet)
            .unwrap_or(60);
        if crate::targeting::distance(observer, target) > range
            || !matches!(target.path, TargetPath::Clear | TargetPath::Obscured)
        {
            return Err(EngineError::rule_failure(format!(
                "The ray requires an accessible target within its frozen {range}-foot range"
            )));
        }
        crate::monk_actions::require_same_plane(&d.class_play, "self", &r.defense.target)
            .map_err(EngineError::from_legacy)?;
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::missing_evidence(
                snapshot.diagnostics.join("; "),
            ));
        }
        Ok(ValidatedBlastDelivery {
            cast,
            observer,
            target,
            snapshot,
        })
    }

    fn compute_blast_attack_and_ac(
        &self,
        d: &CharacterDraft,
        r: &EldritchBlastDelivery,
        cast: &CastEffect,
        snapshot: &CharacterSnapshot,
    ) -> EngineResult<BlastAttackTerms> {
        let (invisible_attack, invisible_ac, _) =
            crate::ninja_ghost::invisible_ranged_terms(d, &r.defense.target)
                .map_err(EngineError::from_legacy)?;
        let precise = self.pack().entities.iter().any(|entity| {
            entity.name.eq_ignore_ascii_case("Precise Shot")
                && crate::effects::ability_matches_draft(self.pack(), d, entity)
        });
        let melee_penalty = if r.target_in_melee && !precise { 4 } else { 0 };
        let kiai_bonus = crate::samurai::kiai_bonus(d);
        let attack = crate::divine_mind::justice_attack_bonus(d, "self", &r.defense.target)
            + kiai_bonus
            + snapshot.ranged_attack
            + snapshot.attack_bonuses.get("ALL").copied().unwrap_or(0)
            + crate::paladin::mount_death_penalty(d)
            + snapshot.attack_bonuses.get("TOHIT").copied().unwrap_or(0)
            + snapshot
                .attack_bonuses
                .get("TOHIT.RANGED")
                .copied()
                .unwrap_or(0)
            + invisible_attack
            - melee_penalty
            + crate::feature_resolution::knight_code_delta(d, "self")
            + crate::bard_greatness::attack_delta(&d.class_play, "self")
            - crate::combat::attack_condition_penalty(&d.class_play, "self");
        let ac = d
            .class_play
            .scene
            .encounter
            .combat
            .get(&r.defense.target)
            .ok_or_else(|| EngineError::missing_evidence("Record target touch AC"))?
            .touch_ac
            - crate::dark_companion::penalty(d, &r.defense.target)
            + self
                .spirit_circle_recipient_ac_delta(d, &r.defense.target, cast.caster_spirit)
                .map_err(EngineError::from_legacy)?
            + invisible_ac
            + crate::combat::stunned_ac_delta(&d.class_play, &r.defense.target)
                .map_err(EngineError::from_legacy)?
            + crate::combat::helpless_ac_delta(&d.class_play, &r.defense.target)
                .map_err(EngineError::from_legacy)?
            + crate::combat::blinded_ac_delta(&d.class_play, &r.defense.target)
                .map_err(EngineError::from_legacy)?
            + crate::combat::prone_ac_delta(&d.class_play, &r.defense.target, false)
            + crate::necromancy::ability_delta(&d.class_play, &r.defense.target, "DEX")
                .map_err(EngineError::from_legacy)?;
        Ok(BlastAttackTerms {
            attack,
            ac,
            melee_penalty,
            kiai_bonus,
        })
    }

    fn resolve_blast_attack_roll(
        &self,
        d: &CharacterDraft,
        r: &EldritchBlastDelivery,
        cast: &CastEffect,
        terms: BlastAttackTerms,
        visual: u32,
        nonvisual: u32,
    ) -> EngineResult<BlastAttackOutcome> {
        let mut current = d.clone();
        let mut facts = Vec::new();
        crate::samurai::consume_kiai(&mut current.class_play, terms.kiai_bonus, &mut facts);
        let lucky = current.class_play.combat.tactics.next_lucky_attack.take();
        let attack_die = crate::swashbuckler::lucky_attack_roll(
            d,
            &mut current.class_play,
            crate::swashbuckler::LuckyAttackRoll {
                queued: lucky.as_ref(),
                target: &r.defense.target,
                phase: pcgen_core::tactics::LuckyAttackPhase::Attack,
                original: r.attack_die,
                bonus: terms.attack,
                ac: terms.ac,
            },
            &mut facts,
        )?;
        crate::object_sunder::note_attack_roll(&mut current.class_play);
        let hit = attack_die == 20
            || attack_die != 1
                && i64::from(attack_die) + i64::from(terms.attack) >= i64::from(terms.ac);
        let concealment = crate::combat::ranged_concealment(
            self,
            d,
            &r.defense.target,
            visual,
            nonvisual,
            &mut facts,
        )
        .map_err(EngineError::from_legacy)?;
        let concealed = if hit && concealment > 0 {
            r.concealment_die
                .filter(|die| (1..=100).contains(die))
                .ok_or_else(|| {
                    EngineError::invalid_input("Supply the ray concealment percentile")
                })?
                <= concealment
        } else {
            false
        };
        let target_incorporeal = crate::spirit_form::incorporeal(&d.class_play, &r.defense.target);
        let source_incorporeal = crate::spirit_form::incorporeal(&d.class_play, "self");
        let incorporeal_ignored = if hit
            && !concealed
            && !crate::divine_mind::force_attack_available(d, "self")
            && crate::spirit_shaman::incorporeal_damage_ignore_active(
                &d.class_play,
                &r.defense.target,
            )
            && !source_incorporeal
            && cast.damage_kind != Some(pcgen_core::combat::DamageKind::NegativeEnergy)
        {
            r.incorporeal_die
                .filter(|die| (1..=100).contains(die))
                .ok_or_else(|| {
                    EngineError::invalid_input(
                        "Supply a separate incorporeal damage-ignore percentile; the unmodified blast is not a force effect",
                    )
                })?
                <= 50
        } else {
            false
        };
        let critical = if hit
            && !concealed
            && !incorporeal_ignored
            && !target_incorporeal
            && attack_die == 20
            && !crate::combat::immune(&d.class_play, &r.defense.target, BodyImmunity::CriticalHits)
        {
            resolve_blast_critical(
                d,
                &mut current.class_play,
                lucky.as_ref(),
                r,
                terms.attack,
                terms.ac,
                &mut facts,
            )?
        } else {
            false
        };
        facts.push(format!(
            "Eldritch Blast {}: d20 {attack_die} + {} vs touch AC {}; hit {hit}, concealment miss {concealed}, critical {critical}. In-melee penalty {}; Blind-Fight does not negate ranged invisibility advantages.",
            r.casting, terms.attack, terms.ac, terms.melee_penalty
        ));
        if target_incorporeal {
            facts.push(format!(
                "Incorporeal target: source incorporeal {source_incorporeal}, separate 50% damage-ignore result {incorporeal_ignored}. The unmodified blast is magical untyped damage, not force; incorporeality independently prevents critical hits."
            ));
        }
        if target_incorporeal && crate::spirit_shaman::weakened(&d.class_play, &r.defense.target) {
            facts.push(
                "Weaken Spirits removes the incorporeal damage-ignore roll for this blast; subtype, touch AC, critical-hit and precision immunities are retained."
                    .into(),
            );
        }
        current
            .class_play
            .combat
            .tactics
            .pending_eldritch_blasts
            .remove(&r.casting);
        crate::combat::note_confusion_attack(d, &mut current.class_play, "self", &r.defense.target);
        crate::warlock_skill_invocations::break_walk_unseen(&mut current.class_play, &mut facts);

        if !hit || concealed || incorporeal_ignored {
            return Ok(BlastAttackOutcome::Missed(Box::new(record_blast_miss(
                current,
                &r.casting,
                &r.defense.target,
                incorporeal_ignored,
                facts,
            )?)));
        }
        Ok(BlastAttackOutcome::Hit(Box::new(BlastHitState {
            current,
            facts,
            kiai_bonus: terms.kiai_bonus,
            critical,
        })))
    }
}

fn resolve_blast_critical(
    d: &CharacterDraft,
    state: &mut ClassPlay,
    lucky: Option<&pcgen_core::tactics::NativeLuckyAttack>,
    r: &EldritchBlastDelivery,
    attack: i32,
    ac: i32,
    facts: &mut Vec<String>,
) -> EngineResult<bool> {
    let die = r
        .confirmation
        .filter(|die| (1..=20).contains(die))
        .ok_or_else(|| EngineError::invalid_input("Supply the ray critical confirmation d20"))?;
    let confirmation_bonus =
        attack + crate::divine_mind::critical_confirmation_bonus(d, "self", facts);
    let die = crate::swashbuckler::lucky_attack_roll(
        d,
        state,
        crate::swashbuckler::LuckyAttackRoll {
            queued: lucky,
            target: &r.defense.target,
            phase: pcgen_core::tactics::LuckyAttackPhase::Confirmation,
            original: die,
            bonus: confirmation_bonus,
            ac,
        },
        facts,
    )?;
    Ok(die == 20 || die != 1 && i64::from(die) + i64::from(confirmation_bonus) >= i64::from(ac))
}

fn record_blast_miss(
    mut current: CharacterDraft,
    casting: &str,
    target: &str,
    incorporeal_ignored: bool,
    facts: Vec<String>,
) -> EngineResult<PlayResult> {
    let event = current
        .class_play
        .scene
        .cast_effects
        .get_mut(casting)
        .ok_or_else(|| EngineError::rule_failure("Blast event unavailable"))?;
    event.ended = true;
    event.resolved.insert(
        format!("0:{target}"),
        DefenseOutcome {
            resisted: false,
            saved: None,
            damage: Some(0),
            effect: (if incorporeal_ignored {
                "incorporeal"
            } else {
                "missed"
            })
            .into(),
            facts: facts.clone(),
        },
    );
    crate::primitives::sla::finish_checked(current.class_play, false, facts)
}
