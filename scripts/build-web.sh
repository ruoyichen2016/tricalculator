#!/usr/bin/env bash
# Install the rolling executables using resource-bounded Cargo (`scripts/cargo-safe.sh`).
# Set `GLADIUS_KEEP_TARGET=1` during iterative multi-step work to avoid wiping `target/`
# and triggering multi-GB rebuild write amplification.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

bash "$ROOT/scripts/cargo-safe.sh" build --release -p pcgen-import --bin pcgen-validate -p pcgen-web --bin pcgen-web
mkdir -p dist/bin
install -m755 target/release/pcgen-validate dist/bin/.pcgen-validate.new
mv -f dist/bin/.pcgen-validate.new dist/bin/pcgen-validate
install -m755 target/release/pcgen-web dist/bin/.pcgen-web.new
mv -f dist/bin/.pcgen-web.new dist/bin/pcgen-web

if [[ "${GLADIUS_KEEP_TARGET:-0}" != "1" ]]; then
    bash "$ROOT/scripts/cargo-safe.sh" clean --profile release
    bash "$ROOT/scripts/cargo-safe.sh" clean --profile dev
    printf '%s\n' 'Installed dist/bin/pcgen-web & dist/bin/pcgen-validate (release); compiler caches removed.'
else
    printf '%s\n' 'Installed dist/bin/pcgen-web & dist/bin/pcgen-validate (release); target/ retained (GLADIUS_KEEP_TARGET=1).'
fi
