#!/usr/bin/env bash
# Runs every step needed to answer RQ2-RQ4 after the 20k corpus finishes (declared in 03-hypotheses.md sections 12-13).
# Resumable: each step skips existing outputs. Usage: scripts/run_rq_pipeline.sh
set -euo pipefail
BIN=${BIN:-target/rel2/release/game2048-ml}
A=data/raw/corpus-20k-2026-10-07
B=data/raw/corpus-5k-b-2026-10-07
mkdir -p "$B"

echo "== wait for corpus A collector"; while pgrep -f "data-collector collect" >/dev/null; do sleep 60; done
[ -f "$A/training.csv" ] || { echo "corpus A missing: $A/training.csv"; exit 1; }

echo "== corpus B (independent, seed 7000000, 5000 games)"
RESUME=""; [ -d "$B/training.checkpoint" ] && RESUME="--resume"
[ -f "$B/training.csv" ] || "$BIN" data-collector collect --n-games 5000 --seed 7000000 --rollouts 100 --threads 8 \
  --checkpoint-every 250 $RESUME --output "$B/training.csv" >> "$B/collect.log" 2>&1

echo "== validate, clean, register"
for D in "$A" "$B"; do
  "$BIN" data-collector validate --input "$D/training.csv"
  [ -f "$D/cleaned.csv" ] || "$BIN" data-collector clean --input "$D/training.csv" --metadata "$D/training.metadata.csv" \
    --output "$D/cleaned.csv" --metadata-output "$D/cleaned.metadata.csv" | tee "$D/clean.log"
  "$BIN" data-collector register --input "$D/training.csv" --metadata "$D/training.metadata.csv" \
    --manifest "$D/training.manifest.json" --registry data/registry --note "$(basename "$D")"
done
"$BIN" data-collector verify-registry --registry data/registry

echo "== confirmatory study (section 12)"
python3 scripts/run_confirmatory_study.py --data "$A/training.csv" --metadata "$A/training.metadata.csv" --bin "$BIN"
python3 scripts/analyze_confirmatory_study.py

echo "== sensitivity study (section 13)"
python3 scripts/run_sensitivity_study.py --corpus-a "$A/training.csv" --corpus-b "$B/training.csv" --bin "$BIN"
python3 scripts/analyze_sensitivity_study.py

echo "== ablation on 20k corpus"
"$BIN" ablation --data "$A/training.csv" --metadata "$A/training.metadata.csv" --corpus-label corpus-20k \
  --output-dir reports/ablation/corpus-20k-2026-10-07 --max-wall-seconds 21600

echo "== pipeline complete"
