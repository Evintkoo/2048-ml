# Plan 03 — Rust-Native AutoML Benchmark: the repository status is explicit and evidence based

> **Status: PARTIAL (2026-10-07).** The framework track is complete in descriptive scope: four repeated split seeds, a corrected matched grid, and an optimizer-vs-manual-selection comparison (HyperOptX TPE and random, manual default, scikit-learn randomized search) run under a pre-declared protocol. The 2048 application track (default versus tuned models, H1-H3) is not run.

**Goal:** State the current implementation and evidence boundary for rust-native automl benchmark.
**Builds on:** [00](../../00-scope-and-traceability.md) — the project is supervised 4×4 2048 policy learning, and framework evaluation is a separate research track.

---

## Decision and evidence

**Capability checks and bounded standard-dataset diagnostics are implemented; the framework-track optimizer-vs-manual comparison has been run descriptively; the 2048 application track remains pending.** The root tests check selected AutoML APIs, model output shapes, grouped CV, optimization primitives, and model save/load. Retained fixed-protocol runs cover Iris, Wine, and Wisconsin Diagnostic with five models and split seeds 42, 2026, 2027, and 2028, each with exact two-process repeat predictions. Fixed-configuration per-case resource probes and a corrected matched candidate-grid diagnostic also exist; these do not establish framework superiority. The framework-track optimizer-vs-manual comparison declared in `04-framework-validation.md` section 8.1 has now been run on all 18 cases; Descriptive result (n = 3 datasets x 3 seeds per model; not confirmatory): at a six-trial budget the AutoML HyperOptX TPE and random arms differ from the 32-tree/depth-8 manual default by a pooled mean test-accuracy difference of +0.0034 (bootstrap 95% interval -0.0005 to +0.0086, 3 cases better, 14 equal, 1 worse); the scikit-learn randomized arm differs by -0.0035 (-0.0146 to +0.0085); TPE and random search have identical test metrics in all 18 cases. The 2048 application track (H1-H3, default versus tuned 2048 models) has not been run.

## 1. Purpose

Benchmark the independent Evintkoo/automl framework as the primary research object, then evaluate its integration in the 2048 case study. The canonical framework-validation protocol is in `04-framework-validation.md`.

## 2. AutoML Benchmark Architecture

```mermaid
flowchart TD
    subgraph "AutoML Benchmark System"
        subgraph "automl Framework"
            TE[TrainEngine]
            PE[PredictEngine]
            HE[HyperOptimizeEngine]
            CE[ConfigEngine]
        end
        
        subgraph "Benchmark Tasks"
            T1[Architecture Search]
            T2[Hyperparameter Tuning]
            T3[Model Training]
            T4[Model Evaluation]
        end
        
        subgraph "Results"
            R[Benchmark Results]
            S[Speed Metrics]
            Q[Quality Metrics]
        end
        
        T1 --> TE
        T2 --> HE
        T3 --> TE
        T4 --> PE
        TE --> R
        HE --> R
        PE --> S
        PE --> Q
        R --> S
        R --> Q
    end
```

## 3. AutoML Configuration

```rust
// Proposed result/config schemas only; no general benchmark runner exists.
pub struct AutoMLBenchmarkConfig {
    pub train_engine: TrainEngine,
    pub training_config: TrainingConfig,
    pub model_type: ModelType,
    pub hyperopt_engine: HyperOptX,
    pub search_space: SearchSpace,
    pub max_trials: usize,
    pub n_jobs: usize,
    pub seed: u64,
}
```

## 4. Benchmark Scenarios — Framework Track

| Scenario | Description | Trials | Expected Time |
|----------|-------------|--------|---------------|
| Fixed configuration | declared model/config | protocol-defined | unmeasured |
| Search | supported TPE integration | protocol-defined | unmeasured |
| External baseline | matched library/config | protocol-defined | unmeasured |

Report framework validation separately from the 2048 application case study. The 2048 result cannot substitute for standard-dataset evidence.

## 5. Benchmark Scenarios — 2048 Application Track

| Scenario | Description |
|----------|-------------|
| Default models | Supported AutoML model types with fixed defaults |
| Tuned models | Same model types with a fixed search budget |
| Feature variants | Outside the fixed 17-value core; a separate approved study would be required |
| Robustness | Multiple training and evaluation seeds |

## 6. Framework Performance Metrics

```mermaid
flowchart LR
    A[Training Time] -->|automl overhead| B[Baseline Training]
    C[Hyperparameter Search Time] --> B
    D[Total Time] --> B
    B --> E[Quality Achieved]
    E --> F{Better than manual?}
    F -->|Yes| G[AutoML Success]
    F -->|No| H[AutoML Limitation]
```

## 7. Framework Architecture and Interoperability

Measure configuration/API equivalence, model serialization and reload equivalence, failure handling, seed propagation, parallel execution behavior, and resource-budget compliance. These are framework outcomes and must be reported separately from 2048 game score.

## 8. Comparison with Manual Configuration

```mermaid
graph TD
    A[AutoML Configuration] --> B[Quality Score]
    C[Manual Configuration] --> D[Quality Score]
    B --> E{AutoML ≥ Manual?}
    D --> E
    E -->|Yes| F[AutoML is Effective]
    E -->|No| G[Manual Preferred]
```

## 9. automl Engine Capabilities

```mermaid
flowchart TD
    A[TrainingConfig] -->|defines| B[TrainEngine]
    B -->|uses| C[HyperOptX]
    C -->|optimizes| D[ModelType]
    D -->|selects| E[Best Model]
    E -->|trained by| B
    B -->|evaluates| F[InferenceEngine]
```

## 10. Benchmark Results Structure

```rust
// Proposed result schema only; the repository has no AutoMLBenchmarkResult type.
pub struct AutoMLBenchmarkResult {
    pub automl_config: AutoMLBenchmarkConfig,
    pub best_model: ModelType,
    pub best_score: f64,
    pub total_trials: usize,
    pub total_time_seconds: u64,
    pub convergence_epoch: usize,
    pub manual_baseline_score: f64,
    pub improvement_over_manual: f64,    // percentage
    pub search_method: HyperOptX,
}
```

## 11. Hypotheses (Not Findings — To Be Tested Post-Validation)

> No findings before data. Framework hypotheses:
- F1: The declared AutoML capability and correctness tests pass.
- F2: The Rust-native framework provides a measurable quality, resource, reproducibility, or interoperability result under matched conditions.
- F3: Hyperparameter search improves the declared validation objective or search efficiency at a fixed budget.

> Application hypotheses:
- H1: A validated AutoML policy exceeds the heuristic mean under the declared 2048 evaluation protocol.
- H2: Supported model types produce materially different case-study outcomes.
- H3: Tuning changes case-study performance relative to the fixed configuration.

Findings are filled post-training only.

## Implementation Record

- Framework capability checks, standard-dataset diagnostics, and 2048 model benchmarks are separate. Fixed-protocol diagnostics on the three acquired named datasets and five compatible models are retained for seeds 42, 2026, and 2027. Hypotheses F1-F3 have a first descriptive reading (2026-10-07): F1 capability/correctness checks pass; F2 and F3 are only descriptively addressed at a six-trial budget on three small datasets (see `reports/framework_validation/optimizer-vs-manual-2026-10-07/README.md`), with intervals that include zero, so neither is supported or refuted. Hypotheses H1-H3 (2048 application) remain untested; independent replication is absent.

## 12. Benchmark Reproducibility

All benchmark results are reproducible with seed-based configuration:

```mermaid
flowchart LR
    A[Seed] --> B[automl Config]
    B --> C[TrainEngine]
    C --> D[HyperOptX]
    D --> E[Results]
    E --> F{Same Seed = Same Results?}
    F -->|Yes| G[Reproducible ✓]
    F -->|No| H[Investigate Non-determinism]
```

---

## Verification (definition of done)

1. `test -f plans/07-Benchmarking/03-Comparison/03-automl-benchmark.md` exits 0.
2. `grep -q '^# Plan 03 — ' plans/07-Benchmarking/03-Comparison/03-automl-benchmark.md` exits 0.
3. `grep -q '^> \\*\\*Status:' plans/07-Benchmarking/03-Comparison/03-automl-benchmark.md` exits 0.
4. `grep -q '^\*\*Goal:' plans/07-Benchmarking/03-Comparison/03-automl-benchmark.md` exits 0.
5. `grep -q '^## Decision and evidence$' plans/07-Benchmarking/03-Comparison/03-automl-benchmark.md` exits 0.
6. `grep -q '^## Open questions$' plans/07-Benchmarking/03-Comparison/03-automl-benchmark.md` exits 0.
7. `grep -q '^## Later$' plans/07-Benchmarking/03-Comparison/03-automl-benchmark.md` exits 0.
8. `bash /Users/evintleovonzko/Documents/works/kolosal/planout2/v2-ai-express/.claude/skills/writing-planout-plans/check-plan.sh plans/07-Benchmarking/03-Comparison/03-automl-benchmark.md` exits 0.

## Open questions

- **Framework track: done descriptively.** Splits, models, baseline capability, resource capture, and a six-trial budget were declared in `04-framework-validation.md` section 8.1 and executed; raw outcomes, predictions, seeds, manifests, and analysis/verifier scripts are retained.
- **Application track: open.** The 2048 default-versus-tuned comparison (scenario table, H1-H3) needs the canonical 2048 corpus (the 20k-game collection is still running), a declared budget, and the tuned-model pipeline; it must stay separate from framework evidence.

## Later

- **Run the 2048 application-track benchmark** once the canonical corpus and trained models exist, then fill hypotheses H1-H3.
