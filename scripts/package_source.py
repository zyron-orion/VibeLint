#!/usr/bin/env python3
"""Package the clean VibeLint source tree as a deterministic ZIP.

Excludes build outputs, dependency caches, VCS metadata and prior archives;
keeps docs/examples, benchmark fixtures/results and lockfiles. Archived files
carry Unix modes so the tracked shell scripts stay executable when extracted
on Linux or macOS.
"""
from __future__ import annotations

import argparse
import hashlib
import pathlib
import zipfile

EXCLUDE_DIRS = {".git", "target", "node_modules", "__pycache__", ".venv", "venv", ".pytest_cache", ".mypy_cache"}
EXCLUDE_SUFFIXES = {".tmp", ".pyc", ".pyo", ".swp"}
FIXED_DATE_TIME = (2026, 12, 30, 0, 0, 0)
EXECUTABLE_PATHS = {"install.sh", "scripts/action-run.sh", "scripts/test-action-locally.sh"}


def included(path: pathlib.Path, root: pathlib.Path, version: str) -> bool:
    rel = path.relative_to(root)
    if any(part in EXCLUDE_DIRS for part in rel.parts):
        return False
    excluded_names = {
        ".DS_Store",
        "Thumbs.db",
        ".bench-ready",
        f"VibeLint-v{version}-source.zip",
        f"VibeLint-v{version}-complete-source.zip",
    }
    if path.name in excluded_names or path.suffix.lower() in EXCLUDE_SUFFIXES:
        return False
    if path.name.startswith(".vibelint-") or path.name.endswith(".log"):
        return False
    return True


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--root", default=".")
    ap.add_argument("--out", required=True)
    ap.add_argument("--version", default="0.5.0")
    ap.add_argument("--prefix", default=None)
    args = ap.parse_args()
    version = args.version.lstrip("v")
    prefix = args.prefix or f"VibeLint-{version}"
    root = pathlib.Path(args.root).resolve()
    out = pathlib.Path(args.out).resolve()
    files = sorted(
        (p for p in root.rglob("*") if p.is_file() and included(p, root, version) and p.resolve() != out),
        key=lambda p: p.relative_to(root).as_posix(),
    )
    out.parent.mkdir(parents=True, exist_ok=True)
    if out.exists():
        out.unlink()
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        for p in files:
            rel = p.relative_to(root).as_posix()
            info = zipfile.ZipInfo(f"{prefix}/{rel}", date_time=FIXED_DATE_TIME)
            info.compress_type = zipfile.ZIP_DEFLATED
            mode = 0o755 if rel in EXECUTABLE_PATHS else 0o644
            info.create_system = 3
            info.external_attr = (0o100000 | mode) << 16
            z.writestr(info, p.read_bytes())
    digest = hashlib.sha256(out.read_bytes()).hexdigest()
    print(f"wrote {out} ({out.stat().st_size} bytes, {len(files)} files, sha256 {digest})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
