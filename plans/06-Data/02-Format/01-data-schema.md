# Plan 01 — Data Schema: the repository status is explicit and evidence based

> **Status: COMPLETE (2026-10-07).** The canonical 17-value schema and its row-aligned sidecar are implemented in CSV and Parquet; both validate and round-trip bit-exactly, and label legality is rechecked from the board recovered from the features.

**Goal:** State the current implementation and evidence boundary for data schema.
**Builds on:** [00](../../00-scope-and-traceability.md) — the project is supervised 4×4 2048 policy learning, and framework evaluation is a separate research track.

---

## Decision and evidence

**The v2 schema is implemented in two interchangeable formats.** The training table has 17 `Float64` features and an integer `action`; game/move/raw-score provenance is in an aligned sidecar. Validation checks the exact header/column names and types, width, finite/nonnegative features, and action range (values above one are valid). CSV is the default; Parquet (`*.parquet`, `src/parquet_io.rs`) stores `grid_0..grid_15,score_normalized` as `Float64`, `action` as `UInt8`, and the sidecar `row_index,game_id,move_index,score` as `UInt64`.

## 1. Purpose

Define the data schema for all training and evaluation data used in the 2048 game machine learning pipeline.

## 2. Data Schema Overview

The supervised training schema is the canonical 17-value state and one action label. Game and move provenance remain in an aligned sidecar, not model features.

```mermaid
flowchart TD
    subgraph "Data Schema — Classification Only"
        subgraph "State Record"
            Grid[Grid Features: 16 dims]
            Score[Normalized Current Score: 1 value]
            Action[Action: 0-3<br/>ONLY label]
            ScoreMeta[Score: u64<br/>metadata only]
        end

        subgraph "Game Record"
            GameID[Game ID: integer]
            AgentType[Agent Type]
            MoveCount[Move Count]
            FinalScore[Final Score<br/>benchmark only]
            Timestamp[Timestamp]
        end

        subgraph "Training Record — Classification"
            State[State Vector: 17 dims<br/>X]
            Label[Action Label 0-3<br/>y — ONLY target]
        end
    end

    State --> Dataset[Unified Dataset<br/>TaskType::MultiClassification]
    Game -.->|metadata| Dataset
    Training --> Dataset

    style Dataset fill:#e3f2fd
```

## 3. State Feature Schema

The model state has 17 values: row-major grid cells at indices 0–15,
divided by 32768, and `score_normalized` at index 16, encoded as
`log10(score+1)/6`. Finite, nonnegative values above one are valid.

## 4. Schema Definition

```rust
pub struct TrainingSample {
    pub state_features: [f64; 17],
    pub action: u8, // 0–3 classification label; only target
    // raw score, game ID, and move index are stored in aligned metadata
}
```

Move count and game history are not model inputs. Raw score is provenance; its
normalized current value is already feature index 16. No reward, next-state,
or done columns are part of the supervised schema.

## 5. Data Format Flow

```mermaid
flowchart TD
    Raw[Raw Board State]
    Raw --> Encode[Encode to 17-dim Vector]
    Encode --> Schema[Apply Data Schema]
    Schema --> Validate[Validate Schema]
    Validate --> Serialize[Serialize to Format]
    Serialize --> Store[Store Data]
    
    style Encode fill:#e3f2fd
    style Validate fill:#fff3e0
    style Store fill:#e8f5e9
```

## 6. Schema Validation

```mermaid
flowchart TD
    Validate[Schema Validation]
    Validate --> Check1[Check Dimensions: 17]
    Validate --> Check2[Check Types: f64]
    Validate --> Check3[Check finite, nonnegative values]
    Validate --> Check4[Check Action: 0-3]
    Validate --> Check5[Check Score: u64]
    
    Check1 --> AllPass{All Pass?}
    Check2 --> AllPass
    Check3 --> AllPass
    Check4 --> AllPass
    Check5 --> AllPass
    AllPass --> |Yes| Accept[Accept]
    AllPass --> |No| Reject[Reject]
    
    style Accept fill:#c8e6c9
    style Reject fill:#ffcdd2
```

## 7. Schema Files Location

All data schema files are in `06-Data/02-Format/`:

```mermaid
flowchart LR
    Dir[06-Data/02-Format]
    Dir --> N01[01-data-schema.md]
    Dir --> N02[02-data-format.md]
    Dir --> N03[03-data-standard.md]
```

## 8. CSV Schema for AutoML — 17 features + action

> **Training CSV is exactly 18 columns:** `grid_0..grid_15,score_normalized,action`. Raw score and provenance are stored in a separate aligned sidecar, never appended to training data. No `done`, `reward`, or `next_state` columns.

The automl framework consumes data in CSV format. The following defines the exact schema expected.

### 8.1 Column Definitions

| Column Name | Data Type | Description |
|-------------|-----------|-------------|
| `grid_0` | `f64` | Tile value at grid position (0,0) |
| `grid_1` | `f64` | Tile value at grid position (0,1) |
| `grid_2` | `f64` | Tile value at grid position (0,2) |
| `grid_3` | `f64` | Tile value at grid position (0,3) |
| `grid_4` | `f64` | Tile value at grid position (1,0) |
| `grid_5` | `f64` | Tile value at grid position (1,1) |
| `grid_6` | `f64` | Tile value at grid position (1,2) |
| `grid_7` | `f64` | Tile value at grid position (1,3) |
| `grid_8` | `f64` | Tile value at grid position (2,0) |
| `grid_9` | `f64` | Tile value at grid position (2,1) |
| `grid_10` | `f64` | Tile value at grid position (2,2) |
| `grid_11` | `f64` | Tile value at grid position (2,3) |
| `grid_12` | `f64` | Tile value at grid position (3,0) |
| `grid_13` | `f64` | Tile value at grid position (3,1) |
| `grid_14` | `f64` | Tile value at grid position (3,2) |
| `grid_15` | `f64` | Tile value at grid position (3,3) |
| `score_normalized` | `f64` | `log10(score+1)/6.0`; finite and non-negative, not globally capped at 1 |
| `action` | `u8` | Target label: 0=Up, 1=Down, 2=Left, 3=Right |

### 8.2 Data Formats

Supported formats for training data:
- **CSV** (`.csv`) — Primary format for automl ingestion
- **Parquet** (`.parquet`) — same 18 columns with typed dtypes (`Float64` features, `UInt8` action); sidecar in a second Parquet file. `data-collector validate/convert/clean/register`, `collect --also-parquet`, and `train` accept either format by extension.

### 8.3 Example Row

CSV has **17 feature columns + 1 action label = 18 columns total**:

```csv
grid_0,grid_1,grid_2,grid_3,grid_4,grid_5,grid_6,grid_7,grid_8,grid_9,grid_10,grid_11,grid_12,grid_13,grid_14,grid_15,score_normalized,action
0.0,0.000061,0.000122,0.000244,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.050172,2
```

### 8.4 Game State to CSV Row Mapping

Each CSV row represents a single **state-action pair** extracted from a game trajectory:

1. A game is played from start to finish (or until a terminal state).
2. At each step, the current board state is captured as the 17-dimensional feature vector.
3. The action taken at that step is recorded as the target label (`action` column).
4. The resulting row is added to the training dataset.
5. Multiple games are concatenated into a single CSV file.
6. Rows are stored as a flat table; game and move identifiers remain aligned in the sidecar for group splits and provenance.

```
Game 1:
  State(step 0) + Action(up)     → Row 1
  State(step 1) + Action(right)  → Row 2
  State(step 2) + Action(down)   → Row 3
  ...
Game 2:
  State(step 0) + Action(left)   → Row N
  ...
```

### 8.5 Data Type Summary

- All `grid_*` features: `f64` (tile values as f64, 0.0 for empty cells)
- `score_normalized`: `f64`, `log10(score+1)/6` at index 16
- `action` target: `u8` (integer class label: 0, 1, 2, or 3)
- CSV delimiter: `,` (comma)
- Header row: present (column names as defined above)
- Missing values: none expected; all features are deterministically computed from board state

## 9. Next Steps

The canonical schema, both serializations, and the validators are implemented and used by the root collector/trainer. A separate board-bearing audit format is not needed: each grid feature is `tile / 32768`, so `cleaning::decode_board` recovers the exact board from a canonical row and `data-collector clean` rechecks that the label is a legal move and that `score_normalized` matches the sidecar score.

## Implementation Record

- Exact 17-feature plus integer-action schema in CSV and Parquet, with separate score/game/move metadata. Validation rejects wrong header/columns, wrong Parquet dtypes or nulls, wrong width, non-finite or negative features, and invalid action IDs. Features above one are accepted when tiles exceed 32768 or scores exceed 1,000,000.
- Evidence: unit tests `parquet_and_csv_round_trip_bit_exactly` (CSV and Parquet reproduce identical samples, including a 65536 tile and a 2,000,000 score, and CSV to Parquet to CSV reproduces identical bytes) and `parquet_validation_rejects_schema_and_value_violations`; end-to-end smoke in `reports/data_pipeline_smokes/2026-10-07/` (668-row collection exported to Parquet, validated, converted back byte-identical, registered).
- Legality of labels is checked from the recovered board by `data-collector clean` (see ticket 087); no separate audit table is required.

---

## Verification (definition of done)

1. `test -f plans/06-Data/02-Format/01-data-schema.md` exits 0.
2. `grep -q '^# Plan 01 — ' plans/06-Data/02-Format/01-data-schema.md` exits 0.
3. `grep -q '^> \\*\\*Status:' plans/06-Data/02-Format/01-data-schema.md` exits 0.
4. `grep -q '^\*\*Goal:' plans/06-Data/02-Format/01-data-schema.md` exits 0.
5. `grep -q '^## Decision and evidence$' plans/06-Data/02-Format/01-data-schema.md` exits 0.
6. `grep -q '^## Open questions$' plans/06-Data/02-Format/01-data-schema.md` exits 0.
7. `grep -q '^## Later$' plans/06-Data/02-Format/01-data-schema.md` exits 0.
8. `bash /Users/evintleovonzko/Documents/works/kolosal/planout2/v2-ai-express/.claude/skills/writing-planout-plans/check-plan.sh plans/06-Data/02-Format/01-data-schema.md` exits 0.

## Open questions

- None blocking. Training reads either format through `automl::cli::load_data`; large-scale read/write cost of the 20,000-game corpus is unmeasured until that run finishes.

## Later

- **Complete the remaining research or implementation work recorded above.** It stays deferred until its prerequisites, compute budget, and measurable acceptance evidence are available.
