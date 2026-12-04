#!/usr/bin/env python3
"""Performance and binary-size baseline measurement for pcgen-rust / Gladius.

Pure Python 3 stdlib script that measures and reports:
  (a) Cold RAW TOML profile load vs precompiled portable GLADPK03 `.gladpack`
      load latency using `pcgen-validate` in an isolated temporary directory;
  (b) `pcgen` CLI snapshot evaluation latency (`demo` and `wotc_official`);
  (c) Optional release binary-size budget checks when `dist/bin/pcgen-web` or
      `dist/bin/pcgen-validate` exist.

Exits non-zero only on functional failure or binary-size budget breach.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
GLADPK03_MAGIC = b"GLADPK03"
MIB = 1024 * 1024
BINARY_BUDGETS_MIB: tuple[tuple[str, float], ...] = (
    ("pcgen-web", 55.0),
    ("pcgen-validate", 18.0),
)
RAW_TOML_DATA_DIRS: tuple[str, ...] = (
    "data/books",
    "data/catalog",
    "data/conversions",
)
SAMPLE_CLERIC_DRAFT: dict[str, Any] = {
    "id": "bench-cleric-4",
    "name": "Baseline Cleric",
    "race_id": "Human",
    "campaign": "35e",
    "alignment": "LG",
    "stats": {
        "STR": 14,
        "DEX": 10,
        "CON": 12,
        "INT": 10,
        "WIS": 16,
        "CHA": 12,
    },
    "advancement": [
        {
            "character_level": 1,
            "lanes": [
                {
                    "lane_id": "primary",
                    "class_id": "Cleric",
                    "class_level": 1,
                    "hit_points_gained": 8,
                }
            ],
        },
        {
            "character_level": 2,
            "lanes": [
                {
                    "lane_id": "primary",
                    "class_id": "Cleric",
                    "class_level": 2,
                    "hit_points_gained": 5,
                }
            ],
        },
        {
            "character_level": 3,
            "lanes": [
                {
                    "lane_id": "primary",
                    "class_id": "Cleric",
                    "class_level": 3,
                    "hit_points_gained": 5,
                }
            ],
        },
        {
            "character_level": 4,
            "lanes": [
                {
                    "lane_id": "primary",
                    "class_id": "Cleric",
                    "class_level": 4,
                    "hit_points_gained": 5,
                }
            ],
        },
    ],
}


def exe_name(stem: str) -> str:
    return f"{stem}.exe" if os.name == "nt" else stem


def cargo_build_command(args: list[str]) -> list[str]:
    cargo_safe = ROOT / "scripts" / "cargo-safe.sh"
    if os.name != "nt" and not os.environ.get("CI") and cargo_safe.is_file():
        return ["bash", str(cargo_safe), *args]
    return ["cargo", *args]


def resolve_or_build_binary(
    stem: str,
    explicit: Path | None,
    dist_dir: Path,
    cargo_args: list[str],
) -> Path:
    if explicit is not None:
        resolved = explicit if explicit.is_absolute() else (ROOT / explicit)
        if not resolved.is_file():
            raise RuntimeError(f"explicit {stem} binary not found: {resolved}")
        return resolved

    name = exe_name(stem)
    candidates = [
        ROOT / "target" / "dist" / name,
        ROOT / "target" / "release" / name,
        ROOT / "target" / "debug" / name,
        dist_dir / name,
    ]
    for candidate in candidates:
        if candidate.is_file():
            return candidate

    cmd = cargo_build_command(cargo_args)
    result = subprocess.run(cmd, cwd=ROOT, text=True, capture_output=True)
    if result.returncode != 0:
        raise RuntimeError(
            f"failed to build {stem} via {' '.join(cmd)}:\n"
            f"{result.stdout}\n{result.stderr}"
        )

    built = ROOT / "target" / "debug" / name
    if not built.is_file():
        raise RuntimeError(f"built {stem} binary missing at {built}")
    return built


def run_timed(
    cmd: list[str],
    *,
    cwd: Path,
    env: dict[str, str] | None = None,
) -> tuple[float, subprocess.CompletedProcess[str]]:
    start = time.perf_counter()
    proc = subprocess.run(cmd, cwd=cwd, env=env, text=True, capture_output=True)
    elapsed_ms = (time.perf_counter() - start) * 1000.0
    return elapsed_ms, proc


def summarize_samples(samples_ms: list[float]) -> dict[str, Any]:
    return {
        "samples_ms": [round(s, 2) for s in samples_ms],
        "median_ms": round(statistics.median(samples_ms), 2),
        "mean_ms": round(statistics.mean(samples_ms), 2),
        "min_ms": round(min(samples_ms), 2),
        "max_ms": round(max(samples_ms), 2),
    }


def extract_validate_counts(stdout: str) -> str:
    match = re.search(r"\(books=.*\)", stdout)
    return match.group(0) if match else stdout.strip()


def stage_profile_workspace(tmp_root: Path, profile_name: str) -> Path:
    src_profile = ROOT / "data" / "profiles" / f"{profile_name}.toml"
    if not src_profile.is_file():
        raise RuntimeError(f"RAW TOML profile not found: {src_profile}")

    for rel in RAW_TOML_DATA_DIRS:
        src = ROOT / rel
        if not src.is_dir():
            raise RuntimeError(f"required RAW TOML directory missing: {src}")
        shutil.copytree(src, tmp_root / rel)

    dst_profiles = tmp_root / "data" / "profiles"
    dst_profiles.mkdir(parents=True, exist_ok=True)
    dst_profile = dst_profiles / src_profile.name
    shutil.copy2(src_profile, dst_profile)
    return dst_profile


def measure_profile_load(
    validate_bin: Path,
    staged_profile: Path,
    iterations: int,
) -> dict[str, Any]:
    env = os.environ.copy()
    env["PCGEN_PACK_CACHE_DIR"] = "off"

    cold_samples: list[float] = []
    cold_summary = ""
    for _ in range(iterations):
        elapsed_ms, proc = run_timed([str(validate_bin), str(staged_profile)], cwd=ROOT, env=env)
        if proc.returncode != 0:
            raise RuntimeError(
                f"cold RAW TOML load failed (exit {proc.returncode}):\n"
                f"{proc.stdout}\n{proc.stderr}"
            )
        cold_samples.append(elapsed_ms)
        cold_summary = extract_validate_counts(proc.stdout)

    precompile_ms, precompile_proc = run_timed(
        [str(validate_bin), "--precompile", str(staged_profile)],
        cwd=ROOT,
        env=env,
    )
    if precompile_proc.returncode != 0:
        raise RuntimeError(
            f"pcgen-validate --precompile failed (exit {precompile_proc.returncode}):\n"
            f"{precompile_proc.stdout}\n{precompile_proc.stderr}"
        )

    gladpack_path = staged_profile.with_suffix(".gladpack")
    if not gladpack_path.is_file():
        raise RuntimeError(f"expected precompiled snapshot missing: {gladpack_path}")
    gladpack_bytes = gladpack_path.stat().st_size
    if gladpack_bytes <= len(GLADPK03_MAGIC):
        raise RuntimeError(f"precompiled snapshot is unexpectedly small: {gladpack_bytes} bytes")
    with gladpack_path.open("rb") as handle:
        magic = handle.read(len(GLADPK03_MAGIC))
    if magic != GLADPK03_MAGIC:
        raise RuntimeError(
            f"unexpected .gladpack magic header: got {magic!r}, expected {GLADPK03_MAGIC!r}"
        )

    gladpack_samples: list[float] = []
    gladpack_summary = ""
    for _ in range(iterations):
        elapsed_ms, proc = run_timed([str(validate_bin), str(staged_profile)], cwd=ROOT, env=env)
        if proc.returncode != 0:
            raise RuntimeError(
                f"precompiled .gladpack load failed (exit {proc.returncode}):\n"
                f"{proc.stdout}\n{proc.stderr}"
            )
        gladpack_samples.append(elapsed_ms)
        gladpack_summary = extract_validate_counts(proc.stdout)

    if cold_summary != gladpack_summary:
        raise RuntimeError(
            "cold TOML vs .gladpack pack summary mismatch:\n"
            f"  cold:     {cold_summary}\n"
            f"  gladpack: {gladpack_summary}"
        )

    cold_stats = summarize_samples(cold_samples)
    gladpack_stats = summarize_samples(gladpack_samples)
    speedup = (
        round(cold_stats["median_ms"] / gladpack_stats["median_ms"], 2)
        if gladpack_stats["median_ms"] > 0
        else 0.0
    )

    return {
        "cold_toml": cold_stats,
        "precompile_ms": round(precompile_ms, 2),
        "gladpack_bytes": gladpack_bytes,
        "gladpack_magic": magic.decode("ascii"),
        "gladpack": gladpack_stats,
        "speedup_ratio": speedup,
        "output_parity": True,
        "pack_summary": gladpack_summary,
    }


def measure_cli_evaluation(
    cli_bin: Path,
    tmp_root: Path,
    staged_profile: Path,
    iterations: int,
) -> dict[str, Any]:
    cache_home = tmp_root / "cache-home"
    cache_home.mkdir(parents=True, exist_ok=True)
    env = os.environ.copy()
    env["PCGEN_PACK_CACHE_DIR"] = "off"
    env["XDG_CACHE_HOME"] = str(cache_home)
    env["LOCALAPPDATA"] = str(cache_home)

    demo_samples: list[float] = []
    for _ in range(iterations):
        elapsed_ms, proc = run_timed([str(cli_bin), "demo"], cwd=ROOT, env=env)
        if proc.returncode != 0:
            raise RuntimeError(
                f"pcgen demo failed (exit {proc.returncode}):\n"
                f"{proc.stdout}\n{proc.stderr}"
            )
        if "Gestalt Demo" not in proc.stdout:
            raise RuntimeError("pcgen demo output missing expected character name 'Gestalt Demo'")
        demo_samples.append(elapsed_ms)

    draft_path = tmp_root / "bench_cleric.json"
    draft_path.write_text(json.dumps(SAMPLE_CLERIC_DRAFT, indent=2), encoding="utf-8")

    eval_samples: list[float] = []
    for _ in range(iterations):
        elapsed_ms, proc = run_timed(
            [
                str(cli_bin),
                "evaluate",
                str(draft_path),
                "--rule-profile",
                str(staged_profile),
                "--format",
                "json",
            ],
            cwd=ROOT,
            env=env,
        )
        if proc.returncode != 0:
            raise RuntimeError(
                f"pcgen evaluate failed (exit {proc.returncode}):\n"
                f"{proc.stdout}\n{proc.stderr}"
            )
        try:
            payload = json.loads(proc.stdout)
        except json.JSONDecodeError as exc:
            raise RuntimeError(f"pcgen evaluate did not emit valid JSON: {exc}") from exc
        if payload.get("total_level") != 4:
            raise RuntimeError(
                f"pcgen evaluate returned unexpected total_level={payload.get('total_level')!r}"
            )
        eval_samples.append(elapsed_ms)

    return {
        "demo": summarize_samples(demo_samples),
        "profile_evaluate": summarize_samples(eval_samples),
    }


def check_binary_sizes(dist_dir: Path) -> tuple[dict[str, Any], list[str]]:
    checks: list[dict[str, Any]] = []
    failures: list[str] = []

    for stem, budget_mib in BINARY_BUDGETS_MIB:
        candidate = dist_dir / exe_name(stem)
        if not candidate.is_file() and os.name != "nt":
            alt = dist_dir / f"{stem}.exe"
            if alt.is_file():
                candidate = alt
        if not candidate.is_file():
            checks.append(
                {
                    "name": stem,
                    "path": str(candidate),
                    "exists": False,
                    "bytes": None,
                    "mib": None,
                    "budget_mib": budget_mib,
                    "headroom_mib": None,
                    "status": "skipped",
                }
            )
            continue

        size_bytes = candidate.stat().st_size
        size_mib = size_bytes / MIB
        budget_bytes = int(budget_mib * MIB)
        headroom_mib = budget_mib - size_mib
        passed = size_bytes <= budget_bytes
        status = "pass" if passed else "fail"
        if not passed:
            failures.append(
                f"{stem} size {size_mib:.2f} MiB ({size_bytes} B) exceeds budget {budget_mib:.2f} MiB"
            )
        checks.append(
            {
                "name": stem,
                "path": str(candidate),
                "exists": True,
                "bytes": size_bytes,
                "mib": round(size_mib, 2),
                "budget_mib": budget_mib,
                "headroom_mib": round(headroom_mib, 2),
                "status": status,
            }
        )

    return {"dist_dir": str(dist_dir), "checks": checks}, failures


def format_table(report: dict[str, Any]) -> str:
    lines: list[str] = []
    lines.append(
        f"Gladius Performance & Binary-Size Baseline "
        f"(mode={report['mode']}, profile={report['profile']}, iterations={report['iterations']})"
    )
    lines.append(f"  pcgen-validate : {report['binaries']['pcgen_validate']}")
    lines.append(f"  pcgen          : {report['binaries']['pcgen']}")
    lines.append("")

    pl = report["profile_load"]
    ce = report["cli_evaluation"]

    rows = [
        (
            f"Cold RAW TOML load ({report['profile']})",
            f"{pl['cold_toml']['median_ms']:.2f}",
            f"{pl['cold_toml']['min_ms']:.2f}",
            f"{pl['cold_toml']['max_ms']:.2f}",
            "no sibling .gladpack",
        ),
        (
            f"Precompile {pl['gladpack_magic']} (.gladpack)",
            f"{pl['precompile_ms']:.2f}",
            "-",
            "-",
            f"{pl['gladpack_bytes'] / 1024:.1f} KiB",
        ),
        (
            f"Precompiled {pl['gladpack_magic']} load",
            f"{pl['gladpack']['median_ms']:.2f}",
            f"{pl['gladpack']['min_ms']:.2f}",
            f"{pl['gladpack']['max_ms']:.2f}",
            f"{pl['speedup_ratio']:.2f}x vs cold TOML",
        ),
        (
            "CLI evaluate (demo)",
            f"{ce['demo']['median_ms']:.2f}",
            f"{ce['demo']['min_ms']:.2f}",
            f"{ce['demo']['max_ms']:.2f}",
            "built-in Gestalt demo",
        ),
        (
            f"CLI evaluate ({report['profile']})",
            f"{ce['profile_evaluate']['median_ms']:.2f}",
            f"{ce['profile_evaluate']['min_ms']:.2f}",
            f"{ce['profile_evaluate']['max_ms']:.2f}",
            "Cleric 4 JSON via .gladpack",
        ),
    ]

    lines.append(
        f"{'Metric':<40} {'Median ms':>10} {'Min ms':>10} {'Max ms':>10}  {'Notes'}"
    )
    lines.append("-" * 92)
    for metric, med, low, high, notes in rows:
        lines.append(f"{metric:<40} {med:>10} {low:>10} {high:>10}  {notes}")

    lines.append("")
    lines.append(f"Binary Size Budgets (dist-dir: {report['binary_sizes']['dist_dir']})")
    lines.append(
        f"{'Binary':<20} {'Size MiB':>10} {'Budget MiB':>12} {'Headroom':>12}  {'Status'}"
    )
    lines.append("-" * 68)
    for item in report["binary_sizes"]["checks"]:
        if not item["exists"]:
            lines.append(
                f"{item['name']:<20} {'-':>10} {item['budget_mib']:>12.2f} {'-':>12}  SKIPPED (not present)"
            )
        else:
            status_label = "PASS" if item["status"] == "pass" else "FAIL"
            lines.append(
                f"{item['name']:<20} {item['mib']:>10.2f} {item['budget_mib']:>12.2f} "
                f"{item['headroom_mib']:>+11.2f}  {status_label}"
            )

    lines.append("")
    if report["ok"]:
        lines.append("BASELINE OK")
    else:
        lines.append("BASELINE FAILED:")
        for failure in report["failures"]:
            lines.append(f"  - {failure}")
    return "\n".join(lines)


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Measure RAW TOML vs GLADPK03 load latency, CLI evaluation latency, and dist binary sizes."
    )
    parser.add_argument(
        "--smoke",
        action="store_true",
        help="Fast CI mode (1 measurement iteration per benchmark).",
    )
    parser.add_argument(
        "--json",
        action="store_true",
        help="Emit machine-readable JSON instead of a summary table.",
    )
    parser.add_argument(
        "--dist-dir",
        type=Path,
        default=Path("dist/bin"),
        help="Directory containing optional dist binaries to check against size budgets (default: dist/bin).",
    )
    parser.add_argument(
        "--profile",
        default="wotc_official",
        help="RAW TOML profile name under data/profiles/ (default: wotc_official).",
    )
    parser.add_argument(
        "--iterations",
        type=int,
        default=None,
        help="Number of timed iterations per benchmark (default: 1 with --smoke, 3 otherwise).",
    )
    parser.add_argument(
        "--validate-bin",
        type=Path,
        default=None,
        help="Explicit path to pcgen-validate binary.",
    )
    parser.add_argument(
        "--cli-bin",
        type=Path,
        default=None,
        help="Explicit path to pcgen CLI binary.",
    )
    args = parser.parse_args()

    iterations = args.iterations if args.iterations is not None else (1 if args.smoke else 3)
    if iterations < 1:
        print("error: --iterations must be >= 1", file=sys.stderr)
        return 2

    dist_dir = args.dist_dir if args.dist_dir.is_absolute() else (ROOT / args.dist_dir)

    try:
        validate_bin = resolve_or_build_binary(
            "pcgen-validate",
            args.validate_bin,
            dist_dir,
            ["build", "-q", "-p", "pcgen-import", "--bin", "pcgen-validate"],
        )
        cli_bin = resolve_or_build_binary(
            "pcgen",
            args.cli_bin,
            dist_dir,
            ["build", "-q", "-p", "pcgen-cli"],
        )

        with tempfile.TemporaryDirectory(prefix="gladius-bench-") as tmp_str:
            tmp_root = Path(tmp_str)
            staged_profile = stage_profile_workspace(tmp_root, args.profile)
            profile_load = measure_profile_load(validate_bin, staged_profile, iterations)
            cli_eval = measure_cli_evaluation(cli_bin, tmp_root, staged_profile, iterations)

        binary_sizes, size_failures = check_binary_sizes(dist_dir)
    except Exception as exc:
        if args.json:
            print(json.dumps({"ok": False, "failures": [str(exc)]}, indent=2))
        else:
            print(f"BASELINE FAILED: {exc}", file=sys.stderr)
        return 1

    ok = not size_failures
    report: dict[str, Any] = {
        "mode": "smoke" if args.smoke else "full",
        "profile": args.profile,
        "iterations": iterations,
        "binaries": {
            "pcgen_validate": str(validate_bin),
            "pcgen": str(cli_bin),
        },
        "profile_load": profile_load,
        "cli_evaluation": cli_eval,
        "binary_sizes": binary_sizes,
        "ok": ok,
        "failures": size_failures,
    }

    if args.json:
        print(json.dumps(report, indent=2))
    else:
        print(format_table(report))

    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
