# Shareable result cards

VibeLint can render a social-media-ready result card **locally**. No image API, no cloud renderer and no network access are used.

## CLI

```sh
vibelint scan . --card report.png
vibelint scan . --card report.svg
vibelint scan . --card card.png --card-theme dark --card-size square
vibelint scan . --format compact --roast --lang fa --card card-fa.png
vibelint scan . --card card.png --project-name "Acme API"
```

| Flag | Values | Default | Meaning |
| --- | --- | --- | --- |
| `--card FILE` | path ending in `.png` or `.svg` | off | Also write a card. The extension selects the format. |
| `--card-theme` | `light`, `dark` | `light` | `light` is warm cream (`#FFF8EF`), `dark` is deep chocolate (`#241B16`). |
| `--card-size` | `social`, `square` | `social` | `social` is 1200×630, `square` is 1080×1080. |
| `--lang` | `en`, `fa` | `en` | Card text language. Persian cards use RTL layout and Persian typography. |
| `--roast` | flag | off | Adds the deterministic Roast My Code message to the card. |
| `--project-name NAME` | text | empty | Optional project name. Omitted from the card unless you pass it. |

`--card` works with `scan` and `diff` and can be combined with `--format` and `-o`. The report still goes to stdout or `-o`; the card is an additional artifact. Output path rules match `-o`: the destination must be inside the scanned directory, must not already exist, must not be a symbolic link and must not be one of the analyzed input files. Writes are atomic (temporary file in the same directory, then rename without overwriting).

## What is on the card

- VibeLint branding, the algorithm version (`health-v1.x`) and the repository URL (`github.com/zyron-orion/VibeLint`).
- Health score, letter grade, grade word, score ring and provisional marker when the scan is partial.
- Counts for dead code (`DEAD001` + `DEAD002`), duplicate groups (`DUP001`), complex functions (`CPLX001`) and dependency issues (`DEP001` + `DEP002`), with the category score for each.
- Source files analyzed.
- Optional project name (`--project-name`) and optional roast message (`--roast`).

When the score is **insufficient** the card shows `n/a`, "Insufficient data" and gives no 100/100 or zeroed category scores.

## Privacy defaults

- No source code, no file names, no file paths, no absolute host paths, no usernames and no environment values are included.
- The project name is empty unless the caller passes `--project-name`. Text is whitespace-normalized, control characters are removed, long names are truncated and XML escaping is applied.
- The card is an aggregate snapshot. Review it like any other report before sharing.

## Themes and sizes

| Theme | Background | Surface | Ink | Muted | Accent |
| --- | --- | --- | --- | --- | --- |
| Light / Cream | `#FFF8EF` | `#FFFFFF` | `#241B16` | `#6F625A` | `#FF7A21` / `#EA580C` |
| Dark / Chocolate | `#241B16` | `#2F251F` | `#FFF8EF` | `#D6CCC3` | `#FF7A21` |

Both themes use rounded score rings, a score plate, progress bars and a clear typographic hierarchy. Text contrast was chosen to meet WCAG AA; decorative bars and rings use the brand accent.

## Rendering pipeline

- **SVG** is generated directly by `src/card.rs` with accessible `<title>`, `<desc>` and `aria-label`. Bundled fonts (Vazirmatn Regular/Bold and JetBrains Mono Regular, all SIL OFL 1.1) are subset and embedded as base64 `@font-face` data URIs, so the SVG renders the same without network or installed fonts.
- **PNG** is rasterized from the same layout with `resvg` and `tiny-skia` using only the in-memory bundled fonts through `fontdb`. System fonts are never loaded. The PNG encoder writes deterministic RGBA output with no timestamps.
- Persian text is wrapped in an explicit right-to-left embedding (`U+202B … U+202C`) so trailing punctuation and mixed digits keep the correct reading order in both SVG viewers and the rasterizer.
- No JavaScript, remote fonts, external images or links to remote resources are embedded in cards.

Determinism: the same report and options always produce byte-identical SVG and PNG files. There are no timestamps, random identifiers or host paths in the output.

## Dashboard integration

The offline HTML dashboard includes a **Shareable result card** studio:

- Canvas preview that updates for theme (Light/Dark), size (Social/Square), optional project name, roast toggle and the current dashboard language (English or Persian).
- **Download PNG** draws the card on a canvas with the page fonts and saves a real PNG through a local blob download.
- **Download SVG** builds an SVG document and downloads it. The bundled Vazirmatn font face is copied from the page stylesheet into the SVG when available so it stays self-contained.

Everything works from `file://` with the report's Content Security Policy (`default-src 'none'`); no server is needed.

## Sample cards

Real cards rendered by the CLI from committed fixtures are stored in [`docs/assets/cards/`](assets/cards/):

- `polyglot-en-light.png`, `polyglot-en-dark.png` (1200×630)
- `polyglot-fa-light.png`, `polyglot-fa-dark.png` (1200×630, Persian RTL)
- `polyglot-en-light-square.png`, `polyglot-fa-dark-square.png` (1080×1080)
- `polyglot-en-light.svg` (self-contained SVG with embedded fonts)
- `clean-en-light.png`, `clean-en-dark.png`, `duplicates-en-light.png`, `dead-en-dark.png`, `complex-en-light.png`

Regenerate them with the release binary:

```sh
python scripts/build_site_demo.py --bin target/release/vibelint
```

or directly:

```sh
vibelint scan tests/fixtures/polyglot --roast --card docs/assets/cards/polyglot-en-light.png
```

Note: the CLI refuses to overwrite existing files. Delete a sample card first or pass a new file name.

## Tests

`src/card.rs` unit tests verify the PNG signature, exact dimensions (1200×630 and 1080×1080), SVG structure, embedded fonts, privacy defaults, long project names, XML escaping, Persian RTL text, the insufficient-data state, themes, determinism and pixel output for both sizes and languages. CLI behavior is covered in `tests/cards_badges.rs`.
