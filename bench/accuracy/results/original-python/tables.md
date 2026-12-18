## Metric tables

### python

| Rule | Tool | TP | FP | FN | TN | Positives | Negatives | Precision | Recall | F1 | Predictions | Coverage |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| complexity | vibelint | 1 | 0 | 0 | 4 | 1 | 4 | 1.000 | 1.000 | 1.000 | 1 | 7/7 (100%) |
| complexity | radon | 1 | 0 | 0 | 4 | 1 | 4 | 1.000 | 1.000 | 1.000 | 1 | 6/7 (86%) |
| complexity | ruff | 1 | 0 | 0 | 4 | 1 | 4 | 1.000 | 1.000 | 1.000 | 1 | N/A |
| clones | vibelint | 4 | 0 | 0 | 32 | 4 | 32 | 1.000 | 1.000 | 1.000 | 4 | 7/7 (100%) |
| clones | jscpd | 1 | 2 | 0 | 30 | 1 | 32 | 0.333 | 1.000 | 0.500 | 3 | 7/7 (100%) |
| dead_functions | vibelint | 1 | 0 | 2 | 5 | 3 | 5 | 1.000 | 0.333 | 0.500 | 1 | 7/7 (100%) |
| dead_functions | vulture | 0 | 0 | 3 | 5 | 3 | 5 | N/A | 0.000 | N/A | 3 | N/A |

### go

| Rule | Tool | TP | FP | FN | TN | Positives | Negatives | Precision | Recall | F1 | Predictions | Coverage |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| complexity | vibelint | 1 | 0 | 0 | 20 | 1 | 20 | 1.000 | 1.000 | 1.000 | 1 | 3/3 (100%) |
| complexity | gocyclo | 1 | 0 | 0 | 20 | 1 | 20 | 1.000 | 1.000 | 1.000 | 1 | 3/3 (100%) |
| clones | vibelint | 4 | 0 | 0 | 11 | 4 | 11 | 1.000 | 1.000 | 1.000 | 4 | 3/3 (100%) |
| clones | jscpd | 1 | 1 | 0 | 10 | 1 | 11 | 0.500 | 1.000 | 0.667 | 2 | 3/3 (100%) |
| dead_functions | vibelint | 3 | 0 | 0 | 7 | 3 | 7 | 1.000 | 1.000 | 1.000 | 3 | 3/3 (100%) |
| dead_functions | staticcheck | 3 | 0 | 0 | 7 | 3 | 7 | 1.000 | 1.000 | 1.000 | 3 | N/A |

### java

| Rule | Tool | TP | FP | FN | TN | Positives | Negatives | Precision | Recall | F1 | Predictions | Coverage |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| complexity | vibelint | 1 | 0 | 0 | 17 | 1 | 17 | 1.000 | 1.000 | 1.000 | 1 | 5/5 (100%) |
| complexity | pmd | 1 | 0 | 0 | 17 | 1 | 17 | 1.000 | 1.000 | 1.000 | 1 | 5/5 (100%) |
| clones | vibelint | 4 | 0 | 0 | 17 | 4 | 17 | 1.000 | 1.000 | 1.000 | 4 | 5/5 (100%) |
| clones | jscpd | 1 | 3 | 0 | 14 | 1 | 17 | 0.250 | 1.000 | 0.400 | 4 | 5/5 (100%) |
| dead_functions | vibelint | 2 | 0 | 0 | 2 | 2 | 2 | 1.000 | 1.000 | 1.000 | 2 | 5/5 (100%) |
| dead_functions | pmd | 2 | 0 | 0 | 2 | 2 | 2 | 1.000 | 1.000 | 1.000 | 2 | 5/5 (100%) |

### javascript

| Rule | Tool | TP | FP | FN | TN | Positives | Negatives | Precision | Recall | F1 | Predictions | Coverage |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| complexity | vibelint | 1 | 0 | 0 | 20 | 1 | 20 | 1.000 | 1.000 | 1.000 | 1 | 7/7 (100%) |
| complexity | eslint | 1 | 0 | 0 | 20 | 1 | 20 | 1.000 | 1.000 | 1.000 | 1 | 7/7 (100%) |
| clones | vibelint | 4 | 0 | 0 | 32 | 4 | 32 | 1.000 | 1.000 | 1.000 | 4 | 7/7 (100%) |
| clones | jscpd | 1 | 2 | 0 | 30 | 1 | 32 | 0.333 | 1.000 | 0.500 | 3 | 7/7 (100%) |
| dead_functions | vibelint | 0 | 0 | 0 | 0 | 0 | 0 | N/A | N/A | N/A | 0 | 7/7 (100%) |
| dead_files | vibelint | 2 | 0 | 0 | 0 | 2 | 0 | 1.000 | 1.000 | 1.000 | 3 | 7/7 (100%) |
| dead_files | knip | 2 | 0 | 0 | 0 | 2 | 0 | 1.000 | 1.000 | 1.000 | 3 | N/A |

## Raw per-function complexity counts

Raw counts are shown for the reviewed complexity-case functions. A dash means the tool did not emit that function in its raw run (VibeLint raw run uses `max_complexity = 1`, so complexity 1 functions are omitted; the anonymous-class `apply` method is not extracted by VibeLint).

### python raw counts

| Function | Over 10? | vibelint | radon | ruff | Note |
|---|---|---:|---:|---:|---|
| `ternary_choice` | no | 2 | 2 | 1 | conditional expression |
| `loop_and_branch` | no | 4 | 4 | 4 | for, if, while |
| `boundary_at_limit` | no | 10 | 10 | 10 | 9 if statements => 10, boundary not reported |
| `boundary_over_limit` | yes | 11 | 11 | 11 | 10 if statements => 11, reported |

### go raw counts

| Function | Over 10? | vibelint | gocyclo | Note |
|---|---|---:|---:|---|

### java raw counts

| Function | Over 10? | vibelint | pmd | Note |
|---|---|---:|---:|---|
| `ternaryChoice` | no | 2 | 2 |  |
| `loopAndBranch` | no | 4 | 4 | for, if, while |
| `boundaryAtLimit` | no | 10 | 10 | 9 if statements => 10, boundary not reported |
| `boundaryOverLimit` | yes | 11 | 11 | 10 if statements => 11, reported |

### javascript raw counts

| Function | Over 10? | vibelint | eslint | Note |
|---|---|---:|---:|---|
| `ternaryChoice` | no | 2 | 2 |  |
| `loopAndBranch` | no | 4 | 4 | for-of, if, while |
| `boundaryAtLimit` | no | 10 | 10 | 9 if statements => 10, boundary not reported |
| `boundaryOverLimit` | yes | 11 | 11 | 10 if statements => 11, reported |

## Non-comparable cases recorded

| Language | Family | Tool | Item | Reason |
|---|---|---|---|---|
| python | complexity | vibelint | `{"file": "src/holdpy/clone_other.py", "function": "path_zeta", "score": 4}` | function not present in reviewed complexity labels |
| python | complexity | vibelint | `{"file": "src/holdpy/clones.py", "function": "path_alpha", "score": 4}` | function not present in reviewed complexity labels |
| python | complexity | vibelint | `{"file": "src/holdpy/clones.py", "function": "path_beta", "score": 4}` | function not present in reviewed complexity labels |
| python | complexity | vibelint | `{"file": "src/holdpy/clones.py", "function": "path_gamma", "score": 4}` | function not present in reviewed complexity labels |
| python | complexity | vibelint | `{"file": "src/holdpy/clones.py", "function": "path_changed_literal", "score": 4}` | function not present in reviewed complexity labels |
| python | complexity | vibelint | `{"file": "src/holdpy/clones.py", "function": "exact_left", "score": 4}` | function not present in reviewed complexity labels |
| python | complexity | vibelint | `{"file": "src/holdpy/clones.py", "function": "exact_right", "score": 4}` | function not present in reviewed complexity labels |
| python | complexity | vibelint | `{"file": "src/holdpy/clones.py", "function": "tight_left", "score": 2}` | function not present in reviewed complexity labels |
| python | complexity | vibelint | `{"file": "src/holdpy/clones.py", "function": "tight_right", "score": 2}` | function not present in reviewed complexity labels |
| python | complexity | vibelint | `{"file": "src/holdpy/dead.py", "function": "_tail_helper", "score": 2}` | function not present in reviewed complexity labels |
| python | complexity | radon | `{"file": "src/holdpy/clone_other.py", "function": "path_zeta", "score": 4}` | function not present in reviewed complexity labels |
| python | complexity | radon | `{"file": "src/holdpy/dynamic_cases.py", "function": "_lookup_target", "score": 1}` | function not present in reviewed complexity labels |
| python | complexity | radon | `{"file": "src/holdpy/dynamic_cases.py", "function": "dynamic_user", "score": 1}` | function not present in reviewed complexity labels |
| python | complexity | radon | `{"file": "src/holdpy/dynamic_cases.py", "function": "_Mod", "score": 1, "type": "class"}` | class/aggregate block is not a function identity |
| python | complexity | radon | `{"file": "src/holdpy/clones.py", "function": "path_alpha", "score": 4}` | function not present in reviewed complexity labels |
| python | complexity | radon | `{"file": "src/holdpy/clones.py", "function": "path_beta", "score": 4}` | function not present in reviewed complexity labels |
| python | complexity | radon | `{"file": "src/holdpy/clones.py", "function": "path_gamma", "score": 4}` | function not present in reviewed complexity labels |
| python | complexity | radon | `{"file": "src/holdpy/clones.py", "function": "path_changed_literal", "score": 4}` | function not present in reviewed complexity labels |
| python | complexity | radon | `{"file": "src/holdpy/clones.py", "function": "exact_left", "score": 4}` | function not present in reviewed complexity labels |
| python | complexity | radon | `{"file": "src/holdpy/clones.py", "function": "exact_right", "score": 4}` | function not present in reviewed complexity labels |
| python | complexity | radon | `{"file": "src/holdpy/clones.py", "function": "tight_left", "score": 2}` | function not present in reviewed complexity labels |
| python | complexity | radon | `{"file": "src/holdpy/clones.py", "function": "tight_right", "score": 2}` | function not present in reviewed complexity labels |
| python | complexity | radon | `{"file": "src/holdpy/dead.py", "function": "_tail_helper", "score": 2}` | function not present in reviewed complexity labels |
| python | complexity | radon | `{"file": "src/holdpy/dead.py", "function": "Counter", "score": 2, "type": "class"}` | class/aggregate block is not a function identity |
| python | complexity | radon | `{"file": "src/holdpy/dead.py", "function": "_rounds_up", "score": 1}` | function not present in reviewed complexity labels |
| python | complexity | radon | `{"file": "src/holdpy/dead.py", "function": "_used_in_public", "score": 1}` | function not present in reviewed complexity labels |
| python | complexity | radon | `{"file": "src/holdpy/dead.py", "function": "public_runner", "score": 1}` | function not present in reviewed complexity labels |
| python | complexity | radon | `{"file": "src/holdpy/dead.py", "function": "_helper_callback_target", "score": 1}` | function not present in reviewed complexity labels |
| python | complexity | radon | `{"file": "src/holdpy/dead.py", "function": "apply", "score": 1}` | function not present in reviewed complexity labels |
| python | complexity | radon | `{"file": "src/holdpy/dead.py", "function": "invoke_callback", "score": 1}` | function not present in reviewed complexity labels |
| python | complexity | radon | `{"file": "src/holdpy/dead.py", "function": "register", "score": 1}` | function not present in reviewed complexity labels |
| python | complexity | radon | `{"file": "src/holdpy/dead.py", "function": "_registered_callback", "score": 1}` | function not present in reviewed complexity labels |
| python | complexity | radon | `{"file": "src/holdpy/dead.py", "function": "_exported_public", "score": 1}` | function not present in reviewed complexity labels |
| python | complexity | radon | `{"file": "src/holdpy/dead.py", "function": "__init__", "score": 1}` | function not present in reviewed complexity labels |
| python | complexity | radon | `{"file": "src/holdpy/dead.py", "function": "__hidden", "score": 1}` | function not present in reviewed complexity labels |
| python | complexity | radon | `{"file": "src/holdpy/dead.py", "function": "unused_method", "score": 1}` | function not present in reviewed complexity labels |
| python | complexity | ruff | `{"file": "src/holdpy/clone_other.py", "function": "path_zeta", "score": 4}` | function not present in reviewed complexity labels |
| python | complexity | ruff | `{"file": "src/holdpy/clones.py", "function": "path_alpha", "score": 4}` | function not present in reviewed complexity labels |
| python | complexity | ruff | `{"file": "src/holdpy/clones.py", "function": "path_beta", "score": 4}` | function not present in reviewed complexity labels |
| python | complexity | ruff | `{"file": "src/holdpy/clones.py", "function": "path_gamma", "score": 4}` | function not present in reviewed complexity labels |
| python | complexity | ruff | `{"file": "src/holdpy/clones.py", "function": "path_changed_literal", "score": 4}` | function not present in reviewed complexity labels |
| python | complexity | ruff | `{"file": "src/holdpy/clones.py", "function": "exact_left", "score": 4}` | function not present in reviewed complexity labels |
| python | complexity | ruff | `{"file": "src/holdpy/clones.py", "function": "exact_right", "score": 4}` | function not present in reviewed complexity labels |
| python | complexity | ruff | `{"file": "src/holdpy/clones.py", "function": "tight_left", "score": 1}` | function not present in reviewed complexity labels |
| python | complexity | ruff | `{"file": "src/holdpy/clones.py", "function": "tight_right", "score": 1}` | function not present in reviewed complexity labels |
| python | complexity | ruff | `{"file": "src/holdpy/dead.py", "function": "_rounds_up", "score": 1}` | function not present in reviewed complexity labels |
| python | complexity | ruff | `{"file": "src/holdpy/dead.py", "function": "_used_in_public", "score": 1}` | function not present in reviewed complexity labels |
| python | complexity | ruff | `{"file": "src/holdpy/dead.py", "function": "public_runner", "score": 1}` | function not present in reviewed complexity labels |
| python | complexity | ruff | `{"file": "src/holdpy/dead.py", "function": "_helper_callback_target", "score": 1}` | function not present in reviewed complexity labels |
| python | complexity | ruff | `{"file": "src/holdpy/dead.py", "function": "apply", "score": 1}` | function not present in reviewed complexity labels |
| python | complexity | ruff | `{"file": "src/holdpy/dead.py", "function": "invoke_callback", "score": 1}` | function not present in reviewed complexity labels |
| python | complexity | ruff | `{"file": "src/holdpy/dead.py", "function": "register", "score": 1}` | function not present in reviewed complexity labels |
| python | complexity | ruff | `{"file": "src/holdpy/dead.py", "function": "_registered_callback", "score": 1}` | function not present in reviewed complexity labels |
| python | complexity | ruff | `{"file": "src/holdpy/dead.py", "function": "_tail_helper", "score": 2}` | function not present in reviewed complexity labels |
| python | complexity | ruff | `{"file": "src/holdpy/dead.py", "function": "_exported_public", "score": 1}` | function not present in reviewed complexity labels |
| python | complexity | ruff | `{"file": "src/holdpy/dead.py", "function": "__init__", "score": 1}` | function not present in reviewed complexity labels |
| python | complexity | ruff | `{"file": "src/holdpy/dead.py", "function": "__hidden", "score": 1}` | function not present in reviewed complexity labels |
| python | complexity | ruff | `{"file": "src/holdpy/dead.py", "function": "unused_method", "score": 1}` | function not present in reviewed complexity labels |
| python | complexity | ruff | `{"file": "src/holdpy/dynamic_cases.py", "function": "_lookup_target", "score": 1}` | function not present in reviewed complexity labels |
| python | complexity | ruff | `{"file": "src/holdpy/dynamic_cases.py", "function": "dynamic_user", "score": 1}` | function not present in reviewed complexity labels |
| python | dead_functions | vulture | `src/holdpy/dead.py::invoke_callback` | out of scope for the aligned internal-symbol dead-code definition |
| python | dead_functions | vulture | `src/holdpy/dead.py::public_runner` | out of scope for the aligned internal-symbol dead-code definition |
| python | dead_functions | vulture | `src/holdpy/dynamic_cases.py::dynamic_user` | out of scope for the aligned internal-symbol dead-code definition |
| python | clones | jscpd | `{"first": {"end_line": 61, "file": "src/holdpy/complexity.py", "function": "src/holdpy/complexity.py::boundary_over_limit", "start_line": 41}, "lines": 21, "second": {"end_line": 38, "file": "src/holdpy/complexity.py", "function": "src/holdpy/complexity.py::boundary_at_limit", "start_line": 18}}` | pair is outside the reviewed function-clone label set (fragment-level match) |
| python | clones | jscpd | `["src/holdpy/clone_other.py::path_zeta", "src/holdpy/clones.py::path_alpha"]` | Type-2 renamed-bound-name clone: comparable labels exclude it from jscpd's denominators because jscpd matches literal tokens and does not normalize identifiers |
| python | clones | jscpd | `["src/holdpy/clone_other.py::path_zeta", "src/holdpy/clones.py::path_beta"]` | Type-2 renamed-bound-name clone: comparable labels exclude it from jscpd's denominators because jscpd matches literal tokens and does not normalize identifiers |
| python | clones | jscpd | `["src/holdpy/clones.py::path_alpha", "src/holdpy/clones.py::path_beta"]` | Type-2 renamed-bound-name clone: comparable labels exclude it from jscpd's denominators because jscpd matches literal tokens and does not normalize identifiers |
| go | clones | jscpd | `{"first": {"end_line": 71, "file": "internal/hold/run.go", "function": "internal/hold/run.go::BoundaryOverLimit", "start_line": 42}, "lines": 30, "second": {"end_line": 39, "file": "internal/hold/run.go", "function": "internal/hold/run.go::BoundaryAtLimit", "start_line": 10}}` | pair is outside the reviewed function-clone label set (fragment-level match) |
| go | clones | jscpd | `["internal/hold/run.go::ClonedPathAlpha", "internal/hold/run.go::ClonedPathBeta"]` | Type-2 renamed-bound-name clone: comparable labels exclude it from jscpd's denominators because jscpd matches literal tokens and does not normalize identifiers |
| go | clones | jscpd | `["internal/hold/run.go::ClonedPathAlpha", "internal/hold/run.go::ClonedPathZeta"]` | Type-2 renamed-bound-name clone: comparable labels exclude it from jscpd's denominators because jscpd matches literal tokens and does not normalize identifiers |
| go | clones | jscpd | `["internal/hold/run.go::ClonedPathBeta", "internal/hold/run.go::ClonedPathZeta"]` | Type-2 renamed-bound-name clone: comparable labels exclude it from jscpd's denominators because jscpd matches literal tokens and does not normalize identifiers |
| java | clones | jscpd | `{"first": {"end_line": 9, "file": "src/main/java/hold/Main.java", "function": "src/main/java/hold/Main.java::main", "start_line": 8}, "lines": 2, "second": {"end_line": 8, "file": "src/main/java/hold/Main.java", "function": "src/main/java/hold/Main.java::main", "start_line": 7}}` | pair is outside the reviewed function-clone label set (fragment-level match) |
| java | clones | jscpd | `{"first": {"end_line": 10, "file": "src/main/java/hold/Main.java", "function": "src/main/java/hold/Main.java::main", "start_line": 9}, "lines": 2, "second": {"end_line": 8, "file": "src/main/java/hold/Main.java", "function": "src/main/java/hold/Main.java::main", "start_line": 7}}` | pair is outside the reviewed function-clone label set (fragment-level match) |
| java | clones | jscpd | `{"first": {"end_line": 47, "file": "src/main/java/hold/HoldoutComplexity.java", "function": "src/main/java/hold/HoldoutComplexity.java::boundaryOverLimit", "start_line": 36}, "lines": 12, "second": {"end_line": 33, "file": "src/main/java/hold/HoldoutComplexity.java", "function": "src/main/java/hold/` | pair is outside the reviewed function-clone label set (fragment-level match) |
| java | clones | jscpd | `["src/main/java/hold/HoldoutClones.java::pathAlpha", "src/main/java/hold/HoldoutClones.java::pathBeta"]` | Type-2 renamed-bound-name clone: comparable labels exclude it from jscpd's denominators because jscpd matches literal tokens and does not normalize identifiers |
| java | clones | jscpd | `["src/main/java/hold/HoldoutClones.java::pathAlpha", "src/main/java/hold/HoldoutClonesOther.java::pathZeta"]` | Type-2 renamed-bound-name clone: comparable labels exclude it from jscpd's denominators because jscpd matches literal tokens and does not normalize identifiers |
| java | clones | jscpd | `["src/main/java/hold/HoldoutClones.java::pathBeta", "src/main/java/hold/HoldoutClonesOther.java::pathZeta"]` | Type-2 renamed-bound-name clone: comparable labels exclude it from jscpd's denominators because jscpd matches literal tokens and does not normalize identifiers |
| javascript | dead_files | vibelint | `src/clone-other.ts` | prediction not present in reviewed labels / out of scope |
| javascript | dead_files | knip | `src/clone-other.ts` | file not present in reviewed dead-file labels |
| javascript | clones | jscpd | `{"first": {"end_line": 44, "file": "src/complexity.ts", "function": "src/complexity.ts::boundaryOverLimit", "start_line": 33}, "lines": 12, "second": {"end_line": 30, "file": "src/complexity.ts", "function": "src/complexity.ts::boundaryAtLimit", "start_line": 19}}` | pair is outside the reviewed function-clone label set (fragment-level match) |
| javascript | clones | jscpd | `["src/clone-other.ts::pathZeta", "src/clones.ts::pathAlpha"]` | Type-2 renamed-bound-name clone: comparable labels exclude it from jscpd's denominators because jscpd matches literal tokens and does not normalize identifiers |
| javascript | clones | jscpd | `["src/clone-other.ts::pathZeta", "src/clones.ts::pathBeta"]` | Type-2 renamed-bound-name clone: comparable labels exclude it from jscpd's denominators because jscpd matches literal tokens and does not normalize identifiers |
| javascript | clones | jscpd | `["src/clones.ts::pathAlpha", "src/clones.ts::pathBeta"]` | Type-2 renamed-bound-name clone: comparable labels exclude it from jscpd's denominators because jscpd matches literal tokens and does not normalize identifiers |
