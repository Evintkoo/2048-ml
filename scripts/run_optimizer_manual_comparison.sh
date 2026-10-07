#!/usr/bin/env bash
# Run the declared optimizer-vs-manual comparison (plans 04-framework-validation.md, section 8.1)
# for seeds 42, 2026, 2027. Refuses to overwrite existing output.
set -euo pipefail
cd "$(dirname "$0")/.."
OUT="${1:-reports/framework_validation/optimizer-vs-manual-2026-10-07}"
BIN="${BIN:-target/debug/game2048-ml}"
for seed in 42 2026 2027; do
  "$BIN" framework-search-validate --seed "$seed" --output-dir "$OUT/seed$seed/grid"
  "$BIN" framework-optimizer-arms \
    --protocol "$OUT/seed$seed/grid/matched-search-protocol.json" \
    --output-dir "$OUT/seed$seed/automl-arms"
  (cd scripts && python3 run_sklearn_randomized_search.py \
    --protocol "../$OUT/seed$seed/grid/matched-search-protocol.json" \
    --data-dir ../data/framework_validation \
    --output-dir "../$OUT/seed$seed/sklearn")
done
python3 scripts/summarize_optimizer_manual_comparison.py "$OUT"
python3 scripts/verify_optimizer_manual_comparison.py "$OUT"
