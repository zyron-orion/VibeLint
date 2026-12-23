#!/usr/bin/env python3
"""Reproducible v0.4.0 benchmark harness (baseline 0.3.0 vs 0.4.0).

Generates deterministic TypeScript repositories (default 1000/10000/50000/100000
files), measures wall time and peak working set for the baseline and new release
binaries, a 1000-file ZIP archive, persistent-cache cold/hit runs, and HTML
report generation for a 5,000-finding project.

Example:
    python scripts/bench_v04.py --old D:/vibelint-target/release/vibelint.exe \
        --new D:/work/v04-target/release/vibelint.exe --work D:/bench-v04 \
        --out bench/results-v0.4.0.json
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
import zipfile


def make_repo(root: pathlib.Path, files: int, findings_every: int = 100, bucket: int = 50) -> None:
    marker = root / ".bench-ready"
    if marker.exists() and marker.read_text(encoding="utf-8").strip() == "bucketed-v2":
        return
    if root.exists():
        shutil.rmtree(root)
    src = root / "src"
    src.mkdir(parents=True)
    (root / "vibelint.toml").write_text('entries = ["src/main.ts"]\n', encoding="utf-8")
    (root / "package.json").write_text('{"name":"bench","main":"src/main.ts"}\n', encoding="utf-8")
    # Bucket roots keep the import graph depth at <= bucket size so neither
    # binary hits a recursive-reachability stack overflow on a 100k-deep chain.
    roots = list(range(0, files, bucket))
    main_lines = [f'import {{ fn{i} }} from "./f{i}";' for i in roots]
    main_lines += [f"console.log(fn{i}(1, 2));" for i in roots]
    (src / "main.ts").write_text("\n".join(main_lines) + "\n", encoding="utf-8")
    for i in range(files):
        nxt = i + 1
        chained = nxt < files and (i + 1) % bucket != 0
        imp = f'import {{ fn{nxt} }} from "./f{nxt}";\n' if chained else ""
        body = (
            f"{imp}export function fn{i}(a: number, b: number) {{\n"
            f"  const x = a * {i % 7 + 2} + b;\n"
            f"  const y = x + {i % 5};\n"
            f"  return y;\n"
            f"}}\n"
        )
        if chained:
            body += f"export function call{nxt}() {{ return fn{nxt}(1, 2); }}\n"
        if findings_every and i % findings_every == findings_every - 1:
            body += f"function unused{i}() {{ return {i}; }}\n"
        (src / f"f{i}.ts").write_text(body, encoding="utf-8")
    marker.write_text("bucketed-v2\n", encoding="utf-8")


def make_unreachable_repo(root: pathlib.Path, files: int) -> None:
    if (root / ".bench-ready").exists():
        return
    if root.exists():
        shutil.rmtree(root)
    src = root / "src"
    src.mkdir(parents=True)
    (root / "vibelint.toml").write_text('entries = ["src/main.ts"]\n', encoding="utf-8")
    (root / "package.json").write_text('{"name":"bench-dead","main":"src/main.ts"}\n', encoding="utf-8")
    (src / "main.ts").write_text("console.log(1);\n", encoding="utf-8")
    for i in range(files):
        (src / f"orphan{i}.ts").write_text(
            f"export function orphan{i}(a: number) {{\n  return a + {i};\n}}\n", encoding="utf-8"
        )
    (root / ".bench-ready").write_text("ok\n", encoding="utf-8")


def make_zip(repo: pathlib.Path, zip_path: pathlib.Path, prefix: str = "Project/") -> None:
    if zip_path.exists():
        return
    with zipfile.ZipFile(zip_path, "w", zipfile.ZIP_DEFLATED, compresslevel=6) as z:
        for p in sorted(repo.rglob("*")):
            if p.is_file() and p.name != ".bench-ready":
                z.write(p, prefix + p.relative_to(repo).as_posix())


def run_once(cmd: list[str], env: dict[str, str], cwd: pathlib.Path | None = None) -> dict:
    try:
        import psutil  # type: ignore
    except Exception:
        psutil = None
    start = time.perf_counter()
    # Temporary files avoid the classic PIPE deadlock when a report is larger
    # than the OS pipe buffer while the parent polls peak memory.
    with tempfile.TemporaryFile() as out_f, tempfile.TemporaryFile() as err_f:
        proc = subprocess.Popen(cmd, cwd=str(cwd) if cwd else None, env=env,
                                stdout=out_f, stderr=err_f)
        peak = 0
        if psutil is not None:
            try:
                p = psutil.Process(proc.pid)
                while proc.poll() is None:
                    try:
                        peak = max(peak, int(getattr(p.memory_info(), "peak_wset", 0)))
                    except Exception:
                        pass
                    time.sleep(0.01)
            except Exception:
                pass
        proc.wait()
        out_f.seek(0)
        err_f.seek(0)
        out = out_f.read()
        err = err_f.read()
    elapsed = time.perf_counter() - start
    return {"seconds": elapsed, "peak_mb": round(peak / (1024 * 1024), 1) if psutil else None,
            "code": proc.returncode, "stdout": out, "stderr": err}


def measure(label: str, cmd: list[str], env: dict[str, str], runs: int, warmup: int = 1) -> dict:
    samples = []
    last = None
    for i in range(runs + warmup):
        r = run_once(cmd, env)
        if r["code"] not in (0, 1, 3):
            raise SystemExit(f"{label} failed ({r['code']}): {r['stderr'][:500]!r}")
        if i >= warmup:
            samples.append(r)
            last = r
    secs = [s["seconds"] for s in samples]
    peaks = [s["peak_mb"] for s in samples if s["peak_mb"] is not None]
    return {
        "label": label,
        "runs": runs,
        "median_seconds": round(statistics.median(secs), 4),
        "min_seconds": round(min(secs), 4),
        "max_seconds": round(max(secs), 4),
        "median_peak_mb": round(statistics.median(peaks), 1) if peaks else None,
        "exit_code": last["code"] if last else None,
        "last_stdout": last["stdout"] if last else b"",
    }


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--old", required=True)
    ap.add_argument("--new", required=True)
    ap.add_argument("--work", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--sizes", default="1000,10000,50000,100000")
    ap.add_argument("--old-max", type=int, default=50000,
                    help="Largest file count for which the 0.3.0 baseline is timed (default 50000).")
    ap.add_argument("--threads", type=int, default=4)
    args = ap.parse_args()
    old = str(pathlib.Path(args.old).resolve())
    new = str(pathlib.Path(args.new).resolve())
    work = pathlib.Path(args.work).resolve()
    work.mkdir(parents=True, exist_ok=True)
    sizes = [int(x) for x in args.sizes.split(",")]
    base_env = dict(os.environ)
    base_env["NO_COLOR"] = "1"
    base_env["VIBELINT_NO_CACHE"] = "1"
    results: list[dict] = []
    report = {"host": {"platform": sys.platform, "threads": args.threads,
                       "old": old, "new": new, "sizes": sizes}}
    meta: dict = {"scans": [], "zip": None, "cache": None, "html": [], "notes": []}
    version_old = subprocess.run([old, "--version"], capture_output=True, text=True).stdout.strip()
    version_new = subprocess.run([new, "--version"], capture_output=True, text=True).stdout.strip()
    report["host"]["old_version"] = version_old
    report["host"]["new_version"] = version_new
    report["host"]["old_bytes"] = os.path.getsize(old)
    report["host"]["new_bytes"] = os.path.getsize(new)

    for n in sizes:
        repo = work / f"repo-{n}"
        make_repo(repo, n)
        runs = 3 if n <= 10000 else (2 if n <= 50000 else 1)
        old_m = None
        old_json = {}
        if n <= args.old_max:
            old_m = measure(f"0.3.0 scan {n}", [old, "scan", str(repo), "--format", "json", "--threads", str(args.threads)], base_env, runs)
            old_json = json.loads(old_m.pop("last_stdout") or b"{}")
        else:
            meta["notes"].append(
                f"0.3.0 baseline skipped for {n} files (--old-max {args.old_max}); final-run baseline process stalled at low CPU on 100000 files."
            )
        new_m = measure(f"0.4.0 scan {n}", [new, "scan", str(repo), "--format", "json", "--threads", str(args.threads), "--memory-mb", "64"], base_env, runs)
        new_json = json.loads(new_m.pop("last_stdout") or b"{}")
        entry = {
            "files": n,
            "runs": runs,
            "old": old_m,
            "new": new_m,
            "speedup": round(old_m["median_seconds"] / new_m["median_seconds"], 2) if old_m and new_m["median_seconds"] else None,
            "findings_old": len(old_json.get("findings", [])) if old_m else None,
            "findings_new": len(new_json.get("findings", [])),
            "analyzed_old": old_json.get("coverage", {}).get("analyzed") if old_m else None,
            "analyzed_new": new_json.get("coverage", {}).get("analyzed"),
            "new_batches": new_json.get("scan_stats", {}).get("batches"),
            "new_max_batch_bytes": new_json.get("scan_stats", {}).get("max_batch_bytes"),
        }
        meta["scans"].append(entry)
        print(n,
              "old", old_m["median_seconds"] if old_m else "skipped",
              "new", new_m["median_seconds"], "peak", new_m["median_peak_mb"], flush=True)

    # Archive benchmark: new binary scans a 1000-file ZIP; baseline does not support archives.
    zip_repo = work / "repo-1000"
    zip_path = work / "repo-1000.zip"
    make_zip(zip_repo, zip_path)
    env_zip = dict(base_env)
    env_zip["VIBELINT_ARCHIVE_TEMP_DIR"] = str(work)
    new_zip = measure("0.4.0 scan zip 1000", [new, "scan", str(zip_path), "--format", "json", "--threads", str(args.threads), "--memory-mb", "64"], env_zip, 3)
    zip_json = json.loads(new_zip.pop("last_stdout") or b"{}")
    old_zip = subprocess.run([old, "scan", str(zip_path), "--format", "json"], capture_output=True, env=base_env)
    meta["zip"] = {"new": new_zip, "new_findings": len(zip_json.get("findings", [])),
                   "new_analyzed": zip_json.get("coverage", {}).get("analyzed"),
                   "archive_bytes": zip_path.stat().st_size,
                   "old_exit_code": old_zip.returncode,
                   "old_error": old_zip.stderr.decode("utf-8", "replace").strip()[:200]}
    print("zip", new_zip["median_seconds"], "old_rc", old_zip.returncode, flush=True)

    # Cache benchmark on 10,000 files: cold miss, warm hit, changed-file miss.
    cache_dir = work / "cache-v04"
    if cache_dir.exists():
        shutil.rmtree(cache_dir)
    env_cache = dict(base_env)
    env_cache.pop("VIBELINT_NO_CACHE", None)
    env_cache["VIBELINT_CACHE_DIR"] = str(cache_dir)
    repo10 = work / "repo-10000"
    cold_cmd = [new, "scan", str(repo10), "--format", "json", "--threads", str(args.threads), "--memory-mb", "64"]
    # A true cold miss gets no warmup. The following runs are warm hits.
    cold = measure("0.4.0 cache cold 10000", cold_cmd, env_cache, 1, warmup=0)
    cold_json = json.loads(cold.pop("last_stdout") or b"{}")
    hit = measure("0.4.0 cache hit 10000", cold_cmd, env_cache, 3, warmup=0)
    hit_json = json.loads(hit.pop("last_stdout") or b"{}")
    # Edit one file and verify the next run misses and reflects the change.
    edited_file = repo10 / "src" / "f0.ts"
    original_text = edited_file.read_text(encoding="utf-8")
    edited_file.write_text(original_text + "function cacheBust() { return 42; }\n", encoding="utf-8")
    try:
        changed = measure("0.4.0 cache changed 10000", cold_cmd, env_cache, 1, warmup=0)
        changed_json = json.loads(changed.pop("last_stdout") or b"{}")
        changed_findings = len(changed_json.get("findings", []))
        original_findings = len(cold_json.get("findings", []))
        entries_after_change = len(list(cache_dir.glob("scan-*.json"))) if cache_dir.exists() else 0
    finally:
        edited_file.write_text(original_text, encoding="utf-8")
    # Restore consistency in shared cache directory for any later run.
    meta["cache"] = {"cold": cold, "hit": hit, "changed": changed,
                     "identical_findings": cold_json.get("findings") == hit_json.get("findings"),
                     "changed_findings": changed_findings,
                     "original_findings": original_findings,
                     "entries": len(list(cache_dir.glob("scan-*.json"))) if cache_dir.exists() else 0,
                     "entries_after_change": entries_after_change}
    print("cache cold", cold["median_seconds"], "hit", hit["median_seconds"],
          "changed", changed["median_seconds"], flush=True)

    # HTML report generation on a 5,000-finding project (5,000 unreachable modules).
    # 0.3.0 refuses output paths outside the scanned directory, so both reports are
    # written inside the project and removed before each run.
    dead_repo = work / "dead-10000"
    make_unreachable_repo(dead_repo, 5000)
    for label, binary in (("0.3.0", old), ("0.4.0", new)):
        out = dead_repo / f"dead-{label}.html"
        cmd = [binary, "scan", str(dead_repo), "--format", "html", "-o", str(out), "--threads", str(args.threads)]
        if label == "0.4.0":
            cmd += ["--memory-mb", "64"]
        # Remove output before each run; --output refuses overwrite.
        html_runs = []
        size = 0
        for i in range(4):
            if out.exists():
                out.unlink()
            r = run_once(cmd, base_env)
            if r["code"] not in (0, 1, 3):
                raise SystemExit(f"html {label} failed: {r['stderr'][:300]!r}")
            if i > 0:
                html_runs.append(r["seconds"])
            size = out.stat().st_size
        meta["html"].append({"version": label, "runs": 3,
                             "median_seconds": round(statistics.median(html_runs), 4),
                             "min_seconds": round(min(html_runs), 4),
                             "max_seconds": round(max(html_runs), 4),
                             "size_bytes": size})
        if out.exists():
            out.unlink()
        print("html", label, round(statistics.median(html_runs), 4), size, flush=True)

    report["results"] = meta
    out = pathlib.Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print("wrote", out)
    return 0


if __name__ == "__main__":
    sys.exit(main())
