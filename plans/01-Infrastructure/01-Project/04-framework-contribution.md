# Plan 04 — Rust-Native AutoML Framework Contribution: the repository status is explicit and evidence based

> **Status: PARTIAL (2026-10-07).** Fixed-configuration and matched-budget sklearn comparisons, an
> optimizer-vs-manual-selection comparison, four repeated split seeds, per-case timings, fit-phase and persistent
> model memory, and 15-case CLI/API parity are retained. Independent replication and a Rust ML library
> baseline remain pending.

**Goal:** State the current implementation and evidence boundary for rust-native automl framework
contribution.
**Builds on:** [00](../../00-scope-and-traceability.md) — the project is supervised 4×4 2048 policy
learning, and framework evaluation is a separate research track.

---

## Decision and evidence

**This plan treats its subject as partial evidence, not as a research finding.** The source architecture
and API limitations are recorded in [04-framework-architecture.md](04-framework-architecture.md). On seed
42, two diagnostic process runs on three named standard datasets and five AutoML models succeeded for all
15 cases and matched predictions exactly in all 15 pairs. Separate one-process diagnostics using seeds
2026 and 2027 each succeeded in all 15 cases on their own stratified splits. A
second seed-2026 process run matched all 15 prediction files exactly. Seeds 2027 and 2028 also have two
independent process runs each with matching splits and predictions in 15/15 cases. Two fixed-configuration
scikit-learn runs used the seed-42 outer splits and AutoML inner holdback, succeeded in 15/15 cases, and
repeated metrics and prediction CSVs exactly; their predicted labels agreed with AutoML in 8/15 cases.
One single-thread aggregate resource probe per implementation is retained. A later isolated process matrix
ran two repeats of each of the 15 dataset/model cases per implementation, recording per-case wall time and
process peak RSS; those values still include runtime/dependency overhead and do not isolate model memory.
A corrected matched-grid pilot also ran 108 candidate fits per implementation at each of three split seeds
on three UCI datasets, matching six RF/ExtraTrees parameter candidates and the effective fit rows. Chosen
configurations matched in 13/18 observations. The original shared-grid results were withdrawn after a
validation-leak audit; corrected protocol-v2 artifacts are retained. These observations do not establish
framework superiority: model implementations differ, the grid study is a narrow tree-model diagnostic,
and process measurements include overhead.

### Architecture audit result

The audit found concrete training, preprocessing, optimization, CV, inference, and JSON persistence APIs.
It also confirmed that the pieces are not one automatically composed pipeline: root integration loads the
CSV into a Polars `DataFrame`, provides game-group split/CV orchestration, and invokes `TrainEngine`;
`DataPreprocessor` is not used by the root training path, while the `HyperOptX` objective callback is
wired into the root training command for optional RandomForest/ExtraTrees tuning over a grouped-CV
accuracy objective. `TrainEngine::fit` uses its own seeded row split and does not call
cross-validation or consume `cv_folds`. The root therefore performs grouped CV in a wrapper and then
separately fits the final model. The root policy uses `InferenceEngine` to load the serialized engine and
predict; `DataPreprocessor` remains unused by the canonical root path. Seed controls are component-level,
and explicit artifact schema migration was not found. Details and source paths are in the architecture
record.

## 1. Primary Contribution

The primary research contribution is the design, implementation, and empirical validation of a
Rust-native AutoML architecture. The 2048 ML system is the principal implementation and case study used
to exercise the framework in a nontrivial stochastic policy-learning workflow.

The thesis must distinguish framework novelty from application novelty. Reimplementing known algorithms
in Rust is an engineering contribution unless the architecture, optimization procedure, systems
integration, reproducibility mechanism, or empirical trade-off is shown to provide a defensible
improvement or new insight.

## 2. Architecture Questions

1. How are data ingestion, preprocessing, model training, validation, optimization, inference, and
  persistence composed?
2. Which Rust-native data contracts make the pipeline type-safe and reproducible?
3. How are model types and task types exposed consistently through the library and CLI?
4. How does the architecture manage seeds, parallelism, resource budgets, and failure recovery?
5. What trade-offs exist between Rust-native execution, ecosystem coverage, implementation complexity,
  and interoperability?

## 3. Required Architecture Evidence

- Module and dependency architecture diagram.
- Data-flow and ownership contracts.
- Configuration schema and versioning rules.
- Model and task capability matrix.
- Error-handling and failure-recovery policy.
- Seed and determinism design.
- Serialization and backward-compatibility policy.
- Resource-budget and parallel-execution policy.
- CLI/library/API equivalence tests.

## 4. Evaluation Dimensions

The framework is evaluated independently of 2048 using standard tabular tasks:

- Predictive quality.
- Training and inference time.
- Memory consumption.
- Hyperparameter-search efficiency.
- Reproducibility across repeated runs.
- Failure rate and diagnostics.
- Artifact portability and model reload correctness.
- Ease of configuration and experiment automation.

## 5. Baseline Categories

Use appropriately matched comparisons with:

- A simple fixed-configuration implementation.
- Established Python AutoML or tabular ML tooling.
- Established Rust ML libraries where comparable functionality exists.
- A manual model-selection baseline.

Comparisons must use documented datasets, splits, hardware, dependency versions, and search budgets. The
2048 score is not a substitute for framework evaluation.

## 6. Case-Study Role of 2048

2048 tests whether the architecture remains usable when the framework is integrated with:

- A custom stochastic environment.
- Sequential trajectory data.
- Rollout-generated labels.
- Four-class action prediction.
- Repeated simulation and policy evaluation.

Ticket #034 aligned the root encoder, policy input, collector, and CSV schema with Plan 00's canonical 17
values. The former 27-value strategic-feature vector is excluded from core training; any use requires a
separately scoped study.

The case study provides application evidence and exposes framework limitations; it does not alone
establish general AutoML superiority.

---

## Verification (definition of done)

1. `test -f plans/01-Infrastructure/01-Project/04-framework-contribution.md` exits 0.
2. `grep -q '^# Plan 04 — ' plans/01-Infrastructure/01-Project/04-framework-contribution.md` exits 0.
3. `grep -q '^> \\*\\*Status:' plans/01-Infrastructure/01-Project/04-framework-contribution.md` exits 0.
4. `grep -q '^\*\*Goal:' plans/01-Infrastructure/01-Project/04-framework-contribution.md` exits 0.
5. `grep -q '^## Decision and evidence$' plans/01-Infrastructure/01-Project/04-framework-contribution.md`
  exits 0.
6. `grep -q '^## Open questions$' plans/01-Infrastructure/01-Project/04-framework-contribution.md` exits
  0.
7. `grep -q '^## Later$' plans/01-Infrastructure/01-Project/04-framework-contribution.md` exits 0.
8. Run the external Planout `check-plan.sh` on this file; it exits 0.

### Ticket-specific completion checklist

- [x] Module/data-flow map and source-backed data/ownership contracts recorded.
- [x] Configuration, capability, seed, parallelism, failure, persistence, and API-surface limitations
  audited.
- [x] Fixed-protocol diagnostic on named standard tabular datasets with retained sources, hashes, splits,
  predictions, models, and metrics; broader matched-budget evaluation remains pending.
- [x] Fixed-configuration scikit-learn baseline run on the same three dataset splits and five model
  configurations; two runs succeeded and repeated metrics/predictions for 15/15 cases.
- [x] Matched search-budget comparison against manual selection and scikit-learn (HyperOptX TPE, random, manual default, `RandomizedSearchCV`; six-trial budget; 18 cases; protocol declared before execution): [`reports/framework_validation/optimizer-vs-manual-2026-10-07/`](../../../reports/framework_validation/optimizer-vs-manual-2026-10-07/README.md).
- [ ] Comparison against comparable Rust ML libraries (for example linfa or smartcore): not run.
- [x] Focused RandomForest save/load equivalence smoke passes 20/20 repeated process runs on the
  published AutoML fix.
- [x] Same-seed synthetic RandomForest refit check passes 20/20 process runs, with 20 refits compared per
  run.
- [x] Repeated fixed-split diagnostic on pinned AutoML `82d8483`: 15/15 successful cases in each of two
  runs; exact predictions 15/15; save/load equivalence passes for every case.
- [x] Four fixed-protocol stratified split diagnostics on seeds 42, 2026, 2027, and 2028: each completed
  all 15 dataset/model cases; each split was repeated in a second process with matching split assignments
  and exact predictions in 15/15 pairs. Full split, prediction, model, digest, comparison, and provenance
  artifacts are retained.
- [x] Aggregate single-thread process resource probe retained for the same 15-case fixed-split matrix:
  AutoML 1.33s/27,426,816-byte max RSS; scikit-learn 1.22s/158,466,048-byte max RSS. The process
  boundaries differ, so these values are descriptive only.
- [x] Per-case fit/predict timings summarized from both seed-42 process runs for all 15 dataset/model
  cases; source measurements, reproduction script, and CSV are retained in `reports/framework_validation/`.
  Timings are descriptive and do not include peak memory.
- [x] Same-split process repeats now cover seeds 42, 2026, 2027, and 2028; repeated-fit evidence remains
  bounded to these fixed candidate/configuration matrices.
- [x] Isolated per-case process wall time and peak-RSS matrix repeated twice across all 15
  dataset/model cases for AutoML and scikit-learn; `scripts/verify_framework_case_resource_matrix.py`
  rechecks all 60 run records, manifests/results hashes, split lineage, prediction equality across
  repeats, and recomputed summaries. Startup/runtime/dependency overhead remains in scope.
- [x] CLI/public-API semantic output parity passes for all 15 dataset/model combinations; metrics, split
  assignments, and prediction CSV bytes match. Timing, path, hash, and serialized-model byte equality are
  excluded from this parity check.
- [x] Baseline-adjusted fit-phase RSS profiles retained for all 15 dataset/model cases, one case per
  process. This is process memory during fitting, not isolated model-object memory.
- [x] Matched optimizer/manual-selection budgets and model-object-only (persistent loaded-model RSS) memory profiles collected; both are descriptive.
- [ ] Independent replication or validation completed.

The original 2026-09-24 root smoke failed once in 20 repetitions. Follow-up checks isolated three issues
in the earlier AutoML fix: `DecisionTree::compute_leaf_value` used randomized `HashMap` iteration for
tied classes; JSON load changed serialized RandomForest floats until `serde_json/float_roundtrip` was
enabled; and `TrainEngine::stratified_split` used randomized class grouping before the split. These fixes
were published at `88a86bf`. The standard-dataset rerun at that pin exposed two further tie cases: KNN
vote ties used randomized `HashMap` iteration, and ExtraTrees selection did not fully specify ties.
AutoML commit `82d848323eed5e2af86d046d529916c448f2442c`, published on `fix/deterministic-tie-breaking`,
adds deterministic tie rules for those paths.

Validation after the fixes: focused tie tests passed; the same-seed synthetic refit smoke passed in 20/20
process runs with 20 refits compared per run; and the RandomForest save/load smoke passed 20/20 process
runs with exact model-state and prediction checks. The full AutoML library suite passes 712/712. On the
seed-42 fixed split, both independent AutoML runs at `82d8483` passed all 15 model/dataset cases, matched
predictions 15/15, and passed save/load equivalence. Seeds 2026, 2027, and 2028 each passed all 15 cases
in a single process on their own stratified splits; these runs broaden split coverage. Each seed has two
processes with exactly matching predictions. Two scikit-learn 1.6.1 runs succeeded and
repeated metrics and prediction CSVs in 15/15 cases. The report retains their side-by-side metrics,
exact-label agreement of 8/15, fixed dependencies, and the explicit limits of this one-split comparison.
Per-case fit/predict timings from the two seed-42 runs are summarized in
`pinned-82d8483-per-case-timings.csv`. A two-repeat process matrix now records per-case wall time and
peak RSS for all 15 dataset/model combinations; its memory values include process and dependency
overhead and do not isolate model allocations. A same-host
single-thread process probe measured 1.33 seconds and 27,426,816-byte maximum RSS for the
prebuilt AutoML matrix, and 1.22 seconds and 158,466,048-byte maximum RSS for the Python matrix. Since
process startup and implementations differ, these are not framework performance conclusions. The corrected
matched-grid diagnostic selects the same configuration in 13/18 dataset-seed observations after fixing a
validation-leak flaw in its withdrawn predecessor; see
[`matched-grid-search-corrected-multi-seed-2026-09-27/`](../../../reports/framework_validation/matched-grid-search-corrected-multi-seed-2026-09-27/README.md).
The optimizer-vs-manual comparison and persistent loaded-model memory measurements now exist (`reports/framework_validation/optimizer-vs-manual-2026-10-07/`, `model-load-memory-2026-10-07.json`); Descriptive result (n = 3 datasets x 3 seeds per model; not confirmatory): at a six-trial budget the AutoML HyperOptX TPE and random arms differ from the 32-tree/depth-8 manual default by a pooled mean test-accuracy difference of +0.0034 (bootstrap 95% interval -0.0005 to +0.0086, 3 cases better, 14 equal, 1 worse); the scikit-learn randomized arm differs by -0.0035 (-0.0146 to +0.0085); TPE and random search have identical test metrics in all 18 cases. Independent replication and Rust-library baselines remain outstanding. Functional CLI/API parity now passes all 15 combinations in
`tests/framework_validation_api_parity.rs`; metrics, split manifests, and prediction bytes match, while
serialized model hashes differ and are not claimed equivalent. Fit-phase RSS profiles cover all 15
dataset/model cases in separate processes but do not isolate model-object memory.

## Open questions

- **The evidence remains bounded by fixed-split diagnostics.** Three standard datasets and five AutoML
  models have one split each under seeds 42, 2026, 2027, and 2028; each split has two exact-repeat runs
  with save/load equivalence. A comparison-only sklearn matrix, aggregate single-thread probe, per-case
  two-repeat process resource matrix, and corrected matched candidate-grid study are retained. The optimizer/manual-selection budget comparison and a persistent loaded-model memory profile now exist but are
  descriptive; there is no broad dataset study, Rust-library baseline, or independent replication. Functional CLI/API parity is checked for 15 dataset/model combinations, but serialized model
  hashes differ between entry points.
  Further experiments require a declared
  compute budget; retain configurations, seeds, dependency versions, raw metrics, and analysis artifacts.

## Later

- **Framework-validation program (#103) is complete in descriptive scope** and supplies the optimizer/manual-selection
  and memory evidence used here. Add a Rust-library baseline (linfa/smartcore) only under a newly declared protocol.
- **Independent replication is the blocking acceptance item**: someone other than the author's pipeline must reproduce
  the retained comparison from the published artifacts; repeated processes by the same implementation do not count.
