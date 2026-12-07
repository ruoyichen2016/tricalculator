//! Per-level fractional Favored Class Bonus (`FCB`) parsing, validation, and
//! keyed progress evaluation helpers.
//!
//! Enforces the active [`FavoredClassLens`] (suppressing PF1 FCBs under D&D 3.5e
//! XP-penalty lenses and capping distinct favored classes to `allowed_count`,
//! rising to 2 for Half-Elf *Multitalented*), validates exact [`Rational`] slopes
//! (`+1`, `+1/2`, `+1/3`, `+1/4`, `+1/6`), and accumulates strictly per
//! `(ClassFamilyId, FcbOptionId)` key via [`pcgen_engine_core::lens_eval::evaluate_fcbs`].

use crate::BuilderError;
use pcgen_core::coords::{ChannelId, ClassFamilyId, FcbOptionId, LensId, SlotPath};
use pcgen_core::decisions::{FcbChoice, FcbChoiceTarget};
use pcgen_core::rational::Rational;
use pcgen_core::rule_lens::FavoredClassLens;
use pcgen_core::{AdvancementFrame, CompiledRulePack};
use pcgen_engine_core::lens_eval::{
    evaluate_fcbs, FcbDiagnostic, FcbEvalResult, FcbKey, FcbKeySummary, FcbSelection, FcbSlopes,
    FcbTarget,
};
use pcgen_engine_core::CharacterDraft;
use std::collections::BTreeSet;

/// Context required to validate and merge favored class bonus selections.
pub struct FcbValidationContext<'a> {
    pub pack: &'a CompiledRulePack,
    pub active_lens_id: Option<&'a LensId>,
    pub race_id: &'a str,
    pub abilities: &'a [(String, String)],
    pub advancement: &'a [AdvancementFrame],
}

/// True if `slope` is one of the exact canonical tabletop FCB slopes:
/// `+1`, `+1/2`, `+1/3`, `+1/4`, or `+1/6`.
pub fn is_standard_fcb_slope(slope: Rational) -> bool {
    slope == FcbSlopes::one()
        || slope == FcbSlopes::half()
        || slope == FcbSlopes::third()
        || slope == FcbSlopes::quarter()
        || slope == FcbSlopes::sixth()
}

/// Parse an exact FCB slope token (`1`, `+1`, `1/2`, `1/3`, `1/4`, `1/6`) into [`Rational`].
pub fn parse_fcb_slope(raw: &str) -> Result<Rational, BuilderError> {
    let trimmed = raw.trim().trim_start_matches('+');
    if trimmed.is_empty() {
        return Err(BuilderError::InvalidFcb(
            "empty FCB slope; expected one of 1, 1/2, 1/3, 1/4, 1/6".to_string(),
        ));
    }
    let ratio = if let Some((num_s, den_s)) = trimmed.split_once('/') {
        let num = num_s.trim().parse::<i64>().map_err(|_| {
            BuilderError::InvalidFcb(format!("invalid FCB slope numerator in `{raw}`"))
        })?;
        let den = den_s.trim().parse::<i64>().map_err(|_| {
            BuilderError::InvalidFcb(format!("invalid FCB slope denominator in `{raw}`"))
        })?;
        Rational::new(num, den)
            .map_err(|err| BuilderError::InvalidFcb(format!("invalid FCB slope `{raw}`: {err}")))?
    } else {
        let num = trimmed
            .parse::<i64>()
            .map_err(|_| BuilderError::InvalidFcb(format!("invalid FCB slope `{raw}`")))?;
        Rational::from_integer(num)
    };
    if !is_standard_fcb_slope(ratio) {
        return Err(BuilderError::InvalidFcb(format!(
            "unsupported FCB slope `{raw}` ({ratio}); expected +1, +1/2, +1/3, +1/4, or +1/6"
        )));
    }
    Ok(ratio)
}

/// Normalize a class identifier into its canonical favored-class family key
/// (e.g. `"Rogue (Unchained)"` -> `"rogue"`, `"Fighter"` -> `"fighter"`).
pub fn normalize_class_family(raw: &str) -> ClassFamilyId {
    let trimmed = raw.trim();
    if trimmed.contains(':') {
        return ClassFamilyId::new(trimmed);
    }
    let lower = trimmed.to_ascii_lowercase();
    let stripped = lower
        .strip_suffix("(unchained)")
        .map(str::trim)
        .unwrap_or(lower.as_str());
    let slug: String = stripped
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
                ch
            } else {
                '_'
            }
        })
        .collect();
    let compact = slug.trim_matches('_').to_string();
    ClassFamilyId::new(if compact.is_empty() { lower } else { compact })
}

/// Parse an FCB specification string into an [`FcbChoice`].
///
/// Supported syntax:
/// - Full form: `[<@level>:]<class_family>:<option>=<num>[/<den>][:<channel|slot>:<target>]`
/// - Ergonomic shorthands: `<class_family>:hp`, `<class_family>:skill`,
///   `<class_family>:talent=1/6`
pub fn parse_fcb_spec(raw: &str, default_level: u32) -> Result<FcbChoice, BuilderError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(BuilderError::InvalidFcb(
            "empty --fcb specification".to_string(),
        ));
    }

    let (character_level, body) = if let Some(after_at) = trimmed.strip_prefix('@') {
        let Some((lvl_raw, rest)) = after_at.split_once(':') else {
            return Err(BuilderError::InvalidFcb(format!(
                "expected @<level>:<class>:<option> in `{raw}`"
            )));
        };
        let parsed = lvl_raw.trim().parse::<u32>().map_err(|_| {
            BuilderError::InvalidFcb(format!("invalid character level `{lvl_raw}` in `{raw}`"))
        })?;
        if parsed == 0 {
            return Err(BuilderError::InvalidFcb(
                "FCB character level must be >= 1".to_string(),
            ));
        }
        (parsed, rest)
    } else {
        (default_level, trimmed)
    };

    let Some((class_raw, after_class)) = body.split_once(':') else {
        return Err(BuilderError::InvalidFcb(format!(
            "expected <class_family>:<option>[=<slope>][:<channel|slot>:<target>], got `{raw}`"
        )));
    };
    let class_raw = class_raw.trim();
    if class_raw.is_empty() {
        return Err(BuilderError::InvalidFcb(format!(
            "missing class family in `{raw}`"
        )));
    }
    let class_family = normalize_class_family(class_raw);

    let (opt_and_slope, target_part) = match after_class.split_once(':') {
        Some((head, tail)) => (head.trim(), Some(tail.trim())),
        None => (after_class.trim(), None),
    };
    if opt_and_slope.is_empty() {
        return Err(BuilderError::InvalidFcb(format!(
            "missing FCB option in `{raw}`"
        )));
    }

    let (option_raw, slope) = if let Some((opt, slope_raw)) = opt_and_slope.split_once('=') {
        let opt = opt.trim();
        if opt.is_empty() {
            return Err(BuilderError::InvalidFcb(format!(
                "missing FCB option name before '=' in `{raw}`"
            )));
        }
        (opt, parse_fcb_slope(slope_raw)?)
    } else {
        match opt_and_slope.to_ascii_lowercase().as_str() {
            "hp" | "hit_point" | "hit_points" => ("hp", FcbSlopes::one()),
            "skill" | "skill_point" | "skill_points" => ("skill_point", FcbSlopes::one()),
            other => {
                return Err(BuilderError::InvalidFcb(format!(
                    "FCB option `{other}` requires an explicit slope (e.g. `{class_family}:{other}=1/6`)"
                )));
            }
        }
    };

    let canonical_option = match option_raw.to_ascii_lowercase().as_str() {
        "hp" | "hit_point" | "hit_points" => "hp".to_string(),
        "skill" | "skill_point" | "skill_points" => "skill_point".to_string(),
        _ => option_raw.to_ascii_lowercase(),
    };

    let target = match target_part {
        Some(spec) => Some(parse_fcb_target(spec, raw)?),
        None => infer_default_fcb_target(&class_family, &canonical_option, slope),
    };

    Ok(FcbChoice::new(
        character_level,
        class_family,
        FcbOptionId::new(canonical_option),
        slope,
        target,
    ))
}

fn parse_fcb_target(spec: &str, full_raw: &str) -> Result<FcbChoiceTarget, BuilderError> {
    let Some((kind, path)) = spec.split_once(':') else {
        return Err(BuilderError::InvalidFcb(format!(
            "expected :<channel|slot>:<target> in `{full_raw}`"
        )));
    };
    let path = path.trim();
    if path.is_empty() {
        return Err(BuilderError::InvalidFcb(format!(
            "empty FCB target path in `{full_raw}`"
        )));
    }
    match kind.trim().to_ascii_lowercase().as_str() {
        "channel" => Ok(FcbChoiceTarget::Channel(ChannelId::new(path))),
        "slot" | "budget" | "decision_budget" => {
            Ok(FcbChoiceTarget::DecisionBudget(SlotPath::new(path)))
        }
        other => Err(BuilderError::InvalidFcb(format!(
            "unknown FCB target kind `{other}` in `{full_raw}`; expected `channel` or `slot`"
        ))),
    }
}

fn infer_default_fcb_target(
    class_family: &ClassFamilyId,
    option_id: &str,
    slope: Rational,
) -> Option<FcbChoiceTarget> {
    match option_id {
        "hp" => Some(FcbChoiceTarget::Channel(ChannelId::new("vitality.hp"))),
        "skill_point" => Some(FcbChoiceTarget::Channel(ChannelId::new("skill.points"))),
        _ if is_slot_option_keyword(option_id) => Some(FcbChoiceTarget::DecisionBudget(
            SlotPath::new(format!("features.{}.{option_id}", class_family.as_str())),
        )),
        _ if slope == FcbSlopes::sixth() => Some(FcbChoiceTarget::DecisionBudget(SlotPath::new(
            format!("features.{}.{option_id}", class_family.as_str()),
        ))),
        _ => None,
    }
}

fn is_slot_option_keyword(option_id: &str) -> bool {
    let lower = option_id.to_ascii_lowercase();
    lower.contains("talent")
        || lower.contains("arcana")
        || lower.contains("hex")
        || lower.contains("discovery")
        || lower.contains("revelation")
        || lower.contains("rage_power")
        || lower.contains("mercy")
        || lower.contains("trick")
        || lower.contains("slot")
        || lower.contains("feat")
}

/// Resolve the effective [`FavoredClassLens`] for a character, bumping PF1
/// `allowed_count` to `2` when Half-Elf *Multitalented* is active.
pub fn effective_favored_class_lens(
    pack: &CompiledRulePack,
    active_lens_id: Option<&LensId>,
    race_id: &str,
    abilities: &[(String, String)],
) -> FavoredClassLens {
    let base = active_lens_id
        .and_then(|id| pack.rule_lenses.get(id))
        .map(|lens| lens.frame.favored_class)
        .unwrap_or_else(|| pack.active_rule_lens().frame.favored_class);
    match base {
        FavoredClassLens::Dnd35XpPenalty => FavoredClassLens::Dnd35XpPenalty,
        FavoredClassLens::Pf1Bonus { allowed_count } => {
            let multitalented = has_multitalented(pack, race_id, abilities);
            FavoredClassLens::Pf1Bonus {
                allowed_count: if multitalented {
                    allowed_count.max(2)
                } else {
                    allowed_count
                },
            }
        }
    }
}

fn has_multitalented(
    pack: &CompiledRulePack,
    race_id: &str,
    abilities: &[(String, String)],
) -> bool {
    if race_id.eq_ignore_ascii_case("Half-Elf") || race_id.eq_ignore_ascii_case("half_elf") {
        return true;
    }
    if abilities
        .iter()
        .any(|(_, name)| name.to_ascii_lowercase().contains("multitalented"))
    {
        return true;
    }
    pack.entities.iter().any(|entity| {
        entity.category == pcgen_core::EntityCategory::Race
            && (entity.id.key.eq_ignore_ascii_case(race_id)
                || entity.name.eq_ignore_ascii_case(race_id))
            && entity.effects.iter().any(|eff| match &eff.action {
                pcgen_core::EffectAction::GrantSpecialAbility { name } => {
                    name.to_ascii_lowercase().contains("multitalented")
                }
                pcgen_core::EffectAction::GrantTag { tag } => {
                    tag.to_ascii_lowercase().contains("multitalented")
                }
                _ => false,
            })
    })
}

fn to_engine_target(target: Option<&FcbChoiceTarget>) -> Option<FcbTarget> {
    target.map(|t| match t {
        FcbChoiceTarget::Channel(ch) => FcbTarget::Channel(ch.clone()),
        FcbChoiceTarget::DecisionBudget(path) => FcbTarget::DecisionBudget(path.clone()),
    })
}

/// Validate `incoming` FCB choices against the active [`FavoredClassLens`], exact
/// standard slopes, character levels, and class advancement, merging them with
/// `existing` choices into a sorted vector ready for `CharacterDraft.fcb_choices`.
pub fn validate_and_merge_fcb_choices(
    ctx: &FcbValidationContext<'_>,
    existing: &[FcbChoice],
    incoming: &[FcbChoice],
    default_start_level: u32,
) -> Result<Vec<FcbChoice>, BuilderError> {
    if existing.is_empty() && incoming.is_empty() {
        return Ok(Vec::new());
    }

    let total_level = ctx.advancement.len() as u32;
    let mut merged: Vec<FcbChoice> = existing.to_vec();
    let mut used_levels: BTreeSet<u32> = merged.iter().map(|c| c.character_level).collect();

    for (idx, raw_choice) in incoming.iter().enumerate() {
        let level = if raw_choice.character_level == 0 {
            default_start_level.saturating_add(idx as u32)
        } else {
            raw_choice.character_level
        };
        if level == 0 || level > total_level {
            return Err(BuilderError::InvalidFcb(format!(
                "FCB selection level {level} is outside character levels 1..={total_level}"
            )));
        }
        if !used_levels.insert(level) {
            return Err(BuilderError::InvalidFcb(format!(
                "duplicate FCB selection at character level {level}"
            )));
        }

        let family_raw = raw_choice.class_family.as_str().trim();
        let option_raw = raw_choice.option_id.as_str().trim();
        if family_raw.is_empty() || option_raw.is_empty() {
            return Err(BuilderError::InvalidFcb(
                "FCB selection requires non-empty class_family and option_id".to_string(),
            ));
        }
        if !is_standard_fcb_slope(raw_choice.slope) {
            return Err(BuilderError::InvalidFcb(format!(
                "unsupported FCB slope {} at level {level}; expected +1, +1/2, +1/3, +1/4, or +1/6",
                raw_choice.slope
            )));
        }

        let normalized_family = normalize_class_family(family_raw);
        if let Some(frame) = ctx
            .advancement
            .iter()
            .find(|frame| frame.character_level == level)
        {
            let took_class = frame.lanes.iter().any(|lane| {
                normalize_class_family(&lane.class_id) == normalized_family
                    || lane.class_id.eq_ignore_ascii_case(family_raw)
            });
            if !took_class {
                let taken: Vec<&str> = frame.lanes.iter().map(|l| l.class_id.as_str()).collect();
                return Err(BuilderError::InvalidFcb(format!(
                    "FCB at level {level} targets class `{normalized_family}`, but level {level} advanced [{}]",
                    taken.join(", ")
                )));
            }
        }

        let mut choice = raw_choice.clone();
        choice.character_level = level;
        choice.class_family = normalized_family;
        merged.push(choice);
    }

    merged.sort_by_key(|c| c.character_level);

    let lens =
        effective_favored_class_lens(ctx.pack, ctx.active_lens_id, ctx.race_id, ctx.abilities);
    let eval = evaluate_fcb_choices_under_lens(lens, &merged);
    if let Some(first_diag) = eval.diagnostics.first() {
        return Err(BuilderError::InvalidFcb(format_fcb_diagnostic(first_diag)));
    }

    Ok(merged)
}

/// Evaluate a character draft's persisted `fcb_choices` under its effective
/// [`FavoredClassLens`].
pub fn evaluate_draft_fcbs(pack: &CompiledRulePack, draft: &CharacterDraft) -> FcbEvalResult {
    let lens = effective_favored_class_lens(
        pack,
        draft.active_lens_id.as_ref(),
        &draft.race_id,
        &draft.abilities,
    );
    evaluate_fcb_choices_under_lens(lens, &draft.fcb_choices)
}

fn evaluate_fcb_choices_under_lens(lens: FavoredClassLens, choices: &[FcbChoice]) -> FcbEvalResult {
    let mut designated = Vec::new();
    for choice in choices {
        let family = normalize_class_family(choice.class_family.as_str());
        if !designated.contains(&family) {
            designated.push(family);
        }
    }
    let selections: Vec<FcbSelection> = choices
        .iter()
        .map(|choice| {
            FcbSelection::new(
                choice.character_level,
                normalize_class_family(choice.class_family.as_str()),
                choice.option_id.clone(),
                choice.slope,
                to_engine_target(choice.target.as_ref()),
            )
        })
        .collect();
    evaluate_fcbs(lens, &designated, &selections)
}

/// Human-readable diagnostic message for an [`FcbDiagnostic`].
pub fn format_fcb_diagnostic(diag: &FcbDiagnostic) -> String {
    match diag {
        FcbDiagnostic::DisallowedUnderDnd35Lens { selection_count } => format!(
            "PF1 favored class bonuses ({selection_count} selection(s)) are disallowed under the active D&D 3.5e XP-penalty lens"
        ),
        FcbDiagnostic::ExceedsAllowedFavoredClasses {
            allowed_count,
            declared_count,
        } => format!(
            "character declared {declared_count} distinct favored classes, exceeding the active limit of {allowed_count}"
        ),
        FcbDiagnostic::NonFavoredClassSelection {
            level,
            class_family,
        } => format!(
            "level {level} FCB targets non-favored class `{class_family}`"
        ),
        FcbDiagnostic::NonPositiveSlope { level, key } => format!(
            "level {level} FCB for `{}:{}` has non-positive slope",
            key.class_family, key.option_id
        ),
    }
}

/// Format cumulative fractional FCB progress for a single key (e.g.
/// `3/6 -> 6/6 = +1 Bonus Slot`, `6/6 = +1 Bonus Slot`, or `2/1 = +2 HP`).
pub fn format_fcb_progress_label(summary: &FcbKeySummary, choices: &[FcbChoice]) -> String {
    let display_den = common_slope_denominator(&summary.key, choices).max(1);
    let unit_label = fcb_grant_unit_label(summary.target.as_ref());

    let exact_scaled_num = scale_rational_to_den(summary.exact_total, display_den);
    let rem_scaled_num = scale_rational_to_den(summary.remainder, display_den);

    match (exact_scaled_num, rem_scaled_num) {
        (Some(total_num), Some(rem_num)) => {
            if display_den == 1 {
                format!("{total_num}/1 = +{} {unit_label}", summary.granted)
            } else if summary.granted == 0 {
                format!(
                    "{total_num}/{display_den} -> {display_den}/{display_den} = +1 {unit_label}"
                )
            } else if rem_num == 0 {
                format!(
                    "{total_num}/{display_den} = +{} {unit_label}",
                    summary.granted
                )
            } else {
                let next_grant = summary.granted.saturating_add(1);
                let next_num = next_grant.saturating_mul(display_den);
                format!(
                    "{total_num}/{display_den} (+{} {unit_label}, {rem_num}/{display_den} -> {next_num}/{display_den} = +{next_grant} {unit_label})",
                    summary.granted
                )
            }
        }
        _ => format!(
            "{} -> +{} {unit_label} (rem {})",
            summary.exact_total, summary.granted, summary.remainder
        ),
    }
}

fn common_slope_denominator(key: &FcbKey, choices: &[FcbChoice]) -> i64 {
    let mut den = 1i64;
    for choice in choices {
        let same_key = normalize_class_family(choice.class_family.as_str()) == key.class_family
            && choice.option_id == key.option_id;
        if same_key {
            den = lcm_positive(den, choice.slope.denominator());
        }
    }
    den
}

fn lcm_positive(a: i64, b: i64) -> i64 {
    if a <= 0 || b <= 0 {
        return 1;
    }
    let g = gcd_positive(a, b);
    a.checked_div(g)
        .and_then(|q| q.checked_mul(b))
        .unwrap_or(a.max(b))
}

fn gcd_positive(mut a: i64, mut b: i64) -> i64 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a.max(1)
}

fn scale_rational_to_den(value: Rational, target_den: i64) -> Option<i64> {
    let d = value.denominator();
    if d <= 0 || target_den % d != 0 {
        return None;
    }
    let factor = target_den / d;
    value.numerator().checked_mul(factor)
}

fn fcb_grant_unit_label(target: Option<&FcbTarget>) -> &'static str {
    match target {
        Some(FcbTarget::DecisionBudget(_)) => "Bonus Slot",
        Some(FcbTarget::Channel(ch)) if ch.as_str() == "vitality.hp" => "HP",
        Some(FcbTarget::Channel(ch)) if ch.as_str() == "skill.points" => "Skill Rank",
        Some(FcbTarget::Channel(_)) => "Bonus",
        None => "Bonus",
    }
}
