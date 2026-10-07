# 2048 action-frequency study

> **Erratum (2026-10-07).** Every `p_value` / `holm_p` for the paired exact sign test in the comparison CSVs below was computed with a floating-point `0.5^n` that underflows for more than 1,074 non-tied pairs, so all stored sign-test p-values are 0. They are not evidence of a difference. Exact recomputed values (integer arithmetic) for 79 rows in 15 files are in [`../review/2026-10-07-adversarial-code-review/sign-test-recomputation.csv`](../review/2026-10-07-adversarial-code-review/README.md). Means, bootstrap intervals, and effect sizes are unaffected. The original files are left unchanged.

## Protocol

- The original action-frequency runs contain 10,000 games each for random, heuristic, and fitted RandomForest policies on seeds `84024`–`94023`, with the default 90/10 spawn probability and 1,000-move safety limit. The fitted policy training seeds `90627`–`90646` overlap this range at 20 IDs, so these original score runs are retained as historical descriptive profiles, not as a disjoint evaluation.
- CSVs retain the four selected-action counts per game (`up_moves`, `down_moves`, `left_moves`, `right_moves`). Each row's action counts sum to `move_count`.
- Frequency is the pooled count of selected actions divided by the total selected moves. The 95% percentile interval resamples whole games with replacement for 2,000 replicates using bootstrap seed `84026`.
- The root CLI ran in the Cargo development profile on macOS 26.5, arm64, Rust 1.96.1. Runtimes are local smoke measurements, not optimized performance comparisons.
- Baseline runs used root revision `111b77d6008e8644b5684973d0054fc74308d274`. The fitted-policy run used root revision `72e3b83232b54df653e5635d5c41011625707d19` and AutoML commit `82d848323eed5e2af86d046d529916c448f2442c`. Per-run manifests retain source revisions, CSV digests, seeds, timings, score summaries, and frequency summaries.

Commands for the baseline runs:

```bash
cargo run -- benchmark baseline --agent random --n-games 10000 --seed 84024 --output reports/action-frequency/random_10000.csv
cargo run -- benchmark baseline --agent heuristic --n-games 10000 --seed 84024 --output reports/action-frequency/heuristic_10000.csv
```

The fitted policy was evaluated with:

```bash
cargo run -- benchmark run --model reports/collection_pilots/2026-09-27-20-game/random_forest.policy.json --n-games 10000 --seed 84024 --output reports/action-frequency/random_forest_pilot_10000.csv
```

## Results

| Agent | Action | Count | Proportion | 95% whole-game bootstrap CI |
|---|---|---:|---:|---:|
| Random | Up | 295,177 | 0.249527 | [0.248847, 0.250213] |
| Random | Down | 296,302 | 0.250478 | [0.249757, 0.251181] |
| Random | Left | 295,638 | 0.249917 | [0.249265, 0.250623] |
| Random | Right | 295,827 | 0.250077 | [0.249356, 0.250779] |
| Heuristic | Up | 1,368,862 | 0.262476 | [0.262011, 0.262956] |
| Heuristic | Down | 1,258,870 | 0.241385 | [0.240928, 0.241848] |
| Heuristic | Left | 1,345,191 | 0.257937 | [0.257469, 0.258413] |
| Heuristic | Right | 1,242,272 | 0.238202 | [0.237747, 0.238662] |
| Fitted policy | Up | 267,986 | 0.262037 | [0.260725, 0.263326] |
| Fitted policy | Down | 162,491 | 0.158884 | [0.158240, 0.159523] |
| Fitted policy | Left | 236,763 | 0.231507 | [0.230450, 0.232569] |
| Fitted policy | Right | 355,464 | 0.347573 | [0.346386, 0.348728] |

Random is effectively uniform over selected directions at this precision. The heuristic selects Up and Left more often than Down and Right. The fitted pilot policy selects Right most often. These are descriptive action frequencies, not model-quality or framework-superiority findings.

## Raw data and independent verification

Each agent's per-game CSV and run manifest are retained here. The independent summaries are `random_10000.independent-frequency.json`, `heuristic_10000.independent-frequency.json`, and `random_forest_pilot_10000.independent-frequency.json`. The Rust verifier in `examples/recompute_action_frequencies.rs` reads each raw CSV, checks its manifest digest, contiguous game IDs and seeds, and per-game action totals, then recomputes the whole-game bootstrap with the recorded Rust seed. It requires exact equality with the manifest summaries before writing the independent JSON. For example:

```bash
cargo run --example recompute_action_frequencies -- reports/action-frequency/random_10000.csv reports/action-frequency/random_10000.manifest.json reports/action-frequency/random_10000.independent-frequency.json
```

The fitted-policy 10,000-game CSV digest is `381311816bd9de360347d48bd998a94788b0ef67a8355a69558e179a44ee4a23`; it contains 1,022,704 selected moves. Its action profile describes one development policy trained on the small rollout corpus in `reports/collection_pilots/2026-09-27-20-game/README.md`. The original evaluation range overlaps its training game seeds at 20 IDs. A corrected seven-agent score comparison on disjoint seeds `94024`–`104023` is retained in [`disjoint-seeds/README.md`](disjoint-seeds/README.md). The separate three-game chronological classifier diagnostic is described below; it is too small to estimate policy quality. Scores and runtimes in the original manifests describe those simulations only.

## Exploratory matched-seed score comparison

The corrected random, heuristic, and five-candidate score comparison uses shared seeds 94024–104023, disjoint from the 20-game rollout corpus. The repository compare CLI paired rows by seed, ran the exact sign tests with Holm adjustment, and retained the complete seven-agent score matrix and manifests under [`disjoint-seeds/`](disjoint-seeds/README.md). The methods and limitations are documented in [`disjoint-seeds/README.md`](disjoint-seeds/README.md). The five-candidate game-score ordering is exploratory: each model was fitted once from the same small corpus, and these evaluation data were not a preregistered final test. The earlier overlapping-seed comparison remains in [`pilot-comparison.md`](pilot-comparison.md) as historical evidence.
