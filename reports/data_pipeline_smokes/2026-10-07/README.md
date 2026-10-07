# Data pipeline smoke, 2026-10-07

Bounded wiring evidence for the Parquet, cleaning, registry, policy-trajectory collector, and seed-file
paths (tickets 028, 077, 080, 081, 082, 084, 085, 087). Produced by
`scripts/run_data_pipeline_smoke.sh reports/data_pipeline_smokes/2026-10-07` on a debug build, 5 games,
2 rollouts per valid action, one thread. `smoke.log` is the command output.

| Artifact | What it shows |
|---|---|
| `random.csv`, `random.metadata.csv` | 668 rows from `--seed-file` (global seed 90728). SHA-256 `63be2377...e9d` / `a0c51bb4...d07` equal the retained `reports/randomness_smokes/2026-09-27/threads-1.*` digests, so the collector refactor and seed-file loading changed no bytes. |
| `random.parquet`, `random.metadata.parquet` | Parquet export of the same rows; `validate` passed and a convert back to CSV was byte-identical (checked with `cmp` by the script; the converted copies were deleted afterwards). |
| `cleaned.cleaning.json` | `clean` with legality and score-consistency checks: 668 in, 668 out, zero removals. |
| `policy.manifest.json` | A throwaway policy fitted on the 5-game dataset with the default (splitter-aligned) protocol: `split_protocol: standalone-splitter-70-15-15`. Held-out accuracy of about 0.30 is wiring evidence only; the model file was not retained. |
| `policy_play.*` | 493 rows collected from that policy with epsilon 0.1; manifest records `collection_source`, `policy_model_sha256`, split assignment, labeling protocol, label-cache counts, toolchain. `policy_play.cleaned.cleaning.json` shows zero removals. |
| `registry/entries/*.json` | Three immutable entries (random CSV, its Parquet copy, policy CSV). `verify-registry` verified all three after the clean-up of regenerable copies. |

Limits: tiny same-host runs; no model-quality, speed, or scale claim. The 20,000-game corpus is collected
separately and is not part of this directory.
