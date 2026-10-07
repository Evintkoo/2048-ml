# Plan 03 — Random Play Data: the repository status is explicit and evidence based

> **Status: PARTIAL (2026-10-07).** Random legal-action collection, rollout relabeling with a fixed post-split protocol, and checkpointing are implemented and verified on bounded pilots; the 20,000-game scale corpus is pending its run.

**Goal:** State the current implementation and evidence boundary for random play data.
**Builds on:** [00](../../00-scope-and-traceability.md) — the project is supervised 4×4 2048 policy learning, and framework evaluation is a separate research track.

---

## Decision and evidence

**This plan treats the random collection mechanism as implemented and the target corpus as pending.** `collect_random_game` selects uniformly from legal directions; the CLI derives per-game seeds, rollout-relabels actions, and writes CSV, aligned metadata, and a manifest through a resumable checkpoint path.

## 1. Purpose

Provide wide state-space coverage via uniformly random valid moves. Labels are **still relabeled** by `RolloutLabeler` — random actions are discarded.

## 2. RandomAgent — Seed-Managed

The CLI uses the shared `GameSimulator` and `SeedManager`; it chooses uniformly from the current legal directions and derives a deterministic seed per game. The exact derivation is recorded in the collection manifest. The simulator uses its seeded ChaCha RNG for tile spawns.

## 3. Collection & Relabeling

Same loop as `02-self-play-data.md §3` — record `(state, random_action)` then **mandatory** `RolloutLabeler { n_rollouts: 100 }` relabel (see `01-data-collection-strategy.md §8.3`). Random action is discarded; rollout `argmax` over valid moves becomes `action` label. Invalid moves masked.

## 4. Volume — Canonical (Configurable)

The CLI game count is configurable; no 5,000-game target is approved or canonical. The proposed 20k rollout-labeled corpus is unrun. The retained 125-game series (13,552 rows, 4,763,400 evaluations, 4,817.23 seconds) projects about 214.09 hours by linear extrapolation, with high uncertainty. This is a planning estimate, not a runtime guarantee. A declared compute budget is required. Any split must keep games intact and follow the selected protocol.

## 5. Storage & Validation

CSV `06-Data/03-Storage/random_play.csv` — 18 cols `grid_0..score_normalized,action`; no `done`/`reward`/`next_state`; raw `score: u64` is stored in the aligned metadata sidecar. Validate `NF==18`, `action 0..3`.

## 6. Cross-References

## Implementation Record

- The CLI implements uniform valid-action random play and rollout relabeling, with deterministic per-game seeds (from `--seed` or `--seed-file`), checkpoint/resume, group metadata, and manifest output. Game count and output path are configurable. Trajectory generation and labeling are now separate phases under a split assignment fixed from `n_games` (ticket 076); the refactor onto the shared `collect_game_with` reproduces the retained 2026-09-27 seed-90728 digests byte for byte.
- No canonical scale corpus has been approved or finished in this repository. The owner is collecting 20,000 games (seed 5000000, 100 rollouts) at `data/raw/corpus-20k-2026-10-07/training.csv`; its evidence is pending that run. The retained 125-game pilot series projects about 214.09 hours for 20k games by linear extrapolation, with high uncertainty. See `reports/collection_pilots/`.

---

## Verification (definition of done)

1. `test -f plans/06-Data/01-Collection/03-random-play-data.md` exits 0.
2. `grep -q '^# Plan 03 — ' plans/06-Data/01-Collection/03-random-play-data.md` exits 0.
3. `grep -q '^> \\*\\*Status:' plans/06-Data/01-Collection/03-random-play-data.md` exits 0.
4. `grep -q '^\*\*Goal:' plans/06-Data/01-Collection/03-random-play-data.md` exits 0.
5. `grep -q '^## Decision and evidence$' plans/06-Data/01-Collection/03-random-play-data.md` exits 0.
6. `grep -q '^## Open questions$' plans/06-Data/01-Collection/03-random-play-data.md` exits 0.
7. `grep -q '^## Later$' plans/06-Data/01-Collection/03-random-play-data.md` exits 0.
8. `bash /Users/evintleovonzko/Documents/works/kolosal/planout2/v2-ai-express/.claude/skills/writing-planout-plans/check-plan.sh plans/06-Data/01-Collection/03-random-play-data.md` exits 0.

## Open questions

- After the owner's 20,000-game run finishes, verify its manifest with `data-collector register --manifest`, clean it, and preserve its checkpoint, CSV, metadata, manifest, seeds, and source revision.

## Later

- **Complete the remaining research or implementation work recorded above.** It stays deferred until its prerequisites, compute budget, and measurable acceptance evidence are available.
