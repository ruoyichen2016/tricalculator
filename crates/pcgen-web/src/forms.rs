//! Shared form-parsing helpers and dynamic injury/dispel field renderers backed by [`super::form_spec`].

use super::form_spec::FieldSpec;
use pcgen_core::build::DecisionStatus;
use pcgen_engine::EngineError;
use std::collections::BTreeMap;
use std::fmt;

/// Structured outcome/error badge classification rendered on HTML notices and action banners.
///
/// Every variant maps exhaustively to a canonical [`DecisionStatus`] CSS class so all
/// form outcomes share one unified badge grammar across the entire web application.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NoticeBadge {
    Applied,
    Preview,
    Rejected,
    InvalidInput,
    NotFound,
    Conflict,
    RuleData,
    MissingEvidence,
    NeedsRuling,
    NotImplemented,
}

impl NoticeBadge {
    /// Canonical [`DecisionStatus`] backing this notice badge.
    pub(crate) fn decision_status(self) -> DecisionStatus {
        match self {
            Self::Applied | Self::Preview => DecisionStatus::Satisfied,
            Self::MissingEvidence => DecisionStatus::MissingEvidence,
            Self::NeedsRuling => DecisionStatus::NeedsRuling,
            Self::NotImplemented => DecisionStatus::NotImplemented,
            Self::Rejected
            | Self::InvalidInput
            | Self::NotFound
            | Self::Conflict
            | Self::RuleData => DecisionStatus::Failed,
        }
    }

    /// CSS class name corresponding to [`DecisionStatus`].
    pub(crate) fn css_class(self) -> &'static str {
        match self.decision_status() {
            DecisionStatus::Satisfied => "Satisfied",
            DecisionStatus::Failed => "Failed",
            DecisionStatus::MissingEvidence => "MissingEvidence",
            DecisionStatus::NeedsRuling => "NeedsRuling",
            DecisionStatus::NotImplemented => "NotImplemented",
        }
    }

    /// Human-readable label shown inside the unified badge span.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Applied => "Applied",
            Self::Preview => "Preview",
            Self::Rejected => "Rejected",
            Self::InvalidInput => "Invalid input",
            Self::NotFound => "Not found",
            Self::Conflict => "Conflict",
            Self::RuleData => "Rule data",
            Self::MissingEvidence => "Missing evidence",
            Self::NeedsRuling => "Needs ruling",
            Self::NotImplemented => "Not implemented",
        }
    }

    /// Stable snake_case machine attribute emitted on the banner container.
    pub(crate) fn category(self) -> &'static str {
        match self {
            Self::Applied => "applied",
            Self::Preview => "preview",
            Self::Rejected => "rejected",
            Self::InvalidInput => "invalid_input",
            Self::NotFound => "not_found",
            Self::Conflict => "conflict",
            Self::RuleData => "rule_data",
            Self::MissingEvidence => "missing_evidence",
            Self::NeedsRuling => "needs_ruling",
            Self::NotImplemented => "not_implemented",
        }
    }

    /// Derive a [`NoticeBadge`] from a [`DecisionStatus`] and optional message text.
    pub(crate) fn from_decision_status(status: DecisionStatus, text: &str) -> Self {
        match status {
            DecisionStatus::Satisfied => {
                if text.starts_with("Preview only") {
                    Self::Preview
                } else {
                    Self::Applied
                }
            }
            DecisionStatus::MissingEvidence => Self::MissingEvidence,
            DecisionStatus::NeedsRuling => Self::NeedsRuling,
            DecisionStatus::NotImplemented => Self::NotImplemented,
            DecisionStatus::Failed => Self::classify_error_prefix(text).unwrap_or(Self::Rejected),
        }
    }

    /// Classify an untyped notice string so no error or outcome banner is ever unbadged.
    pub(crate) fn from_notice(text: &str, is_error: bool) -> Self {
        if !is_error {
            return if text.starts_with("Preview only") {
                Self::Preview
            } else {
                Self::Applied
            };
        }
        Self::classify_error_prefix(text).unwrap_or(Self::Rejected)
    }

    fn classify_error_prefix(text: &str) -> Option<Self> {
        let lower = text.to_ascii_lowercase();
        let stripped = lower
            .strip_prefix("not saved:")
            .or_else(|| lower.strip_prefix("not recorded:"))
            .or_else(|| lower.strip_prefix("cannot execute:"))
            .or_else(|| lower.strip_prefix("preview failed:"))
            .or_else(|| lower.strip_prefix("extension update failed:"))
            .unwrap_or(&lower)
            .trim();
        if stripped.starts_with("missing evidence:") {
            Some(Self::MissingEvidence)
        } else if stripped.starts_with("needs ruling:") {
            Some(Self::NeedsRuling)
        } else if stripped.starts_with("not implemented:") {
            Some(Self::NotImplemented)
        } else if stripped.starts_with("invalid input:") {
            Some(Self::InvalidInput)
        } else if stripped.starts_with("rule data error:")
            || stripped.starts_with("formula error:")
            || stripped.starts_with("arithmetic overflow:")
        {
            Some(Self::RuleData)
        } else if stripped.starts_with("rule failure:") {
            Some(Self::Rejected)
        } else {
            None
        }
    }
}

/// Structured error returned by Web form and page handlers, preserving typed
/// [`EngineError`] variants and their [`DecisionStatus`] alongside form-level
/// validation, lookup, conflict, and rule-data failures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FormError {
    Engine(EngineError),
    InvalidField(String),
    NotFound(String),
    Conflict(String),
    RuleData(String),
    Rejected(String),
    Message(String),
}

pub(crate) type FormResult<T> = Result<T, FormError>;

impl FormError {
    pub(crate) fn invalid_field(msg: impl Into<String>) -> Self {
        Self::InvalidField(msg.into())
    }

    pub(crate) fn not_found(msg: impl Into<String>) -> Self {
        Self::NotFound(msg.into())
    }

    pub(crate) fn conflict(msg: impl Into<String>) -> Self {
        Self::Conflict(msg.into())
    }

    pub(crate) fn rule_data(msg: impl Into<String>) -> Self {
        Self::RuleData(msg.into())
    }

    pub(crate) fn rejected(msg: impl Into<String>) -> Self {
        Self::Rejected(msg.into())
    }

    /// Exhaustive [`DecisionStatus`] classification for every form error.
    pub(crate) fn decision_status(&self) -> DecisionStatus {
        match self {
            Self::Engine(err) => err.decision_status(),
            Self::InvalidField(_)
            | Self::NotFound(_)
            | Self::Conflict(_)
            | Self::RuleData(_)
            | Self::Rejected(_)
            | Self::Message(_) => DecisionStatus::Failed,
        }
    }

    /// Unified [`NoticeBadge`] used by the shared HTML feedback banner renderer.
    pub(crate) fn notice_badge(&self) -> NoticeBadge {
        match self {
            Self::Engine(EngineError::InvalidInput(_)) | Self::InvalidField(_) => {
                NoticeBadge::InvalidInput
            }
            Self::Engine(EngineError::MissingEvidence(_)) => NoticeBadge::MissingEvidence,
            Self::Engine(EngineError::NeedsRuling(_)) => NoticeBadge::NeedsRuling,
            Self::Engine(EngineError::NotImplemented(_)) => NoticeBadge::NotImplemented,
            Self::Engine(
                EngineError::RuleData(_)
                | EngineError::Formula(_)
                | EngineError::ArithmeticOverflow(_),
            )
            | Self::RuleData(_) => NoticeBadge::RuleData,
            Self::Engine(EngineError::RuleFailure(_)) | Self::Rejected(_) | Self::Message(_) => {
                NoticeBadge::Rejected
            }
            Self::NotFound(_) => NoticeBadge::NotFound,
            Self::Conflict(_) => NoticeBadge::Conflict,
        }
    }

    /// Borrow the underlying typed [`EngineError`], if present.
    #[cfg(test)]
    pub(crate) fn engine_error(&self) -> Option<&EngineError> {
        match self {
            Self::Engine(err) => Some(err),
            Self::InvalidField(_)
            | Self::NotFound(_)
            | Self::Conflict(_)
            | Self::RuleData(_)
            | Self::Rejected(_)
            | Self::Message(_) => None,
        }
    }
}

impl fmt::Display for FormError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Engine(err) => err.fmt(f),
            Self::InvalidField(msg)
            | Self::NotFound(msg)
            | Self::Conflict(msg)
            | Self::RuleData(msg)
            | Self::Rejected(msg)
            | Self::Message(msg) => f.write_str(msg),
        }
    }
}

impl std::error::Error for FormError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Engine(err) => Some(err),
            Self::InvalidField(_)
            | Self::NotFound(_)
            | Self::Conflict(_)
            | Self::RuleData(_)
            | Self::Rejected(_)
            | Self::Message(_) => None,
        }
    }
}

impl From<EngineError> for FormError {
    fn from(err: EngineError) -> Self {
        Self::Engine(err)
    }
}

impl From<pcgen_builder::BuilderError> for FormError {
    fn from(err: pcgen_builder::BuilderError) -> Self {
        use pcgen_builder::BuilderError as B;
        match err {
            B::NotFound(_) => Self::NotFound(err.to_string()),
            B::Io(_)
            | B::Json(_)
            | B::UnsupportedSchema { .. }
            | B::LegacySchemaRequiresMigration { .. }
            | B::DerivedUnavailable(_) => Self::RuleData(err.to_string()),
            B::InvalidId(_)
            | B::InvalidPointBuy(_)
            | B::UnknownRace(_)
            | B::UnknownClass(_)
            | B::InvalidLevel(_)
            | B::InvalidAbilityScore(_)
            | B::InvalidSkillRank(_)
            | B::UnknownSkill(_)
            | B::UnknownAbilityCategory(_)
            | B::InvalidAbility(_)
            | B::UnknownSpell(_)
            | B::UnknownEquipment(_)
            | B::UnknownTemplate(_)
            | B::UnknownVariant(_)
            | B::InvalidFcb(_) => Self::InvalidField(err.to_string()),
            B::SpellNotOnClassList(_, _)
            | B::InvalidSubstitutionLevel { .. }
            | B::SkillPointsExceeded { .. }
            | B::SkillRankExceeded { .. }
            | B::EquipmentBudgetExceeded { .. }
            | B::ArchetypeConflict { .. } => Self::Rejected(err.to_string()),
            B::Core(core_err) => Self::Engine(EngineError::from(core_err)),
        }
    }
}

impl From<pcgen_core::CoreError> for FormError {
    fn from(err: pcgen_core::CoreError) -> Self {
        Self::Engine(EngineError::from(err))
    }
}

impl From<pcgen_import::ImportError> for FormError {
    fn from(err: pcgen_import::ImportError) -> Self {
        Self::RuleData(err.to_string())
    }
}

impl From<String> for FormError {
    fn from(msg: String) -> Self {
        Self::Message(msg)
    }
}

impl From<&str> for FormError {
    fn from(msg: &str) -> Self {
        Self::Message(msg.to_owned())
    }
}

impl PartialEq<&str> for FormError {
    fn eq(&self, other: &&str) -> bool {
        match self {
            Self::Engine(err) => err.to_string() == *other,
            Self::InvalidField(msg)
            | Self::NotFound(msg)
            | Self::Conflict(msg)
            | Self::RuleData(msg)
            | Self::Rejected(msg)
            | Self::Message(msg) => msg == other,
        }
    }
}

impl PartialEq<String> for FormError {
    fn eq(&self, other: &String) -> bool {
        self == &other.as_str()
    }
}

pub(super) fn activation_injury_inputs(
    out: &mut String,
    d: &pcgen_engine::CharacterDraft,
    prefix: &str,
) {
    for (index, (id, hit)) in d
        .class_play
        .combat
        .tactics
        .incoming_weapon_hits
        .iter()
        .enumerate()
    {
        if hit.target != "self"
            || hit.cancelled
            || hit.resolved_at != Some(d.class_play.scene.encounter.seconds)
            || !hit.resolved_damage.is_some_and(|damage| damage > 0)
        {
            continue;
        }
        FieldSpec::Check {
            label: format!(
                "Hit {id} actually interrupted this activation ({} damage)",
                hit.resolved_damage.unwrap_or(0)
            ),
            name: format!("{prefix}use_{index}"),
            checked: false,
            value: Some(id.clone()),
        }
        .render(out);
        FieldSpec::Number {
            label: "This injury's Concentration d20".into(),
            name: format!("{prefix}die_{index}"),
            value: String::new(),
        }
        .render(out);
    }
}

pub(super) fn activation_injuries(
    fields: &BTreeMap<String, String>,
    prefix: &str,
) -> FormResult<Vec<pcgen_core::spelltheft::SpellLikeActivationInjury>> {
    let mut result = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for (key, id) in fields {
        let Some(index) = key.strip_prefix(&format!("{prefix}use_")) else {
            continue;
        };
        if index.is_empty() || !index.bytes().all(|byte| byte.is_ascii_digit()) || !seen.insert(id)
        {
            return Err(FormError::invalid_field(
                "Invalid or duplicate activation injury selection",
            ));
        }
        result.push(pcgen_core::spelltheft::SpellLikeActivationInjury {
            hit_id: id.clone(),
            die: number(fields, &format!("{prefix}die_{index}"))?,
        });
        if result.len() > 100 {
            return Err(FormError::invalid_field(
                "At most 100 activation injuries may be selected",
            ));
        }
    }
    Ok(result)
}

pub(super) fn native_activation_injury_inputs(
    out: &mut String,
    d: &pcgen_engine::CharacterDraft,
    prefix: &str,
) {
    for (index, event) in d.class_play.combat.native_damage_events.iter().enumerate() {
        if event.target != "self"
            || event.seconds != d.class_play.scene.encounter.seconds
            || event.damage <= 0
        {
            continue;
        }
        if event.source_hit.as_ref().is_some_and(|id| {
            d.class_play
                .combat
                .tactics
                .incoming_weapon_hits
                .get(id)
                .is_some_and(|hit| {
                    hit.target == "self"
                        && !hit.cancelled
                        && hit.resolved_at == Some(event.seconds)
                        && hit.resolved_damage.is_some_and(|damage| damage > 0)
                })
        }) {
            continue;
        }
        let identity = format!("damage:{index}");
        FieldSpec::Check {
            label: format!(
                "Native injury {identity} actually interrupted this activation: {} damage, continuous {}. {}",
                event.damage, event.continuous, event.source
            ),
            name: format!("{prefix}use_{index}"),
            checked: false,
            value: Some(identity),
        }
        .render(out);
        FieldSpec::Number {
            label: "This native injury's Concentration d20".into(),
            name: format!("{prefix}die_{index}"),
            value: String::new(),
        }
        .render(out);
    }
}

pub(super) fn invocation_dispel_inputs(
    out: &mut String,
    d: &pcgen_engine::CharacterDraft,
    prefix: &str,
) {
    for (key, effect) in &d.class_play.draconic.draconic_adaptation_effects {
        if effect.expires <= d.class_play.scene.encounter.seconds || effect.sharing_rescinded {
            continue;
        }
        if let Some(cast) = d
            .class_play
            .scene
            .cast_effects
            .get(key)
            .filter(|cast| !cast.ended)
        {
            if effect.shared_from.is_some()
                && !cast
                    .resolved
                    .values()
                    .any(|outcome| outcome.effect == "full" && !outcome.resisted)
            {
                continue;
            }
            FieldSpec::Number {
                label: format!(
                    "Dispel {} adaptation on {} (CL {}) d20",
                    cast.spell, effect.target, cast.caster_level
                ),
                name: format!("{prefix}{key}"),
                value: String::new(),
            }
            .render(out);
        }
    }
    for (key, burn) in &d.class_play.combat.tactics.brimstone_burns {
        if burn.expires >= d.class_play.scene.encounter.seconds {
            if let Some(cast) = d.class_play.scene.cast_effects.get(key) {
                FieldSpec::Number {
                    label: format!(
                        "Dispel Brimstone source {key} on {} (CL {}) d20",
                        burn.target, cast.caster_level
                    ),
                    name: format!("{prefix}{key}"),
                    value: String::new(),
                }
                .render(out);
            }
        }
    }
    for name in [
        "Beguiling Influence",
        "Leaps and Bounds",
        "Dark One's Own Luck",
        "Devil's Sight",
        "See the Unseen",
        "Voidsense",
        "Fell Flight",
        "Spiderwalk",
        "Walk Unseen",
        "Entropic Warding",
    ] {
        if let Some(effect) = d
            .class_play
            .combat
            .tactics
            .warlock_skill_invocations
            .get(name)
            .filter(|effect| effect.expires > d.class_play.scene.encounter.seconds)
        {
            FieldSpec::Number {
                label: format!("Dispel {name} on self (CL {}) d20", effect.caster_level),
                name: format!("{prefix}warlock-invocation:{name}"),
                value: String::new(),
            }
            .render(out);
        }
    }
}

pub(super) fn value<'a>(f: &'a BTreeMap<String, String>, key: &str) -> FormResult<&'a str> {
    f.get(key)
        .map(|s| s.trim())
        .ok_or_else(|| FormError::invalid_field(format!("Missing {key}")))
}

pub(super) fn number(f: &BTreeMap<String, String>, key: &str) -> FormResult<u32> {
    value(f, key)?
        .parse()
        .map_err(|_| FormError::invalid_field(format!("{key} requires a nonnegative integer")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flash::FlashEntry;
    use crate::ui;
    use pcgen_builder::BuilderError;

    #[test]
    fn form_error_variants_map_exhaustively_to_decision_status_and_notice_badges() {
        let cases = [
            (
                FormError::from(EngineError::invalid_input("bad arg")),
                DecisionStatus::Failed,
                NoticeBadge::InvalidInput,
                "Failed",
                "invalid_input",
                "Invalid input",
            ),
            (
                FormError::from(EngineError::missing_evidence("missing log")),
                DecisionStatus::MissingEvidence,
                NoticeBadge::MissingEvidence,
                "MissingEvidence",
                "missing_evidence",
                "Missing evidence",
            ),
            (
                FormError::from(EngineError::needs_ruling("ambiguous overlap")),
                DecisionStatus::NeedsRuling,
                NoticeBadge::NeedsRuling,
                "NeedsRuling",
                "needs_ruling",
                "Needs ruling",
            ),
            (
                FormError::from(EngineError::not_implemented("unsupported mode")),
                DecisionStatus::NotImplemented,
                NoticeBadge::NotImplemented,
                "NotImplemented",
                "not_implemented",
                "Not implemented",
            ),
            (
                FormError::from(EngineError::rule_data("corrupt pack")),
                DecisionStatus::Failed,
                NoticeBadge::RuleData,
                "Failed",
                "rule_data",
                "Rule data",
            ),
            (
                FormError::from(EngineError::formula("bad expr")),
                DecisionStatus::Failed,
                NoticeBadge::RuleData,
                "Failed",
                "rule_data",
                "Rule data",
            ),
            (
                FormError::from(EngineError::overflow("revision counter")),
                DecisionStatus::Failed,
                NoticeBadge::RuleData,
                "Failed",
                "rule_data",
                "Rule data",
            ),
            (
                FormError::from(EngineError::rule_failure("prereq failed")),
                DecisionStatus::Failed,
                NoticeBadge::Rejected,
                "Failed",
                "rejected",
                "Rejected",
            ),
            (
                FormError::invalid_field("Missing op"),
                DecisionStatus::Failed,
                NoticeBadge::InvalidInput,
                "Failed",
                "invalid_input",
                "Invalid input",
            ),
            (
                FormError::not_found("character missing"),
                DecisionStatus::Failed,
                NoticeBadge::NotFound,
                "Failed",
                "not_found",
                "Not found",
            ),
            (
                FormError::conflict("stale revision"),
                DecisionStatus::Failed,
                NoticeBadge::Conflict,
                "Failed",
                "conflict",
                "Conflict",
            ),
            (
                FormError::rule_data("pack load failed"),
                DecisionStatus::Failed,
                NoticeBadge::RuleData,
                "Failed",
                "rule_data",
                "Rule data",
            ),
            (
                FormError::rejected("class cap exceeded"),
                DecisionStatus::Failed,
                NoticeBadge::Rejected,
                "Failed",
                "rejected",
                "Rejected",
            ),
            (
                FormError::from(BuilderError::NotFound("hero".into())),
                DecisionStatus::Failed,
                NoticeBadge::NotFound,
                "Failed",
                "not_found",
                "Not found",
            ),
            (
                FormError::from(BuilderError::UnknownClass("Bogus".into())),
                DecisionStatus::Failed,
                NoticeBadge::InvalidInput,
                "Failed",
                "invalid_input",
                "Invalid input",
            ),
            (
                FormError::from(BuilderError::SkillPointsExceeded {
                    spent: 9.0,
                    budget: 4,
                }),
                DecisionStatus::Failed,
                NoticeBadge::Rejected,
                "Failed",
                "rejected",
                "Rejected",
            ),
        ];

        for (err, expected_status, expected_badge, css, outcome, label) in cases {
            assert_eq!(err.decision_status(), expected_status);
            assert_eq!(err.notice_badge(), expected_badge);
            let mut html = String::new();
            ui::notice_form_error(&mut html, &err);
            assert!(html.contains(&format!(r#"data-status="{css}""#)), "{html}");
            assert!(
                html.contains(&format!(r#"data-outcome="{outcome}""#)),
                "{html}"
            );
            assert!(
                html.contains(&format!(r#"<span class="decision {css}">{label}</span>"#)),
                "{html}"
            );
            assert!(!html.contains("<script"));
        }
    }

    #[test]
    fn flash_entries_render_unified_applied_preview_and_escaped_error_badges() {
        let applied = FlashEntry::ok("Saved acquisition inputs.");
        let mut applied_html = String::new();
        ui::notice_flash(&mut applied_html, &applied);
        assert!(applied_html.contains(r#"data-status="Satisfied""#));
        assert!(applied_html.contains(r#"data-outcome="applied""#));
        assert!(applied_html.contains(r#"<span class="decision Satisfied">Applied</span>"#));

        let preview = FlashEntry::ok("Preview only. No resources spent.");
        let mut preview_html = String::new();
        ui::notice_flash(&mut preview_html, &preview);
        assert!(preview_html.contains(r#"data-status="Satisfied""#));
        assert!(preview_html.contains(r#"data-outcome="preview""#));
        assert!(preview_html.contains(r#"<span class="decision Satisfied">Preview</span>"#));

        let xss_err = FormError::from(EngineError::needs_ruling("<script>alert(1)</script>"));
        let xss_flash = FlashEntry::from_form_error("Not recorded", &xss_err);
        let mut xss_html = String::new();
        ui::notice_flash(&mut xss_html, &xss_flash);
        assert!(xss_html.contains(r#"<span class="decision NeedsRuling">Needs ruling</span>"#));
        assert!(xss_html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(!xss_html.contains("<script>"));
    }
}
