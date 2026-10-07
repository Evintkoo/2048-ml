# Plan 01 — Data Cleaning: the repository status is explicit and evidence based

> **Status: COMPLETE (2026-10-07).** `data-collector clean` removes invalid rows and exact duplicate rows and rechecks label legality and score consistency on the board recovered from the canonical features; it never filters by score.

**Goal:** State the current implementation and evidence boundary for data cleaning.
**Builds on:** [00](../../00-scope-and-traceability.md) — the project is supervised 4×4 2048 policy learning, and framework evaluation is a separate research track.

---

## Decision and evidence

**Cleaning and board-dependent validation are implemented.** `data-collector clean` (library: `cleaning::clean_samples`) drops rows that fail the schema checks, rows whose features are not exactly `tile / 32768` of a power-of-two board, rows whose `score_normalized` disagrees with the sidecar score, rows whose label is not a legal move on the recovered board, and exact duplicates of the same `(game_id, move_index)` row. Repeated board states across games are kept, conflicting rows that share a `(game_id, move_index)` key are kept and reported, and no score-based filtering exists. A JSON report with per-reason counts is written beside the output.

## 1. Purpose

Define the data cleaning process to ensure high-quality training data for the 2048 game ML model.

## 2. Data Cleaning Overview

Data cleaning removes errors, inconsistencies, and invalid data points from the raw dataset.

```mermaid
flowchart TD
    subgraph "Data Cleaning Pipeline"
        Raw[Raw Data]
        Raw --> Inspect[Inspect Data]
        Inspect --> Detect[Detect Issues]
        Detect --> Clean[Clean Data]
        Clean --> Validate[Validate Cleaned Data]
        Validate --> Store[Store Cleaned Data]
        
        Raw --> |100%| Inspect
        Inspect --> |Issues found| Detect
        Detect --> |Issues identified| Clean
        Clean --> |Cleaned| Validate
        Validate --> |Verified| Store
        
        style Raw fill:#ffcdd2
        style Store fill:#c8e6c9
    end
```

## 3. Cleaning Process

```mermaid
flowchart TB
    Process[Data Cleaning Process]
    Process --> Step1[Step 1: Remove Exact Duplicate Rows Only<br/>keep expected board-state duplicates]
    Process --> Step2[Step 2: Handle Missing Values]
    Process --> Step3[Step 3: Handle Invalid Rows Only<br/>keep all scores — no outlier removal]
    Process --> Step4[Step 4: Normalize Data]
    Process --> Step5[Step 5: Validate Schema]
    
    Step1 --> Step2
    Step2 --> Step3
    Step3 --> Step4
    Step4 --> Step5
    Step5 --> Done[Cleaned Data]
    
    style Step1 fill:#e3f2fd
    style Done fill:#e8f5e9
```

### 3.1 Duplicate Removal — Do NOT Naively Drop All Duplicates

```mermaid
flowchart TD
    Dups[Find Exact Duplicate Rows<br/>same 17 features + action]
    Dups --> Compare[Compare Records<br/>game_id + move_idx + features + action]
    Compare --> Identify[Identify Exact Duplicate Rows]
    Identify --> Remove[Remove Only Exact Duplicates<br/>if any]
    Remove --> Deduped[Deduplicated Dataset]
    
    style Remove fill:#fff3e0
    style Deduped fill:#c8e6c9
```

> **Duplicate board states are expected, especially early-game** (e.g., initial boards and early random tiles repeat across games). **Do NOT naively drop all rows with duplicate board states** — many distinct games share identical early states and they are valid signal.
> **Only drop exact duplicate rows** where the entire row (`17 features + action` + optional `score` metadata) is byte-identical *and* represents a true ingest duplication (same `game_id` + `move_idx` ingested twice). If in doubt, keep the row. Deduplication key must include `game_id`/`move_idx` or the full 17+action row, not board state alone. Grouping for CV remains by `game_id`; GroupKFold is group-aware but not chronological.

### 3.2 Missing Value Handling

```mermaid
flowchart TD
    Missing[Missing Values]
    Missing --> Strategy[Choose Strategy]
    Strategy --> Drop[Drop Records]
    Strategy --> Impute[Impute Values]
    Strategy --> Fill[Fill with Default]
    
    Drop --> Clean
    Impute --> Clean
    Fill --> Clean
    
    style Strategy fill:#e3f2fd
```

### 3.3 Invalid Row Handling — NOT Outlier Removal (Scores Are Heavy-Tailed Signal)

```mermaid
flowchart TD
    Invalid[Invalid Row Detection<br/>NOT outlier removal]
    Invalid --> Check[Validity Checks]
    Check --> NaN[NaN / Inf / Missing]
    Check --> Malformed[Malformed Row<br/>wrong column count / type]
    Check --> Illegal[Illegal Action<br/>action not in 0..3]
    
    NaN --> Flag[Flag Invalid Row]
    Malformed --> Flag
    Illegal --> Flag
    Flag --> Action[Drop Only Invalid Rows]
    
    style Flag fill:#fff3e0
```

> **Do NOT use Isolation Forest, IQR, or Z-Score to filter scores.** Game scores are **heavy-tailed and are signal** — high scores correspond to rare high-tile boards that the model must learn to achieve (max score / max tile). Flagging high scores as "outliers" discards the most valuable training examples and biases evaluation.
> **Keep all scores.** Only remove rows that are **invalid**: NaN/Inf/missing features, malformed rows (wrong `NF` ≠ 18), or illegal `action` (not 0–3 or not in `valid_moves` for that state). No score-based truncation, no top/bottom percentile filtering.

## 4. Cleaning Configuration

```rust
pub struct DataCleaningConfig {
    pub remove_exact_duplicate_rows: bool, // only exact 17+action duplicate rows, not board-state duplicates
    pub impute_strategy: ImputeStrategy, // automl uses ImputeStrategy (not ImputationStrategy)
    pub validate_schema: bool,
    // No outlier_method / outlier_threshold — scores are heavy-tailed signal; keep all scores.
    // Only invalid rows (NaN/Inf/malformed/illegal action) are removed.
}
```

> **Removed `OutlierMethod` / `outlier_threshold`.** Isolated type deleted — outlier removal on scores is disallowed. If an `OutlierMethod` enum exists elsewhere, delete it or deprecate it and keep only invalid-row handling.

## 5. Cleaning Validation

```mermaid
flowchart TD
    Validation[Cleaning Validation]
    Validation --> Check1[No Exact Duplicate Rows<br/>board-state duplicates expected — keep]
    Validation --> Check2[No Missing / NaN / Inf]
    Validation --> Check3[No Invalid Rows<br/>keep all scores — heavy-tailed signal]
    Validation --> Check4[Schema Valid<br/>17+action = 18 cols, action 0..3]
    Validation --> Check5[Values in Range<br/>finite and nonnegative features; values above 1 allowed]
    
    Check1 --> Pass{All Pass?}
    Check2 --> Pass
    Check3 --> Pass
    Check4 --> Pass
    Check5 --> Pass
    Pass --> |Yes| Clean[Data is Clean]
    Pass --> |No| Iterate[Re-clean]
    
    style Clean fill:#c8e6c9
    style Iterate fill:#fff3e0
```

### 5.1 GroupKFold Leakage Note (Chronological, No Shuffle)

Cleaning **must not shuffle or leak groups**. For any downstream split or CV (see `05-Model/04-Evaluation/02-cross-validation.md`):

- `GroupKFold` **groups by `game_id`** so all states from one game stay in one fold — it is **group-aware, not temporally ordered** on its own.
- For temporal correctness, **sort games chronologically and use `shuffle=false`**: First 70% games chronologically → train, next 15% → val, last 15% → test; `GroupKFold` (or `TimeSeriesSplit` for strict forward-chaining) with `groups=game_id`. **Never shuffle games** before assignment — shuffling leaks future states into train.
- Stratification across time is disallowed for sequential splits.

## 6. Data Quality Metrics

```mermaid
flowchart TB
    Quality[Data Quality Metrics]
    Quality --> Completeness[Completeness Score]
    Quality --> Consistency[Consistency Score]
    Quality --> Accuracy[Accuracy Score]
    Quality --> Validity[Validity Score]
    
    Completeness --> Overall[Overall Quality]
    Consistency --> Overall
    Accuracy --> Overall
    Validity --> Overall
    
    style Overall fill:#e8f5e9
```

## 7. Cleaning Files Location

All data cleaning files are in `06-Data/04-Preprocessing/`:

```mermaid
flowchart LR
    Dir[06-Data/04-Preprocessing]
    Dir --> N01[01-data-cleaning.md]
    Dir --> N02[02-feature-engineering.md]
    Dir --> N03[03-data-normalization.md]
```

## 8. Next Steps

1. Run `data-collector clean` on each collected dataset before registering it.
2. Keep the cleaning report with the dataset registry entry.
3. Feature engineering stays out of scope (ticket 088).

## Implementation Record

- `src/cleaning.rs`: `decode_board`, `clean_samples`, `CleaningReport`. Tests: `decode_round_trips_every_collected_board`, `relabeled_collected_rows_are_all_legal_and_unchanged` (real rollout-labeled rows pass untouched), and `removes_illegal_duplicate_and_inconsistent_rows_but_keeps_others` (one row each of illegal action, wrong score, undecodable tile, negative feature, exact duplicate; a conflicting duplicate key and a repeated board in another game are kept; legality can be skipped).
- Evidence: `reports/data_pipeline_smokes/2026-10-07/` cleaned the 668-row random and 493-row policy-trajectory datasets with zero removals (report JSON files retained), confirming collector output is legal and consistent.
- Missing-value imputation does not apply: the canonical table has no missing values by construction and a missing or unparsable value is an invalid row.

---

## Verification (definition of done)

1. `test -f plans/06-Data/04-Preprocessing/01-data-cleaning.md` exits 0.
2. `grep -q '^# Plan 01 — ' plans/06-Data/04-Preprocessing/01-data-cleaning.md` exits 0.
3. `grep -q '^> \\*\\*Status:' plans/06-Data/04-Preprocessing/01-data-cleaning.md` exits 0.
4. `grep -q '^\*\*Goal:' plans/06-Data/04-Preprocessing/01-data-cleaning.md` exits 0.
5. `grep -q '^## Decision and evidence$' plans/06-Data/04-Preprocessing/01-data-cleaning.md` exits 0.
6. `grep -q '^## Open questions$' plans/06-Data/04-Preprocessing/01-data-cleaning.md` exits 0.
7. `grep -q '^## Later$' plans/06-Data/04-Preprocessing/01-data-cleaning.md` exits 0.
8. `bash /Users/evintleovonzko/Documents/works/kolosal/planout2/v2-ai-express/.claude/skills/writing-planout-plans/check-plan.sh plans/06-Data/04-Preprocessing/01-data-cleaning.md` exits 0.

## Open questions

- None blocking. Run `clean` on the 20,000-game corpus after collection and retain the report.

## Later

- **Complete the remaining research or implementation work recorded above.** It stays deferred until its prerequisites, compute budget, and measurable acceptance evidence are available.
