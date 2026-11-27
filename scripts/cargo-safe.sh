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

export PATH="/home/ursa/.cargo/bin:$PATH"
export CARGO_HOME="${CARGO_HOME:-/home/ursa/.cargo}"
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-8}"
export RUST_TEST_THREADS="${RUST_TEST_THREADS:-8}"
export RUST_MIN_STACK="${RUST_MIN_STACK:-8388608}"

mkdir -p "$ROOT/.cache/tmp"
export TMPDIR="$ROOT/.cache/tmp"

LOCK_FILE="$ROOT/.cache/cargo-build.lock"

exec 9>"$LOCK_FILE"
flock -x 9
exec cargo --offline "$@"
