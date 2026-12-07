#!/usr/bin/env bash
# Architecture guardrails.
#
# Enforces the dependency direction documented in ARCHITECTURE.md:
#
#     pcgen-import  ->  pcgen-ir  ->  pcgen-core  <-  pcgen-engine-core  <-  pcgen-engine  <-  pcgen-engine-cases
#                                                          ^
#                                          pcgen-builder / pcgen-cli / pcgen-output
#
# 1. pcgen-engine-core, pcgen-engine, and pcgen-engine-cases must not depend on pcgen-import in production code.
# 2. pcgen-ir must not depend on pcgen-import (no cycle).
# 2b. pcgen-engine-core, pcgen-engine, and pcgen-engine-cases must not depend on pcgen-ir: the runtime reads
#     persisted data, and the PCGen translator is a build-time concern.
# 2c. pcgen-builder, pcgen-cli, and pcgen-output must depend on pcgen-engine-core, NOT
#     on the encounter-action crate pcgen-engine or the case fixtures crate pcgen-engine-cases.
# 2d. pcgen-engine and pcgen-engine-core must NOT depend on pcgen-engine-cases in production code.
#
# `cargo tree -e normal` excludes dev/build dependencies.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
if [[ -d "${HOME:-}/.cargo/bin" ]]; then
    export PATH="${HOME}/.cargo/bin:$PATH"
fi
if [[ -z "${CARGO_HOME:-}" ]]; then
    if [[ -d "${HOME:-}/.cargo/registry" ]]; then
        export CARGO_HOME="${HOME}/.cargo"
    elif [[ -d "$ROOT/.cargo-home/registry" ]]; then
        export CARGO_HOME="$ROOT/.cargo-home"
    fi
fi

TREE_FLAGS=()
if [[ -z "${CI:-}" ]]; then
    TREE_FLAGS+=(--offline)
fi

failures=0

check_absent() {
    local crate="$1" forbidden="$2"
    local tree
    if ! tree="$(cargo tree "${TREE_FLAGS[@]}" -p "$crate" -e normal --prefix none 2>&1)"; then
        echo "FAIL  $crate: cargo tree failed:"
        echo "$tree" | head -10
        failures=$((failures + 1))
        return 0
    fi
    if [[ -z "$tree" ]]; then
        echo "FAIL  $crate: cargo tree produced no output"
        failures=$((failures + 1))
        return 0
    fi
    if grep -q "^${forbidden} " <<< "$tree"; then
        echo "FAIL  $crate production tree contains $forbidden"
        failures=$((failures + 1))
    else
        echo "OK    $crate production tree does not contain $forbidden"
    fi
}

check_present() {
    local crate="$1" required="$2"
    local tree
    if ! tree="$(cargo tree "${TREE_FLAGS[@]}" -p "$crate" -e normal --prefix none 2>&1)"; then
        echo "FAIL  $crate: cargo tree failed:"
        echo "$tree" | head -10
        failures=$((failures + 1))
        return 0
    fi
    if grep -q "^${required} " <<< "$tree"; then
        echo "OK    $crate production tree contains $required"
    else
        echo "FAIL  $crate production tree is missing $required"
        failures=$((failures + 1))
    fi
}

check_absent pcgen-engine-core pcgen-import
check_absent pcgen-engine pcgen-import
check_absent pcgen-engine-cases pcgen-import
check_absent pcgen-ir pcgen-import
# The engine reads the runtime data shape (pcgen_core::CompiledRulePack) and
# must not depend on the PCGen translator.  It used to: `CompiledRulePack`
# lived in pcgen-ir, so every engine build pulled in the .lst parser.  Moving
# the pack types to pcgen-core is what lets this check exist.
check_absent pcgen-engine-core pcgen-ir
check_absent pcgen-engine pcgen-ir
check_absent pcgen-engine-cases pcgen-ir
check_present pcgen-engine-core pcgen-core
check_present pcgen-engine pcgen-core
check_present pcgen-engine pcgen-engine-core
check_present pcgen-engine-cases pcgen-core
check_present pcgen-engine-cases pcgen-engine-core
check_present pcgen-engine-cases pcgen-engine
check_present pcgen-import pcgen-ir

# Core/encounter/cases split guardrails: builder, CLI, and output must depend only on
# pcgen-engine-core; production engine crates must never depend on pcgen-engine-cases.
check_absent pcgen-builder pcgen-engine
check_absent pcgen-cli pcgen-engine
check_absent pcgen-output pcgen-engine
check_absent pcgen-engine pcgen-engine-cases
check_absent pcgen-engine-core pcgen-engine-cases
check_absent pcgen-builder pcgen-engine-cases
check_absent pcgen-cli pcgen-engine-cases
check_absent pcgen-output pcgen-engine-cases
check_present pcgen-builder pcgen-engine-core
check_present pcgen-cli pcgen-engine-core
check_present pcgen-output pcgen-engine-core

# Leaf-crate isolation for pcgen-tex: read-only LuaLaTeX exporter depends strictly
# on pcgen-core and pcgen-engine-core, never on encounter/import/ir/output/builder/web/cli,
# and no core/engine/import/ir/output/builder crate may depend back on pcgen-tex.
check_present pcgen-tex pcgen-core
check_present pcgen-tex pcgen-engine-core
check_absent pcgen-tex pcgen-engine
check_absent pcgen-tex pcgen-engine-cases
check_absent pcgen-tex pcgen-import
check_absent pcgen-tex pcgen-ir
check_absent pcgen-tex pcgen-output
check_absent pcgen-tex pcgen-builder
check_absent pcgen-tex pcgen-web
check_absent pcgen-tex pcgen-cli
check_absent pcgen-engine pcgen-tex
check_absent pcgen-engine-core pcgen-tex
check_absent pcgen-import pcgen-tex
check_absent pcgen-ir pcgen-tex
check_absent pcgen-output pcgen-tex
check_absent pcgen-builder pcgen-tex

# 3. Engine and cases source must not branch on raw PCGen category strings; use
#    pcgen_core::EntityCategory / ChoiceKind instead.
engine_src="$(find crates/pcgen-engine-core/src crates/pcgen-engine/src crates/pcgen-engine-cases/src -name '*.rs' -print)"
if grep -nE '"RACE"|"CLASS_LEVEL"|"EQUIPMENT"|"PCSTAT"' $engine_src; then
    echo "FAIL  engine source branches on raw category strings (use EntityCategory/ChoiceKind)"
    failures=$((failures + 1))
else
    echo "OK    engine source has no raw category string branches"
fi

# 4. The draft *data* types must live in pcgen-ir, not pcgen-import.
if grep -rq 'pub struct PcgDraft' crates/pcgen-import/src; then
    echo "FAIL  pcgen-import still defines PcgDraft (move data types to pcgen-ir)"
    failures=$((failures + 1))
else
    echo "OK    PcgDraft data types live in pcgen-ir"
fi

# 5. Engine source must not interpret PCGen syntax.
#
#    The checks above are syntactic: they catch `.pcc` / `.lst` strings.  They
#    did not catch `CL`, `TL`, `classlevel(...)` and the `VAR.` target prefix,
#    which is where the two quietest defects lived — `BONUS:VAR|A,B|...` was
#    not split, and `CL` resolved to 0 for every multiclass character.  Those
#    tokens are translated at lowering now (see `pcgen_core::formula_vocab`),
#    and this check keeps them out.
#
#    The token list started as a fixed enumeration of the formula tokens that
#    had already bitten, which is why it missed the two that had not:
#    `mastervar(...)` in `evaluate_companion_formula`, and `PRETEMPLATE:` in
#    `resolve_added_domain`.  Both were live until the guard was widened to
#    cover *tag* syntax as well as formula syntax.  Enumerations do not
#    generalise; these two patterns do — a quoted `PRE*:` predicate or a
#    quoted `TAG:` is PCGen text wherever it appears.
#
#    Comments are stripped first, so the guard can still be *explained* in the
#    code it guards.  Matching is case-sensitive on purpose: the runtime
#    vocabulary `ClassLevel_*` shares a prefix with PCGen's `classlevel`, and
#    only the lowercase spelling is PCGen's.  It also keeps our own lowercase
#    output strings (`"prepared:{}"`) out of the results.
engine_tokens='classlevel|mastervar|APPLIEDAS|"VAR\.|\\bCL\\b|\\bTL\\b'
engine_tokens+='|"PRE[A-Z]+:|"ADDDOMAINS|"BONUS:|"SPELLLEVEL|"ABILITY:'
engine_hits="$(sed 's://.*::' $engine_src | grep -nE "$engine_tokens" || true)"
if [[ -n "$engine_hits" ]]; then
    echo "FAIL  engine source interprets PCGen syntax:"
    echo "$engine_hits" | head -10
    echo "      translate it at lowering (pcgen_core::formula_vocab) instead"
    failures=$((failures + 1))
else
    echo "OK    engine source has no PCGen syntax"
fi

# 6. Core-purity guardrail: zero `"ext:` literals or concrete `ext:<pack>:`
#    symbols may appear in production crate sources (`crates/*/src`), anywhere
#    in `crates/pcgen-core/src`, or anywhere in core `data/`.
#
#    Outside `pcgen-core`, `#[cfg(test)]` skipping is strictly scoped to the
#    annotated item (`mod tests;` ends at `;`; `fn ... { ... }` / `mod tests { ... }`
#    ends at its matching `}` with full string/char/comment awareness), and pure
#    test-module files (`*/tests.rs` or `*/tests/*.rs`) are excluded so non-trailing
#    `#[cfg(test)]` declarations never blind subsequent production code.
ext_hits="$(python3 - <<'PY'
import pathlib, re

EXT_RE = re.compile(r'"ext:|(?:^|[^A-Za-z0-9_])ext:[A-Za-z0-9_-]+:')
CFG_TEST_RE = re.compile(r'#\[\s*cfg\s*\(\s*test\s*\)\s*\]')

def strip_comments_and_cfg_test(src: str, skip_cfg_test: bool) -> list[tuple[int, str]]:
    """Return (1-based line_no, code_without_comments) for every non-skipped line."""
    n = len(src)
    i = 0
    line_no = 1
    out_chars: list[str] = []
    # State machine for scoped #[cfg(test)] skipping:
    # 0 = normal, 1 = waiting for item start (; or {), 2 = inside item { ... }
    skip_state = 0
    skip_brace_depth = 0
    skip_bracket_depth = 0
    block_comment_depth = 0

    def emit(ch: str):
        if ch == '\n':
            out_chars.append('\n')
        elif skip_state == 0:
            out_chars.append(ch)
        else:
            out_chars.append(' ')

    while i < n:
        ch = src[i]

        # Nested Rust block comments /* ... */
        if block_comment_depth > 0:
            if ch == '/' and i + 1 < n and src[i + 1] == '*':
                block_comment_depth += 1
                emit(' '); emit(' ')
                i += 2
            elif ch == '*' and i + 1 < n and src[i + 1] == '/':
                block_comment_depth -= 1
                emit(' '); emit(' ')
                i += 2
            else:
                emit('\n' if ch == '\n' else ' ')
                if ch == '\n':
                    line_no += 1
                i += 1
            continue

        # Line comment // ...
        if ch == '/' and i + 1 < n and src[i + 1] == '/':
            while i < n and src[i] != '\n':
                emit(' ')
                i += 1
            continue

        # Block comment start /*
        if ch == '/' and i + 1 < n and src[i + 1] == '*':
            block_comment_depth = 1
            emit(' '); emit(' ')
            i += 2
            continue

        # Raw string literal: r"...", r#"..."#, br"...", cr"..."
        if ch in ('r', 'b', 'c'):
            j = i
            if ch in ('b', 'c') and j + 1 < n and src[j + 1] == 'r':
                j += 1
            if src[j] == 'r' and (i == 0 or not (src[i - 1].isalnum() or src[i - 1] == '_')):
                k = j + 1
                while k < n and src[k] == '#':
                    k += 1
                if k < n and src[k] == '"':
                    hashes = k - (j + 1)
                    end_delim = '"' + ('#' * hashes)
                    # Emit prefix + opening delimiter
                    for p in range(i, k + 1):
                        emit(src[p])
                    i = k + 1
                    while i < n:
                        if src.startswith(end_delim, i):
                            for p in range(i, i + len(end_delim)):
                                emit(src[p])
                            i += len(end_delim)
                            break
                        if src[i] == '\n':
                            line_no += 1
                        emit(src[i])
                        i += 1
                    continue

        # Normal string literal "..."
        if ch == '"':
            emit(ch)
            i += 1
            while i < n:
                c = src[i]
                emit(c)
                if c == '\\' and i + 1 < n:
                    i += 1
                    if src[i] == '\n':
                        line_no += 1
                    emit(src[i])
                    i += 1
                    continue
                if c == '\n':
                    line_no += 1
                i += 1
                if c == '"':
                    break
            continue

        # Char literal ('a', '\n', '\x7f', '\u{...}') vs lifetime ('a)
        if ch == "'":
            if i + 1 < n and src[i + 1] == '\\':
                # Escaped char literal ends at next unescaped '
                emit(ch)
                i += 1
                emit(src[i])
                i += 1
                while i < n and src[i] != "'" and src[i] != '\n':
                    emit(src[i])
                    i += 1
                if i < n and src[i] == "'":
                    emit(src[i])
                    i += 1
                continue
            elif i + 2 < n and src[i + 2] == "'" and src[i + 1] != '\n':
                emit(src[i]); emit(src[i + 1]); emit(src[i + 2])
                i += 3
                continue

        # Detect #[cfg(test)] attribute when skipping is enabled
        if skip_cfg_test and skip_state == 0 and ch == '#':
            m = CFG_TEST_RE.match(src, i)
            if m:
                skip_state = 1
                for p in range(i, m.end()):
                    if src[p] == '\n':
                        line_no += 1
                        out_chars.append('\n')
                    else:
                        out_chars.append(' ')
                i = m.end()
                continue

        if skip_state == 1:
            if ch == '[':
                skip_bracket_depth += 1
            elif ch == ']' and skip_bracket_depth > 0:
                skip_bracket_depth -= 1
            elif skip_bracket_depth == 0 and ch == ';':
                emit(' ')
                skip_state = 0
                i += 1
                continue
            elif skip_bracket_depth == 0 and ch == '{':
                emit(' ')
                skip_state = 2
                skip_brace_depth = 1
                i += 1
                continue
        elif skip_state == 2:
            if ch == '{':
                skip_brace_depth += 1
            elif ch == '}':
                skip_brace_depth -= 1
                if skip_brace_depth == 0:
                    skip_state = 0

        if ch == '\n':
            line_no += 1
        emit(ch)
        i += 1

    cleaned_lines = ''.join(out_chars).splitlines()
    return [(idx + 1, line) for idx, line in enumerate(cleaned_lines)]

hits: list[str] = []
crates_dir = pathlib.Path("crates")
for rs_file in sorted(crates_dir.glob("*/src/**/*.rs")):
    rel = rs_file.as_posix()
    in_core = rel.startswith("crates/pcgen-core/src/")
    if not in_core and (rs_file.name == "tests.rs" or "/tests/" in rel):
        continue
    raw = rs_file.read_text(encoding="utf-8", errors="replace")
    raw_lines = raw.splitlines()
    for line_no, cleaned in strip_comments_and_cfg_test(raw, skip_cfg_test=not in_core):
        if EXT_RE.search(cleaned):
            orig = raw_lines[line_no - 1] if line_no - 1 < len(raw_lines) else cleaned
            hits.append(f"{rel}:{line_no}:{orig}")

data_dir = pathlib.Path("data")
if data_dir.is_dir():
    for path in sorted(data_dir.rglob("*")):
        if not path.is_file():
            continue
        text = path.read_text(encoding="utf-8", errors="replace")
        for line_no, line in enumerate(text.splitlines(), 1):
            if EXT_RE.search(line):
                hits.append(f"{path.as_posix()}:{line_no}:{line}")

for hit in hits:
    print(hit)
PY
)"

if [[ -n "$ext_hits" ]]; then
    echo "FAIL  core crates/data contain external extension ('ext:') references:"
    echo "$ext_hits" | head -10
    echo "      external extension definitions belong exclusively under extensions/<pack_id>/"
    failures=$((failures + 1))
else
    echo "OK    core crates and data have zero ext: references"
fi

# 7. Externalized legacy save migration guardrail: legacy save conversion and
#    retired-field inheritance belong exclusively in `pcgen-save-migrate`.
#    Core, engine, builder, output, tex, and import crates must stay 100% pure
#    current-schema crates with zero dependency on `pcgen-save-migrate` and zero
#    `LEGACY_SAVE_SCHEMA` / `upcast_legacy_class_play` symbols.
pure_schema_crates=(
    pcgen-core
    pcgen-engine-core
    pcgen-engine
    pcgen-builder
    pcgen-output
    pcgen-tex
    pcgen-import
)

check_present pcgen-save-migrate pcgen-core
check_present pcgen-save-migrate pcgen-engine-core
check_present pcgen-save-migrate pcgen-builder
check_absent pcgen-save-migrate pcgen-engine
check_absent pcgen-save-migrate pcgen-engine-cases
check_absent pcgen-save-migrate pcgen-import
check_absent pcgen-save-migrate pcgen-ir
check_absent pcgen-save-migrate pcgen-tex
check_absent pcgen-save-migrate pcgen-web
check_absent pcgen-save-migrate pcgen-cli

for crate in "${pure_schema_crates[@]}"; do
    check_absent "$crate" pcgen-save-migrate
done

migrate_manifest_hits="$(grep -n 'pcgen-save-migrate' \
    crates/pcgen-core/Cargo.toml \
    crates/pcgen-engine-core/Cargo.toml \
    crates/pcgen-engine/Cargo.toml \
    crates/pcgen-builder/Cargo.toml \
    crates/pcgen-output/Cargo.toml \
    crates/pcgen-tex/Cargo.toml \
    crates/pcgen-import/Cargo.toml || true)"
if [[ -n "$migrate_manifest_hits" ]]; then
    echo "FAIL  pure current-schema crate Cargo.toml depends on pcgen-save-migrate:"
    echo "$migrate_manifest_hits"
    failures=$((failures + 1))
else
    echo "OK    pure current-schema crate manifests have zero pcgen-save-migrate dependencies"
fi

legacy_save_src_hits="$(grep -rnE '\b(LEGACY_SAVE_SCHEMA|upcast_legacy_class_play)\b' \
    crates/pcgen-core/src \
    crates/pcgen-engine-core/src \
    crates/pcgen-engine/src \
    crates/pcgen-builder/src \
    crates/pcgen-output/src \
    crates/pcgen-tex/src \
    crates/pcgen-import/src || true)"
if [[ -n "$legacy_save_src_hits" ]]; then
    echo "FAIL  pure current-schema crate sources define/reference legacy save upcasting:"
    echo "$legacy_save_src_hits" | head -10
    echo "      move all legacy save migration code into crates/pcgen-save-migrate/"
    failures=$((failures + 1))
else
    echo "OK    pure current-schema crate sources have zero LEGACY_SAVE_SCHEMA or upcast_legacy_class_play symbols"
fi

if [[ "$failures" -ne 0 ]]; then
    echo "architecture check FAILED: $failures violation(s)"
    exit 1
fi
echo "architecture check passed"
