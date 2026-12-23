# Project health score

VibeLint 0.3.0 adds a deterministic, explainable health score from **0 to 100** to every scan and diff report. This document describes the exact model (`health-v1.0`), its inputs, its limits and worked examples.

The score is an indicator of the issues VibeLint can detect in the analyzed files. It is **not** a guarantee of correctness, security, performance or overall software quality. A high score means "few issues from these six rules in the files VibeLint could parse", nothing more.

## Where it appears

| Place | How to see it |
| --- | --- |
| Terminal | `vibelint scan .` prints a `Health:` block with the overall score, grade and category breakdown. `--format compact` prints a one-line summary. |
| JSON | `health` object on the report (`health.score`, `health.grade`, `health.categories[]`, `health.inputs`, `health.notes`). |
| Markdown | A `## Health score` section with the category table and suggestions. |
| Prompt | A `Health:` line in the prompt header. |
| HTML dashboard | Score ring, grade plate, category cards with "Why this score?" details, scoring inputs, grade scale and notes. |
| Share cards | Large score, grade plate and category bars; `n/a` + "Insufficient data" when no score exists. |
| Badges | `--badge health.svg` shows the score and grade; `--badge grade=grade.svg` shows the letter. Insufficient data is shown as `insufficient data` / `n/a`. |
| GitHub Action | `health-score`, `grade` and `analysis-status` outputs, plus `min-health-score` gating. |

## Statuses

`health.status` is one of:

- `scored`: a complete score. `provisional` is `false`.
- `partial`: a provisional score. At least one file failed to analyze (exit code 3) or a diff comparison was `unknown`. The score is capped at **94** so an incomplete scan cannot claim an A+. `provisional` is `true`.
- `insufficient`: no score is produced. `score` and `grade` are `null` and every category has `score: null`. This happens when:
  - no supported source file was analyzed (empty project, or every candidate file failed to parse), or
  - fewer than **30 logical lines** were analyzed, or
  - no remaining category has measurable data (for example `--only deps` on a Rust-only project).

A repository is never scored 100/100 merely because it is empty, unparseable or too small to measure.

## Grades

| Grade | Score range | Label |
| --- | --- | --- |
| `A+` | 95 to 100 | Excellent |
| `A` | 90 to 94 | Great |
| `B` | 80 to 89 | Good |
| `C` | 70 to 79 | Needs improvement |
| `D` | 60 to 69 | Poor |
| `F` | 0 to 59 | Critical |

## Formula

The model has four categories with fixed weights:

| Category | Weight | Rules | Rule weight inside the category |
| --- | --- | --- | --- |
| `dead` | 30 | `DEAD001`, `DEAD002` | 55 / 45 |
| `duplicates` | 20 | `DUP001` | 100 |
| `complexity` | 20 | `CPLX001` | 100 |
| `deps` | 30 | `DEP001`, `DEP002` | 55 / 45 |

### 1. Weight of one finding

`weight = severity × confidence × magnitude`

- **Severity**: low = 1.0, medium = 2.5, high = 4.0.
- **Confidence**: low = 0.5, medium = 0.75, high = 1.0.
- **Magnitude**:
  - `DEAD001`, `DEAD002`, `DEP002`: 1.0.
  - `DUP001`: number of redundant copies in the group (`related_locations.len()`, minimum 1). A 2-member group counts once, a 3-member group twice.
  - `CPLX001`: `clamp(complexity / configured limit, 1.0, 3.0)` parsed from the finding evidence. A function at 19 with a limit of 10 counts 1.9 times.
  - `DEP001`: `clamp(modules in the cycle / 2, 1.0, 5.0)`. A 2-module cycle counts once; a 6-module cycle counts three times.

### 2. Per-rule score

Each rule has a denominator (measured units) and a saturation density:

| Rule | Units (denominator) | Saturation |
| --- | --- | --- |
| `DEAD001` | analyzed source modules (`source_files`) | 0.25 |
| `DEAD002` | analyzed functions (`functions`) | 0.35 |
| `DUP001` | clone-eligible functions (bodies at or above `min_clone_tokens`) | 0.30 |
| `CPLX001` | analyzed functions | 0.20 |
| `DEP001` | cycle-capable modules (JS/TS modules + Python modules + Go packages + Java packages) | 0.20 |
| `DEP002` | measurable direct runtime dependencies in `package.json` (packages with complete import evidence) | 0.50 |

```
density      = weighted findings / (units + 10)
penalty      = clamp(density / saturation, 0, 1)
rule score   = round(100 × (1 - penalty))      # 0..100
```

The constant **10** is a smoothing prior. It keeps tiny projects from swinging to 0 on a single finding and gives large and small projects with the same finding rate comparable scores. The score uses the unrounded density; `density` in JSON is rounded to three decimals for display only.

### 3. Category score

If both rules of a category apply:

```
category score = round((rule_a_score × 55 + rule_b_score × 45) / 100)
```

If one rule does not apply, the remaining rule's weight is used alone. A rule or category is **not applicable** (and is excluded, never silently treated as 100) when:

- its units are zero or unavailable (for example no functions, no clone-eligible body, fewer than two cycle-capable modules, no measurable `package.json` dependency, or `DEP002` import evidence is incomplete), or
- the category is disabled with `--only`.

The JSON records the reason in `rules[].note` and `categories[].explanation`.

### 4. Overall score

```
overall = round( sum(category_score × category_weight) / sum(weights of applicable categories) )
```

Weights are renormalized over applicable categories. Each category's `contribution` is its share of the final 100 points, allocated with the largest-remainder method so that the contributions always add up exactly to the overall score.

For `partial` reports the overall is capped at 94 (and contributions are recomputed to sum to the capped value).

## Worked example: `tests/fixtures/showcase/dead`

Inputs: 5 source files, 42 logical lines, 8 functions, 5 clone-eligible functions, 5 cycle-capable modules, 0 measurable dependencies. Findings: one `DEAD001` (medium severity, medium confidence) and one `DEAD002` (low severity, medium confidence).

| Rule | Weighted findings | Units | Density (`w / (u + 10)`) | Saturation | Penalty | Rule score |
| --- | --- | --- | --- | --- | --- | --- |
| `DEAD001` | 2.5 × 0.75 × 1 = 1.875 | 5 modules | 0.125 | 0.25 | 0.5 | 50 |
| `DEAD002` | 1.0 × 0.75 × 1 = 0.75 | 8 functions | 0.042 | 0.35 | 0.119 | 88 |
| `DUP001` | 0 | 5 | 0 | 0.30 | 0 | 100 |
| `CPLX001` | 0 | 8 | 0 | 0.20 | 0 | 100 |
| `DEP001` | 0 | 5 | 0 | 0.20 | 0 | 100 |
| `DEP002` | not applicable: no measurable direct runtime dependencies | | | | | n/a |

| Category | Score | Weight | Raw share | Contribution |
| --- | --- | --- | --- | --- |
| `dead` | round((50×55 + 88×45)/100) = 67 | 30 | 20.1 | 20 |
| `duplicates` | 100 | 20 | 20.0 | 20 |
| `complexity` | 100 | 20 | 20.0 | 20 |
| `deps` | 100 (only `DEP001` applies) | 30 | 30.0 | 30 |

Raw sum = 90.1 → overall **90 / 100**, grade **A** (Great). The contributions 20 + 20 + 20 + 30 = 90.

Other bundled examples (reproducible with `vibelint scan tests/fixtures/showcase/<name>`):

| Fixture | Score | Grade | Main reason |
| --- | --- | --- | --- |
| `showcase/clean` | 100 | A+ | no findings |
| `showcase/dead` | 90 | A | `DEAD001` + `DEAD002` |
| `showcase/duplicates` | 89 | B | one 2-member `DUP001` group: duplicate score 44 |
| `showcase/complex` | 86 | B | one `CPLX001` at complexity 19 / limit 10: complexity score 32 |
| `tests/fixtures/polyglot` | 38 | F | dead code, three duplicate groups, three runtime cycles across Go, Java and Python |

## Size awareness and misleading results

- **Same rate, similar score.** The denominators scale with the measured project. Ten dead functions in 100 functions do not score worse than one dead function in 10 functions, and the smoothing prior keeps small projects from collapsing on a single finding.
- **No perfect score for emptiness.** Empty, tiny (< 30 logical lines) and fully failing scans are `insufficient`.
- **Partial analysis is provisional.** Failed files cap the score at 94 and add a note. Unmeasured rules are marked not applicable instead of scoring 100.
- **Disabled rules are visible.** `--only dead` marks the other categories as `disabled by --only`, excludes them from the weighting and lists the note in `health.notes`.
- **Excluded files are reported.** Ignore rules and `exclude` patterns remove files from the measurement; the number is recorded in `inputs.excluded_files` and in `health.notes`.
- **Unsupported languages are not scored as clean.** VibeLint discovers supported source files only. A repository with no supported files is `insufficient`, not 100.
- **Diff mode** scores the **current working tree**. Findings with status `resolved` are ignored; `unknown` comparisons make the score provisional. `unknown` findings are not counted as present issues.
- **Deterministic.** Inputs, sums and rounding are fixed and independent of traversal order or `--threads`. The same tree and settings always produce the same `health` object.

## Changes in VibeLint 0.4.0 (algorithm remains `health-v1.0`)

- **Coverage-aware provisional scores.** `health.inputs` now includes `coverage_ratio` (analyzed files divided by analyzed + failed + excluded files) and `failed_ratio`. If files were excluded or skipped and fewer than 50% of discovered files were actually analyzed, the status becomes `partial`, the score is provisionally capped at 94, and a **Low coverage** note explains the skipped count. VCS metadata (`.git`, `.hg`, `.svn`) is not counted as excluded project files. This stops a repository full of excluded output from presenting a complete score.
- **Generated/minified code separation.** `generated_mode = "separate"` tags findings in generated, minified, bundled or third-party files with `source-class` evidence and excludes them from the aggregate and per-project health scores. `exclude` removes them before scoring; `include` counts them normally. `generated_summary` reports counts by class.
- **Per-project scores.** When project boundaries are detected from manifests/workspaces, `report.projects[]` contains an independent health score per project (same categories, formulas and coverage gating). `report.health` remains the aggregate repository score. Empty or tiny member projects are `insufficient` rather than 100.
- Structural format checks such as JSON and TOML validation do not contribute function metrics. Files with only language identification are excluded from analysis counts. The new C, C++, C#, PHP and Ruby parsers contribute function complexity and duplicate metrics.
- `health.algorithm_version` remains `"1.0"` because weights, saturation, smoothing and grade thresholds are unchanged; the additional coverage gating and project scoping are additive inputs/states.

## Limitations

- Only the six built-in rules contribute. Security vulnerabilities, test coverage, type errors, performance, documentation quality and runtime behavior are out of scope.
- The logical line count is a heuristic: non-blank lines that do not start with `//`, `/*`, `*`, `*/` or (for Python) `#`. Docstrings and trailing inline comments are counted.
- `DEAD002` is more conservative in Rust (private free functions only) than in JavaScript or Python. The function denominator is the same, so comparable finding rates can mean different things across language families.
- The saturation constants and category weights are expert choices for algorithm version 1.0, not empirical thresholds derived from a labeled defect corpus.
- `DEP002` only measures `package.json` dependencies; Python, Go and Java dependency manifests are not evaluated.
- Analysis is static and read-only. Generated code at build time, runtime wiring, reflection and framework conventions that VibeLint does not model can change the real picture.

## Algorithm versioning

The model version is `health.algorithm_version` (currently `"1.0"`) and is independent of the tool version and `schema_version`. Any change to weights, smoothing, saturation, denominators, grade thresholds or status rules will bump this version and be documented in `CHANGELOG.md` and this file so old reports remain traceable.

## Inspecting and testing

```sh
vibelint scan . --format json | python -c "import json,sys; h=json.load(sys.stdin)['health']; print(h['score'], h['grade'], h['status'])"
cargo test --workspace --locked health
```

Unit tests live in `src/health.rs`; CLI integration tests live in `tests/health_score.rs`.
