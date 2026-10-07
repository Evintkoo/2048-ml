#!/usr/bin/env bash
# Line coverage of the root crate (src/) measured with cargo-llvm-cov.
#
# Target: COVERAGE_MIN_LINES (default 80) -- the 80% figure proposed in
# plans/09-Quality/01-Testing/01-unit-testing.md. The gate fails the run below the target.
# Excluded from the figures: the automl/ submodule, tests/, and examples/ (they are not
# the code under test). Subprocess coverage of the CLI binary (tests/end_to_end_pipeline.rs)
# is included by cargo-llvm-cov.
#
# Usage: scripts/coverage.sh            # summary + gate
#        scripts/coverage.sh --html     # also write target/llvm-cov/html
#        COVERAGE_JOBS=2 scripts/coverage.sh   # limit cargo parallelism
set -euo pipefail

command -v cargo-llvm-cov >/dev/null || {
  echo "cargo-llvm-cov not installed: cargo install cargo-llvm-cov --locked && rustup component add llvm-tools-preview" >&2
  exit 2
}

jobs=()
[[ -n "${COVERAGE_JOBS:-}" ]] && jobs=(-j "$COVERAGE_JOBS")
ignore=(--ignore-filename-regex '(^|/)(automl|tests|examples)/')

cargo llvm-cov "${jobs[@]}" --no-report
mkdir -p target
cargo llvm-cov report "${ignore[@]}" --json --output-path target/llvm-cov-summary.json
[[ "${1:-}" == "--html" ]] && cargo llvm-cov report "${ignore[@]}" --html
python3 - <<'PY'
import json
t = json.load(open("target/llvm-cov-summary.json"))["data"][0]["totals"]
print(f"line coverage {t['lines']['percent']:.2f}% ({t['lines']['covered']}/{t['lines']['count']}); "
      f"functions {t['functions']['percent']:.2f}%; regions {t['regions']['percent']:.2f}%")
PY
cargo llvm-cov report "${ignore[@]}" --summary-only --fail-under-lines "${COVERAGE_MIN_LINES:-80}"
