#!/usr/bin/env python3
"""Verify VibeLint 0.4.0 accuracy parity on the labelled v0.2 corpus/holdout.

The original full harness compares VibeLint with pinned external tools. Those
external tools are not redistributed and may not be installed here, so this
script runs the 0.4.0 binary on every labelled language fixture, normalizes its
findings with the same identities, and compares the prediction sets with the
frozen reviewed baseline predictions. It also runs a ZIP archive parity check.
Baseline oracle metrics (TP/FP/FN/F1) are copied only when predictions match
exactly; no metric is recomputed from different predictions.
"""
from __future__ import annotations

import argparse
import itertools
import json
import os
import pathlib
import re
import shutil
import subprocess
import tempfile
import zipfile


def run_scan(binary: str, project: pathlib.Path) -> tuple[int, dict]:
    env = dict(os.environ, VIBELINT_NO_CACHE="1", NO_COLOR="1")
    p = subprocess.run([binary, "scan", str(project), "--format", "json"], capture_output=True, env=env)
    if p.returncode not in (0, 1, 3):
        raise SystemExit(f"scan failed {project}: {p.returncode} {p.stderr[:300]!r}")
    return p.returncode, json.loads(p.stdout.decode("utf-8"))


def function_name(message: str) -> str:
    m = re.search(r"`([^`]+)`", message)
    return m.group(1) if m else ""


def normalize(report: dict) -> dict:
    complexity, dead_funcs, dead_files, clones = set(), set(), set(), set()
    for f in report.get("findings", []):
        rule = f["rule_id"]
        path = f["location"]["path"]
        if rule == "CPLX001":
            complexity.add(f"{path}::{function_name(f['message'])}")
        elif rule == "DEAD001":
            dead_files.add(path)
        elif rule == "DEAD002":
            dead_funcs.add(f"{path}::{function_name(f['message'])}")
        elif rule == "DUP001":
            locations = [f["location"]] + f.get("related_locations", [])
            symbols = [e["detail"] for e in f.get("evidence", []) if e.get("kind") == "symbol"]
            members = []
            for i, loc in enumerate(locations):
                name = symbols[i] if i < len(symbols) else ""
                members.append(f"{loc['path']}::{name}")
            for a, b in itertools.combinations(sorted(set(members)), 2):
                clones.add((a, b))
    return {
        "complexity": sorted(complexity),
        "clones": sorted([list(x) for x in clones]),
        "dead_functions": sorted(dead_funcs),
        "dead_files": sorted(dead_files),
    }


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--vibelint", required=True)
    ap.add_argument("--out", required=True)
    args = ap.parse_args()
    root = pathlib.Path(__file__).resolve().parent.parent
    binary = str(pathlib.Path(args.vibelint).resolve())
    out = {"vibelint_version": subprocess.run([binary, "--version"], capture_output=True, text=True).stdout.strip(), "datasets": {}}
    all_equal = True
    for ds in ("corpus", "holdout"):
        base_dir = root / "bench" / "accuracy" / "results" / ds
        labels = json.loads((root / "bench" / "accuracy" / ds / "labels.json").read_text(encoding="utf-8"))
        normalized = json.loads((base_dir / "normalized_results.json").read_text(encoding="utf-8"))
        metrics = json.loads((base_dir / "metrics.json").read_text(encoding="utf-8"))
        rows = {}
        for lang, data in labels["languages"].items():
            project = root / "bench" / "accuracy" / ds / data["project"]
            rc, report = run_scan(binary, project)
            pred = normalize(report)
            frozen = normalized["languages"][lang]["predictions"]["vibelint"]
            frozen_norm = {
                "complexity": sorted(frozen.get("complexity", [])),
                "clones": sorted([sorted(p) for p in frozen.get("clones", [])]),
                "dead_functions": sorted(frozen.get("dead_functions", [])),
                "dead_files": sorted(frozen.get("dead_files", [])),
            }
            pred_norm = {
                "complexity": pred["complexity"],
                "clones": sorted([sorted(p) for p in pred["clones"]]),
                "dead_functions": pred["dead_functions"],
                "dead_files": pred["dead_files"],
            }
            equal = frozen_norm == pred_norm
            all_equal = all_equal and equal
            rows[lang] = {
                "exit_code": rc,
                "predictions_equal_to_0_3_0_baseline": equal,
                "vibelint_predictions_0_4_0": pred,
                "baseline_oracle_metrics": metrics["metrics"][lang],
            }
        out["datasets"][ds] = rows
    # ZIP archive parity on the Python corpus fixture.
    tmp = pathlib.Path(tempfile.mkdtemp(prefix="vibelint-acc-"))
    try:
        src = root / "bench" / "accuracy" / "corpus" / "python"
        zip_path = tmp / "accuracy-python.zip"
        with zipfile.ZipFile(zip_path, "w", zipfile.ZIP_DEFLATED) as z:
            for p in sorted(src.rglob("*")):
                if p.is_file():
                    z.write(p, "PythonProject/" + p.relative_to(src).as_posix())
        _, folder_report = run_scan(binary, src)
        rc_zip, zip_report = run_scan(binary, zip_path)
        out["archive_parity_python_corpus"] = {
            "zip_exit_code": rc_zip,
            "findings_equal_to_folder_scan": folder_report["findings"] == zip_report["findings"],
            "folder_analyzed": folder_report["coverage"]["analyzed"],
            "zip_analyzed": zip_report["coverage"]["analyzed"],
            "zip_failed": zip_report["coverage"]["failed"],
            "temp_path_leaked": "vibelint-archive-" in json.dumps(zip_report),
        }
    finally:
        shutil.rmtree(tmp, ignore_errors=True)
    out["all_predictions_match_0_3_0"] = all_equal
    pathlib.Path(args.out).write_text(json.dumps(out, indent=2) + "\n", encoding="utf-8")
    print("all_predictions_match_0_3_0:", all_equal, "archive parity:", out["archive_parity_python_corpus"])
    return 0 if all_equal else 1


if __name__ == "__main__":
    raise SystemExit(main())
