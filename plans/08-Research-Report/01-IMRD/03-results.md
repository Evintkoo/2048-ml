# Plan 03 — Results: the repository status is explicit and evidence based

> **Status: PARTIAL (2026-10-07).** Four-seed UCI diagnostics and exploratory disjoint-seed 2048 score matrices are retained; the LaTeX manuscript and its PDF build now exist (`report/`, `scripts/build_report.sh`) and render every result from retained artifacts. Matched framework budgets and confirmatory policy results remain pending: the confirmatory study has not yet been run, so the manuscript states that plainly.

**Goal:** State the current implementation and evidence boundary for results.
**Builds on:** [00](../../00-scope-and-traceability.md) — the project is supervised 4×4 2048 policy learning, and framework evaluation is a separate research track.

---

## Decision and evidence

**This plan remains an output specification, not a completed results report.** UCI fixed-split outcomes now cover four split seeds; fixed process resource probes and a corrected candidate-grid diagnostic are retained in `reports/framework_validation/`. Two exploratory 10,000-seed comparisons of five fitted policies and two baselines are retained under `reports/action-frequency/`. Their bootstrap intervals and Cohen's dz use matched, training-disjoint seed pairs; each candidate/corpus has one fit. No matched-budget external framework comparison or confirmatory 2048 ranking is available.

> No empirical result or winner is claimed in this document.

## 1. Primary Framework Results

Framework results must report, for each named dataset and configuration:

- Predictive quality using task-appropriate metrics.
- Training and inference time.
- Peak memory and CPU use.
- Hyperparameter-search budget and best-trial trajectory.
- Failure rate and diagnostic category.
- Repeated-run reproducibility.
- Model serialization and reload equivalence.
- CLI/library/API output equivalence.

Initial named-dataset results are reported in `reports/framework_validation/README.md`. Matched external budgets, per-model resource profiles, CLI/API equivalence, and broader repeated-run evidence remain pending.

No 2048 game score can substitute for this table.

## Implementation Record

- **LaTeX manuscript built (2026-10-07).** `report/report.tex` plus `report/sections/*.tex` form the maintained source; `report/references.bib` holds only entries marked verified in `01-IMRD/00-literature-review.md` section 8 and `04-Appendix/03-references.md`; `scripts/build_report.sh` runs `scripts/build_report_tables.py` (artifacts -> `report/generated/` LaTeX tables, matplotlib PDF figures and number macros), `scripts/build_report_env.py` (engine/package/source versions -> auto-generated appendix) and `latexmk`, and the rendered draft is committed as `report/report.pdf`. Build intermediates (`report/build/`, `report/generated/`) are git-ignored. Numbering: decimal 1, 1.1, 1.1.1 (ISO 2145 scheme; no formal conformance audit). References: `biblatex-iso690` v0.4.1 (`iso-numeric`), which documents ISO 690:2010; **ISO 690:2021 conformance is not claimed or verified**. Confirmatory section: prints "confirmatory study not yet run" while `reports/confirmatory/2026-10-07/analysis.json` is absent and renders H1/H2/H3 tables, ranking and winner-or-none when it exists (layout-tested against a synthetic file that was not committed). Older sign-test p-values are taken from the exact recomputation CSV in `reports/review/2026-10-07-adversarial-code-review/`, not from the stored zeros. Remaining: select a venue template; spot-check author lists and titles in the bibliography against primary pages; regenerate after the confirmatory run.

- The three-dataset/five-model framework matrix is populated for split seeds 42, 2026, 2027, and 2028. Same-split repeated processes match all 15 prediction sets per seed; save/load predictions match in each run. Fixed-configuration per-case resource probes and a corrected matched candidate-grid diagnostic are available, but optimizer-budget matching remains incomplete. The 2048 comparison reports retain exploratory descriptive outcomes only; the selected-model result table remains unpopulated.
- Functional CLI/API parity is verified for all 15 framework dataset/model combinations in
  `tests/framework_validation_api_parity.rs`: metrics, splits, and prediction bytes match, while model
  hashes differ. Separate-process fit-phase RSS increments range from 3,391,488 to 8,798,208 bytes on
  one macOS arm64 host. These sampled values include fit temporaries and are not model-object estimates;
  full optimizer-budget comparisons remain incomplete.

## 2. 2048 Case-Study Winner Protocol (Canonical: `07-Benchmarking/01-Evaluation/01-benchmarking-framework.md`)

Winner protocol, sample size, seed roles, and inferential unit must be declared before confirmatory evaluation. The comparison CLI supports paired exact sign tests with paired-difference bootstrap intervals and Cohen's dz, or unmatched Mann–Whitney tests with independent bootstrap intervals and Cohen's d; it applies Holm adjustment but does not implement a global ranking gate. Baseline scores must be measured locally or supported by verified literature.

## 3. Concrete Schemas

### Illustrative Result Fields (Not an Implemented Schema)

```rust
pub struct IllustrativeGameResult {
    pub model: String,
    pub seed: u64,
    pub game_id: u64,
    pub score: u64,
    pub max_tile: u32,
}
```

Actual game CSVs and JSON manifests are the current benchmark artifacts. A future schema must be based on those outputs, and analysis must declare whether its inferential unit is a game, evaluation seed, or trained-model run.

### Statistical Helpers (Actual Location: `src/evaluation.rs`)

```rust
pub fn mann_whitney_u_pvalue(a: &[u64], b: &[u64]) -> Option<f64>;
pub fn paired_sign_test_pvalue(a: &[u64], b: &[u64]) -> Option<f64>;
pub fn holm_adjust(p: &[f64]) -> Vec<f64>;
```

The helper inventory and its limitations are summarized in the benchmarking analysis tickets.

## 4. Confirmatory Table Shells (Populated by Pipeline, Not Hand-Edited)

### Ranking Table Shell (No Case-Study Ranking Result)

| Model | Mean | Median | SD | 95% CI (bootstrap) | Rank | Training time | Declared pairwise result |
|-------|------|--------|----|---------------------|------|---------------|-----------|
| TBD | TBD | TBD | TBD | [TBD, TBD] | TBD | TBD | p=TBD, d=TBD |

The CLI can summarize and compare game-score files, and an exploratory seven-agent score matrix exists on seeds disjoint from the rollout corpus. This confirmatory results shell remains unfilled: the exploratory ordering comes from one small-corpus fit per model and no preregistered selection protocol.

### 3.2 Gate Table

| Comparison | Procedure | Adjusted p-value | Effect estimate | Bootstrap CI on difference |
|------------|-----------|------------------|-----------------|-----------------------------|
| Best vs measured baseline | TBD | TBD | TBD | [TBD, TBD] |
| Best vs runner-up | TBD | TBD | TBD | [TBD, TBD] |

### 3.3 Learning-Curve Hooks

Learning-curve metrics are not currently emitted by the training pipeline.

## 5. Visualization Spec (Generated, Not Mocked)

Charts are future outputs; the current CLI writes CSV summaries and JSON manifests.

## 6. Data-Quality Checklist (Automated)

- [ ] Result schema matches actual CSV and manifest
- [ ] Protocol and seed roles are recorded
- [ ] Experimental unit and dependence assumptions are stated
- [ ] Inputs, code revision, dependency versions, and analysis outputs are retained

## 7. Honest Reporting

Do not fill template cells or state null findings until the corresponding protocol has run. Report inconclusive and failed runs with retained evidence.

## 8. The report is compiled from LaTeX and follows international documentation standards

The generated manuscript uses LaTeX source as its maintained document and produces a PDF from
that source. Section and subsection numbering follows ISO 2145:1978; bibliographic references and
citations follow ISO 690:2021. ISO 2145 addresses document division numbering, while ISO 690
specifies bibliographic references and citations; neither defines a complete page layout.
[ISO 2145](https://www.iso.org/standard/6937.html), [ISO 690](https://www.iso.org/standard/72642.html).

Use semantic LaTeX commands and generated counters for headings, equations, figures, tables, and
cross-references. Store references in a machine-readable bibliography and validate the rendered
citations and reference list against ISO 690:2021; do not assume a LaTeX package supports the latest
edition without checking its conformance. Keep figures and tables generated from retained analysis
inputs, not manually redrawn values. Pin and record the LaTeX engine and package versions used for
each release build.

If a target journal, conference, or degree-granting institution supplies a mandatory template,
that template governs page layout and any conflicting style rules. Record its name and version, and
retain ISO 2145 and ISO 690 requirements wherever compatible. No target venue or institutional
template has yet been selected. The report source and a rendered draft PDF are implemented (see the Implementation Record).

---

## Verification (definition of done)

1. `test -f plans/08-Research-Report/01-IMRD/03-results.md` exits 0.
2. `grep -q '^# Plan 03 — ' plans/08-Research-Report/01-IMRD/03-results.md` exits 0.
3. `grep -q '^> \\*\\*Status:' plans/08-Research-Report/01-IMRD/03-results.md` exits 0.
4. `grep -q '^\*\*Goal:' plans/08-Research-Report/01-IMRD/03-results.md` exits 0.
5. `grep -q '^## Decision and evidence$' plans/08-Research-Report/01-IMRD/03-results.md` exits 0.
6. `grep -q '^## Open questions$' plans/08-Research-Report/01-IMRD/03-results.md` exits 0.
7. `grep -q '^## Later$' plans/08-Research-Report/01-IMRD/03-results.md` exits 0.
8. `bash /Users/evintleovonzko/Documents/works/kolosal/planout2/v2-ai-express/.claude/skills/writing-planout-plans/check-plan.sh plans/08-Research-Report/01-IMRD/03-results.md` exits 0.
9. `grep -q 'ISO 2145:1978' plans/08-Research-Report/01-IMRD/03-results.md` exits 0.
10. `grep -q 'ISO 690:2021' plans/08-Research-Report/01-IMRD/03-results.md` exits 0.
11. `grep -q 'LaTeX source as its maintained document' plans/08-Research-Report/01-IMRD/03-results.md` exits 0.
12. `grep -q 'No target venue or institutional template has yet been selected' plans/08-Research-Report/01-IMRD/03-results.md` exits 0.

## Open questions

- **The plan-scale evidence remains bounded by current results.** Larger studies need a declared resource budget and retained artifacts.
- **The final venue is unknown.** Its mandatory class can change layout and citation presentation; select it before producing a submission PDF and record any ISO-compatible deviations.

## Later

- **Complete the remaining research or implementation work recorded above.** It stays deferred until its prerequisites, compute budget, and measurable acceptance evidence are available.
- **Re-target the LaTeX manuscript to the selected venue template and rebuild after the confirmatory run.** The generic-article draft, build command (`scripts/build_report.sh`) and PDF exist; the venue template and the confirmatory results do not.
