# Feature ablation on the 50-game pilot corpus (2026-10-07)

Exploratory run of the ablation runner (`2048-ml ablation`, `src/ablation.rs`) on the existing 50-game pilot data. It is not the final ablation: the full run is pending the 20,000-game corpus (see "Rerun on the 20k corpus").

## What was run

```bash
2048-ml ablation \
  --data reports/collection_pilots/2026-09-27-50-game-followup/training.csv \
  --metadata reports/collection_pilots/2026-09-27-50-game-followup/training.metadata.csv \
  --output-dir reports/ablation/2026-10-07-pilot-50-game \
  --per-cell --eval-games 200 --max-wall-seconds 3000 \
  --corpus-label pilot-50-game-followup-seeds-90652-90701
```

Defaults: RandomForest, `n_estimators` 100, `max_depth` 6, global seed 42, development fraction 0.85, evaluation seeds 104,024 to 104,223.
Data: 5,318 rows from 50 games (collection seeds 90652-90701); 42 chronologically first games (development, used for fitting) and 8 last games (reserved, used only for the held-out classification metrics). Data and metadata hashes are in `ablation-manifest.json`.
19 configurations: `full`, `remove_board` (cells 0-15, leaving only the score feature), `remove_score` (index 16), and 16 exploratory `remove_cell_NN` runs.
AutoML commit `82d848323eed5e2af86d046d529916c448f2442c`. The manifest of this run predates the `source_revision` field; the code is the revision that contains this directory.

## Files

- `ablation-results.csv`: per configuration held-out accuracy and macro-F1 (8 games), mean/SD of policy score over 200 shared evaluation seeds, fit and evaluation seconds.
- `ablation-comparisons.csv`: each ablation vs `full`, paired by evaluation seed: mean difference, paired bootstrap 95% interval (5,000 replicates), paired Cohen's dz, exact paired sign-test p, Holm-adjusted p across the 18 comparisons, and the pre-declared practical flag.
- `ablation-manifest.json`: protocol constants, declared budget, measured wall time (651.9 s for 19 configurations under heavy machine load, load average about 40), hashes, seeds.
- `scores/<config>.csv`: per-game scores (seed, score, max tile, move count).
- The 19 fitted model JSON files (63 MB) were deleted after the run and are not retained; the manifest paths to `models/` are therefore dangling. They are regenerable with the command above.

## Result (read with the limits below)

- No ablation reached Holm-adjusted p < 0.05 (smallest adjusted p: 0.190 for `remove_board`). No configuration met the declared practical-degradation rule (adjusted p < 0.05 and a drop of at least 10% of the full-feature mean).
- Nominal mean policy score: `full` 801.4; `remove_board` 884.7 (+10.4%, a nominal gain, adjusted p 0.190); `remove_score` 794.5 (-0.9%); single-cell removals ranged from 712.6 (`remove_cell_04`, -11.1%, adjusted p 1.0) to 849.8 (`remove_cell_07`, +6.0%).
- Held-out accuracy (8 games, 352 rows): `full` 0.270; `remove_board` 0.247; all single-cell removals 0.260 to 0.286.
- The `full` policy itself scores below the random-play mean of the 10,000-game disjoint-seed evaluation (1,097 in `reports/action-frequency/50-game-disjoint-seeds`), so differences between configurations of a near-chance policy are not evidence about which features matter.

## Limits

- One fitted model per configuration: intervals condition on that fit and exclude training-seed variation. The nominal gains for some removals are as plausibly fit noise as feature effects.
- 5,318 rows and 8 held-out games are small; held-out accuracy differences of about 0.01 correspond to a handful of rows.
- 50 pilot games are not the final training data; the practical threshold (10%) is a pilot-stage convention, not an approved research rule.
- Board cells are not independent features of one signal; per-cell removals are exploratory localization only (plan section 1.2).

## Rerun on the 20k corpus

The final training data is `data/raw/corpus-20k-2026-10-07/training.csv` (collected separately; not present or used here). When it is complete, run the same command with `--data data/raw/corpus-20k-2026-10-07/training.csv --metadata data/raw/corpus-20k-2026-10-07/training.metadata.csv --output-dir reports/ablation/<date>-corpus-20k --corpus-label corpus-20k` and, if budget allows, `--per-cell`. Budget estimate, extrapolated and unverified: the pilot fits took 1.3-5.5 s on 4,966 training rows (0.26-1.1 ms per row, under heavy machine load), so roughly 2.1 million rows (about 106 rows per game) projects to 9-39 minutes per fit if cost is linear; the three canonical configurations would take about 0.5-2 hours of fitting and all 19 configurations about 3-12 hours, plus policy evaluation (4-54 s per 200 games here, load-dependent). Use `--max-wall-seconds` to bound the run; a run that stops early is marked `incomplete_budget_exhausted`.
