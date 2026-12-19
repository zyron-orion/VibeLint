"""Shared helpers for the Python tooling scripts under scripts/."""
from __future__ import annotations

import pathlib
import subprocess


def run_vibelint(binary: pathlib.Path, args: list[str], cwd: pathlib.Path | None = None) -> str:
    """Run VibeLint and return stdout. Exit codes 0, 1 (gate) and 3 (partial) are accepted."""
    proc = subprocess.run(
        [str(binary), *args],
        cwd=str(cwd) if cwd else None,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
    )
    if proc.returncode not in (0, 1, 3):
        raise SystemExit(f"vibelint {' '.join(args)} failed ({proc.returncode}):\n{proc.stderr}")
    return proc.stdout
