//! External read-only leaf crate for deterministic LuaLaTeX character sheet export.
//!
//! Architectural isolation: `pcgen-tex` depends strictly on `pcgen-core` and
//! `pcgen-engine-core` (never on `pcgen-engine`, `pcgen-import`, `pcgen-ir`,
//! `pcgen-output`, `pcgen-builder`, `pcgen-web`, or `pcgen-cli`).
//!
//! Security model (4-Wall Sandbox):
//! 1. Single-pass TeX text escaping ([`escape::encode_tex_text`]) neutralizes all
//!    active/special TeX characters, brackets, `^^` hex escapes, and control bytes.
//! 2. `gladius-sheet.cls` + `gladius-draw.lua` seal Lua globals (`os`, `io`, `debug`,
//!    `dofile`, `loadfile`, `load`, `loadstring`, `lfs`, `kpse`, `package.loadlib`)
//!    and TeX I/O / Lua-exec primitives (`\input`, `\openin`, `\openout`, `\read`,
//!    `\directlua`, `\latelua`) BEFORE any character data macros are expanded.
//! 3. [`compiler`] writes assets into an ephemeral `0o700` RAII `SecureTempDir` and
//!    invokes `lualatex --interaction=nonstopmode --halt-on-error --no-shell-escape`
//!    with `openin_any=r`, `openout_any=p`, `SOURCE_DATE_EPOCH=0`, and
//!    `FORCE_SOURCE_DATE=1`.
//! 4. Pure-Rust FIPS 180-4 [`sha256`] produces deterministic trailer IDs and PDF digests.

pub mod compiler;
pub mod escape;
pub mod extras;
pub mod pages;
pub mod sha256;
pub mod view_model;

pub use compiler::{
    compile_raw_tex_bytes, compile_tex_document, CompileConfig, CompiledPdf, SecureTempDir,
    GLADIUS_DRAW_LUA, GLADIUS_SHEET_CLS,
};
pub use escape::{contains_cjk, encode_tex_clamped, encode_tex_text};
pub use extras::build_sheet_extras;
/// Cross-lens comparison API re-exported from `pcgen-engine-core`.
pub use pcgen_engine_core::lens_diff;
pub use sha256::{pdf_trailer_id_hex, sha256_bytes, sha256_hex};
pub use view_model::{
    ArcanistRackView, ChargeSlotView, CurrencyPurse, DomainSection, FcbProgressView,
    FeatureTreeEntry, MechanismCardView, SheetExtras, SheetViewModel, SituationalSkillMod,
    SubordinateStratumView,
};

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
    /// Print-friendly pure white background (`#FFFFFF`) with crisp obsidian & muted slate rules.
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TexExportConfig {
    #[serde(default)]
    pub theme: SheetTheme,
    #[serde(default = "default_include_chronicle")]
    pub include_chronicle: bool,
}

const fn default_include_chronicle() -> bool {
    true
}

impl Default for TexExportConfig {
    fn default() -> Self {
        Self {
            theme: SheetTheme::default(),
            include_chronicle: true,
        }
    }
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
    #[error("sandbox I/O error during {context}: {message}")]
    Io { context: String, message: String },
    #[error("failed to invoke LuaLaTeX binary `{binary}`: {message}")]
    CompilerSpawn { binary: String, message: String },
    #[error("LuaLaTeX compilation failed (exit code {exit_code:?}):\n{log_excerpt}")]
    CompilationFailed {
        exit_code: Option<i32>,
        log_excerpt: String,
    },
    #[error("invalid PDF output: {0}")]
    InvalidPdfOutput(String),
}

/// Escape user-controlled text so TeX control sequences and active characters
/// cannot break out into macro expansion or Lua execution.
pub fn escape_tex(raw: &str) -> String {
    encode_tex_text(raw)
}

/// Render a complete 4-page BG3-inspired Neo-Arcane or Ink-Saver `.tex` folio
/// from a [`CharacterSnapshot`] and [`RuleLens`].
pub fn render_sheet(
    snapshot: &CharacterSnapshot,
    lens: &RuleLens,
    config: &TexExportConfig,
) -> Result<TexDocument, TexError> {
    render_sheet_with_extras(snapshot, lens, config, &SheetExtras::default())
}

/// Render a complete 4-page `.tex` folio enriched with optional structured
/// [`SheetExtras`] (multi-modal [`pcgen_core::weapon_modes::WeaponSpec`]s,
/// [`pcgen_core::facet_mask::CutSpec`] projections, `ArcanistHybrid` racks,
/// `SlotTree` features, coinage/charges, 3-stratum subordinates, and `BuildHistory`).
pub fn render_sheet_with_extras(
    snapshot: &CharacterSnapshot,
    lens: &RuleLens,
    config: &TexExportConfig,
    extras: &SheetExtras,
) -> Result<TexDocument, TexError> {
    if snapshot.name.trim().is_empty() {
        return Err(TexError::MissingCharacterName);
    }

    let vm = view_model::build_view_model(snapshot, lens, config.include_chronicle, extras);
    let body = pages::render_four_pages(&vm);
    let trailer_id = pdf_trailer_id_hex(
        format!("{}|{}|{}", config.theme.as_str(), lens.id.as_str(), body).as_bytes(),
    );

    let safe_lens = encode_tex_text(lens.id.as_str());
    let source = format!(
        "% Gladius Neo-Arcane Folio (theme={theme}, bg={bg}, lens={safe_lens})\n\
         \\documentclass[{theme}]{{gladius-sheet}}\n\
         \\pdfvariable trailerid {{[<{trailer_id}> <{trailer_id}>]}}\n\
         \\begin{{document}}\n\
         {body}\n\
         \\end{{document}}\n",
        theme = config.theme.as_str(),
        bg = config.theme.background_hex(),
    );

    Ok(TexDocument {
        theme: config.theme,
        source,
        suppressed_domains: vm.suppressed_domains,
    })
}

/// Render a minimal compilable `.tex` skeleton for layout sanity checks.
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

    let safe_name = encode_tex_text(&snapshot.name);
    let safe_lens = encode_tex_text(lens.id.as_str());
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

/// Compile a rendered [`TexDocument`] into a deterministic 4-page PDF via sandboxed LuaLaTeX.
pub fn compile_pdf(
    doc: &TexDocument,
    compile_config: &CompileConfig,
) -> Result<CompiledPdf, TexError> {
    compile_tex_document(doc, compile_config)
}

/// Render and compile a 4-page character sheet PDF in one call.
pub fn compile_sheet_pdf(
    snapshot: &CharacterSnapshot,
    lens: &RuleLens,
    export_config: &TexExportConfig,
    compile_config: &CompileConfig,
) -> Result<CompiledPdf, TexError> {
    let doc = render_sheet(snapshot, lens, export_config)?;
    compile_tex_document(&doc, compile_config)
}

/// Render and compile a 4-page character sheet PDF with [`SheetExtras`].
pub fn compile_sheet_pdf_with_extras(
    snapshot: &CharacterSnapshot,
    lens: &RuleLens,
    export_config: &TexExportConfig,
    extras: &SheetExtras,
    compile_config: &CompileConfig,
) -> Result<CompiledPdf, TexError> {
    let doc = render_sheet_with_extras(snapshot, lens, export_config, extras)?;
    compile_tex_document(&doc, compile_config)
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
