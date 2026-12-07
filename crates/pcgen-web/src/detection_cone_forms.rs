//! Shared declarative form builders and parsers for 60-foot detection cone workflows
//! (Paladin *Detect Evil*, Spirit Shaman *Detect Spirits*, and class *Detect Magic*).

use crate::{
    form_spec::{FieldBuilder, FieldDef as F, FormCtx, FormSpec},
    forms::{number, value, FormError, FormResult},
};
use pcgen_core::{
    spelltheft::{SpellLikeActivationInjury, SpellLikeEnvironmentCheck},
    tactics::{DetectionConcentrationDamage, DetectionInjuryCheck},
};
use std::collections::BTreeMap;

/// Shared stone/metal/wood/lead penetration barriers for 60-foot detection cones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ConeBarriers {
    pub(crate) stone_inches: u32,
    pub(crate) metal_inches: u32,
    pub(crate) wood_or_dirt_inches: u32,
    pub(crate) lead_sheet: bool,
}

/// Labels for the three numeric barrier thickness inputs (`stone`, `metal`, `wood`).
#[derive(Debug, Clone, Copy)]
pub(crate) struct BarrierLabels {
    pub(crate) stone: &'static str,
    pub(crate) metal: &'static str,
    pub(crate) wood: &'static str,
}

pub(crate) const PALADIN_BARRIER_LABELS: BarrierLabels = BarrierLabels {
    stone: "Stone thickness in inches",
    metal: "Metal thickness in inches",
    wood: "Wood/dirt thickness in inches",
};

pub(crate) const SPIRIT_BARRIER_LABELS: BarrierLabels = BarrierLabels {
    stone: "Stone barrier inches",
    metal: "Metal barrier inches",
    wood: "Wood/dirt barrier inches",
};

/// Appends the standard numeric barrier thickness fields (`stone`, `metal`, `wood`)
/// using the given field-name prefix and copy labels.
pub(crate) fn append_barrier_thickness_fields<B: FieldBuilder>(
    builder: B,
    prefix: &str,
    labels: BarrierLabels,
) -> B {
    builder.prefixed(
        prefix,
        &[
            F::NumVal(labels.stone, "stone", "0"),
            F::NumVal(labels.metal, "metal", "0"),
            F::NumVal(labels.wood, "wood", "0"),
        ],
    )
}

/// Parses stone/metal/wood barrier thicknesses and the `lead` checkbox under `prefix`.
pub(crate) fn parse_barriers(
    f: &BTreeMap<String, String>,
    prefix: &str,
) -> FormResult<ConeBarriers> {
    Ok(ConeBarriers {
        stone_inches: number(f, &format!("{prefix}stone"))?,
        metal_inches: number(f, &format!("{prefix}metal"))?,
        wood_or_dirt_inches: number(f, &format!("{prefix}wood"))?,
        lead_sheet: f.contains_key(&format!("{prefix}lead")),
    })
}

/// Declarative descriptor for recording a lingering/residual aura.
pub(crate) struct ResidualAuraSpec<'a> {
    pub(crate) details_summary: Option<&'a str>,
    pub(crate) details_intro: &'a str,
    pub(crate) op: &'a str,
    pub(crate) submit: &'a str,
    pub(crate) form_note: Option<&'a str>,
    pub(crate) id_label: &'a str,
    pub(crate) fields: &'a [F<'a>],
}

/// Renders a lingering/residual aura registration form, optionally inside `<details>`.
pub(crate) fn render_residual_aura_form(ui: &mut FormCtx, spec: ResidualAuraSpec<'_>) {
    let mut form = FormSpec::new(spec.op, spec.submit);
    if let Some(note) = spec.form_note {
        form = form.note(note);
    }
    form = form.text(spec.id_label, "aura_id", "").defs(spec.fields);
    if let Some(summary) = spec.details_summary {
        ui.details_form(summary, spec.details_intro, form);
    } else {
        ui.form(form);
    }
}

/// Copy style for pending detection-injury Concentration forms.
#[derive(Debug, Clone, Copy)]
pub(crate) enum InjuryCopyStyle {
    /// Paladin Detect Evil: index + Concentration d20 only.
    Plain,
    /// Detect Spirits: index + Concentration d20 + damage/continuous footer.
    FooterSummary,
    /// Class Detect Magic: index + inline DC summary paragraph + Concentration d20.
    InlineDcSummary,
}

/// Declarative descriptor for pending detection concentration injury forms.
pub(crate) struct PendingInjurySpec<'a> {
    pub(crate) op: &'a str,
    pub(crate) submit: &'a str,
    pub(crate) index_label: &'a str,
    pub(crate) index_field: &'a str,
    pub(crate) style: InjuryCopyStyle,
}

/// Renders one form per unresolved injury Concentration check in `injuries`.
pub(crate) fn render_pending_injuries(
    ui: &mut FormCtx,
    injuries: &[DetectionConcentrationDamage],
    spec: PendingInjurySpec<'_>,
) {
    for (index, injury) in injuries
        .iter()
        .enumerate()
        .filter(|(_, injury)| injury.passed.is_none())
    {
        let mut form = FormSpec::new(spec.op, spec.submit).number(
            spec.index_label,
            spec.index_field,
            index.to_string(),
        );
        form = match spec.style {
            InjuryCopyStyle::Plain => form.number("Concentration d20", "die", ""),
            InjuryCopyStyle::FooterSummary => form
                .number("Concentration d20", "die", "")
                .footer(format!(
                    "Damage {}, continuous {}. Existing damage is not applied again.",
                    injury.damage, injury.continuous
                )),
            InjuryCopyStyle::InlineDcSummary => form
                .paragraph(format!(
                    "Recorded damage {}; continuous: {}; Concentration DC 10 + {}. A failed check ends detection.",
                    injury.damage,
                    injury.continuous,
                    if injury.continuous {
                        injury.damage / 2
                    } else {
                        injury.damage
                    }
                ))
                .number("Concentration d20", "die", ""),
        };
        ui.form(form);
    }
}

/// Field position of the optional `maintenance_environment` JSON input inside study forms.
#[derive(Debug, Clone, Copy)]
pub(crate) enum MaintenanceEnvPlacement {
    /// Before `area` (Detect Spirits).
    First,
    /// Between `grapple_die` and trailing checkboxes (class Detect Magic).
    BeforeChecks,
    /// After trailing checkboxes (Paladin Detect Evil).
    AfterChecks,
}

/// Declarative descriptor for a concentration study-round form.
pub(crate) struct StudyRoundSpec<'a> {
    pub(crate) op: &'a str,
    pub(crate) submit: &'a str,
    pub(crate) area_label: &'a str,
    pub(crate) area_value: &'a str,
    pub(crate) grapple_label: &'a str,
    pub(crate) standard_available_label: Option<&'a str>,
    pub(crate) suppressed_label: &'a str,
    pub(crate) suppressed_field: &'a str,
    pub(crate) guided: bool,
    pub(crate) env_placement: MaintenanceEnvPlacement,
}

fn add_maintenance_env(f: FormSpec, guided: bool) -> FormSpec {
    f.when(!guided, |f| {
        f.text(
            "Actual maintenance environmental checks (JSON array)",
            "maintenance_environment",
            "[]",
        )
    })
}

/// Builds a detection concentration study-round form with workflow-specific target fields.
pub(crate) fn study_round_form(
    spec: StudyRoundSpec<'_>,
    add_targets: impl FnOnce(FormSpec) -> FormSpec,
) -> FormSpec {
    let guided = spec.guided;
    let form = FormSpec::new(spec.op, spec.submit)
        .when(
            matches!(spec.env_placement, MaintenanceEnvPlacement::First),
            |f| add_maintenance_env(f, guided),
        )
        .text(spec.area_label, "area", spec.area_value)
        .number(spec.grapple_label, "grapple_die", "")
        .when(
            matches!(spec.env_placement, MaintenanceEnvPlacement::BeforeChecks),
            |f| add_maintenance_env(f, guided),
        )
        .when_some(spec.standard_available_label, |f, label| {
            f.check(label, "standard_available")
        })
        .check(spec.suppressed_label, spec.suppressed_field)
        .when(
            matches!(spec.env_placement, MaintenanceEnvPlacement::AfterChecks),
            |f| add_maintenance_env(f, guided),
        );
    add_targets(form)
}

/// Layout of the activation context inputs inside a detection start form.
#[derive(Debug, Clone, Copy)]
pub(crate) enum StartContextLayout {
    /// Paladin Detect Evil: threat/suppression checks before JSON injuries & environment.
    ChecksBeforeJson,
    /// Detect Spirits: JSON injuries & environment before threat/suppression checks.
    JsonBeforeChecks,
    /// Class Detect Magic: `standard_available`, line-delimited injuries textarea, JSON env, note.
    ActionAndLinesInjuries {
        standard_available_label: &'static str,
        injuries_textarea_label: &'static str,
        env_label: &'static str,
        trailing_note: &'static str,
    },
}

/// Declarative descriptor for a detection cone activation form.
pub(crate) struct StartActivationSpec<'a> {
    pub(crate) op: &'a str,
    pub(crate) submit: &'a str,
    pub(crate) area_label: &'a str,
    pub(crate) defensive_label: &'a str,
    pub(crate) suppressed_label: &'a str,
    pub(crate) suppressed_field: &'a str,
    pub(crate) layout: StartContextLayout,
}

/// Builds a detection cone start-activation form with workflow-specific target fields.
pub(crate) fn start_activation_form(
    spec: StartActivationSpec<'_>,
    add_targets: impl FnOnce(FormSpec) -> FormSpec,
) -> FormSpec {
    let base = FormSpec::new(spec.op, spec.submit).text(spec.area_label, "area", "");
    let form = match spec.layout {
        StartContextLayout::ChecksBeforeJson => base
            .number(spec.defensive_label, "defensive_die", "")
            .check(
                "Ordinary activation threats and interruptions resolved",
                "threats_resolved",
            )
            .check(spec.suppressed_label, spec.suppressed_field)
            .text(
                "Actual activation injuries (JSON array)",
                "activation_injuries",
                "[]",
            )
            .text(
                "Actual environmental checks (JSON array)",
                "activation_environment",
                "[]",
            ),
        StartContextLayout::JsonBeforeChecks => base
            .number(spec.defensive_label, "defensive_die", "")
            .text(
                "Actual activation injuries (JSON array)",
                "activation_injuries",
                "[]",
            )
            .text(
                "Actual environmental checks (JSON array)",
                "activation_environment",
                "[]",
            )
            .check(
                "Ordinary activation threats and interruptions resolved",
                "threats_resolved",
            )
            .check(spec.suppressed_label, spec.suppressed_field),
        StartContextLayout::ActionAndLinesInjuries {
            standard_available_label,
            injuries_textarea_label,
            env_label,
            trailing_note,
        } => base
            .check(standard_available_label, "standard_available")
            .number(spec.defensive_label, "defensive_die", "")
            .textarea(injuries_textarea_label, "activation_injuries", "")
            .text(env_label, "activation_environment", "[]")
            .check(spec.suppressed_label, spec.suppressed_field)
            .paragraph(trailing_note),
    };
    add_targets(form)
}

/// Renders the one-click end-concentration button for an active detection cone session.
pub(crate) fn render_end_action(ui: &mut FormCtx, op: &str, submit: &str) {
    ui.action(op, submit);
}

/// Parses an optional `u32` form field (absent or blank -> `Ok(None)`).
pub(crate) fn opt_u32(
    f: &BTreeMap<String, String>,
    key: &str,
    err: &str,
) -> FormResult<Option<u32>> {
    f.get(key)
        .map(|v| v.trim())
        .filter(|v| !v.is_empty())
        .map(|v| v.parse().map_err(|_| FormError::invalid_field(err)))
        .transpose()
}

fn parse_json_vec<T: serde::de::DeserializeOwned>(
    f: &BTreeMap<String, String>,
    key: &str,
    err_prefix: &str,
) -> FormResult<Vec<T>> {
    let Some(raw) = f.get(key).map(|v| v.trim()).filter(|v| !v.is_empty()) else {
        return Ok(Vec::new());
    };
    serde_json::from_str(raw)
        .map_err(|error| FormError::invalid_field(format!("{err_prefix}: {error}")))
}

/// Parses a JSON array of [`SpellLikeEnvironmentCheck`] values (absent or blank -> empty `Vec`).
pub(crate) fn env_checks_json(
    f: &BTreeMap<String, String>,
    key: &str,
    err_prefix: &str,
) -> FormResult<Vec<SpellLikeEnvironmentCheck>> {
    parse_json_vec(f, key, err_prefix)
}

/// Parses a JSON array of [`SpellLikeActivationInjury`] values (absent or blank -> empty `Vec`).
pub(crate) fn activation_injuries_json(
    f: &BTreeMap<String, String>,
    key: &str,
    err_prefix: &str,
) -> FormResult<Vec<SpellLikeActivationInjury>> {
    parse_json_vec(f, key, err_prefix)
}

/// Parses line-delimited `hit_id | die` activation injury entries for class *Detect Magic*.
pub(crate) fn activation_injuries_lines(
    f: &BTreeMap<String, String>,
    key: &str,
) -> FormResult<Vec<DetectionInjuryCheck>> {
    f.get(key)
        .map(String::as_str)
        .unwrap_or("")
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| {
            let (id, die) = line.rsplit_once('|').ok_or_else(|| {
                FormError::invalid_field("Use one hit ID | Concentration d20 per line")
            })?;
            Ok(DetectionInjuryCheck {
                hit_id: id.trim().into(),
                die: die
                    .trim()
                    .parse()
                    .map_err(|_| FormError::invalid_field("Invalid injury Concentration d20"))?,
            })
        })
        .collect()
}

/// Parses a required `usize` index field from the form map.
pub(crate) fn parse_index(f: &BTreeMap<String, String>, key: &str, err: &str) -> FormResult<usize> {
    value(f, key)?
        .parse()
        .map_err(|_| FormError::invalid_field(err))
}
