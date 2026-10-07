# Plan 03 — Data Standard: the repository status is explicit and evidence based

> **Status: PARTIAL (2026-10-07).** The training CLI and the standalone splitter now share one 70/15/15 game partition, and validation accepts CSV and Parquet; confirmatory diagnostics on an adequate game-disjoint corpus remain pending.

**Goal:** State the current implementation and evidence boundary for data standard.
**Builds on:** [00](../../00-scope-and-traceability.md) — the project is supervised 4×4 2048 policy learning, and framework evaluation is a separate research track.

---

## Decision and evidence

**The structural contract and the split lifecycle are aligned in code.** Validation checks the fixed v2 header, finite/nonnegative values, and action IDs. `data_pipeline::split_boundaries` is the single definition of the chronological 70/15/15 game partition; `data-collector split`, `data-collector collect` (assignment recorded in the manifest before labeling), and `train` all call it. `train` without `--development-fraction` holds out exactly the splitter's test games and uses train plus validation games as the grouped-CV/fitting pool. The legacy `--development-fraction F` flag still works and is recorded as `legacy-development-fraction` in the manifest. The pinned AutoML `fit()` still makes its own seeded row-level validation split (20%); it cannot be disabled or made group-aware without a framework change, so training manifests label it `game_disjoint: false` and do not use it for reported results.

## 1. Purpose

Fixed contract for 2048 supervised MultiClassification CSVs. All other concerns (versioning, storage) live in `03-Storage/`.

## 2. Naming — Fixed v2 17-Feature Order

Canonical header (17 features + action = 18 columns): `grid_0,...,grid_15,score_normalized,action`. Raw score and game/move IDs are in a separate metadata sidecar.

## 3. Quality Contract

- **Validation:** header regex exact match; `NF==18`; `action ∈ {0,1,2,3}` ; features are finite and checked against current per-feature ranges; score feature is index 16 and may exceed one. Board-dependent legality is rechecked by `data-collector clean` from the board recovered from the features.
- **Splits:** chronological game-level 70/15/15 split (`data_pipeline::split_boundaries`, shared by the splitter, collector manifest, and trainer); keep every `game_id` intact. No dataset volume is canonical. `GroupKFold` is reserved for group-preserving CV inside training and does not enforce chronological order. No fitted preprocessing is currently applied.
- **Normalization:** deterministic divisors are used; fitted `StandardScaler` is not in the root training path. Values above one are permitted for large tiles and scores.
- Versioning: see `03-Storage/02-data-versioning.md`. Storage paths: see `03-Storage/01-dataset-storage.md`.

## Implementation Record

- The canonical 18-column header (CSV and Parquet), action ID range, finite/nonnegative checks, metadata alignment, and standalone chronological 70/15/15 game split are implemented. The splitter requires at least three games and keeps groups intact.
- Lifecycle alignment: unit test `trainer_test_tail_equals_standalone_splitter_test_partition` (for 3 to 39 games the games `train` holds out equal the splitter's test games), and `reports/data_pipeline_smokes/2026-10-07/policy.manifest.json` records `split_protocol: standalone-splitter-70-15-15`, development/held-out game counts, and the AutoML internal validation caveat. Training manifests also record `--seed-file` provenance.
- Not done: the retained 391-row and 903-row classifier diagnostics predate this alignment (they use `--development-fraction`) and are not an adequate game-disjoint corpus; no new diagnostics were produced.

---

## Verification (definition of done)

1. `test -f plans/06-Data/02-Format/03-data-standard.md` exits 0.
2. `grep -q '^# Plan 03 — ' plans/06-Data/02-Format/03-data-standard.md` exits 0.
3. `grep -q '^> \\*\\*Status:' plans/06-Data/02-Format/03-data-standard.md` exits 0.
4. `grep -q '^\*\*Goal:' plans/06-Data/02-Format/03-data-standard.md` exits 0.
5. `grep -q '^## Decision and evidence$' plans/06-Data/02-Format/03-data-standard.md` exits 0.
6. `grep -q '^## Open questions$' plans/06-Data/02-Format/03-data-standard.md` exits 0.
7. `grep -q '^## Later$' plans/06-Data/02-Format/03-data-standard.md` exits 0.
8. `bash /Users/evintleovonzko/Documents/works/kolosal/planout2/v2-ai-express/.claude/skills/writing-planout-plans/check-plan.sh plans/06-Data/02-Format/03-data-standard.md` exits 0.

## Open questions

- Re-run the classifier diagnostics under the aligned default protocol on the 20,000-game corpus (collection pending) and retain data/metadata digests and the split assignment from the training and collection manifests. The AutoML internal row-level validation split remains a framework limitation.

## Later

- **Complete the remaining research or implementation work recorded above.** It stays deferred until its prerequisites, compute budget, and measurable acceptance evidence are available.
