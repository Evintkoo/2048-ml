# Proof log: high-score agent, imitation and behavioural analysis

Plan: `plans/10-High-Score/001-high-score-agent.md`. Date: 2026-12-10. Host: one shared macOS workstation; the
declared confirmatory study ran alongside, untouched (NFR2). Binary: `target/diag/release/game2048-ml`.
Commits: e9e7f0a (plan), 5d73601 (search), 96de9b0 (CLI), bcd92ce (runner, analyser), c1d682f (search speed),
d4edaef (pilot freeze, deviation), b1d364e (buffered corpus writes), 2fb2c0a (death-structure metrics), and the
report/proof-log commit that adds this file.

## Artifacts (sha256)

| Artifact | sha256 |
|---|---|
| `eval/expectimax.jsonl` (50 games) | `716022db64a223b19b73d4e10ca5fc0ce4923d4dc84f2271ec9b3abb387767db` |
| `eval/heuristic.jsonl` (100 games) | `4c30383f6a6071366eb4746cdaa94272a56e1ce36f623632464fbb4fe66b474d` |
| `eval/random.jsonl` (100 games) | `12ddf330296453f023d70e3712abd027f040fa05af3daf50613b0653fb820109` |
| `behavior/behavior.json` | `4c33cb6f77d5671b5a35af5f1a90c93bd7c327e01c4a445b903e9775df4e7343` |
| `data/raw/highscore-bc/training.csv` (1,991,824 rows, 625 games) | `1081f1d6f16e62386f577d55d6f58ff03141b70d4f95c299afb1e797f55dcbb7` |
| `data/raw/highscore-dagger2/training.csv` (2,080,485 rows, 1,225 games) | `7806e199dab6693dc4e05e732eaea7948a53e0054c8eafaeb26047c0a3fe7e53` |

Stage logs: `reports/highscore/2026-12-10-{pilot,bc,eval,oracle,repro,train,evalml,dagger,analyze}.out`.

## Hypotheses

| ID | Verdict | Evidence |
|---|---|---|
| H1 bitboard = engine | **Holds** | Test `bitboard_moves_equal_game_engine`: 10^6 seeded boards x 4 directions, 0 mismatches in grid, gain or changed flag (commit 5d73601, rerun in the final CI pass). |
| H2 games obey the rules | **Holds** | `oracle-replay.json`: 861,595 moves over the three evaluation traces replayed by `scripts/game_oracle.py`, 0 problems; spawn-4 share 0.09996 (z = -0.13) in the expectimax trace. |
| H3 expectimax strongest | **Holds** (with deviation D6) | Mean 427,735 (n=50) vs heuristic 8,453 (n=100), one-sided Mann-Whitney p = 1.09e-23; vs random 1,139, p = 1.09e-23; vs capped rollout teacher 18,917 (n=20), p = 4.2e-11. Reach 8192: 50/50 = 1.00 >= T_REACH_8192 = 0.50. |
| H4 BC beats heuristic | **Falsified** | BC pooled mean 2,403 (3 seeds x 100) vs heuristic 8,453, p = 1.000 (reverse direction p = 3.1e-44). |
| H5 DAgger improves imitation | **Falsified** | DAgger round 2 pooled mean 2,521 vs BC 2,403, p = 0.104 >= 0.05. Round 1: 2,283 (p = 0.81). |
| H6 behaviour metrics correct | **Holds** | `scripts/test_analyze_agent_behavior.py`: 30 tests on hand-computed fixtures (19 original + 11 death-structure); death metrics also matched an independent scratch implementation on the full expectimax trace. |
| H7 runs reproducible | **Holds** | `repro.json`: expectimax games 0-2 rerun, traces identical (true, true, true). |

## Fault-injection matrix

Faults were injected into copies in the session scratchpad, never into retained artifacts.

| ID | Injection | Observed | Exit | Verdict |
|---|---|---|---|---|
| F1 | JSON line 3 truncated | `analysis_failed reason=bad_json line_no=3` | 2 | Pass |
| F2 | 65,536 tile | `tile_65536_is_unrepresentable` returns `UnrepresentableTile`; `play_game` maps it to `end_reason=unrepresentable_tile` (`src/highscore.rs:225-236`). No end-to-end game reached 65,536, so the path is proven at unit level only. | test | Partial (stated) |
| F3 | `final_score`/`end_reason` removed from game 2 | `analysis_failed reason=missing_game_end line_no=2` | 2 | Pass |
| F4 | Action of move 6 changed to another legal move | oracle: `MISMATCH: seed 9200000 move 6`, exit 1; analyser exit 1 (`replay_mismatch`) | 1 | Pass |
| F5 | One row-table entry mutated; separately one spawn weight | `T-BB-DIFF` failed; depth-1 reference test failed; files restored | test fail | Pass |
| F6 | `--threads 5` | runner refused (exit 2, no output dir); CLI refused "threads must be in 1..=4" (exit 1) | 2 / 1 | Pass |
| F7 | `--first-game` beyond n_games | Replaced by resume (D2); `run_writes_rows_and_resumes_without_duplicates` passes | test | Pass (deviated) |

## Deviations (recorded, not hidden)

- D1: a new `benchmark highscore` subcommand instead of modifying `benchmark baseline`, so earlier results stay reproducible.
- D2: resume-by-game-id instead of `--first-game`.
- D3: legal-move property test on 1,000 boards at fixed depth 2 instead of 10^4 (search cost).
- D4: after the pilot, the investigator chose depth rule max(2, distinct-3) with a shared cache instead of the frozen 25 ms rule's choice; the frozen values were kept and the choice is recorded in `frozen-thresholds.json` (`deviation_2026_12_10`).
- D5: 50 expectimax evaluation games instead of 100 (median about 11 minutes per game on the shared host).
- D6: no uncapped rollout-teacher games; H3's teacher comparison uses the 20 capped (1,000-move) games in `reports/confirmatory/2026-10-07/teacher-r100.csv`.
- D7: imitation teacher is fixed-depth-2 expectimax (investigator's choice) rather than the evaluated agent.
- D8: RandomForest with fixed default settings (`--tune-trials 0`); one fixed fit took about 15 minutes (`models/bc-s42.log`), and tuning multiplies that by the trial count for each of nine fits.

## By-design limits

- BLOCKED-LIMIT-1: tiles of 65,536 cannot be represented in the 4-bit bitboard; such a game would end as right-censored (`unrepresentable_tile`). None occurred.
- Evaluation sizes are small for the search agent (n = 50); intervals in `behavior.json` reflect this.
