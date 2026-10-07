# YAML-configured, fold-pruned HyperOptX smoke (2026-10-07)

Plumbing evidence for `train --training-config` and fold-level pruning, on the synthetic fixture retained in
`../2026-09-27/` (rows reused across synthetic games, so no quality interpretation). Uses the AutoML
`HyperOptX::optimize_with_pruner` API from the local branch `feature/intermediate-reporting-pruning`.

```sh
D=reports/configuration_smokes
cargo run -- train --data $D/2026-09-27/synthetic-training.csv --metadata $D/2026-09-27/synthetic-metadata.csv \
  --training-config $D/2026-10-07/training-config.yaml --output $D/2026-10-07/policy.model.json
# same command with --output .../policy-repeat.model.json for the repeat
# unpruned reference: add --hyperopt-config $D/2026-10-07/hyperopt-search-unpruned.json --output .../unpruned.model.json
python3 scripts/verify_pruning_smoke.py reports/configuration_smokes/2026-10-07
```

Result (`pruning-smoke-summary.json`): 12 trials x 4 folds, median pruner with 2 startup trials; 7 trials pruned,
32 of 48 fold fits run; the repeat is identical ignoring durations; the unpruned run with the same seed found a
higher best score (0.28125 vs 0.265625), so pruning did not preserve the best configuration here. The seed
(90628), folds, and development fraction come from the YAML; the manifest records its SHA-256.
