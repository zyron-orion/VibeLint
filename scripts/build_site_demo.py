#!/usr/bin/env python3
"""Regenerate the landing page demo data from real VibeLint runs.

Usage:
    python scripts/build_site_demo.py --bin target/release/vibelint

Outputs:
    site/assets/demo/<project>.json         real JSON reports
    site/assets/demo/<project>.html         real HTML dashboards (for download)
    site/assets/demo/cards/<project>-<lang>-<theme>.png
    site/assets/demo-data.js                data bundle consumed by site/assets/site.js
    docs/assets/cards/*                     sample cards from real fixture results

Everything is produced locally by the VibeLint binary; nothing is hand-written.
"""
from __future__ import annotations

import argparse
import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from py_common import run_vibelint as run  # noqa: E402

ROOT = pathlib.Path(__file__).resolve().parent.parent
SHOWCASE = ROOT / "tests" / "fixtures" / "showcase"
POLYGLOT = ROOT / "tests" / "fixtures" / "polyglot"
SITE_ASSETS = ROOT / "site" / "assets"
DEMO_DIR = SITE_ASSETS / "demo"
CARD_DIR = DEMO_DIR / "cards"
DOC_CARDS = ROOT / "docs" / "assets" / "cards"

PROJECTS = [
    {
        "id": "clean",
        "fixture": SHOWCASE / "clean",
        "name": {"en": "Acme Checkout", "fa": "ای‌سی‌ام چک‌اوت"},
        "desc": {
            "en": "Three reachable pricing modules. No findings, health 100.",
            "fa": "سه ماژول قیمت‌گذاری در دسترس، بدون هیچ یافته‌ای؛ سلامت ۱۰۰.",
        },
    },
    {
        "id": "duplicates",
        "fixture": SHOWCASE / "duplicates",
        "name": {"en": "Acme Billing", "fa": "ای‌سی‌ام صورت‌حساب"},
        "desc": {
            "en": "Two invoice helpers share one canonical body (DUP001).",
            "fa": "دو تابع کمکی صورت‌حساب یک بدنهٔ ساختاری یکسان دارند (DUP001).",
        },
    },
    {
        "id": "dead",
        "fixture": SHOWCASE / "dead",
        "name": {"en": "Acme Legacy", "fa": "ای‌سی‌ام قدیمی"},
        "desc": {
            "en": "An unreachable report module (DEAD001) and an unused private helper (DEAD002).",
            "fa": "یک ماژول گزارش خارج از دسترس (DEAD001) و یک تابع خصوصی بدون استفاده (DEAD002).",
        },
    },
    {
        "id": "complex",
        "fixture": SHOWCASE / "complex",
        "name": {"en": "Acme Rules", "fa": "ای‌سی‌ام قوانین"},
        "desc": {
            "en": "A shipping classifier with too many branches (CPLX001).",
            "fa": "یک تابع طبقه‌بندی حمل‌ونقل با شاخه‌های زیاد (CPLX001).",
        },
    },
    {
        "id": "polyglot",
        "fixture": POLYGLOT,
        "name": {"en": "Polyglot Services", "fa": "سرویس‌های چندزبانه"},
        "desc": {
            "en": "Go, Java and Python services with dead code, duplicates and runtime cycles.",
            "fa": "سرویس‌های Go، Java و Python با کد مرده، تکرار و چرخه‌های وابستگی.",
        },
    },
]


def copy_fixture(src: pathlib.Path, dst: pathlib.Path) -> None:
    shutil.copytree(src, dst, dirs_exist_ok=True)


def build_project(binary: pathlib.Path, project: dict, tmp: pathlib.Path) -> dict:
    pid = project["id"]
    work = tmp / pid
    copy_fixture(project["fixture"], work)

    report_json = json.loads(
        run(binary, ["scan", ".", "--format", "json", "--roast", "--lang", "en"], cwd=work)
    )
    roast_fa = json.loads(
        run(binary, ["scan", ".", "--format", "json", "--roast", "--lang", "fa"], cwd=work)
    )["roast"]

    (DEMO_DIR / f"{pid}.json").write_text(
        json.dumps(report_json, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    html = run(binary, ["scan", ".", "--format", "html", "-o", "report.html"], cwd=work)
    shutil.copyfile(work / "report.html", DEMO_DIR / f"{pid}.html")

    cards = {}
    for lang in ("en", "fa"):
        for theme in ("light", "dark"):
            fname = f"{pid}-{lang}-{theme}.png"
            work_card = work / fname
            run(
                binary,
                [
                    "scan",
                    ".",
                    "--format",
                    "compact",
                    "--no-color",
                    "--roast",
                    "--lang",
                    lang,
                    "--card-theme",
                    theme,
                    "--card",
                    fname,
                ],
                cwd=work,
            )
            shutil.copyfile(work_card, CARD_DIR / fname)
            cards[f"{lang}-{theme}"] = f"assets/demo/cards/{fname}"

    return {
        "id": pid,
        "name": project["name"],
        "desc": project["desc"],
        "report": report_json,
        "roastFa": roast_fa,
        "cards": cards,
        "reportHtml": f"assets/demo/{pid}.html",
        "reportJson": f"assets/demo/{pid}.json",
    }


def demo_fixture_diff(binary: pathlib.Path, tmp: pathlib.Path) -> str:
    work = tmp / "diff-demo"
    (work / "src").mkdir(parents=True, exist_ok=True)
    (work / "vibelint.toml").write_text('entries = ["src/main.ts"]\nmin_clone_tokens = 12\n', encoding="utf-8")
    money = """export function total(price: number, rate: number) {
  const fee = price * rate / 100;
  const subtotal = price + fee;
  return Math.round(subtotal * 100) / 100;
}
"""
    legacy = 'export function legacy() { return "v1"; }\n'
    main_base = """import { total } from "./money";
import { legacy } from "./legacy";
console.log(total(100, 5), legacy());
"""
    (work / "src" / "money.ts").write_text(money, encoding="utf-8")
    (work / "src" / "legacy.ts").write_text(legacy, encoding="utf-8")
    (work / "src" / "main.ts").write_text(main_base, encoding="utf-8")
    env = dict(os.environ)
    env.update(
        {
            "GIT_AUTHOR_NAME": "Demo",
            "GIT_AUTHOR_EMAIL": "demo@example.invalid",
            "GIT_COMMITTER_NAME": "Demo",
            "GIT_COMMITTER_EMAIL": "demo@example.invalid",
            "GIT_CONFIG_NOSYSTEM": "1",
        }
    )
    subprocess.run(["git", "init", "-q"], cwd=work, check=True, env=env)
    subprocess.run(["git", "config", "core.autocrlf", "false"], cwd=work, check=True, env=env)
    subprocess.run(["git", "config", "commit.gpgsign", "false"], cwd=work, check=True, env=env)
    subprocess.run(["git", "add", "-A"], cwd=work, check=True, env=env)
    subprocess.run(["git", "commit", "-q", "-m", "base"], cwd=work, check=True, env=env)
    quote = """export function quote(amount: number, percent: number) {
  const fee = amount * percent / 100;
  const subtotal = amount + fee;
  return Math.round(subtotal * 100) / 100;
}
"""
    main_new = """import { total } from "./money";
import { quote } from "./quote";
console.log(total(100, 5), quote(100, 5));
"""
    (work / "src" / "quote.ts").write_text(quote, encoding="utf-8")
    (work / "src" / "main.ts").write_text(main_new, encoding="utf-8")
    return run(binary, ["diff", ".", "--base", "HEAD", "--format", "compact", "--no-color"], cwd=work)


def docs_cards(binary: pathlib.Path, tmp: pathlib.Path) -> None:
    DOC_CARDS.mkdir(parents=True, exist_ok=True)
    # Polyglot fixture cards in both languages, both themes, both sizes, plus SVG.
    specs = [
        ("polyglot", POLYGLOT, "en", "light", "social", "polyglot-en-light.png"),
        ("polyglot", POLYGLOT, "en", "dark", "social", "polyglot-en-dark.png"),
        ("polyglot", POLYGLOT, "fa", "light", "social", "polyglot-fa-light.png"),
        ("polyglot", POLYGLOT, "fa", "dark", "social", "polyglot-fa-dark.png"),
        ("polyglot", POLYGLOT, "en", "light", "square", "polyglot-en-light-square.png"),
        ("polyglot", POLYGLOT, "fa", "dark", "square", "polyglot-fa-dark-square.png"),
        ("clean", SHOWCASE / "clean", "en", "light", "social", "clean-en-light.png"),
        ("clean", SHOWCASE / "clean", "en", "dark", "social", "clean-en-dark.png"),
        ("duplicates", SHOWCASE / "duplicates", "en", "light", "social", "duplicates-en-light.png"),
        ("dead", SHOWCASE / "dead", "en", "dark", "social", "dead-en-dark.png"),
        ("complex", SHOWCASE / "complex", "en", "light", "social", "complex-en-light.png"),
    ]
    for index, (name, fixture, lang, theme, size, out) in enumerate(specs):
        work = tmp / f"doc-{index}-{name}"
        copy_fixture(fixture, work)
        run(
            binary,
            [
                "scan",
                ".",
                "--format",
                "compact",
                "--no-color",
                "--roast",
                "--lang",
                lang,
                "--card-theme",
                theme,
                "--card-size",
                size,
                "--card",
                out,
            ],
            cwd=work,
        )
        shutil.copyfile(work / out, DOC_CARDS / out)
    # One SVG sample that embeds the bundled fonts.
    work = tmp / "doc-svg"
    copy_fixture(POLYGLOT, work)
    run(
        binary,
        [
            "scan",
            ".",
            "--format",
            "compact",
            "--no-color",
            "--roast",
            "--lang",
            "en",
            "--card",
            "polyglot-en-light.svg",
        ],
        cwd=work,
    )
    shutil.copyfile(work / "polyglot-en-light.svg", DOC_CARDS / "polyglot-en-light.svg")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--bin", default=None, help="Path to the vibelint executable")
    args = parser.parse_args()
    if args.bin:
        binary = pathlib.Path(args.bin)
    else:
        candidates = [
            ROOT / "target" / "release" / "vibelint.exe",
            ROOT / "target" / "release" / "vibelint",
            ROOT / "target" / "debug" / "vibelint.exe",
            ROOT / "target" / "debug" / "vibelint",
        ]
        binary = next((c for c in candidates if c.exists()), None)
        if binary is None:
            raise SystemExit("No vibelint binary found. Build it first or pass --bin PATH.")
    if not binary.exists():
        raise SystemExit(f"Binary not found: {binary}")

    DEMO_DIR.mkdir(parents=True, exist_ok=True)
    CARD_DIR.mkdir(parents=True, exist_ok=True)

    # Hero terminal: real capture output from the polyglot fixture, in English and Persian.
    with tempfile.TemporaryDirectory(prefix="vibelint-site-") as tmp_name:
        tmp = pathlib.Path(tmp_name)
        hero_work = tmp / "hero"
        copy_fixture(POLYGLOT, hero_work)
        hero_en = run(binary, ["scan", ".", "--format", "compact", "--no-color"], cwd=hero_work)
        hero_fa = run(
            binary,
            ["scan", ".", "--format", "compact", "--no-color", "--roast", "--lang", "fa"],
            cwd=hero_work,
        )
        hero_diff = demo_fixture_diff(binary, tmp)

        projects = [build_project(binary, project, tmp) for project in PROJECTS]
        docs_cards(binary, tmp)

    en_catalog = json.loads((ROOT / "src" / "roast" / "catalog_en.json").read_text(encoding="utf-8"))
    fa_catalog = json.loads((ROOT / "src" / "roast" / "catalog_fa.json").read_text(encoding="utf-8"))

    bundle = {
        "generatedWith": "0.3.0",
        "projects": projects,
        "hero": {
            "scan": {"command": "vibelint scan . --format compact", "output": hero_en},
            "roastFa": {"command": "vibelint scan . --roast --lang fa --format compact", "output": hero_fa},
            "diff": {"command": "vibelint diff . --base HEAD --format compact", "output": hero_diff},
        },
        "roastCatalog": {"version": "1.0", "en": en_catalog, "fa": fa_catalog},
    }
    out = SITE_ASSETS / "demo-data.js"
    out.write_text(
        "// Generated by scripts/build_site_demo.py from real VibeLint runs. Do not edit by hand.\n"
        "window.VIBELINT_DEMO = "
        + json.dumps(bundle, ensure_ascii=False, indent=1)
        + ";\n",
        encoding="utf-8",
    )
    print(f"Wrote {out} ({out.stat().st_size} bytes) with {len(projects)} sample projects")
    return 0


if __name__ == "__main__":
    sys.exit(main())
