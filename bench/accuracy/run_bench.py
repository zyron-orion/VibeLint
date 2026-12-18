#!/usr/bin/env python3
"""Reproducible VibeLint v0.2 accuracy benchmark.

Runs VibeLint and pinned external tools over a labeled corpus (and optional
holdout), normalizes outputs to function/file identities, scores TP/FP/FN and
precision/recall/F1 against reviewed labels, and writes machine-readable
results plus sanitized raw tool outputs.

Only the Python standard library is required. External tools are installed
outside the repository; see tools.lock.json and docs/accuracy.md.
"""

from __future__ import annotations

import argparse
import itertools
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
DEFAULT_WORK = REPO.parent / "bench-work"

LANG_SUFFIXES = {
    "python": (".py",),
    "go": (".go",),
    "java": (".java",),
    "javascript": (".js", ".ts", ".tsx", ".jsx"),
}

FUNC_PATTERNS = {
    "python": re.compile(r"^\s*(?:async\s+)?def\s+([A-Za-z_]\w*)\s*\("),
    "go": re.compile(r"^func\s+(?:\([^)]*\)\s*)?([A-Za-z_]\w*)\s*\("),
    "java": re.compile(
        r"^\s*(?:(?:public|protected|private|static|final|synchronized|native|abstract|default)\s+)*"
        r"(?:[A-Za-z_$][\w.$]*(?:<[^>{};]*>)?(?:\[\])*\s+)+"
        r"([A-Za-z_$]\w*)\s*\([^;{}]*\)\s*(?:throws\s+[^{]+)?\{"
    ),
    "javascript": re.compile(
        r"^\s*(?:export\s+)?(?:default\s+)?(?:async\s+)?function\s+([A-Za-z_$][\w$]*)\s*\("
    ),
}


def eprint(*args):
    print(*args, file=sys.stderr)


def norm_rel(path_str: str, project_dir: Path) -> str:
    """Return a POSIX path relative to project_dir."""
    raw = str(path_str).strip().replace("\\", "/")
    pdir = project_dir.resolve()
    try:
        p = Path(raw)
        if p.is_absolute():
            rel = p.resolve().relative_to(pdir)
            return rel.as_posix()
    except Exception:
        pass
    # Case-insensitive prefix match for Windows paths.
    low_raw = raw.lower()
    low_pdir = pdir.as_posix().lower()
    if low_raw.startswith(low_pdir + "/"):
        return raw[len(low_pdir) + 1 :]
    if low_raw == low_pdir:
        return ""
    # Relative paths such as "src\\benchpy\\x.py" or "src/benchpy/x.py".
    return raw.lstrip("./")


def source_files(project_dir: Path, lang: str) -> list[str]:
    suffixes = LANG_SUFFIXES[lang]
    out = []
    for p in sorted(project_dir.rglob("*")):
        if not p.is_file():
            continue
        if any(part in {".git", "node_modules", "target", "__pycache__"} for part in p.parts):
            continue
        if p.suffix in suffixes:
            out.append(p.relative_to(project_dir).as_posix())
    return out


def build_function_ranges(project_dir: Path, lang: str):
    """Map relative file -> sorted [(start_line, function_name)]."""
    pattern = FUNC_PATTERNS[lang]
    result = {}
    for rel in source_files(project_dir, lang):
        path = project_dir / rel
        starts = []
        try:
            lines = path.read_text(encoding="utf-8", errors="replace").splitlines()
        except OSError:
            continue
        for i, line in enumerate(lines, start=1):
            m = pattern.match(line)
            if m:
                starts.append((i, m.group(1)))
        starts.sort()
        result[rel] = starts
    return result


def enclosing_identity(ranges, rel: str, line: int):
    starts = ranges.get(rel)
    if not starts:
        return None
    chosen = None
    for start, name in starts:
        if start <= line:
            chosen = name
        else:
            break
    if chosen is None:
        return None
    return f"{rel}::{chosen}"


def canonical_pair(a: str, b: str):
    return (a, b) if a <= b else (b, a)


class Labels:
    def __init__(self, raw: dict, lang: str, project_dir: Path, ranges: dict):
        self.lang = lang
        self.project_dir = project_dir
        self.ranges = ranges
        self.raw = raw
        self.threshold = int(raw.get("thresholds", {}).get("max_complexity", 10)) if "thresholds" in raw else 10
        # top-level thresholds are copied by caller
        self.complexity = []
        self.cx_by_id = {}
        self.cx_by_name = {}
        for item in raw.get("complexity", []):
            ident = f"{item['file']}::{item['function']}"
            item = dict(item)
            item["id"] = ident
            self.complexity.append(item)
            self.cx_by_id[ident] = item
            self.cx_by_name.setdefault(item["function"], []).append(ident)
        clones = raw.get("clones", {})
        prefix = clones.get("candidate_prefix", "")
        self.clone_candidates = []
        for c in clones.get("candidates", []):
            full = prefix + c if "::" in c and not c.startswith(prefix) else c
            # Candidate entries are relative to the candidate prefix.
            if not any(full == f"{x['file']}::{x['function']}" for x in self.complexity):
                full = prefix + c
            self.clone_candidates.append(full)
        self.clone_candidates = sorted(set(self.clone_candidates))
        self.clone_positives = set()
        for a, b in clones.get("positive_pairs", []):
            fa = prefix + a
            fb = prefix + b
            self.clone_positives.add(canonical_pair(fa, fb))
        self.clone_non_normalized = set()
        for a, b in clones.get("non_normalized_positive_pairs", []):
            fa = prefix + a
            fb = prefix + b
            self.clone_non_normalized.add(canonical_pair(fa, fb))
        all_pairs = {canonical_pair(a, b) for a, b in itertools.combinations(self.clone_candidates, 2)}
        # Negative labels are all candidate pairs that are not positives. The
        # renamed (Type-2) positives are still excluded from negatives.
        self.clone_negatives = all_pairs - self.clone_positives
        self.dead_functions = {}
        for item in raw.get("dead_functions", []):
            ident = f"{item['file']}::{item['function']}"
            self.dead_functions[ident] = dict(item, id=ident)
        self.dead_files = {item["file"]: dict(item, id=item["file"]) for item in raw.get("dead_files", [])}

    def resolve_cx(self, rel: str, name: str):
        ident = f"{rel}::{name}"
        if ident in self.cx_by_id:
            return ident
        # Python class methods are labeled by their simple name; tools may
        # prefix the class (e.g. Worker.__hidden).
        if "." in name:
            short = name.rsplit(".", 1)[-1]
            cand = f"{rel}::{short}"
            if cand in self.cx_by_id:
                return cand
        # Some tools emit the name without a path we recognize; use unique name
        # only when unambiguous.
        ids = self.cx_by_name.get(name, [])
        if len(ids) == 1:
            return ids[0]
        return None

    def resolve_by_path_line(self, rel: str, line: int):
        return enclosing_identity(self.ranges, rel, line)

    def cx_positives(self):
        return {item["id"] for item in self.complexity if item.get("over_threshold")}

    def cx_negatives(self):
        return {item["id"] for item in self.complexity if not item.get("over_threshold")}

    def dead_positives(self):
        return {i for i, item in self.dead_functions.items() if item.get("dead")}

    def dead_negatives(self):
        return {i for i, item in self.dead_functions.items() if not item.get("dead")}

    def dead_file_positives(self):
        return {i for i, item in self.dead_files.items() if item.get("dead")}

    def dead_file_negatives(self):
        return {i for i, item in self.dead_files.items() if not item.get("dead")}

    def clone_sets(self, tool: str):
        """Comparable clone label sets for a tool.

        jscpd is a literal token matcher and does not normalize bound
        identifiers, so Type-2 renamed clones are excluded from its
        denominators and recorded as non-comparable case-level entries.
        """
        if tool == "jscpd":
            return self.clone_positives - self.clone_non_normalized, self.clone_negatives
        return self.clone_positives, self.clone_negatives


class ToolPaths:
    def __init__(self, work: Path, vibelint: Path | None, java_home: str | None):
        self.work = work
        win = os.name == "nt"
        self.win = win
        self.venv_py = work / "venv" / ("Scripts/python.exe" if win else "bin/python")
        self.ruff = work / "venv" / ("Scripts/ruff.exe" if win else "bin/ruff")
        self.npm_bin = work / "npm" / "node_modules" / ".bin"
        self.gocyclo = work / "gopath" / "bin" / ("gocyclo.exe" if win else "gocyclo")
        self.go_root = work / "tools" / "go" / "go"
        self.pmd = work / "tools" / "pmd" / "pmd-bin-7.9.0" / "bin" / ("pmd.bat" if win else "pmd")
        self.staticcheck = (
            work / "tools" / "staticcheck" / "staticcheck" / ("staticcheck.exe" if win else "staticcheck")
        )
        self.go_bin = self.go_root / "bin" / ("go.exe" if win else "go")
        self.gopath = work / "gopath"
        self.gocache = work / "gocache"
        self.java_home = java_home or os.environ.get("JAVA_HOME")
        self.vibelint = vibelint

    def node_bin(self, name: str):
        suffix = ".cmd" if self.win else ""
        return self.npm_bin / f"{name}{suffix}"

    def base_env(self):
        env = os.environ.copy()
        env.setdefault("PYTHONIOENCODING", "utf-8")
        if self.node_bin("eslint").exists():
            env["NODE_PATH"] = str(self.work / "npm" / "node_modules")
        env["PATH"] = str(self.node_bin("eslint").parent) + os.pathsep + env.get("PATH", "")
        return env

    def go_env(self):
        env = self.base_env()
        env["GOROOT"] = str(self.go_root)
        env["GOPATH"] = str(self.gopath)
        env["GOCACHE"] = str(self.gocache)
        env["PATH"] = (
            str(self.go_bin.parent)
            + os.pathsep
            + str(self.gopath / "bin")
            + os.pathsep
            + env.get("PATH", "")
        )
        return env

    def pmd_env(self):
        env = self.base_env()
        if self.java_home:
            env["JAVA_HOME"] = str(self.java_home)
            java_bin = Path(self.java_home) / "bin"
            env["PATH"] = str(java_bin) + os.pathsep + env.get("PATH", "")
        return env


class Context:
    """One language project execution context."""

    def __init__(self, args, lang: str, lang_labels: dict, hypotheses: dict | None = None):
        self.args = args
        self.lang = lang
        self.label_data = lang_labels
        self.project_dir = Path(args.dataset_dir) / lang_labels["project"]
        self.ranges = build_function_ranges(self.project_dir, lang)
        self.labels = Labels({**lang_labels, "thresholds": args.thresholds}, lang, self.project_dir, self.ranges)
        self.paths = args.paths
        self.dataset_name = args.dataset_name
        self.results_dir = Path(args.results_dir).resolve()
        self.raw_dir = self.results_dir / "raw" / self.dataset_name / lang
        self.raw_dir.mkdir(parents=True, exist_ok=True)
        self.temp = Path(tempfile.mkdtemp(prefix="vibelint-bench-"))
        self.commands = {}
        self.versions = args.versions
        self.noncomparable = []

    def cleanup(self):
        shutil.rmtree(self.temp, ignore_errors=True)

    def replacements(self):
        return {
            str(self.project_dir): "<PROJECT>",
            str(self.project_dir.resolve()): "<PROJECT>",
            str(REPO): "<REPO>",
            str(REPO.resolve()): "<REPO>",
            str(self.paths.work): "<BENCH_WORK>",
            str(self.paths.work.resolve()): "<BENCH_WORK>",
            str(self.temp): "<TMP>",
            str(self.temp.resolve()): "<TMP>",
        }

    def sanitize(self, text: str) -> str:
        if not text:
            return text
        reps = self.replacements()
        for old in sorted(reps, key=len, reverse=True):
            new = reps[old]
            text = text.replace(old, new)
            if "\\" in old:
                text = text.replace(old.replace("\\", "/"), new)
        # Paths of installed external tools / binaries.
        for token, placeholder in [
            (str(self.paths.venv_py), "<VENV_PYTHON>"),
            (str(self.paths.ruff), "<RUFF>"),
            (str(self.paths.gocyclo), "<GOCYCLO>"),
            (str(self.paths.pmd), "<PMD>"),
            (str(self.paths.staticcheck), "<STATICCHECK>"),
            (str(self.paths.npm_bin), "<NODE_BIN>"),
            (str(self.paths.go_root), "<GOROOT>"),
            (str(self.paths.java_home), "<JAVA_HOME>") if self.paths.java_home else ("", ""),
            (str(self.paths.vibelint), "<VIBELINT>") if self.paths.vibelint else ("", ""),
        ]:
            if token:
                text = text.replace(token, placeholder)
                text = text.replace(token.replace("\\", "/"), placeholder)
        # Some tools (Node error formatters) print Windows paths with doubled
        # backslashes (`D:\\...`), so also replace the escaped form.
        for old in sorted(reps, key=len, reverse=True):
            escaped = old.replace("\\", "\\\\")
            if escaped != old:
                text = text.replace(escaped, reps[old])
        # Defensive: strip any remaining user-profile absolute path.
        text = re.sub(r"(?i)[A-Za-z]:\\\\+Users\\\\+[^\\\s\"']+", "<HOME>", text)
        text = re.sub(r"(?i)[A-Za-z]:\\+Users\\+[^\\\s\"']+", "<HOME>", text)
        text = re.sub(r"(?i)[A-Za-z]:/Users/[^/\s\"']+", "<HOME>", text)
        return text

    def base_env(self):
        env = os.environ.copy()
        env.setdefault("PYTHONIOENCODING", "utf-8")
        if self.paths.node_bin("eslint").exists():
            env["NODE_PATH"] = str(self.paths.work / "npm" / "node_modules")
        env["PATH"] = str(self.paths.node_bin("eslint").parent) + os.pathsep + env.get("PATH", "")
        return env

    def go_env(self):
        env = self.base_env()
        env["GOROOT"] = str(self.paths.go_root)
        env["GOPATH"] = str(self.paths.gopath)
        env["GOCACHE"] = str(self.paths.gocache)
        env["PATH"] = (
            str(self.paths.go_bin.parent)
            + os.pathsep
            + str(self.paths.gopath / "bin")
            + os.pathsep
            + env.get("PATH", "")
        )
        return env

    def pmd_env(self):
        env = self.base_env()
        if self.paths.java_home:
            env["JAVA_HOME"] = str(self.paths.java_home)
            java_bin = Path(self.paths.java_home) / "bin"
            env["PATH"] = str(java_bin) + os.pathsep + env.get("PATH", "")
        return env

    def run(self, tool: str, cmd: list[str], *, cwd: Path | None = None, env: dict | None = None, ext: str = "txt"):
        cmd_str = [str(x) for x in cmd]
        proc = subprocess.run(
            cmd_str,
            cwd=str(cwd) if cwd else None,
            env=env,
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
        )
        safe_cmd = [self.sanitize(x) for x in cmd_str]
        self.commands[tool] = {
            "command": safe_cmd,
            "cwd": self.sanitize(str(cwd)) if cwd else None,
            "exit_code": proc.returncode,
        }
        raw_path = self.raw_dir / f"{tool}.{ext}"
        raw_path.write_text(self.sanitize(proc.stdout), encoding="utf-8", newline="\n")
        if proc.stderr.strip():
            (self.raw_dir / f"{tool}.stderr.txt").write_text(
                self.sanitize(proc.stderr), encoding="utf-8", newline="\n"
            )
        return proc

    def add_noncomparable(self, family: str, tool: str, item, reason: str):
        self.noncomparable.append(
            {"language": self.lang, "family": family, "tool": tool, "item": item, "reason": reason}
        )

    def coverage(self, tool: str, files_reported, source: str):
        total = len(source_files(self.project_dir, self.lang))
        if files_reported is None:
            return {
                "files_total": total,
                "files_reported": None,
                "coverage": None,
                "source": source,
            }
        files_reported = int(files_reported)
        return {
            "files_total": total,
            "files_reported": files_reported,
            "coverage": round(files_reported / total, 4) if total else None,
            "source": source,
        }

    def unknown_cx(self, tool: str, rel: str, name: str, score=None):
        self.add_noncomparable(
            "complexity",
            tool,
            {"file": rel, "function": name, "score": score},
            "function not present in reviewed complexity labels",
        )


# ---------------------------------------------------------------------------
# Tool adapters. Each returns a dict with predictions and raw scores.
# ---------------------------------------------------------------------------


def parse_vibelint(proc_stdout: str, ctx: Context, *, collect_scores=False):
    try:
        report = json.loads(proc_stdout)
    except Exception as exc:
        return {"ok": False, "error": f"invalid JSON: {exc}", "predictions": set(), "scores": {}}
    labels = ctx.labels
    threshold = labels.threshold
    scores = {}
    cx_pred = set()
    dead_pred = set()
    dead_file_pred = set()
    clone_pred = set()
    unmatched = []
    for f in report.get("findings", []):
        rule = f.get("rule_id", "")
        loc = f.get("location", {})
        rel = norm_rel(loc.get("path", ""), ctx.project_dir)
        msg = f.get("message", "")
        evidence = f.get("evidence", [])
        if rule == "CPLX001":
            m = re.search(r"function `([^`]+)` has cyclomatic complexity (\d+)", msg)
            if not m:
                unmatched.append({"rule": rule, "message": msg})
                continue
            name = m.group(1)
            score = int(m.group(2))
            ident = labels.resolve_cx(rel, name)
            if ident is None:
                if collect_scores:
                    ctx.unknown_cx("vibelint", rel, name, score)
                else:
                    ctx.add_noncomparable(
                        "complexity", "vibelint", {"file": rel, "function": name, "score": score},
                        "function not present in reviewed complexity labels",
                    )
                continue
            scores[ident] = score
            if score > threshold:
                cx_pred.add(ident)
        elif rule == "DEAD002":
            symbol = next((e.get("detail", "") for e in evidence if e.get("kind") == "symbol"), "")
            name = re.split(r"[#.:]", symbol)[-1] if symbol else ""
            if not name:
                unmatched.append({"rule": rule, "message": msg})
                continue
            dead_pred.add(f"{rel}::{name}")
        elif rule == "DEAD001":
            dead_file_pred.add(rel)
        elif rule == "DUP001":
            members_ev = next((e.get("detail", "") for e in evidence if e.get("kind") == "members"), "")
            symbols = [e.get("detail", "") for e in evidence if e.get("kind") == "symbol"]
            idents = []
            locs = [x.strip() for x in members_ev.split(",") if x.strip()]
            for idx, loc in enumerate(locs):
                parts = loc.rsplit(":", 2)
                if len(parts) != 3:
                    continue
                path_part, line_part = parts[0], parts[1]
                try:
                    line = int(line_part)
                except ValueError:
                    line = 0
                mrel = norm_rel(path_part, ctx.project_dir)
                ident = None
                if idx < len(symbols):
                    ident = labels.resolve_cx(mrel, symbols[idx])
                if ident is None:
                    ident = labels.resolve_by_path_line(mrel, line)
                if ident:
                    idents.append(ident)
            idents = sorted(set(idents))
            if len(idents) < 2:
                unmatched.append({"rule": rule, "message": msg})
                continue
            for a, b in itertools.combinations(idents, 2):
                clone_pred.add(canonical_pair(a, b))
    return {
        "ok": True,
        "predictions": {
            "complexity": cx_pred,
            "dead_functions": dead_pred,
            "dead_files": dead_file_pred,
            "clones": clone_pred,
        },
        "scores": scores,
        "unmatched": unmatched,
        "report": report,
    }


def run_vibelint(ctx: Context):
    vibelint = ctx.paths.vibelint
    if vibelint is None or not Path(vibelint).exists():
        raise SystemExit(f"VibeLint binary not found: {vibelint}")
    cmd = [str(vibelint), "scan", str(ctx.project_dir), "--format", "json"]
    proc = ctx.run("vibelint", cmd, ext="json")
    parsed = parse_vibelint(proc.stdout, ctx)
    parsed["exit_code"] = proc.returncode
    if parsed["ok"]:
        cov = parsed["report"].get("coverage", {})
        lang_counts = cov.get("languages", {}) or {}
        analyzed_lang = sum(
            v for k, v in lang_counts.items()
            if (ctx.lang == "javascript" and k in ("javascript", "typescript")) or k == ctx.lang
        )
        # Some VibeLint coverage language keys use "js"/"ts"; accept those too.
        if ctx.lang == "javascript":
            analyzed_lang = sum(v for k, v in lang_counts.items() if k in ("javascript", "typescript", "js", "ts"))
        parsed["coverage"] = ctx.coverage("vibelint", analyzed_lang, "vibelint scan coverage.languages")
        parsed["coverage"]["analyzed_total"] = cov.get("analyzed")
        parsed["coverage"]["failed"] = cov.get("failed")
    else:
        parsed["coverage"] = ctx.coverage("vibelint", None, "not available")
    # Raw scores: run with max_complexity=1 to expose all scores >= 2.
    raw_cfg = ctx.project_dir / ctx.label_data.get("raw_config", "vibelint.max1.toml")
    if raw_cfg.exists():
        cmd_raw = [str(vibelint), "scan", str(ctx.project_dir), "--config", str(raw_cfg), "--format", "json"]
        proc_raw = ctx.run("vibelint_raw", cmd_raw, ext="json")
        parsed_raw = parse_vibelint(proc_raw.stdout, ctx, collect_scores=True)
        parsed["scores"] = parsed_raw.get("scores", {})
    else:
        parsed["scores"] = {}
    return parsed


def run_radon(ctx: Context):
    project = ctx.project_dir
    cmd = [str(ctx.paths.venv_py), "-m", "radon", "cc", "-j", "-s", str(project / "src")]
    proc = ctx.run("radon", cmd, ext="json")
    scores = {}
    files_seen = set()
    try:
        data = json.loads(proc.stdout)
    except Exception as exc:
        return {"ok": False, "error": f"invalid JSON: {exc}", "predictions": set(), "scores": {}, "exit_code": proc.returncode,
                "coverage": ctx.coverage("radon", None, "not available")}
    for fn, blocks in data.items():
        rel = norm_rel(fn, project)
        files_seen.add(rel)
        for b in blocks:
            btype = b.get("type")
            name = b.get("name", "")
            if btype not in ("function", "method"):
                ctx.add_noncomparable(
                    "complexity", "radon", {"file": rel, "function": name, "type": btype, "score": b.get("complexity")},
                    "class/aggregate block is not a function identity",
                )
                continue
            ident = ctx.labels.resolve_cx(rel, name)
            if ident is None:
                ctx.unknown_cx("radon", rel, name, b.get("complexity"))
                continue
            scores[ident] = int(b.get("complexity"))
    pred = {i for i, s in scores.items() if s > ctx.labels.threshold}
    return {
        "ok": True,
        "exit_code": proc.returncode,
        "predictions": pred,
        "scores": scores,
        "coverage": ctx.coverage("radon", len(files_seen), "radon JSON file keys"),
    }


def run_ruff(ctx: Context):
    cfg = ctx.temp / "ruff.toml"
    cfg.write_text('[lint]\nselect = ["C901"]\n[lint.mccabe]\nmax-complexity = 0\n', encoding="utf-8")
    ruff_exe = str(ctx.paths.ruff) if ctx.paths.ruff.exists() else str(ctx.paths.venv_py)
    cmd = [ruff_exe] + ([] if ctx.paths.ruff.exists() else ["-m", "ruff"]) + [
        "check", str(ctx.project_dir), "--config", str(cfg), "--output-format", "json"
    ]
    proc = ctx.run("ruff", cmd, ext="json")
    scores = {}
    files_with_findings = set()
    try:
        data = json.loads(proc.stdout)
    except Exception as exc:
        return {"ok": False, "error": f"invalid JSON: {exc}", "predictions": set(), "scores": {}, "exit_code": proc.returncode,
                "coverage": ctx.coverage("ruff", None, "not available")}
    for diag in data:
        if diag.get("code") != "C901":
            continue
        rel = norm_rel(diag.get("filename", ""), ctx.project_dir)
        msg = diag.get("message", "")
        m = re.match(r"`([^`]+)` is too complex \((\d+) >", msg)
        if not m:
            ctx.add_noncomparable("complexity", "ruff", {"file": rel, "message": msg}, "unparsed C901 message")
            continue
        files_with_findings.add(rel)
        ident = ctx.labels.resolve_cx(rel, m.group(1))
        if ident is None:
            ctx.unknown_cx("ruff", rel, m.group(1), int(m.group(2)))
            continue
        scores[ident] = int(m.group(2))
    pred = {i for i, s in scores.items() if s > ctx.labels.threshold}
    return {
        "ok": True,
        "exit_code": proc.returncode,
        "predictions": pred,
        "scores": scores,
        "coverage": ctx.coverage("ruff", None, "not reported by Ruff JSON (findings only)"),
    }


def run_vulture(ctx: Context):
    # Run from the project directory with a relative path so Vulture emits
    # project-relative paths (it relativizes output against the cwd on Windows).
    cmd = [str(ctx.paths.venv_py), "-m", "vulture", "src", "--min-confidence", "60"]
    proc = ctx.run("vulture", cmd, cwd=ctx.project_dir, ext="txt")
    pred = set()
    pat = re.compile(r"^(.*?):(\d+): unused (?:function|method) '([^']+)'")
    for line in proc.stdout.splitlines():
        m = pat.match(line)
        if not m:
            continue
        rel = norm_rel(m.group(1), ctx.project_dir)
        name = m.group(3)
        pred.add(f"{rel}::{name}")
    return {
        "ok": proc.returncode in (0, 1, 3),
        "exit_code": proc.returncode,
        "predictions": pred,
        "coverage": ctx.coverage("vulture", None, "not reported by Vulture (findings only)"),
    }


def run_gocyclo(ctx: Context):
    files = [str(ctx.project_dir / rel) for rel in source_files(ctx.project_dir, "go")]
    cmd = [str(ctx.paths.gocyclo), "-over", "0"] + files
    proc = ctx.run("gocyclo", cmd, ext="txt")
    scores = {}
    files_seen = set()
    for line in proc.stdout.splitlines():
        line = line.strip()
        if not line:
            continue
        left, line_s, col_s = line.rsplit(":", 2)
        try:
            int(line_s)
        except ValueError:
            continue
        parts = left.split(None, 3)
        if len(parts) != 4:
            continue
        comp_s, _pkg, func_raw, file_part = parts
        m = re.search(r"\(([^)]*)\)\.([A-Za-z_]\w*)$", func_raw)
        name = m.group(2) if m else func_raw.rsplit(".", 1)[-1]
        rel = norm_rel(file_part, ctx.project_dir)
        files_seen.add(rel)
        ident = ctx.labels.resolve_cx(rel, name)
        if ident is None:
            ctx.unknown_cx("gocyclo", rel, name, int(comp_s))
            continue
        scores[ident] = int(comp_s)
    pred = {i for i, s in scores.items() if s > ctx.labels.threshold}
    return {
        "ok": proc.returncode in (0, 1),
        "exit_code": proc.returncode,
        "predictions": pred,
        "scores": scores,
        "coverage": ctx.coverage("gocyclo", len(files_seen), "files present in gocyclo -over 0 output"),
    }


def run_staticcheck(ctx: Context):
    # Build only the checked-in Go fixtures. Never score compiler errors as misses.
    build = ctx.run("go_build", [str(ctx.paths.go_bin), "build", "./..."], cwd=ctx.project_dir, env=ctx.go_env())
    if build.returncode:
        raise RuntimeError("Go fixture did not compile. See go_build.stderr.txt")
    cmd = [str(ctx.paths.staticcheck), "-checks", "U1000", "./..."]
    proc = ctx.run("staticcheck", cmd, cwd=ctx.project_dir, env=ctx.go_env(), ext="txt")
    pred = set()
    pat = re.compile(r"^([^:]+):(\d+):\d+: func (.+?) is unused \(U1000\)\s*$")
    if "(compile)" in proc.stdout + proc.stderr or (proc.returncode and "(U1000)" not in proc.stdout):
        raise RuntimeError("Staticcheck did not produce valid unused-symbol results")
    for line in proc.stdout.splitlines():
        m = pat.match(line)
        if not m:
            continue
        rel = norm_rel(m.group(1), ctx.project_dir)
        expr = m.group(3)
        # staticcheck prints package functions as "name" and methods as
        # "receiverType.method".
        name = expr.rsplit(".", 1)[-1]
        pred.add(f"{rel}::{name}")
    return {
        "ok": proc.returncode in (0, 1),
        "exit_code": proc.returncode,
        "predictions": pred,
        "coverage": ctx.coverage("staticcheck", None, "not reported by staticcheck (findings only)"),
    }


def run_pmd(ctx: Context):
    ruleset = ctx.temp / "ruleset.xml"
    ruleset.write_text(
        """<?xml version="1.0"?>
<ruleset name="vibelint-accuracy" xmlns="http://pmd.sourceforge.net/ruleset/2.0.0">
  <description>VibeLint accuracy benchmark rules</description>
  <rule ref="category/java/design.xml/CyclomaticComplexity">
    <properties>
      <property name="methodReportLevel" value="1"/>
      <property name="classReportLevel" value="100000"/>
    </properties>
  </rule>
  <rule ref="category/java/bestpractices.xml/UnusedPrivateMethod"/>
</ruleset>
""",
        encoding="utf-8",
    )
    cmd = [
        str(ctx.paths.pmd), "check", "--dir", (ctx.project_dir / "src").as_posix(),
        "-R", str(ruleset), "-f", "json", "--no-cache", "--no-progress",
    ]
    proc = ctx.run("pmd", cmd, env=ctx.pmd_env(), ext="json")
    scores = {}
    dead_pred = set()
    files_seen = set()
    try:
        data = json.loads(proc.stdout)
    except Exception as exc:
        return {
            "ok": False, "error": f"invalid JSON: {exc}", "predictions": {"complexity": set(), "dead_functions": set()},
            "scores": {}, "exit_code": proc.returncode,
            "coverage": ctx.coverage("pmd", None, "not available"),
        }
    for fobj in data.get("files", []):
        rel = norm_rel(fobj.get("filename", ""), ctx.project_dir)
        if fobj.get("violations"):
            files_seen.add(rel)
        for v in fobj.get("violations", []):
            rule = v.get("rule", "")
            desc = v.get("description", "")
            if rule == "CyclomaticComplexity":
                m = re.search(r"The method '([^'(]+)(?:\([^']*\))?' has a cyclomatic complexity of (\d+)", desc)
                if not m:
                    ctx.add_noncomparable("complexity", "pmd", {"file": rel, "message": desc}, "unparsed complexity violation")
                    continue
                name, score = m.group(1), int(m.group(2))
                ident = ctx.labels.resolve_cx(rel, name)
                if ident is None:
                    ctx.unknown_cx("pmd", rel, name, score)
                    continue
                scores[ident] = score
            elif rule == "UnusedPrivateMethod":
                m = re.search(r"such as '([^'(]+)", desc)
                if not m:
                    ctx.add_noncomparable("dead_functions", "pmd", {"file": rel, "message": desc}, "unparsed unused-private violation")
                    continue
                dead_pred.add(f"{rel}::{m.group(1)}")
            else:
                ctx.add_noncomparable("other", "pmd", {"file": rel, "rule": rule, "message": desc}, "rule not scored")
    pred = {i for i, s in scores.items() if s > ctx.labels.threshold}
    return {
        "ok": proc.returncode in (0, 4),
        "exit_code": proc.returncode,
        "predictions": {"complexity": pred, "dead_functions": dead_pred},
        "scores": scores,
        "coverage": ctx.coverage("pmd", len(files_seen), "files with PMD JSON violations (methodReportLevel=1)"),
    }


def run_eslint(ctx: Context):
    cfg = ctx.temp / "eslint.config.cjs"
    cfg.write_text(
        """const tsParser = require('@typescript-eslint/parser');
module.exports = [{
  files: ['**/*.js', '**/*.ts'],
  languageOptions: { parser: tsParser, ecmaVersion: 2022, sourceType: 'module' },
  rules: { complexity: ['error', 0] }
}];
""",
        encoding="utf-8",
    )
    cmd = [str(ctx.paths.node_bin("eslint")), "--config", str(cfg), "--format", "json", "src"]
    proc = ctx.run("eslint", cmd, cwd=ctx.project_dir, env=ctx.base_env(), ext="json")
    scores = {}
    files_seen = set()
    try:
        data = json.loads(proc.stdout)
    except Exception as exc:
        return {
            "ok": False, "error": f"invalid JSON: {exc}", "predictions": set(), "scores": {},
            "exit_code": proc.returncode, "coverage": ctx.coverage("eslint", None, "not available"),
        }
    for fobj in data:
        rel = norm_rel(fobj.get("filePath", ""), ctx.project_dir)
        files_seen.add(rel)
        for msg in fobj.get("messages", []):
            if msg.get("ruleId") != "complexity":
                if msg.get("fatal") or msg.get("ruleId") is None:
                    ctx.add_noncomparable(
                        "complexity", "eslint", {"file": rel, "message": msg.get("message")},
                        "parser/configuration diagnostic from ESLint",
                    )
                continue
            text = msg.get("message", "")
            m = re.search(r"Function '([^']*)' has a complexity of (\d+)", text)
            if not m:
                ctx.add_noncomparable("complexity", "eslint", {"file": rel, "message": text}, "unparsed complexity message")
                continue
            name, score = m.group(1), int(m.group(2))
            if not name:
                ident = ctx.labels.resolve_by_path_line(rel, int(msg.get("line", 0)))
            else:
                ident = ctx.labels.resolve_cx(rel, name)
            if ident is None:
                ctx.unknown_cx("eslint", rel, name or "<anonymous>", score)
                continue
            scores[ident] = score
    pred = {i for i, s in scores.items() if s > ctx.labels.threshold}
    return {
        "ok": proc.returncode in (0, 1),
        "exit_code": proc.returncode,
        "predictions": pred,
        "scores": scores,
        "coverage": ctx.coverage("eslint", len(files_seen), "files listed in ESLint JSON output"),
    }


def run_knip(ctx: Context):
    cmd = [str(ctx.paths.node_bin("knip")), "--reporter", "json", "--no-progress"]
    proc = ctx.run("knip", cmd, cwd=ctx.project_dir, env=ctx.base_env(), ext="json")
    files = set()
    try:
        data = json.loads(proc.stdout)
    except Exception as exc:
        return {
            "ok": False, "error": f"invalid JSON: {exc}", "predictions": set(),
            "exit_code": proc.returncode, "coverage": ctx.coverage("knip", None, "not available"),
        }
    for item in data.get("files", []) or []:
        files.add(norm_rel(item, ctx.project_dir))
    return {
        "ok": proc.returncode in (0, 1),
        "exit_code": proc.returncode,
        "predictions": files,
        "coverage": ctx.coverage("knip", None, "not reported by Knip (project analysis; only findings emitted)"),
    }


def run_jscpd(ctx: Context):
    outdir = ctx.temp / "jscpd"
    outdir.mkdir(parents=True, exist_ok=True)
    fmt = {
        "python": "python",
        "go": "go",
        "java": "java",
        "javascript": "javascript,typescript",
    }[ctx.lang]
    # jscpd wants a directory to scan and resolves report paths relative to
    # cwd. Projects with a `src/` tree are scanned in place. Go's idiomatic
    # layout has no `src/`, and jscpd silently produces no report when handed
    # a project root directly, so stage a byte-identical `src/` copy (line
    # numbers stay valid) and strip the staging prefix from report paths.
    staged = not (ctx.project_dir / "src").exists()
    if staged:
        scan_root = ctx.temp / "jscpd_src"
        if scan_root.exists():
            shutil.rmtree(scan_root)
        (scan_root / "src").mkdir(parents=True)
        for rel in source_files(ctx.project_dir, ctx.lang):
            dst = scan_root / "src" / rel
            dst.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(ctx.project_dir / rel, dst)
    else:
        scan_root = ctx.project_dir
    cmd = [
        str(ctx.paths.node_bin("jscpd")), "src",
        "--min-tokens", "20",
        "--min-lines", "1",
        "--reporters", "json",
        "--output", str(outdir),
        "--format", fmt,
        "--exitCode", "0",
    ]
    proc = ctx.run("jscpd", cmd, cwd=scan_root, env=ctx.base_env(), ext="json")
    # `run()` saved stdout/stderr; they are only kept when the report is missing.
    stdout_file = ctx.raw_dir / "jscpd.stdout.txt"
    stderr_file = ctx.raw_dir / "jscpd.stderr.txt"
    saved_stdout = stdout_file.read_text(encoding="utf-8") if stdout_file.exists() else ""
    saved_stderr = stderr_file.read_text(encoding="utf-8") if stderr_file.exists() else ""
    report_path = outdir / "jscpd-report.json"
    pred = set()
    noncomp = []
    files_seen = set()

    def unstage(rel: str) -> str:
        if staged and rel.startswith("src/"):
            return rel[4:]
        return rel

    try:
        if not report_path.exists():
            raise FileNotFoundError("jscpd did not create jscpd-report.json")
        data = json.loads(report_path.read_text(encoding="utf-8"))
        # jscpd carries a wall-clock `detectionDate`; strip it so raw results
        # are deterministic across runs. Everything else is kept verbatim.
        if isinstance(data.get("statistics"), dict):
            data["statistics"].pop("detectionDate", None)
        if staged:
            # Report names are relative to the staged `src/` root.
            for fmt_obj in (data.get("statistics", {}).get("formats") or {}).values():
                srcs = fmt_obj.get("sources")
                if isinstance(srcs, dict):
                    fmt_obj["sources"] = {unstage(k): v for k, v in srcs.items()}
            for dup in data.get("duplicates", []) or []:
                for key in ("firstFile", "secondFile"):
                    obj = dup.get(key)
                    if isinstance(obj, dict) and isinstance(obj.get("name"), str):
                        obj["name"] = unstage(obj["name"])
        (ctx.raw_dir / "jscpd.json").write_text(
            ctx.sanitize(json.dumps(data, indent=2)), encoding="utf-8", newline="\n"
        )
        stdout_file.unlink(missing_ok=True)
        stderr_file.unlink(missing_ok=True)
        for fmt_obj in (data.get("statistics", {}).get("formats") or {}).values():
            for src_id in (fmt_obj.get("sources") or {}).keys():
                rel = norm_rel(unstage(src_id), ctx.project_dir)
                if rel in source_files(ctx.project_dir, ctx.lang):
                    files_seen.add(rel)
        for dup in data.get("duplicates", []) or []:
            a = dup.get("firstFile", {})
            b = dup.get("secondFile", {})
            ra = norm_rel(unstage(str(a.get("name", ""))), ctx.project_dir)
            rb = norm_rel(unstage(str(b.get("name", ""))), ctx.project_dir)
            la, lb = int(a.get("start", 0)), int(b.get("start", 0))
            ia = ctx.labels.resolve_by_path_line(ra, la)
            ib = ctx.labels.resolve_by_path_line(rb, lb)
            detail = {
                "first": {"file": ra, "start_line": la, "end_line": a.get("end"), "function": ia},
                "second": {"file": rb, "start_line": lb, "end_line": b.get("end"), "function": ib},
                "lines": dup.get("lines"),
            }
            if not ia or not ib:
                noncomp.append((detail, "fragment does not map to a reviewed function"))
                continue
            pair = canonical_pair(ia, ib)
            if pair in ctx.labels.clone_positives or pair in ctx.labels.clone_negatives:
                pred.add(pair)
            else:
                noncomp.append((detail, "pair is outside the reviewed function-clone label set (fragment-level match)"))
    except Exception as exc:
        out_text = (saved_stdout or "") + ("\n" if saved_stderr else "") + (saved_stderr or "")
        (ctx.raw_dir / "jscpd.json").write_text(ctx.sanitize(out_text.strip()), encoding="utf-8", newline="\n")
        return {
            "ok": False,
            "error": str(exc) + (": " + out_text.strip().splitlines()[0] if out_text.strip() else ""),
            "predictions": set(),
            "exit_code": proc.returncode,
            "coverage": ctx.coverage("jscpd", None, "not available"),
            "noncomparable_local": noncomp,
        }
    for detail, reason in noncomp:
        ctx.add_noncomparable("clones", "jscpd", detail, reason)
    return {
        "ok": proc.returncode == 0,
        "exit_code": proc.returncode,
        "predictions": pred,
        "coverage": ctx.coverage("jscpd", len(files_seen), "jscpd statistics.formats.*.sources"),
    }

# ---------------------------------------------------------------------------
# Scoring and output
# ---------------------------------------------------------------------------


def metrics_for(pred_set, positives, negatives):
    pred = set(pred_set)
    pos = set(positives)
    neg = set(negatives)
    tp = len(pred & pos)
    fp = len(pred & neg)
    fn = len(pos - pred)
    tn = len(neg - pred)
    unmatched = pred - pos - neg
    precision = tp / (tp + fp) if (tp + fp) > 0 else None
    recall = tp / (tp + fn) if (tp + fn) > 0 else None
    if precision is not None and recall is not None and (precision + recall) > 0:
        f1 = 2 * precision * recall / (precision + recall)
    elif precision is not None and recall is not None:
        f1 = 0.0
    else:
        f1 = None
    return {
        "tp": tp,
        "fp": fp,
        "fn": fn,
        "tn": tn,
        "n_positives": len(pos),
        "n_negatives": len(neg),
        "n_labeled": len(pos) + len(neg),
        "n_predictions": len(pred),
        "n_matched_predictions": len(pred & (pos | neg)),
        "n_unmatched_predictions": len(unmatched),
        "precision": precision,
        "recall": recall,
        "f1": f1,
    }


def make_entry(ctx: Context, tool: str, family: str, pred, pos, neg, result):
    if not result.get("ok") or (tool == "vibelint" and result.get("exit_code") != 0):
        raise RuntimeError(f"Refusing to score {ctx.lang}/{tool}: {result.get('error')} (exit {result.get('exit_code')})")
    entry = metrics_for(pred, pos, neg)
    entry["coverage"] = result.get("coverage", ctx.coverage(tool, None, "not reported"))
    entry["ran"] = bool(result.get("ok", False))
    entry["exit_code"] = result.get("exit_code")
    if result.get("error"):
        entry["error"] = result["error"]
    return entry


def collect_versions(ctx: Paths) -> dict:
    paths = ctx
    lock_path = HERE / "tools.lock.json"
    lock = json.loads(lock_path.read_text(encoding="utf-8")) if lock_path.exists() else {"tools": {}}
    versions = {}
    def grab(name, cmd, env=None, cwd=None):
        try:
            p = subprocess.run(cmd, capture_output=True, text=True, encoding="utf-8", errors="replace", env=env, cwd=cwd)
            text = (p.stdout + "\n" + p.stderr).strip()
            if p.returncode:
                raise ValueError(f"version probe failed for {name}")
            if name == "pmd":
                text = next(x for x in text.splitlines() if x.startswith("PMD ")).split()[1]
            if name == "gocyclo":
                text = next(x for x in text.splitlines() if "mod\tgithub.com/fzipp/gocyclo" in x).split()[2]
            versions[name] = text.splitlines()[0][:240] if text else None
        except Exception as exc:
            versions[name] = None
    if paths.vibelint and Path(paths.vibelint).exists():
        grab("vibelint", [str(paths.vibelint), "--version"])
    grab("radon", [str(paths.venv_py), "-m", "radon", "--version"])
    ruff_cmd = [str(paths.ruff)] if paths.ruff.exists() else [str(paths.venv_py), "-m", "ruff"]
    grab("ruff", ruff_cmd + ["--version"])
    grab("vulture", [str(paths.venv_py), "-m", "vulture", "--version"])
    grab("gocyclo", [str(paths.go_bin), "version", "-m", str(paths.gocyclo)])
    grab("go", [str(paths.go_bin), "env", "GOVERSION"])
    grab("pmd", [str(paths.pmd), "--version"], env=paths.pmd_env())
    grab("staticcheck", [str(paths.staticcheck), "-version"], env=paths.go_env())
    grab("eslint", [str(paths.node_bin("eslint")), "--version"], env=paths.base_env())
    grab("jscpd", [str(paths.node_bin("jscpd")), "--version"], env=paths.base_env())
    grab("knip", [str(paths.node_bin("knip")), "--version"], env=paths.base_env())
    for tool, package in [("typescript","typescript"), ("typescript-eslint-parser","@typescript-eslint/parser")]:
        manifest = paths.npm_bin.parent / package / "package.json"
        versions[tool] = json.loads(manifest.read_text(encoding="utf-8"))["version"]
    if any(not v for v in versions.values()):
        raise RuntimeError(f"Could not verify tool versions: {versions}")
    return versions


def fmt_score(value):
    if value is None:
        return "N/A"
    if isinstance(value, float):
        return f"{value:.3f}"
    return str(value)


def render_markdown(metrics, raw_cx, labels_all, noncomparable):
    lines = []
    lines.append("## Metric tables")
    lines.append("")
    family_order = ["complexity", "clones", "dead_functions", "dead_files"]
    family_titles = {
        "complexity": "CPLX001 / complexity (> 10)",
        "clones": "DUP001 / clones",
        "dead_functions": "DEAD002 / unused internal functions & methods",
        "dead_files": "DEAD001 / unreachable files",
    }
    tools_by_lang = {
        "python": {"complexity": ["vibelint", "radon", "ruff"], "clones": ["vibelint", "jscpd"],
                   "dead_functions": ["vibelint", "vulture"]},
        "go": {"complexity": ["vibelint", "gocyclo"], "clones": ["vibelint", "jscpd"],
               "dead_functions": ["vibelint", "staticcheck"]},
        "java": {"complexity": ["vibelint", "pmd"], "clones": ["vibelint", "jscpd"],
                 "dead_functions": ["vibelint", "pmd"]},
        "javascript": {"complexity": ["vibelint", "eslint"], "clones": ["vibelint", "jscpd"],
                       "dead_functions": ["vibelint"], "dead_files": ["vibelint", "knip"]},
    }
    for lang in ["python", "go", "java", "javascript"]:
        lines.append(f"### {lang}")
        lines.append("")
        lines.append("| Rule | Tool | TP | FP | FN | TN | Positives | Negatives | Precision | Recall | F1 | Predictions | Coverage |")
        lines.append("|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|")
        for family in family_order:
            if family not in tools_by_lang[lang]:
                continue
            fam = metrics.get(lang, {}).get(family, {})
            for tool in tools_by_lang[lang][family]:
                m = fam.get(tool)
                if not m:
                    continue
                cov = m.get("coverage", {})
                cov_s = "N/A"
                if cov.get("coverage") is not None:
                    cov_s = f"{cov.get('files_reported')}/{cov.get('files_total')} ({cov.get('coverage'):.0%})"
                lines.append(
                    f"| {family} | {tool} | {m['tp']} | {m['fp']} | {m['fn']} | {m['tn']} | "
                    f"{m['n_positives']} | {m['n_negatives']} | {fmt_score(m['precision'])} | "
                    f"{fmt_score(m['recall'])} | {fmt_score(m['f1'])} | {m['n_predictions']} | {cov_s} |"
                )
        lines.append("")

    lines.append("## Raw per-function complexity counts")
    lines.append("")
    lines.append(
        "Raw counts are shown for the reviewed complexity-case functions. A dash means the tool did not emit "
        "that function in its raw run (VibeLint raw run uses `max_complexity = 1`, so complexity 1 functions are "
        "omitted; the anonymous-class `apply` method is not extracted by VibeLint)."
    )
    lines.append("")
    tool_order = {
        "python": ["vibelint", "radon", "ruff"],
        "go": ["vibelint", "gocyclo"],
        "java": ["vibelint", "pmd"],
        "javascript": ["vibelint", "eslint"],
    }
    for lang in ["python", "go", "java", "javascript"]:
        lang_labels = labels_all["languages"][lang]
        entries = [e for e in lang_labels["complexity"] if re.search(r"(complexity\.(py|go|ts)|Complexity\.java)$", e["file"])]
        lines.append(f"### {lang} raw counts")
        lines.append("")
        tools = tool_order[lang]
        header = "| Function | Over 10? | " + " | ".join(tools) + " | Note |"
        sep = "|---|---|" + "---:|" * len(tools) + "---|"
        lines.append(header)
        lines.append(sep)
        for e in entries:
            ident = f"{e['file']}::{e['function']}"
            vals = []
            for tool in tools:
                score = raw_cx.get(lang, {}).get(tool, {}).get("scores", {}).get(ident)
                vals.append(str(score) if score is not None else "—")
            lines.append(
                f"| `{e['function']}` | {'yes' if e.get('over_threshold') else 'no'} | "
                + " | ".join(vals)
                + f" | {e.get('note', '')} |"
            )
        lines.append("")

    lines.append("## Non-comparable cases recorded")
    lines.append("")
    if noncomparable:
        lines.append("| Language | Family | Tool | Item | Reason |")
        lines.append("|---|---|---|---|---|")
        for item in noncomparable:
            detail = item.get("item")
            if isinstance(detail, (dict, list)):
                detail = json.dumps(detail, ensure_ascii=True, sort_keys=True)
            detail = str(detail).replace("|", "\\|")
            lines.append(
                f"| {item.get('language')} | {item.get('family')} | {item.get('tool')} | `{detail[:300]}` | {item.get('reason')} |"
            )
    else:
        lines.append("None.")
    lines.append("")
    return "\n".join(lines)



def render_before_after(before_dir: Path, after_dir: Path, out_dir: Path):
    """Write machine-readable and markdown before/after comparison for the
    rows of two frozen result directories (baseline vs final)."""
    b = json.loads((before_dir / "metrics.json").read_text(encoding="utf-8"))["metrics"]
    f = json.loads((after_dir / "metrics.json").read_text(encoding="utf-8"))["metrics"]
    rows = []
    for lang in sorted(f):
        for family in sorted(f[lang]):
            for tool in sorted(f[lang][family]):
                if not isinstance(f[lang][family][tool], dict):
                    continue
                after = f[lang][family].get(tool, {})
                before = b.get(lang, {}).get(family, {}).get(tool, {})
                rows.append({
                    "language": lang,
                    "family": family,
                    "tool": tool,
                    "before": {k: before.get(k) for k in ("tp", "fp", "fn", "precision", "recall", "f1", "ran")},
                    "after": {k: after.get(k) for k in ("tp", "fp", "fn", "precision", "recall", "f1", "ran")},
                    "changed": before != after,
                })
    doc = {
        "schema_version": 1,
        "before": str(before_dir.name),
        "after": str(after_dir.name),
        "rows": rows,
    }
    (out_dir / "before_after.json").write_text(
        json.dumps(doc, indent=2, sort_keys=True) + "\n", encoding="utf-8", newline="\n"
    )
    lines = ["# VibeLint before/after evaluation", ""]
    lines.append(
        "Only changed metrics are shown; every other row is identical between the two frozen runs."
    )
    lines.append("")
    lines.append("| Language | Rule family | Tool | Metric | Before | After |")
    lines.append("|---|---|---|---|---:|---:|")
    names = [("tp", "TP"), ("fp", "FP"), ("fn", "FN"), ("precision", "Precision"), ("recall", "Recall"), ("f1", "F1")]
    for r in rows:
        for key, label in names:
            if r["before"].get(key) != r["after"].get(key):
                lines.append(
                    f"| {r['language']} | {r['family']} | {r['tool']} | {label} | {fmt_score(r['before'].get(key))} | {fmt_score(r['after'].get(key))} |"
                )
    lines.append("")
    (out_dir / "before_after.md").write_text("\n".join(lines), encoding="utf-8", newline="\n")
    return rows

def main():
    parser = argparse.ArgumentParser(description="VibeLint accuracy benchmark")
    parser.add_argument("--dataset", choices=["corpus", "holdout"], default="corpus")
    parser.add_argument("--labels", default=None, help="Path to labels.json (default: <dataset>/labels.json)")
    parser.add_argument("--vibelint", default=None, help="Path to VibeLint binary")
    parser.add_argument("--work-dir", default=None, help="Directory containing installed external tools")
    parser.add_argument("--java-home", default=None, help="JAVA_HOME for PMD")
    parser.add_argument("--results-dir", default=None, help="Output results directory")
    parser.add_argument("--markdown", default=None, help="Write generated reference tables to this markdown file")
    parser.add_argument("--before-results", default=None, help="Name of a sibling frozen results dir for before/after comparison (e.g. baseline)")
    args = parser.parse_args()

    dataset_dir = HERE / args.dataset
    if args.labels:
        labels_path = Path(args.labels)
    else:
        labels_path = dataset_dir / "labels.json"
    if args.results_dir:
        results_dir = Path(args.results_dir).resolve()
    else:
        results_dir = HERE / "results" / args.dataset
    results_dir.mkdir(parents=True, exist_ok=True)

    work = Path(args.work_dir).resolve() if args.work_dir else Path(os.environ.get("VIBELINT_BENCH_WORK", DEFAULT_WORK))
    vibelint = Path(args.vibelint).resolve() if args.vibelint else None
    if vibelint is None:
        env_bin = os.environ.get("VIBELINT_BIN")
        if env_bin:
            vibelint = Path(env_bin)
        else:
            for cand in (
                REPO / "target" / "x86_64-pc-windows-gnu" / "debug" / "vibelint.exe",
                REPO / "target" / "debug" / "vibelint.exe",
                REPO / "target" / "debug" / "vibelint",
            ):
                if cand.exists():
                    vibelint = cand
                    break
    paths = ToolPaths(work, vibelint, args.java_home)
    labels_all = json.loads(labels_path.read_text(encoding="utf-8"))
    thresholds = {"max_complexity": labels_all["thresholds"]["max_complexity"]}
    args.paths = paths
    args.versions = {}
    args.thresholds = thresholds
    args.dataset_dir = dataset_dir
    args.dataset_name = args.dataset
    args.results_dir = results_dir

    args.versions = collect_versions(paths)

    metrics = {}
    raw_cx = {}
    all_noncomparable = []
    normalized = {
        "schema_version": 1,
        "dataset": args.dataset,
        "thresholds": labels_all["thresholds"],
        "tool_versions": args.versions,
        "languages": {},
    }

    for lang in ["python", "go", "java", "javascript"]:
        lang_labels = labels_all["languages"][lang]
        ctx = Context(args, lang, lang_labels)
        try:
            ctx.commands = {}
            ll = ctx.labels
            lang_norm = {
                "project": lang_labels["project"],
                "source_files": source_files(ctx.project_dir, lang),
                "tools": {},
                "raw_complexity": {},
                "predictions": {},
                "noncomparable": [],
            }
            lang_metrics = {}
            pos_cx, neg_cx = ll.cx_positives(), ll.cx_negatives()
            pos_df, neg_df = ll.dead_positives(), ll.dead_negatives()
            pos_cl, neg_cl = ll.clone_sets("vibelint")
            pos_dfile, neg_dfile = ll.dead_file_positives(), ll.dead_file_negatives()

            # VibeLint
            vl = run_vibelint(ctx)
            lang_norm["tools"]["vibelint"] = {
                "ok": vl.get("ok"), "exit_code": vl.get("exit_code"), "error": vl.get("error"),
                "command": ctx.commands.get("vibelint"),
                "raw_scores": vl.get("scores", {}),
            }
            lang_norm["raw_complexity"]["vibelint"] = {"scores": vl.get("scores", {})}
            lang_norm["predictions"]["vibelint"] = {
                "complexity": sorted(vl.get("predictions", {}).get("complexity", set())),
                "clones": sorted([list(p) for p in vl.get("predictions", {}).get("clones", set())]),
                "dead_functions": sorted(vl.get("predictions", {}).get("dead_functions", set())),
                "dead_files": sorted(vl.get("predictions", {}).get("dead_files", set())),
            }
            lm = {}
            lm["complexity"] = {"vibelint": make_entry(ctx, "vibelint", "complexity", vl["predictions"]["complexity"], pos_cx, neg_cx, vl)}
            lm["clones"] = {"vibelint": make_entry(ctx, "vibelint", "clones", vl["predictions"]["clones"], pos_cl, neg_cl, vl)}
            lm["dead_functions"] = {"vibelint": make_entry(ctx, "vibelint", "dead_functions", vl["predictions"]["dead_functions"], pos_df, neg_df, vl)}
            if pos_dfile or neg_dfile:
                lm["dead_files"] = {"vibelint": make_entry(ctx, "vibelint", "dead_files", vl["predictions"]["dead_files"], pos_dfile, neg_dfile, vl)}

            # Record out-of-scope/unmatched predictions from VibeLint.
            for fam, predset, pos, neg in [
                ("complexity", vl["predictions"]["complexity"], pos_cx, neg_cx),
                ("clones", vl["predictions"]["clones"], pos_cl, neg_cl),
                ("dead_functions", vl["predictions"]["dead_functions"], pos_df, neg_df),
                ("dead_files", vl["predictions"]["dead_files"], pos_dfile, neg_dfile),
            ]:
                for item in sorted(predset - pos - neg, key=str):
                    ctx.add_noncomparable(fam, "vibelint", item, "prediction not present in reviewed labels / out of scope")

            # Language-specific reference tools
            if lang == "python":
                radon = run_radon(ctx)
                ruff = run_ruff(ctx)
                vulture = run_vulture(ctx)
                ref_tools = {"radon": radon, "ruff": ruff, "vulture": vulture}
                lang_norm["raw_complexity"]["radon"] = {"scores": radon.get("scores", {})}
                lang_norm["raw_complexity"]["ruff"] = {"scores": ruff.get("scores", {})}
                lm["complexity"]["radon"] = make_entry(ctx, "radon", "complexity", radon["predictions"], pos_cx, neg_cx, radon)
                lm["complexity"]["ruff"] = make_entry(ctx, "ruff", "complexity", ruff["predictions"], pos_cx, neg_cx, ruff)
                lm["clones"]["jscpd"] = None  # filled below
                lm["dead_functions"]["vulture"] = make_entry(ctx, "vulture", "dead_functions", vulture["predictions"], pos_df, neg_df, vulture)
                for tool, res in [("radon", radon), ("ruff", ruff), ("vulture", vulture)]:
                    lang_norm["tools"][tool] = {
                        "ok": res.get("ok"), "exit_code": res.get("exit_code"), "error": res.get("error"),
                        "command": ctx.commands.get(tool), "raw_scores": res.get("scores", {}),
                    }
                for item in sorted(vulture["predictions"] - pos_df - neg_df):
                    ctx.add_noncomparable(
                        "dead_functions", "vulture", item,
                        "out of scope for the aligned internal-symbol dead-code definition",
                    )
            elif lang == "go":
                gc = run_gocyclo(ctx)
                sc = run_staticcheck(ctx)
                lang_norm["raw_complexity"]["gocyclo"] = {"scores": gc.get("scores", {})}
                lm["complexity"]["gocyclo"] = make_entry(ctx, "gocyclo", "complexity", gc["predictions"], pos_cx, neg_cx, gc)
                lm["clones"]["jscpd"] = None
                lm["dead_functions"]["staticcheck"] = make_entry(ctx, "staticcheck", "dead_functions", sc["predictions"], pos_df, neg_df, sc)
                for tool, res in [("gocyclo", gc), ("staticcheck", sc)]:
                    lang_norm["tools"][tool] = {
                        "ok": res.get("ok"), "exit_code": res.get("exit_code"), "error": res.get("error"),
                        "command": ctx.commands.get(tool), "raw_scores": res.get("scores", {}),
                    }
                for item in sorted(sc["predictions"] - pos_df - neg_df):
                    ctx.add_noncomparable("dead_functions", "staticcheck", item, "out of scope for reviewed dead-symbol labels")
            elif lang == "java":
                pmd = run_pmd(ctx)
                lang_norm["raw_complexity"]["pmd"] = {"scores": pmd.get("scores", {})}
                lm["complexity"]["pmd"] = make_entry(ctx, "pmd", "complexity", pmd["predictions"]["complexity"], pos_cx, neg_cx, pmd)
                lm["clones"]["jscpd"] = None
                lm["dead_functions"]["pmd"] = make_entry(ctx, "pmd", "dead_functions", pmd["predictions"]["dead_functions"], pos_df, neg_df, pmd)
                lang_norm["tools"]["pmd"] = {
                    "ok": pmd.get("ok"), "exit_code": pmd.get("exit_code"), "error": pmd.get("error"),
                    "command": ctx.commands.get("pmd"), "raw_scores": pmd.get("scores", {}),
                }
                for item in sorted(pmd["predictions"]["dead_functions"] - pos_df - neg_df):
                    ctx.add_noncomparable("dead_functions", "pmd", item, "out of scope for reviewed dead-symbol labels")
            elif lang == "javascript":
                eslint = run_eslint(ctx)
                knip = run_knip(ctx)
                lang_norm["raw_complexity"]["eslint"] = {"scores": eslint.get("scores", {})}
                lm["complexity"]["eslint"] = make_entry(ctx, "eslint", "complexity", eslint["predictions"], pos_cx, neg_cx, eslint)
                lm["clones"]["jscpd"] = None
                # No aligned reference tool for JS local dead functions; VibeLint scored against labels.
                lm["dead_functions"]["reference_note"] = "no aligned reference tool (Knip only reports unused files)"
                lm["dead_files"]["knip"] = make_entry(ctx, "knip", "dead_files", knip["predictions"], pos_dfile, neg_dfile, knip)
                for tool, res in [("eslint", eslint), ("knip", knip)]:
                    lang_norm["tools"][tool] = {
                        "ok": res.get("ok"), "exit_code": res.get("exit_code"), "error": res.get("error"),
                        "command": ctx.commands.get(tool), "raw_scores": res.get("scores", {}),
                    }
                for item in sorted(knip["predictions"] - pos_dfile - neg_dfile):
                    ctx.add_noncomparable("dead_files", "knip", item, "file not present in reviewed dead-file labels")

            # jscpd for every language
            jc = run_jscpd(ctx)
            pos_jc, neg_jc = ll.clone_sets("jscpd")
            lm["clones"]["jscpd"] = make_entry(ctx, "jscpd", "clones", jc["predictions"], pos_jc, neg_jc, jc)
            lang_norm["tools"]["jscpd"] = {
                "ok": jc.get("ok"), "exit_code": jc.get("exit_code"), "error": jc.get("error"),
                "command": ctx.commands.get("jscpd"), "raw_scores": {},
            }
            lang_norm["predictions"]["jscpd"] = {
                "clones": sorted([list(p) for p in jc["predictions"]])
            }
            for pair in sorted(ll.clone_non_normalized):
                ctx.add_noncomparable(
                    "clones", "jscpd", list(pair),
                    "Type-2 renamed-bound-name clone: comparable labels exclude it from jscpd's denominators "
                    "because jscpd matches literal tokens and does not normalize identifiers",
                )
            for item in sorted(jc["predictions"] - pos_jc - neg_jc, key=str):
                ctx.add_noncomparable("clones", "jscpd", list(item), "prediction not present in comparable clone labels")
            # Fill all tool predictions from results explicitly.
            pred_map = {"vibelint": vl.get("predictions", {})}
            if lang == "python":
                pred_map.update({"radon": {"complexity": radon["predictions"]},
                                 "ruff": {"complexity": ruff["predictions"]},
                                 "vulture": {"dead_functions": vulture["predictions"]}})
            elif lang == "go":
                pred_map.update({"gocyclo": {"complexity": gc["predictions"]},
                                 "staticcheck": {"dead_functions": sc["predictions"]}})
            elif lang == "java":
                pred_map.update({"pmd": pmd["predictions"]})
            elif lang == "javascript":
                pred_map.update({"eslint": {"complexity": eslint["predictions"]},
                                 "knip": {"dead_files": knip["predictions"]}})
            pred_map["jscpd"] = {"clones": jc["predictions"]}
            for tool, fams in pred_map.items():
                norm_preds = {}
                for fam, predset in fams.items():
                    if fam == "clones":
                        norm_preds["clones"] = sorted([list(p) for p in predset])
                    else:
                        norm_preds[fam] = sorted(predset)
                lang_norm["predictions"][tool] = norm_preds
            # Tool command/coverage summary
            metrics[lang] = lm
            raw_cx[lang] = lang_norm["raw_complexity"]
            lang_norm["noncomparable"] = [x for x in ctx.noncomparable if x["language"] == lang]
            all_noncomparable.extend(ctx.noncomparable)
            normalized["languages"][lang] = lang_norm
        finally:
            ctx.cleanup()

    # commands.json: re-run contexts cleaned, so gather from raw metadata is not stored;
    # commands are recorded per language in normalized. Write final artifacts.
    commands = {}
    for lang, ldata in normalized["languages"].items():
        commands[lang] = {tool: t.get("command") for tool, t in ldata["tools"].items() if t.get("command")}
    normalized["commands"] = commands
    (results_dir / "commands.json").write_text(
        json.dumps({"dataset": args.dataset, "commands": commands}, indent=2, sort_keys=True) + "\n",
        encoding="utf-8",
        newline="\n",
    )
    metrics_doc = {
        "schema_version": 1,
        "dataset": args.dataset,
        "tool": "vibelint",
        "vibelint_version": args.versions.get("vibelint"),
        "thresholds": labels_all["thresholds"],
        "tool_versions": args.versions,
        "metrics": metrics,
    }
    (results_dir / "metrics.json").write_text(
        json.dumps(metrics_doc, indent=2, sort_keys=True) + "\n", encoding="utf-8", newline="\n"
    )
    (results_dir / "normalized_results.json").write_text(
        json.dumps(normalized, indent=2, sort_keys=True) + "\n", encoding="utf-8", newline="\n"
    )
    md = render_markdown(metrics, raw_cx, labels_all, all_noncomparable)
    (results_dir / "tables.md").write_text(md, encoding="utf-8", newline="\n")
    if args.markdown:
        Path(args.markdown).write_text(md, encoding="utf-8", newline="\n")
    ba_before = results_dir.parent / (args.before_results or "baseline")
    if ba_before.exists() and (ba_before / "metrics.json").exists() and ba_before.resolve() != results_dir.resolve():
        render_before_after(ba_before, results_dir, results_dir)
    print(f"Wrote results to {results_dir}")
    return 0


if __name__ == "__main__":
    sys.exit(main())