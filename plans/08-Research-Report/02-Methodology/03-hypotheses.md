# Plan 03 — Hypotheses: the repository status is explicit and evidence based

> **Status: PARTIAL (2026-09-30).** Hypotheses remain provisional and untested. UCI diagnostics on AutoML `82d8483` include repeated fixed splits at seeds 42, 2026, 2027, and 2028 (15/15 prediction matches per repeated split). Two exploratory 2048 comparisons exist but are not confirmatory; effect thresholds and study power require a finalized protocol.

**Goal:** State the current implementation and evidence boundary for hypotheses.
**Builds on:** [00](../../00-scope-and-traceability.md) — the project is supervised 4×4 2048 policy learning, and framework evaluation is a separate research track.

---

## Decision and evidence

**This plan records questions for future testing, not confirmatory hypothesis evidence.** The study protocol is not finalized; UCI diagnostics are not a matched-budget benchmark. The two exploratory 2048 comparisons do not resolve H1 or H2 because they use one fit per small training corpus, and their intervals/effect sizes use matched evaluation seed pairs. Planned sample sizes do not establish power, and several named tests are not implemented.

> **Note:** This section defines hypotheses to be tested. The retained exploratory 2048 comparison is descriptive context only; no confirmatory hypothesis decision is claimed.

The primary hypotheses concern the Rust-native AutoML framework. The 2048 hypotheses are application-case-study hypotheses. Architecture questions that cannot be reduced to a valid statistical test are evaluated through design evidence, correctness tests, benchmark comparisons, and documented trade-offs.

## 1. Hypothesis Framework

```mermaid
flowchart TD
    subgraph "Hypothesis Structure"
        subgraph "Null Hypotheses H0"
            H01[F1: framework does not meet capability/correctness criteria]
            H02[F2: Rust framework is not reproducible or efficient enough]
            H03[F3: AutoML search does not improve over fixed baseline]
            H04[H1: policy does not beat heuristic baseline]
        end
        
        subgraph "Alternative Hypotheses H1"
            HA1[F1: framework meets capability/correctness criteria]
            HA2[F2: Rust framework provides measured trade-off or advantage]
            HA3[F3: AutoML search improves under fixed budget]
            HA4[H1: policy beats heuristic baseline]
        end
        
        subgraph "Testing Process"
            T1[Collect Data] --> T2[Select Test Statistic]
            T2 --> T3{Reject H0?}
            T3 -->|Yes| H[Reject H0; evidence supports H1]
            T3 -->|No| I[Fail to Reject H0]
        end
    end
```

## 2. Hypothesis Table

| Hypothesis | H0 | H1 | α | Test |
|-----------|----|----|---|------|
| F1 | Required framework capability or correctness criterion fails | All predeclared capability and correctness criteria pass | — | Acceptance tests and oracle comparisons |
| F2 | Rust-native implementation does not meet the predeclared quality/efficiency target | It meets the target or demonstrates a documented trade-off | Declare per study, if applicable | Matched benchmark and resource analysis |
| F3 | AutoML search does not improve over fixed configuration at matched budget | Search improves the primary validation metric or resource efficiency | Declare per study, if applicable | Repeated-run comparison with declared unit |
| H1 | Policy outcome is no better than the measured baseline under the declared estimand | Improvement exceeds a predeclared practical threshold | To be set | Select test after unit/pairing design |
| H2 | Supported candidate outcomes do not differ materially | At least one pair differs by a predeclared practical amount | To be set | Pairwise helpers only; no global test |
| H3 | Tuning does not improve the declared quality/resource objective | Tuning improves it under matched budgets | To be set | Matched repeated-run design pending |

## 3. Hypothesis Test Design

```mermaid
flowchart TD
    A[State H0 and H1] --> B[Select Test Statistic]
    B --> C[Determine Distribution]
    C --> D[Set Significance Level α]
    D --> E[Collect Sample Data]
    E --> F[Compute Test Statistic]
    F --> G[Calculate p-value]
    G --> H{p < α?}
    H -->|Yes| I[Reject H0; evidence supports H1]
    H -->|No| J[Fail to Reject H0]
```

## 4. Detailed Hypotheses

### H1: Policy Comparison

- Define the estimand and practical improvement threshold after measuring a reproducible baseline.
- Choose paired or independent inference based on the evaluation design. Available helpers include Mann–Whitney U for unmatched samples and an exact sign test for matching seed sets; paired score differences are bootstrapped by seed. Dependence between model-training repetitions still needs consideration.
- Declare the multiplicity family before confirmatory analysis.
- **Effect size:** Cohen's d is reported to quantify practical magnitude; no universal 0.5 cutoff is used as an automatic exclusion rule.
- **Status:** Not tested; exploratory baseline comparison exists, but selection and confirmatory protocol are pending

### H2: Algorithm Comparison

- Candidates must be limited to the actual integration-supported models.
- The comparison CLI can emit pairwise results and Holm-adjusted p-values; no global multi-group or post-hoc Dunn test is implemented.
- No sample-size/power analysis or outcome comparison has been completed.
- **Status:** Not tested; exploratory single-candidate result is insufficient; full matrix and protocol pending

### H3: Hyperparameter Tuning Effect

- **H0:** Hyperparameter tuning does not improve the declared primary outcome under the selected estimand.
- **H1:** Hyperparameter tuning improves the declared primary outcome by the predeclared practical threshold.
- Wilcoxon signed-rank is not implemented. Select a paired method only after defining the independent replication unit and matched configuration design.
- **Status:** Not tested; matched tuning study pending

### Exploratory Feature Analysis

Feature groups are evaluated through predeclared ablations, held-out performance, uncertainty intervals, and sensitivity analysis. The canonical state has 17 values (16 cells and current score); this analysis does not claim it is a Markov blanket or sufficient statistic.

## 5. Testing Procedure

```mermaid
flowchart TD
    A[F1 Framework Correctness] --> B[Acceptance Tests]
    C[F2 Framework Quality] --> D[Matched Benchmarks]
    E[F3 Search Effect] --> F[Paired Repeated Runs]
    G[H1-H3 Application] --> H[Pre-registered Statistical Tests]
    
    B --> I[Evaluate declared criteria; Holm-adjust comparisons]
    D --> I
    F --> I
    H --> I
    
    I --> J{Significant?}
    J -->|Yes| K[Reject H0 — report CI and effect size]
    J -->|No| L[Fail to Reject H0]
```

## 6. Effect Size and Power

**Power analysis:** None has been performed. Define a meaningful effect, variance, experimental unit, dependence structure, and multiplicity family before selecting a sample size. Game count alone does not determine power.

## 7. Results Summary

| Hypothesis | Result | Decision |
|-----------|--------|----------|
| F1 | TBD (pending framework validation) | TBD |
| F2 | TBD (pending framework validation) | TBD |
| F3 | TBD (pending framework validation) | TBD |
| H1 | TBD (pending application evaluation) | TBD |
| H2 | TBD (pending application evaluation) | TBD |
| H3 | TBD (pending application evaluation) | TBD |

## 8. Hypothesis Testing Conclusions

All hypothesis and framework-validation results will be reported after experimentation with proper statistical rigor:
1. Framework capabilities will be reported through acceptance tests, matched benchmarks, resource measurements, and reproducibility results.
2. Model comparisons will use supported pairwise helpers unless a validated global method is implemented.
3. Tuning and feature claims require matched studies and recorded budgets.
4. Feature analysis does not establish a Markov blanket or sufficiency claim.

## 9. Reporting Standards

All hypothesis test results will be reported with:
- Null and alternative statements
- Test statistic value
- p-value and whether the method is exact or approximate
- Effect size (Cohen's d, Cramér's V, or appropriate measure)
- Confidence interval (bootstrap 95% CI)
- Practical significance interpretation
- Declared multiplicity family and correction (the current comparison CLI uses Holm)

## 10. Multiple Comparison Correction

Declare the comparison family and correction before analysis. The CLI currently applies Holm adjustment to its pairwise p-values. No fixed comparison family or alpha is established before the candidate set and confirmatory design are specified.

## 11. Assumptions and Limitations

1. **Repeated conditions:** Game outcomes are analyzed with respect to shared seeds, paired instances, and trained-model repetitions; independence is not assumed automatically.
2. **Identical distribution:** All models are tested on the same declared game-instance protocol.
3. **Seed:** A fixed seed supports repeatability checks, not evidence of generalization.
4. **Sample size:** Sample size is justified using a predeclared minimum practical effect and the experimental unit, not only the number of games.
5. **Test assumptions:** Non-parametric does not mean assumption-free; tie handling, exchangeability, dependence, and sampling design must be addressed.

## 12. Declared confirmatory protocol (declared 2026-10-07, before any fit on the 20k corpus)

This section is the prospective declaration for the application hypotheses H1–H3 and the best-algorithm
question. It was committed before any model was fitted on `data/raw/corpus-20k-2026-10-07/`.

- **Corpus and split:** 20,000 random-play games, collector seed 5,000,000, 100 rollouts per valid action.
  The shared `split_boundaries` 70/15/15 chronological game partition applies: games 0–13,999 train,
  14,000–16,999 validation, 17,000–19,999 test. Test games are used for the label-level holdout report only.
- **Candidates:** RandomForest, ExtraTrees, AdaBoost, KNN, NaiveBayes, each trained through AutoML on the 17-value
  state. Hyperparameters: `--tune-trials 12` TPE over RandomForest/ExtraTrees `n_estimators`/`max_depth`
  (others use the fixed pilot configuration); grouped 5-fold CV on development games selects configurations.
- **Repeated fits:** each candidate is fitted with 5 training seeds (42–46). Deterministic models (KNN,
  NaiveBayes) are expected to repeat exactly and are reported as such.
- **Estimand:** mean final game score of the policy over game seeds 6,000,000–6,001,999 (2,000 games, seeds
  disjoint from every training seed 5,000,000–5,019,999 and from all prior evaluation ranges), default 90/10
  spawn, 1,000-move limit. Candidate score per game seed = mean across its 5 fits. Baselines: random and the
  existing heuristic, same seeds.
- **Selection rule (best algorithm):** candidate with the highest mean score; it is called the winner only if
  its paired difference from every other candidate has a Holm-adjusted two-sided exact sign-test p < 0.05 AND
  a practical difference of at least 5% of the runner-up mean; otherwise the result is "no distinguishable
  winner" and ties are reported.
- **H1 (policy beats heuristic):** for each candidate, paired score difference against the heuristic; supported
  if the lower 95% paired-bootstrap bound exceeds +10% of the heuristic mean and the Holm-adjusted (family: 5
  candidate-vs-heuristic tests, alpha 0.05) sign-test p < 0.05.
- **H2 (candidates differ):** 10 pairwise comparisons, Holm family of 10, practical threshold 5% of the lower mean.
- **H3 (tuning helps):** RandomForest/ExtraTrees tuned (12 trials) vs the fixed default configuration fitted on
  the same data and evaluated on the same seeds; practical threshold 5%, family of 2.
- **Power rationale:** with 2,000 paired games and an assumed SD of the paired difference of 60% of the mean,
  the standard error is about 1.3% of the mean, so a 5% difference is about 3.7 SE. Assumption is checked
  post hoc and reported; it is not a formal power analysis.
- **Dependence:** fits share data, so fit-level variability is reported separately (min/max across fits) and
  inference is over game seeds conditional on the fitted models; it does not generalise to other corpora.
- **Reporting:** all results, including failures to support a hypothesis, are reported with retained CSVs,
  manifests, hashes, and dependency versions. No protocol parameter is changed after seeing results; any
  deviation is recorded as a deviation.

## 13. Answerability plan for the research questions (declared 2026-10-07, before these runs)

Each canonical research question is answerable only by a named run with a decision rule fixed in advance.

- **RQ1 (architecture):** answered by the source-audited architecture record plus the end-to-end CLI test;
  the decision rule is that every documented data contract has an executed test. No trade-off test is run, so
  the answer is descriptive.
- **RQ2 (framework validity):** answered "criteria met for correctness" if all of: 15/15 prediction repeats at four
  seeds, save/load equivalence, CLI/API parity, and a **clean-clone rebuild replication** (fresh `git clone` of the
  pinned commit, separate target directory, `RAYON_NUM_THREADS` 1 and 8) reproducing the seed-42 and seed-2026
  predictions byte-for-byte. Efficiency is answered by the declared optimizer-vs-manual comparison: "no material
  difference" when the paired bootstrap interval of every pooled comparison includes zero. The clean-clone
  replication is same-host and same-author; it is not an independent replication and is labelled so.
- **RQ3 (policy vs baselines and candidates):** answered by the confirmatory protocol of section 12 (H1-H3 and the
  winner-or-none rule). Nothing else is needed.
- **RQ4 (uncertainty and seed sensitivity):** answered by three declared extensions on the same evaluation seeds
  (6,000,000-6,001,999) and the same protocol parameters:
  1. *Training-seed sensitivity:* the five fits per arm of section 12. Report the between-fit range of the per-arm mean
     score as a fraction of the arm mean.
  2. *Data-size sensitivity:* nested prefixes of the 20k corpus with N = 1,000, 2,500, 5,000 and 10,000 games (plus
     the full 20,000 from section 12); the five candidates with fixed default configurations, three fit seeds each
     (42-44), 2,000 evaluation games. Report score against N with paired bootstrap intervals.
  3. *Corpus sensitivity:* a second independent corpus of 5,000 games, collector seed 7,000,000 (disjoint from every
     other seed range), same collection parameters; the same five candidates, three fit seeds, evaluated against the
     N = 5,000 prefix of the first corpus. Report the per-candidate corpus difference with a paired bootstrap interval
     over evaluation seeds and the between-corpus difference relative to the between-fit range.
  RQ4 is answered "score is stable" for an arm if between-fit range < 5% of its mean and the corpus difference
  interval is within +/-5% of the mean; otherwise it is answered "sensitive", with the magnitude reported. No
  protocol parameter is changed after seeing results.
- **Secondary diagnostic (feature ablation):** the ablation runner on the full 20k corpus with its declared budget.

## Implementation Record

- An exploratory disjoint-seed score matrix for five one-fit pilot candidates and two baselines is retained in `reports/action-frequency/disjoint-seeds/README.md`. It is not confirmatory evidence for any application hypothesis; paired bootstrap intervals and Cohen's dz are reported.

- Framework and application hypotheses remain provisional and untested. UCI diagnostics on split seeds 42, 2026, and 2027 are retained; repeated processes on each seed matched 15/15 predictions and save/load outputs under AutoML `82d8483`. An exploratory seven-agent 2048 score matrix is retained but does not satisfy H1/H2; its intervals and Cohen's dz use matched seed differences. The `88a86bf` Wine KNN disagreement is historical. No matched-budget framework benchmark, repeated-fit policy comparison, tuning, ablation, power analysis, or confirmatory test family is established.

---

## Verification (definition of done)

1. `test -f plans/08-Research-Report/02-Methodology/03-hypotheses.md` exits 0.
2. `grep -q '^# Plan 03 — ' plans/08-Research-Report/02-Methodology/03-hypotheses.md` exits 0.
3. `grep -q '^> \\*\\*Status:' plans/08-Research-Report/02-Methodology/03-hypotheses.md` exits 0.
4. `grep -q '^\*\*Goal:' plans/08-Research-Report/02-Methodology/03-hypotheses.md` exits 0.
5. `grep -q '^## Decision and evidence$' plans/08-Research-Report/02-Methodology/03-hypotheses.md` exits 0.
6. `grep -q '^## Open questions$' plans/08-Research-Report/02-Methodology/03-hypotheses.md` exits 0.
7. `grep -q '^## Later$' plans/08-Research-Report/02-Methodology/03-hypotheses.md` exits 0.
8. `bash /Users/evintleovonzko/Documents/works/kolosal/planout2/v2-ai-express/.claude/skills/writing-planout-plans/check-plan.sh plans/08-Research-Report/02-Methodology/03-hypotheses.md` exits 0.

## Open questions

- **Hypotheses remain untested.** Finalize estimands, thresholds, experimental units, candidate set, multiplicity family, and resource budget before confirmatory data collection.

## Later

- **Complete the remaining research or implementation work recorded above.** It stays deferred until its prerequisites, compute budget, and measurable acceptance evidence are available.

## 13b. Execution deviation: compute limits (recorded 2026-12-08)

Not a change to any protocol parameter (corpus, candidates, seeds, game seeds, thresholds are unchanged). At the
investigator's request the confirmatory runs use 1 worker thread (`RAYON_NUM_THREADS=1`, `OMP_NUM_THREADS=1`).
A 1 GB memory cap was first requested but is infeasible: loading the 20k corpus alone reached 1,729 MB RSS (watchdog
probe, 2026-12-08) irrespective of thread count. The investigator then set a 2 GB cap enforced by a watchdog (logs peak RSS, kills above the cap); two fits
(tuned RandomForest seeds 42 and 43) completed, then training peaked above 2 GB (2,061 MB, rising) and the watchdog
killed fit 3. The cap was raised to 3 GB (3,072 MB) on 2026-12-09 on the investigator's decision; the full corpus is kept. Consequence: long wall-clock time; timings are not benchmarks. A prior 4-thread attempt
fitted `random_forest_tuned-s42` (CV accuracy 0.3293, mean score 1136.6) before being stopped.
