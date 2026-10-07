# Plan 00 — Literature Review: the repository status is explicit and evidence based

> **Status: PARTIAL (2026-10-07).** Every cited reference was re-fetched against a primary record (one misattribution and one dead link fixed, two unverifiable Rust citations removed); the comparative review itself, Rust performance evidence, and heuristic-feature provenance remain incomplete.

**Goal:** State the current implementation and evidence boundary for literature review.
**Builds on:** [00](../../00-scope-and-traceability.md) — the project is supervised 4×4 2048 policy learning, and framework evaluation is a separate research track.

---

## Decision and evidence

**This plan is partial.** Bibliographic records and bounded claims for core HPO systems and two 2048 studies have been checked against proceedings, publisher, or repository records. The draft is not a completed comparative literature review. Unsupported 2048 score estimates and categorical Rust performance claims are not treated as facts.

## 1. Scope and Method

The primary review covers four connected areas: (i) AutoML system architecture and automated model selection, (ii) Rust-native machine-learning systems and ecosystem design, (iii) reproducible ML infrastructure and benchmarking, and (iv) 2048 heuristics/search and supervised sequential decision-making as the application case study. Every citation must be verified before appearing in the final thesis; provisional sources are explicitly marked and cannot support final claims.

The literature review must establish the framework gap first. 2048 literature is used to justify the case study, state representation, labels, and evaluation—not to replace the AutoML architecture contribution.

## 2. AutoML Systems and Architecture — Primary Literature

### 2.1 Automated Model Selection

Review classical model-selection pipelines, automated preprocessing, algorithm selection, hyperparameter optimization, early stopping, and resource-aware search. Distinguish AutoML systems from individual optimizers such as random search, TPE, and Hyperband.

### 2.2 AutoML System Design

Compare the architectural choices of established AutoML systems: data abstractions, pipeline composition, search-space representation, trial management, validation, persistence, parallelism, failure handling, and experiment tracking. The review must identify which capabilities are missing, difficult to reproduce, or poorly integrated in existing systems.

### 2.3 Rust-Native ML Systems

Review Rust ML and data-processing ecosystems, including type safety, ownership, parallel execution, serialization, FFI/interoperability, deployment, and the trade-off between native performance and algorithm/library coverage. Do not claim Rust is categorically faster; compare measured dimensions and cite primary technical sources.

### 2.4 Reproducibility and Benchmarking

Review dataset leakage, nested validation, random-seed control, benchmark fairness, resource reporting, artifact evaluation, and reproducible computational experiments. These principles define the framework-validation protocol. Verified anchor sources: [Cawley and Talbot (2010)](https://jmlr.org/papers/v11/cawley10a.html) (JMLR 11:2079-2107) on over-fitting in model selection and selection bias in performance evaluation, which motivates nested/held-out evaluation; [Pineau et al. (2021)](https://jmlr.org/papers/v22/20-303.html) (JMLR 22(164):1-20) on the NeurIPS 2019 reproducibility program (code submission and checklist); and [Bischl et al.](https://arxiv.org/abs/2107.05847) (arXiv 2107.05847, a review of HPO methods and best practices; journal version not checked). These support the motivation for the protocol, not any result of this project.

## 3. Application Case Study: 4×4 2048

### 3.1 History

Rodgers and Levine (2014), ["An Investigation into 2048 AI Strategies"](https://doi.org/10.1109/CIG.2014.6932920) (IEEE CIG 2014), compare Monte-Carlo Tree Search with Averaged Depth Limited Search for 2048; their abstract reports that MCTS plays reasonably well without domain knowledge, that ADLS performed better when supplied with a board-property evaluation function, and that guiding MCTS rollouts with an evaluation function did not help in their setup. This is a short conference paper and its result is not a baseline for the present simulator. The original game's implementation is Gabriele Cirulli's [open-source repository](https://github.com/gabrielecirulli/2048), whose README describes it as a clone of 1024 based on Saming's 2048 and indirectly inspired by Threes; the exact release date and any peer-reviewed history remain unverified and are not claimed.

Prior notes contained unverified score estimates for heuristic and random policies and an unsupported attribution. Those figures are removed as evidence. Any future baseline claim requires a verifiable source or a reproducible local measurement under a declared protocol. Search agents remain optional context under the canonical scope.

### 3.2 Heuristic Context (Separate from the Canonical 17-Value Input)

Candidate heuristic concepts include empty-cell count, monotonicity, smoothness, and merge potential. These are not additional canonical training inputs. Their sources and empirical predictive value need verification; implementation of similarly named measurements does not validate a literature claim.

### 3.3 ML on 2048 (Case-Study Context)

Szubert and Jaskowski (2014), ["Temporal difference learning of N-tuple networks for the game 2048"](https://doi.org/10.1109/CIG.2014.6932907) (IEEE CIG 2014), study temporal-difference learning with n-tuple networks without game-tree search; Jaskowski (2018, single author; arXiv 2016), ["Mastering 2048 with Delayed Temporal Coherence Learning, Multistage Weight Promotion, Redundant Encoding, and Carousel Shaping"](https://doi.org/10.1109/TCIAIG.2017.2651887) (IEEE Transactions on Games 10(1):3-14), reports extensions with those four techniques. An earlier draft misattributed the latter to "Szubert et al. (2016)"; that attribution is corrected here. These are reinforcement-learning methods and contextual prior work, not direct baselines for this supervised AutoML case study. Their task setups and published scores must not be compared with local scores without protocol-level reconciliation. External reproduction remains optional context, not an existing result.

### 3.4 Theory

Earlier notes about 15-puzzle complexity and a theoretical maximum tile are not established by this project and are removed. Published hardness results exist only for generalized n×n variants: [Mehta (2014)](https://arxiv.org/abs/1408.6315) shows a variant of 2048 is PSPACE-complete on n×n boards (arXiv preprint, not peer-review verified here), and [Abdelkader, Acharya and Dasler (2015)](https://arxiv.org/abs/1501.03837) show a generalized 2048 is NP-hard by reduction from 3-SAT (arXiv preprint). Asymptotic hardness in n says nothing about the fixed 4×4 board (a finite game) and is not used to support any claim here.

## 4. AutoML Methods Used by the Framework

### 4.1 Hyperparameter Optimization

[Bergstra et al. (2011)](https://papers.nips.cc/paper/4443-algorithms-for-hyper-parameter-optimization) (NIPS 24) introduce, alongside random search, two greedy expected-improvement methods, one of which is the tree-structured Parzen estimator (the paper's PDF has a "Tree-structured Parzen Estimator Approach (TPE)" section); [Bergstra and Bengio (2012)](https://jmlr.org/papers/v13/bergstra12a.html) (JMLR 13:281-305) show random trials are more efficient than grid trials for the settings studied; [Li et al. (2018)](https://jmlr.org/papers/v18/16-558.html) present Hyperband (JMLR 18(185):1-52; the earlier `volume18/16-558/16-558.html` link returned 404 and is replaced); and [Feurer and Hutter (2019)](https://doi.org/10.1007/978-3-030-05318-5_1), "Hyperparameter Optimization" (chapter 1 of *Automated Machine Learning*, Springer), survey HPO methods (verified via the Crossref record only; the Springer landing page was not retrievable). Hyperband is described by its authors as speeding up random search via adaptive resource allocation and early stopping. These records were checked against proceedings, publisher, or registry pages (see §8); they support method descriptions, not claims about this project's performance.

System-level examples clarify the distinction between an optimizer and an AutoML system. [Auto-WEKA](https://doi.org/10.1145/2487575.2487629) formulates combined algorithm selection and hyperparameter optimization (CASH) over WEKA classifiers and feature selectors. [auto-sklearn](https://proceedings.neurips.cc/paper/2015/hash/11d0e6287202fced83f79975ec59a3a6-Abstract.html) adds meta-learning warm starts and ensembles to Bayesian optimization. [TPOT](https://proceedings.mlr.press/v64/olson_tpot_2016.pdf) searches composed pipelines using genetic programming and evaluates them on classification tasks. These papers illustrate different search-space and lifecycle choices; their benchmark results are not directly comparable across protocols and do not establish that any system is superior to this project's framework.

The root integration uses `HyperOptX` with TPE for a limited RandomForest/ExtraTrees search over two parameters (`n_estimators`, `max_depth`; source-checked 2026-10-07). Pruning is opt-in: when the search configuration carries a `pruner`, the root search calls `HyperOptX::optimize_with_pruner` and each grouped-CV fold reports its running-mean accuracy to a median pruner (`src/main.rs`, `src/hyperopt_config.rs`); by default it is disabled. A median pruner is a different mechanism from Hyperband's successive halving, and no result here shows that pruning helps. Hyperband is contextual literature only; it is not implemented in the active root search.

### 4.2 AutoML for Sequential Applications (Secondary Gap)

For contextual comparison only, [Silver et al. (2017)](https://doi.org/10.1038/nature24270) study self-play reinforcement learning for Go, while [Schrittwieser et al. (2020)](https://doi.org/10.1038/s41586-020-03051-4) study planning with a learned model across Atari, Go, chess and shogi (both records verified via Crossref: Nature 550:354-359 and Nature 588:604-609). These are not supervised tabular AutoML evaluations and are not direct baselines for this project. The secondary gap is the limited evaluation of general-purpose AutoML systems in sequential stochastic applications with trajectory-generated tabular data.

## 5. Rust ML and Framework Positioning

- `automl v1.0.0` (`https://github.com/Evintkoo/automl`): the pinned source declares `TrainEngine`, `TaskType::MultiClassification`, multiple `ModelType` variants, and `CrossValidator`. Five variants (RandomForest, ExtraTrees, AdaBoost, KNN, NaiveBayes) have verified four-class probability output for the current 2048 task; other available variants are not assumed compatible.
- `polars 0.46`, `smartcore 0.3`, `linfa 0.7` (see `automl/Cargo.toml`).
- Linfa and SmartCore are documented as Rust ML ecosystem projects in their [official repository](https://github.com/rust-ml/linfa) and [official repository](https://github.com/smartcorelib/smartcore). These project descriptions establish scope and API positioning only; no peer-reviewed, controlled Rust-versus-other-language performance evidence has been identified here. Earlier citations to "Bravegates & Renzelmann (2019, arXiv Rust ML survey)" and to Matsakis/Lamport claims could not be located in Crossref or web search (2026-10-07) and are **removed as unverifiable**. The official repository READMEs (fetched 2026-10-07) describe linfa as a scikit-learn-inspired toolkit of classical ML algorithms and smartcore as a Rust ML library with tree ensembles (Random Forest, Extra Trees), SVMs, and preprocessing; no Rust-versus-other-language performance claim is made.

## 6. Gap Analysis

| # | Gap | In-Scope? | How Addressed |
|---|-----|-----------|---------------|
| 1 | Integrated Rust-native AutoML architecture | Yes | Architecture, data contracts, capability matrix, and validation |
| 2 | Reproducible Rust AutoML benchmarking | Yes | Fixed datasets, splits, budgets, seeds, and resource reporting |
| 3 | AutoML framework behavior in sequential stochastic data | Yes | 2048 case study with trajectory and policy evaluation |
| 4 | Model and hyperparameter selection under one native pipeline | Yes | Standard tabular and 2048 comparisons |
| 5 | Feature-group and label contribution in 2048 | Secondary | Ablation and sensitivity analysis |
| 6 | n×n / PSPACE / Markov blanket / information theory | No | Remove from core; retain only if rigorously justified |
| 7 | RL / DQN / MCTS reproduction | Optional context | Include only as explicitly defined baselines |

Remainder gaps are out-of-scope and removed (no TBD filler).

## 7. Contribution (Matches Introduction §5)

The primary contribution is the Rust-native AutoML architecture and its validation. The 2048 integration is the principal case study demonstrating end-to-end usability, not the only contribution. No PSPACE, Markov-blanket, or PAC claim is part of the core contribution without a separate rigorous proof.

## 8. References (Verified vs Provisional)

Verification log (access date 2026-10-07; "primary" = publisher, proceedings, arXiv, or Crossref DOI-registry record actually fetched):

| Reference | Record fetched | Status |
|---|---|---|
| Bergstra et al. 2011 (NIPS 24) | papers.nips.cc page and PDF (TPE section present) | verified |
| Bergstra and Bengio 2012 (JMLR 13) | jmlr.org | verified |
| Li et al. 2018 (JMLR 18(185)) | jmlr.org/papers/v18/16-558.html | verified (old URL 404, fixed) |
| Feurer and Hutter 2019 (chapter) | Crossref only | verified bibliographically; content not read |
| Auto-WEKA (KDD 2013, 847-855) | arXiv 1208.3719 and Crossref | verified |
| auto-sklearn (NeurIPS 2015) | proceedings.neurips.cc | verified |
| TPOT (PMLR 64:66-74, 2016) | proceedings.mlr.press | verified |
| Silver et al. 2017; Schrittwieser et al. 2020 | Crossref | verified bibliographically |
| Rodgers and Levine 2014 | Strathclyde portal and Crossref | verified |
| Szubert and Jaskowski 2014 | Crossref and author project page | verified |
| Jaskowski 2018 (arXiv 1604.05085) | arXiv and Crossref | verified, author attribution corrected |
| Mehta 2014; Abdelkader et al. 2015 | arXiv abstract pages | verified as preprints |
| Cawley and Talbot 2010; Pineau et al. 2021; Bischl et al. | jmlr.org, arXiv | verified |
| Cirulli 2048 repository | github.com | verified (origin statement only) |
| Bravegates and Renzelmann 2019; Matsakis/Lamport claims | none found | removed, unverified |

References still requiring primary-source and claim checks include a Rust-ecosystem comparative source, heuristic-feature (monotonicity/smoothness) provenance, 2048 release history, and every final thesis claim. Software repositories document current project capabilities but are not substitutes for peer-reviewed comparative evidence. See `04-Appendix/03-references.md` for dependency provenance.

## Implementation Record

- Review topics and a source-verification policy are outlined. Primary records for random search, TPE, Hyperband, Auto-WEKA, auto-sklearn, TPOT, and selected 2048 search/RL work have been checked and linked. Current framework evidence includes four repeated split seeds, fixed-configuration process resource probes, and a corrected candidate-grid study; these are descriptive protocol results, not literature claims or superiority evidence. Rust ecosystem performance evidence (none found), heuristic-feature provenance, and a written comparative review remain pending; the 2026-10-07 pass re-fetched every cited record and corrected one misattribution and one dead link; historical scores and categorical Rust performance assertions remain excluded.

---

## Verification (definition of done)

1. `test -f plans/08-Research-Report/01-IMRD/00-literature-review.md` exits 0.
2. `grep -q '^# Plan 00 — ' plans/08-Research-Report/01-IMRD/00-literature-review.md` exits 0.
3. `grep -q '^> \\*\\*Status:' plans/08-Research-Report/01-IMRD/00-literature-review.md` exits 0.
4. `grep -q '^\*\*Goal:' plans/08-Research-Report/01-IMRD/00-literature-review.md` exits 0.
5. `grep -q '^## Decision and evidence$' plans/08-Research-Report/01-IMRD/00-literature-review.md` exits 0.
6. `grep -q '^## Open questions$' plans/08-Research-Report/01-IMRD/00-literature-review.md` exits 0.
7. `grep -q '^## Later$' plans/08-Research-Report/01-IMRD/00-literature-review.md` exits 0.
8. `bash /Users/evintleovonzko/Documents/works/kolosal/planout2/v2-ai-express/.claude/skills/writing-planout-plans/check-plan.sh plans/08-Research-Report/01-IMRD/00-literature-review.md` exits 0.

## Open questions

- **The review remains bounded by verified sources.** Complete bibliography and claim checks before using literature to support thesis conclusions.

## Later

- **Complete the remaining research or implementation work recorded above.** It stays deferred until its prerequisites, compute budget, and measurable acceptance evidence are available.
