#!/usr/bin/env bash
set -euo pipefail

cargo fmt --check
cargo test
cargo clippy --all-targets -- -D warnings
# Independent game-oracle self-check (the differential Rust test runs inside `cargo test`).
python3 scripts/game_oracle.py selftest
# Fail when the committed generated API inventory no longer matches src/.
python3 scripts/generate_api_inventory.py --check
