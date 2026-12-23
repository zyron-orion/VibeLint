# Accuracy audit for the 0.2.0 candidate

> For VibeLint 0.4.0, see [ACCURACY_REPORT.md](../ACCURACY_REPORT.md). It records 0.4.0 prediction parity with the frozen 0.3.0 results on these labelled fixtures, archive/folder finding parity, and constructed accuracy tests for monorepo scoping, generated modes, embedded scripts, structural formats, encodings, AI scope and cache behavior.

The two fixture sets are small developer checks. The labels belong to the supplied project. They are not independent evidence of accuracy on production repositories. Scans use a threshold strictly above 10 for complexity and at least 20 tokens for clones.

- [Corpus results](../bench/accuracy/results/corpus/tables.md)
- [Repaired evaluation set](../bench/accuracy/results/holdout/tables.md)
- [Original Python entry point](../bench/accuracy/results/original-python/entry.py.txt) and [unmodified-input rerun](../bench/accuracy/results/original-python/tables.md)

Each full results directory includes commands, actual tool versions, raw responses, normalized identities, and metrics. The original-input rerun used the revised analyzer. The original uploaded tables are superseded, including a failed Staticcheck run that reported compiler errors. Do not compare that failure to a successful scan.

## Interpreting the results

The supplied Go caller already passed the slice and scale arguments. The saved output came from an older version of that caller. The benchmark now builds the reviewed Go fixtures before scoring and rejects failed tool runs. Staticcheck 2026.2.2 and VibeLint both identified the three labeled unused functions or methods in the second set. Staticcheck also reported a type, outside this comparison.

The supplied Python entry point imported and called two functions labeled unused, called a private name-mangled method from outside its class, and passed invalid arguments to several helpers. On this input VibeLint identified one of the three labeled unused functions. The revised fixture corrects the caller while keeping the labels intact. VibeLint then identified three of three and Vulture identified two. This is a fixture correction, not an improvement on an unseen test set. Java PMD and VibeLint each identified both labeled unused methods.

Count one prediction per labeled symbol, file or unordered clone pair. Unlabeled predictions are reported separately. Precision is TP / (TP + FP) and recall is TP / (TP + FN). Undefined values are N/A. Read denominators before comparing scores. Literal jscpd comparisons exclude renamed pairs. Knip is compared on unused files only. A complexity threshold match can hide a difference in the actual score.

## Real package spot checks

On Radon 6.0.1 sources, VibeLint and Radon both flagged RawHarvester.to_terminal (12), iter_filenames (11) and raw.analyze (12 vs 15). Both placed analyze above the threshold despite counting branches differently. On gocyclo v0.6.0 sources neither gocyclo nor VibeLint flagged complexity above 10. These are agreement checks without ground-truth labels.

## Reproduce

Only run the benchmark on reviewed fixtures. The separate development harness runs external tools and builds the Go fixture. The VibeLint executable does not need these tools. Use Python 3.12, Java 21, Node 24 and the versions in bench/accuracy/tools.lock.json. Set WORK to a separate directory containing venv, npm/node_modules, gopath/bin/gocyclo, tools/go/go/bin/go, tools/staticcheck/staticcheck/staticcheck and tools/pmd/pmd-bin-7.9.0/bin/pmd. Install the Python tools inside venv and the pinned npm packages in npm. The harness selects Windows executable suffixes automatically.

```sh
cargo build --locked
for set in corpus holdout; do
  python bench/accuracy/run_bench.py --dataset "$set" --work-dir "$WORK" --vibelint target/debug/vibelint --results-dir "$WORK/reproduced/$set"
done
```

Use a fresh output directory. To reproduce the diagnostic run, copy the preserved entry.py.txt over holdout/python/src/holdpy/__main__.py in a disposable copy before running the holdout command.
