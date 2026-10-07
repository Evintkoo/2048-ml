# Plan 03 — Game Testing: the repository status is explicit and evidence based

> **Status: COMPLETE (2026-10-07).** Every matrix row maps to an executed test, a separate differential test target runs against an independent oracle (`tests/game_oracle_differential.rs`), and an elementary tile bound is proven for the move-capped game; an uncapped maximum tile is deliberately not asserted.

**Goal:** State the current implementation and evidence boundary for game testing.
**Builds on:** [00](../../00-scope-and-traceability.md) — the project is supervised 4×4 2048 policy learning, and framework evaluation is a separate research track.

---

## Decision and evidence

**Every row below now maps to an executed test (section 2.1).** Score, move-count, and `u32` tile overflow are atomic and tested. The maximum tile is bounded by an elementary conservation argument for move-capped games (`reports/game_validation/2026-10-07/README.md`); no uncapped maximum is asserted.

> **Distinct from `02-Validation/02-game-validation.md`:** Testing = automated `cargo test` (this file). Validation = manual audit + property tests (that file).

## 1. Purpose
Automated unit coverage for 4×4 rules, spawns, and score tracking. The matrix is a coverage map, not a claim that every row has a test.

## 2. Matrix (15 Cases)

| # | Rule | Board Before → Action | Expected After | Score Δ | Seed |
|---|------|----------------------|----------------|---------|------|
| 1 | slide no-merge | `[2,0,4,0]` → Left | `[2,4,0,0]` | 0 | 42 |
| 2 | single merge | `[2,2,0,0]` → Left | `[4,0,0,0]` | +4 | 42 |
| 3 | double-merge | `[2,2,4,4]` → Left | `[4,8,0,0]` | +12 (4+8) | 42 |
| 4 | single-merge cap | `[2,2,2,0]` → Left | `[4,2,0,0]` | +4 (one merge only) | 42 |
| 5 | blocked / no-op | `[[2,4],[8,16]...]` full no adj equal → any dir | `would_change==false`, no spawn | 0 | 42 |
| 6 | full board no moves | filled checkerboard | `is_game_over()==true` | — | — |
| 7 | full board with merge | full but `[...] [2,2] ...]` | `is_game_over()==false` | — | — |
| 8 | max tile `32768` | tile 32768 present | remains valid; a merge to 65536 requires room for an equal tile | — | 42 |
| 9 | score overflow | near `u64::MAX` accumulation | checked score addition returns `Err` without partially updating the board | — | — |
| 10 | spawn determinism | `ChaCha8Rng(42)` | same spawn sequence re-run | — | 42 |
| 11 | spawn 90/10 | 1000 spawns seed 42 | ~900×2, ~100×4 (±3σ) | — | 42 |
| 12 | action mapping | state → model predict → 0..3 | `action in 0..3` | — | 42 |
| 13 | valid-move detection | property: brute `would_change` vs `execute_move` changes | must match for all 4 dirs | — | random |
| 14 | corner slide | `[0,0,0,2]` → Left | `[2,0,0,0]` | 0 | 42 |
| 15 | multi-row merges | two rows each mergable | both rows merge independently | sum deltas | 42 |

### 2.1 Case-to-test map

| Rows | Executed by |
|---|---|
| 1-4, 14, 15 | `slide_merges_each_tile_at_most_once`, `moves_work_in_all_directions`, `every_action_of_a_single_corner_tile_moves_it_to_the_requested_edge`, and `every_row_of_the_exhaustive_line_alphabet_matches_the_oracle` (all 1,296 rows over {0,2,4,8,16,32}) |
| 5 | `unchanged_moves_do_not_increment_score_or_count` and the no-op branch of `board_moves_masks_and_terminal_state_match_the_oracle` |
| 6, 7 | `terminal_board_rejects_every_move_as_unchanged`, `full_board_with_merge_is_not_over`, oracle fixtures (checkerboard, one-pair boards) |
| 8 | `reaching_2048_is_recorded_but_does_not_end_the_game`; oracle fixtures with 2^15 and 2^16 pairs and a 2^17 pair; `tile_sum_is_conserved_and_bounded_by_total_spawned_value` (2^31 + 2^31 returns `TileOverflow`, board unchanged) |
| 9 | `score_overflow_returns_error_without_mutating_board`, `move_count_overflow_returns_error_without_mutating_board` |
| 10, 11 | `seeded_spawn_is_reproducible_and_probability_checked`, `four_spawn_frequency_is_within_three_sigma`; oracle replay of 236,958 + 155,418 spawns (P(4) = 0.1001 and 0.1002) |
| 12 | `planned_multiclass_model_variants_fit_and_predict` (policy selects a legal move), `masked_argmax_ignores_invalid_moves_and_breaks_ties_by_action_order` |
| 13 | `would_change_matches_execution_for_deterministic_board_family` and 800,040 oracle move comparisons |

Existing tests in `src/game_engine/mod.rs` cover merge rules, all directions, no-op/terminal cases, seeded spawn behavior, spawn-frequency sampling, invalid actions/tiles, corner coordinates, randomized `would_change` consistency, and score/move-count overflow atomicity. The sampling replicate count and exact assertions should be checked in source when rerunning.

## 3. Assertions

Use existing `RawBoardState`, `GameSimulator`, and `ScoreTracker` APIs; the earlier pseudocode used APIs not present in the current source.

## 4. Metrics

No aggregate `GameTestMetrics` reporter is implemented; test assertions are unit-level.

## 5. Run

Game-engine unit tests live in `src/game_engine/mod.rs`; the dedicated target is `cargo test --test game_oracle_differential` (independent-oracle differential, exhaustive rows, tile-sum bound, error contracts). The seeded full-game replay is `scripts/run_game_validation.sh`. Cross-ref `09-Quality/02-Validation/02-game-validation.md` for independent validation; do not duplicate that content here.

## Implementation Record

- Added `tests/game_oracle_differential.rs` (separate target, 4 tests) with committed fixtures generated by the independent oracle `scripts/game_oracle.py`; 0 mismatches over 1,296 rows, 1,510 committed boards, and 800,040 further comparisons. Two injected engine mutants were detected. Added `TileOverflow` and a corrected `InvalidTile` index. Elementary tile bound: tile <= tile sum <= 4(moves + 2), hence <= 2,048 under `max_moves = 1000`; no uncapped maximum is claimed. Full report: `reports/game_validation/2026-10-07/README.md`.

---

## Verification (definition of done)

1. `test -f plans/09-Quality/01-Testing/03-game-testing.md` exits 0.
2. `grep -q '^# Plan 03 — ' plans/09-Quality/01-Testing/03-game-testing.md` exits 0.
3. `grep -q '^> \\*\\*Status:' plans/09-Quality/01-Testing/03-game-testing.md` exits 0.
4. `grep -q '^\*\*Goal:' plans/09-Quality/01-Testing/03-game-testing.md` exits 0.
5. `grep -q '^## Decision and evidence$' plans/09-Quality/01-Testing/03-game-testing.md` exits 0.
6. `grep -q '^## Open questions$' plans/09-Quality/01-Testing/03-game-testing.md` exits 0.
7. `grep -q '^## Later$' plans/09-Quality/01-Testing/03-game-testing.md` exits 0.
8. `bash /Users/evintleovonzko/Documents/works/kolosal/planout2/v2-ai-express/.claude/skills/writing-planout-plans/check-plan.sh plans/09-Quality/01-Testing/03-game-testing.md` exits 0.

## Open questions

- **Uncapped maximum tile is open by design.** The repository relies only on the move-capped bound; the commonly cited 131,072 maximum for an uncapped 4x4 game is neither proven nor used here.
- **Oracle independence is code-level only.** The oracle shares an author with the engine; an external third-party implementation was not run.

## Later

- **Complete the remaining research or implementation work recorded above.** It stays deferred until its prerequisites, compute budget, and measurable acceptance evidence are available.
