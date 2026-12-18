## Metric tables

### python

| Rule | Tool | TP | FP | FN | TN | Positives | Negatives | Precision | Recall | F1 | Predictions | Coverage |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| complexity | vibelint | 1 | 0 | 0 | 36 | 1 | 36 | 1.000 | 1.000 | 1.000 | 1 | 7/7 (100%) |
| complexity | radon | 1 | 0 | 0 | 36 | 1 | 36 | 1.000 | 1.000 | 1.000 | 1 | 5/7 (71%) |
| complexity | ruff | 1 | 0 | 0 | 36 | 1 | 36 | 1.000 | 1.000 | 1.000 | 1 | N/A |
| clones | vibelint | 5 | 0 | 0 | 50 | 5 | 50 | 1.000 | 1.000 | 1.000 | 5 | 7/7 (100%) |
| clones | jscpd | 1 | 2 | 0 | 48 | 1 | 50 | 0.333 | 1.000 | 0.500 | 3 | 7/7 (100%) |
| dead_functions | vibelint | 3 | 0 | 0 | 5 | 3 | 5 | 1.000 | 1.000 | 1.000 | 3 | 7/7 (100%) |
| dead_functions | vulture | 2 | 2 | 1 | 3 | 3 | 5 | 0.500 | 0.667 | 0.571 | 5 | N/A |

### go

| Rule | Tool | TP | FP | FN | TN | Positives | Negatives | Precision | Recall | F1 | Predictions | Coverage |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| complexity | vibelint | 1 | 0 | 0 | 34 | 1 | 34 | 1.000 | 1.000 | 1.000 | 1 | 6/6 (100%) |
| complexity | gocyclo | 1 | 0 | 0 | 34 | 1 | 34 | 1.000 | 1.000 | 1.000 | 1 | 6/6 (100%) |
| clones | vibelint | 5 | 0 | 0 | 50 | 5 | 50 | 1.000 | 1.000 | 1.000 | 5 | 6/6 (100%) |
| clones | jscpd | 1 | 2 | 0 | 48 | 1 | 50 | 0.333 | 1.000 | 0.500 | 3 | 6/6 (100%) |
| dead_functions | vibelint | 3 | 0 | 0 | 7 | 3 | 7 | 1.000 | 1.000 | 1.000 | 3 | 6/6 (100%) |
| dead_functions | staticcheck | 3 | 0 | 0 | 7 | 3 | 7 | 1.000 | 1.000 | 1.000 | 3 | N/A |

### java

| Rule | Tool | TP | FP | FN | TN | Positives | Negatives | Precision | Recall | F1 | Predictions | Coverage |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| complexity | vibelint | 1 | 0 | 0 | 32 | 1 | 32 | 1.000 | 1.000 | 1.000 | 1 | 5/5 (100%) |
| complexity | pmd | 1 | 0 | 0 | 32 | 1 | 32 | 1.000 | 1.000 | 1.000 | 1 | 5/5 (100%) |
| clones | vibelint | 5 | 0 | 0 | 50 | 5 | 50 | 1.000 | 1.000 | 1.000 | 5 | 5/5 (100%) |
| clones | jscpd | 1 | 2 | 0 | 48 | 1 | 50 | 0.333 | 1.000 | 0.500 | 3 | 5/5 (100%) |
| dead_functions | vibelint | 2 | 0 | 0 | 2 | 2 | 2 | 1.000 | 1.000 | 1.000 | 2 | 5/5 (100%) |
| dead_functions | pmd | 2 | 0 | 0 | 2 | 2 | 2 | 1.000 | 1.000 | 1.000 | 2 | 5/5 (100%) |

### javascript

| Rule | Tool | TP | FP | FN | TN | Positives | Negatives | Precision | Recall | F1 | Predictions | Coverage |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| complexity | vibelint | 1 | 0 | 0 | 27 | 1 | 27 | 1.000 | 1.000 | 1.000 | 1 | 7/7 (100%) |
| complexity | eslint | 1 | 0 | 0 | 27 | 1 | 27 | 1.000 | 1.000 | 1.000 | 1 | 7/7 (100%) |
| clones | vibelint | 5 | 0 | 0 | 50 | 5 | 50 | 1.000 | 1.000 | 1.000 | 5 | 7/7 (100%) |
| clones | jscpd | 1 | 2 | 0 | 48 | 1 | 50 | 0.333 | 1.000 | 0.500 | 3 | 7/7 (100%) |
| dead_functions | vibelint | 2 | 0 | 0 | 4 | 2 | 4 | 1.000 | 1.000 | 1.000 | 2 | 7/7 (100%) |
| dead_files | vibelint | 2 | 0 | 0 | 0 | 2 | 0 | 1.000 | 1.000 | 1.000 | 2 | 7/7 (100%) |
| dead_files | knip | 2 | 0 | 0 | 0 | 2 | 0 | 1.000 | 1.000 | 1.000 | 2 | N/A |

## Raw per-function complexity counts

Raw counts are shown for the reviewed complexity-case functions. A dash means the tool did not emit that function in its raw run (VibeLint raw run uses `max_complexity = 1`, so complexity 1 functions are omitted; the anonymous-class `apply` method is not extracted by VibeLint).

### python raw counts

| Function | Over 10? | vibelint | radon | ruff | Note |
|---|---|---:|---:|---:|---|
| `simple_bool` | no | 3 | 3 | 1 | boolean operators (and/or); Radon counts them, Ruff does not |
| `cond_ternary` | no | 2 | 2 | 1 | conditional expression; Radon counts it, Ruff does not |
| `loop_points` | no | 4 | 4 | 4 | for/while/if |
| `except_handlers` | no | 3 | 3 | 3 | two except handlers |
| `match_cases` | no | 3 | 3 | 3 | two non-wildcard case clauses |
| `outer_with_nested` | no | 2 | 2 | 2 | outer function only |
| `inner_branch` | no | 3 | 3 | 3 | loop plus branch |
| `comprehension_filter` | no | 2 | 3 | 1 | comprehension for/if; Radon counts the if, Ruff counts neither, VibeLint counts the for |
| `with_assert_for` | no | 2 | 3 | 2 | with/assert/for; with and assert are not decision points in most definitions |
| `lambda_factory` | no | — | 2 | 1 | lambda with ternary is not a separate function |
| `at_limit` | no | 10 | 10 | 10 | 9 if statements => 10, boundary is not reported |
| `over_limit` | yes | 11 | 11 | 11 | 10 if statements => 11, reported |

### go raw counts

| Function | Over 10? | vibelint | gocyclo | Note |
|---|---|---:|---:|---|
| `SimpleBool` | no | 3 | 3 | &&/|| counted |
| `SwitchCommand` | no | 3 | 3 | two expression cases, default excluded |
| `TypeSwitchValue` | no | 3 | 3 | two type cases |
| `SelectChannel` | no | 3 | 3 | two communication cases |
| `LoopsRange` | no | 4 | 4 | classic for, range for, if |
| `ClosureOuter` | no | 2 | 3 | nested function literal excluded; gocyclo counts it |
| `DeferClosure` | no | 2 | 2 | defer is not a decision point |
| `AndOrChain` | no | 4 | 4 | three &&/|| operators |
| `NestedSwitch` | no | 3 | 3 | switch case plus nested if |
| `AtLimit` | no | 10 | 10 | 9 if statements => 10, boundary is not reported |
| `OverLimit` | yes | 11 | 11 | 10 if statements => 11, reported |

### java raw counts

| Function | Over 10? | vibelint | pmd | Note |
|---|---|---:|---:|---|
| `oneIf` | no | 2 | 2 |  |
| `switchCases` | no | 4 | 4 | two non-default labels |
| `switchNestedIf` | no | 3 | 3 | switch label plus nested if |
| `switchArrow` | no | 4 | 5 | if plus arrow cases; PMD counts constants in multi-constant label separately |
| `switchExprAssign` | no | 3 | 3 | switch label plus ternary |
| `loops` | no | 5 | 5 | for, enhanced for, while, do |
| `boolOps` | no | 3 | 1 | PMD does not count &&/||; VibeLint does |
| `ternary` | no | 2 | 2 |  |
| `tryCatch` | no | 3 | 3 | two catch clauses |
| `lambdaInside` | no | 2 | 2 | lambda body excluded |
| `anonymousClass` | no | 2 | 2 | anonymous class method body excluded from outer method |
| `apply` | no | — | 2 | method of anonymous class; PMD reports it separately, VibeLint does not extract anonymous class methods |
| `nestedSwitch` | no | 3 | 3 | nested switch labels |
| `atLimit` | no | 10 | 10 | 9 if statements => 10, boundary is not reported |
| `overLimit` | yes | 11 | 11 | 10 if statements => 11, reported |

### javascript raw counts

| Function | Over 10? | vibelint | eslint | Note |
|---|---|---:|---:|---|
| `simpleBool` | no | 3 | 3 | &&/|| |
| `condTernary` | no | 2 | 2 | ternary |
| `switchCases` | no | 3 | 3 | two non-default cases |
| `loopPoints` | no | 5 | 5 | for, for-of, while, do-while |
| `tryCatchPoints` | no | 3 | 3 | if plus catch |
| `nestedHelperOuter` | no | 2 | 2 | nested function body excluded |
| `nestedHelper` | no | 2 | 2 | nested function body |
| `atLimit` | no | 10 | 10 | 9 if statements => 10, boundary is not reported |
| `overLimit` | yes | 11 | 11 | 10 if statements => 11, reported |

## Non-comparable cases recorded

| Language | Family | Tool | Item | Reason |
|---|---|---|---|---|
| python | complexity | radon | `{"file": "src/benchpy/dead.py", "function": "Worker", "score": 2, "type": "class"}` | class/aggregate block is not a function identity |
| python | dead_functions | vulture | `src/benchpy/dead.py::public_method` | out of scope for the aligned internal-symbol dead-code definition |
| python | clones | jscpd | `{"first": {"end_line": 117, "file": "src/benchpy/complexity.py", "function": "src/benchpy/complexity.py::over_limit", "start_line": 97}, "lines": 21, "second": {"end_line": 94, "file": "src/benchpy/complexity.py", "function": "src/benchpy/complexity.py::at_limit", "start_line": 74}}` | pair is outside the reviewed function-clone label set (fragment-level match) |
| python | clones | jscpd | `["src/benchpy/clone_other.py::clone_zeta", "src/benchpy/clones.py::clone_alpha"]` | Type-2 renamed-bound-name clone: comparable labels exclude it from jscpd's denominators because jscpd matches literal tokens and does not normalize identifiers |
| python | clones | jscpd | `["src/benchpy/clone_other.py::clone_zeta", "src/benchpy/clones.py::clone_beta"]` | Type-2 renamed-bound-name clone: comparable labels exclude it from jscpd's denominators because jscpd matches literal tokens and does not normalize identifiers |
| python | clones | jscpd | `["src/benchpy/clones.py::clone_alpha", "src/benchpy/clones.py::clone_beta"]` | Type-2 renamed-bound-name clone: comparable labels exclude it from jscpd's denominators because jscpd matches literal tokens and does not normalize identifiers |
| python | clones | jscpd | `["src/benchpy/clones.py::clone_delta", "src/benchpy/clones.py::clone_epsilon"]` | Type-2 renamed-bound-name clone: comparable labels exclude it from jscpd's denominators because jscpd matches literal tokens and does not normalize identifiers |
| go | clones | jscpd | `{"first": {"end_line": 152, "file": "internal/bench/complexity.go", "function": "internal/bench/complexity.go::OverLimit", "start_line": 123}, "lines": 30, "second": {"end_line": 120, "file": "internal/bench/complexity.go", "function": "internal/bench/complexity.go::AtLimit", "start_line": 91}}` | pair is outside the reviewed function-clone label set (fragment-level match) |
| go | clones | jscpd | `["internal/bench/clone_other.go::CloneZeta", "internal/bench/clones.go::CloneAlpha"]` | Type-2 renamed-bound-name clone: comparable labels exclude it from jscpd's denominators because jscpd matches literal tokens and does not normalize identifiers |
| go | clones | jscpd | `["internal/bench/clone_other.go::CloneZeta", "internal/bench/clones.go::CloneBeta"]` | Type-2 renamed-bound-name clone: comparable labels exclude it from jscpd's denominators because jscpd matches literal tokens and does not normalize identifiers |
| go | clones | jscpd | `["internal/bench/clones.go::CloneAlpha", "internal/bench/clones.go::CloneBeta"]` | Type-2 renamed-bound-name clone: comparable labels exclude it from jscpd's denominators because jscpd matches literal tokens and does not normalize identifiers |
| go | clones | jscpd | `["internal/bench/clones.go::CloneDelta", "internal/bench/clones.go::CloneEpsilon"]` | Type-2 renamed-bound-name clone: comparable labels exclude it from jscpd's denominators because jscpd matches literal tokens and does not normalize identifiers |
| java | clones | jscpd | `{"first": {"end_line": 123, "file": "src/main/java/bench/Complexity.java", "function": "src/main/java/bench/Complexity.java::apply", "start_line": 116}, "lines": 8, "second": {"end_line": 107, "file": "src/main/java/bench/Complexity.java", "function": "src/main/java/bench/Complexity.java::lambdaInsi` | pair is outside the reviewed function-clone label set (fragment-level match) |
| java | clones | jscpd | `{"first": {"end_line": 162, "file": "src/main/java/bench/Complexity.java", "function": "src/main/java/bench/Complexity.java::overLimit", "start_line": 151}, "lines": 12, "second": {"end_line": 148, "file": "src/main/java/bench/Complexity.java", "function": "src/main/java/bench/Complexity.java::atLim` | pair is outside the reviewed function-clone label set (fragment-level match) |
| java | clones | jscpd | `["src/main/java/bench/CloneOther.java::cloneZeta", "src/main/java/bench/Clones.java::cloneAlpha"]` | Type-2 renamed-bound-name clone: comparable labels exclude it from jscpd's denominators because jscpd matches literal tokens and does not normalize identifiers |
| java | clones | jscpd | `["src/main/java/bench/CloneOther.java::cloneZeta", "src/main/java/bench/Clones.java::cloneBeta"]` | Type-2 renamed-bound-name clone: comparable labels exclude it from jscpd's denominators because jscpd matches literal tokens and does not normalize identifiers |
| java | clones | jscpd | `["src/main/java/bench/Clones.java::cloneAlpha", "src/main/java/bench/Clones.java::cloneBeta"]` | Type-2 renamed-bound-name clone: comparable labels exclude it from jscpd's denominators because jscpd matches literal tokens and does not normalize identifiers |
| java | clones | jscpd | `["src/main/java/bench/Clones.java::cloneDelta", "src/main/java/bench/Clones.java::cloneEpsilon"]` | Type-2 renamed-bound-name clone: comparable labels exclude it from jscpd's denominators because jscpd matches literal tokens and does not normalize identifiers |
| javascript | clones | jscpd | `{"first": {"end_line": 87, "file": "src/complexity.ts", "function": "src/complexity.ts::overLimit", "start_line": 76}, "lines": 12, "second": {"end_line": 73, "file": "src/complexity.ts", "function": "src/complexity.ts::atLimit", "start_line": 62}}` | pair is outside the reviewed function-clone label set (fragment-level match) |
| javascript | clones | jscpd | `["src/clone-other.ts::cloneZeta", "src/clones.ts::cloneAlpha"]` | Type-2 renamed-bound-name clone: comparable labels exclude it from jscpd's denominators because jscpd matches literal tokens and does not normalize identifiers |
| javascript | clones | jscpd | `["src/clone-other.ts::cloneZeta", "src/clones.ts::cloneBeta"]` | Type-2 renamed-bound-name clone: comparable labels exclude it from jscpd's denominators because jscpd matches literal tokens and does not normalize identifiers |
| javascript | clones | jscpd | `["src/clones.ts::cloneAlpha", "src/clones.ts::cloneBeta"]` | Type-2 renamed-bound-name clone: comparable labels exclude it from jscpd's denominators because jscpd matches literal tokens and does not normalize identifiers |
| javascript | clones | jscpd | `["src/clones.ts::cloneDelta", "src/clones.ts::cloneEpsilon"]` | Type-2 renamed-bound-name clone: comparable labels exclude it from jscpd's denominators because jscpd matches literal tokens and does not normalize identifiers |
