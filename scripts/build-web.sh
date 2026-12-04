#!/usr/bin/env bash
# Build and install rolling binaries (`dist/bin/pcgen-web` & `dist/bin/pcgen-validate`).
# Uses Cargo `release` profile by default; pass `--dist` (or set `GLADIUS_PROFILE=dist`) to build
# with `[profile.dist]` (`opt-level = "s"`, ThinLTO, single codegen unit). Retains `target/` by default for fast
# normal rebuilds; pass `--clean` or `GLADIUS_CLEAN_TARGET=1` only when explicitly reclaiming
# build cache disk space.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

PROFILE="${GLADIUS_PROFILE:-release}"
CLEAN_TARGET="${GLADIUS_CLEAN_TARGET:-0}"

for arg in "$@"; do
    case "$arg" in
        --dist)
            PROFILE="dist"
            ;;
        --release)
            PROFILE="release"
            ;;
        --clean)
            CLEAN_TARGET="1"
            ;;
        *)
            printf 'Usage: %s [--dist|--release] [--clean]\n' "$0" >&2
            exit 2
            ;;
    esac
done

case "$PROFILE" in
    release)
        CARGO_PROFILE_ARGS=(--release)
        TARGET_DIR="target/release"
        ;;
    dist)
        CARGO_PROFILE_ARGS=(--profile dist)
        TARGET_DIR="target/dist"
        ;;
    *)
        printf 'Unsupported GLADIUS_PROFILE=%s (expected release or dist)\n' "$PROFILE" >&2
        exit 2
        ;;
esac

bash "$ROOT/scripts/cargo-safe.sh" build "${CARGO_PROFILE_ARGS[@]}" \
    -p pcgen-import --bin pcgen-validate \
    -p pcgen-web --bin pcgen-web
mkdir -p dist/bin
install -m755 "$TARGET_DIR/pcgen-validate" dist/bin/.pcgen-validate.new
mv -f dist/bin/.pcgen-validate.new dist/bin/pcgen-validate
install -m755 "$TARGET_DIR/pcgen-web" dist/bin/.pcgen-web.new
mv -f dist/bin/.pcgen-web.new dist/bin/pcgen-web

if [[ "$CLEAN_TARGET" == "1" ]]; then
    bash "$ROOT/scripts/cargo-safe.sh" clean --profile "$PROFILE"
    bash "$ROOT/scripts/cargo-safe.sh" clean --profile dev
    printf 'Installed dist/bin/pcgen-web & dist/bin/pcgen-validate (%s); compiler caches cleaned.\n' "$PROFILE"
else
    printf 'Installed dist/bin/pcgen-web & dist/bin/pcgen-validate (%s).\n' "$PROFILE"
fi
