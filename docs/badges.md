# Project health badges

VibeLint can generate small, accessible SVG badges locally for your README. No badge hosting service, no network request and no JavaScript are involved.

## CLI

```sh
vibelint scan . --badge health.svg
vibelint scan . --badge grade=grade.svg
vibelint scan . --badge dead=dead.svg --badge duplicates=dup.svg
vibelint scan . --badge complexity=cplx.svg --badge deps=deps.svg
```

`--badge` accepts `[KIND=]FILE` and can be repeated. Without a kind prefix the badge is `health`.

| Kind | Label | Value | Example |
| --- | --- | --- | --- |
| `health` (aliases `score`) | `VibeLint` | `94/100` | `[ VibeLint \| 94/100 ]` |
| `grade` | `Code Health` | `A+` | `[ Code Health \| A+ ]` |
| `dead` (`dead-code`, `deadcode`) | `Dead Code` | finding count for `DEAD001` + `DEAD002` | `[ Dead Code \| 0 ]` |
| `duplicates` (`dup`) | `Duplicates` | `DUP001` group count | `[ Duplicates \| 3 ]` |
| `complexity` (`cplx`) | `Complexity` | `CPLX001` count | `[ Complexity \| 1 ]` |
| `deps` (`dependencies`) | `Dependencies` | `DEP001` + `DEP002` count | `[ Dependencies \| 2 ]` |

Output path rules match `-o` and `--card`: the file must be inside the scanned directory, must not already exist, must not be a symbolic link and must not be an analyzed input. Writes are atomic. Delete an old badge before regenerating it with the same name.

## Behavior

- **Deterministic**: the same report always produces byte-identical SVG.
- **Accessible**: every badge is `<svg role="img" aria-label="…">` with a `<title>` describing the exact value.
- **Safe**: all text is XML-escaped; the SVG contains no `<script>`, no event handlers, no external `href` and no remote resources. Repository text (paths, messages) is never placed on a badge.
- **Accurate colors**:
  - Health and grade values: A+/A `#15803D` (green), B/C `#EA580C` (orange), D/F `#B91C1C` (red), insufficient `#57534E` (grey).
  - Count badges: `#15803D` when zero, `#EA580C` when above zero.
  - Label segment is always deep chocolate `#241B16` with cream text.
- **Insufficient data**: a health badge shows `insufficient data` in grey and a grade badge shows `n/a`; neither pretends the score is 100.
- **Partial analysis**: the health badge shows the provisional capped score (for example `94/100`) and the accessible title mentions `provisional`; the grade badge shows a `~` prefix (for example `~A`).
- **Fonts**: badges use a `Verdana, 'DejaVu Sans', Geneva, sans-serif` stack, which GitHub renders in READMEs without embedded fonts.

Example SVG (from a clean project):

```xml
<svg xmlns="http://www.w3.org/2000/svg" width="…" height="28" viewBox="0 0 … 28" role="img" aria-label="VibeLint health: 100/100 (grade A+)">
  <title>VibeLint health: 100/100 (grade A+)</title>
  …
</svg>
```

## Using badges in a README

Commit the generated SVGs, for example under `docs/badges/`, and reference them with relative paths:

```markdown
![VibeLint health](docs/badges/health.svg)
![Code health grade](docs/badges/grade.svg)
```

Because the files are committed, your README never depends on an external badge service.

## Refreshing badges with GitHub Actions (opt-in)

Badge generation is local, so no repository write permission is needed to create badges. If you want to refresh them automatically, configure a workflow **explicitly** and grant it write access only on a schedule or manual dispatch. The example below uploads fresh badges as artifacts and opens no pull requests and pushes nothing by default. To commit them automatically, add a final step with `contents: write` that commits the changed SVG files; that is a deliberate opt-in because it gives the workflow permission to write to your repository.

```yaml
name: Refresh VibeLint badges

on:
  workflow_dispatch:
  schedule:
    - cron: "0 6 * * 1"

permissions:
  contents: read

jobs:
  badges:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0

      - name: Install VibeLint
        run: |
          set -euo pipefail
          curl -fsSL https://raw.githubusercontent.com/zyron-orion/VibeLint/v0.3.0/install.sh | sh
          echo "$HOME/.local/bin" >> "$GITHUB_PATH"

      - name: Write badge files
        run: |
          set -euo pipefail
          mkdir -p docs/badges
          rm -f docs/badges/health.svg docs/badges/grade.svg
          vibelint scan . --badge docs/badges/health.svg --badge grade=docs/badges/grade.svg

      - uses: actions/upload-artifact@v4
        with:
          name: vibelint-badges
          path: docs/badges/*.svg
```

The action itself never commits to your repository and never asks for write permissions. If you want a bot commit, add an explicit commit step after reviewing the security implications, for example with `permissions: contents: write` on a `workflow_dispatch` workflow restricted to your default branch.

## Tests

`src/badge.rs` unit tests cover valid SVG structure, titles, determinism, the insufficient-data state and XML escaping. `tests/cards_badges.rs` covers every badge kind through the CLI, color accuracy, missing/invalid output paths and insufficient data.
