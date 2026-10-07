# Plan 02 — Data Format: the repository status is explicit and evidence based

> **Status: COMPLETE (2026-10-07).** CSV remains the default training format and Parquet read/write is implemented for the same schema and sidecar with round-trip tests; JSON stays for manifests/checkpoints.

**Goal:** State the current implementation and evidence boundary for data format.
**Builds on:** [00](../../00-scope-and-traceability.md) — the project is supervised 4×4 2048 policy learning, and framework evaluation is a separate research track.

---

## Decision and evidence

**CSV is canonical and Parquet is implemented as an equivalent format.** The collector writes feature/action CSV plus a row-aligned provenance CSV (optionally also Parquet with `--also-parquet`); `data-collector convert` moves a table and its sidecar between formats by file extension, and `validate`, `clean`, `register`, and `train` accept both.

## 1. Purpose

Define the single canonical storage format and one optional alternative.

## 2. Canonical — CSV (18 cols)

Training CSV is **exactly 18 columns**: 17 features + `action: u8` label. Raw `score: u64` and provenance use the separate metadata sidecar.

```csv
grid_0,...,grid_15,score_normalized,action
0.0,0.000061,...,0.050172,2
```
Header is the ordered 16 grid columns, `score_normalized`, and `action` as emitted by `csv_header()` (see `03-data-standard.md`). No `done`/`reward`/`next_state`.

## 3. Parquet

`src/parquet_io.rs` (Polars `parquet` feature, already a root dependency) writes and reads the same 18 columns with typed dtypes: `grid_0..grid_15` and `score_normalized` as `Float64`, `action` as `UInt8`; the sidecar has `row_index,game_id,move_index,score` as `UInt64`. `validate_parquet` enforces exact column names/order, dtypes, no nulls, finite nonnegative features, and `action <= 3`; `read_samples_parquet` also requires a row-aligned, in-order sidecar. Feature order, action typing, and sidecar alignment are identical to CSV.

```bash
2048-ml data-collector convert --input a.csv --metadata a.metadata.csv \
  --output a.parquet --metadata-output a.metadata.parquet
```

JSON is used for manifests/checkpoints, not as a training table.

## Implementation Record

- CSV training rows and aligned metadata are implemented and validated end-to-end; Parquet read/write, validation, and conversion are implemented in `src/parquet_io.rs`.
- Round-trip evidence: `parquet_and_csv_round_trip_bit_exactly` (identical samples through both formats; CSV to Parquet to CSV is byte-identical) and `reports/data_pipeline_smokes/2026-10-07/` (668 rows; Parquet 15.7 KB versus CSV 223 KB).
- Compression uses the Polars default; no scale or speed measurement has been made, so no performance claim is made for Parquet.

---

## Verification (definition of done)

1. `test -f plans/06-Data/02-Format/02-data-format.md` exits 0.
2. `grep -q '^# Plan 02 — ' plans/06-Data/02-Format/02-data-format.md` exits 0.
3. `grep -q '^> \\*\\*Status:' plans/06-Data/02-Format/02-data-format.md` exits 0.
4. `grep -q '^\*\*Goal:' plans/06-Data/02-Format/02-data-format.md` exits 0.
5. `grep -q '^## Decision and evidence$' plans/06-Data/02-Format/02-data-format.md` exits 0.
6. `grep -q '^## Open questions$' plans/06-Data/02-Format/02-data-format.md` exits 0.
7. `grep -q '^## Later$' plans/06-Data/02-Format/02-data-format.md` exits 0.
8. `bash /Users/evintleovonzko/Documents/works/kolosal/planout2/v2-ai-express/.claude/skills/writing-planout-plans/check-plan.sh plans/06-Data/02-Format/02-data-format.md` exits 0.

## Open questions

- Parquet versus CSV read/write cost on the 20,000-game corpus is unmeasured; CSV remains the default until a measurement justifies a change.

## Later

- **Complete the remaining research or implementation work recorded above.** It stays deferred until its prerequisites, compute budget, and measurable acceptance evidence are available.
