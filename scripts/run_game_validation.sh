#!/usr/bin/env bash
# Reproduce the numbers in reports/game_validation/2026-10-07/report.md.
#   scripts/run_game_validation.sh [work_dir]     (default: a fresh temp dir; keep it to inspect inputs)
# Uses cargo with low parallelism; override with CARGO_BUILD_JOBS.
set -euo pipefail
cd "$(dirname "$0")/.."
work="${1:-$(mktemp -d)}"
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}"
mkdir -p "$work"

python3 scripts/game_oracle.py selftest

# 1. Large randomized board differential: oracle generates, engine is compared in Rust.
python3 scripts/game_oracle.py generate --out "$work/big_vectors.jsonl" --count 200000 --seed 777
shasum -a 256 "$work/big_vectors.jsonl"
GAME_ORACLE_VECTORS="$work/big_vectors.jsonl" cargo test --test game_oracle_differential

# 2. Seeded full-game replays: engine drives, oracle verifies every move and spawn.
cargo build -q --example game_trace
trace=target/debug/examples/game_trace
"$trace" 1 2000 1000 random > "$work/trace_random.jsonl"
python3 scripts/game_oracle.py replay "$work/trace_random.jsonl"
"$trace" 1 300 1000 heuristic > "$work/trace_heuristic.jsonl"
python3 scripts/game_oracle.py replay "$work/trace_heuristic.jsonl"
shasum -a 256 "$work/trace_random.jsonl" "$work/trace_heuristic.jsonl"
