# Formal game validation (2026-10-07)

Scope: the 4x4 2048 rule engine in `src/game_engine/mod.rs` (merge, score, valid-move mask, terminal test, tile spawn).
Plans: `plans/09-Quality/02-Validation/02-game-validation.md` (validation) and `plans/09-Quality/01-Testing/03-game-testing.md` (testing).
This document supports engine-correctness claims only. It makes no claim about policy quality or about the AutoML framework.

## Method

An independent reference oracle, `scripts/game_oracle.py`, re-implements the rules without sharing code with the engine.

| Aspect | Engine (`src/game_engine`) | Oracle (`scripts/game_oracle.py`) |
|---|---|---|
| Language | Rust | Python 3.9.21 |
| Board | flat `[u32; 16]` | four row lists |
| Move | left-slide plus transpose / row-reversal for the other directions | traversal of coordinate lines ordered from the target wall; no transform |
| Merge | compaction then two-pointer scan | stack scan with a "just merged" flag |
| Terminal | no direction changes the board | local test: a tile has an empty or equal orthogonal neighbour |
| RNG | ChaCha8 | none (the oracle checks spawns, it does not generate them) |

Shared by necessity (part of the task specification, not of the implementation): row-major cell order and action ids 0=Up, 1=Down, 2=Left, 3=Right.

Independence limit. The oracle was written by the same author as the repository, so it is independent code but not an independent author or a third-party implementation.
It would not catch a misreading of the 2048 rules shared by both.
The rule set was therefore fixed first from the ticket's 15-case matrix and the standard single-merge-per-tile rule; the hand-derived cases appear in `game_oracle.py selftest`.

Three comparisons are run.

1. **Exhaustive line check.** All 6^4 = 1,296 rows over the tile alphabet {0,2,4,8,16,32} (`tests/fixtures/game_oracle/line_vectors.jsonl`): new row and score gained by `slide_row_left`.
2. **Randomized board differential.** The oracle generates boards (random density and tile magnitude, 9 hand-crafted boards including full/checkerboard, 2^16 and 2^17 tiles, and all-equal boards) and computes for each of the four directions the resulting board, score gain and changed flag, plus the valid-move mask and terminal flag.
   Rust (`tests/game_oracle_differential.rs`) compares `slide`, `execute_move`, `would_change`, `valid_mask` and `is_game_over` with the oracle's values.
   The committed fixture holds 1,510 boards (`board_vectors.jsonl`) and runs in `cargo test`.
   A large run used `generate --count 200000 --seed 777` (200,010 boards, 800,040 move comparisons; file sha256 `e826258f26dc7ba57138df5ae96e12a1cb59eb86f0dac8ce4342c5409850854b`, regenerable because Python's `random.Random` is seeded) through `GAME_ORACLE_VECTORS=<file>`.
3. **Seeded full-game replay.** `examples/game_trace.rs` plays games with the engine (random mover, or the repository `HeuristicPolicy` for long games and large tiles) and prints per move: valid mask before, action, board after the slide, score gain, cumulative score, spawn index and value, board after the spawn, and the engine's game-over flag.
   `game_oracle.py replay` recomputes every step independently and checks: mask equality, no move on a terminal board, no no-op accepted, slide result, gain and cumulative score, spawn lands in an empty cell with value 2 or 4, the board after spawn equals slide plus spawn, tile-sum conservation, the tile bound below, game-over flag, final board and score.
   It also runs two statistical checks: P(spawn is 4) = 0.1 and uniform choice among empty cells (flagged beyond 5 sigma; these are statistical, not exact).

## Results

| Check | Size | Result |
|---|---|---|
| Oracle self-test (hand-derived cases, left/right mirror symmetry, tile-sum conservation, local-vs-move-based terminal test agree on 2,000 random boards) | 8 hand cases + 2,000 boards | pass |
| Exhaustive rows (`slide_row_left`) | 1,296 rows | 0 mismatches |
| Committed board fixture (`cargo test`) | 1,510 boards x 4 directions | 0 mismatches |
| Large randomized board differential | 200,010 boards x 4 directions = 800,040 | 0 mismatches |
| Seeded random-mover replay, seeds 1..2000 | 2,000 games, 236,958 moves/spawns, max tile 256 | 0 problems; P(4) = 0.10006 (z = 0.10); worst per-cell placement z = 1.97 |
| Seeded heuristic-mover replay, seeds 1..300, 1,000-move cap | 300 games, 155,418 moves/spawns, max tile 1,024 | 0 problems; P(4) = 0.10021 (z = 0.28); worst per-cell placement z = 2.54 |
| Tile-sum and bound test in `cargo test` | 200 games | pass |

Trace file hashes (regenerate with `scripts/run_game_validation.sh`): random `8cd6feeeef7158b12cd95ccd38b7439cc5a3ce3ede5684c41e63bd098f95e472`, heuristic `6ee9bbe1df81dc47e3f0aa11bb5a422a627b6cfe2df8911b6305806b1ddcdfb3`.
Fixture sha256: `board_vectors.jsonl` `5303c681b5d07fcdfc24cea65f2bdb166fb5d73255ef64ced00ee7a77120645d`, `line_vectors.jsonl` `cb9da36fd43c1ff0635f0f1753b5e4ae8e1e1a3cbf197a7e0593e464b41e56cb`.

### Does the differential test have teeth?

Two deliberate engine mutants were applied and reverted.
Both were detected by the exhaustive-row test and the board differential.

- Score gain computed from the pre-merge tile instead of the merged value: row `[0,0,2,2]` gave gain 2, expected 4.
- A merge-suppression condition that breaks the single-merge rule: row `[0,4,2,2]` gave `[4,2,2,0]`, expected `[4,4,0,0]`.

### Finding raised by the oracle

The first oracle draft defined "terminal" as "no empty cell and no equal neighbours".
It disagreed with the engine only on the all-empty board, which is unreachable in play: the engine reports it terminal (no move changes it) and the draft did not.
The oracle's definition was corrected to "no legal move exists" (nothing can slide or merge), which is the engine's meaning, and the corrected definition is cross-checked against the move-based test on 2,000 random boards.
This is a definitional edge case on an unreachable board, not an engine defect.

Other engine findings from this pass (details in `reports/review/2026-10-07-adversarial-code-review/README.md`): merging two 2^31 tiles returned `ScoreOverflow` (now `TileOverflow`, atomic, tested), and `InvalidTile.index` reported the position in the compacted row rather than the row.

## Tile bound

**Proven bound used by this repository (elementary).**
Sliding and merging preserve the sum of the tiles, because a merge replaces two tiles of value a by one of value 2a.
Every executed (board-changing) move is followed by exactly one spawn of value 2 or 4: after a changing move there is at least one empty cell, since either some tile slid into an empty cell, or the tile count fell through a merge to at most 15.
The initial board holds two spawns.
So after m moves the tile sum is at most 4(m + 2), and no tile can exceed the tile sum.
With the project cap `max_moves = 1000` (all collection, rollout, benchmark and ablation runs), every tile is at most 4,008, so at most 2,048 as a power of two; a 4,096 tile needs at least 1,022 moves and cannot occur within the cap.
The replay checks the inequality `max tile <= 4 (moves + 2)` at every step of 2,300 games, and `cargo test` checks the sum bound at game end for 200 seeds.

**Not proven here.**
For an uncapped 4x4 game the commonly cited maximum is 131,072 (2^17).
This repository neither proves nor relies on that value, and the earlier 32,768 figure is not asserted as a maximum.
The engine stores tiles as `u32`, accepts any power of two on input (`from_grid`), and refuses a merge that would exceed `u32` (`TileOverflow`, board unchanged; tested at 2^31 + 2^31).
`state.rs` encodes tile / 32768 without clipping, so values above one are possible and valid for such boards.

**Empirical (not a bound).** Largest tile observed in these runs: 256 (random mover, 2,000 games) and 1,024 (heuristic mover, 300 games).

## Limitations

- Oracle and engine share an author and the task-level conventions listed above (see "Independence limit").
- The spawn RNG stream (ChaCha8) is not reproduced by the oracle; spawn legality, value set, and aggregate frequency are checked, but not that a specific seed yields a specific position.
  Seed-level reproducibility is covered by engine unit tests and the e2e determinism check, not by this oracle.
- Spawn frequency and uniformity checks are statistical with a 5-sigma alarm; they cannot detect small biases at these sample sizes.
- Boards with non-power-of-two tiles are rejected by the engine (`InvalidTile`) and are outside the oracle comparison.
- Boards with tiles beyond 2^17 are exercised only through the hand-crafted 2^17 pair and the 2^31 overflow test.
- This is automated validation by the author. No human peer review of the engine or of this document has occurred.

## Reproduce

```bash
scripts/run_game_validation.sh [work_dir]     # selftest, 200k-board differential, 2,300 replayed games
cargo test --test game_oracle_differential     # committed fixtures only
python3 scripts/game_oracle.py generate --out tests/fixtures/game_oracle/board_vectors.jsonl \
    --lines-out tests/fixtures/game_oracle/line_vectors.jsonl     # regenerate the fixtures (default seed 20261007)
```

Toolchain for these numbers: rustc 1.96.1, Python 3.9.21, aarch64-apple-darwin.
