#!/usr/bin/env python3
"""Reproducible benchmark harness for VibeLint.

Usage:
    python scripts/bench.py --old PATH_TO_V020_BIN --new PATH_TO_V030_BIN \
        --bench-dir BENCH_PROJECT [--runs 5] [--threads 4] [--out results.json]

The same bench directory, thread count, host and commands are used for both
binaries. Medians are reported. Peak memory is read from the OS-maintained
peak working set through psutil.
"""
from __future__ import annotations

import argparse
import json
import os
import pathlib
import shutil
import statistics
import subprocess
import sys
import tempfile
import time

import psutil


def timed_run(cmd: list[str], cwd: pathlib.Path | None, env: dict[str, str]) -> dict:
    start = time.perf_counter()
    proc = subprocess.Popen(
        cmd,
        cwd=str(cwd) if cwd else None,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
        env=env,
    )
    peak = 0
    try:
        p = psutil.Process(proc.pid)
        while proc.poll() is None:
            try:
                info = p.memory_info()
                peak = max(peak, int(getattr(info, "peak_wset", info.rss)))
            except (psutil.NoSuchProcess, psutil.AccessDenied):
                pass
            time.sleep(0.004)
    except psutil.NoSuchProcess:
        pass
    code = proc.wait()
    elapsed = time.perf_counter() - start
    return {"seconds": elapsed, "peak_bytes": peak, "code": code}


def measure(label: str, cmd: list[str], cwd: pathlib.Path | None, env: dict[str, str], runs: int) -> dict:
    samples = []
    for i in range(runs + 1):  # one warmup, excluded
        r = timed_run(cmd, cwd, env)
        if r["code"] not in (0, 1, 3):
            raise SystemExit(f"{label} failed with exit code {r['code']}: {cmd}")
        if i > 0:
            samples.append(r)
    seconds = sorted(s["seconds"] for s in samples)
    peaks = sorted(s["peak_bytes"] for s in samples)
    return {
        "label": label,
        "runs": runs,
        "median_seconds": round(statistics.median(seconds), 4),
        "min_seconds": round(seconds[0], 4),
        "max_seconds": round(seconds[-1], 4),
        "median_peak_mb": round(statistics.median(peaks) / (1024 * 1024), 1),
        "samples_seconds": [round(x, 4) for x in seconds],
    }


def parse_args() -> argparse.Namespace:
    ap = argparse.ArgumentParser()
    ap.add_argument("--old", required=True)
    ap.add_argument("--new", required=True)
    ap.add_argument("--bench-dir", required=True)
    ap.add_argument("--runs", type=int, default=5)
    ap.add_argument("--threads", type=int, default=4)
    ap.add_argument("--out", default=None)
    return ap.parse_args()


def scan_metric(name: str, binary: str, bench: pathlib.Path, env: dict[str, str], args: argparse.Namespace) -> dict:
    return measure(
        f"{name} scan json (bench)",
        [binary, "scan", str(bench), "--format", "json", "--threads", str(args.threads)],
        None,
        env,
        args.runs,
    )


def diff_metric(name: str, binary: str, bench: pathlib.Path, env: dict[str, str], args: argparse.Namespace) -> dict:
    return measure(
        f"{name} diff json (bench, base HEAD)",
        [binary, "diff", str(bench), "--base", "HEAD", "--format", "json", "--threads", str(args.threads)],
        None,
        env,
        args.runs,
    )


def startup_metric(name: str, binary: str) -> dict:
    times = []
    for _ in range(11):
        t0 = time.perf_counter()
        subprocess.run([binary, "--version"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=True)
        times.append(time.perf_counter() - t0)
    times = times[1:]
    return {
        "label": f"{name} startup --version",
        "runs": 10,
        "median_seconds": round(statistics.median(times), 5),
        "min_seconds": round(min(times), 5),
        "max_seconds": round(max(times), 5),
        "median_peak_mb": None,
        "samples_seconds": [round(x, 5) for x in times],
    }


def html_metric(name: str, binary: str, fixture: pathlib.Path, tmp_path: pathlib.Path, runs: int) -> dict:
    work = tmp_path / f"html-{name}"
    shutil.copytree(fixture, work)
    times = []
    size = 0
    for i in range(runs + 1):
        out = work / f"report-{i}.html"
        t0 = time.perf_counter()
        r = subprocess.run(
            [binary, "scan", str(work), "--format", "html", "-o", str(out)],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        elapsed = time.perf_counter() - t0
        if r.returncode != 0:
            raise SystemExit(f"html scan failed for {name}: {r.returncode}")
        size = out.stat().st_size
        if i > 0:
            times.append(elapsed)
    return {
        "label": f"{name} scan -> HTML report (polyglot fixture)",
        "runs": runs,
        "median_seconds": round(statistics.median(times), 4),
        "min_seconds": round(min(times), 4),
        "max_seconds": round(max(times), 4),
        "median_peak_mb": None,
        "html_report_bytes": size,
        "samples_seconds": [round(x, 4) for x in times],
    }


def card_metric(new: str, fixture: pathlib.Path, tmp_path: pathlib.Path, runs: int) -> dict:
    work = tmp_path / "card"
    shutil.copytree(fixture, work)
    plain = []
    for i in range(runs + 1):
        t0 = time.perf_counter()
        r = subprocess.run([new, "scan", str(work), "--format", "json"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        if r.returncode != 0:
            raise SystemExit("card baseline scan failed")
        if i > 0:
            plain.append(time.perf_counter() - t0)
    card_times = []
    card_size = 0
    for i in range(runs + 1):
        out = work / f"card-{i}.png"
        t0 = time.perf_counter()
        r = subprocess.run(
            [new, "scan", str(work), "--format", "json", "--card", str(out)],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        elapsed = time.perf_counter() - t0
        if r.returncode != 0:
            raise SystemExit(f"card scan failed: {r.returncode}")
        card_size = out.stat().st_size
        if i > 0:
            card_times.append(elapsed)
    return {
        "label": "0.3.0 scan --card PNG (polyglot fixture)",
        "runs": runs,
        "median_seconds": round(statistics.median(card_times), 4),
        "min_seconds": round(min(card_times), 4),
        "max_seconds": round(max(card_times), 4),
        "median_peak_mb": None,
        "plain_scan_median_seconds": round(statistics.median(plain), 4),
        "estimated_card_export_seconds": round(statistics.median(card_times) - statistics.median(plain), 4),
        "card_png_bytes": card_size,
        "samples_seconds": [round(x, 4) for x in card_times],
    }


def collect_metrics(old: str, new: str, bench: pathlib.Path, env: dict[str, str], args: argparse.Namespace) -> list[dict]:
    fixture = pathlib.Path(__file__).resolve().parent.parent / "tests" / "fixtures" / "polyglot"
    metrics = []
    for name, binary in (("0.2.0", old), ("0.3.0", new)):
        metrics.append(scan_metric(name, binary, bench, env, args))
    for name, binary in (("0.2.0", old), ("0.3.0", new)):
        metrics.append(diff_metric(name, binary, bench, env, args))
    for name, binary in (("0.2.0", old), ("0.3.0", new)):
        metrics.append(startup_metric(name, binary))
    with tempfile.TemporaryDirectory(prefix="vibelint-bench-") as tmp:
        tmp_path = pathlib.Path(tmp)
        for name, binary in (("0.2.0", old), ("0.3.0", new)):
            metrics.append(html_metric(name, binary, fixture, tmp_path, args.runs))
        metrics.append(card_metric(new, fixture, tmp_path, args.runs))
    return metrics


def format_metric(m: dict) -> str:
    extra = ""
    if "estimated_card_export_seconds" in m:
        extra = f" (plain scan {m['plain_scan_median_seconds']}s, delta {m['estimated_card_export_seconds']}s)"
    if "html_report_bytes" in m:
        extra += f" (HTML {m['html_report_bytes']} bytes)"
    peak = f", peak {m['median_peak_mb']} MB" if m.get("median_peak_mb") is not None else ""
    return f"{m['label']}: median {m['median_seconds']}s{peak}{extra}"


def main() -> int:
    args = parse_args()
    old = str(pathlib.Path(args.old).resolve())
    new = str(pathlib.Path(args.new).resolve())
    bench = pathlib.Path(args.bench_dir).resolve()
    env = dict(os.environ)
    env.pop("NO_COLOR", None)

    results = {
        "runs": args.runs,
        "threads": args.threads,
        "bench_dir_files": sum(1 for _ in bench.rglob("*") if _.is_file()),
        "metrics": collect_metrics(old, new, bench, env, args),
        "binary_bytes": {"0.2.0": os.path.getsize(old), "0.3.0": os.path.getsize(new)},
    }
    text = json.dumps(results, indent=2)
    if args.out:
        pathlib.Path(args.out).write_text(text + "\n", encoding="utf-8")
    for m in results["metrics"]:
        print(format_metric(m))
    print("binary bytes:", results["binary_bytes"])
    return 0


if __name__ == "__main__":
    sys.exit(main())
