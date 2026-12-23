#!/usr/bin/env python3
"""Package the clean VibeLint 0.4.0 source tree as a deterministic ZIP.

Excludes build outputs, dependency caches, VCS metadata and prior archives;
keeps docs/examples, benchmark fixtures/results and lockfiles.
"""
from __future__ import annotations

import argparse
import hashlib
import pathlib
import zipfile

EXCLUDE_DIRS = {".git", "target", "node_modules", "__pycache__", ".venv", "venv", ".pytest_cache", ".mypy_cache"}
EXCLUDE_NAMES = {".DS_Store", "Thumbs.db", "VibeLint-v0.4.0-source.zip", ".bench-ready"}
EXCLUDE_SUFFIXES = {".tmp", ".pyc", ".pyo", ".swp"}


def included(path: pathlib.Path, root: pathlib.Path) -> bool:
    rel = path.relative_to(root)
    if any(part in EXCLUDE_DIRS for part in rel.parts):
        return False
    if path.name in EXCLUDE_NAMES or path.suffix.lower() in EXCLUDE_SUFFIXES:
        return False
    if path.name.startswith(".vibelint-") or path.name.endswith(".log"):
        return False
    return True


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--root", default=".")
    ap.add_argument("--out", required=True)
    ap.add_argument("--prefix", default="VibeLint-0.4.0")
    args = ap.parse_args()
    root = pathlib.Path(args.root).resolve()
    out = pathlib.Path(args.out).resolve()
    files = sorted(
        (p for p in root.rglob("*") if p.is_file() and included(p, root) and p.resolve() != out),
        key=lambda p: p.relative_to(root).as_posix(),
    )
    out.parent.mkdir(parents=True, exist_ok=True)
    if out.exists():
        out.unlink()
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        for p in files:
            rel = p.relative_to(root).as_posix()
            info = zipfile.ZipInfo(f"{args.prefix}/{rel}", date_time=(2026, 12, 21, 0, 0, 0))
            info.compress_type = zipfile.ZIP_DEFLATED
            info.external_attr = 0o644 << 16
            z.writestr(info, p.read_bytes())
    digest = hashlib.sha256(out.read_bytes()).hexdigest()
    print(f"wrote {out} ({out.stat().st_size} bytes, {len(files)} files, sha256 {digest})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
