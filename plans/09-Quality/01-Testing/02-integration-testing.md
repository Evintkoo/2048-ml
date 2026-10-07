# Plan 02 — Integration Testing: the repository status is explicit and evidence based

> **Status: COMPLETE for the CSV/JSON CLI pipeline (2026-10-07).** A dedicated end-to-end target (`tests/end_to_end_pipeline.rs`) drives the real binary from game simulation through collection, split, training, policy evaluation, comparison, and ablation. No Parquet path exists or is planned in the current scope.

**Goal:** State the current implementation and evidence boundary for integration testing.
**Builds on:** [00](../../00-scope-and-traceability.md) — the project is supervised 4×4 2048 policy learning, and framework evaluation is a separate research track.

---

## Decision and evidence

**The integration matrix now runs as a dedicated suite.** `cargo test --test end_to_end_pipeline` (6 tests, about 40 s in a debug build) executes the CLI binary on a tiny corpus (12 games, 2 rollouts per action); sizes check wiring and artifact contracts, not policy quality. Current data and benchmark workflows use CSV/JSON.

## 1. Purpose
Verify **wiring** between modules — not unit logic. Distinct from unit (single function) and CI pipeline (stages). Use real fixtures where available; record seed roles. No single canonical integration suite is configured.

## 2. Integration Levels
- **Level 1:** Game+Score+State+Action (engine internal)
- **Level 2:** Data Pipeline → TrainEngine (feature→label→fit)
- **Level 3:** TrainEngine → GameSimulator round-trip (train → predict → benchmark 100 games)
- **Level 4:** Config→All (TrainingConfig propagates to every crate)

## 3. Integration Matrix (Concrete)

| Test | Fixture | Wiring | Assert | Time |
|------|---------|--------|--------|------|
| Game+Score | Current `BoardState` fixture | `Simulator` → score record | Board and score update agree with move result | Focused unit paths exist |
| Score+State+Action | board and score | `BoardStateMl(17) → action 0..3 → board` | action is in range and legal after masking | Focused unit paths exist |
| Data→TrainEngine | CSV rows plus game metadata | project preprocessing/training path | predictions are four-class outputs | `game_to_collect_to_split_to_train_to_policy_evaluation` (held-out predictions are actions 0..3; reserved games are a subset of the training split) |
| Train+Simulator | trained AutoML model | policy inference and game simulator | valid masked actions and per-game outcomes | same test: `benchmark run` plays 3 games; policy errors on illegal moves would fail the run |
| Config→CLI | recorded train/search/benchmark arguments | configuration and manifest outputs | declared values match retained metadata | manifest fields asserted for collect (games, schema, rows) and train (cv folds, strategy, 17 features); `collection_resume_and_hyperopt_paths_are_wired` covers `--resume` and `--tune-trials` |
| CSV and manifests | actual benchmark output files | report/compare CLI inputs | summaries and provenance are retained | e2e test runs `benchmark compare` and `report` on model and random baseline outputs (paired test selected; row counts asserted) |
| GroupKFold wiring | Synthetic rows plus `game_id` | project grouped-CV helper | no game group appears in both fold sides | Focused tests exist |

## 4. Fixtures

Use `RawBoardState`, canonical `TrainingSample`, game metadata CSV, and temporary output directories from existing root tests. These fixtures are implementation-specific; proposed API names in older examples are not current interfaces.

## 5. Run

`cargo test --test end_to_end_pipeline` is the dedicated suite; there is no separate JSON reporter (cargo's test output is the record). Besides the pipeline test it covers: collection resume and checkpoint refusal, HyperOptX tuning, provenance independent of the working directory, invalid-request diagnostics (zero games, unknown agent, bad CSV, over-limit rollouts), the distinct-game boundary of `train` (a regression for a panic fixed in this pass), and the ablation runner (dry-run budget, artifacts, wall-clock cap).

## Implementation Record

- Added `tests/end_to_end_pipeline.rs` (6 tests): simulate -> collect -> validate/preprocess -> split -> train (grouped CV, chronological holdout) -> benchmark run/baseline/compare/report -> model-memory check; plus resume, tuning, error-path, and ablation tests. They found and now guard a real defect: `train` panicked (`clamp` min > max) when the metadata had exactly `cv_folds + 1` distinct games; the guard now requires `cv_folds + 2`.
- Limits: a tiny corpus and a 3-game policy evaluation exercise wiring only; no Parquet path exists; hosted CI has not yet run the new target.

---

## Verification (definition of done)

1. `test -f plans/09-Quality/01-Testing/02-integration-testing.md` exits 0.
2. `grep -q '^# Plan 02 — ' plans/09-Quality/01-Testing/02-integration-testing.md` exits 0.
3. `grep -q '^> \\*\\*Status:' plans/09-Quality/01-Testing/02-integration-testing.md` exits 0.
4. `grep -q '^\*\*Goal:' plans/09-Quality/01-Testing/02-integration-testing.md` exits 0.
5. `grep -q '^## Decision and evidence$' plans/09-Quality/01-Testing/02-integration-testing.md` exits 0.
6. `grep -q '^## Open questions$' plans/09-Quality/01-Testing/02-integration-testing.md` exits 0.
7. `grep -q '^## Later$' plans/09-Quality/01-Testing/02-integration-testing.md` exits 0.
8. `bash /Users/evintleovonzko/Documents/works/kolosal/planout2/v2-ai-express/.claude/skills/writing-planout-plans/check-plan.sh plans/09-Quality/01-Testing/02-integration-testing.md` exits 0.

## Open questions

- **Scale behavior is not integration-tested.** The suite uses a 12-game corpus; the 20,000-game collection and training path is exercised only by its own run artifacts.

## Later

- **Complete the remaining research or implementation work recorded above.** It stays deferred until its prerequisites, compute budget, and measurable acceptance evidence are available.
