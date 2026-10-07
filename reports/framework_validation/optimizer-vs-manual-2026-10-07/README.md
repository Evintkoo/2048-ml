# Optimizer vs manual selection (declared protocol, run 2026-10-07)

Executes the owner-declared protocol in
[`plans/07-Benchmarking/03-Comparison/04-framework-validation.md`](../../../plans/07-Benchmarking/03-Comparison/04-framework-validation.md)
section 8.1 (declared and committed before any arm was run). RandomForest and ExtraTrees on iris, wine, and
Wisconsin Diagnostic; split seeds 42, 2026, 2027 (18 cases); four arms at a six-trial budget over the
six-point `MATCHED_GRID` (n_estimators 16/32/64 x max_depth 4/8), all selecting on the same inner validation rows
and scored once on the outer test rows.

**This is descriptive (n = 3 datasets x 3 seeds per model; seeds reuse the same data), not confirmatory.** No
hypothesis test, no winner claim, no statement about 2048 or about frameworks in general.

## Reproduce and verify

```sh
cargo build
bash scripts/run_optimizer_manual_comparison.sh     # runs all seeds, summary, and verifier
python3 scripts/verify_optimizer_manual_comparison.py reports/framework_validation/optimizer-vs-manual-2026-10-07
```

Per seed: `grid/` (existing `framework-search-validate` protocol and exhaustive-grid reference),
`automl-arms/` (HyperOptX TPE, HyperOptX random, manual default), `sklearn/` (`RandomizedSearchCV`).
`optimizer-manual-cases.csv` has all 90 case-arm rows; `optimizer-manual-summary.json` the paired analysis
(percentile bootstrap, 10,000 resamples, `numpy.random.default_rng(2026)`, over (dataset, seed) pairs);
`optimizer-manual-verification.json` the verifier result. The verifier recomputes test metrics from the retained
prediction CSVs, checks selection rules, trial budgets, hashes, that outer-test rows never overlap selection rows,
that the splits equal the earlier retained corrected protocol, and that the summary recomputes exactly.

## Results (means over cases; paired differences are A minus B on the same case)

| Scope | Arm | Test accuracy | Test macro-F1 | Mean selection wall s | Trials used | Unique configs |
|---|---|---|---|---|---|---|
| random_forest | automl_tpe | 0.9613 | 0.9598 | 0.833 | 6 | 2.44 |
| random_forest | automl_random | 0.9613 | 0.9598 | 0.791 | 6 | 3.56 |
| random_forest | manual_default | 0.9555 | 0.9540 | 0.128 | 1 | 1.00 |
| random_forest | sklearn_randomized | 0.9576 | 0.9560 | 0.431 | 6 | 6.00 |
| random_forest | grid_reference | 0.9484 | 0.9471 | 0.733 | 6 | 6.00 |
| extra_trees | automl_tpe | 0.9606 | 0.9593 | 0.265 | 6 | 2.56 |
| extra_trees | automl_random | 0.9606 | 0.9593 | 0.281 | 6 | 4.00 |
| extra_trees | manual_default | 0.9596 | 0.9581 | 0.065 | 1 | 1.00 |
| extra_trees | sklearn_randomized | 0.9505 | 0.9489 | 0.319 | 6 | 6.00 |
| extra_trees | grid_reference | 0.9398 | 0.9389 | 0.293 | 6 | 6.00 |
| pooled | automl_tpe | 0.9609 | 0.9595 | 0.549 | 6 | 2.50 |
| pooled | automl_random | 0.9609 | 0.9595 | 0.536 | 6 | 3.78 |
| pooled | manual_default | 0.9575 | 0.9561 | 0.097 | 1 | 1.00 |
| pooled | sklearn_randomized | 0.9540 | 0.9525 | 0.375 | 6 | 6.00 |
| pooled | grid_reference | 0.9441 | 0.9430 | 0.513 | 6 | 6.00 |

| Scope | Difference (A - B) | Mean acc diff [95% CI] | better/equal/worse | Mean wall diff s [95% CI] |
|---|---|---|---|---|
| random_forest | automl_tpe - manual_default | +0.0058 [-0.0020, +0.0154] | 2/6/1 | +0.705 [+0.310, +1.176] |
| random_forest | automl_random - manual_default | +0.0058 [-0.0020, +0.0157] | 2/6/1 | +0.663 [+0.277, +1.112] |
| random_forest | sklearn_randomized - manual_default | +0.0021 [-0.0049, +0.0102] | 2/6/1 | +0.303 [+0.229, +0.387] |
| random_forest | automl_tpe - automl_random | +0.0000 [+0.0000, +0.0000] | 0/9/0 | +0.042 [-0.091, +0.164] |
| random_forest | automl_tpe - sklearn_randomized | +0.0037 [-0.0020, +0.0121] | 2/6/1 | +0.402 [+0.008, +0.841] |
| extra_trees | automl_tpe - manual_default | +0.0010 [+0.0000, +0.0029] | 1/8/0 | +0.200 [+0.096, +0.326] |
| extra_trees | automl_random - manual_default | +0.0010 [+0.0000, +0.0029] | 1/8/0 | +0.216 [+0.118, +0.325] |
| extra_trees | sklearn_randomized - manual_default | -0.0091 [-0.0284, +0.0136] | 1/3/5 | +0.254 [+0.207, +0.317] |
| extra_trees | automl_tpe - automl_random | +0.0000 [+0.0000, +0.0000] | 0/9/0 | -0.016 [-0.073, +0.033] |
| extra_trees | automl_tpe - sklearn_randomized | +0.0101 [-0.0129, +0.0291] | 6/2/1 | -0.055 [-0.172, +0.074] |
| pooled | automl_tpe - manual_default | +0.0034 [-0.0005, +0.0086] | 3/14/1 | +0.452 [+0.228, +0.727] |
| pooled | automl_random - manual_default | +0.0034 [-0.0005, +0.0086] | 3/14/1 | +0.439 [+0.225, +0.710] |
| pooled | sklearn_randomized - manual_default | -0.0035 [-0.0146, +0.0085] | 3/9/6 | +0.279 [+0.232, +0.333] |
| pooled | automl_tpe - automl_random | +0.0000 [+0.0000, +0.0000] | 0/18/0 | +0.013 [-0.058, +0.085] |
| pooled | automl_tpe - sklearn_randomized | +0.0069 [-0.0051, +0.0176] | 8/8/2 | +0.174 [-0.043, +0.444] |

`grid_reference` is the exhaustive six-fit grid in grid order from the existing matched-grid runner; it is not a
declared arm and is shown only because its tie-breaking (earliest grid point, which is the smallest model) differs.

## Observations (all descriptive)

- Searching at a six-trial budget changed mean test accuracy by a few tenths of a percentage point relative to the
  fixed 32-tree, depth-8 default; every pooled bootstrap interval for the AutoML arms against the manual default
  is close to zero (pooled TPE minus manual: +0.0034, interval -0.0005 to +0.0086, which includes 0). With 18 cases this
  cannot distinguish a small gain from no gain.
- HyperOptX TPE and HyperOptX random search reached identical test accuracy and macro-F1 in all 18 cases even
  though their trial sequences differ in every case; TPE repeated configurations more often (mean 2.5 unique of
  6 versus 3.8). On these small, low-noise datasets many configurations tie on the validation split, so the
  selection signal that TPE could exploit is weak. This does not show TPE is ineffective in general.
- The scikit-learn arm evaluates all six grid points (six draws without replacement from a six-point grid), so it
  is exhaustive; its differences from the AutoML arms mix implementation and tie-breaking effects with search
  strategy. The exhaustive-grid reference (earliest-grid-point tie-breaking) scores lowest, which shows that how
  ties on a small validation split are broken matters more here than the search algorithm.
- Wall times are from a debug build on a host shared with a long-running collection job; the manual default is
  fastest because it fits once. Selection time differences are indicative only and are not speed conclusions.
- Framework finding recorded during this work: the pinned `HyperOptX::new` ignored
  `OptimizationConfig::n_startup_trials` (hard-coded 10 startup trials), making TPE with a budget of 10 or fewer
  trials identical to random search. The AutoML branch used here honours the setting (commit
  `fix(optimizer): honour n_startup_trials`); arm (a) uses `n_startup_trials = 3`.

## Limitations

- Three small tabular datasets, two tree ensembles, one six-point grid, three seeds: no population-level inference.
- All arms select on one inner validation split (12-45 rows); ties are common and tie-breaking rules differ
  between arms (earliest trial for AutoML arms; scikit-learn's first-ranked candidate).
- Arm (d) trains on the same effective rows as AutoML (the model-training rows after AutoML's internal holdback)
  and performs one extra refit; scikit-learn and AutoML tree implementations differ even at equal parameters.
- This comparison was authored and executed by the repository owner's pipeline; independent replication is not
  provided.
