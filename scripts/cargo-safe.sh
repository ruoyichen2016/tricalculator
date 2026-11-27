#!/usr/bin/env bash
# Serialized, resource-bounded Cargo wrapper for 11 GiB WSL2 environments.
#
# Prevents OOM & disk I/O storms by:
# 1. Holding an exclusive flock so concurrent shells/agents never run parallel Cargo linkers;
# 2. Keeping compiler temp files on ext4 (`.cache/tmp`) instead of RAM-backed `/tmp` tmpfs;
# 3. Enforcing `CARGO_BUILD_JOBS=2`, `RUST_TEST_THREADS=2`, and background CPU/IO scheduling.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

export PATH="/home/ursa/.cargo/bin:$PATH"
export CARGO_HOME="${CARGO_HOME:-/home/ursa/.cargo}"
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}"
export RUST_TEST_THREADS="${RUST_TEST_THREADS:-2}"
export RUST_MIN_STACK="${RUST_MIN_STACK:-8388608}"

mkdir -p "$ROOT/.cache/tmp"
export TMPDIR="$ROOT/.cache/tmp"

LOCK_FILE="$ROOT/.cache/cargo-build.lock"

run_bounded() {
    if command -v ionice >/dev/null 2>&1; then
        nice -n 10 ionice -c2 -n7 cargo --offline "$@"
    else
        nice -n 10 cargo --offline "$@"
    fi
}

exec 9>"$LOCK_FILE"
flock -x 9
run_bounded "$@"
