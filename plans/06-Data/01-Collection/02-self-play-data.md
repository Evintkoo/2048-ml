# Plan 02 — Self-Play Data: the repository status is explicit and evidence based

> **Status: COMPLETE (2026-10-07) for the collector.** `data-collector collect --policy-model M --epsilon E` collects games whose moves come from a loaded fitted policy with epsilon-random exploration and rollout-relabels them; no policy-trajectory corpus has been collected.

**Goal:** State the current implementation and evidence boundary for self-play data.
**Builds on:** [00](../../00-scope-and-traceability.md) — the project is supervised 4×4 2048 policy learning, and framework evaluation is a separate research track.

---

## Decision and evidence

**The configurable policy-trajectory collector is implemented; the corpus is not.** `collect_policy_game` records the pre-move state at each decision, chooses the policy move (`ModelPolicy`, masked to legal moves) or, with probability epsilon, a uniformly random legal move, and rejects illegal choices. The collector (`CollectionSource::Policy { model_path, epsilon }`) loads one policy per Rayon worker, writes the same 18-column CSV plus sidecar and manifest as random play, and discards the recorded move in favor of the standard rollout label.

## 1. Purpose

Generate state coverage by running a **single agent** against the stochastic 2048 environment (no opponent). A future policy-source collector would need to pass states through the same rollout labeler; the current collector does not provide this source option.

## 2. Single-Agent Model (2048 is single-player)

2048 has no second player. "Self-play" here means **one agent vs. stochastic tile spawns** (90% `2`, 10% `4` at a random empty cell after each move).

There is no canonical game-count target. The collector makes game count (`--n-games`), policy source (`--policy-model`), exploration (`--epsilon`, default 0.1), seed (`--seed` or `--seed-file`), rollout count (`--rollouts`), and output paths explicit; `collect_game_with` shares the per-game seeded ChaCha8 RNG between exploration draws and tile spawns.

## 3. Collection Loop — Record then Relabel

`game_engine::collect_game_with` retains the pre-move `RawBoardState` snapshot and its 17-value `BoardStateMl` representation for each decision (random play uses the same function). After trajectories are generated, `relabel_game` calls `RolloutLabeler::label(&snapshot, base_seed, game_id, move_index)` to produce the supervised action. Policy-selection errors are mapped to `GameError::ModelInference`.

Stochastic spawn note: after each `apply`, engine spawns `2` (p=0.9) or `4` (p=0.1) in a uniformly random empty cell. Seed via `ChaCha8Rng`.

## 4. Label Regeneration — REQUIRED

All self-play rows **MUST** be relabeled via `01-data-collection-strategy.md §8.3` (`RolloutLabeler`, 100 rollouts, `argmax` over valid moves by mean final score). Invalid moves are masked, never labeled. Original `original_action` is discarded.

## 5. Storage

CSV `06-Data/03-Storage/self_play.csv` — header `grid_0..score_normalized,action` (18 cols) with row-aligned game metadata. See `02-Format/01-data-schema.md`; features use the fixed deterministic scales.

## 6. Next Steps

1. Choose the policy model and a declared compute budget, then run the collector (rollout labeling dominates cost, as for random play).
2. Run `data-collector clean` and `register` on the output, keeping the manifest (it records the policy model path, its SHA-256, and epsilon).

## Implementation Record

- `game_engine::{collect_game_with, collect_policy_game, validate_epsilon}` and `collection::CollectionSource` (checkpoint configs from earlier random runs deserialize as `Random`). Tests: `policy_trajectories_follow_the_policy_and_epsilon_explores` (epsilon 0 reproduces the policy move on every state, epsilon 1 explores, invalid epsilon and illegal policy moves are errors), `random_collection_equals_generic_collector_with_random_choice`, `policy_source_collects_deterministic_legal_rollout_labeled_games` (a real fitted RandomForest policy; 1 and 2 threads produce identical bytes; all labels legal on recovered boards; differs from random play; bad epsilon or missing model fails fast), and `pre_policy_checkpoints_deserialize_as_random_play`.
- Regression: after the refactor, the seed-90728 five-game random collection reproduces the retained 2026-09-27 digests (`63be2377...e9d`, `a0c51bb4...d07`) byte for byte.
- Smoke `reports/data_pipeline_smokes/2026-10-07/`: a policy fitted on the 5-game random dataset drove a 5-game epsilon-0.1 collection (493 rows, 3,430 rollouts); cleaning kept all rows. The policy there is a throwaway fit with about 30% held-out accuracy and is only wiring evidence, not a research result.
- No policy-trajectory corpus has been collected and no corpus size is approved.

---

## Verification (definition of done)

1. `test -f plans/06-Data/01-Collection/02-self-play-data.md` exits 0.
2. `grep -q '^# Plan 02 — ' plans/06-Data/01-Collection/02-self-play-data.md` exits 0.
3. `grep -q '^> \\*\\*Status:' plans/06-Data/01-Collection/02-self-play-data.md` exits 0.
4. `grep -q '^\*\*Goal:' plans/06-Data/01-Collection/02-self-play-data.md` exits 0.
5. `grep -q '^## Decision and evidence$' plans/06-Data/01-Collection/02-self-play-data.md` exits 0.
6. `grep -q '^## Open questions$' plans/06-Data/01-Collection/02-self-play-data.md` exits 0.
7. `grep -q '^## Later$' plans/06-Data/01-Collection/02-self-play-data.md` exits 0.
8. `bash /Users/evintleovonzko/Documents/works/kolosal/planout2/v2-ai-express/.claude/skills/writing-planout-plans/check-plan.sh plans/06-Data/01-Collection/02-self-play-data.md` exits 0.

## Open questions

- Declare a policy source, epsilon, game count, and compute budget before collecting a policy-trajectory corpus, then retain config, seed, data, sidecar, and manifest artifacts.

## Later

- **Complete the remaining research or implementation work recorded above.** It stays deferred until its prerequisites, compute budget, and measurable acceptance evidence are available.
