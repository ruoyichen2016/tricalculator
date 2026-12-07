#!/usr/bin/env python3
"""Assemble a self-contained offline pcgen-rust / Gladius release kit."""

from __future__ import annotations

import argparse
import datetime as dt
import hashlib
import json
import os
import platform
import re
import shutil
import stat
import subprocess
import sys
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
GLADPK03_MAGIC = b"GLADPK03"
OFFLINE_LAUNCHER_NAME = "run-offline.sh"
BETA_CHECKLIST_NAME = "BETA_READINESS_CHECKLIST.md"

KIT_BINARIES: tuple[tuple[str, str, str], ...] = (
    ("pcgen-web", "pcgen-web", "local zero-JS character builder web server"),
    ("pcgen-cli", "pcgen", "CLI character builder, play ledger, and batch exporter"),
    ("pcgen-save-migrate", "pcgen-save-migrate", "legacy save schema upcaster"),
    ("pcgen-import", "pcgen-validate", "RAW TOML and portable .gladpack validator/precompiler"),
)

RAW_TOML_DIRS: tuple[str, ...] = (
    "data/books",
    "data/lenses",
    "data/profiles",
    "data/catalog",
    "data/conversions",
)

REQUIRED_OFFLINE_LENSES: tuple[str, ...] = (
    "data/lenses/dnd30.toml",
    "data/lenses/dnd35.toml",
    "data/lenses/pf1_core.toml",
    "data/lenses/pf1_unchained.toml",
)

REQUIRED_OFFLINE_BOOKS: tuple[str, ...] = (
    "data/books/pf1_crb",
    "data/books/pf1_advanced",
)

REQUIRED_OFFLINE_PROFILES: tuple[str, ...] = (
    "data/profiles/wotc_official.toml",
    "data/profiles/pf1_core.toml",
)


def workspace_version() -> str:
    text = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    match = re.search(r'^version\s*=\s*"([^"]+)"', text, re.MULTILINE)
    return match.group(1) if match else "0.0.0"


def has_dist_profile() -> bool:
    text = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    return re.search(r"^\[profile\.dist\]\s*$", text, re.MULTILINE) is not None


def cargo_env() -> dict[str, str]:
    env = os.environ.copy()
    if not env.get("CARGO_HOME") and (ROOT / ".cargo-home").is_dir():
        env["CARGO_HOME"] = str(ROOT / ".cargo-home")
    return env


def default_platform_tag() -> str:
    system = platform.system().lower()
    if system.startswith("win"):
        os_tag = "windows"
    elif system == "darwin":
        os_tag = "macos"
    else:
        os_tag = system or sys.platform

    machine = platform.machine().lower()
    arch_map = {
        "amd64": "x86_64",
        "x86_64": "x86_64",
        "x64": "x86_64",
        "arm64": "aarch64",
        "aarch64": "aarch64",
    }
    arch_tag = arch_map.get(machine, machine or "unknown")
    return f"{os_tag}-{arch_tag}"


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def run(command: list[str], dry_run: bool, env: dict[str, str] | None = None) -> None:
    print("+", " ".join(command))
    if dry_run:
        return
    subprocess.run(command, cwd=ROOT, env=env, check=True)


def exe_name(stem: str) -> str:
    return f"{stem}.exe" if os.name == "nt" else stem


def binary_name() -> str:
    return exe_name("pcgen-web")


def cargo_profile_flags(profile: str) -> list[str]:
    if profile == "release":
        return ["--release"]
    return ["--profile", profile]


def resolve_profile(explicit_profile: str | None, skip_build: bool, dry_run: bool) -> str:
    if explicit_profile is not None:
        return explicit_profile

    preferred = "dist"
    if not skip_build:
        if has_dist_profile():
            return preferred
        print(
            "note: [profile.dist] not found in Cargo.toml; falling back to --profile release",
            file=sys.stderr,
        )
        return "release"

    if not dry_run:
        dist_bin = ROOT / "target" / "dist" / binary_name()
        release_bin = ROOT / "target" / "release" / binary_name()
        if not dist_bin.exists() and release_bin.exists():
            print(
                f"note: {dist_bin} not found; falling back to {release_bin}",
                file=sys.stderr,
            )
            return "release"
    return preferred


def resolve_kit_binary(
    bin_stem: str,
    profile: str,
    skip_build: bool,
    dry_run: bool,
) -> Path:
    name = exe_name(bin_stem)
    primary = ROOT / "target" / profile / name
    if dry_run or primary.is_file():
        return primary
    if skip_build:
        for candidate in (
            ROOT / "dist" / "bin" / name,
            ROOT / "target" / "dist" / name,
            ROOT / "target" / "release" / name,
            ROOT / "target" / "debug" / name,
        ):
            if candidate.is_file():
                print(
                    f"note: using existing {candidate} for {bin_stem}",
                    file=sys.stderr,
                )
                return candidate
    return primary


def stage_kit_binaries(
    out: Path,
    profile: str,
    skip_build: bool,
    dry_run: bool,
) -> tuple[dict[str, dict[str, Any]], Path]:
    packaged: dict[str, dict[str, Any]] = {}
    validate_bin = ROOT / "target" / profile / exe_name("pcgen-validate")

    for crate_name, bin_stem, description in KIT_BINARIES:
        src = resolve_kit_binary(bin_stem, profile, skip_build, dry_run)
        dst = out / exe_name(bin_stem)
        print(f"binary: {dst.name} ({crate_name})")
        if not dry_run:
            if not src.is_file():
                raise SystemExit(
                    f"missing {profile} binary for {crate_name}: {src}\n"
                    f"build it with: cargo build {' '.join(cargo_profile_flags(profile))} "
                    f"-p {crate_name} --bin {bin_stem}"
                )
            shutil.copy2(src, dst)
            if os.name != "nt":
                dst.chmod(dst.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)
            packaged[bin_stem] = {
                "crate": crate_name,
                "file": dst.name,
                "description": description,
                "bytes": dst.stat().st_size,
                "sha256": sha256(dst),
            }
            if bin_stem == "pcgen-validate":
                validate_bin = dst
        elif bin_stem == "pcgen-validate":
            validate_bin = src

    return packaged, validate_bin


def copy_raw_toml(out: Path, dry_run: bool) -> list[str]:
    missing_dirs = [rel for rel in RAW_TOML_DIRS if not (ROOT / rel).is_dir()]
    if missing_dirs:
        raise SystemExit(f"missing self-contained RAW TOML directories: {missing_dirs}")

    missing_lenses = [rel for rel in REQUIRED_OFFLINE_LENSES if not (ROOT / rel).is_file()]
    if missing_lenses:
        raise SystemExit(f"missing required lens TOML files: {missing_lenses}")

    missing_books = [rel for rel in REQUIRED_OFFLINE_BOOKS if not (ROOT / rel).is_dir()]
    if missing_books:
        raise SystemExit(f"missing required PF1 corpus directories: {missing_books}")

    missing_profiles = [rel for rel in REQUIRED_OFFLINE_PROFILES if not (ROOT / rel).is_file()]
    if missing_profiles:
        raise SystemExit(f"missing required RAW TOML profiles: {missing_profiles}")

    profiles = sorted(
        f"data/profiles/{p.name}"
        for p in (ROOT / "data" / "profiles").glob("*.toml")
        if p.is_file()
    )
    for rel in RAW_TOML_DIRS:
        src = ROOT / rel
        dst = out / rel
        print(f"raw-toml: {rel}")
        if not dry_run:
            if dst.exists():
                shutil.rmtree(dst)
            dst.parent.mkdir(parents=True, exist_ok=True)
            ignore = shutil.ignore_patterns("*.gladpack") if rel == "data/profiles" else None
            shutil.copytree(src, dst, ignore=ignore)

    for rel in REQUIRED_OFFLINE_BOOKS:
        print(f"pf1-corpus: {rel}")
        if not dry_run and not (out / rel).is_dir():
            raise SystemExit(f"staged PF1 corpus directory missing: {out / rel}")

    return profiles


def precompile_gladpacks(
    out: Path,
    raw_toml_profiles: list[str],
    validate_bin: Path,
    dry_run: bool,
) -> list[str]:
    expected = [
        Path(rel).with_suffix(".gladpack").as_posix()
        for rel in raw_toml_profiles
    ]
    profiles_dir = out / "data" / "profiles"
    command = [str(validate_bin), "--precompile-dir", str(profiles_dir)]
    if not dry_run and not validate_bin.is_file():
        raise SystemExit(
            f"missing pcgen-validate binary for .gladpack precompilation: {validate_bin}\n"
            "build it with: cargo build --profile dist -p pcgen-import --bin pcgen-validate "
            "(or pass --no-precompile)"
        )
    run(command, dry_run)
    for rel in expected:
        print(f"gladpack: {rel}")
        if not dry_run:
            snap = out / rel
            if not snap.is_file() or snap.stat().st_size <= len(GLADPK03_MAGIC):
                raise SystemExit(f"expected precompiled portable snapshot missing or empty: {snap}")
            with snap.open("rb") as handle:
                magic = handle.read(len(GLADPK03_MAGIC))
            if magic != GLADPK03_MAGIC:
                raise SystemExit(
                    f"unexpected .gladpack magic in {snap}: got {magic!r}, expected {GLADPK03_MAGIC!r}"
                )

    for required in (
        "data/profiles/wotc_official.gladpack",
        "data/profiles/pf1_core.gladpack",
    ):
        if required not in expected:
            raise SystemExit(f"required portable snapshot missing from profile set: {required}")

    return expected


def write_offline_launcher(out: Path, dry_run: bool) -> None:
    print(f"launcher: {OFFLINE_LAUNCHER_NAME}")
    if dry_run:
        return

    script = """#!/usr/bin/env bash
# Offline launcher and self-diagnostics entrypoint for the Gladius release kit.
# Runs fully offline using bundled portable GLADPK03 .gladpack snapshots.
set -euo pipefail

APP_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
export PCGEN_PACK_CACHE_DIR="${PCGEN_PACK_CACHE_DIR:-off}"

WEB_BIN="$APP_ROOT/pcgen-web"
CLI_BIN="$APP_ROOT/pcgen"
MIGRATE_BIN="$APP_ROOT/pcgen-save-migrate"
VALIDATE_BIN="$APP_ROOT/pcgen-validate"

run_diagnostics() {
    echo "Gladius offline bundle diagnostics"
    echo "  bundle root:          $APP_ROOT"
    echo "  PCGEN_PACK_CACHE_DIR: $PCGEN_PACK_CACHE_DIR"

    for bin in "$WEB_BIN" "$CLI_BIN" "$MIGRATE_BIN" "$VALIDATE_BIN"; do
        if [[ ! -x "$bin" ]]; then
            echo "ERROR: missing or non-executable binary: $bin" >&2
            exit 1
        fi
        "$bin" --help >/dev/null
    done

    for req in \
        "$APP_ROOT/release.json" \
        "$APP_ROOT/BETA_READINESS_CHECKLIST.md" \
        "$APP_ROOT/data/lenses/dnd35.toml" \
        "$APP_ROOT/data/lenses/pf1_core.toml" \
        "$APP_ROOT/data/profiles/wotc_official.toml" \
        "$APP_ROOT/data/profiles/wotc_official.gladpack" \
        "$APP_ROOT/data/profiles/pf1_core.toml" \
        "$APP_ROOT/data/profiles/pf1_core.gladpack"; do
        if [[ ! -f "$req" ]]; then
            echo "ERROR: missing required offline asset: $req" >&2
            exit 1
        fi
    done

    for book_dir in "$APP_ROOT/data/books/pf1_crb" "$APP_ROOT/data/books/pf1_advanced"; do
        if [[ ! -d "$book_dir" ]]; then
            echo "ERROR: missing required PF1 corpus directory: $book_dir" >&2
            exit 1
        fi
    done

    "$VALIDATE_BIN" "$APP_ROOT/data/profiles/wotc_official.toml"
    "$VALIDATE_BIN" "$APP_ROOT/data/profiles/pf1_core.toml"
    echo "offline diagnostics OK"
}

case "${1:-}" in
    --check|--diagnostics)
        run_diagnostics
        exit 0
        ;;
    -h|--help)
        cat <<'USAGE'
Usage: ./run-offline.sh [--check | --diagnostics | <pcgen-web args>...]

  --check, --diagnostics  Validate bundled binaries, lenses, PF1 corpus, and
                          portable GLADPK03 snapshots with PCGEN_PACK_CACHE_DIR=off.
  <pcgen-web args>        Start the bundled pcgen-web server fully offline
                          (set PCGEN_WEB_ADDR to override 127.0.0.1:8787).
USAGE
        exit 0
        ;;
esac

CHARACTERS="${PCGEN_CHARACTERS_ROOT:-$APP_ROOT/characters}"
mkdir -p "$CHARACTERS"
ADDR="${PCGEN_WEB_ADDR:-127.0.0.1:8787}"

echo "Gladius offline web server"
echo "  bundle root: $APP_ROOT"
echo "  characters:  $CHARACTERS"
echo "  listen addr: http://$ADDR"
echo "  health url:  http://$ADDR/api/health"
exec "$WEB_BIN" \
    --data-root "$APP_ROOT" \
    --cohort-root "$APP_ROOT" \
    --characters-root "$CHARACTERS" \
    "$@"
"""
    target = out / OFFLINE_LAUNCHER_NAME
    target.write_text(script, encoding="utf-8")
    if os.name != "nt":
        target.chmod(0o755)


def write_beta_checklist(
    out: Path,
    version: str,
    plat_tag: str,
    precompiled_gladpacks: list[str],
    dry_run: bool,
) -> None:
    print(f"checklist: {BETA_CHECKLIST_NAME}")
    if dry_run:
        return

    gladpack_lines = (
        "\n".join(f"- `{item}`" for item in precompiled_gladpacks)
        if precompiled_gladpacks
        else "- *(none — bundle was built with `--no-precompile`)*"
    )
    content = f"""# Gladius Offline Release Kit & Beta Readiness Checklist

- **Version**: `{version}`
- **Platform**: `{plat_tag}`
- **Runtime Mode**: Self-contained offline kit (zero network dependency, zero external cache required)

## 1. Bundled Components

### Binaries
- `pcgen-web` — Local zero-JS Web character builder, workbench, cross-lens comparison, FoundryVTT import/export, and LuaLaTeX sheet exporter.
- `pcgen` (`pcgen-cli`) — Command-line builder, `compare-lenses`, `import-foundry`, live encounter ledger (`play status|rest|wield|flex|aura`), and `batch-export`.
- `pcgen-save-migrate` — Standalone upcaster for legacy character saves to canonical `SAVE_SCHEMA = 3`.
- `pcgen-validate` — Offline RAW TOML book/profile validator and portable `GLADPK03` `.gladpack` precompiler.

### Rules & Lens Data
- `data/lenses/` — `dnd30.toml`, `dnd35.toml`, `pf1_core.toml`, `pf1_unchained.toml`
- `data/books/` — Complete WotC 3.5e/3.0e corpus plus Pathfinder 1e (`data/books/pf1_crb`, `data/books/pf1_advanced`)
- `data/profiles/` — `wotc_official.toml`, `wotc_canonical_35e.toml`, `bahamut_inclusive.toml`, `pf1_core.toml`, `pf1_unchained.toml`, `pf35_hybrid.toml`

### Precompiled Portable Snapshots (`GLADPK03`)
{gladpack_lines}

### Launchers & Metadata
- `run-offline.sh` — Offline Linux/macOS launcher and `--check` self-diagnostics entrypoint (`PCGEN_PACK_CACHE_DIR=off`).
- `run-web.sh` / `run-web.bat` — Browser-opening web launchers for Linux/macOS and Windows.
- `release.json` — SHA-256 checksums for all packaged binaries and snapshot inventory.

## 2. Offline Self-Diagnostics

Run these checks directly from the unpacked bundle directory (relocatable to any path):

```bash
# Full offline bundle self-check (binaries + lenses + PF1 books + GLADPK03 validation)
./run-offline.sh --check

# Validate portable snapshots directly without touching host caches
PCGEN_PACK_CACHE_DIR=off ./pcgen-validate data/profiles/wotc_official.toml
PCGEN_PACK_CACHE_DIR=off ./pcgen-validate data/profiles/pf1_core.toml

# Start the local web server and verify /api/health diagnostics
./run-offline.sh &
curl -fsS http://127.0.0.1:8787/api/health
```

Expected `/api/health` response: `{{"status":"ok"}}`.

## 3. Beta Verification Checklist

### A. Character Creation & Multi-Lens Rules
- [ ] Build a D&D 3.5e character (`wotc_official`) via `/build` and verify HP, BAB, saves, AC, and skills.
- [ ] Build a Pathfinder 1e character (`pf1_core` / `pf1_unchained`) including Featured Races, Alternate Racial Traits, or Hybrid classes.
- [ ] Open `/lens-diff` (or run `./pcgen compare-lenses`) to compare D&D 3.5e vs PF1 Core / Unchained deltas.

### B. Provenance & Diagnostics
- [ ] Expand the zero-JS `StatDAG` provenance `<details>` strips on the character sheet (AC, Saves, Initiative, Attack/Maneuvers) and confirm active vs suppressed bonuses match expected stacking rules.
- [ ] Verify invalid build inputs return structured `DecisionStatus` feedback without crashing or losing saved state.

### C. Interop, CLI Play & Batch Export
- [ ] Import a FoundryVTT D35E or PF1 Actor JSON via `/build`, `POST /api/characters/import-foundry`, or `./pcgen import-foundry`.
- [ ] Run `./pcgen play status|rest|wield|flex|aura` against a saved character and confirm atomic save persistence.
- [ ] Run `./pcgen batch-export` across a characters directory to emit `statblock`, `foundry-vtt`, and `tex` outputs.
- [ ] (Optional, requires local `lualatex`) Export a deterministic 4+ page PDF via `GET /characters/{{id}}/export/pdf` and verify Page 1 `StatDAG` provenance and continuation appendix pages when overflow occurs.

### D. Persistence & Migration
- [ ] Confirm characters persist under `characters/`, undo/redo history works cleanly, and `./pcgen-save-migrate` upgrades legacy saves into canonical `SAVE_SCHEMA = 3`.

## 4. Issue Report & Diagnostics Template

When reporting a bug, include:

```text
OS & Architecture:
Browser (if Web):
Bundle Version & Platform (from release.json):
/api/health response:
./run-offline.sh --check output:
Steps to Reproduce:
Expected Result:
Actual Result:
```
"""
    (out / BETA_CHECKLIST_NAME).write_text(content, encoding="utf-8")


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Build a self-contained offline pcgen-rust / Gladius release kit."
    )
    parser.add_argument("--out", type=Path, default=ROOT / "dist" / "pcgen-rust-web")
    parser.add_argument("--version", default=None)
    parser.add_argument(
        "--profile",
        choices=("release", "dist"),
        default=None,
        help="Cargo build profile to build/package from target/<profile>/ (default: dist)",
    )
    parser.add_argument(
        "--platform-tag",
        default=None,
        help="platform suffix for zip archive naming (default: <os>-<arch>, e.g. linux-x86_64)",
    )
    parser.add_argument(
        "--packs",
        default="",
        help="optional comma-separated legacy PCGen pack ids (e.g. rsrd35,srd30)",
    )
    parser.add_argument(
        "--no-raw-toml",
        action="store_true",
        help="omit self-contained RAW TOML data (data/books, data/lenses, data/profiles, data/catalog, data/conversions)",
    )
    parser.add_argument(
        "--no-precompile",
        action="store_true",
        help="skip precompiling portable .gladpack snapshots in data/profiles/",
    )
    parser.add_argument("--skip-build", action="store_true")
    parser.add_argument("--zip", action="store_true")
    parser.add_argument("--dry-run", action="store_true")
    args = parser.parse_args()

    out = args.out
    profile = resolve_profile(args.profile, args.skip_build, args.dry_run)
    plat_tag = args.platform_tag or default_platform_tag()
    include_raw_toml = not args.no_raw_toml
    do_precompile = include_raw_toml and not args.no_precompile

    if not args.dry_run:
        out.mkdir(parents=True, exist_ok=True)
    if not args.skip_build:
        build_cmd = ["cargo", "build", *cargo_profile_flags(profile)]
        for crate_name, bin_stem, _ in KIT_BINARIES:
            build_cmd.extend(["-p", crate_name, "--bin", bin_stem])
        run(build_cmd, args.dry_run, env=cargo_env())

    packaged_binaries, validate_bin = stage_kit_binaries(
        out,
        profile,
        args.skip_build,
        args.dry_run,
    )

    for script in ("run-web.sh", "run-web.bat"):
        source = ROOT / "scripts" / script
        if source.exists():
            print(f"launcher: {script}")
            if not args.dry_run:
                shutil.copy2(source, out / script)
                if script.endswith(".sh"):
                    (out / script).chmod(0o755)

    write_offline_launcher(out, args.dry_run)

    if os.name != "nt" and not args.dry_run:
        print(
            "WARNING: building on a non-Windows host; run-web.bat cannot run "
            "the packaged binary on Windows. Build the release on Windows to "
            "produce a Windows .exe bundle.",
            file=sys.stderr,
        )

    for root_file in ("LICENSE", "NOTICE.md", "RELEASE_NOTES.md"):
        src = ROOT / root_file
        if src.exists() and not args.dry_run:
            shutil.copy2(src, out / root_file)

    raw_toml_profiles: list[str] = []
    if include_raw_toml:
        raw_toml_profiles = copy_raw_toml(out, args.dry_run)

    precompiled_gladpacks: list[str] = []
    if do_precompile:
        precompiled_gladpacks = precompile_gladpacks(
            out,
            raw_toml_profiles,
            validate_bin,
            args.dry_run,
        )

    packs = [pack.strip() for pack in args.packs.split(",") if pack.strip()]
    for pack in packs:
        command = [
            sys.executable,
            str(ROOT / "scripts" / "package_datapack.py"),
            "--pack",
            pack,
            "--out",
            str(out / "data" / "packs" / pack),
        ]
        run(command, args.dry_run)

    # Include locally curated custom packs when present.
    custom_curated = ROOT / "data" / "packs" / "custom" / "curated"
    custom_packs: list[str] = []
    if custom_curated.is_dir():
        for pack_dir in sorted(custom_curated.iterdir()):
            if not pack_dir.is_dir() or (pack_dir / "pack.json").exists() is False:
                continue
            if not args.dry_run:
                dst = out / "data" / "packs" / "custom" / "curated" / pack_dir.name
                if dst.exists():
                    shutil.rmtree(dst)
                shutil.copytree(pack_dir, dst)
            custom_packs.append(pack_dir.name)
            print(f"custom pack: {pack_dir.name}")

    version = args.version or workspace_version()
    write_beta_checklist(out, version, plat_tag, precompiled_gladpacks, args.dry_run)

    archive_base = out.parent / f"pcgen-rust-web-{version}-{plat_tag}"
    if not args.dry_run:
        (out / "characters").mkdir(parents=True, exist_ok=True)
        manifest = {
            "name": "pcgen-rust-web",
            "version": version,
            "profile": profile,
            "platform": sys.platform,
            "platform_tag": plat_tag,
            "built_utc": dt.datetime.now(dt.timezone.utc).isoformat(),
            "binaries": packaged_binaries,
            "offline_launcher": OFFLINE_LAUNCHER_NAME,
            "beta_checklist": BETA_CHECKLIST_NAME,
            "raw_toml": include_raw_toml,
            "lenses": list(REQUIRED_OFFLINE_LENSES) if include_raw_toml else [],
            "pf1_books": list(REQUIRED_OFFLINE_BOOKS) if include_raw_toml else [],
            "raw_toml_profiles": raw_toml_profiles,
            "precompiled_gladpacks": precompiled_gladpacks,
            "packs": packs,
            "custom_packs": custom_packs,
            "binary_sha256": packaged_binaries["pcgen-web"]["sha256"],
        }
        (out / "release.json").write_text(
            json.dumps(manifest, indent=2, ensure_ascii=False) + "\n",
            encoding="utf-8",
        )
    if args.zip:
        if args.dry_run:
            print(f"zip: {archive_base}.zip")
        else:
            archive_base.parent.mkdir(parents=True, exist_ok=True)
            archive = Path(shutil.make_archive(str(archive_base), "zip", out))
            (archive_base.parent / "SHA256SUMS").write_text(
                f"{sha256(archive)}  {archive.name}\n", encoding="utf-8"
            )
            print(f"zip: {archive}")

    print()
    print(f"release dir: {out}")
    print(f"version:     {version}")
    print(f"profile:     {profile}")
    print(f"platform:    {plat_tag}")
    print(f"binaries:    {len(KIT_BINARIES)} ({', '.join(bin_stem for _, bin_stem, _ in KIT_BINARIES)})")
    print(f"raw toml:    {'yes' if include_raw_toml else 'no'} ({len(raw_toml_profiles)} profiles)")
    print(
        f"precompiled: {'yes' if precompiled_gladpacks else 'no'} "
        f"({len(precompiled_gladpacks)} gladpacks)"
    )
    print(f"run: ./{OFFLINE_LAUNCHER_NAME}  (or ./run-web.sh; Windows: run-web.bat)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
