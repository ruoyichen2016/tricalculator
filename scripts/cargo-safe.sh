#!/usr/bin/env bash
# Single-flight Cargo wrapper for multi-agent workflows.
#
# Normal compilation on this host is fast and well within RAM/disk budgets; the only hazard
# in multi-agent runs is N agents spawning N concurrent `cargo` linkers simultaneously.
# Holding a single flock ensures full-speed normal Cargo builds (`jobs=8`, `rust-lld`)
# never collide across concurrent tasks.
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
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-8}"
export RUST_TEST_THREADS="${RUST_TEST_THREADS:-8}"
export RUST_MIN_STACK="${RUST_MIN_STACK:-8388608}"

mkdir -p "$ROOT/.cache/tmp"
export TMPDIR="$ROOT/.cache/tmp"

LOCK_FILE="$ROOT/.cache/cargo-build.lock"

exec 9>"$LOCK_FILE"
flock -x 9
if [[ -n "${CI:-}" ]]; then
    exec cargo "$@"
else
    exec cargo --offline "$@"
fi
