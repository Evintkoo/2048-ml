#!/usr/bin/env bash
# Bounded end-to-end smoke of the Parquet / registry / cleaning / policy-collector / seed-file paths.
# Usage: BIN=target/debug/game2048-ml scripts/run_data_pipeline_smoke.sh <output-dir>
# Produces tiny artifacts only (5-game collections, 2 rollouts per valid action).
set -euo pipefail
BIN=${BIN:-target/debug/game2048-ml}
OUT=${1:?output directory required}
mkdir -p "$OUT"

echo '{"schema_version":1,"global_seed":90728}' > "$OUT/seed.json"

# 1. Random collection from a seed file, with Parquet export; must reproduce the
#    retained 2026-09-27 randomness smoke bytes (63be2377... / a0c51bb4...).
"$BIN" data-collector collect --n-games 5 --seed-file "$OUT/seed.json" --rollouts 2 \
  --checkpoint-every 2 --threads 1 --also-parquet --output "$OUT/random.csv"
shasum -a 256 "$OUT/random.csv" "$OUT/random.metadata.csv"

# 2. Parquet validation, conversion round trip, byte-identical CSV after CSV->Parquet->CSV.
"$BIN" data-collector validate --input "$OUT/random.parquet"
"$BIN" data-collector convert --input "$OUT/random.parquet" --metadata "$OUT/random.metadata.parquet" \
  --output "$OUT/roundtrip.csv" --metadata-output "$OUT/roundtrip.metadata.csv"
cmp "$OUT/random.csv" "$OUT/roundtrip.csv"
cmp "$OUT/random.metadata.csv" "$OUT/roundtrip.metadata.csv"

# 3. Cleaning with board-dependent legality and score-consistency checks.
"$BIN" data-collector clean --input "$OUT/random.csv" --metadata "$OUT/random.metadata.csv" \
  --output "$OUT/cleaned.csv" --metadata-output "$OUT/cleaned.metadata.csv"
cmp "$OUT/random.csv" "$OUT/cleaned.csv"

# 4. Registry: register CSV (cross-checked against its collection manifest) and Parquet,
#    list the catalog, re-register (idempotent), verify.
"$BIN" data-collector register --input "$OUT/random.csv" --metadata "$OUT/random.metadata.csv" \
  --manifest "$OUT/random.manifest.json" --registry "$OUT/registry" --note "smoke: random 5 games"
"$BIN" data-collector register --input "$OUT/random.parquet" --metadata "$OUT/random.metadata.parquet" \
  --registry "$OUT/registry" --note "smoke: parquet copy"
"$BIN" data-collector register --input "$OUT/random.csv" --metadata "$OUT/random.metadata.csv" \
  --registry "$OUT/registry"
"$BIN" data-collector catalog --registry "$OUT/registry"
"$BIN" data-collector verify-registry --registry "$OUT/registry"

# 5. Policy-trajectory collector: fit a tiny policy, then collect from it with epsilon exploration.
"$BIN" train --data "$OUT/random.csv" --metadata "$OUT/random.metadata.csv" --cv-folds 2 \
  --output "$OUT/policy.json"
"$BIN" data-collector collect --n-games 5 --seed-file "$OUT/seed.json" --rollouts 2 \
  --checkpoint-every 2 --threads 1 --policy-model "$OUT/policy.json" --epsilon 0.1 \
  --output "$OUT/policy_play.csv"
"$BIN" data-collector clean --input "$OUT/policy_play.csv" --metadata "$OUT/policy_play.metadata.csv" \
  --output "$OUT/policy_play.cleaned.csv" --metadata-output "$OUT/policy_play.cleaned.metadata.csv"
"$BIN" data-collector register --input "$OUT/policy_play.csv" --metadata "$OUT/policy_play.metadata.csv" \
  --manifest "$OUT/policy_play.manifest.json" --registry "$OUT/registry"
"$BIN" data-collector verify-registry --registry "$OUT/registry"
echo "smoke complete"
