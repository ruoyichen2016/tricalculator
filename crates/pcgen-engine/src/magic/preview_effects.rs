use super::preview::{CastPreviewOptions, CastResolution};
use super::preview_metamagic::{SlotPayment, TransformedCast};
use super::preview_validation::{CastAccessContext, CasterStatsContext};
use super::{resolve_arcane_failure_percent, ArcaneFailureInput};
use crate::{CharacterDraft, ClassLevelSummary, Engine, EngineError, EngineResult};
use pcgen_core::magic::{CastRequest, FeatureResolution, SpellCastingTime, SpellRange, SpellRule};
use pcgen_core::CastingType;
use std::collections::BTreeMap;

pub(super) struct TapestryAndTargetingOutcome {
    pub(super) warmage_edge: Option<i32>,
    pub(super) arcane_failure_percent: Option<u32>,
    pub(super) material_cost_gp: Option<u32>,
    pub(super) xp_cost: Option<u32>,
    pub(super) range: SpellRange,
    pub(super) range_feet: Option<u32>,
    pub(super) capacity: Option<u32>,
    pub(super) damage: Option<crate::class_actions::DamageResolution>,
}

pub(super) struct ActionAndCloakedOutcome {
    pub(super) cloaked: bool,
    pub(super) cloaked_targets: BTreeMap<String, String>,
    pub(super) own_level: u32,
    pub(super) cloaked_dc: i32,
    pub(super) spontaneous_delay: bool,
    pub(super) feature_costs: BTreeMap<String, u32>,
    pub(super) action_cost: Option<pcgen_core::actions::ActionCost>,
    pub(super) immediate_action: bool,
}

pub(super) struct CastAssemblyInputs<'a> {
    pub(super) ctx: &'a CastAccessContext<'a>,
    pub(super) stats: &'a CasterStatsContext,
    pub(super) transformed: &'a TransformedCast,
    pub(super) payment: &'a SlotPayment,
    pub(super) targeting: TapestryAndTargetingOutcome,
    pub(super) action: ActionAndCloakedOutcome,
    pub(super) action_override: Option<pcgen_core::actions::ActionCost>,
}

impl Engine {
    pub(super) fn resolve_tapestry_and_targeting(
        &self,
        draft: &CharacterDraft,
        request: &CastRequest,
        ctx: &CastAccessContext<'_>,
        stats: &CasterStatsContext,
        transformed: &TransformedCast,
        levels: &[ClassLevelSummary],
    ) -> EngineResult<TapestryAndTargetingOutcome> {
        let track_magic = self.class_magic(&ctx.class.id);
        let warmage_edge = match (
            track_magic.and_then(|m| m.edge_ability.as_ref()),
            ctx.spell.profile.hit_point_damage,
        ) {
            (Some(key), Some(true)) => Some(
                crate::warmage::edge(self, draft, &stats.snapshot, &ctx.class.id, key)
                    .map_err(EngineError::from_legacy)?,
            ),
            (Some(_), None) => None,
            _ => Some(0),
        };
        let arcane_failure_percent = resolve_arcane_failure_percent(
            self.pack(),
            draft,
            ArcaneFailureInput {
                equipment: &stats.snapshot.equipment,
                class_id: &ctx.class.id,
                track_magic,
                levels,
                spell: ctx.spell,
                power: ctx.access.power,
                applied: &transformed.applied,
                explicit_armor: request.armor.as_ref(),
            },
        )?;
        let mut material_cost_gp = ctx.spell.profile.material_cost_gp;
        let mut xp_cost = ctx.spell.profile.xp_cost;
        let mut capacity = None;
        let mut range = transformed.range;
        if request.quiescent && !request.tapestry {
            return Err(EngineError::rule_failure(
                "Quiescent weaving requires an eldritch tapestry",
            ));
        }
        if request.tapestry {
            let targets = request.tapestry_targets.as_ref().ok_or_else(|| {
                EngineError::missing_evidence("Tapestry target conditions must be supplied")
            })?;
            let count = u32::try_from(targets.recipients.len())
                .map_err(|_| EngineError::overflow("Too many targets"))?;
            if count == 0 {
                return Err(EngineError::invalid_input(
                    "Select at least one tapestry target",
                ));
            }
            material_cost_gp = Some(
                ctx.spell
                    .profile
                    .material_cost_gp
                    .ok_or_else(|| {
                        EngineError::missing_evidence(
                            "Material cost data unavailable for tapestry spell",
                        )
                    })?
                    .checked_mul(count)
                    .ok_or_else(|| EngineError::overflow("Material cost overflow"))?,
            );
            xp_cost = Some(
                ctx.spell
                    .profile
                    .xp_cost
                    .ok_or_else(|| {
                        EngineError::missing_evidence("XP cost data unavailable for tapestry spell")
                    })?
                    .checked_mul(count)
                    .ok_or_else(|| EngineError::overflow("XP cost overflow"))?,
            );
            let (level, magic) = levels
                .iter()
                .find_map(|l| {
                    self.class_magic(&l.class_id)
                        .filter(|m| m.tapestry_from_level.is_some_and(|n| l.level >= n))
                        .map(|m| (l.level, m))
                })
                .ok_or_else(|| EngineError::rule_failure("Eldritch tapestry is not acquired"))?;
            if transformed.effective > level as i32
                || ctx.spell.profile.harmless_or_willing != Some(true)
                || ctx.spell.profile.targets_creatures != Some(true)
                || matches!(range, SpellRange::Personal | SpellRange::Unknown)
            {
                return Err(EngineError::rule_failure(
                    "Tapestry requires a verified harmless/willing creature spell, nonpersonal range, and effective level within War Weaver level",
                ));
            }
            if magic.enlarged_tapestry_level.is_some_and(|n| level >= n) {
                range = match range {
                    SpellRange::Touch => SpellRange::Close,
                    SpellRange::Close => SpellRange::Medium,
                    SpellRange::Medium => SpellRange::Long,
                    r => r,
                };
            }
            if request.quiescent {
                let limit = level.saturating_sub(1);
                if request.stored_spells >= limit {
                    return Err(EngineError::rule_failure(
                        "Quiescent weaving storage is full or not acquired",
                    ));
                }
                capacity = Some(limit);
            }
        }
        let damage = ctx
            .spell
            .profile
            .damage
            .as_ref()
            .map(|p| {
                let edge = warmage_edge.ok_or_else(|| {
                    EngineError::missing_evidence("Warmage Edge applicability unavailable")
                })?;
                crate::class_actions::damage_range(
                    p,
                    transformed.caster_level,
                    edge,
                    &transformed.applied,
                )
                .map_err(EngineError::from_legacy)
            })
            .transpose()?;
        let range_feet = crate::targeting::range_feet(
            range,
            transformed.caster_level,
            transformed.range_multiplier,
            ctx.spell.profile.fixed_range_feet,
        )?;
        if request.tapestry {
            let recipients = request
                .tapestry_targets
                .as_ref()
                .ok_or_else(|| EngineError::missing_evidence("Missing recipients"))?;
            let resolved = self
                .tapestry_targets(
                    draft,
                    &ctx.spell.name,
                    recipients,
                    range,
                    range_feet,
                    request.quiescent,
                )
                .map_err(EngineError::from_legacy)?;
            if !resolved.rejected.is_empty() {
                return Err(EngineError::rule_failure(resolved.rejected.join("; ")));
            }
        }
        Ok(TapestryAndTargetingOutcome {
            warmage_edge,
            arcane_failure_percent,
            material_cost_gp,
            xp_cost,
            range,
            range_feet,
            capacity,
            damage,
        })
    }

    pub(super) fn resolve_cloaked_and_action_economy(
        &self,
        draft: &CharacterDraft,
        request: &CastRequest,
        ctx: &CastAccessContext<'_>,
        stats: &CasterStatsContext,
        transformed: &TransformedCast,
        options: CastPreviewOptions<'_>,
    ) -> EngineResult<ActionAndCloakedOutcome> {
        let CastPreviewOptions {
            immediate_override,
            action_override,
            domain_payment,
            ..
        } = options;
        let supports_cloaked = self
            .class_magic(&ctx.class.id)
            .is_some_and(|magic| magic.cloaked_casting);
        let mut cloaked_targets = request.cloaked_target_sources.clone();
        if cloaked_targets.len() > 100 || (!supports_cloaked && !cloaked_targets.is_empty()) {
            return Err(EngineError::invalid_input(
                "Cloaked Casting target evidence requires the acquired class feature and at most 100 affected foes",
            ));
        }
        for (target, source) in &cloaked_targets {
            let actor = draft.class_play.scene.actors.get(target).ok_or_else(|| {
                EngineError::missing_evidence("Register each Cloaked Casting affected foe")
            })?;
            if target == "self"
                || actor.allied
                || actor.dead
                || source.trim().is_empty()
                || source.len() > 1000
            {
                return Err(EngineError::invalid_input(
                    "Each Cloaked Casting recipient needs a surviving nonallied foe and bounded actual target/denial source",
                ));
            }
        }
        if supports_cloaked {
            if let Some(target) = &request.target {
                if request.target_denied_dex
                    || crate::feature_resolution::spell_feint_applies(draft, target)
                {
                    let actor = draft.class_play.scene.actors.get(target).ok_or_else(|| {
                        EngineError::missing_evidence(
                            "Register the qualifying Cloaked Casting target",
                        )
                    })?;
                    if target == "self" || actor.allied || actor.dead {
                        return Err(EngineError::rule_failure(
                            "Cloaked Casting requires a qualifying affected foe",
                        ));
                    }
                    cloaked_targets.entry(target.clone()).or_insert_with(|| {
                        if request.target_denied_dex {
                            "Explicit actual primary-target Dexterity denial".into()
                        } else {
                            "Current native Surprise Casting feint".into()
                        }
                    });
                }
            }
        }
        let cloaked = supports_cloaked
            && (!cloaked_targets.is_empty()
                || (request.target.is_none() && request.target_denied_dex));
        let own_level = draft.level_in_class(&ctx.class.id);
        let cloaked_dc = if cloaked && own_level >= 2 {
            if own_level >= 14 {
                2
            } else {
                1
            }
        } else {
            0
        };
        let spontaneous_delay = (ctx.class.casting_type == CastingType::Spontaneous
            || domain_payment.is_some())
            && ctx.spirit_retrieved.is_none()
            && (transformed.heightening > 0
                || transformed.applied.iter().any(|r| {
                    Some(*r) != request.divine_metamagic
                        && Some(*r) != request.instant_metamagic
                        && (!request.sudden.contains(r)
                            || domain_payment
                                .is_some_and(|payment| payment.sudden_no_delay == Some(false)))
                }));
        let feature_costs = self.resolve_quick_cast_costs(
            draft,
            request,
            ctx,
            stats,
            action_override,
            spontaneous_delay,
        )?;
        let (action_cost, immediate_action) = validate_cast_action_economy(
            draft,
            request,
            ctx,
            &transformed.applied,
            spontaneous_delay,
            immediate_override,
            action_override,
        )?;
        Ok(ActionAndCloakedOutcome {
            cloaked,
            cloaked_targets,
            own_level,
            cloaked_dc,
            spontaneous_delay,
            feature_costs,
            action_cost,
            immediate_action,
        })
    }

    fn resolve_quick_cast_costs(
        &self,
        draft: &CharacterDraft,
        request: &CastRequest,
        ctx: &CastAccessContext<'_>,
        stats: &CasterStatsContext,
        action_override: Option<pcgen_core::actions::ActionCost>,
        spontaneous_delay: bool,
    ) -> EngineResult<BTreeMap<String, u32>> {
        let mut feature_costs = BTreeMap::new();
        if request.quick_cast && action_override.is_some() {
            return Err(EngineError::rule_failure(
                "Quick Cast cannot be charged while another native class action overrides its swift casting action",
            ));
        }
        if request.quick_cast {
            let quick = crate::class_features::resolve_feature_values(
                self.pack(),
                draft,
                &stats.snapshot.stats,
            )
            .map_err(EngineError::from_legacy)?
            .into_iter()
            .find(|f| {
                f.class_id.eq_ignore_ascii_case("Duskblade")
                    && f.resolution == Some(FeatureResolution::QuickCast)
            })
            .ok_or_else(|| EngineError::rule_failure("Duskblade Quick Cast is not acquired"))?;
            let key = format!("{}: {}", quick.class_id, quick.name);
            let capacity = quick
                .daily_uses
                .ok_or_else(|| EngineError::missing_evidence("Quick Cast allowance unavailable"))?;
            if draft
                .class_play
                .scene
                .resources
                .daily
                .get(&key)
                .copied()
                .unwrap_or(0)
                >= capacity
            {
                return Err(EngineError::rule_failure("No Quick Cast uses remain"));
            }
            if !matches!(
                ctx.spell.profile.casting_time,
                Some(
                    SpellCastingTime::Standard
                        | SpellCastingTime::Swift
                        | SpellCastingTime::Immediate
                )
            ) {
                return Err(EngineError::rule_failure(
                    "Quick Cast requires a known casting time of one standard action or less",
                ));
            }
            if spontaneous_delay {
                return Err(EngineError::rule_failure(
                    "Quick Cast cannot shorten spontaneous metamagic that increases the casting time",
                ));
            }
            feature_costs.insert(key, 1);
        }
        Ok(feature_costs)
    }

    pub(super) fn assemble_cast_resolution(
        &self,
        draft: &CharacterDraft,
        request: &CastRequest,
        inputs: CastAssemblyInputs<'_>,
    ) -> CastResolution {
        let CastAssemblyInputs {
            ctx,
            stats,
            transformed,
            payment,
            targeting,
            action,
            action_override,
        } = inputs;
        let cloaked_casting = if action.cloaked {
            Some(pcgen_core::class_play::CloakedCastingTarget {
                target: action
                    .cloaked_targets
                    .keys()
                    .next()
                    .cloned()
                    .unwrap_or_else(|| "foe".into()),
                targets: action.cloaked_targets.clone(),
                class_level: action.own_level,
                penetration_bonus: if action.own_level >= 8 { 2 } else { 0 },
                bypass_sr: action.own_level >= 20,
            })
        } else {
            None
        };
        let casting_time_note = if let Some(cost) = action_override {
            format!(
                "Native combined class action ({cost:?}); casting and its associated attacks share this expenditure"
            )
        } else if request.quick_cast {
            "Swift action (Quick Cast)".into()
        } else if transformed.applied.contains(&SpellRule::Quicken) {
            "Swift action (Quicken Spell)".into()
        } else if action.spontaneous_delay {
            "Spontaneous metamagic: standard-action spells become full-round; longer spells add a full-round action".into()
        } else {
            "Use the spell's normal casting time".into()
        };
        CastResolution {
            cloaked_casting,
            immediate_action: action.immediate_action,
            action_cost: action.action_cost,
            feature_costs: action.feature_costs,
            penetration_bonus: if action.cloaked && action.own_level >= 8 {
                2
            } else {
                0
            },
            bypass_sr: action.cloaked && action.own_level >= 20,
            damage: targeting.damage,
            area_multiplier: if request.metamagic.contains(&SpellRule::Widen) {
                2
            } else {
                1
            },
            instant_uses_remaining: crate::class_features::instant_uses(self.pack(), draft)
                .saturating_sub(
                    request
                        .instant_spent
                        .saturating_add(u32::from(request.instant_metamagic.is_some())),
                ),
            warmage_edge: targeting.warmage_edge,
            arcane_failure_percent: targeting.arcane_failure_percent,
            material_cost_gp: targeting.material_cost_gp,
            xp_cost: targeting.xp_cost,
            effect_timing: if request.quiescent {
                "Dormant until release; duration starts on release. A move action releases every stored spell in casting order; targets must be legal and in range at release."
            } else {
                "Effect starts when casting completes"
            }
            .into(),
            applied_metamagic: transformed.applied.clone(),
            spell: ctx.spell.name.clone(),
            class_id: ctx.class.id.clone(),
            power: ctx.access.power,
            base_level: ctx.access.level,
            effective_level: transformed.effective,
            required_slot_level: transformed.slot,
            paid_slot_level: payment.paid_slot_level,
            paid_slots: payment.paid_slots,
            caster_level: transformed.caster_level,
            save_dc: 10
                + transformed.effective
                + stats.dc_modifier
                + action.cloaked_dc
                + crate::item_casting::dc_bonus(
                    &ctx.state,
                    &ctx.spell.school,
                    &ctx.spell.name,
                    &ctx.class.id,
                ),
            turning_cost: transformed.turning_cost,
            turning_remaining: transformed.turning_total
                - request.turning_spent
                - transformed.turning_cost,
            duration: transformed.duration.clone(),
            range: targeting.range,
            range_multiplier: transformed.range_multiplier,
            range_feet: targeting.range_feet,
            tapestry: request.tapestry,
            quiescent_capacity: targeting.capacity,
            adjudications: if request.earth && request.versatile {
                vec![
                    "Earth Spell uses the replaced higher-level slot; qualifying by this cast is conditional on that interpretation".into(),
                ]
            } else {
                Vec::new()
            },
            casting_time_note,
        }
    }
}

fn validate_cast_action_economy(
    draft: &CharacterDraft,
    request: &CastRequest,
    ctx: &CastAccessContext<'_>,
    applied: &[SpellRule],
    spontaneous_delay: bool,
    immediate_override: bool,
    action_override: Option<pcgen_core::actions::ActionCost>,
) -> EngineResult<(Option<pcgen_core::actions::ActionCost>, bool)> {
    let action_cost = if action_override.is_some() {
        action_override
    } else if request.quick_cast || applied.contains(&SpellRule::Quicken) {
        Some(pcgen_core::actions::ActionCost::Swift)
    } else {
        match ctx.spell.profile.casting_time {
            Some(SpellCastingTime::Standard) if spontaneous_delay => {
                Some(pcgen_core::actions::ActionCost::FullRound)
            }
            Some(SpellCastingTime::Standard) => Some(pcgen_core::actions::ActionCost::Standard),
            Some(SpellCastingTime::FullRound) if !spontaneous_delay => {
                Some(pcgen_core::actions::ActionCost::FullRound)
            }
            Some(SpellCastingTime::Swift) if !spontaneous_delay => {
                Some(pcgen_core::actions::ActionCost::Swift)
            }
            _ => None,
        }
    };
    let immediate_action = action_override.is_none()
        && (immediate_override
            || !request.quick_cast
                && !applied.contains(&SpellRule::Quicken)
                && !spontaneous_delay
                && matches!(
                    ctx.spell.profile.casting_time,
                    Some(SpellCastingTime::Immediate)
                ));
    if crate::concentration::grappled(&draft.class_play)
        && !immediate_action
        && !matches!(
            action_cost,
            Some(
                pcgen_core::actions::ActionCost::Standard
                    | pcgen_core::actions::ActionCost::Move
                    | pcgen_core::actions::ActionCost::Swift
            )
        )
    {
        return Err(EngineError::rule_failure(
            "Grapple casting cannot take longer than one standard action, including spontaneous metamagic increases",
        ));
    }
    if !immediate_action && action_cost != Some(pcgen_core::actions::ActionCost::Swift) {
        crate::native_charge::require_ordinary_action(draft).map_err(EngineError::rule_failure)?;
    }
    if immediate_action
        || draft.class_play.combat.tactics.reactive_actions.is_some()
            && action_cost == Some(pcgen_core::actions::ActionCost::Swift)
    {
        let mut check = draft.class_play.clone();
        if immediate_action {
            crate::reactive_actions::spend_immediate(&mut check)
                .map_err(EngineError::rule_failure)?;
        } else {
            crate::reactive_actions::spend_swift(&mut check).map_err(EngineError::rule_failure)?;
        }
    }
    if !immediate_action {
        let mut check = draft.class_play.clone();
        match action_cost {
            Some(pcgen_core::actions::ActionCost::Standard) => {
                crate::reactive_actions::spend_standard_action(&mut check)
                    .map_err(EngineError::rule_failure)?;
            }
            Some(pcgen_core::actions::ActionCost::FullRound) => {
                crate::reactive_actions::spend_full_round_action(&mut check)
                    .map_err(EngineError::rule_failure)?;
            }
            _ => {}
        }
    }
    Ok((action_cost, immediate_action))
}
