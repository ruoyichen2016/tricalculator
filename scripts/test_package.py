#!/usr/bin/env python3
"""Release packaging smoke checks for pcgen-rust / Gladius.

Default mode runs fast dry-run and offline layout assertions (zero compilation).
Pass `--full-smoke` to stage a real offline release bundle in a temporary
directory, relocate it to a fresh path, verify `GLADPK03` `.gladpack` loading
with `PCGEN_PACK_CACHE_DIR=off` (`pf1_core` + `wotc_official`), run bundled
`pcgen-validate` / `pcgen` / `pcgen-save-migrate`, and probe the relocated
`pcgen-web` `/api/health` diagnostics endpoint over loopback HTTP.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import socket
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DATA_ROOT = Path(os.environ.get("PCGEN_TESTDATA_DIR", ROOT.parent / "raw" / "pcgen-master"))
GLADPK03_MAGIC = b"GLADPK03"

KIT_BINARIES: tuple[tuple[str, str], ...] = (
    ("pcgen-web", "pcgen-web"),
    ("pcgen-cli", "pcgen"),
    ("pcgen-save-migrate", "pcgen-save-migrate"),
    ("pcgen-import", "pcgen-validate"),
)

REQUIRED_OFFLINE_FILES: tuple[str, ...] = (
    "data/lenses/dnd30.toml",
    "data/lenses/dnd35.toml",
    "data/lenses/pf1_core.toml",
    "data/lenses/pf1_unchained.toml",
    "data/profiles/wotc_official.toml",
    "data/profiles/pf1_core.toml",
    "data/profiles/pf1_unchained.toml",
    "data/profiles/pf35_hybrid.toml",
)

REQUIRED_OFFLINE_DIRS: tuple[str, ...] = (
    "data/lenses",
    "data/books/pf1_crb",
    "data/books/pf1_advanced",
)


def exe_name(stem: str) -> str:
    return f"{stem}.exe" if os.name == "nt" else stem


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def run_python(*args: str, env: dict[str, str] | None = None) -> str:
    command = [sys.executable, *args]
    result = subprocess.run(command, cwd=ROOT, env=env, text=True, capture_output=True)
    if result.returncode != 0:
        print(result.stdout)
        print(result.stderr, file=sys.stderr)
        raise SystemExit(f"failed: {' '.join(command)}")
    return result.stdout


def run_cmd(
    command: list[str],
    *,
    cwd: Path = ROOT,
    env: dict[str, str] | None = None,
) -> subprocess.CompletedProcess[str]:
    result = subprocess.run(command, cwd=cwd, env=env, text=True, capture_output=True)
    if result.returncode != 0:
        print(result.stdout)
        print(result.stderr, file=sys.stderr)
        raise SystemExit(f"command failed (exit {result.returncode}): {' '.join(command)}")
    return result


def check_licensing() -> None:
    """Licensing files must exist and the packer must emit a notice."""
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


def check_offline_corpus_layout() -> None:
    for rel in REQUIRED_OFFLINE_DIRS:
        if not (ROOT / rel).is_dir():
            raise SystemExit(f"missing required offline corpus directory: {rel}")
    for rel in REQUIRED_OFFLINE_FILES:
        if not (ROOT / rel).is_file():
            raise SystemExit(f"missing required offline corpus file: {rel}")


def check_workflows() -> None:
    release_wf = ROOT / ".github" / "workflows" / "release.yml"
    if not release_wf.is_file():
        raise SystemExit(f"missing release workflow: {release_wf}")
    release_text = release_wf.read_text(encoding="utf-8")
    for marker in (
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
    ):
        if marker not in release_text:
            raise SystemExit(f"release.yml missing expected marker: {marker}")

    ci_wf = ROOT / ".github" / "workflows" / "ci.yml"
    if not ci_wf.is_file():
        raise SystemExit(f"missing CI workflow: {ci_wf}")
    ci_text = ci_wf.read_text(encoding="utf-8")
    for marker in (
        "check_architecture.sh",
        "cargo fmt --all -- --check",
        "cargo clippy --workspace --all-targets -- -D warnings",
        "cargo test --workspace",
        "pcgen-validate",
        "pcgen-save-migrate",
        "pcgen-tex",
        "pf1_core.toml",
        "wotc_official.toml",
        "bench_baseline.py --smoke",
        "test_package.py",
    ):
        if marker not in ci_text:
            raise SystemExit(f"ci.yml missing expected marker: {marker}")

    try:
        import yaml  # type: ignore[import-not-found]
    except ImportError:
        yaml = None
    if yaml is not None:
        for wf_path, text in ((release_wf, release_text), (ci_wf, ci_text)):
            parsed = yaml.safe_load(text)
            if not isinstance(parsed, dict) or "jobs" not in parsed:
                raise SystemExit(f"{wf_path.name} did not parse as a valid workflow mapping")


def check_dry_runs() -> None:
    # Self-contained offline release kit dry-run with default precompilation works with zero external data.
    out_dist = run_python(
        str(ROOT / "scripts" / "package_release.py"),
        "--profile",
        "dist",
        "--skip-build",
        "--zip",
        "--dry-run",
    )
    for needle in (
        f"binary: {exe_name('pcgen-web')} (pcgen-web)",
        f"binary: {exe_name('pcgen')} (pcgen-cli)",
        f"binary: {exe_name('pcgen-save-migrate')} (pcgen-save-migrate)",
        f"binary: {exe_name('pcgen-validate')} (pcgen-import)",
        "raw-toml: data/lenses",
        "raw-toml: data/books",
        "pf1-corpus: data/books/pf1_crb",
        "pf1-corpus: data/books/pf1_advanced",
        "launcher: run-offline.sh",
        "checklist: BETA_READINESS_CHECKLIST.md",
        "--precompile-dir",
        "gladpack: data/profiles/wotc_official.gladpack",
        "gladpack: data/profiles/pf1_core.gladpack",
        "profile:     dist",
        "binaries:    4",
        "precompiled: yes",
        ".zip",
    ):
        if needle not in out_dist:
            raise SystemExit(f"dist dry-run output missing {needle!r}:\n{out_dist}")

    # Verify --profile release and --no-precompile opt-out also work cleanly.
    out_release = run_python(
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


def check_legacy_packs() -> bool:
    if not DATA_ROOT.is_dir():
        if os.environ.get("PCGEN_REQUIRE_DATA"):
            raise SystemExit(f"PCGEN_REQUIRE_DATA is set but {DATA_ROOT} does not exist")
        print(f"skipping legacy pack dry-runs: no PCGen data at {DATA_ROOT}")
        return False

    for pack in ("rsrd35", "srd30"):
        run_python(
            str(ROOT / "scripts" / "package_datapack.py"),
            "--pack",
            pack,
            "--out",
            f"/tmp/pcgen-pack-{pack}",
            "--dry-run",
        )
    run_python(
        str(ROOT / "scripts" / "package_release.py"),
        "--profile",
        "dist",
        "--packs",
        "rsrd35",
        "--skip-build",
        "--dry-run",
    )
    return True


def has_any_binary(bin_stem: str, profile: str) -> bool:
    name = exe_name(bin_stem)
    for candidate in (
        ROOT / "target" / profile / name,
        ROOT / "dist" / "bin" / name,
        ROOT / "target" / "dist" / name,
        ROOT / "target" / "release" / name,
        ROOT / "target" / "debug" / name,
    ):
        if candidate.is_file():
            return True
    return False


def ensure_kit_binaries_available(profile: str) -> None:
    missing = [(crate, stem) for crate, stem in KIT_BINARIES if not has_any_binary(stem, profile)]
    if not missing:
        return

    cargo_safe = ROOT / "scripts" / "cargo-safe.sh"
    if os.name != "nt" and not os.environ.get("CI") and cargo_safe.is_file():
        cmd = ["bash", str(cargo_safe), "build", "-q"]
    else:
        cmd = ["cargo", "build", "-q"]
    for crate, stem in missing:
        cmd.extend(["-p", crate, "--bin", stem])
    run_cmd(cmd, cwd=ROOT)


def allocate_loopback_port() -> int:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as sock:
        sock.bind(("127.0.0.1", 0))
        return int(sock.getsockname()[1])


def verify_web_health_and_root(relocated: Path, env: dict[str, str]) -> dict[str, object]:
    port = allocate_loopback_port()
    addr = f"127.0.0.1:{port}"
    web_env = env.copy()
    web_env["PCGEN_WEB_ADDR"] = addr
    web_env["PCGEN_PACK_CACHE_DIR"] = "off"

    web_bin = relocated / exe_name("pcgen-web")
    proc = subprocess.Popen(
        [
            str(web_bin),
            "--data-root",
            str(relocated),
            "--cohort-root",
            str(relocated),
            "--characters-root",
            str(relocated / "characters"),
        ],
        cwd=relocated,
        env=web_env,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
    )
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    health_url = f"http://{addr}/api/health"
    root_url = f"http://{addr}/"
    deadline = time.monotonic() + 20.0
    health_payload: dict[str, object] | None = None
    last_err: str | None = None

    try:
        while time.monotonic() < deadline:
            if proc.poll() is not None:
                stdout, stderr = proc.communicate(timeout=5)
                raise SystemExit(
                    f"relocated pcgen-web exited prematurely (code {proc.returncode}):\n"
                    f"{stdout}\n{stderr}"
                )
            try:
                with opener.open(health_url, timeout=2.0) as resp:
                    if resp.status == 200:
                        health_payload = json.loads(resp.read().decode("utf-8"))
                        break
            except (urllib.error.URLError, OSError, json.JSONDecodeError) as exc:
                last_err = str(exc)
                time.sleep(0.15)

        if health_payload is None:
            raise SystemExit(f"timed out polling {health_url}: {last_err}")
        if health_payload.get("status") != "ok":
            raise SystemExit(f"unexpected /api/health payload: {health_payload!r}")

        with opener.open(root_url, timeout=15.0) as resp:
            if resp.status != 200:
                raise SystemExit(f"GET {root_url} returned unexpected status {resp.status}")
            body = resp.read().decode("utf-8", errors="replace")
            if "<html" not in body.lower():
                raise SystemExit("GET / did not return an HTML page")

        return health_payload
    finally:
        if proc.poll() is None:
            proc.terminate()
            try:
                proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait(timeout=5)


def run_full_smoke(profile: str) -> None:
    ensure_kit_binaries_available(profile)

    with tempfile.TemporaryDirectory(prefix="gladius-offline-smoke-") as tmp_str:
        tmp_root = Path(tmp_str)
        staged = tmp_root / "staged" / "gladius-kit"
        relocated = tmp_root / "relocated" / "gladius-kit"

        run_python(
            str(ROOT / "scripts" / "package_release.py"),
            "--out",
            str(staged),
            "--profile",
            profile,
            "--skip-build",
        )

        # Verify manifest, all 4 binaries, PF1 books, lenses, launchers, checklist, and GLADPK03 magic.
        manifest_path = staged / "release.json"
        if not manifest_path.is_file():
            raise SystemExit(f"staged bundle missing release.json: {manifest_path}")
        manifest = json.loads(manifest_path.read_text(encoding="utf-8"))

        binaries_meta = manifest.get("binaries", {})
        for _, bin_stem in KIT_BINARIES:
            bin_path = staged / exe_name(bin_stem)
            if not bin_path.is_file():
                raise SystemExit(f"staged bundle missing binary: {bin_path}")
            meta = binaries_meta.get(bin_stem)
            if not isinstance(meta, dict) or meta.get("sha256") != sha256(bin_path):
                raise SystemExit(f"release.json binary sha256 mismatch for {bin_stem}")

        for rel in (
            "run-offline.sh",
            "run-web.sh",
            "run-web.bat",
            "BETA_READINESS_CHECKLIST.md",
            "LICENSE",
            "NOTICE.md",
            "data/lenses/dnd35.toml",
            "data/lenses/pf1_core.toml",
            "data/profiles/wotc_official.gladpack",
            "data/profiles/pf1_core.gladpack",
        ):
            target = staged / rel
            if not target.is_file():
                raise SystemExit(f"staged bundle missing expected file: {rel}")

        for rel in ("data/books/pf1_crb", "data/books/pf1_advanced"):
            if not (staged / rel).is_dir():
                raise SystemExit(f"staged bundle missing expected directory: {rel}")

        gladpacks = manifest.get("precompiled_gladpacks", [])
        for required_gp in (
            "data/profiles/wotc_official.gladpack",
            "data/profiles/pf1_core.gladpack",
        ):
            if required_gp not in gladpacks:
                raise SystemExit(f"release.json missing {required_gp}: {gladpacks}")
            gp_path = staged / required_gp
            if gp_path.read_bytes()[: len(GLADPK03_MAGIC)] != GLADPK03_MAGIC:
                raise SystemExit(f"bad GLADPK03 magic in {gp_path}")

        # Relocate the entire bundle so the original staging directory no longer exists.
        relocated.parent.mkdir(parents=True, exist_ok=True)
        shutil.move(str(staged), str(relocated))
        if staged.exists():
            raise SystemExit(f"staging path still exists after relocation: {staged}")

        offline_env = os.environ.copy()
        offline_env["PCGEN_PACK_CACHE_DIR"] = "off"

        # Verify offline launcher self-diagnostics on POSIX.
        if os.name != "nt":
            diag = run_cmd([str(relocated / "run-offline.sh"), "--check"], cwd=relocated, env=offline_env)
            if "offline diagnostics OK" not in diag.stdout:
                raise SystemExit(f"run-offline.sh --check missing confirmation:\n{diag.stdout}")

        # Explicitly validate relocated pf1_core.gladpack and wotc_official.gladpack via pcgen-validate.
        validate_bin = relocated / exe_name("pcgen-validate")
        pf1_val = run_cmd(
            [str(validate_bin), str(relocated / "data" / "profiles" / "pf1_core.toml")],
            cwd=relocated,
            env=offline_env,
        )
        wotc_val = run_cmd(
            [str(validate_bin), str(relocated / "data" / "profiles" / "wotc_official.toml")],
            cwd=relocated,
            env=offline_env,
        )

        # Verify relocated CLI and save-migrate binaries run cleanly.
        run_cmd([str(relocated / exe_name("pcgen")), "--help"], cwd=relocated, env=offline_env)
        run_cmd([str(relocated / exe_name("pcgen-save-migrate")), "--help"], cwd=relocated, env=offline_env)

        # Launch relocated pcgen-web and verify /api/health diagnostics and root HTML render.
        health_payload = verify_web_health_and_root(relocated, offline_env)

        print(f"relocated pf1_core validate:     {pf1_val.stdout.strip()}")
        print(f"relocated wotc_official validate: {wotc_val.stdout.strip()}")
        print(f"relocated pcgen-web /api/health:  {json.dumps(health_payload)}")
        print(
            "package full-smoke OK "
            f"(relocated 4-binary offline kit, {len(gladpacks)} GLADPK03 gladpacks, "
            "PCGEN_PACK_CACHE_DIR=off, /api/health=ok)"
        )


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Verify pcgen-rust / Gladius offline release kit packaging."
    )
    parser.add_argument(
        "--full-smoke",
        action="store_true",
        help="Stage and relocate a real offline bundle and validate pcgen-validate + pcgen-web /api/health.",
    )
    parser.add_argument(
        "--profile",
        choices=("dist", "release"),
        default="dist",
        help="Preferred Cargo profile for --full-smoke binary lookup (default: dist).",
    )
    args = parser.parse_args()

    check_licensing()
    check_launchers()
    check_offline_corpus_layout()
    check_workflows()
    check_dry_runs()
    ran_legacy = check_legacy_packs()

    if args.full_smoke:
        run_full_smoke(args.profile)
    elif ran_legacy:
        print("package tooling dry-run OK (4-binary offline kit + RAW TOML + GLADPK03 + legacy packs)")
    else:
        print("package tooling dry-run OK (4-binary offline kit + RAW TOML + GLADPK03 + workflows)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
