# Roast My Code

"Roast My Code" is an optional, offline, template-based humor mode. It never calls an LLM, never uses an API key, never touches the network and never invents findings. Every message is selected from a bundled catalog and only from the category that matches the actual report.

The tagline for the release is: **"Your AI writes code. Who cleans up the mess?"**

## CLI

```sh
vibelint scan . --roast
vibelint scan . --roast --lang en
vibelint scan . --roast --lang fa
vibelint scan . --roast --roast-seed 7
vibelint diff . --base HEAD --roast --lang fa
```

| Flag | Meaning |
| --- | --- |
| `--roast` | Adds the roast. Disabled by default. |
| `--lang en\|fa` | Message language (also used by `--card`). Default `en`. |
| `--roast-seed N` | Optional seed for reproducible variation. Default `0`. |

Roast output appears as a `Roast:` line in `text` and `compact` output, a `## Roast My Code` section in Markdown, a `roast` object in JSON (only when `--roast` is passed), a line in `prompt` output, the roast panel in the HTML dashboard, and the quote panel on share cards when both `--roast` and `--card` are used.

JSON shape (`schema_version` stays `1.0`; the property is optional and additive):

```json
"roast": {
  "category": "dead",
  "language": "en",
  "seed": 0,
  "template_index": 2,
  "message": "Somewhere in this repository, a function is waiting to be called.",
  "catalog_version": "1.0"
}
```

## Catalog

The catalogs live in `src/roast/catalog_en.json` and `src/roast/catalog_fa.json` and are compiled into the binary. Each language has **77 original messages** in 11 categories (7 per category, 154 total):

| Category | When it is chosen |
| --- | --- |
| `dead` | dead code findings dominate the report |
| `duplicates` | duplicate groups dominate |
| `complexity` | complex functions dominate |
| `unused_deps` | unused direct dependencies dominate |
| `cycles` | runtime dependency cycles dominate |
| `low_score` | health score is below 60 |
| `high_score` | score is at least 90 and no single category dominates |
| `clean` | no findings at all |
| `mixed` | findings are spread across categories or the score is 60 to 89 without a dominant category |
| `partial` | the analysis is partial (failed files or unknown diff comparisons) |
| `insufficient` | the scan has insufficient data for a score |

## Selection rules

1. **Partial scans are never mocked.** If `coverage.failed > 0` or `summary.unknown > 0`, the category is `partial`: messages are neutral and point at the diagnostics.
2. **Empty or tiny projects** get the supportive `insufficient` category.
3. **No findings** gives `clean`.
4. A score **below 60** gives `low_score`, even if one category dominates.
5. Otherwise, if one category owns at least 40% of the findings and ties are absent, that category is chosen. This keeps the joke consistent with what the report actually shows.
6. If no category dominates and the score is **90 or more**, `high_score` is chosen; otherwise `mixed`.
7. Only findings that are not `resolved` and not `unknown` are counted.

### Deterministic choice

The template is chosen with FNV-1a 32-bit over:

```
<category>|<language>|<seed>|<fingerprint>
fingerprint = d<dead>-u<duplicates>-c<complexity>-y<cycles>-p<unused_deps>-s<score>-f<source_files>
```

`template_index = fnv1a32(key) % messages_in_category`. The same report, language and seed always produce the same message; changing `--roast-seed` rotates through the templates of the selected category. The fingerprint uses `x` as the score token when the score is unavailable.

## Dashboard

The HTML dashboard embeds both catalogs in its JSON payload and includes a **Roast My Code** card with a real button. It mirrors the exact selection rules in `src/dashboard/dashboard.js`, works completely offline from `file://`, follows the selected dashboard language and offers an **Another roast** button that increments the seed. If the report was generated with `--roast`, the pre-selected message is shown first. Partial and insufficient reports get the non-mocking categories.

## Content rules

- No personal insults, no harassment, no discriminatory or offensive content.
- No fabricated findings, no claims about who wrote the code beyond the report's own premise, no jokes that contradict the actual findings.
- No em dash characters in new catalog entries.
- English and Persian catalogs are independent originals, not literal translations, and both have the same category structure.
- Humor is aimed at code and situations ("your code has echoes"), never at a person.

## Adding messages

Add strings to the relevant category array in both JSON files. Keep at least 7 messages per category and make sure a message only makes sense for its category (for example, never mention dead code in the `clean` category). Run:

```sh
cargo test --workspace --locked roast
```

The tests check catalog size, category coverage, deterministic selection, seed variation, language selection, clean/partial/insufficient behavior and that CLI output matches library output.

## Limitations

- Messages are static templates, not generated prose. There is no free-form analysis in the joke itself.
- The humor catalog is a fixed list; adding new categories requires updating both the Rust selector (`src/roast.rs`) and the mirrored JavaScript selector in `src/dashboard/dashboard.js`.
- Roast mode never affects exit codes, findings or the health score.
