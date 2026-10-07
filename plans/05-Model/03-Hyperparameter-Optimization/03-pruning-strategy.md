# Plan 03 — Pruning Strategy: the repository status is explicit and evidence based

> **Status: PARTIAL (2026-10-07).** Fold-level pruning is implemented and tested end to end through a new AutoML intermediate-reporting API, but the AutoML commit is unpublished and pruned-versus-unpruned search is validated only on a synthetic fixture.

**Goal:** State the current implementation and evidence boundary for pruning strategy.
**Builds on:** [00](../../00-scope-and-traceability.md) — the project is supervised 4×4 2048 policy learning, and framework evaluation is a separate research track.

---

## Decision and evidence

**Pruning is implemented as an opt-in, bounded integration; its benefit is not validated.** The AutoML submodule gained `HyperOptX::optimize_with_pruner` and `TrialReporter` (branch `feature/intermediate-reporting-pruning`, commits `886ce8d` and `b4b038e` in the local submodule clone; not pushed upstream, so the root pin points at an unpublished commit until it is). The root grouped-CV objective (`training::grouped_cross_validate_with_progress`) reports the running-mean accuracy after each game-group fold; step = fold index, trial IDs are the study's trial indices, and the median pruner (`n_startup_trials`, `n_warmup_steps`) is selected by a `pruner` object in the search configuration. A pruned trial is stored with `pruned = true`, its intermediate values, and its last value, and is not fed to the sampler; the manifest records the pruner settings and pruned-trial count. Pruning touches only development groups, never the chronological test tail. A retained synthetic smoke pruned 7 of 12 trials and ran 32 of 48 fold fits, but the unpruned search with the same seed found a better score, so pruning must stay off for model selection until it is compared on the real corpus. The diagrams below describe the general design.

## 1. Purpose

Record the prerequisite for future trial pruning and the boundary of the current framework API.

## 2. Pruning Overview

Pruning stops unpromising trials early to save computational resources and focus on the most promising hyperparameter configurations.
The following diagram is a target workflow; current trials complete their grouped-CV objective before returning a score.

```mermaid
flowchart TD
    subgraph "Pruning Strategy"
        Start[Start Trial]
        Start --> Run[Trial Running]
        Run --> Check{Check Intermediate<br/>Results}
        Check --> |Poor| Prune[Prune Trial]
        Check --> |Good| Continue[Continue Trial]
        Prune --> Release[Release Resources]
        Continue --> Report[Report Results]
        Release --> Next{Trial Queue<br/>Empty?}
        Next --> |No| Run
        Next --> |Yes| Complete[All Trials Complete]
    end
    
    Check --> |Good| Continue
```

## 3. Pruner Types

```mermaid
flowchart TB
    subgraph "Available Pruners"
        A[Median Pruner]
        B[Percentile Pruner]
        C[Hyperband Pruner]
        D[NoPruner]
    end
    
    A --> |Median threshold| Decision[Prune Decision]
    B --> |Percentile threshold| Decision
    C --> |Resource allocation| Decision
    D --> Keep[Keep all trials]
    style A fill:#e3f2fd
    style C fill:#e8f5e9
```

### 3.1 Median Pruner

```mermaid
flowchart TD
    Trial[Trial Running]
    Trial --> Measure[Measure Intermediate Result]
    Measure --> Compare{Compare to Median<br/>of Running Trials}
    Compare --> |Below Median| Prune[Prune Trial]
    Compare --> |Above Median| Keep[Keep Trial]
    
    style Prune fill:#ffcdd2
    style Keep fill:#c8e6c9
```

### 3.2 Hyperband Pruner

```mermaid
flowchart TD
    Start[Start]
    Start --> Config[Define Configurations]
    Config --> Run[Run with Successive<br/>Halving]
    Run --> Evaluate[Evaluate Performance]
    Evaluate --> |Top Third| Advance[Advance to Next<br/>Resource Level]
    Evaluate --> |Bottom Third| Stop[Stop Trial]
    Advance --> |Final Round| Select[Select Best]
    
    style Advance fill:#e8f5e9
    style Stop fill:#ffcdd2
```

## 4. Pruning Configuration

```rust
use automl::{MedianPruner, PercentilePruner, HyperbandPruner};

// Median Pruner — requires minimize flag
let median_pruner = MedianPruner::new(false) // false = maximize, true = minimize
    .with_n_startup_trials(5)
    .with_n_warmup_steps(5);

// Percentile Pruner — new(percentile, minimize)
let percentile_pruner = PercentilePruner::new(25.0, false);

// Hyperband Pruner — new(min_resource, max_resource, minimize)
let hyperband_pruner = HyperbandPruner::new(1, 81, false)
    .with_reduction_factor(3.0);
```

## 5. Pruning Workflow

```mermaid
flowchart TD
    subgraph "Pruning Workflow"
        Initialize[Initialize Trials]
        Initialize --> Distribute[Distribute Resources]
        Distribute --> Evaluate[Evaluate Performance]
        Evaluate --> Prune{Prune Based on<br/>Strategy}
        Prune --> |Prune| Release[Release Resources]
        Prune --> |Keep| Continue[Continue Training]
        Release --> Reallocate[Reallocate Resources]
        Continue --> Reallocate
        Reallocate --> |More Trials| Initialize
        Reallocate --> |Done| Final[Final Results]
    end
```

## 6. Pruning Decision Logic

```mermaid
flowchart TD
    Decision{Pruning Decision}
    Decision --> |Trial Age > Min| Check[Check Intermediate Result]
    Decision --> |Trial Age ≤ Min| Keep[Keep Trial]
    Check --> Compare{Result > Threshold?}
    Compare --> |Yes| Keep
    Compare --> |No| Prune[Prune Trial]
    
    style Keep fill:#c8e6c9
    style Prune fill:#ffcdd2
```

## 7. Resource Allocation

```mermaid
flowchart TB
    Total[Total Resources]
    Total --> Initial[Initial Allocation<br/>All Trials]
    Initial --> First[First Halving]
    First --> |50% kept| Second[Second Halving]
    Second --> |33% kept| Third[Third Halving]
    Third --> |25% kept| Final[Final Selection]
    
    style Final fill:#e8f5e9
```

## 8. Pruning Strategy Files

All pruning strategy files are in `05-Model/03-Hyperparameter-Optimization/`:

```mermaid
flowchart LR
    Dir[05-Model/03-Hyperparameter-Optimization]
    Dir --> N01[01-hyperparameter-search.md]
    Dir --> N02[02-search-space.md]
    Dir --> N03[03-pruning-strategy.md]
```

## 9. Next Steps

1. Done: intermediate-reporting interface (`optimize_with_pruner`, `TrialReporter`) with unit tests in the AutoML submodule.
2. Done: group-fold steps, trial IDs, retained intermediate values and pruner settings; the prune reason is implied by the recorded pruner and values rather than stored as text.
3. Pending: validate pruned and unpruned search on the canonical corpus under a declared compute budget before enabling it for model selection; publish the AutoML commit.

## Implementation Record

- `HyperOptX::optimize_with_pruner` passes the objective a `TrialReporter`; `report(step, value)` returns true when the `Pruner` says to stop. AutoML tests cover pruning, intermediate-value retention, and the pruning-disabled path (`cargo test --lib optimizer` passes 39/39). Root tests cover the YAML/JSON pruner settings and the end-to-end `train` run (`tests/train_training_config.rs`). Retained smoke: `reports/configuration_smokes/2026-10-07/` (7/12 pruned, 32/48 fold fits, repeat identical ignoring durations, `scripts/verify_pruning_smoke.py`).

---

## Verification (definition of done)

1. `test -f plans/05-Model/03-Hyperparameter-Optimization/03-pruning-strategy.md` exits 0.
2. `grep -q '^# Plan 03 — ' plans/05-Model/03-Hyperparameter-Optimization/03-pruning-strategy.md` exits 0.
3. `grep -q '^> \\*\\*Status:' plans/05-Model/03-Hyperparameter-Optimization/03-pruning-strategy.md` exits 0.
4. `grep -q '^\*\*Goal:' plans/05-Model/03-Hyperparameter-Optimization/03-pruning-strategy.md` exits 0.
5. `grep -q '^## Decision and evidence$' plans/05-Model/03-Hyperparameter-Optimization/03-pruning-strategy.md` exits 0.
6. `grep -q '^## Open questions$' plans/05-Model/03-Hyperparameter-Optimization/03-pruning-strategy.md` exits 0.
7. `grep -q '^## Later$' plans/05-Model/03-Hyperparameter-Optimization/03-pruning-strategy.md` exits 0.
8. `bash /Users/evintleovonzko/Documents/works/kolosal/planout2/v2-ai-express/.claude/skills/writing-planout-plans/check-plan.sh plans/05-Model/03-Hyperparameter-Optimization/03-pruning-strategy.md` exits 0.

## Open questions

- **Does pruning preserve the best configuration on real data?** The synthetic smoke says no for one seed; only a comparison on the canonical corpus under a declared budget can answer it. The pinned optimizer also does not feed pruned trials to TPE, which can slow its convergence.

## Later

- **Run the pruned-versus-unpruned comparison and publish the AutoML commit.** Deferred until the canonical corpus exists and the compute budget is declared.
