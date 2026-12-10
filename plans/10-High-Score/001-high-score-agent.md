# High-Score Agent, Imitation Policy and Behavioural Analysis Implementation Plan

Part 1: implementation plan. Part 2: test specification.

> **For agentic workers:** REQUIRED SUB-SKILL: `superpowers:subagent-driven-development` (or `superpowers:executing-plans` for inline execution). Steps use `- [ ]` checkboxes.

**Goal:** Build the highest-scoring 2048 agent the project can produce, train an AutoML policy that imitates it, measure both without a move cap, analyse how every agent plays and why the best one wins or loses, and report the best agent in the manuscript.

**Architecture:** A bitboard expectimax search (64-bit board, 4-bit tile exponents, precomputed 65,536-entry row tables for moves and board evaluation, chance nodes over every spawn, probability cut-off, transposition cache) becomes the high-score agent. Its own games supply the boards and labels for a behaviour-cloning corpus, followed by two DAgger rounds (play the learned policy with ε exploration, relabel the visited boards with expectimax, aggregate, retrain). Every evaluation game writes a JSON-lines trace. One Python analyser turns traces into play-style metrics, failure cases and teacher-learner disagreement. The existing `game_engine` stays the rule authority: the bitboard is proven equal to it, and every expectimax trace is replayed by the independent `scripts/game_oracle.py`.

**Tech Stack:** Rust 1.96.1 (verified 2026-12-10), `rand` 0.8, `rand_chacha` 0.3, `rayon` 1.10, `clap` 4.4, `serde_json` 1.0 (all from `Cargo.toml`). Python 3.9.21 with pandas 2.3.3, matplotlib 3.9.4, scipy 1.13.1 (verified 2026-12-10). LaTeX via `latexmk` (existing `scripts/build_report.sh`).

**Spec:** None. Derived from the 2026-12-09/10 conversation: the confirmatory study's policies score like random (1,142 vs 1,129). The rollout labeller as a player scores 18,917 with 16/20 games reaching 2048 at the 1,000-move cap (`reports/confirmatory/2026-10-07/diagnosis-2026-12-09.md`). Investigator decisions (2026-12-10): search agent plus imitation policy; no move cap for high-score runs; up to 4 threads alongside the running study; behavioural analysis covers play-style metrics, a code walk-through and failure analysis.

**Status:** ✅ DONE — landed `src/search/{mod,bitboard,expectimax}.rs`, `src/highscore.rs`, `benchmark highscore` in `src/main.rs`, `scripts/run_highscore_pipeline.py`, `scripts/analyze_agent_behavior.py` (+ tests), `report/sections/04b-highscore.tex`, `reports/highscore/2026-12-10/PROOF-LOG.md`. H4 and H5 falsified (see proof log).

## What the operator does

1. Approve this plan (Preflight gate below). Time: reading.
2. Nothing during the run. The executor builds, tests and runs everything at `nice -n 10` with at most 4 threads. The declared confirmatory pipeline keeps running at 1 worker.
3. At the end, open `report/report.pdf`, new section "High-score agent and behavioural analysis (exploratory)", and `reports/highscore/<date>/PROOF-LOG.md`. Time: about 20 minutes.

Expected wall clock (estimates, frozen to measured values in Task 4): build and tests about 2 h on this loaded machine; expectimax evaluation about 3-6 h; imitation corpus plus 2 DAgger rounds about 6-10 h; analysis and report about 1 h.

## Logging and debugging

All events go to stderr as one JSON object per line: `{"ts","level","event",...fields}`. Runs use `info`. `--log-level debug` is for development only.

| Event | Level | Emitter | Fields | Rate |
|---|---|---|---|---|
| `run_start` | info | `benchmark baseline`, `data-collector collect` | agent, n_games, seed, max_moves, threads, search config (depth rule, prob cut-off), git revision | 1 per run |
| `game_end` | info | same | game_id, seed, score, max_tile, move_count, game_over, ms, ms_per_move, end_reason (`game_over`, `move_limit`, `unrepresentable_tile`) | 1 per game |
| `run_end` | info | same | games, mean_score, max_score, reach shares for 2048/4096/8192/16384/32768, elapsed_s, output paths + sha256 | 1 per run |
| `run_failed` | error | same | phase (`build_tables`, `play`, `write_trace`, `write_csv`), game_id, error kind | ≤1 per run |
| `search_move` | debug | expectimax | move_index, depth, nodes, cache_hits, ms, chosen, per-direction value | 1 per move |
| `analysis_done` | info | `analyze_agent_behavior.py` | agents, games, trace sha256s, output paths | 1 per run |
| `analysis_failed` | error | same | file, line_no, reason (`bad_json`, `missing_game_end`, `replay_mismatch`) | ≤1 per run |

- **Redaction:** logs carry numbers, agent names and repo-relative paths only. No home-directory paths, no raw error strings from outside the crate.
- **Diagnosability:** every failure names its phase and game_id at info or error level, so a failed run can be resumed from the game that failed.
- **Size cap:** at `info` a run logs at most `3 + n_games` lines. `debug` is never used for recorded runs.
- **Alert rule (operator runbook):**
  - `run_failed`: read `phase` and `game_id`, then rerun with `--first-game <game_id>`. Outputs are appended, and existing games are skipped by game_id.
  - `end_reason = unrepresentable_tile`: the game reached 65,536. It is kept and reported as censored (see Risks).
- **Tests:** each event has a test asserting it is emitted with its fields (Part 2, `T-LOG-*`).

## Scope

**In scope:**
- `src/search/` (bitboard, tables, expectimax);
- `benchmark baseline` gains `--agent expectimax|rollout`, `--max-moves`, `--threads`, `--trace`, `--first-game`;
- `data-collector collect` gains `--source expectimax` and `--relabel expectimax` (DAgger);
- `scripts/analyze_agent_behavior.py`;
- `scripts/run_highscore_pipeline.py`;
- report section `report/sections/04b-highscore.tex` plus generated tables and figures;
- abstract and conclusion lines that point to the section;
- ledger rows.

**Platform and standalone rules:**
- **No service dependencies:** everything runs offline on macOS or Linux.
- **Rule authority:** the bitboard never decides rules on its own authority. It is proven equal to `game_engine` (H1), and expectimax games are replayed by the oracle (H2).
- **Seeds:** all seeds are explicit. Expectimax is deterministic given a board, and spawns come from the engine's seeded ChaCha8.

## Stack and versions

| Component | Version | Source |
|---|---|---|
| rustc | 1.96.1 | `rustc --version`, 2026-12-10 |
| rand / rand_chacha / rayon | 0.8 / 0.3 / 1.10 | `Cargo.toml` |
| Python / pandas / matplotlib / scipy | 3.9.21 / 2.3.3 / 3.9.4 / 1.13.1 | import check, 2026-12-10 |

**Gaps this plan closes:**
1. There is no agent above about 20k points, and every game is capped at 1,000 moves.
2. The ML policies learn from random-play boards and play like random.
3. There is no per-move trace or behavioural metric for any agent.
4. The report has no account of how agents play, nor of the best agent.

## Alternatives considered

| Option | Verdict | Reason |
|---|---|---|
| Expectimax on bitboards with a tuned evaluation (monotonicity, empty cells, merges, tile sum; weights of the public nneonneo solver) | **Chosen** | Best-documented high scorer that needs no training run. It is deterministic, fits in memory and is fast with row tables. |
| More rollouts for the existing rollout teacher | Rejected as high-score agent; kept as a comparison | Random-continuation value is noisy and slow (up to 400 rollouts per move). It reached 2048 but plateaus. |
| n-tuple network trained by TD learning, plus expectimax | Rejected for this run | Highest published scores, but needs millions of self-play games of training (days on 4 threads) and a new training stack outside the AutoML framework. Recorded as future work. |
| Reuse `RawBoardState` inside the search (no bitboard) | Rejected | It allocates a `Vec` per move and per merge list. The search visits about 10^5-10^6 nodes per move, so it would be about 100× too slow. |

## Risks

| Risk | Likelihood | Mitigation | Pinned by test |
|---|---|---|---|
| Bitboard slides differ from the engine (wrong scores or illegal moves) | Medium | Differential equality over 10^6 random boards × 4 directions, plus oracle replay of every trace | H1 `T-BB-DIFF`, H2 `T-ORACLE-REPLAY` |
| 4-bit cells cannot hold 65,536 (exponent 16) | Low per game (expected <5%) | `Bitboard::try_from_grid` returns `UnrepresentableTile`. The game ends with `end_reason=unrepresentable_tile` and is reported as right-censored, never dropped. By-design limit (BLOCKED-LIMIT-1). | F2 `T-BB-65536` |
| Search too slow at the chosen depth (games take hours) | Medium | Pilot of 5 games freezes depth rule and cut-off (Task 4). Fallback: depth rule minus 1, recorded. | `T-PILOT-BUDGET` in Task 4 |
| Imitation policy stays near random (features too weak: 17 raw values) | Medium | DAgger rounds. The report states the result whatever it is; no extra features are added mid-run (that would be a new plan). | H4/H5 are falsifiable, and failure is reported |
| Training memory above the 3 GB cap | Low | Corpus capped at 2.4 M rows (same as the current corpus, which peaked at 2.06 GB) | `T-CORPUS-ROWS` |
| CPU contention with the declared study | Medium | Hard cap of 4 threads, `nice -n 10`, never overlap Cargo builds | Preflight check |
| Behavioural metric code wrong | Medium | Hand-built fixture traces with hand-computed expected values. Metrics are computed from boards replayed by the oracle, not from engine-reported fields. | H6 `T-BEH-*` |

## Requirements

- **FR1** The expectimax agent MUST pick only legal moves and MUST be deterministic for a given board.
- **FR2** `benchmark baseline` MUST support `--agent expectimax|rollout|heuristic|random`, `--max-moves N` (default 1000, unchanged for existing runs), `--threads K` (K ≤ 4 enforced in the runner script), `--trace PATH` and `--first-game G`.
- **FR3** Each trace line MUST be one game step: `game_id, seed, move_index, board_before (16 ints), action, gain, spawn {index,value}`. Each game MUST end with a `game_end` line holding score, max_tile, move_count and end_reason.
- **FR4** `data-collector collect --source expectimax` MUST write the existing `2048-action-policy-v2` schema with label = expectimax action. `--relabel expectimax` MUST relabel boards from a given policy's ε-greedy games (DAgger).
- **FR5** `scripts/analyze_agent_behavior.py` MUST compute, per agent:
  - move shares;
  - max-tile location shares (corner, edge, interior);
  - row and column monotonicity;
  - empty cells and merges per move by game phase (phase = current max tile);
  - moves to reach each tile 256…32768;
  - ending-board patterns;
  - for the best agent, the 20 moves before game over in every lost game;
  - for the ML policy, the disagreement rate with expectimax by phase.
- **FR6** The report MUST contain:
  - a high-score results table (mean, SD, 95% CI, median, max, reach shares);
  - behavioural figures (max-tile position heatmap, empty cells by phase, reach curve);
  - a code walk-through with `file:line` references;
  - failure analysis of the best agent;
  - an "exploratory, not part of the declared study" statement.
- **NFR1** High-score runs MUST use at most 4 threads at `nice -n 10`, and peak RSS SHOULD stay under 1 GB for search runs. Training stays under the existing 3 GB watchdog.
- **NFR2** The declared confirmatory study MUST NOT be modified or paused.
- **NFR3** All outputs MUST carry sha256 in a manifest, and reruns of the same seed MUST produce byte-identical traces.

## Acceptance: hypotheses and proofs

| ID | Hypothesis | Experiment | Deciding observable | Falsified if |
|---|---|---|---|---|
| H1 | The bitboard move function equals `RawBoardState::execute_move` | 10^6 random boards (tile exponents 0-15, seeded), all 4 directions | mismatches in grid, gain or changed flag | any mismatch |
| H2 | Expectimax games obey the rules | `game_oracle.py replay` on every expectimax trace (independent Python code) | replay mismatches | any mismatch |
| H3 | Expectimax is the strongest agent | 100 uncapped games, seeds `T_SEED_EVAL`+0..99; compare with heuristic (100, uncapped), rollout teacher (20, uncapped) and random (100) | mean score; one-sided Mann-Whitney vs each | p ≥ `T_ALPHA` vs any other agent, or share reaching 8192 < `T_REACH_8192` |
| H4 | Behaviour cloning on expectimax boards beats the heuristic | 3 seeds of tuned RF on the BC corpus, 100 uncapped games each | pooled mean score vs heuristic mean, Mann-Whitney | p ≥ `T_ALPHA` |
| H5 | DAgger improves the imitation policy | round 2 vs round 0 (BC), same 100 eval seeds, 3 model seeds | pooled mean score, Mann-Whitney | p ≥ `T_ALPHA` |
| H6 | Behavioural metrics are correct | fixture traces with hand-computed metrics | metric equality (exact, or 1e-9 for floats) | any difference |
| H7 | Runs are reproducible | rerun expectimax seeds +0..+2 | sha256 of trace | any difference |

H3-H5 are scientific hypotheses: a falsification is a result that gets reported, not a run failure. H1, H2, H6 and H7 are instrument proofs: a falsification stops the run.

**Named thresholds:**

| Name | Value | Basis |
|---|---|---|
| `T_ALPHA` | 0.01 (H3), 0.05 (H4, H5); Holm-corrected within each hypothesis | Fixed a priori |
| `T_REACH_8192` | 0.50 | Fixed a priori; well below the published solver reach, so a failure signals a defect or a weaker port |
| `T_SEED_EVAL` | 9,200,000 | Unused by every existing run (existing ranges: 5,000,000-5,019,999 corpus A; 7,000,000+ corpus B; 9,100,000-9,100,019 teacher test) |
| `T_MAX_MOVES` | 1,000,000 (safety only) | A game that hits it is reported as `move_limit` |
| `T_PROB_CUTOFF`, `T_DEPTH_RULE` | frozen in Task 4 from the pilot | Measured once, never edited afterwards |
| `T_CORPUS_ROWS` | 2,400,000 | Memory parity with the current corpus |

**Fault-injection matrix** (edit exactly one input):

| ID | Edit | Expected phase | Status | Exit |
|---|---|---|---|---|
| F1 | Corrupt one JSON line in a trace | analyser `parse` | `analysis_failed reason=bad_json line_no=N` | 2 |
| F2 | Board containing 65,536 | `play` | `game_end end_reason=unrepresentable_tile`, run continues | 0 |
| F3 | Delete the `game_end` line of one game | analyser `parse` | `analysis_failed reason=missing_game_end` | 2 |
| F4 | Change one action in a trace | oracle replay | `replay_mismatch` at that move | 1 |
| F5 | Mutate one row-table entry (mutation check) | test | `T-BB-DIFF` fails | test fail |
| F6 | `--threads 5` passed to the runner | runner preflight | refused, "threads > 4" | 2 |
| F7 | `--first-game` beyond n_games | CLI validation | error, no files touched | 2 |

**Given/When/Then:**

| # | Given | When | Then | Req | Test |
|---|---|---|---|---|---|
| 1 | a random board | the bitboard and the engine apply a direction | grids, gains and changed flags are equal | FR1 | T-BB-DIFF |
| 2 | a fixed board | expectimax is asked twice | the same move both times, and it is legal | FR1 | T-EXP-DET, T-EXP-LEGAL |
| 3 | `--agent expectimax --max-moves 1000000 --trace t.jsonl` | 2 games run | 2 `game_end` lines, CSV rows match the trace | FR2, FR3 | T-CLI-TRACE |
| 4 | an expectimax trace | the oracle replays it | zero mismatches | H2 | T-ORACLE-REPLAY |
| 5 | fixture traces | the analyser runs | metrics equal the hand-computed values | FR5 | T-BEH-* |
| 6 | a model and `--relabel expectimax` | collection runs | labels equal expectimax choices on those boards | FR4 | T-DAGGER-LABEL |

## Execution contract: one shot, nothing left open

**Preflight gate** (all must hold before Task 1; otherwise print the missing list and stop):
1. The investigator has approved this plan (go-ahead in conversation).
2. No Cargo process is running (`pgrep -x cargo` empty). Builds use `-j 2 --target-dir target/diag`, never `target/rel2`, which the running study uses.
3. Free disk ≥ 10 GB (traces plus corpora estimated < 4 GB).
4. The declared study is alive or finished, and its process is not touched.
5. Load check: 4 threads are available without pushing the machine further. If the 1-minute load average exceeds 3 × cores at start, wait (polling every 10 minutes) and record it.

**Rules:**
- No stub, TODO, skip, xfail or "decide later". The DAgger round count is fixed at 2, and models are tuned RF seeds 42, 43, 44 (the declared study's primary model).
- **By-design limit BLOCKED-LIMIT-1:** 4-bit cells cannot hold 65,536. Games that reach it are right-censored and reported with that label.
- `T_PROB_CUTOFF` and `T_DEPTH_RULE` are frozen once from the Task 4 pilot and written to `reports/highscore/<date>/frozen-thresholds.json` before Task 5.
- **Done means:**
  - H1, H2, H6 and H7 hold;
  - H3-H5 are decided with run ids in `PROOF-LOG.md`;
  - `cargo test` (the package's tests), `cargo clippy -- -D warnings` and `scripts/ci-check.sh` are green;
  - the report builds.
- **Failure partway:** stop at the failing task, keep partial outputs under `reports/highscore/<date>/` with a `FAILED.md` naming the task, the failing proof and the log path, and leave no running processes.
- **Out of scope:** pushing or merging; editing the declared study's protocol, its outputs or its results section; n-tuple TD learning.

## Global Constraints

- At most 4 threads, `nice -n 10`, Cargo `-j 2`, and no overlapping Cargo runs.
- The default `--max-moves` stays 1000, so existing commands and the declared study are byte-for-byte unchanged (`T-CLI-DEFAULT`).
- `game_engine` stays the rule authority; the search never writes game state.
- Commit after each task with the message given. Do not push.

## Review Focus

1. Bitboard slide and merge rules: the single-merge-per-tile rule, and the score gain on merges (H1).
2. Spawn model in chance nodes: P(4) = 0.1 matches the engine's `spawn_prob_4`.
3. That `--max-moves` default and agent dispatch leave existing outputs identical.
4. Whether DAgger relabeling uses the board before the move, and whether ε games stay seeded.
5. That behavioural metrics are computed from replayed boards, not from engine-reported fields.

## Decisions (all settled)

| # | Decision | Source |
|---|---|---|
| D1 | High-score agent: bitboard expectimax; imitation via AutoML tuned RF | Investigator, 2026-12-10 |
| D2 | No move cap for high-score runs (safety limit 10^6), declared study keeps 1,000 | Investigator, 2026-12-10 |
| D3 | ≤ 4 threads alongside the running study | Investigator, 2026-12-10 |
| D4 | Behavioural analysis: play-style metrics, code walk-through, failure analysis | Investigator, 2026-12-10 |
| D5 | Section is exploratory, separate from the declared confirmatory results | Protocol integrity |
| D6 | Eval games: 100 for expectimax, heuristic, random and each ML policy; 20 for the rollout teacher (cost) | Budget |

## File Structure

```
src/search/mod.rs              pub use; Agent trait impl for expectimax
src/search/bitboard.rs         Bitboard(u64), try_from_grid, to_grid, row tables, moves  (tests inline: T-BB-*)
src/search/expectimax.rs       Expectimax { depth rule, prob cutoff, cache }, select_move, eval tables (tests inline: T-EXP-*)
src/search/trace.rs            TraceWriter (JSONL step + game_end)                       (tests inline: T-TRACE-*)
src/main.rs                    baseline flags; collect --source/--relabel                 (tests: tests/highscore_cli.rs)
src/collection.rs              CollectionSource::Expectimax, relabel path                 (tests inline: T-DAGGER-*)
tests/highscore_cli.rs         CLI end-to-end: T-CLI-*, T-ORACLE-REPLAY, F2, F6, F7
scripts/analyze_agent_behavior.py      metrics, failure cases, disagreement, figures
scripts/test_analyze_agent_behavior.py fixtures + T-BEH-*, F1, F3
scripts/run_highscore_pipeline.py      orchestrates Tasks 5-8, thread cap, manifests
scripts/test_run_highscore_pipeline.py T-RUN-*, F6
tests/fixtures/traces/*.jsonl          hand-built fixture traces
report/sections/04b-highscore.tex      new section (generated tables/figures via build_report_tables.py)
```

Mirrored tests: inline `#[cfg(test)]` modules for Rust source files (repository convention), plus `scripts/test_<name>.py` for each new script. `T-MIRROR` asserts that each new `scripts/*.py` has a `scripts/test_*.py` partner and that each new `src/search/*.rs` has a `#[cfg(test)]` module.

## Tasks

### Task 1: Bitboard and row tables
**Tests:** T-BB-ROUNDTRIP, T-BB-DIFF (H1), T-BB-65536 (F2), T-BB-GAIN, T-MIRROR
**Creates:** `src/search/mod.rs`, `src/search/bitboard.rs`; **Modifies:** `src/lib.rs` (`pub mod search;`)
**Interfaces:**
```rust
pub struct Bitboard(pub u64);
impl Bitboard {
    pub fn try_from_grid(grid: &[u32; 16]) -> Result<Self, SearchError>;  // UnrepresentableTile(u32)
    pub fn to_grid(self) -> [u32; 16];
    pub fn apply(self, d: Direction, t: &Tables) -> (Bitboard, u64 /*gain*/);  // unchanged board ⇒ same value
    pub fn empty_count(self) -> u32;
}
pub struct Tables { /* left/right row results, gains, heuristic row scores */ }
impl Tables { pub fn build() -> Self; }
```
- [ ] Write the T-BB tests (differential against `RawBoardState::execute_move`, 10^6 seeded boards)
- [ ] `cargo test -j 2 --target-dir target/diag search::bitboard` → expect FAIL (module missing)
- [ ] Implement tables and moves (transpose for up/down)
- [ ] Run → expect PASS. Mutation check (F5): copy the source to the scratchpad, flip one table entry, confirm T-BB-DIFF fails, restore from the copy.
- [ ] Commit: `feat(search): add bitboard with row tables proven equal to the game engine`

**Acceptance:** H1, F2, F5.

### Task 2: Expectimax agent
**Tests:** T-EXP-LEGAL, T-EXP-DET, T-EXP-HAND (3 hand-checked boards where one move is clearly forced or clearly best), T-EXP-SPAWN (chance probabilities sum to 1, P(4) = 0.1)
**Creates:** `src/search/expectimax.rs`
**Interfaces:**
```rust
pub struct ExpectimaxConfig { pub prob_cutoff: f64, pub depth_rule: DepthRule, pub spawn_prob_4: f64 }
pub enum DepthRule { Fixed(u32), DistinctTilesMinus(u32 /*k*/, u32 /*min*/) }
pub struct Expectimax { config: ExpectimaxConfig, tables: Tables }
impl Expectimax {
    pub fn select_move(&self, board: &RawBoardState) -> Result<(Direction, SearchStats), SearchError>;
}
pub struct SearchStats { pub depth: u32, pub nodes: u64, pub cache_hits: u64, pub values: [Option<f64>; 4] }
```
Evaluation: per-row table score using the nneonneo weights (lost penalty 200,000; monotonicity power 4, weight 47; sum power 3.5, weight 11; merges 700; empty 270). Transposition cache per root move, keyed by (board, depth).
- [ ] Tests → FAIL → implement → PASS
- [ ] Commit: `feat(search): add expectimax agent over bitboards`

**Acceptance:** FR1.

### Task 3: CLI flags and traces
**Tests:** T-CLI-DEFAULT (existing `--agent heuristic` output byte-identical to the stored `reports/confirmatory/2026-10-07/scores/heuristic.csv` regenerated with the same seed and n), T-CLI-TRACE, T-ORACLE-REPLAY (H2), T-LOG-RUN, T-LOG-GAME, T-LOG-FAIL, F2, F7, T-TRACE-SCHEMA
**Creates:** `src/search/trace.rs`, `tests/highscore_cli.rs`; **Modifies:** `src/main.rs`
- [ ] Tests → FAIL → implement:
  - `--agent expectimax|rollout`, `--max-moves`, `--threads` (rayon pool over games), `--trace`, `--first-game`;
  - JSON log events;
  - the existing CSV schema, plus a `max_tile` and `end_reason` column in a sibling `*.meta.csv` so the existing CSV schema is untouched.
- [ ] PASS → commit: `feat(benchmark): add expectimax and rollout agents, uncapped games and JSONL traces`

**Acceptance:** H2, F2, F7, FR2, FR3.

### Task 4: Pilot and freeze search settings
**Tests:** T-PILOT-BUDGET: pilot output exists and `frozen-thresholds.json` validates against its schema.
- [ ] Run 5 expectimax games (seeds 9,300,000+, outside the eval range), 4 threads, with candidate depth rules `DistinctTilesMinus(2,3)` and `prob_cutoff 1e-4`.
- [ ] Rule:
  - if the mean is ≤ 25 ms/move, freeze it;
  - otherwise try `DistinctTilesMinus(3,2)`, then `Fixed(3)`;
  - freeze the first one ≤ 25 ms/move.
  
  25 ms/move × about 20k moves × 100 games / 4 threads ≈ 3.5 h.
- [ ] Write `reports/highscore/<date>/frozen-thresholds.json`.
- [ ] Commit: `chore(highscore): freeze expectimax search settings from pilot`

**Acceptance:** `T_PROB_CUTOFF` and `T_DEPTH_RULE` are frozen.

### Task 5: High-score evaluation
**Tests:** T-RUN-THREADCAP (F6), T-RUN-MANIFEST, H7 rerun check
**Creates:** `scripts/run_highscore_pipeline.py`, `scripts/test_run_highscore_pipeline.py`
- [ ] Tests → FAIL → implement → PASS.
- [ ] Run, all uncapped and with traces:
  - expectimax, 100 games;
  - heuristic, 100 games;
  - random, 100 games;
  - rollout teacher, 20 games.
- [ ] Oracle-replay every expectimax trace (H2). Rerun 3 seeds to check H7.
- [ ] Commit: `feat(highscore): run uncapped high-score evaluation with manifests`

**Acceptance:** H2, H3, H7, F6.

### Task 6: Behaviour-cloning corpus and fits
**Tests:** T-DAGGER-LABEL (expectimax source labels = `select_move` on the stored boards), T-CORPUS-ROWS
**Modifies:** `src/collection.rs`, `src/main.rs`
- [ ] Tests → FAIL → implement `--source expectimax` → PASS.
- [ ] Collect from expectimax games on seeds 9,400,000+ until `T_CORPUS_ROWS` rows (whole games only). Validate and register through the existing `data-collector validate/register`.
- [ ] Train tuned RF with seeds 42, 43, 44 through `train`, under the 3 GB watchdog.
- [ ] Evaluate each on 100 uncapped games (seeds `T_SEED_EVAL`+0..99) with traces.
- [ ] Commit: `feat(collect): add expectimax-labelled behaviour-cloning corpus`

**Acceptance:** H4, FR4.

### Task 7: DAgger rounds 1-2
**Tests:** T-DAGGER-EPS (ε games seeded and reproducible), T-DAGGER-AGG (the aggregate corpus equals the union, keeps whole games, and is capped at `T_CORPUS_ROWS` by keeping the newest games)
- [ ] For r = 1, 2:
  1. Play the round r-1 best-seed policy with ε = 0.1 on new seeds (9,500,000 + r × 100,000).
  2. Relabel the visited boards with expectimax.
  3. Aggregate the new boards with the previous corpus, up to the cap.
  4. Retrain seeds 42-44.
  5. Evaluate on 100 uncapped games.
- [ ] Commit: `feat(collect): add expectimax relabelling for DAgger rounds`

**Acceptance:** H5.

### Task 8: Behavioural analysis
**Tests:** T-BEH-MOVESHARE, T-BEH-CORNER, T-BEH-MONO, T-BEH-EMPTY-PHASE, T-BEH-REACH, T-BEH-LASTMOVES, T-BEH-DISAGREE, F1, F3, T-LOG-ANALYSIS
**Creates:** `scripts/analyze_agent_behavior.py`, `scripts/test_analyze_agent_behavior.py`, `tests/fixtures/traces/*.jsonl`
- [ ] Hand-build 3 fixture traces with hand-computed metrics.
- [ ] Tests → FAIL → implement → PASS.
- [ ] Run on all traces from Tasks 5-7. Output goes to `reports/highscore/<date>/behavior.json`, `figures/*.pdf` and `failures.md`.
- [ ] Disagreement: relabel ML-policy game boards with expectimax and report the rate by phase.
- [ ] Commit: `feat(analysis): add behavioural analysis of agent traces`

**Acceptance:** H6, F1, F3, FR5.

### Task 9: Report section
**Tests:**
- the report builds;
- T-REPORT-NUMBERS: every number in `04b-highscore.tex` comes from a `\input{generated/...}` macro, with no hand-typed results;
- `chktex` is clean on the new file.

**Creates:** `report/sections/04b-highscore.tex`; **Modifies:** `scripts/build_report_tables.py`, `report/report.tex`, `00-abstract.tex` (one sentence), `06b-conclusion.tex` (one paragraph), `06-limitations.tex` (BLOCKED-LIMIT-1, exploratory status, eval sizes)

Section content:
1. The exploratory statement.
2. Agents and settings.
3. High-score table.
4. Reach curve.
5. Code walk-through: how each agent decides, with `file:line`, written against the final code.
6. Play-style metrics and figures.
7. Best-agent failure analysis.
8. Imitation and DAgger results with teacher-learner disagreement.
9. What this means for RQ3.

- [ ] Tests → FAIL → implement → PASS. `scripts/build_report.sh`.
- [ ] Commit: `docs(report): add high-score agent and behavioural analysis section`

**Acceptance:** FR6.

### Task 10: Proof log and ledger
- [ ] Write `reports/highscore/<date>/PROOF-LOG.md`: each H and F with its run id, command, output sha256 and verdict.
- [ ] Add rows to `PLAN-TICKET-LEDGER.md` and to `plans/README.md` (series 10). Set this plan's Status to ✅ DONE with the files that landed.
- [ ] Run `cargo test -j 2 --target-dir target/diag`, `cargo clippy -j 2 --target-dir target/diag -- -D warnings` and `scripts/ci-check.sh`.
- [ ] Commit: `docs(plans): record high-score plan proofs and ledger`

**Acceptance:** all H and F ids are listed with evidence.

## Rollout and rollback

- **Rollout:** additive commands and flags with unchanged defaults. Nothing ships beyond the repo.
- **Rollback:** revert the task commits. Outputs live under `reports/highscore/` and `data/raw/highscore-*`, apart from the declared study's files.
- **Rollback trigger:** T-CLI-DEFAULT fails, or the declared study's process is disturbed.
- **Hand-offs:** none.

---

# Part 2: test specification

### `src/search/bitboard.rs` (inline)
- `T-BB-ROUNDTRIP`: for 10^5 seeded grids with exponents 0-15, `to_grid(try_from_grid(g)) == g`.
- `T-BB-DIFF`: for 10^6 seeded grids × 4 directions, `apply` equals `RawBoardState::from_grid(g).execute_move(d)` in grid, gain and changed flag. Helper: `fn random_grid(rng: &mut ChaCha8Rng) -> [u32; 16]`.
- `T-BB-GAIN`: on `[2,2,4,4 | 0…]` with Left, gain = 12 and row = `[4,8,0,0]`; on `[2,2,2,2]` with Left, the row is `[4,4,0,0]` (each tile merges at most once).
- `T-BB-65536`: a grid with 65,536 → `Err(UnrepresentableTile(65536))`.

### `src/search/expectimax.rs` (inline)
- `T-EXP-LEGAL`: on 10^4 seeded mid-game boards, the chosen move satisfies `would_change`.
- `T-EXP-DET`: the same board gives the same move and equal `values`.
- `T-EXP-HAND`:
  - a board where only Left is legal → Left;
  - a board where Right merges two 1024s into a corner while the others break the chain → Right;
  - a board one move from full, where only one move avoids game over → that move.
- `T-EXP-SPAWN`: the chance-node weights for a board with k empty cells sum to 1 ± 1e-12, and the 4-weight equals 0.1/k.

### `src/search/trace.rs` (inline)
- `T-TRACE-SCHEMA`: a step line round-trips through serde with the exact keys from FR3, and a `game_end` line carries the end_reason enum values.

### `tests/highscore_cli.rs`
- `T-CLI-DEFAULT`: `benchmark baseline --agent heuristic --n-games 20 --seed 42` is byte-identical before and after the change. The pre-change output is stored as a fixture in Task 3, step 1.
- `T-CLI-TRACE`: 2 expectimax games, uncapped. The trace has 2 `game_end` lines, and step counts equal the CSV `move_count`.
- `T-ORACLE-REPLAY`: runs `python3 scripts/game_oracle.py replay` on that trace → exit 0. F4 variant: flip one action → exit 1.
- `T-LOG-RUN` / `T-LOG-GAME` / `T-LOG-FAIL`: parse the stderr JSON. The fields are present; `run_failed` is produced by an unwritable `--trace` path, with `phase = write_trace`.
- F2: an injected start grid with 65,536 (test-only `--start-grid` hidden flag) → `end_reason = unrepresentable_tile`, exit 0.
- F7: `--first-game 5 --n-games 3` → exit 2, no output file.

### `src/collection.rs` (inline)
- `T-DAGGER-LABEL`: for a 2-game expectimax-source collection, every row's label equals `Expectimax::select_move` on the board rebuilt from the features.
- `T-DAGGER-EPS`: two runs with the same seed and ε = 0.1 produce identical boards.
- `T-DAGGER-AGG`: aggregating corpora A and B keeps whole games, caps at the row limit by dropping the oldest games, and preserves the schema.
- `T-CORPUS-ROWS`: the collection stops at whole games with rows ≤ `T_CORPUS_ROWS`.

### `scripts/test_analyze_agent_behavior.py`
- `T-BEH-MOVESHARE`: a 4-step fixture with actions U, L, L, R → shares 0.25, 0, 0.5, 0.25.
- `T-BEH-CORNER`: fixture boards with the max tile at index 0, 1 and 5 → corner 1/3, edge 1/3, interior 1/3.
- `T-BEH-MONO`: a hand-computed monotonicity value on 2 boards.
- `T-BEH-EMPTY-PHASE`: mean empty cells grouped by max-tile phase match the hand-computed values.
- `T-BEH-REACH`: the first move index at which 256/512 appear.
- `T-BEH-LASTMOVES`: the last-20 extraction on a lost game of 25 steps gives steps 5-24.
- `T-BEH-DISAGREE`: with a stub label column (fixture data, not a mock of code), the rate by phase is hand-computed.
- F1: a corrupt JSON line → exit 2 with `bad_json` and the line number.
- F3: a missing `game_end` → exit 2 with `missing_game_end`.
- `T-LOG-ANALYSIS`: the `analysis_done` line contains the trace sha256s.

### `scripts/test_run_highscore_pipeline.py`
- `T-RUN-THREADCAP` (F6): `--threads 5` → exit 2.
- `T-RUN-MANIFEST`: after a 2-game dry run, the manifest lists every output with a correct sha256.
- `T-MIRROR`: every new `scripts/*.py` has a test partner, and every `src/search/*.rs` has `#[cfg(test)]`.
