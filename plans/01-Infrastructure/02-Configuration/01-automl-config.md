# Plan 01 — AutoML Configuration: the repository status is explicit and evidence based

> **Status: PARTIAL (2026-10-07).** Optional HyperOptX tuning runs grouped CV for RandomForest/ExtraTrees with a versioned JSON search contract, opt-in fold-level median pruning through a new AutoML intermediate-reporting API, and retained repeat/pruning smokes; matched tuning on the canonical 2048 corpus and publication of the AutoML commit remain pending.

**Goal:** State the current implementation and evidence boundary for automl configuration.
**Builds on:** [00](../../00-scope-and-traceability.md) — the project is supervised 4×4 2048 policy learning, and framework evaluation is a separate research track.

**Canonical input contract:** Plan 00 requires 17 training values: 16 board cells plus current score. Ticket #034 aligned the encoder and CLI schema with that contract. Configuration examples below describe model/optimizer APIs; the former 27-column derived-feature vector is excluded from canonical training.

---

## Decision and evidence

**This plan treats tuning as an implemented optional workflow, not as a research finding.** Optional TPE tuning is available through `train --tune-trials N` or `train --hyperopt-config config/hyperopt-search.example.json` for RandomForest and ExtraTrees. The JSON input has schema version 1, validates its trial count and supported integer ranges, and is recorded with its digest in a versioned sibling training manifest. Collection, training, and model-benchmark manifests resolve the actual checked-out AutoML revision at runtime; a focused regression check verifies this lookup. Each trial evaluates grouped-CV accuracy on development games, and the best trial's parameters are used for the final fit; the study is saved beside the model as `<model-stem>.study.json`. The tuning trials do not access the reserved chronological test tail; after final fitting, the CLI scores that tail for classification diagnostics. The optimizer runs serially. Pruning is opt-in: a `pruner` object (median; `n_startup_trials`, `n_warmup_steps`) in the schema-v1 JSON, or in the YAML `optimizer` section, enables `HyperOptX::optimize_with_pruner`, and each grouped-CV fold reports its running-mean accuracy as one pruner step; a pruned trial stops before its remaining folds, is recorded with `pruned = true` and its intermediate values, and is not fed back to the sampler. TPE uses `n_startup_trials = max(1, n_trials / 2)` because the pinned HyperOptX ignored that setting (see below). A retained repeated synthetic smoke verifies this path on AutoML `82d8483`, but its scores are fixture behavior only and do not establish model or framework quality.

## 1. Overview

The automl framework provides `TrainingConfig` and `OptimizationConfig` structures that must be configured for the 2048 game training pipeline. This document defines the configurations used throughout the project.

## 2. Training Configuration

### 2.1 Base Configuration

```rust
use automl::{TrainingConfig, TaskType, ModelType};

let mut config = TrainingConfig::new(TaskType::MultiClassification, "action")
    .with_model(ModelType::RandomForest) // Use only variants verified to return four action probabilities
    .with_cv(5)                    // 5-fold cross-validation
    .with_random_state(42)         // Reproducible
    .with_max_depth(6)             // Tree depth limit
    .with_n_estimators(100)        // Ensemble size
    .with_learning_rate(0.1);      // Boosting rate
config.validation_split = 0.2;   // 80/20 split (struct field, no builder)
```

### 2.2 Task Type for 2048

Since 2048 requires choosing one of 4 discrete directions (Up/Down/Left/Right), the task type is **MultiClassification**:

| Property | Value | Rationale |
|----------|-------|-----------|
| TaskType | `MultiClassification` | Action space is 4 discrete directions |
| Target | `action` | 0=Up, 1=Down, 2=Left, 3=Right |
| Metric | `accuracy` / `f1_macro` | Standard classification metrics |
| Validation | 5-fold CV | Robust evaluation |

Do not use `ModelType::Auto` for the four-action policy until its candidate selection is constrained and verified. On the pinned framework, supported enum variants do not all return four probability columns for `MultiClassification`; the current root CLI permits only RandomForest, ExtraTrees, AdaBoost, KNN, and NaiveBayes.

### 2.3 Model Type Strategy

```rust
// Phase 1: Auto-selection
ModelType::Auto

// Phase 2: Top candidates
vec![ModelType::RandomForest, ModelType::ExtraTrees, ModelType::AdaBoost, ModelType::KNN, ModelType::NaiveBayes]

// Phase 3: Fine-tuning
ModelType::RandomForest  // candidate remains provisional until held-out game evaluation
```

## 3. Hyperparameter Optimization Configuration

```rust
use automl::{OptimizationConfig, SearchSpace, Parameter, ParameterType, OptimizeDirection, MedianPruner};

let opt_config = OptimizationConfig::default()
    .with_direction(OptimizeDirection::Maximize)
    .with_n_trials(100)
    .with_n_jobs(4);
// Pruner is separate; MedianPruner::new(minimize) — false = maximize (we maximize accuracy/score, so false)
// Verified in automl/src/optimizer/pruners.rs:85,93 — `minimize: bool` field, false keeps higher values
let pruner = MedianPruner::new(false); // false = maximize → prunes trials below median; true would be for minimize (loss)

// Capability note: the pinned HyperOptX::optimize accepts only a completed
// scalar objective. The root therefore uses HyperOptX::optimize_with_pruner
// (AutoML branch feature/intermediate-reporting-pruning, a local commit that
// is not published upstream): the objective receives a TrialReporter and
// reports each grouped-CV fold; reporter.report(step, value) returns true when
// the pruner wants the trial stopped. The root sets OptimizationConfig.pruning
// only when the search configuration contains a `pruner`.

let search_space = SearchSpace::new()
    .int("n_estimators", 50, 300)
    .int("max_depth", 3, 10)
    .float("learning_rate", 0.01, 0.5);
// Build a model-specific space; subsample/colsample_bytree are not universal
// parameters and must not be claimed as applied unless the adapter maps them.
// Implemented CLI tuning currently searches n_estimators and max_depth only
// for RandomForest and ExtraTrees, whose AutoML adapters apply both parameters.
```

Run optional tuning with:

```bash
cargo run -- train --data data/raw/random_play.csv \
  --metadata data/raw/random_play.metadata.csv --model random_forest \
  --cv-folds 5 --tune-trials 20 --seed 42 --output models/random_forest.json
```

Alternatively, use the tracked, versioned search contract with `--hyperopt-config config/hyperopt-search.example.json`; `--tune-trials` and `--hyperopt-config` are mutually exclusive. Search input fields and limits are defined in `src/hyperopt_config.rs`.

Current wiring smoke (2026-09-27): the deterministic fixture generator in `scripts/create_hyperopt_smoke_data.py` selected source states from the retained two-game rollout pilot and reused them across ten synthetic game IDs. The 80-row fixture has eight rows per group and two rows per action in each group; it is explicitly not ten independent trajectories. Two trials on two grouped folds ran twice on pinned AutoML `82d8483`, reserved synthetic groups 8–9 as the test tail, selected `n_estimators=2` and `max_depth=1` both times, and reproduced trial scores (0.28125 and 0.296875). The selected model's semantic JSON matched after ignoring elapsed-training time; study parameters and values matched after ignoring measured durations. The current CLI also emitted identical held-out metrics and 16-row prediction sidecars across runs (accuracy 0.3125, macro-F1 0.2053). Data, metadata, config, study/model files, holdout predictions, runner hashes, and manifests are retained under `reports/configuration_smokes/2026-09-27/`. This verifies plumbing only. Reused rows across groups make all fixture scores unsuitable as evaluation evidence.

The trial score is grouped-CV row accuracy, not held-out game score. The earlier intermittent RandomForest repeatability defect was found on a prior AutoML revision and is fixed at `82d8483`; the seed-42 and seed-2026 standard-dataset process repeats each match predictions 15/15; seed 2027 also has repeated exact process results. This does not demonstrate broad tuning reproducibility, and the synthetic fixture does not support policy-quality claims. Pruning wiring is exercised by a second retained smoke, `reports/configuration_smokes/2026-10-07/` (12 trials, 4 folds, median pruner with 2 startup trials, YAML-configured): 7 of 12 trials were pruned, 32 of 48 fold fits ran, the repeat run is identical ignoring durations, and an unpruned run with the same seed found a higher best score (0.28125 versus 0.265625). Pruned search therefore did not preserve the best configuration on this fixture; the fixture reuses rows across groups, so this is plumbing evidence only. `scripts/verify_pruning_smoke.py` rechecks it.

## 4. Inference Configuration

```rust
use automl::InferenceConfig;

let mut infer_config = InferenceConfig::default()
    .with_batch_size(64)
    .with_n_workers(4);
infer_config.cache_preprocessing = true; // struct field (no builder)
```

## 5. Configuration Files

All configurations will be stored in `config/` directory:

```mermaid
flowchart TD
    config[config/]
    config --> training
    config --> hyperopt
    config --> inference
    
    training --> base[baseline.yaml]
    training --> exp1[experiment-01.yaml]
    training --> exp2[experiment-02.yaml]
    
    hyperopt --> ss[search-space.json]
    hyperopt --> res[results.json]
    
    inference --> cfg[config.toml]
```

## 6. Configuration Versioning

All configuration changes will be tracked via git. Configuration files will include:

- **Version:** Semantic version of the config schema
- **Timestamp:** ISO 8601 timestamp
- **Author:** User who made the change
- **Notes:** Rationale for configuration choices

---

## Verification (definition of done)

1. `test -f plans/01-Infrastructure/02-Configuration/01-automl-config.md` exits 0.
2. `grep -q '^# Plan 01 — ' plans/01-Infrastructure/02-Configuration/01-automl-config.md` exits 0.
3. `grep -q '^> \\*\\*Status:' plans/01-Infrastructure/02-Configuration/01-automl-config.md` exits 0.
4. `grep -q '^\*\*Goal:' plans/01-Infrastructure/02-Configuration/01-automl-config.md` exits 0.
5. `grep -q '^## Decision and evidence$' plans/01-Infrastructure/02-Configuration/01-automl-config.md` exits 0.
6. `grep -q '^## Open questions$' plans/01-Infrastructure/02-Configuration/01-automl-config.md` exits 0.
7. `grep -q '^## Later$' plans/01-Infrastructure/02-Configuration/01-automl-config.md` exits 0.
8. `bash /Users/evintleovonzko/Documents/works/kolosal/planout2/v2-ai-express/.claude/skills/writing-planout-plans/check-plan.sh plans/01-Infrastructure/02-Configuration/01-automl-config.md` exits 0.

## Open questions

- **The tuning evidence remains bounded by implementation smokes.** The versioned JSON contract, grouped-CV objective, fold-level pruning, study persistence, runtime AutoML provenance, and repeatable synthetic command paths are retained. The fixture reuses states across synthetic groups and cannot support model-quality claims. Matched 2048 tuning on the canonical training corpus is absent (the large collection is still running), and the AutoML intermediate-reporting API exists only as an unpublished local commit (`feature/intermediate-reporting-pruning`); the root pin points at that commit until it is pushed or merged upstream.

## Later

- **Validate pruned versus unpruned search on the real corpus, then publish the AutoML commit.** Preserve the recorded trial space, seed, dataset digest, submodule revision, and analysis output for every reportable run.
