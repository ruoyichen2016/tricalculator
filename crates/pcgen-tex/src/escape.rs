//! Wall 1 of the 4-Wall Security Sandbox: single-pass TeX/Lua text escaping.
//!
//! Every user-controlled or rule-pack-derived string entering a generated `.tex`
//! document MUST pass through [`encode_tex_text`]. The encoder runs in a single
//! pass over UTF-8 scalar values so it can never be fooled by nested sequences
//! (e.g., `^^5cinput`, `\\directlua`, or bracket-argument breakouts).

/// Single-pass TeX text escaper neutralizing control sequences, active tokens,
/// optional-argument brackets, `^^` hex-escape prefixes, and ASCII/C1 control bytes.
///
/// Transformations performed in one pass:
/// - `\` -> `\textbackslash{}`
/// - `{` -> `\{`, `}` -> `\}`
/// - `$` -> `\$`, `&` -> `\&`, `#` -> `\#`, `%` -> `\%`, `_` -> `\_`
/// - `^` -> `\textasciicircum{}` (breaks every `^^xx` / `^^^^xxxx` TeX hex escape!)
/// - `~` -> `\textasciitilde{}`
/// - `[` -> `{[}`, `]` -> `{]}` (prevents optional-argument breakout in `\\` and macros)
/// - `\t`, `\n`, `\r` -> single space `' '` (prevents `\par` blank-line injection)
/// - All other ASCII control bytes (`0x00..=0x1F`, `0x7F` DEL), C1 controls
///   (`\u{0080}..=\u{009F}`), and Unicode line/paragraph separators (`\u{2028}`,
///   `\u{2029}`) are stripped completely.
/// - Valid UTF-8 (including Latin diacritics, CJK ideographs, Greek, and symbols)
///   passes through untouched for LuaLaTeX OpenType shaping.
pub fn encode_tex_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len().saturating_add(16));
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
            '[' => out.push_str("{[}"),
            ']' => out.push_str("{]}"),
            '\t' | '\n' | '\r' => out.push(' '),
            '\x00'..='\x1F' | '\x7F' | '\u{0080}'..='\u{009F}' | '\u{2028}' | '\u{2029}' => {}
            other => out.push(other),
        }
    }
    out
}

/// Encode text and truncate gracefully to at most `max_chars` Unicode scalar values
/// (adding a typographic ellipsis `…` if truncated) before single-pass TeX escaping.
pub fn encode_tex_clamped(raw: &str, max_chars: usize) -> String {
    let trimmed = raw.trim();
    if max_chars == 0 {
        return String::new();
    }
    let mut cut_byte = None;
    for (count, (idx, _)) in trimmed.char_indices().enumerate() {
        if count == max_chars {
            cut_byte = Some(idx);
            break;
        }
    }
    match cut_byte {
        Some(idx) => {
            let mut shortened = String::with_capacity(idx + 3);
            shortened.push_str(&trimmed[..idx]);
            shortened.push('…');
            encode_tex_text(&shortened)
        }
        None => encode_tex_text(trimmed),
    }
}

/// Format a signed integer modifier (`+3`, `-1`, `+0`) with TeX-safe ASCII minus/plus.
pub fn format_signed(value: i32) -> String {
    if value >= 0 {
        format!("+{value}")
    } else {
        format!("{value}")
    }
}

/// Returns `true` if `text` contains any CJK Unified Ideograph, Hiragana, Katakana,
/// Hangul, or CJK punctuation scalar value (useful for telemetry and CJK test assertions).
pub fn contains_cjk(text: &str) -> bool {
    text.chars().any(is_cjk_char)
}

const fn is_cjk_char(ch: char) -> bool {
    let cp = ch as u32;
    matches!(
        cp,
        0x3000..=0x30FF
            | 0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xAC00..=0xD7AF
            | 0xF900..=0xFAFF
            | 0xFF00..=0xFFEF
            | 0x20000..=0x2A6DF
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_all_tex_specials_and_brackets_in_single_pass() {
        let input = r"\input{/etc/passwd} $100% & #_~ ^ [opt] {grp}";
        let escaped = encode_tex_text(input);
        assert!(!escaped.contains("\\input"));
        assert!(escaped.contains("\\textbackslash{}input\\{/etc/passwd\\}"));
        assert!(escaped.contains("\\$100\\% \\& \\#\\_\\textasciitilde{}"));
        assert!(escaped.contains("\\textasciicircum{}"));
        assert!(escaped.contains("{[}opt{]}"));
        assert!(escaped.contains("\\{grp\\}"));
    }

    #[test]
    fn neutralizes_double_caret_hex_escapes_and_directlua() {
        let payloads = [
            "^^5cinput{/etc/passwd}",
            "^^^^005cdirectlua{os.execute('id')}",
            "\\directlua{os.execute(\"id\")}",
            "^^7f^^00^^0a",
        ];
        for payload in payloads {
            let escaped = encode_tex_text(payload);
            assert!(!escaped.contains("^^"), "raw ^^ survived in: {escaped}");
            assert!(
                !escaped.contains("\\directlua"),
                "\\directlua survived in: {escaped}"
            );
            assert!(
                !escaped.contains("\\input"),
                "\\input survived in: {escaped}"
            );
        }
    }

    #[test]
    fn strips_ascii_control_bytes_del_and_prevents_par_injection() {
        let raw = "Line1\x00\x07\x1B\x7F\n\nLine2\r\tEnd\u{0085}\u{2028}";
        let escaped = encode_tex_text(raw);
        assert!(!escaped.contains('\x00'));
        assert!(!escaped.contains('\x07'));
        assert!(!escaped.contains('\x1B'));
        assert!(!escaped.contains('\x7F'));
        assert!(!escaped.contains('\n'));
        assert!(!escaped.contains('\r'));
        assert!(!escaped.contains('\u{0085}'));
        assert!(!escaped.contains('\u{2028}'));
        assert_eq!(escaped, "Line1  Line2  End");
    }

    #[test]
    fn preserves_utf8_and_detects_cjk_glyphs() {
        let cjk = "苍穹圣骑士 — Valeros";
        assert!(contains_cjk(cjk));
        assert!(!contains_cjk("Valeros the Bold"));
        assert_eq!(encode_tex_text(cjk), cjk);
    }

    #[test]
    fn clamped_encoding_truncates_utf8_safely() {
        let clamped = encode_tex_clamped("苍穹圣骑士\\input", 4);
        assert_eq!(clamped, "苍穹圣骑…");
        assert_eq!(encode_tex_clamped("ok", 10), "ok");
    }
}
