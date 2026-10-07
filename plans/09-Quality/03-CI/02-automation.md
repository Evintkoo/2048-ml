# Plan 02 — Automation: the repository status is explicit and evidence based

> **Status: PARTIAL (2026-10-07).** The local quality-check script now also runs the game-oracle self-test and the API-inventory freshness check, and a coverage script exists; all pass locally. The added steps have not run on a hosted runner, and deployment and research automation remain outside the configured scope.

**Goal:** State the current implementation and evidence boundary for automation.
**Builds on:** [00](../../00-scope-and-traceability.md) — the project is supervised 4×4 2048 policy learning, and framework evaluation is a separate research track.

---

## Decision and evidence

**A small quality-check script backs the GitHub workflow.** `scripts/ci-check.sh` runs formatting, Cargo tests, Clippy, the oracle self-test, and the generated-inventory check; `scripts/coverage.sh` measures and gates line coverage; `scripts/run_game_validation.sh` reproduces the manual game-validation evidence. None runs research benchmarks or deployment.

> **See canonical `09-Quality/03-CI/01-ci-pipeline.md` — this doc is a duplicate stub.** Trimmed repetitive mermaid; see canonical for pipeline diagrams.

## 1. Purpose

Define automation procedures for the 2048 ML system development workflow.

## 2. Automation Architecture

> **Trimmed duplicate mermaid — see canonical `09-Quality/03-CI/01-ci-pipeline.md` §2 for pipeline mermaid.** Minimal note only: Build → Test → Lint → Validate → Deploy.

## 3. Automation Pipeline

> **Trimmed — see canonical `09-Quality/03-CI/01-ci-pipeline.md` §3 for pipeline stages.** (Code Change → Build → Test → Lint → Deploy → Monitor).

## 4. Automation Categories

| Category | Tool | Purpose | Frequency |
|----------|------|---------|-----------|
| Build/check | Cargo | GitHub Actions push/PR/manual workflow; local script available | On configured workflow events |
| Test | Cargo | `scripts/ci-check.sh` and GitHub Actions | On configured workflow events |
| Coverage | cargo-llvm-cov | `scripts/coverage.sh`, CI `coverage` job | Push, pull request, manual, weekly |
| Generated docs freshness | Python 3 | `scripts/generate_api_inventory.py --check` | On configured workflow events |
| Lint | Cargo fmt/clippy | `scripts/ci-check.sh` and GitHub Actions | On configured workflow events |
| Deploy | None | No deployment target in scope | N/A |
| Monitor | None | No service monitoring target | N/A |

## 5. Test Automation Framework

> **Trimmed duplicate — see `09-Quality/03-CI/01-ci-pipeline.md` §6 and `09-Quality/01-Testing/01-unit-testing.md` for test mermaid.**

## 6. Deployment Automation

> **Trimmed — see canonical `09-Quality/03-CI/01-ci-pipeline.md` §4–5 for build/deploy mermaid.**

## 7. Automated Quality Gates

> **Trimmed — see canonical `09-Quality/03-CI/01-ci-pipeline.md` §7 for quality gates mermaid.**

## 8. Automation Scripts

No `AutomationConfig` implementation exists. `scripts/ci-check.sh` is the implemented local quality-check script; it makes no deployment or experiment-scheduling claim.

## 9. Automation Benefits

> **Trimmed — see canonical for benefits; duplicate mermaid removed.**

## 10. Monitoring Automation

> **Trimmed — see canonical `09-Quality/03-CI/01-ci-pipeline.md` for monitoring; duplicate mermaid removed.**

## Implementation Record

- `scripts/ci-check.sh` (format, tests, Clippy, oracle self-test, inventory freshness), `scripts/coverage.sh`, `scripts/run_game_validation.sh`, and the updated `.github/workflows/ci.yml` pass or run locally (58 tests, 86.42% line coverage). The hosted run [36281445126](https://github.com/Evintkoo/2048-ml/actions/runs/36281445126) covered only the original three checks. No deployment or research-benchmark automation exists.

---

## Verification (definition of done)

1. `test -f plans/09-Quality/03-CI/02-automation.md` exits 0.
2. `grep -q '^# Plan 02 — ' plans/09-Quality/03-CI/02-automation.md` exits 0.
3. `grep -q '^> \\*\\*Status:' plans/09-Quality/03-CI/02-automation.md` exits 0.
4. `grep -q '^\*\*Goal:' plans/09-Quality/03-CI/02-automation.md` exits 0.
5. `grep -q '^## Decision and evidence$' plans/09-Quality/03-CI/02-automation.md` exits 0.
6. `grep -q '^## Open questions$' plans/09-Quality/03-CI/02-automation.md` exits 0.
7. `grep -q '^## Later$' plans/09-Quality/03-CI/02-automation.md` exits 0.
8. `bash /Users/evintleovonzko/Documents/works/kolosal/planout2/v2-ai-express/.claude/skills/writing-planout-plans/check-plan.sh plans/09-Quality/03-CI/02-automation.md` exits 0.

## Open questions

- **Broader automation remains out of scope.** The configured checks do not schedule research benchmarks or deploy an application.
- **Hosted verification of the added steps is pending.** It requires a push, which this work did not perform.

## Later

- **Complete the remaining research or implementation work recorded above.** It stays deferred until its prerequisites, compute budget, and measurable acceptance evidence are available.
