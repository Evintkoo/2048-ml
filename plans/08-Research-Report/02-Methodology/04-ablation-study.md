# Plan 04 — Ablation Study: the repository status is explicit and evidence based

> **Status: PARTIAL (2026-10-07).** The ablation runner, protocol, and budget declaration are implemented and exercised on the 50-game pilot corpus (exploratory, inconclusive); the full ablation on the 20,000-game corpus is pending that corpus.

**Goal:** State the current implementation and evidence boundary for ablation study.
**Builds on:** [00](../../00-scope-and-traceability.md) — the project is supervised 4×4 2048 policy learning, and framework evaluation is a separate research track.

---

## Decision and evidence

**No confirmatory ablation result is claimed.** `2048-ml ablation` (`src/ablation.rs`) implements the protocol below. Its only run so far is an exploratory pass on the 50-game pilot corpus (`reports/ablation/2026-10-07-pilot-50-game/README.md`), in which no configuration differs from the full-feature control after Holm adjustment and the control policy itself scores below random play. The protocol was fixed in code before that run, but it is not a preregistered study.

## 1. Matrix

### 1.1 Leave-One-Out (candidate design)

Candidate: remove one feature at a time, retrain using the same training data and declared model-selection protocol, then compare held-out outcomes. The feature list and model configuration must match the canonical encoder and supported four-class model set.

### 1.2 Group Removal (candidate design)

| Group | Features Removed | Rationale |
|-------|------------------|-----------|
| board | Cell indices `0..15` (cell positions defined by the row-major encoder) | Remove board observations as one block |
| score | Feature index `16` (`score_normalized`) | Remove current-score context |
| individual cell (optional finer analysis) | One selected index in `0..15` per ablation | Locate position-specific sensitivity; exploratory only |

The canonical model input contains no `empty_count`, `max_tile_log`, monotonicity, smoothness, merge, corner, or edge features. Such quantities may exist in agent heuristics, but they are not model columns and cannot be presented as feature ablations. Confirm index-to-coordinate names against `src/state.rs` before implementing the optional per-cell analysis.

### 1.3 Controls

Implemented in the runner: every configuration uses the same development games (chronologically first 85% of games), the same fixed hyperparameters (default RandomForest, 100 trees, depth 6), the same training seed, the same held-out games, and the same evaluation game seeds. Features are removed by dropping columns before fitting, and the masked policy reads only the retained state indices at inference (`ModelPolicy::load_with_features`), so a removed feature cannot leak back in. No cross-validated model selection runs inside the ablation; tuning would have to be repeated per configuration under one declared budget and is out of this protocol.

- **Baseline full feature set** must use the same training samples, model, hyperparameters, and evaluation seeds as each removal run.
- **Validation:** keep all rows from a game in one fold; separately retain a held-out evaluation set. GroupKFold is group-disjoint, not chronological.
- **Labels:** rollout 100 sims/action; same label pipeline for all configs.

## 2. Budget Declaration

Declared by the runner before any model is fit (`--dry-run` prints it; the run writes it to the manifest as `declared_budget`): number of configurations (3 canonical, 19 with `--per-cell`), one model fit per configuration, policy games per configuration and in total, the 1,000-move game cap, and an optional `--max-wall-seconds` cap checked before each configuration (a run that stops early is marked `incomplete_budget_exhausted`).
Pilot measurement (19 configurations, 4,966 training rows, 200 games each, machine load average about 40): 651.9 s wall, fits 1.3-5.5 s, evaluation 4-54 s per 200 games.
Extrapolation to the 20,000-game corpus (about 2.1 million rows) assuming linear fit cost: roughly 9-39 minutes per fit, so about 0.5-2 hours for the three canonical configurations and 3-12 hours for all 19, plus policy evaluation. This is an unverified projection to be replaced by the measured values from the first 20k run; no figure is approved as a cap.

## 3. Statistical Gate per Ablation

Defined in the runner and recorded in each manifest before analysis:

- **Inferential unit:** the evaluation game seed; each ablation is paired with the full-feature configuration on the same seeds.
- **Test and interval:** exact two-sided paired sign test (ties ignored) and a 5,000-replicate paired percentile bootstrap interval of the mean difference; paired Cohen's dz is reported.
- **Multiplicity:** Holm adjustment over all ablation-versus-full comparisons in the run (the family is the 2 canonical group comparisons, or 18 with `--per-cell`).
- **Practical threshold:** an ablation is flagged as a practically relevant degradation only if the Holm-adjusted p is below 0.05 and its mean score is at least 10% below the full-feature mean. The 10% figure is a pilot-stage convention, not an approved research threshold, and should be revisited before the 20k run is interpreted.
- **Known limitation:** one fitted model per configuration, so intervals condition on that fit and exclude training-seed variability; cross-fit replication would need several seeds per configuration. Held-out classification accuracy and macro-F1 are descriptive only.

## 4. Output

Per run directory: `ablation-manifest.json` (schema `game2048-ml.ablation-run` v1: corpus label, data and metadata paths and SHA-256, seeds, hyperparameters, declared budget, measured wall time, per-configuration results, comparisons, AutoML commit and source revision, protocol constants, status), `ablation-results.csv`, `ablation-comparisons.csv`, and `scores/<config>.csv` with per-game seed, score, max tile and move count. Fitted models are written to `models/` during the run.

## Implementation Record

- Candidate removals map to the canonical 17-value state: board indices `0..15` and score index `16`; heuristic-only quantities are explicitly excluded as non-features.
- Implemented `src/ablation.rs`, the `ablation` CLI command, `ModelPolicy::load_with_features`, unit tests for the index mapping and column dropping, and an end-to-end test (`tests/end_to_end_pipeline.rs`) covering the dry-run budget, artifacts, paired comparisons, and the wall-clock cap.
- Ran the exploratory pilot ablation (`reports/ablation/2026-10-07-pilot-50-game/`): 19 configurations, 200 shared evaluation seeds each. No difference survives Holm adjustment; the control policy is below the random-play baseline, so the result is uninformative about feature importance.
- Pending: the full run on `data/raw/corpus-20k-2026-10-07/training.csv` (the corpus is being collected separately), replacement of the extrapolated budget with measured values, and a decision on repeated fits per configuration.

---

## Verification (definition of done)

1. `test -f plans/08-Research-Report/02-Methodology/04-ablation-study.md` exits 0.
2. `grep -q '^# Plan 04 — ' plans/08-Research-Report/02-Methodology/04-ablation-study.md` exits 0.
3. `grep -q '^> \\*\\*Status:' plans/08-Research-Report/02-Methodology/04-ablation-study.md` exits 0.
4. `grep -q '^\*\*Goal:' plans/08-Research-Report/02-Methodology/04-ablation-study.md` exits 0.
5. `grep -q '^## Decision and evidence$' plans/08-Research-Report/02-Methodology/04-ablation-study.md` exits 0.
6. `grep -q '^## Open questions$' plans/08-Research-Report/02-Methodology/04-ablation-study.md` exits 0.
7. `grep -q '^## Later$' plans/08-Research-Report/02-Methodology/04-ablation-study.md` exits 0.
8. `bash /Users/evintleovonzko/Documents/works/kolosal/planout2/v2-ai-express/.claude/skills/writing-planout-plans/check-plan.sh plans/08-Research-Report/02-Methodology/04-ablation-study.md` exits 0.

## Open questions

- **The full 20k-corpus ablation has not run.** The runner is parameterized (`--data`, `--metadata`, `--corpus-label`, `--per-cell`, `--max-wall-seconds`); the corpus is the prerequisite.
- **Training variability is not captured.** Decide whether the final run repeats each fit over several seeds, and whether the 10% practical threshold stands.

## Later

- **Complete the remaining research or implementation work recorded above.** It stays deferred until its prerequisites, compute budget, and measurable acceptance evidence are available.
