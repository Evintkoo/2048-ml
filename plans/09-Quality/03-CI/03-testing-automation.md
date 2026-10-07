# Plan 03 — Testing Automation: the repository status is explicit and evidence based

> **Status: PARTIAL (2026-10-07).** Cargo tests pass locally (58) and passed in the hosted workflow (39 at that revision); a coverage gate with a machine-readable summary and a weekly scheduled run are configured and verified locally but have not run on a hosted runner. No performance-trend or dashboard reporting exists.

**Goal:** State the current implementation and evidence boundary for testing automation.
**Builds on:** [00](../../00-scope-and-traceability.md) — the project is supervised 4×4 2048 policy learning, and framework evaluation is a separate research track.

---

## Decision and evidence

**This is an automation plan, not a test inventory.** Existing tests run through `scripts/ci-check.sh`, which is called by the GitHub Actions workflow; hosted run [36281445126](https://github.com/Evintkoo/2048-ml/actions/runs/36281445126) passed 39/39 at its revision. A separate `coverage` job runs `scripts/coverage.sh` (80% line gate, JSON summary uploaded as an artifact) and the workflow has a weekly schedule; both are untested on hosted runners.

> **See canonical `09-Quality/03-CI/01-ci-pipeline.md` — duplicate stub.** Repetitive CI mermaid trimmed; see canonical for pipeline.

## 1. Purpose

Define automated testing procedures for the 2048 ML system.

## 2. Testing Automation Architecture

> **Trimmed — see canonical `09-Quality/03-CI/01-ci-pipeline.md` §2 and `09-Quality/01-Testing/01-unit-testing.md` for testing architecture.**

## 3. Test Automation Pipeline

> **Trimmed — see canonical `09-Quality/03-CI/01-ci-pipeline.md` §3–5 for pipeline mermaid.**

## 4. Automated Test Categories

| Category | Tests | Execution Time | Frequency |
|----------|-------|---------------|-----------|
| Unit/root suite | Library and binary unit tests, `tests/library_contracts.rs` | included in 58 total tests across 7 suites; about 41 s for the whole suite locally (debug build) | GitHub Actions on push/PR/manual/weekly and local script |
| Integration | `tests/end_to_end_pipeline.rs` (6 tests) | about 40 s of the total | GitHub Actions workflow and local script |
| Game | `game_engine` unit tests; `tests/game_oracle_differential.rs` against fixtures from the independent oracle; `game_oracle.py selftest` | under 1 s | GitHub Actions workflow and local script |
| Research validation | Not automated | N/A | Requires separate experiment design |
| Performance | No scheduled suite | N/A | Not configured |

## 5. Test Execution Strategy

> **Trimmed — see `09-Quality/01-Testing/01-unit-testing.md` §7 for execution mermaid; see canonical CI pipeline.**

## 6. Test Automation Configuration

Coverage threshold: `COVERAGE_MIN_LINES`, default 80, in `scripts/coverage.sh`; no test-automation configuration type is implemented.

## 7. Test Execution Dashboard

> **Trimmed duplicate mermaid — see canonical `09-Quality/03-CI/01-ci-pipeline.md` §10 for dashboard.**

## 8. Automated Testing Benefits

> **Trimmed — duplicate benefits mermaid removed; see canonical `09-Quality/03-CI/01-ci-pipeline.md`.**

## 9. Test Results Tracking

> **Trimmed — see canonical `09-Quality/03-CI/01-ci-pipeline.md` §10 for tracking; duplicate mermaid removed.**

## 10. Reporting

The coverage job uploads `coverage-summary` (`target/llvm-cov-summary.json`) as a workflow artifact on each run; no dashboard, performance-trend history, or regression alert is generated, and the artifact has not yet been produced on a hosted runner.

## Implementation Record

- Local verification on the current tree: 58 tests pass; `scripts/coverage.sh` reports 86.42% line coverage (3,882 of 4,492) against the 80% gate. The workflow additions have not been executed by GitHub Actions. No scheduled performance suite or historical report store exists.

---

## Verification (definition of done)

1. `test -f plans/09-Quality/03-CI/03-testing-automation.md` exits 0.
2. `grep -q '^# Plan 03 — ' plans/09-Quality/03-CI/03-testing-automation.md` exits 0.
3. `grep -q '^> \\*\\*Status:' plans/09-Quality/03-CI/03-testing-automation.md` exits 0.
4. `grep -q '^\*\*Goal:' plans/09-Quality/03-CI/03-testing-automation.md` exits 0.
5. `grep -q '^## Decision and evidence$' plans/09-Quality/03-CI/03-testing-automation.md` exits 0.
6. `grep -q '^## Open questions$' plans/09-Quality/03-CI/03-testing-automation.md` exits 0.
7. `grep -q '^## Later$' plans/09-Quality/03-CI/03-testing-automation.md` exits 0.
8. `bash /Users/evintleovonzko/Documents/works/kolosal/planout2/v2-ai-express/.claude/skills/writing-planout-plans/check-plan.sh plans/09-Quality/03-CI/03-testing-automation.md` exits 0.

## Open questions

- **Hosted evidence for the coverage job and the weekly schedule is pending.** Until a hosted run uploads the artifact, only local coverage evidence exists.
- **Scheduled performance reporting remains unconfigured.**

## Later

- **Complete the remaining research or implementation work recorded above.** It stays deferred until its prerequisites, compute budget, and measurable acceptance evidence are available.
