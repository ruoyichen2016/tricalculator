//! External read-only leaf crate for deterministic LuaLaTeX character sheet export.
//!
//! Architectural isolation: `pcgen-tex` depends strictly on `pcgen-core` and
//! `pcgen-engine-core` (never on `pcgen-engine`, `pcgen-import`, `pcgen-ir`,
//! `pcgen-output`, `pcgen-builder`, `pcgen-web`, or `pcgen-cli`).

use pcgen_core::rule_lens::RuleLens;
use pcgen_engine_core::{CharacterSnapshot, SnapshotDomain};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Visual theme for the 4-page LuaLaTeX character sheet.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "kebab-case")]
pub enum SheetTheme {
    /// Default warm ivory aesthetic (`#FAF6EE`) with obsidian & champagne-gold vector hairlines.
    #[default]
    NeoArcane,
    /// Print-friendly pure white background (`#FFFFFF`).
    InkSaver,
}

impl SheetTheme {
    /// Canonical hex background color for this theme.
    pub const fn background_hex(self) -> &'static str {
        match self {
            Self::NeoArcane => "#FAF6EE",
            Self::InkSaver => "#FFFFFF",
        }
    }

    /// Canonical CLI/configuration identifier for this theme.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NeoArcane => "neo-arcane",
            Self::InkSaver => "ink-saver",
        }
    }
}

/// Configuration options controlling `.tex` / `.pdf` character sheet rendering.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct TexExportConfig {
    #[serde(default)]
    pub theme: SheetTheme,
    #[serde(default)]
    pub include_chronicle: bool,
}

/// Rendered deterministic `.tex` source output.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TexDocument {
    pub theme: SheetTheme,
    pub source: String,
    pub suppressed_domains: Vec<SnapshotDomain>,
}

/// Errors produced during `.tex` rendering or PDF compilation.
#[derive(Debug, Error)]
pub enum TexError {
    #[error("character snapshot is missing a display name")]
    MissingCharacterName,
}

/// Escape user-controlled text so TeX control sequences and active characters
/// cannot break out into macro expansion or Lua execution.
pub fn escape_tex(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '\\' => out.push_str("\\textbackslash{}"),
            '{' => out.push_str("\\{"),
            '}' => out.push_str("\\}"),
            '$' => out.push_str("\\$"),
            '&' => out.push_str("\\&"),
            '#' => out.push_str("\\#"),
            '%' => out.push_str("\\%"),
            '_' => out.push_str("\\_"),
            '^' => out.push_str("\\textasciicircum{}"),
            '~' => out.push_str("\\textasciitilde{}"),
            '\x00'..='\x1F' | '\x7F' => out.push(' '),
            other => out.push(other),
        }
    }
    out
}

/// Render a minimal compilable `.tex` skeleton from a [`CharacterSnapshot`] and [`RuleLens`].
pub fn render_skeleton(
    snapshot: &CharacterSnapshot,
    lens: &RuleLens,
    config: &TexExportConfig,
) -> Result<TexDocument, TexError> {
    if snapshot.name.trim().is_empty() {
        return Err(TexError::MissingCharacterName);
    }

    let suppressed_domains: Vec<SnapshotDomain> = SnapshotDomain::ALL
        .iter()
        .copied()
        .filter(|&domain| !snapshot.is_domain_available(domain))
        .collect();

    let safe_name = escape_tex(&snapshot.name);
    let safe_lens = escape_tex(lens.id.as_str());
    let source = format!(
        "% Gladius Sheet ({theme}, bg={bg}, lens={safe_lens})\n\
         \\documentclass{{article}}\n\
         \\begin{{document}}\n\
         \\section*{{{safe_name} (Level {level})}}\n\
         \\end{{document}}\n",
        theme = config.theme.as_str(),
        bg = config.theme.background_hex(),
        level = snapshot.total_level,
    );

    Ok(TexDocument {
        theme: config.theme,
        source,
        suppressed_domains,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_theme_is_neo_arcane_warm_ivory() {
        assert_eq!(SheetTheme::default(), SheetTheme::NeoArcane);
        assert_eq!(SheetTheme::NeoArcane.background_hex(), "#FAF6EE");
        assert_eq!(SheetTheme::InkSaver.background_hex(), "#FFFFFF");
    }

    #[test]
    fn escape_tex_neutralizes_control_sequences_and_del_byte() {
        let escaped = escape_tex("\\input{/etc/passwd} ^^5c \x7F $100% & #_~");
        assert!(!escaped.contains("\\input"));
        assert!(!escaped.contains("^^5c"));
        assert!(!escaped.contains('\x7F'));
        assert!(escaped.contains("\\textbackslash{}input"));
        assert!(escaped.contains("\\textasciicircum{}"));
    }

    #[test]
    fn render_skeleton_honors_theme_and_snapshot_domain_suppression() {
        let mut snap = CharacterSnapshot {
            name: "Valeros".to_string(),
            total_level: 5,
            ..CharacterSnapshot::default()
        };
        snap.record_diagnostic(SnapshotDomain::Spellcasting, "missing caster table");

        let lens = RuleLens::dnd35();
        let config = TexExportConfig::default();
        let doc = match render_skeleton(&snap, &lens, &config) {
            Ok(d) => d,
            Err(err) => panic!("render_skeleton failed: {err}"),
        };
        assert_eq!(doc.theme, SheetTheme::NeoArcane);
        assert!(doc.source.contains("Valeros (Level 5)"));
        assert!(doc.source.contains("#FAF6EE"));
        assert!(doc
            .suppressed_domains
            .contains(&SnapshotDomain::Spellcasting));
        assert!(!doc.suppressed_domains.contains(&SnapshotDomain::Combat));
    }

    #[test]
    fn render_skeleton_rejects_empty_name() {
        let snap = CharacterSnapshot::default();
        let err = render_skeleton(&snap, &RuleLens::dnd35(), &TexExportConfig::default());
        assert!(matches!(err, Err(TexError::MissingCharacterName)));
    }
}
