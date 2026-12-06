#!/usr/bin/env python3
"""Dry-run smoke for self-contained RAW TOML release, precompiled .gladpack bundling,
release workflow checks, and legacy data-pack tooling."""

from __future__ import annotations

import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DATA_ROOT = Path(os.environ.get("PCGEN_TESTDATA_DIR", ROOT.parent / "raw" / "pcgen-master"))


def run(*args: str) -> str:
    command = [sys.executable, *args]
    result = subprocess.run(command, cwd=ROOT, text=True, capture_output=True)
    if result.returncode != 0:
        print(result.stdout)
        print(result.stderr, file=sys.stderr)
        raise SystemExit(f"failed: {' '.join(command)}")
    return result.stdout


def check_licensing() -> None:
    """Licensing files must exist and the packer must emit a notice.

    A redistributor needs the OGL terms with the data, and the repo needs its
    own LICENSE; neither is covered by a dry-run.
    """
    for name in ("LICENSE", "NOTICE.md"):
        if not (ROOT / name).exists():
            raise SystemExit(f"missing {name}")
    license_text = (ROOT / "LICENSE").read_text(encoding="utf-8", errors="ignore")
    if "Version 2.1, February 1999" not in license_text:
        raise SystemExit("LICENSE is not the LGPL-2.1 text")
    if 'license = "LGPL-2.1"' not in (ROOT / "Cargo.toml").read_text(encoding="utf-8"):
        raise SystemExit("Cargo.toml license does not match LICENSE")

    packer = (ROOT / "scripts" / "package_datapack.py").read_text(encoding="utf-8")
    for needle in ("write_pack_notice", "NOTICE.md", "Open Game License v 1.0a"):
        if needle not in packer:
            raise SystemExit(f"packer does not emit a license notice ({needle})")

    # Every pack must point at the OGL.txt its own tree actually carries.
    for pack, ogl in (
        ("rsrd35", "data/35e/wizards_of_the_coast/rsrd/OGL.txt"),
        ("srd30", "data/3e/wizards_of_the_coast/srd/OGL.txt"),
    ):
        if f'"{pack}": "{ogl}"' not in packer:
            raise SystemExit(f"pack {pack} does not reference {ogl}")


def check_launchers() -> None:
    for name in ("run-web.sh", "run-web.bat"):
        path = ROOT / "scripts" / name
        if not path.exists():
            raise SystemExit(f"missing launcher: {name}")
        text = path.read_text(encoding="utf-8")
        if "wotc_official.toml" not in text:
            raise SystemExit(f"launcher {name} does not reference self-contained wotc_official.toml")


def check_release_workflow() -> None:
    workflow = ROOT / ".github" / "workflows" / "release.yml"
    if not workflow.is_file():
        raise SystemExit(f"missing release workflow: {workflow}")
    text = workflow.read_text(encoding="utf-8")
    required_markers = (
        "workflow_dispatch",
        "v*",
        "ubuntu-latest",
        "windows-latest",
        "linux-x86_64",
        "windows-x86_64",
        "1.98.0",
        "--profile dist",
        "pcgen-validate",
        "package_release.py",
        "SHA256SUMS",
        "actions/upload-artifact@v4",
    )
    for marker in required_markers:
        if marker not in text:
            raise SystemExit(f"release.yml missing expected marker: {marker}")

    try:
        import yaml  # type: ignore[import-not-found]
    except ImportError:
        yaml = None
    if yaml is not None:
        parsed = yaml.safe_load(text)
        if not isinstance(parsed, dict) or "jobs" not in parsed:
            raise SystemExit("release.yml did not parse as a valid GitHub Actions workflow mapping")


def main() -> int:
    check_licensing()
    check_launchers()
    check_release_workflow()

    # Self-contained RAW TOML release dry-run with default precompilation works with zero external PCGen data.
    out_dist = run(
        str(ROOT / "scripts" / "package_release.py"),
        "--profile",
        "dist",
        "--skip-build",
        "--zip",
        "--dry-run",
    )
    for needle in (
        "raw-toml: data/lenses",
        "--precompile-dir",
        "gladpack: data/profiles/wotc_official.gladpack",
        "gladpack: data/profiles/pf1_core.gladpack",
        "profile:     dist",
        "precompiled: yes",
        ".zip",
    ):
        if needle not in out_dist:
            raise SystemExit(f"dist dry-run output missing {needle!r}:\n{out_dist}")

    # Verify --profile release and --no-precompile opt-out also work cleanly.
    out_release = run(
        str(ROOT / "scripts" / "package_release.py"),
        "--profile",
        "release",
        "--no-precompile",
        "--skip-build",
        "--dry-run",
    )
    for needle in ("profile:     release", "precompiled: no"):
        if needle not in out_release:
            raise SystemExit(f"release/--no-precompile dry-run output missing {needle!r}:\n{out_release}")

    if not DATA_ROOT.is_dir():
        if os.environ.get("PCGEN_REQUIRE_DATA"):
            raise SystemExit(f"PCGEN_REQUIRE_DATA is set but {DATA_ROOT} does not exist")
        # Legacy PCGen pack dry-runs read ../raw/pcgen-master; CI without data
        # checks licensing, launchers, release workflow, and the self-contained RAW TOML release.
        print(f"skipping legacy pack dry-runs: no PCGen data at {DATA_ROOT}")
        print("package tooling dry-run OK (RAW TOML + .gladpack precompile + release.yml)")
        return 0
    for pack in ("rsrd35", "srd30"):
        run(
            str(ROOT / "scripts" / "package_datapack.py"),
            "--pack",
            pack,
            "--out",
            f"/tmp/pcgen-pack-{pack}",
            "--dry-run",
        )
    run(
        str(ROOT / "scripts" / "package_release.py"),
        "--profile",
        "dist",
        "--packs",
        "rsrd35",
        "--skip-build",
        "--dry-run",
    )
    print("package tooling dry-run OK")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
