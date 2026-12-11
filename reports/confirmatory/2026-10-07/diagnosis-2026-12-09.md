# Why the fitted policies play like random (diagnosis, 2026-12-09)

Evidence from the two completed tuned RandomForest fits (seeds 42, 43) and the 20k corpus. Read-only analysis, no new fits.

## Observations

| Quantity | Value | Source |
|---|---|---|
| Training label shares (Up/Down/Left/Right codes 0-3) | 0.250 / 0.250 / 0.250 / 0.250 | `data/raw/corpus-20k-2026-10-07/training.csv` |
| Holdout accuracy (s43) | 0.3293 | `models/random_forest_tuned-s43.holdout-predictions.csv` |
| Majority-class baseline on holdout | 0.2506 | same |
| Corpus games: moves/game, final score (mean) | 118.1, 1,086 | `training.metadata.csv` |
| Random agent: moves/game, score | 120.8, 1,129.0 | `scores/random.csv` |
| Heuristic agent: moves/game, score | 517.1, 7,965.6 | `scores/heuristic.csv` |
| Tuned RF s43: moves/game, score | 121.9, 1,141.5 | `scores/random_forest_tuned-s43.csv` |

The confusion matrix has a weak diagonal (0.30-0.35 per class against 0.18-0.26 off-diagonal): the model learns some signal, but not enough to change play.

## How the corpus is built (from source)

- States come from **random-play games**: `collect_game` falls through to `collect_random_game` when no policy source is given (`src/collection.rs:303`).
- Each state is labelled with the argmax of the mean final score over **100 uniformly random continuations** per legal move (`RolloutLabeler::label`, `src/game_engine/mod.rs:625-665`; manifest `labeling = rollout_mean_final_score_argmax`).
- Features: 16 cells as tile value / 32768 plus normalized score (17 values). Tree models are invariant to this scaling; linear and NN models are not.

## Candidate causes (not yet separated)

1. **Label noise.** The final score of a random continuation has high variance (corpus game score SD 530). Mean differences between moves after 100 rollouts are often within noise, so the argmax is close to a coin flip on many states. That fits labels that split exactly 25/25/25/25 and accuracy only 8 points above chance.
2. **State coverage.** Training states come only from short random games (max 356 moves, mean score 1,086). The learner never sees mid- or late-game boards a stronger policy would reach. The collector already supports a policy-driven source with epsilon exploration (`collect_policy_game`, `src/game_engine/mod.rs:511`), so the code exists to fix this iteratively (DAgger-style).
3. **Teacher strength unknown.** The rollout teacher itself has not been played as an agent. If it scores near random, the labels can't help any learner. If it scores far above random, the gap is in the learner or the coverage.

## Teacher-strength test (run 2026-12-09)

`examples/rollout_teacher.rs` plays the labeller as an agent: every move is `RolloutLabeler::label` with 100 rollouts, the corpus rule. 20 games, seeds 9,100,000-9,100,019, 1,000-move cap (the same cap as collection and evaluation). Raw output: `teacher-r100.csv`.

| Agent | Mean score | Games reaching 2048 | Mean moves |
|---|---|---|---|
| Random (2,000 games) | 1,129.0 | 0 | 120.8 |
| Tuned RF s43 (2,000 games) | 1,141.5 | 0 | 121.9 |
| Heuristic (2,000 games) | 7,965.6 | - | 517.1 |
| **Rollout teacher (20 games)** | **18,917** (SD 4,284) | **16 of 20** | 943.3 |

16 of 20 teacher games were still alive at the 1,000-move cap, so 18,917 is a lower bound on its uncapped score.

**Conclusion: cause 3 is ruled out.** The labelling rule is a strong player, about 17 times random and 2.4 times the heuristic. The labels carry the information needed to play well. The failure lies between the teacher and the learner:

- **Coverage (cause 2) is the leading explanation.** The corpus only contains boards from random games (mean score 1,086, never past a 512 tile in most games). The teacher's own games go to 2048 tiles and about 20,000 points, but none of those boards are in the training set. A learner that imitates the teacher on early random boards has never seen the boards it needs to handle later.
- **Label hardness on random-game boards (part of cause 1) is likely.** On early, open boards several moves are nearly equivalent, so the teacher's argmax is close to arbitrary there. That fits the exactly uniform labels and the 33% accuracy, and it would not change with more data from the same source.

Caveat: 20 games, one rollout count. The margin over random (about 17 times) is far larger than any plausible sampling error, so the conclusion does not depend on a larger sample.

## What would fix it (not run)

Collect boards from the teacher's own games (behaviour cloning on expert states), or iterate from a fitted policy with epsilon exploration (DAgger-style; `collect_policy_game` already supports this). Either is a change to the declared corpus, so it is an exploratory follow-up, not part of the declared confirmatory study.

Cost note: teacher games run about 1,000 moves, about 8 times longer than random games, and every move costs up to 400 rollouts. A corpus the size of the current one (about 2.4 M rows) is about 2,400 teacher games. At the measured collection rate (about 152 labelled rows/s on 8 threads), that is roughly 4-5 hours on 8 threads, or about 35 hours on 1.
