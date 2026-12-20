#!/usr/bin/env python3
"""Regenerate docs/examples/ from real VibeLint runs on the committed fixtures.

Usage:
    python scripts/regen_examples.py --bin target/release/vibelint
"""
from __future__ import annotations

import argparse
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
EXAMPLES = ROOT / "docs" / "examples"

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from py_common import run_vibelint as run  # noqa: E402


def make_demo_repo(binary: pathlib.Path, tmp: pathlib.Path) -> pathlib.Path:
    work = tmp / "demo"
    (work / "src").mkdir(parents=True)
    (work / "vibelint.toml").write_text('entries = ["src/main.ts"]\nmin_clone_tokens = 12\n', encoding="utf-8")
    (work / "src" / "money.ts").write_text(
        "export function total(price: number, rate: number) {\n"
        "  const fee = price * rate / 100;\n"
        "  const subtotal = price + fee;\n"
        "  return Math.round(subtotal * 100) / 100;\n"
        "}\n",
        encoding="utf-8",
    )
    (work / "src" / "legacy.ts").write_text('export function legacy() { return "v1"; }\n', encoding="utf-8")
    (work / "src" / "main.ts").write_text(
        'import { total } from "./money";\nimport { legacy } from "./legacy";\nconsole.log(total(100, 5), legacy());\n',
        encoding="utf-8",
    )
    env = dict(os.environ)
    env.update(
        {
            "GIT_AUTHOR_NAME": "VibeLint",
            "GIT_AUTHOR_EMAIL": "example@example.invalid",
            "GIT_COMMITTER_NAME": "VibeLint",
            "GIT_COMMITTER_EMAIL": "example@example.invalid",
            "GIT_CONFIG_NOSYSTEM": "1",
        }
    )
    for args in (["init", "-q"], ["config", "core.autocrlf", "false"], ["config", "commit.gpgsign", "false"], ["add", "-A"], ["commit", "-q", "-m", "base"]):
        subprocess.run(["git", *args], cwd=work, check=True, env=env)
    (work / "src" / "quote.ts").write_text(
        "export function quote(amount: number, percent: number) {\n"
        "  const fee = amount * percent / 100;\n"
        "  const subtotal = amount + fee;\n"
        "  return Math.round(subtotal * 100) / 100;\n"
        "}\n",
        encoding="utf-8",
    )
    (work / "src" / "main.ts").write_text(
        'import { total } from "./money";\nimport { quote } from "./quote";\nconsole.log(total(100, 5), quote(100, 5));\n',
        encoding="utf-8",
    )
    return work


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--bin", default=None)
    args = parser.parse_args()
    if args.bin:
        binary = pathlib.Path(args.bin).resolve()
    else:
        candidates = [
            ROOT / "target" / "release" / "vibelint.exe",
            ROOT / "target" / "release" / "vibelint",
            ROOT / "target" / "debug" / "vibelint.exe",
            ROOT / "target" / "debug" / "vibelint",
        ]
        binary = next((c for c in candidates if c.exists()), None)
        if binary is None:
            raise SystemExit("No vibelint binary found; build it first or pass --bin PATH.")
    EXAMPLES.mkdir(parents=True, exist_ok=True)

    # 1. Rust acceptance scan (small fixture -> demonstrates the insufficient-data health state honestly).
    rust_json = run(binary, ["scan", str(ROOT / "tests/fixtures/rust-acceptance"), "--format", "json"])
    (EXAMPLES / "scan-rust.json").write_text(rust_json, encoding="utf-8")

    # 2. Polyglot HTML dashboard.
    with tempfile.TemporaryDirectory(prefix="vibelint-examples-") as tmp_name:
        tmp = pathlib.Path(tmp_name)
        poly = tmp / "polyglot"
        shutil.copytree(ROOT / "tests" / "fixtures" / "polyglot", poly)
        run(binary, ["scan", ".", "--format", "html", "-o", "report.html"], cwd=poly)
        shutil.copyfile(poly / "report.html", EXAMPLES / "scan-polyglot.html")

        # 3. Demo diff report in every format.
        demo = make_demo_repo(binary, tmp)
        (EXAMPLES / "diff-demo.json").write_text(
            run(binary, ["diff", ".", "--base", "HEAD", "--format", "json"], cwd=demo),
            encoding="utf-8",
        )
        (EXAMPLES / "diff-demo.md").write_text(
            run(binary, ["diff", ".", "--base", "HEAD", "--format", "markdown"], cwd=demo),
            encoding="utf-8",
        )
        (EXAMPLES / "diff-demo.prompt.txt").write_text(
            run(binary, ["diff", ".", "--base", "HEAD", "--format", "prompt"], cwd=demo),
            encoding="utf-8",
        )
        run(binary, ["diff", ".", "--base", "HEAD", "--format", "html", "-o", "changes.html"], cwd=demo)
        shutil.copyfile(demo / "changes.html", EXAMPLES / "diff-demo.html")

    for name in ["scan-rust.json", "scan-polyglot.html", "diff-demo.json", "diff-demo.md", "diff-demo.prompt.txt", "diff-demo.html"]:
        p = EXAMPLES / name
        print(f"wrote {p.relative_to(ROOT)} ({p.stat().st_size} bytes)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
