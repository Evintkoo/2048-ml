# Adversarial code review of the root crate (2026-10-07)

**Independent human peer review has NOT occurred.** This is a self-review by an AI agent (Claude) acting inside the project, with the same context and tooling as the implementation sessions. It is an adversarial inspection that found and fixed defects; it is not a peer review, not an approval, and does not satisfy the reviewer-independence requirement of `plans/09-Quality/04-Review/01-peer-review.md`, `02-code-review.md`, or `03-experiment-review.md`. Those tickets stay partial.

## Scope

Reviewed line by line: `src/lib.rs`, `src/main.rs` (all CLI paths), `src/game_engine/mod.rs`, `src/state.rs`, `src/actions.rs`, `src/policy.rs`, `src/seeds.rs`, `src/data_pipeline.rs`, `src/collection.rs`, `src/training.rs`, `src/evaluation.rs`, `src/hyperopt_config.rs`, `src/framework_validation.rs` (test portion).
Reviewed as consumers of the above: committed comparison reports that use `evaluation::paired_sign_test_pvalue`.
Not reviewed: the `automl/` submodule, `src/framework_validation/benchmark.rs` (only run through coverage and parity tests), the existing Python analysis and verification scripts under `scripts/` (other than those added in this pass), and the research prose in `plans/`.
Method: read for defects against the plan contracts, then try to break each suspicion with a test or a run before recording it; every "fixed" item has a regression test, every "open" item is stated as a limitation.

## Findings

| ID | Severity | Finding | Status |
|---|---|---|---|
| R-01 | High | `train` panicked (`clamp` with min > max, `src/main.rs`) when the metadata had exactly `cv_folds + 1` distinct games; the guard required only `cv_folds + 1`. Reproduced on the pre-fix binary: `min > max. min = 3, max = 2` for 3 games with 2 folds. | Fixed: guard is `cv_folds + 2`, message states why. Regression: `training_requires_enough_distinct_games_for_cv_plus_a_holdout`. |
| R-02 | High | `evaluation::paired_sign_test_pvalue` summed binomial terms starting from `0.5_f64.powi(n)`, which underflows to 0 for n > 1,074, so every comparison with more than 1,074 non-tied pairs reported p = 0 and Holm p = 0 regardless of the data. All committed 10,000-game score matrices are affected. | Fixed in `src/evaluation.rs` (log-space accumulation). Regression: `sign_test_does_not_underflow_for_large_paired_samples`. Impact on committed reports quantified below; the reports themselves are not rewritten. |
| R-03 | Medium | Run provenance (`source_revision`, `automl_revision`) shelled out to `git` relative to the caller's working directory, so a binary run from another directory records that directory's repository (in this workspace the home directory is itself an unrelated git repository). | Fixed: revisions are read with `git -C <CARGO_MANIFEST_DIR>`. Limit: the path is the build-time source tree; a relocated binary or a source tree without `.git` records null. |
| R-04 | Medium | `RolloutLabeler` derives rollout seeds as `base + game*1e6 + move*1e3 + direction + rollout*4`; with more than 250 rollouts per action the seeds of one move collide with the next move's, correlating labels. The CLI accepted any `--rollouts`. | Fixed: `MAX_ROLLOUTS_PER_ACTION = 250` enforced in the labeler and in `collection::collect`. Existing runs use 100. Tests: `engine_error_contracts_for_invalid_tiles_and_rollout_counts`, e2e over-limit case. |
| R-05 | Low | Merging two 2^31 tiles overflowed `u32` and returned `ScoreOverflow`, a wrong error kind; `InvalidTile.index` reported the position in the compacted row rather than the row. | Fixed: `TileOverflow`; original row index. Tests in `tests/game_oracle_differential.rs`. |
| R-06 | Low | `data-collector collect` panicked (`expect`) on any collection failure instead of exiting with a diagnostic. | Fixed for the collect step (exit code 2 with the error chain). Other `expect` calls in `train` and `benchmark` paths remain (R-10). |
| R-07 | Low | `ScoreSummary.games_above_2048/4096/8192` count games whose final score reaches that value, not games whose max tile does; the CLI label `>=2048:` reads as a tile milestone. | Open: renaming would change committed artifacts; documented here and in the API inventory. |
| R-08 | Low | `SeedManager::hyperopt_seed()` and `action_frequency_seed()` are both `global + 2`. Streams serve different components so there is no known interaction, but equal seeds couple them. | Open: matches the offsets documented in `plans/02-Environment/03-Simulation-Engine/02-randomness.md`; change only with a documented migration. |
| R-09 | Low | `collection::assemble` renames the assembled files into place before validating them, so a failed validation leaves an unvalidated dataset at the final path. | Open: the CLI exits nonzero in that case, but the files remain. |
| R-10 | Info | `src/main.rs` is a roughly 1,150-line dispatcher with repeated manifest code and many `expect`/`unwrap` on user-supplied paths (train, benchmark compare/report). Panics, not diagnostics, on unreadable inputs. | Open; behavior is covered by the end-to-end target for happy paths and the listed error cases only. |
| R-11 | Info | Tests write to `std::env::temp_dir()` with PID-based names and leave files if an assertion fails. | Open; low risk. |

Positive checks that found no defect: single-merge-per-tile and score accounting (independent oracle, `reports/game_validation/2026-10-07/README.md`); atomicity of failed moves; group-disjointness of grouped CV and of the train/validation/test split (asserted by tests); the 17-value state encoding and unclipped large tiles; masked-argmax tie-breaking; paired comparisons pairing by seed and rejecting non-consecutive seed sets; Holm adjustment; metadata/row alignment checks in `assemble` and `split_csv_by_game`.

## R-02 impact on committed reports

`scripts/recompute_sign_test_pvalues.py` recomputes the exact two-sided paired sign test with integer arithmetic from the per-game score CSVs referenced by each comparison row, applies Holm within each file, and writes `sign-test-recomputation.csv` next to this file (read-only: no report was edited).
Across 15 committed comparison files (79 `paired_exact_sign_test` rows), all 79 stored p-values are 0.00000000.
Twenty-eight have an exact p below 1e-300 (printed as `<1e-300`), nine have an exact p above 1e-6, and five rows whose stored Holm p was 0 have an exact Holm p of 0.05 or more (largest 0.76; for example adaboost vs naive_bayes in the 50-game disjoint-seed matrix: 5,016 wins, 4,955 losses, exact p 0.548).
So the stored p-values must not be read as evidence of a difference for those pairs; the bootstrap intervals, effect sizes and means in the same files are unaffected (they do not use this function), and score differences that are large relative to their intervals (for example heuristic vs every fitted policy) remain overwhelmingly significant under the exact test.
`reports/action-frequency/README.md` carries a one-line erratum pointing here.
The fixed Rust implementation is cross-checked against the Python exact values in its regression test (relative error below 1e-9 for 3,000 wins vs 2,000 losses, p = 1.3002310005203771e-45, and for 5,016 vs 4,955, p = 0.5479274504). The committed comparison CSVs were not regenerated with the fixed binary: a debug-build rerun of one 21-pair matrix was stopped after more than 30 minutes of CPU because the bootstrap dominates; the Python recomputation is the retained evidence.

## Verification

- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test` pass on this revision; line coverage of the root crate is 86.42% (`scripts/coverage.sh`, gate 80%).
- Each fixed defect has a regression test that fails on the old behavior (R-01 reproduced against the pre-fix binary).
- Mutation check of the game rules: two injected engine defects were caught by the oracle differential (`reports/game_validation/2026-10-07/README.md`).

## Limits of this review

One reviewer, no external perspective, and the same model family wrote much of the code under review. Findings are those a careful reader of the source and runs could reach; absence of a finding is not assurance. Statistical-method review (priors, family definitions, sample-size adequacy) was limited to correctness of the implemented formulas.
