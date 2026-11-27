#!/usr/bin/env bash
# Build and install rolling binaries (`dist/bin/pcgen-web` & `dist/bin/pcgen-validate`).
# Retains `target/` by default for fast normal rebuilds; pass `--clean` or `GLADIUS_CLEAN_TARGET=1`
# only when explicitly reclaiming build cache disk space.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

bash "$ROOT/scripts/cargo-safe.sh" build --release -p pcgen-import --bin pcgen-validate -p pcgen-web --bin pcgen-web
mkdir -p dist/bin
install -m755 target/release/pcgen-validate dist/bin/.pcgen-validate.new
mv -f dist/bin/.pcgen-validate.new dist/bin/pcgen-validate
install -m755 target/release/pcgen-web dist/bin/.pcgen-web.new
mv -f dist/bin/.pcgen-web.new dist/bin/pcgen-web

if [[ "${1:-}" == "--clean" || "${GLADIUS_CLEAN_TARGET:-0}" == "1" ]]; then
    bash "$ROOT/scripts/cargo-safe.sh" clean --profile release
    bash "$ROOT/scripts/cargo-safe.sh" clean --profile dev
    printf '%s\n' 'Installed dist/bin/pcgen-web & dist/bin/pcgen-validate (release); compiler caches cleaned.'
else
    printf '%s\n' 'Installed dist/bin/pcgen-web & dist/bin/pcgen-validate (release).'
fi
