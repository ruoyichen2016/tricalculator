//! Walls 3 & 4 of the 4-Wall Security Sandbox: isolated `0o700` RAII `TempDir`,
//! hardened `lualatex` invocation, and deterministic FIPS 180-4 SHA-256 PDF hashing.

use crate::sha256::sha256_hex;
use crate::{SheetTheme, TexDocument, TexError};
use pcgen_engine_core::SnapshotDomain;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

/// Embedded self-contained zero-TikZ Neo-Arcane / Ink-Saver LaTeX class.
pub const GLADIUS_SHEET_CLS: &str = include_str!("../assets/gladius-sheet.cls");

/// Embedded pure PDF 1.7 Lua vector drawing and sandbox-sealing module.
pub const GLADIUS_DRAW_LUA: &str = include_str!("../assets/gladius-draw.lua");

static TEMP_DIR_SEQ: AtomicU64 = AtomicU64::new(0);

/// Compiler configuration for sandboxed LuaLaTeX PDF synthesis.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompileConfig {
    /// Path to the `lualatex` binary (defaults to `/usr/bin/lualatex`).
    pub lualatex_bin: PathBuf,
    /// Optional parent directory for the ephemeral `0o700` build sandbox.
    /// Defaults to `std::env::temp_dir()`.
    pub temp_root: Option<PathBuf>,
}

impl Default for CompileConfig {
    fn default() -> Self {
        Self {
            lualatex_bin: PathBuf::from("/usr/bin/lualatex"),
            temp_root: None,
        }
    }
}

/// Deterministic compiled PDF artifact produced by [`compile_tex_document`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledPdf {
    pub bytes: Vec<u8>,
    pub sha256_hex: String,
    pub page_count: usize,
    pub theme: SheetTheme,
    pub suppressed_domains: Vec<SnapshotDomain>,
    pub log_warnings: Vec<String>,
}

/// RAII ephemeral build directory created with strict `0o700` Unix permissions
/// and removed unconditionally on [`Drop`].
pub struct SecureTempDir {
    path: PathBuf,
}

impl SecureTempDir {
    /// Create a fresh unique directory with `0o700` permissions (zero external crates).
    pub fn create(base_root: Option<&Path>) -> Result<Self, TexError> {
        let root = base_root
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let pid = std::process::id();
        for _ in 0..64 {
            let seq = TEMP_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
            let candidate = root.join(format!("gladius-tex-{pid}-{seq}"));
            match create_dir_0700(&candidate) {
                Ok(()) => return Ok(Self { path: candidate }),
                Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(err) => {
                    return Err(TexError::Io {
                        context: "create 0o700 sandbox directory".to_string(),
                        message: err.to_string(),
                    });
                }
            }
        }
        Err(TexError::Io {
            context: "create 0o700 sandbox directory".to_string(),
            message: "exhausted unique temporary directory attempts".to_string(),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for SecureTempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[cfg(unix)]
fn create_dir_0700(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    let mut builder = fs::DirBuilder::new();
    builder.mode(0o700);
    builder.create(path)?;
    // Re-apply explicitly so process umask can never widen permissions.
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))
}

#[cfg(not(unix))]
fn create_dir_0700(path: &Path) -> std::io::Result<()> {
    fs::create_dir(path)
}

struct RawCompileOutput {
    bytes: Vec<u8>,
    page_count: Option<usize>,
    log_warnings: Vec<String>,
}

/// Compile a rendered [`TexDocument`] into a byte-deterministic PDF 1.7 document
/// inside a fresh `0o700` RAII sandbox using `lualatex`.
pub fn compile_tex_document(
    doc: &TexDocument,
    config: &CompileConfig,
) -> Result<CompiledPdf, TexError> {
    let raw = compile_raw_tex_with_pages(&doc.source, config)?;
    let digest = sha256_hex(&raw.bytes);
    let page_count = raw
        .page_count
        .unwrap_or_else(|| count_pdf_pages(&raw.bytes));
    Ok(CompiledPdf {
        bytes: raw.bytes,
        sha256_hex: digest,
        page_count,
        theme: doc.theme,
        suppressed_domains: doc.suppressed_domains.clone(),
        log_warnings: raw.log_warnings,
    })
}

/// Write `gladius-sheet.cls`, `gladius-draw.lua`, and `sheet.tex` into a fresh
/// `0o700` RAII `SecureTempDir`, invoke hardened `lualatex`, and return raw PDF bytes.
pub fn compile_raw_tex_bytes(
    tex_source: &str,
    config: &CompileConfig,
) -> Result<Vec<u8>, TexError> {
    let raw = compile_raw_tex_with_pages(tex_source, config)?;
    Ok(raw.bytes)
}

fn compile_raw_tex_with_pages(
    tex_source: &str,
    config: &CompileConfig,
) -> Result<RawCompileOutput, TexError> {
    let sandbox = SecureTempDir::create(config.temp_root.as_deref())?;
    let dir = sandbox.path();

    write_sandbox_file(&dir.join("gladius-sheet.cls"), GLADIUS_SHEET_CLS)?;
    write_sandbox_file(&dir.join("gladius-draw.lua"), GLADIUS_DRAW_LUA)?;
    write_sandbox_file(&dir.join("sheet.tex"), tex_source)?;

    let output = Command::new(&config.lualatex_bin)
        .current_dir(dir)
        .arg("--interaction=nonstopmode")
        .arg("--halt-on-error")
        .arg("--no-shell-escape")
        .arg("sheet.tex")
        // Wall 3 hardening:
        // - openin_any=r blocks dotfiles (.ssh/.bashrc/.env) while allowing TeX Live 2025
        //   luaotfload to read installed OpenType fonts & Unicode tables; Wall 2 seals all
        //   Lua globals and TeX \input/\openin/\read/\directlua/\latelua before data loads.
        // - openout_any=p forbids writing outside the 0o700 sandbox.
        // - SOURCE_DATE_EPOCH=0 + FORCE_SOURCE_DATE=1 enforce byte-deterministic PDFs.
        .env("openin_any", "r")
        .env("openout_any", "p")
        .env("SOURCE_DATE_EPOCH", "0")
        .env("FORCE_SOURCE_DATE", "1")
        .output()
        .map_err(|err| TexError::CompilerSpawn {
            binary: config.lualatex_bin.display().to_string(),
            message: err.to_string(),
        })?;

    let log_text = fs::read_to_string(dir.join("sheet.log")).ok();

    if !output.status.success() {
        let log_excerpt = log_text
            .map(|log| tail_lines(&log, 25))
            .unwrap_or_else(|| String::from_utf8_lossy(&output.stdout).into_owned());
        return Err(TexError::CompilationFailed {
            exit_code: output.status.code(),
            log_excerpt,
        });
    }

    let pdf_path = dir.join("sheet.pdf");
    let pdf_bytes = fs::read(&pdf_path).map_err(|err| TexError::Io {
        context: "read compiled sheet.pdf".to_string(),
        message: err.to_string(),
    })?;

    if !pdf_bytes.starts_with(b"%PDF-1.") {
        return Err(TexError::InvalidPdfOutput(
            "compiled output does not start with %PDF-1. header".to_string(),
        ));
    }

    let log_pages = log_text
        .as_deref()
        .and_then(parse_log_page_count)
        .or_else(|| parse_log_page_count(&String::from_utf8_lossy(&output.stdout)));
    let log_warnings = log_text
        .as_deref()
        .map(parse_log_overfull_warnings)
        .unwrap_or_default();

    Ok(RawCompileOutput {
        bytes: pdf_bytes,
        page_count: log_pages,
        log_warnings,
    })
}

/// Extract `Overfull \hbox` and `Overfull \vbox` warning lines from a LuaLaTeX log.
pub fn parse_log_overfull_warnings(log: &str) -> Vec<String> {
    log.lines()
        .map(str::trim)
        .filter(|line| line.starts_with("Overfull \\hbox") || line.starts_with("Overfull \\vbox"))
        .map(ToOwned::to_owned)
        .collect()
}

fn write_sandbox_file(path: &Path, content: &str) -> Result<(), TexError> {
    fs::write(path, content).map_err(|err| TexError::Io {
        context: format!("write sandbox file {}", path.display()),
        message: err.to_string(),
    })
}

fn tail_lines(text: &str, count: usize) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(count);
    lines[start..].join("\n")
}

/// Extract the page count from LuaHBTeX's `Output written on sheet.pdf (N page(s), ...)` log line.
pub fn parse_log_page_count(log: &str) -> Option<usize> {
    for line in log.lines().rev() {
        if let Some(rest) = line.strip_prefix("Output written on ") {
            let (_, after_paren) = rest.split_once('(')?;
            let count_token = after_paren.split_whitespace().next()?;
            if let Ok(pages) = count_token.parse::<usize>() {
                return Some(pages);
            }
        }
    }
    None
}

/// Count page objects (`/Type /Page` or `/Type/Page`, excluding `/Type /Pages`)
/// inside uncompressed PDF object dictionaries.
pub fn count_pdf_pages(pdf: &[u8]) -> usize {
    let mut count = 0usize;
    let mut idx = 0usize;
    while idx + 10 <= pdf.len() {
        if &pdf[idx..idx + 5] == b"/Type" {
            let mut pos = idx + 5;
            while pos < pdf.len() && pdf[pos].is_ascii_whitespace() {
                pos += 1;
            }
            if pos + 5 <= pdf.len() && &pdf[pos..pos + 5] == b"/Page" {
                let next = pdf.get(pos + 5).copied();
                if next != Some(b's') {
                    count += 1;
                }
                idx = pos + 5;
                continue;
            }
        }
        idx += 1;
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secure_temp_dir_has_0700_permissions_and_cleans_up_on_drop() {
        let dir_path = {
            let temp = match SecureTempDir::create(None) {
                Ok(t) => t,
                Err(err) => panic!("failed to create SecureTempDir: {err}"),
            };
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let meta = match fs::metadata(temp.path()) {
                    Ok(m) => m,
                    Err(err) => panic!("metadata failed: {err}"),
                };
                assert_eq!(meta.permissions().mode() & 0o777, 0o700);
            }
            temp.path().to_path_buf()
        };
        assert!(
            !dir_path.exists(),
            "SecureTempDir must remove directory on Drop"
        );
    }

    #[test]
    fn parse_log_page_count_reads_singular_and_plural_lualatex_summaries() {
        assert_eq!(
            parse_log_page_count("Output written on sheet.pdf (1 page, 24000 bytes).\n"),
            Some(1)
        );
        assert_eq!(
            parse_log_page_count(
                "Transcript written on sheet.log.\nOutput written on sheet.pdf (4 pages, 62411 bytes).\n"
            ),
            Some(4)
        );
        assert_eq!(parse_log_page_count("no summary line"), None);
    }

    #[test]
    fn count_pdf_pages_distinguishes_page_from_pages_dictionary() {
        let sample = b"%PDF-1.7\n1 0 obj << /Type /Pages /Count 2 >> endobj\n\
                       2 0 obj << /Type /Page /Parent 1 0 R >> endobj\n\
                       3 0 obj << /Type/Page\n /Parent 1 0 R >> endobj\n";
        assert_eq!(count_pdf_pages(sample), 2);
    }

    #[test]
    fn embedded_assets_have_zero_tikz_tcolorbox_or_esopic_dependencies() {
        for forbidden in ["tikz", "tcolorbox", "eso-pic"] {
            assert!(
                !GLADIUS_SHEET_CLS.contains(forbidden),
                "gladius-sheet.cls must not depend on {forbidden}"
            );
            assert!(
                !GLADIUS_DRAW_LUA.contains(forbidden),
                "gladius-draw.lua must not depend on {forbidden}"
            );
        }
        assert!(GLADIUS_SHEET_CLS.contains("\\AddToHook{shipout/background}"));
        assert!(GLADIUS_DRAW_LUA.contains("\\pdfextension literal"));
    }
}
