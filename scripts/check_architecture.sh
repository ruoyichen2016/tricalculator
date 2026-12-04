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

if [[ "$failures" -ne 0 ]]; then
    echo "architecture check FAILED: $failures violation(s)"
    exit 1
fi
echo "architecture check passed"
