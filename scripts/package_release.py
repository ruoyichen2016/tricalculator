#!/usr/bin/env python3
"""Assemble a friend-facing pcgen-rust Web release."""

from __future__ import annotations

import argparse
import datetime as dt
import hashlib
import json
import os
import platform
import re
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
RAW_TOML_DIRS = (
    "data/books",
    "data/lenses",
    "data/profiles",
    "data/catalog",
    "data/conversions",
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


def validate_binary_name() -> str:
    return exe_name("pcgen-validate")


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


def resolve_validate_binary(profile: str, skip_build: bool, dry_run: bool) -> Path:
    name = validate_binary_name()
    primary = ROOT / "target" / profile / name
    if dry_run or primary.exists():
        return primary
    if skip_build:
        for candidate in (
            ROOT / "target" / "release" / name,
            ROOT / "dist" / "bin" / name,
            ROOT / "target" / "debug" / name,
        ):
            if candidate.exists():
                print(
                    f"note: using existing {candidate} for portable .gladpack precompilation",
                    file=sys.stderr,
                )
                return candidate
    return primary


def copy_raw_toml(out: Path, dry_run: bool) -> list[str]:
    missing = [rel for rel in RAW_TOML_DIRS if not (ROOT / rel).is_dir()]
    if missing:
        raise SystemExit(f"missing self-contained RAW TOML directories: {missing}")
    default_profile = ROOT / "data" / "profiles" / "wotc_official.toml"
    if not default_profile.is_file():
        raise SystemExit(f"missing default RAW TOML profile: {default_profile}")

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
    if not dry_run and not validate_bin.exists():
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
            if not snap.is_file() or snap.stat().st_size == 0:
                raise SystemExit(f"expected precompiled portable snapshot missing or empty: {snap}")
    return expected


def main() -> int:
    parser = argparse.ArgumentParser(description="Build a pcgen-rust Web release.")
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
        build_cmd = [
            "cargo",
            "build",
            *cargo_profile_flags(profile),
            "-p",
            "pcgen-web",
            "--bin",
            "pcgen-web",
        ]
        if do_precompile:
            build_cmd.extend(["-p", "pcgen-import", "--bin", "pcgen-validate"])
        run(build_cmd, args.dry_run, env=cargo_env())

    binary = ROOT / "target" / profile / binary_name()
    if not args.dry_run:
        if not binary.exists():
            print(f"missing {profile} binary: {binary}", file=sys.stderr)
            return 1
        shutil.copy2(binary, out / binary_name())

    for script in ("run-web.sh", "run-web.bat"):
        source = ROOT / "scripts" / script
        if source.exists():
            if not args.dry_run:
                shutil.copy2(source, out / script)
                if script.endswith(".sh"):
                    (out / script).chmod(0o755)

    if os.name != "nt" and not args.dry_run:
        print(
            "WARNING: building on a non-Windows host; run-web.bat cannot run "
            "the packaged binary on Windows. Build the release on Windows to "
            "produce a Windows .exe bundle.",
            file=sys.stderr,
        )

    for doc_name in ("M9_PACKAGING.md", "M9_BETA_CHECKLIST.md"):
        doc = ROOT / "docs" / doc_name
        if doc.exists() and not args.dry_run:
            shutil.copy2(doc, out / doc_name)
    for root_file in ("LICENSE", "NOTICE.md", "RELEASE_NOTES.md"):
        src = ROOT / root_file
        if src.exists() and not args.dry_run:
            shutil.copy2(src, out / root_file)

    raw_toml_profiles: list[str] = []
    if include_raw_toml:
        raw_toml_profiles = copy_raw_toml(out, args.dry_run)

    precompiled_gladpacks: list[str] = []
    if do_precompile:
        validate_bin = resolve_validate_binary(profile, args.skip_build, args.dry_run)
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
            "raw_toml": include_raw_toml,
            "raw_toml_profiles": raw_toml_profiles,
            "precompiled_gladpacks": precompiled_gladpacks,
            "packs": packs,
            "custom_packs": custom_packs,
            "binary_sha256": sha256(out / binary_name()),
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
    print(f"raw toml:    {'yes' if include_raw_toml else 'no'} ({len(raw_toml_profiles)} profiles)")
    print(
        f"precompiled: {'yes' if precompiled_gladpacks else 'no'} "
        f"({len(precompiled_gladpacks)} gladpacks)"
    )
    print("run: ./run-web.sh  (Windows: run-web.bat)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
