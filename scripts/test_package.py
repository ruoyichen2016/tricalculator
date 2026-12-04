#!/usr/bin/env python3
"""Dry-run smoke for self-contained RAW TOML release and legacy data-pack tooling."""

from __future__ import annotations

import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DATA_ROOT = Path(os.environ.get("PCGEN_TESTDATA_DIR", ROOT.parent / "raw" / "pcgen-master"))


def run(*args: str) -> None:
    command = [sys.executable, *args]
    result = subprocess.run(command, cwd=ROOT, text=True, capture_output=True)
    if result.returncode != 0:
        print(result.stdout)
        print(result.stderr, file=sys.stderr)
        raise SystemExit(f"failed: {' '.join(command)}")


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


def main() -> int:
    check_licensing()
    check_launchers()

    # Self-contained RAW TOML release dry-run works with zero external PCGen data.
    run(
        str(ROOT / "scripts" / "package_release.py"),
        "--skip-build",
        "--dry-run",
    )

    if not DATA_ROOT.is_dir():
        if os.environ.get("PCGEN_REQUIRE_DATA"):
            raise SystemExit(f"PCGEN_REQUIRE_DATA is set but {DATA_ROOT} does not exist")
        # Legacy PCGen pack dry-runs read ../raw/pcgen-master; CI without data
        # checks licensing, launchers, and the self-contained RAW TOML release.
        print(f"skipping legacy pack dry-runs: no PCGen data at {DATA_ROOT}")
        print("package tooling dry-run OK (RAW TOML release + licensing/launchers)")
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
        "--packs",
        "rsrd35",
        "--skip-build",
        "--dry-run",
    )
    print("package tooling dry-run OK")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
