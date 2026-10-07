# Plan 03 — References: the repository status is explicit and evidence based

> **Status: COMPLETE (2026-10-07).** Manifest references are source-checked against `Cargo.toml` files and the submodule pin; academic records are verified in the literature-review ticket's 2026-10-07 log. This appendix makes no literature claim.

**Goal:** State the current implementation and evidence boundary for references.
**Builds on:** [00](../../00-scope-and-traceability.md) — the project is supervised 4×4 2048 policy learning, and framework evaluation is a separate research track.

---

## Decision and evidence

**This appendix identifies software/dependency sources only.** It is not a verified academic bibliography, and manifest versions do not establish the exact locally executed toolchain or dependency state.

> **This appendix holds only non-lit refs. Literature refs live in `01-IMRD/00-literature-review.md`.**

See `01-IMRD/00-literature-review.md` (section 8, verification log, access date 2026-10-07) for the verified AutoML/HPO, reproducibility, and 2048 records; unverifiable Rust-survey citations were removed there. Software repositories (linfa, smartcore, the 2048 game repository) were fetched on 2026-10-07 and support project-scope statements only. Verification applies only to the bounded claims stated there.

**Appendix-only non-literature refs:**

- AutoML is a local path Git submodule (`.gitmodules`: `https://github.com/Evintkoo/automl`); `automl/Cargo.toml` declares package version `1.0.0`, and the pinned checkout at 2026-10-07 is `b4b038ef2dd69213555f7dcd6c9f2caefa8397a3` (`v1.0.0-142-gb4b038e`). Record the exact submodule commit for each result.
- Root `Cargo.toml` declares minimum Rust `1.75`, Polars `0.46`, and `rand_chacha 0.3`; record the actual compiler used for each experiment.
- AutoML manifest dependencies include Polars `0.46`, smartcore `0.3`, and linfa `0.7` (plus `linfa-trees`/`linfa-linear` `0.7`). Their presence does not prove each model path is functional.
- Optimizer implementations include TPE-related sampler/search APIs and pruner types; root tuning integration is limited; framework pruners exist, and the root search enables a median pruner only when the search configuration carries a `pruner` (per-fold running-mean accuracy reported via `optimize_with_pruner`; default off, source-checked 2026-10-07).

> **Deleted:** "All links accessible" unverified claim — links marked verified/unverified in literature-review.

## Implementation Record

- This is a redirect/specification for non-literature dependencies. Manifest locations and declared versions were checked. Selected academic references are verified in the literature-review ticket; broader bibliography review remains open. Actual runtime/submodule provenance must accompany each study result.

---

## Verification (definition of done)

1. `test -f plans/08-Research-Report/04-Appendix/03-references.md` exits 0.
2. `grep -q '^# Plan 03 — ' plans/08-Research-Report/04-Appendix/03-references.md` exits 0.
3. `grep -q '^> \\*\\*Status:' plans/08-Research-Report/04-Appendix/03-references.md` exits 0.
4. `grep -q '^\*\*Goal:' plans/08-Research-Report/04-Appendix/03-references.md` exits 0.
5. `grep -q '^## Decision and evidence$' plans/08-Research-Report/04-Appendix/03-references.md` exits 0.
6. `grep -q '^## Open questions$' plans/08-Research-Report/04-Appendix/03-references.md` exits 0.
7. `grep -q '^## Later$' plans/08-Research-Report/04-Appendix/03-references.md` exits 0.
8. `bash /Users/evintleovonzko/Documents/works/kolosal/planout2/v2-ai-express/.claude/skills/writing-planout-plans/check-plan.sh plans/08-Research-Report/04-Appendix/03-references.md` exits 0.

## Open questions

- **Bibliography verification remains open.** Verify primary records and connect each consequential claim to the source that supports it.

## Later

- **Complete the remaining research or implementation work recorded above.** It stays deferred until its prerequisites, compute budget, and measurable acceptance evidence are available.
