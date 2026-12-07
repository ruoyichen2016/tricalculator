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

FULL_SMOKE="${PCGEN_FULL_SMOKE:-0}"
for arg in "$@"; do
    case "$arg" in
        --full-smoke)
            FULL_SMOKE="1"
            ;;
        -h|--help)
            echo "Usage: $0 [--full-smoke]"
            exit 0
            ;;
        *)
            echo "error: unknown argument: $arg" >&2
            exit 2
            ;;
    esac
done

echo "==> [1/7] Checking code formatting..."
cargo fmt --all -- --check

echo "==> [2/7] Checking architectural guardrails..."
bash scripts/check_architecture.sh

echo "==> [3/7] Checking clippy lints (15-crate workspace)..."
cargo clippy --workspace --all-targets -- -D warnings

echo "==> [4/7] Validating RAW TOML books, lenses, and profiles..."
cargo run -q -p pcgen-import --bin pcgen-validate

echo "==> [5/7] Running 15-crate workspace tests..."
cargo test --workspace

echo "==> [6/7] Testing offline release kit packaging..."
if [[ "$FULL_SMOKE" == "1" ]]; then
    python3 scripts/test_package.py --full-smoke
else
    python3 scripts/test_package.py
fi

echo "==> [7/7] Running performance and binary-size baseline smoke..."
python3 scripts/bench_baseline.py --smoke

echo "All checks passed successfully."
