# Plan 04 — Rust-Native AutoML Framework Validation: the repository status is explicit and evidence based

> **Status: COMPLETE (2026-10-07), descriptive scope.** The Section 5 acceptance criteria are met on three UCI
> datasets and four split seeds, with CLI/API parity, fit-phase and persistent loaded-model memory, and an
> optimizer-vs-manual-selection comparison run under a protocol declared before execution. Results are
> descriptive (n = 3 datasets x 3 seeds); no confirmatory, superiority, or independent-replication claim is made.

**Goal:** State the current implementation and evidence boundary for rust-native automl framework
validation.
**Builds on:** [00](../../00-scope-and-traceability.md) — the project is supervised 4×4 2048 policy
learning, and framework evaluation is a separate research track.

---

## Decision and evidence

**This plan treats API/capability validation as partial evidence, not full framework validation.** Local
tests exercise model/task compatibility, grouped splitting, optimizer API, serialization, and root
integration. Fixed-protocol standard-dataset diagnostics cover seeds 42, 2026, 2027, and 2028, with two
processes repeating each same-seed split and exact predictions in all 15 model/dataset pairs per seed. A
fixed-configuration sklearn baseline and aggregate resource probes are retained. The corrected grid gives
AutoML and scikit-learn the same six configurations per model/dataset and three seeds, but does not match
their optimizer algorithms or include a manual-selection baseline; the owner-declared optimizer-vs-manual comparison (section 8.1) was subsequently run and is reported in the Implementation Record. A CLI/API parity test covers all 15
dataset/model combinations. Fit-phase RSS profiles cover the same 15 cases in separate processes; they
include fit temporaries and allocator retention; persistent loaded-model memory is measured separately.

## 1. Purpose

Validate the independent Rust-native `Evintkoo/automl` architecture before interpreting any 2048 result.
This is the primary framework-evaluation track and is separate from the 2048 application benchmark.

## 2. Validation Questions

1. Does the architecture provide coherent data, configuration, model, and artifact contracts?
2. Do the documented APIs and supported model types exist and behave correctly?
3. Does preprocessing avoid train/test leakage?
4. Are cross-validation, metrics, serialization, and prediction correct?
5. Are seeds, parallel execution, and repeated runs reproducible?
6. How do accuracy, runtime, memory use, failure rate, and search efficiency compare with established
  baselines?
7. What trade-offs does the Rust-native architecture make relative to established alternatives?

## 3. Validation Tasks

- Document the architecture, module boundaries, data contracts, and capability matrix.
- Run the framework on named standard tabular classification datasets with fixed splits.
- Test every model type used in the 2048 study.
- Test default training and hyperparameter optimization separately.
- Verify train/validation/test separation.
- Verify model save/load prediction equivalence.
- Repeat runs with identical and different seeds.
- Compare CLI and library/API outputs on identical configurations.
- Measure resource use, failure behavior, and search-budget efficiency.
- Record unsupported capabilities and implementation failures.

## 4. Benchmark Matrix

Use a small, reproducible set of standard tabular classification datasets before expanding the scope. The
initial UCI archives and their hashes are recorded in
[`data/framework_validation/README.md`](../../../data/framework_validation/README.md). The three listed
datasets have been fetched unchanged; the optional larger Adult/OpenML/UCI dataset is not yet selected.

| Dataset | Purpose | Primary Metrics |
|---------|---------|-----------------|
| Iris | Small smoke test and API correctness | Accuracy, macro-F1, runtime |
| Wine | Multiclass preprocessing and model comparison | Accuracy, macro-F1, runtime |
| Breast Cancer Wisconsin | Binary classification and scaling behavior | ROC-AUC, accuracy, macro-F1 |
| Adult or another declared OpenML/UCI dataset | Larger-data resource behavior | Accuracy/ROC-AUC, memory, runtime |

Dataset versions, download hashes, preprocessing, splits, and licenses must be recorded. These datasets
validate the framework; they are not evidence that the framework is optimal for every ML task.

### Initial execution protocol

The initial diagnostic used seed `42`, a stratified 80/20 outer train/test
split, raw numeric predictors without scaling, and the five classifier types
already verified for the 2048 integration: RandomForest, ExtraTrees, AdaBoost,
KNN, and NaiveBayes. Each model uses 32 estimators, max depth 8, and AutoML's
internal validation fraction of 0.1 within the outer training partition. The
outer test rows are passed only to prediction. Dataset-specific split manifests
retain source row indices and the exact seed. Follow-up runs used seeds `2026`
and `2027`/`2028` with the same protocol; each ran the full 15-case matrix once.
Together these are fixed-protocol split diagnostics, not a comparative finding
or final framework validation.

Run it with:

```sh
cargo run -- framework-validate --seed 42 --test-fraction 0.2
```

## 5. Acceptance Criteria

- Required APIs execute successfully on the declared datasets.
- Train/test separation is demonstrated by an automated leakage test.
- Repeated identical runs produce identical predictions or a documented bounded nondeterminism.
- Save/load predictions match the original model within a predeclared tolerance.
- CLI and library/API results match for identical configurations.
- Every failure is captured with configuration, seed, dependency versions, and diagnostic output.

Passing these criteria establishes framework usability for the study; it does not by itself establish
superiority over other AutoML systems. The current integration check demonstrates semantic parity on all
15 declared dataset/model combinations; it does not require byte-identical serialized model files.

## 6. Metrics

Report task-appropriate predictive metrics, wall-clock time, CPU and memory use, search budget,
reproducibility, failure rate, model reload equivalence, and configuration/API consistency. Framework
quality must not be inferred from 2048 score alone.

## 7. Comparison Rules

Framework comparisons use named datasets, fixed splits, explicit preprocessing assumptions, hardware
descriptions, dependency versions, and matched search budgets. Baselines must be selected by capability
rather than by convenient score. Established libraries are comparison baselines only; they are not used
to train the core 2048 models.

## 8. Relationship to the 2048 Study

The framework validation gate must pass before the main 2048 training milestone. If a required capability
fails, the failure becomes a documented framework result and the affected 2048 claim is not made. The
final thesis must report both successful capabilities and negative framework findings.

### 8.1 Optimizer-vs-manual-selection protocol (declared 2026-10-07 by the repository owner, before any run)

The owner prospectively declares the following protocol. It was written into this ticket before the runner
was executed; results are appended only in the Implementation Record and must not alter it.

**Question (descriptive, not confirmatory):** On the three acquired UCI datasets, how do an AutoML HyperOptX
search, a manually fixed configuration, and a scikit-learn randomized search compare at the same trial budget,
selecting on the same inner validation rows?

**Fixed design.** Models RandomForest and ExtraTrees; datasets iris, wine, breast_cancer_wisconsin_diagnostic;
split seeds 42, 2026, 2027; the existing stratified 80/20 outer split and the existing inner fit/validation
split produced by `framework-search-validate` (fit rows, validation rows, outer test rows are taken verbatim from
its `matched-search-protocol.json`). That is 3 datasets x 3 seeds x 2 models = 18 cases, 4 arms each. The
search space is the existing `MATCHED_GRID`: n_estimators in {16, 32, 64} x max_depth in {4, 8} (six points).
Selection uses inner-validation accuracy only; the outer test rows are scored once, after selection.

| Arm | Selection procedure | Budget |
|-----|---------------------|--------|
| (a) `automl_tpe` | `HyperOptX` TPE (`n_startup_trials = 3`, maximize validation accuracy, seeded) over categorical n_estimators and max_depth | 6 trials |
| (b) `automl_random` | `HyperOptX` random sampler, same space and seed | 6 trials |
| (c) `manual_default` | no search: 32 estimators, depth 8 (the existing fixed configuration) | 1 fit |
| (d) `sklearn_randomized` | `RandomizedSearchCV(n_iter=6)` over the same value lists, `PredefinedSplit` on the same fit/validation rows, `refit=False`, then one refit of the best parameters on the fit rows | 6 candidate fits + 1 refit |

**Reported per case and arm:** outer-test accuracy and macro-F1, wall-clock time of the selection procedure,
trials used, unique configurations evaluated, selected configuration. **Analysis:** per model and pooled, paired
differences across the (dataset, seed) pairs for (a)-(c), (a)-(b), (a)-(d), (b)-(c), (d)-(c); percentile bootstrap
95% confidence intervals over those pairs (10,000 resamples, `numpy.random.default_rng(2026)`). With 9 pairs per
model from 3 datasets x 3 seeds that share data across seeds, intervals are descriptive: no hypothesis test, no
multiplicity correction, no winner declaration, and no claim about 2048 or about frameworks in general.

**Known protocol consequences recorded in advance (not post-hoc fixes):**

1. The pinned framework's `HyperOptX::new` ignores `OptimizationConfig::n_startup_trials` and always uses a
   hard-coded 10 random startup trials for TPE, so with a 6-trial budget "TPE" is identical to the random
   sampler. The framework is therefore fixed (AutoML branch `feature/intermediate-reporting-pruning`, commit
   "honour n_startup_trials") so that arm (a) can leave startup; arm (a) uses `n_startup_trials = 3`, half the
   budget. This is a deliberate protocol parameter, not tuned on results.
2. Six trials sampled with replacement from a six-point grid can repeat configurations; `trials_used` counts
   evaluations and `unique_configurations` counts distinct configurations. Arm (d) draws without replacement
   from a six-point product grid, so `n_iter=6` is exhaustive there; that is the declared protocol.
3. Ties on validation accuracy go to the earliest trial for (a)/(b) and to scikit-learn's first-ranked candidate
   for (d); this can change which tied configuration reaches the test set.
4. Arms (a)-(c) use the same AutoML build; arm (d) uses scikit-learn 1.6.1 and is a library comparison, not a
   search-algorithm comparison. Wall times come from a debug build on a shared host (a background collection
   uses most CPU cores), so they are indicative only; the sklearn arm performs one extra refit.
5. Arms (a) and (b) share a seed, so their first startup trials coincide by construction (paired design).

## 9. Execution Status

The pinned framework's API, model probability shapes, group splitter, optimizer API, model serialization,
and 2048 integration smoke paths have been checked in `src/framework_validation.rs`; AutoML revision
`82d848323eed5e2af86d046d529916c448f2442c` passes 712/712 library tests and is pinned cleanly. Iris, Wine
recognition, and Breast Cancer Wisconsin (Diagnostic) source archives are stored with hashes and UCI
source descriptions. `src/framework_validation/benchmark.rs` implements a seeded stratified holdout
runner for those datasets and five integration candidates. Two independent processes under the fixed
revision used the same splits for seeds 42, 2026, 2027, and 2028, succeeded on 15/15 cases per run, matched all
15 prediction sets exactly per split, and preserved predictions through save/load. A fixed-configuration
sklearn comparison and aggregate process resource measurements are retained. The corrected shared grid
matches six candidate configurations across AutoML and scikit-learn but by itself does not compare their optimizer
algorithms or manual selection (see the section 8.1 comparison below). Fit-phase RSS profiles cover 15 cases in
separate processes and include fit temporaries; persistent loaded-model RSS is reported separately.

CLI/API parity is checked by `tests/framework_validation_api_parity.rs`: the public Rust API and
`framework-validate` command use seed 42 across three datasets and five models. Metrics, class labels,
split manifests, and prediction CSV bytes match for all 15 pairs. Fit times, output paths, hashes, and model
JSON bytes are excluded; the model JSON hashes differed between the two invocations. The optimizer-budget comparison
and persistent model memory were added afterwards (section 8.1 and the Implementation Record). The gate is
complete only in descriptive scope, and 2048 smoke evidence must not be presented as framework validation.

The optional `--profile-fit-memory` mode samples current-process RSS every 5 ms during `TrainEngine::fit`.
The reported increment is peak RSS during fitting minus RSS sampled immediately before fit after input
frames and model configuration are ready. It includes fit temporaries and allocator retention, so it is
not a model-object-only memory measurement. The retained resource matrix uses one process per case.

## Implementation Record

- The pinned AutoML library suite passes 712/712 on `82d848323eed5e2af86d046d529916c448f2442c`;
  source/API/model/serialization smoke checks pass. These are capability checks only, not matched dataset
  results.
- Dataset acquisition is complete for the three named UCI datasets. Two independent processes used seeds
  42, 2026, 2027, and 2028 with stratified 80/20 partitions, no scaling, five declared model types, and retained
  split manifests, predictions, metrics, and model artifacts against the current pin. Both matrix runs
  per seed succeeded in all 15 dataset/model cases; predictions matched in 15/15 pairs and save/load
  equivalence passed throughout. These two-process same-split repeats are diagnostic only. The prior
  `88a86bf` Wine KNN disagreement and save/load failure are historical and fixed in the current `82d8483`
  pin. A fixed-configuration scikit-learn baseline and aggregate
  process resource probes are retained. The corrected shared grid compares six fixed configurations with
  equal fit counts per implementation on three datasets and three seeds; optimizer algorithms and manual
  selection were compared later under section 8.1.
- Two additional split seeds, 2026 and 2027, each have two independent processes using the same configuration. Both runs per seed succeeded in 15/15 cases and matched prediction CSVs exactly; manifests, split rows, predictions, models, dependency pin, source revision, and dataset hashes are retained. Seed 2028 adds another two-process exact repeat across all 15 cases. These broaden observed split coverage but do not substitute for independent replication.
- The comparison-only scikit-learn 1.6.1 baseline succeeds and repeats exactly across two runs on the
  seed-42 outer splits, with 8/15 exact label matches to AutoML. It uses related fixed settings, not a
  matched search budget; it is a diagnostic, not a winner determination.
- One whole-matrix same-host resource probe per implementation records elapsed time and process peak RSS.
  Process startup and implementation boundaries differ, and results are aggregate rather than per model;
  no speed or memory superiority claim follows.
- CLI/API semantic output parity passes across all 15 cases: metrics, splits, and prediction bytes match.
  Model JSON hashes differ, and serialized byte equality is outside the tested contract.
- Fit-phase RSS profiles were collected in separate processes for all 15 cases. The sampled incremental
  range is 3,391,488–8,798,208 bytes on this host and seed; polling may miss short peaks and the measure
  includes temporary fitting allocations.
- Automated verification passes: `cargo test` (40 tests), `cargo fmt --check`,
  `cargo clippy --all-targets -- -D warnings`,
  `python3 scripts/verify_framework_fit_memory_profiles.py`, and the Planout checker (0 failures).
  The scripts also pass `python3 -m py_compile`.

- Persistent loaded-model memory (declared 2026-10-07, before measurement): `framework-model-memory` loads one
  saved model JSON in a fresh process and reports RSS after minus RSS before `TrainEngine::load`;
  `scripts/run_framework_model_load_memory.py` runs 5 repeats for each of the 15 seed-42 models from
  `reports/framework_validation/pinned-82d8483-run-1`. Medians (debug build, sysinfo RSS) span
  1.20–2.74 MB; KNN is largest (1.74–2.74 MB), NaiveBayes/AdaBoost sit at a ~1.2–1.4 MB floor even for
  2–7 KB files, so the floor is fixed load-path/allocator overhead rather than model size. Results are in
  `reports/framework_validation/model-load-memory-2026-10-07.json`. This is still RSS, not exact heap
  accounting.

- Optimizer-vs-manual-selection comparison (protocol declared in section 8.1 before execution, run 2026-10-07):
  `bash scripts/run_optimizer_manual_comparison.sh` ran all 18 cases (RandomForest/ExtraTrees x iris/wine/Wisconsin
  Diagnostic x seeds 42/2026/2027) with four arms at a six-trial budget over the six-point matched grid: HyperOptX
  TPE, HyperOptX random search, the manual default (32 trees, depth 8), and scikit-learn `RandomizedSearchCV(n_iter=6)`,
  all selecting on the same inner validation rows and scored once on the outer test rows. Artifacts, per-case CSV,
  paired bootstrap summary, and an independent verifier result are in
  [`reports/framework_validation/optimizer-vs-manual-2026-10-07/`](../../../reports/framework_validation/optimizer-vs-manual-2026-10-07/README.md); `scripts/verify_optimizer_manual_comparison.py` passes (budgets, selection
  rules, hashes, split lineage equal to the earlier corrected protocol, test metrics recomputed from the retained
  prediction files, summary recomputed). Descriptive result (n = 3 datasets x 3 seeds per model; not confirmatory): at a six-trial budget the AutoML HyperOptX TPE and random arms differ from the 32-tree/depth-8 manual default by a pooled mean test-accuracy difference of +0.0034 (bootstrap 95% interval -0.0005 to +0.0086, 3 cases better, 14 equal, 1 worse); the scikit-learn randomized arm differs by -0.0035 (-0.0146 to +0.0085); TPE and random search have identical test metrics in all 18 cases. Wall times are debug-build, shared-host values. The scikit-learn arm
  is exhaustive on a six-point grid, and validation-tie handling mattered more than the search algorithm (the
  earliest-grid-point reference scores lowest). Framework defect found and fixed locally for this run: the pinned
  `HyperOptX::new` ignored `n_startup_trials`, so TPE with 10 or fewer trials equalled random search (AutoML branch
  `feature/intermediate-reporting-pruning`, unpublished). The comparison was executed by the owner's pipeline, so it
  is not an independent replication.

- The final repository validation after adding the public library API passes `cargo test` (38 library,
  one binary, and one 15-case integration test; 40 total), `cargo fmt --check`, and
  `cargo clippy --all-targets -- -D warnings`. Clippy reports one warning inside the pinned AutoML
  submodule when compiling that dependency, but the root crate checks pass.

---

## Verification (definition of done)

1. `test -f plans/07-Benchmarking/03-Comparison/04-framework-validation.md` exits 0.
2. `grep -q '^# Plan 04 — ' plans/07-Benchmarking/03-Comparison/04-framework-validation.md` exits 0.
3. `grep -q '^> \\*\\*Status:' plans/07-Benchmarking/03-Comparison/04-framework-validation.md` exits 0.
4. `grep -q '^\*\*Goal:' plans/07-Benchmarking/03-Comparison/04-framework-validation.md` exits 0.
5. `grep -q '^## Decision and evidence$' plans/07-Benchmarking/03-Comparison/04-framework-validation.md`
  exits 0.
6. `grep -q '^## Open questions$' plans/07-Benchmarking/03-Comparison/04-framework-validation.md` exits
  0.
7. `grep -q '^## Later$' plans/07-Benchmarking/03-Comparison/04-framework-validation.md` exits 0.
8. Run the external Planout `check-plan.sh` on this file; it exits 0.

## Open questions

- **Both formerly open items are closed within their declared scope.** Persistent loaded-model memory was measured on 2026-10-07 (declared first, RSS-based), and the optimizer-vs-manual comparison followed the protocol declared in section 8.1 before any run. Neither is a population-level or confirmatory result.
- **Out of scope here:** a larger Adult/OpenML dataset (optional, never selected), comparison with Rust ML libraries (tracked in #006), and independent replication (tracked in #006). The 2048 case study remains separate.

## Later

- **Extend the matrix only with a new declared protocol** (larger dataset, additional models, or an independent
  reproduction); do not reinterpret the descriptive section 8.1 results as confirmatory.
