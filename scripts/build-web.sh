#!/usr/bin/env bash
# Install the rolling executable and discard disposable compiler output.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --offline --release -p pcgen-web
mkdir -p dist/bin
install -m755 target/release/pcgen-web dist/bin/.pcgen-web.new
mv -f dist/bin/.pcgen-web.new dist/bin/pcgen-web
cargo clean --profile release
cargo clean --profile dev
printf '%s\n' 'Installed dist/bin/pcgen-web (release); compiler caches removed.'
