//! One metamagic transformation path for casting and supernatural applications,
//! including the two-floor metamagic cost law and orthogonal `Empower + Maximize`
//! evaluation over `DiceTerm { count, sides, flat_attached }`.

#[path = "metamagic_ledger.rs"]
pub mod ledger;

use crate::{CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::abstract_values::{DiceTerm, MetamagicAdjustment, TwoFloorMetamagic};
use pcgen_core::magic::*;
use pcgen_core::{CompiledRulePack, SpellDefinition};
use serde::{Deserialize, Serialize};

pub(crate) fn cost(pack: &CompiledRulePack, rule: SpellRule) -> EngineResult<MetamagicCost> {
    pack.entities
        .iter()
        .find(|e| e.metadata.spell_rule == Some(rule))
        .and_then(|e| e.metadata.metamagic_cost)
        .ok_or_else(|| {
            EngineError::rule_data(format!("Metamagic cost is unavailable for {rule:?}"))
        })
}

pub(crate) struct MetamagicState<'a> {
    pub(crate) effective: &'a mut i32,
    pub(crate) duration: &'a mut Option<String>,
    pub(crate) range: SpellRange,
    pub(crate) multiplier: &'a mut u32,
}

/// Applies one feat in declared order. Unknown eligibility never becomes true.
pub(crate) fn transform(
    pack: &CompiledRulePack,
    spell: &SpellDefinition,
    rule: SpellRule,
    inside: bool,
    state: MetamagicState<'_>,
) -> EngineResult<u32> {
    let MetamagicState {
        effective,
        duration,
        range,
        multiplier,
    } = state;
    let cost = cost(pack, rule)?.slot_increase;
    match rule {
        SpellRule::Sanctum => *effective += if inside { 1 } else { -1 },
        SpellRule::Persistent => {
            if !matches!(range, SpellRange::Personal | SpellRange::Fixed)
                || spell.profile.instantaneous != Some(false)
                || spell.profile.discharged != Some(false)
            {
                return Err(EngineError::rule_failure(
                    "Persistent Spell requires verified personal/fixed range and a noninstantaneous, nondischarged effect",
                ));
            }
            *duration = Some("24 hours".into());
        }
        SpellRule::Extend => {
            if spell.profile.instantaneous != Some(false)
                || duration.as_ref().is_none_or(|d| {
                    d.to_lowercase().contains("permanent")
                        || (d.to_lowercase().contains("concentration") && !d.contains('+'))
                })
            {
                return Err(EngineError::rule_failure(
                    "Extend requires a verified finite duration without concentration, instantaneous or permanent duration; a '+' tail is not an established exception",
                ));
            }
            *duration = duration.as_ref().map(|d| {
                if d == "24 hours" {
                    "48 hours".into()
                } else if let Some((head, tail)) = d.split_once('+') {
                    format!("{} + 2 * ({})", head.trim(), tail.trim())
                } else {
                    format!("2 * ({d})")
                }
            });
        }
        SpellRule::Enlarge => {
            if !matches!(
                range,
                SpellRange::Close | SpellRange::Medium | SpellRange::Long
            ) {
                return Err(EngineError::rule_failure(
                    "Enlarge requires close, medium or long range",
                ));
            }
            *multiplier = 2;
        }
        SpellRule::Empower | SpellRule::Maximize => {
            if spell.profile.variable_numeric_effect != Some(true) {
                return Err(EngineError::rule_failure(
                    "Variable numeric effects are not verified for this spell",
                ));
            }
        }
        SpellRule::Widen => {
            if spell.profile.widenable != Some(true) {
                return Err(EngineError::rule_failure(
                    "Widen requires a verified burst, emanation, spread, cone or cylinder",
                ));
            }
        }
        SpellRule::Silent | SpellRule::Still => {}
        SpellRule::Quicken => {
            if !matches!(
                spell.profile.casting_time,
                Some(
                    SpellCastingTime::Standard
                        | SpellCastingTime::Swift
                        | SpellCastingTime::Immediate
                        | SpellCastingTime::FullRound
                )
            ) {
                return Err(EngineError::rule_failure(
                    "Quicken requires a verified eligible casting time; unknown or Longer profiles need their exact native timing before they can be shortened",
                ));
            }
        }
        _ => {
            return Err(EngineError::invalid_input(
                "This feat needs its dedicated casting parameters",
            ));
        }
    }
    Ok(cost)
}

#[derive(Debug, Serialize)]
pub struct MetamagicResolution {
    pub mode: MetamagicMode,
    pub spell: String,
    pub base_spell_level: u32,
    pub modified_spell_level: u32,
    pub spellcraft_dc: u32,
    pub spellcraft_modifier: i32,
    pub die_result: u32,
    pub take_ten: bool,
    pub check_total: i32,
    pub success: bool,
    pub uses_per_day: u32,
    pub uses_spent_by_attempt: u32,
    pub uses_remaining_after_attempt: u32,
    pub additional_spell_slots: u32,
    pub action: String,
    pub provokes_attack_of_opportunity: bool,
    pub original_duration: Option<String>,
    pub resulting_duration: Option<String>,
    pub resulting_effective_level: i32,
    pub range_multiplier: u32,
    pub applied: Vec<SpellRule>,
    pub source: String,
}

struct ValidatedMetamagicPreview<'a> {
    feature: &'a MetamagicFeature,
    spell: &'a SpellDefinition,
    base: u32,
    uses: u32,
    spent: u32,
    die: u32,
}

impl Engine {
    fn validate_metamagic_preview<'a>(
        &'a self,
        draft: &CharacterDraft,
        request: &MetamagicRequest,
    ) -> EngineResult<ValidatedMetamagicPreview<'a>> {
        let levels = crate::engine::effective_class_levels(self.pack(), draft);
        let feature = levels
            .iter()
            .find_map(|l| {
                self.class_magic(&l.class_id).and_then(|m| {
                    m.metamagic_features
                        .iter()
                        .find(|f| f.mode == request.mode && l.level >= f.at_level)
                })
            })
            .ok_or_else(|| {
                EngineError::rule_failure("This metamagic feature has not been acquired")
            })?;
        if feature.excluded.contains(&request.apply) {
            return Err(EngineError::rule_failure(
                "This feature excludes the selected metamagic feat",
            ));
        }
        match request.mode {
            MetamagicMode::Cooperative
                if !request.adjacent || !request.willing_ally || !request.readied_action =>
            {
                return Err(EngineError::rule_failure(
                    "Cooperative Metamagic requires a readied action, an adjacent willing allied caster, and their spell being cast",
                ));
            }
            MetamagicMode::Effect
                if !request.ongoing_effect || !(request.adjacent || request.within_effect) =>
            {
                return Err(EngineError::rule_failure(
                    "Metamagic Effect requires an existing ongoing effect and adjacency or presence within it",
                ));
            }
            _ => {}
        }
        let spell = self
            .pack()
            .spells
            .values()
            .find(|s| {
                s.name.eq_ignore_ascii_case(&request.spell)
                    || s.id.eq_ignore_ascii_case(&request.spell)
            })
            .ok_or_else(|| EngineError::invalid_input("Unknown spell"))?;
        let base = *spell
            .class_levels
            .iter()
            .find(|(c, _)| c.eq_ignore_ascii_case(&request.spell_list))
            .map(|(_, l)| l)
            .ok_or_else(|| {
                EngineError::rule_data("Spell has no verified level on the original caster's list")
            })?;
        if request.mode == MetamagicMode::Effect && spell.profile.instantaneous != Some(false) {
            return Err(EngineError::rule_failure(
                "Metamagic Effect requires a verified noninstantaneous spell effect",
            ));
        }
        if request.mode == MetamagicMode::Effect && cost(self.pack(), request.apply)?.casting_only {
            return Err(EngineError::rule_failure(
                "A casting-only feat cannot change an existing effect",
            ));
        }
        let feat = self
            .pack()
            .entities
            .iter()
            .find(|e| {
                e.metadata.spell_rule == Some(request.apply)
                    && crate::effects::ability_matches_draft(self.pack(), draft, e)
            })
            .ok_or_else(|| {
                EngineError::rule_failure(
                    "The incantatrix does not possess the applied metamagic feat",
                )
            })?;
        let state = self.apply_effects(draft);
        if !state.diagnostics.is_empty() {
            return Err(EngineError::rule_failure(state.diagnostics.join("; ")));
        }
        if feat
            .requirements
            .iter()
            .any(|p| crate::effects::predicate_result(Some(p), draft, &state) != Some(true))
        {
            return Err(EngineError::rule_failure(
                "Applied metamagic prerequisites are unmet or unavailable",
            ));
        }
        let snapshot = self.evaluate(draft);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        if draft
            .skills
            .iter()
            .find(|(s, _)| s.eq_ignore_ascii_case("Spellcraft"))
            .is_none_or(|(_, r)| *r < 1.0)
        {
            return Err(EngineError::rule_failure(
                "Spellcraft is trained only; at least one rank is required",
            ));
        }
        let ability = *snapshot.stats.get(&feature.uses_ability).ok_or_else(|| {
            EngineError::missing_evidence("Daily-use ability score is unavailable")
        })?;
        let uses = (feature.uses_base as i32 + (ability - 10).div_euclid(2)).max(0) as u32;
        let existing_ledger_spent = crate::primitives::pool::ledger_pool_counter(
            &draft.encounter_ledger,
            &pcgen_core::mechanisms::ActorId::new("self"),
            &ledger::metamagic_mode_pool_id(request.mode),
            0,
        )
        .spent;
        let spent = request.spent.max(existing_ledger_spent);
        if spent >= uses {
            return Err(EngineError::rule_failure(
                "No daily uses remain for this feature",
            ));
        }
        let die = match request.roll {
            Some(n) if (1..=20).contains(&n) => n,
            Some(_) => {
                return Err(EngineError::invalid_input(
                    "A skill roll must be between 1 and 20",
                ));
            }
            None if request.threatened || request.distracted => {
                return Err(EngineError::rule_failure(
                    "Taking 10 is unavailable while threatened or distracted",
                ));
            }
            None => 10,
        };
        Ok(ValidatedMetamagicPreview {
            feature,
            spell,
            base,
            uses,
            spent,
            die,
        })
    }

    pub fn metamagic_preview(
        &self,
        draft: &CharacterDraft,
        request: &MetamagicRequest,
    ) -> EngineResult<MetamagicResolution> {
        let ValidatedMetamagicPreview {
            feature,
            spell,
            base,
            uses,
            spent,
            die,
        } = self.validate_metamagic_preview(draft, request)?;
        let mut modified = base;
        let mut effective = base as i32;
        let mut duration = spell.profile.duration.clone();
        let mut multiplier = 1;
        let mut applied = Vec::new();
        for rule in &request.existing {
            if applied.contains(rule) {
                return Err(EngineError::invalid_input(
                    "Duplicate existing metamagic feat",
                ));
            }
            applied.push(*rule);
            let adjustment = transform(
                self.pack(),
                spell,
                *rule,
                request.inside_sanctum,
                MetamagicState {
                    effective: &mut effective,
                    duration: &mut duration,
                    range: spell.profile.range,
                    multiplier: &mut multiplier,
                },
            )?;
            if request.mode == MetamagicMode::Cooperative || !cost(self.pack(), *rule)?.casting_only
            {
                modified = modified
                    .checked_add(crate::class_features::improved_cost(
                        self.pack(),
                        draft,
                        adjustment,
                    ))
                    .ok_or_else(|| EngineError::overflow("Modified spell level overflow"))?;
            }
        }
        if applied.contains(&request.apply) {
            return Err(EngineError::rule_failure(
                "The spell already has this metamagic feat",
            ));
        }
        let original_duration = duration.clone();
        modified = modified
            .checked_add(crate::class_features::improved_cost(
                self.pack(),
                draft,
                transform(
                    self.pack(),
                    spell,
                    request.apply,
                    request.inside_sanctum,
                    MetamagicState {
                        effective: &mut effective,
                        duration: &mut duration,
                        range: spell.profile.range,
                        multiplier: &mut multiplier,
                    },
                )?,
            ))
            .ok_or_else(|| EngineError::overflow("Modified spell level overflow"))?;
        // Spellcraft uses slot adjustment, never Sanctum's effective spell level.
        let dc = feature
            .dc_per_spell_level
            .checked_mul(modified)
            .and_then(|x| x.checked_add(feature.dc_base))
            .ok_or_else(|| EngineError::overflow("Spellcraft DC overflow"))?;
        let actual_total = self.skill_check_total(
            draft,
            "Spellcraft",
            request.roll,
            request.threatened || request.distracted,
        )?;
        let total = i32::try_from(actual_total)
            .map_err(|_| EngineError::overflow("Spellcraft total overflow"))?;
        let modifier = total
            .checked_sub(die as i32)
            .ok_or_else(|| EngineError::overflow("Spellcraft modifier overflow"))?;
        let success = i64::from(total) >= i64::from(dc);
        if success {
            applied.push(request.apply);
        }
        Ok(MetamagicResolution {
            mode: request.mode,
            spell: spell.name.clone(),
            base_spell_level: base,
            modified_spell_level: modified,
            spellcraft_dc: dc,
            spellcraft_modifier: modifier,
            die_result: die,
            take_ten: request.roll.is_none(),
            check_total: total,
            success,
            uses_per_day: uses,
            uses_spent_by_attempt: 1,
            uses_remaining_after_attempt: uses - spent - 1,
            additional_spell_slots: 0,
            action: feature.action.clone(),
            provokes_attack_of_opportunity: true,
            original_duration: original_duration.clone(),
            resulting_duration: if success { duration } else { original_duration },
            resulting_effective_level: if success {
                effective
            } else {
                base as i32
                    + if request.existing.contains(&SpellRule::Sanctum) {
                        if request.inside_sanctum {
                            1
                        } else {
                            -1
                        }
                    } else {
                        0
                    }
            },
            range_multiplier: if success {
                multiplier
            } else if request.existing.contains(&SpellRule::Enlarge) {
                2
            } else {
                1
            },
            applied,
            source: feature.source.clone(),
        })
    }
}

/// Complete breakdown of the two-floor metamagic cost law:
/// `c'(f) = max(feat_floor(f), c(f) - delta_feat(f))`,
/// `L_eff = L_base + max(0, sum c'(f) - delta_spell)`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TwoFloorMetamagicEvaluation {
    pub base_spell_level: u32,
    pub per_feat_effective_deltas: Vec<i32>,
    pub raw_feat_sum: i32,
    pub spell_reduction: i32,
    pub net_slot_delta: i32,
    pub effective_slot_level: u32,
}

/// Evaluate the two-floor metamagic cost equation deterministically.
pub fn evaluate_two_floor_metamagic(
    base_spell_level: u32,
    adjustments: &[MetamagicAdjustment],
    spell_reduction: i32,
) -> TwoFloorMetamagicEvaluation {
    let per_feat_effective_deltas: Vec<i32> = adjustments
        .iter()
        .map(|adj| adj.effective_delta())
        .collect();
    let raw_feat_sum = per_feat_effective_deltas
        .iter()
        .copied()
        .fold(0i32, i32::saturating_add);
    let model = TwoFloorMetamagic::new(adjustments.to_vec(), spell_reduction, 0);
    let net_slot_delta = model.total_delta();
    let effective_slot_level = model.effective_slot_level(base_spell_level as i32) as u32;
    TwoFloorMetamagicEvaluation {
        base_spell_level,
        per_feat_effective_deltas,
        raw_feat_sum,
        spell_reduction,
        net_slot_delta,
        effective_slot_level,
    }
}

/// Canonical display label for matching per-feat metamagic reducers
/// (*Easy Metamagic*, *Practical Metamagic*) in `draft.abilities` / `draft.choices`.
fn spell_rule_feat_label(rule: SpellRule) -> &'static str {
    match rule {
        SpellRule::Empower => "Empower Spell",
        SpellRule::Enlarge => "Enlarge Spell",
        SpellRule::Extend => "Extend Spell",
        SpellRule::Heighten => "Heighten Spell",
        SpellRule::Maximize => "Maximize Spell",
        SpellRule::Persistent => "Persistent Spell",
        SpellRule::Quicken => "Quicken Spell",
        SpellRule::Sanctum => "Sanctum Spell",
        SpellRule::Silent => "Silent Spell",
        SpellRule::Still => "Still Spell",
        SpellRule::Widen => "Widen Spell",
        SpellRule::Earth => "Earth Spell",
        SpellRule::Versatile => "Versatile Spellcaster",
        SpellRule::DivineMetamagic => "Divine Metamagic",
    }
}

fn rule_reducer_matches_draft(
    draft: &CharacterDraft,
    reducer_prefix: &str,
    rule: SpellRule,
) -> bool {
    let rule_name = spell_rule_feat_label(rule);
    let short_name = crate::magic::serde_rule_name(rule);
    let matches_target =
        |val: &str| val.eq_ignore_ascii_case(rule_name) || val.eq_ignore_ascii_case(short_name);
    let in_choices = draft
        .choices
        .iter()
        .any(|(k, v)| k.eq_ignore_ascii_case(reducer_prefix) && matches_target(v));
    if in_choices {
        return true;
    }
    let full_paren = format!("{reducer_prefix} ({rule_name})");
    let short_paren = format!("{reducer_prefix} ({short_name})");
    draft.abilities.iter().any(|(_, feat)| {
        feat.eq_ignore_ascii_case(&full_paren) || feat.eq_ignore_ascii_case(&short_paren)
    })
}

/// Build the per-feat [`MetamagicAdjustment`] for `rule`, collecting `Improved Metamagic`,
/// *Easy Metamagic*, and *Practical Metamagic* reductions with exact per-feat floor
/// (`feat_floor = 1` for positive-cost feats, `0` for +0 feats).
pub(crate) fn per_feat_metamagic_adjustment(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    rule: SpellRule,
    base_cost: u32,
) -> MetamagicAdjustment {
    let mut delta_feat = 0i32;
    let has_improved = crate::engine::effective_class_levels(pack, draft)
        .iter()
        .any(|l| {
            crate::magic::class_magic(pack, &l.class_id)
                .is_some_and(|m| m.improved_metamagic.is_some_and(|n| l.level >= n))
        });
    if has_improved {
        delta_feat = delta_feat.saturating_add(1);
    }
    if rule_reducer_matches_draft(draft, "Easy Metamagic", rule) {
        delta_feat = delta_feat.saturating_add(1);
    }
    if rule_reducer_matches_draft(draft, "Practical Metamagic", rule) {
        delta_feat = delta_feat.saturating_add(1);
    }
    let feat_floor = if base_cost > 0 { 1 } else { 0 };
    MetamagicAdjustment::new(base_cost as i32, delta_feat, feat_floor)
}

/// Collect spell-scoped metamagic reductions (`delta_spell`) targeting `spell_name`
/// from *Magical Lineage*, *Wayang Spellhunter*, and *Metamagic Master*.
pub fn collect_spell_metamagic_reduction(draft: &CharacterDraft, spell_name: &str) -> i32 {
    const SPELL_REDUCERS: &[&str] = &["Magical Lineage", "Wayang Spellhunter", "Metamagic Master"];
    let mut total = 0i32;
    for prefix in SPELL_REDUCERS {
        let in_choice = draft
            .choices
            .iter()
            .any(|(k, v)| k.eq_ignore_ascii_case(prefix) && v.eq_ignore_ascii_case(spell_name));
        let paren = format!("{prefix} ({spell_name})");
        let in_ability = draft
            .abilities
            .iter()
            .any(|(_, name)| name.eq_ignore_ascii_case(&paren));
        if in_choice || in_ability {
            total = total.saturating_add(1);
        }
    }
    total
}

/// Evaluate orthogonal *Empower* + *Maximize* on `DiceTerm { count, sides, flat_attached }`:
/// `(count * sides + flat_attached) + floor((rolled_dice_sum + flat_attached) / 2)`.
pub fn resolve_orthogonal_empower_maximize(
    term: DiceTerm,
    rolled_dice_sum: i32,
    applied: &[SpellRule],
) -> i64 {
    let empowered = applied.contains(&SpellRule::Empower);
    let maximized = applied.contains(&SpellRule::Maximize);
    term.resolve_empower_maximize(rolled_dice_sum, empowered, maximized)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_floor_metamagic_enforces_per_feat_floor_and_spell_delta_floor() {
        // Silent (+1, Easy Metamagic -1, floor 1 -> 1) + Empower (+2, Practical -1, floor 1 -> 1)
        // + Magical Lineage (-1 spell reduction) => L_base(3) + max(0, (1 + 1) - 1) = 4.
        let eval = evaluate_two_floor_metamagic(
            3,
            &[
                MetamagicAdjustment::new(1, 1, 1),
                MetamagicAdjustment::new(2, 1, 1),
            ],
            1,
        );
        assert_eq!(eval.per_feat_effective_deltas, vec![1, 1]);
        assert_eq!(eval.raw_feat_sum, 2);
        assert_eq!(eval.net_slot_delta, 1);
        assert_eq!(eval.effective_slot_level, 4);

        // Stacking Magical Lineage (-1) + Wayang Spellhunter (-1) on a +1 feat
        // hits the second floor `max(0, 1 - 2) = 0`, never dropping below L_base!
        let floored = evaluate_two_floor_metamagic(2, &[MetamagicAdjustment::new(1, 0, 1)], 2);
        assert_eq!(floored.net_slot_delta, 0);
        assert_eq!(floored.effective_slot_level, 2);
    }

    #[test]
    fn draft_reduction_collectors_read_easy_practical_magical_lineage_and_wayang() {
        let pack = CompiledRulePack::default();
        let mut draft = CharacterDraft::default();
        draft
            .choices
            .insert("Easy Metamagic".to_string(), "Empower Spell".to_string());
        draft.abilities.push((
            "FEAT".to_string(),
            "Practical Metamagic (Silent Spell)".to_string(),
        ));
        draft
            .choices
            .insert("Magical Lineage".to_string(), "Fireball".to_string());
        draft.abilities.push((
            "TRAIT".to_string(),
            "Wayang Spellhunter (Fireball)".to_string(),
        ));

        let empower_adj = per_feat_metamagic_adjustment(&pack, &draft, SpellRule::Empower, 2);
        assert_eq!(empower_adj.effective_delta(), 1);
        let silent_adj = per_feat_metamagic_adjustment(&pack, &draft, SpellRule::Silent, 1);
        assert_eq!(silent_adj.effective_delta(), 1); // feat_floor = 1 holds!

        let spell_red = collect_spell_metamagic_reduction(&draft, "Fireball");
        assert_eq!(spell_red, 2);
        assert_eq!(
            collect_spell_metamagic_reduction(&draft, "Magic Missile"),
            0
        );

        let eval = evaluate_two_floor_metamagic(3, &[empower_adj, silent_adj], spell_red);
        assert_eq!(eval.net_slot_delta, 0);
        assert_eq!(eval.effective_slot_level, 3);
    }

    #[test]
    fn orthogonal_empower_maximize_golden_dice_term_2d8_plus_10() {
        // Golden blueprint law: 2d8 + 10 -> 26 + floor((roll + 10) / 2)
        let term = DiceTerm::new(2, 8, 10);
        assert_eq!(resolve_orthogonal_empower_maximize(term, 9, &[]), 19);
        assert_eq!(
            resolve_orthogonal_empower_maximize(term, 9, &[SpellRule::Maximize]),
            26
        );
        assert_eq!(
            resolve_orthogonal_empower_maximize(term, 9, &[SpellRule::Empower]),
            28
        );
        assert_eq!(
            resolve_orthogonal_empower_maximize(
                term,
                9,
                &[SpellRule::Empower, SpellRule::Maximize]
            ),
            35
        );
        assert_eq!(
            resolve_orthogonal_empower_maximize(
                term,
                10,
                &[SpellRule::Empower, SpellRule::Maximize]
            ),
            36
        );
    }
}
