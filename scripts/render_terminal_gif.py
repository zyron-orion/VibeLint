#!/usr/bin/env python3
"""Render a short animated terminal GIF from real recorded VibeLint output.

Usage: python scripts/render_terminal_gif.py
Reads site/assets/demo-data.js (hero.scan output) and writes docs/assets/demo-terminal.gif.
Requires Pillow.
"""
from __future__ import annotations

import json
import pathlib

from PIL import Image, ImageDraw, ImageFont

ROOT = pathlib.Path(__file__).resolve().parent.parent
DATA = ROOT / "site" / "assets" / "demo-data.js"
FONT_MONO = ROOT / "src" / "assets" / "fonts" / "JetBrainsMono-Regular.ttf"
FONT_SANS = ROOT / "src" / "assets" / "fonts" / "Vazirmatn-Bold.ttf"
OUT = ROOT / "docs" / "assets" / "demo-terminal.gif"

W, H = 1040, 590
BG = (23, 17, 14)
BAR = (33, 24, 20)
INK = (244, 233, 222)
MUTED = (185, 168, 156)
ORANGE = (255, 122, 33)
CREAM = (255, 248, 239)
TEXT_TOP = 138
LINE_H = 28
BAR_LABEL = "recorded · real fixture output"


def load_bundle() -> dict:
    raw = DATA.read_text(encoding="utf-8")
    return json.loads(raw[raw.index("=") + 1 :].rstrip().rstrip(";"))


def fit(text: str, font: ImageFont.FreeTypeFont, max_w: int) -> str:
    if font.getlength(text) <= max_w:
        return text
    while text and font.getlength(text + "…") > max_w:
        text = text[:-1]
    return text + "…"


def line_color(line: str) -> tuple[int, int, int]:
    if line.startswith("Health:"):
        return ORANGE
    if line.startswith(("medium", "low ", "high ")):
        return MUTED
    return INK


def pick_lines(output_lines: list[str]) -> list[tuple[str, tuple[int, int, int]]]:
    picked: list[tuple[str, tuple[int, int, int]]] = []
    for line in output_lines:
        if not line.strip():
            continue
        picked.append((line, line_color(line)))
        if len(picked) >= 9:
            break
    return picked


def load_fonts() -> tuple[ImageFont.FreeTypeFont, ImageFont.FreeTypeFont, ImageFont.FreeTypeFont, ImageFont.FreeTypeFont]:
    mono = ImageFont.truetype(str(FONT_MONO), 15)
    mono_bold = ImageFont.truetype(str(FONT_MONO), 15)
    sans = ImageFont.truetype(str(FONT_SANS), 22)
    small = ImageFont.truetype(str(FONT_MONO), 12)
    return mono, mono_bold, sans, small


def draw_topbar(draw: ImageDraw.ImageDraw, sans: ImageFont.FreeTypeFont, small: ImageFont.FreeTypeFont) -> None:
    draw.rectangle([0, 0, W, 46], fill=BAR)
    draw.rounded_rectangle([20, 11, 42, 33], radius=7, fill=ORANGE)
    draw.line([(25, 16), (31, 28), (37, 16)], fill=BG, width=2)
    draw.line([(34, 28), (39, 16)], fill=BG, width=2)
    draw.text((52, 12), "VibeLint", font=sans, fill=CREAM)
    draw.text((W - 20 - small.getlength(BAR_LABEL), 17), BAR_LABEL, font=small, fill=MUTED)


def build_base(sans: ImageFont.FreeTypeFont, small: ImageFont.FreeTypeFont) -> Image.Image:
    base = Image.new("RGB", (W, H), BG)
    draw_topbar(ImageDraw.Draw(base), sans, small)
    return base


def render_output(base: Image.Image, wrapped: list[tuple[str, tuple[int, int, int]]], mono: ImageFont.FreeTypeFont) -> Image.Image:
    full = base.copy()
    draw = ImageDraw.Draw(full)
    y = TEXT_TOP
    for line, color in wrapped:
        draw.text((42, y), line, font=mono, fill=color)
        y += LINE_H
    return full


def frame_with_prompt(
    base: Image.Image,
    full: Image.Image,
    fonts: tuple[ImageFont.FreeTypeFont, ImageFont.FreeTypeFont, ImageFont.FreeTypeFont, ImageFont.FreeTypeFont],
    cmd_text: str,
    cursor_on: bool,
    reveal: int,
) -> Image.Image:
    mono, _, sans, small = fonts
    img = base.copy()
    dr = ImageDraw.Draw(img)
    dr.text((42, 76), "$", font=mono, fill=ORANGE)
    dr.text((62, 76), cmd_text, font=mono, fill=(255, 217, 189))
    cur_x = 62 + int(mono.getlength(cmd_text)) + 2
    if cursor_on:
        dr.rectangle([cur_x, 76, cur_x + 9, 96], fill=ORANGE)
    if reveal > 0:
        bottom = min(H, TEXT_TOP + reveal * LINE_H + 6)
        img.paste(full.crop((0, 0, W, bottom)), (0, 0))
    draw_topbar(dr, sans, small)
    return img


def build_frames(
    base: Image.Image,
    full: Image.Image,
    fonts: tuple[ImageFont.FreeTypeFont, ImageFont.FreeTypeFont, ImageFont.FreeTypeFont, ImageFont.FreeTypeFont],
    command: str,
    line_count: int,
) -> tuple[list[Image.Image], list[int]]:
    frames: list[Image.Image] = []
    durations: list[int] = []
    for i in range(0, len(command) + 1):
        frames.append(frame_with_prompt(base, full, fonts, command[:i], True, 0))
        durations.append(28 if i < len(command) else 320)
    for line_no in range(1, line_count + 1):
        frames.append(frame_with_prompt(base, full, fonts, command, False, line_no))
        durations.append(210)
    frames.append(frame_with_prompt(base, full, fonts, command, True, line_count))
    durations.append(2600)
    return frames, durations


def main() -> int:
    bundle = load_bundle()
    command = bundle["hero"]["scan"]["command"]
    output_lines = bundle["hero"]["scan"]["output"].splitlines()
    picked = pick_lines(output_lines)

    fonts = load_fonts()
    mono, _, sans, small = fonts
    base = build_base(sans, small)
    wrapped = [(fit(line, mono, W - 84), color) for line, color in picked]
    full = render_output(base, wrapped, mono)

    frames, durations = build_frames(base, full, fonts, command, len(wrapped))
    out_frames = [f.convert("P", palette=Image.Palette.ADAPTIVE, colors=64) for f in frames]
    OUT.parent.mkdir(parents=True, exist_ok=True)
    out_frames[0].save(OUT, save_all=True, append_images=out_frames[1:], duration=durations, loop=0, optimize=True)
    print(f"wrote {OUT} ({OUT.stat().st_size} bytes, {len(out_frames)} frames)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
