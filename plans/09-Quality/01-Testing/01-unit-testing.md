# Plan 01 — Unit Testing: the repository status is explicit and evidence based

> **Status: COMPLETE (2026-10-07).** Core engine/state/data/evaluation tests are present (58 tests across 7 suites pass locally); the 80% line-coverage target is stated, measured at 86.42% with `scripts/coverage.sh`, and gated in CI configuration (the hosted coverage job has not run yet).

**Goal:** State the current implementation and evidence boundary for unit testing.
**Builds on:** [00](../../00-scope-and-traceability.md) — the project is supervised 4×4 2048 policy learning, and framework evaluation is a separate research track.

---

## Decision and evidence

**The root test suite was revalidated and coverage was measured in this pass.** `cargo test` passes 58 tests in 7 suites (library/binary unit tests, the oracle differential, the end-to-end CLI target, library contracts, and API parity). Line coverage of `src/` is 86.42% (3,882 of 4,492 lines; functions 83.65%, regions 85.50%) measured by cargo-llvm-cov 0.8.4, with `automl/`, `tests/` and `examples/` excluded.

## 1. Purpose
Unit tests for 4×4 game engine, feature extraction, and automl wiring. Distinct from integration (pipeline wiring) and game-validation (manual audit).

## 2. Concrete 2048 Cases (Must Implement)

| # | Module | Case | Assertion |
|---|--------|------|-----------|
| 1 | `game_engine/mod.rs` | adjacent merges without a second merge per tile | Existing merge regression; board-specific sequence cases vary |
| 2 | `game_engine/mod.rs` | single merge per tile per move | Existing unit coverage |
| 3 | `game_engine/mod.rs` | unchanged move does not spawn or score | Existing unit coverage |
| 4 | `game_engine/mod.rs` | seeded spawn reproducibility and configured probability | Existing deterministic/probability checks; finite-sample behavior only |
| 5 | `game_engine/mod.rs` | spawn selects an empty cell | Seeded empty-cell choice is deterministic |
| 6 | `game_engine/mod.rs` | score accumulation and overflow behavior | Score uses `u64`; explicit score-overflow atomicity regression now exists |
| 7 | `game_engine/mod.rs` | blocked move (all moves would_change==false) | `is_game_over()==true` |
| 8 | `state.rs` | feature vector shape/order and score encoding | Existing tests; game ID is metadata, not a feature |
| 9 | `game_engine/mod.rs` | rollout label is one of four directions | Existing rollout-label tests |
| 10 | `framework_validation.rs` | supported four-class model fit/predict and integration APIs | Smoke tests exist and pass; broad framework validation is separate |

Add explicit boundary/error coverage for accepted tile values and score overflow if required; do not assert 32768 as a proven maximum.

## 3. Coverage (Realistic, Not Fantasy)

**Target: 80% line coverage of the root crate**, the figure this ticket originally proposed, enforced by `scripts/coverage.sh` (`COVERAGE_MIN_LINES`, default 80) and the CI `coverage` job. It was adopted only after measuring: the first full measurement, before the library-contract tests were added, was 83.84% (3,766 of 4,492 lines); adding error-path tests for `actions`, `data_pipeline`, `evaluation`, and `hyperopt_config` raised it to 86.42%. The tool is cargo-llvm-cov (no Tarpaulin configuration). Subprocess coverage of the CLI binary is included, so `main.rs` (89.5%) is measured through the end-to-end target rather than unit tests.

Per-file line coverage (this revision): `seeds` 100%, `actions` 100%, `hyperopt_config` 100%, `state` 99.2%, `game_engine` 98.7%, `collection` 97.8%, `evaluation` 97.5%, `ablation` 96.1%, `framework_validation` 94.0%, `policy` 90.9%, `main` 89.5%, `data_pipeline` 89.6%, `training` 85.7%, and `framework_validation/benchmark` 53.7%. The last is the weak spot: its memory-profiling and matched-grid-search paths run only in the long framework-validation workflows. Line coverage does not measure assertion quality; the game rules are additionally checked against an independent oracle.

## 4. Execution

`cargo test` validates the root suite; `scripts/coverage.sh` (set `COVERAGE_JOBS=2` to limit cargo parallelism) measures coverage and fails below the target; `scripts/ci-check.sh` runs format, tests, Clippy, the oracle self-test, and the API-inventory freshness check.

## 5. Quality Gate
Before release, run `scripts/ci-check.sh` and `scripts/coverage.sh`. The coverage gate is configured at 80% lines; it is a regression guard, not a quality claim.

## Implementation Record

- Source audit found tests for merge/score history, no-op and terminal moves, seeded spawn, features, CSV/splits, statistical helpers, framework smokes, current AutoML revision provenance, and the policy configuration contract.
- Added `scripts/coverage.sh`, the CI `coverage` job (weekly schedule plus push/PR; uploads the JSON summary), `tests/library_contracts.rs` (5 error-path and boundary tests), the oracle differential (4 tests), the end-to-end target (6 tests), and ablation tests. Measured 86.42% line coverage locally; the hosted run of the new CI job has not happened.
- The test additions found real defects (see `reports/review/2026-10-07-adversarial-code-review/README.md`): a `train` panic at the cross-validation boundary and a sign-test underflow.

---

## Verification (definition of done)

1. `test -f plans/09-Quality/01-Testing/01-unit-testing.md` exits 0.
2. `grep -q '^# Plan 01 — ' plans/09-Quality/01-Testing/01-unit-testing.md` exits 0.
3. `grep -q '^> \\*\\*Status:' plans/09-Quality/01-Testing/01-unit-testing.md` exits 0.
4. `grep -q '^\*\*Goal:' plans/09-Quality/01-Testing/01-unit-testing.md` exits 0.
5. `grep -q '^## Decision and evidence$' plans/09-Quality/01-Testing/01-unit-testing.md` exits 0.
6. `grep -q '^## Open questions$' plans/09-Quality/01-Testing/01-unit-testing.md` exits 0.
7. `grep -q '^## Later$' plans/09-Quality/01-Testing/01-unit-testing.md` exits 0.
8. `bash /Users/evintleovonzko/Documents/works/kolosal/planout2/v2-ai-express/.claude/skills/writing-planout-plans/check-plan.sh plans/09-Quality/01-Testing/01-unit-testing.md` exits 0.

## Open questions

- **Hosted coverage run pending.** The coverage job is configured but has not run on GitHub-hosted runners; the 80% gate was verified locally only.
- **`framework_validation/benchmark.rs` is 53.7% covered.** Raise it only if its long-running paths gain fast fixtures; do not count it as a test gap in the 2048 policy pipeline.

## Later

- **Complete the remaining research or implementation work recorded above.** It stays deferred until its prerequisites, compute budget, and measurable acceptance evidence are available.
