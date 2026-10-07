# Plan 02 — Training Pipeline Configuration: the repository status is explicit and evidence based

> **Status: COMPLETE (2026-10-07).** YAML training-config loading is implemented, versioned, wired into `train`, and tested; tree early stopping is documented as unsupported by the framework and rejected in YAML, and fitted preprocessing is out of scope under Plan 00's deterministic 17-value encoding.

**Goal:** State the current implementation and evidence boundary for training pipeline configuration.
**Builds on:** [00](../../00-scope-and-traceability.md) — the project is supervised 4×4 2048 policy learning, and framework evaluation is a separate research track.

**Canonical input contract:** Plan 00 requires 17 training values: 16 board cells plus current score. Ticket #034 aligns the state encoder, policy, collector, and CSV schema with that contract.

---

## Decision and evidence

**The runtime configuration is the CSV schema plus explicit CLI arguments, optionally defaulted from a versioned YAML file.** `train --training-config <file.yaml>` loads the schema-v1 contract in `src/training_config.rs` (unknown keys are rejected, so unwired settings cannot be silently ignored); explicit CLI flags override YAML values, and the file's path and SHA-256 are recorded in the training manifest. `validation.early_stopping: true` is rejected with exit code 2: the framework's tree, KNN, and NaiveBayes adapters never read `early_stopping` (only the neural-network trainer does), so the root keeps it disabled and records `early_stopping_enabled: false`. Canonical features are generated directly by the 17-value state encoder; no fitted preprocessor is used. Optional RandomForest/ExtraTrees tuning is configured through the schema-v1 JSON contract or the YAML `optimizer` section, and its training manifest records configuration/data digests, checked-out AutoML revision, and disabled tree early stopping. Fitted preprocessing is intentionally not implemented: Plan 00's canonical input is the deterministic 17-value encoding, and any fitted scaler would need a separately specified leakage-safe fold design.

## 1. Pipeline Stages

The training pipeline consists of the following stages, each with its own configuration:

```
Data Collection → Preprocessing → Training → Evaluation → Model Selection → Export
```

## 2. Data Preprocessing Configuration

### 2.1 Scaler Configuration

```rust
use automl::preprocessing::{DataPreprocessor, PreprocessingConfig, ScalerType, EncoderType, ImputeStrategy};

let preprocess_config = PreprocessingConfig::default()
    .with_scaler(ScalerType::Standard)  // StandardScaler (real API: with_scaler)
    .with_encoder(EncoderType::OneHot)  // real type: EncoderType, not EncodingType
    .with_numeric_impute(ImputeStrategy::Mean); // real type: ImputeStrategy, not ImputationStrategy

let mut preprocessor = DataPreprocessor::with_config(preprocess_config);
let transformed = preprocessor.fit_transform(df)?; // returns a DataFrame
```

The root pipeline currently does not call `DataPreprocessor`; its feature values are generated deterministically by the 2048 state encoder. This avoids learning scaling or imputation statistics from data. If a separately scoped experiment enables preprocessing later, fit it on each training fold only, exclude the target from transformation, and apply the fitted transform to validation/test data.

### 2.2 Canonical State Input — 17 values

> This file shows only the wiring shape; canonical definitions are not duplicated here.

The model input is `grid_0..15` (tile value /32768) plus `score_normalized` (`log10(score+1)/6`) at index 16; target `action: u8` 0–3. The 11 strategic metrics from the prior 27-column encoder are excluded from canonical training.

```rust
// FeatureSelector is a separate ndarray helper, not a DataFrame builder.
// Feature selection is intentionally not run in the current pipeline; any
// future selection must be fitted within each training fold only.
```

## 3. Cross-Validation Configuration

```rust
use automl::{CrossValidator, CVStrategy};

// GroupKFold keeps game IDs disjoint across folds; the pinned splitter sorts groups
// and assigns them round-robin, so it is not chronological. The root separately
// reserves the final chronological game groups as a holdout.
// StratifiedKFold is valid for class-balance checks; TimeSeriesSplit for temporal forward-chain experiments.
let cv = CrossValidator::new(CVStrategy::GroupKFold { n_splits: 5 })
    .with_random_state(42);
let splits = cv.split(n_samples, None, Some(&groups))?; // groups: Array1<i64> game_id

// Class-balance variant (not canonical — use only if leakage already controlled):
// let cv2 = CrossValidator::new(CVStrategy::StratifiedKFold { n_splits: 5, shuffle: true }).with_random_state(42);
// let splits2 = cv2.split(x.nrows(), Some(&y), None)?;
// Do not use automl::cross_val_score for GroupKFold: it does not forward
// groups. Use the project grouped-CV wrapper with groups=game_id.
```

## 4. Early Stopping Configuration

```rust
let mut config = TrainingConfig::default();
config.early_stopping = false; // Classical tree adapters do not implement early stopping.
```

The root applies this setting through `training::policy_training_config` for grouped CV and final
fitting. Enabling early stopping on the current RandomForest/ExtraTrees/AdaBoost/KNN/NaiveBayes policy
path is unsupported and must not be inferred from the framework config fields.

## 5. Experiment Configuration (YAML, schema version 1)

```yaml
schema_version: 1
experiment: {name: "2048-random-forest-v1", version: "1.0"}   # recorded, not interpreted
training:
  task_type: MultiClassification   # only value accepted
  model: random_forest             # random_forest | extra_trees | adaboost | knn | naive_bayes
  n_estimators: 100                # used when the optimizer is disabled
  max_depth: 6
validation:
  cv_folds: 5
  development_fraction: 0.85
  early_stopping: false            # true is rejected: unsupported by the framework adapters
optimizer:
  enabled: false                   # true needs exactly one of n_trials / hyperopt_config
  # n_trials: 20
  # pruner: {kind: median, n_startup_trials: 5, n_warmup_steps: 0}   # with n_trials only
  # hyperopt_config: hyperopt-search.json   # relative to this file; carries its own pruner
seed: 42
```

Every key is optional except `schema_version`. A CLI flag (`--model`, `--seed`, `--cv-folds`,
`--development-fraction`, `--tune-trials`, `--hyperopt-config`) takes precedence over the file; the
`optimizer` section applies only when neither search flag is given. Keys that the root does not consume
(for example `validation_split` or preprocessing) are rejected rather than ignored. A retained example run is
`reports/configuration_smokes/2026-10-07/training-config.yaml`; `tests/train_training_config.rs` and the
`training_config` unit tests cover parsing, rejection, CLI wiring, and manifest provenance.

## 6. Reproducibility Configuration

```rust
let seeds = game2048_ml::seeds::SeedManager::new(42);
let mut config = TrainingConfig::default()
    .with_random_state(seeds.training_seed()); // final-fit seed equals the global seed
config.n_jobs = Some(1);        // struct field (no builder for Option variant)
```

## 7. Model Export Configuration

```rust
use automl::export::{ModelSerializer, SerializationFormat, ONNXExporter};

 // ModelSerializer is a trait (export/serializer.rs:197), not a struct.
// This low-level model export example is distinct from the root integration,
// which saves a fitted TrainEngine via engine.save(path).
// Native serialization via trait methods:
let bytes = model.to_bytes()?;
model.save("model.bin", SerializationFormat::Binary)?;
let json = model.to_json()?;

// ONNX export via ONNXExporter (not ModelSerializer::with_format):
let exporter = ONNXExporter::new();
exporter.export_json(&model, "model.onnx.json")?;
```

---

## Verification (definition of done)

1. `test -f plans/01-Infrastructure/02-Configuration/02-training-config.md` exits 0.
2. `grep -q '^# Plan 02 — ' plans/01-Infrastructure/02-Configuration/02-training-config.md` exits 0.
3. `grep -q '^> \\*\\*Status:' plans/01-Infrastructure/02-Configuration/02-training-config.md` exits 0.
4. `grep -q '^\*\*Goal:' plans/01-Infrastructure/02-Configuration/02-training-config.md` exits 0.
5. `grep -q '^## Decision and evidence$' plans/01-Infrastructure/02-Configuration/02-training-config.md` exits 0.
6. `grep -q '^## Open questions$' plans/01-Infrastructure/02-Configuration/02-training-config.md` exits 0.
7. `grep -q '^## Later$' plans/01-Infrastructure/02-Configuration/02-training-config.md` exits 0.
8. `bash /Users/evintleovonzko/Documents/works/kolosal/planout2/v2-ai-express/.claude/skills/writing-planout-plans/check-plan.sh plans/01-Infrastructure/02-Configuration/02-training-config.md` exits 0.

## Open questions

- **The plan-scale evidence remains bounded by current results.** The root does not use fitted preprocessing (deliberately; see the decision). The JSON tuning path was rerun twice with two trials over eight synthetic development groups (identical 16-row holdout predictions, accuracy 0.3125, macro-F1 0.2053), and the YAML-configured pruning smoke in `reports/configuration_smokes/2026-10-07/` repeats identically. This verifies command repeatability only, not model quality. Any larger corpus or external benchmark needs a declared resource budget and retained artifacts.
- **Current root configuration check:** `policy_training_config` disables tree early stopping for both final fits and grouped-CV folds, and the training manifest records `early_stopping_enabled: false`. The targeted configuration regression and root suite pass; the YAML loader is wired into `train` and tested, and no fitted preprocessing is introduced.

## Later

- **Specify a leakage-safe fitted-preprocessing contract only if a separately scoped study needs one.** It would be fitted per training fold and recorded in the manifest.
