#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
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
export PYTHONDONTWRITEBYTECODE=1

echo "==> [1/7] Checking code formatting..."
cargo fmt --all -- --check

echo "==> [2/7] Checking architectural guardrails..."
bash scripts/check_architecture.sh

echo "==> [3/7] Checking clippy lints..."
cargo clippy --workspace --all-targets -- -D warnings

echo "==> [4/7] Validating RAW TOML books and profiles..."
cargo run -q -p pcgen-import --bin pcgen-validate

echo "==> [5/7] Running workspace tests..."
cargo test --workspace

echo "==> [6/7] Testing packaging and release tooling..."
python3 scripts/test_package.py

echo "==> [7/7] Running performance and binary-size baseline smoke..."
python3 scripts/bench_baseline.py --smoke

echo "All checks passed successfully."
