# Plan 02 — Game Validation: the repository status is explicit and evidence based

> **Status: COMPLETE for automated independent-oracle validation (2026-10-07).** A separate reference implementation agrees with the engine on all compared rules; the formal report is `reports/game_validation/2026-10-07/README.md`. The oracle shares an author with the engine and no human reviewer has audited it.

**Goal:** State the current implementation and evidence boundary for game validation.
**Builds on:** [00](../../00-scope-and-traceability.md) — the project is supervised 4×4 2048 policy learning, and framework evaluation is a separate research track.

---

## Decision and evidence

**Engine behavior is now compared with an independently written oracle** (`scripts/game_oracle.py`: different language, board representation, move and merge formulation, and terminal test). 0 mismatches on 1,296 exhaustive rows, 200,010 random boards x 4 directions, and 2,300 replayed seeded games (392,376 moves). The oracle is independent code, not an independent author; edge behavior outside the compared inputs (non-power-of-two tiles, exact RNG stream) is not covered.

## 1. Purpose

Define validation procedures for the implemented game rules and distinguish unit tests from independent oracle checks.

## 2. Game Validation Framework

```mermaid
flowchart TD
    subgraph "Game Validation"
        subgraph "Rule Validation"
            R1[Move Rules]
            R2[Merge Rules]
            R3[Scoring Rules]
            R4[Game Over Rules]
        end
        
        subgraph "State Validation"
            S1[Board State]
            S2[Score State]
            S3[Game State]
        end
        
        subgraph "Edge Case Validation"
            E1[Boundary Cases]
            E2[Special Cases]
            E3[Error Conditions]
        end
        
        R1 -->|validate| GV[Game Validation]
        R2 --> GV
        R3 --> GV
        R4 --> GV
        S1 --> GV
        S2 --> GV
        S3 --> GV
        E1 --> GV
        E2 --> GV
        E3 --> GV
        GV --> R[Validation Report]
    end
```

## 3. Game Rule Validation

```mermaid
graph TD
    A[Move Valid?] --> B[Up/Down/Left/Right]
    B --> C[Tiles Slide Correctly]
    C --> D[Merge Occurs When Equal]
    D --> E[Score Updated Correctly]
    E --> F[New Tile Spawns]
    F --> G[Game Over Detected]
    
    style G fill:#9f9,stroke:#363
```

## 4. Validation Test Matrix

| Rule | Test Case | Expected Result |
|------|-----------|----------------|
| Merge | Two 2 tiles merge | One 4 tile |
| Score | 2+2 merge | Score += 4 |
| Game Over | Full board, no moves | Game Over |
| Spawn | Empty cell available | New tile appears |

## 5. Game State Validation

```mermaid
flowchart TD
    A[Board State] --> B{4×4 Grid?}
    B -->|Yes| C{Values are Powers of 2?}
    C -->|Yes| D{Score Matches Merges?}
    D -->|Yes| E{Game Over Correct?}
    E -->|Yes| F[State Valid]
    E -->|No| G[State Invalid]
    C -->|No| G
    B -->|No| G
```

## 6. Edge Case Validation

```mermaid
mindmap
  root((Edge Cases))
    Board Boundaries
      Corner merges
      Edge sliding
    Game Boundaries
      Score overflow
      Maximum tile
      Full board without game over
    Move Boundaries
      No valid moves available
      Single valid move
      All tiles same value
```

## 7. Validation Pipeline

```mermaid
flowchart LR
    A[Define Tests] --> B[Execute Tests]
    B --> C[Validate Rules]
    C --> D[Validate States]
    D --> E[Validate Edge Cases]
    E --> F{All Valid?}
    F -->|Yes| G[Game Validated ✓]
    F -->|No| H[Fix Issues]
    H --> A
```

## 8. Validation Metrics

The report records, per check, the fixture size, source of the expected values (the oracle), the number of mismatches, and file hashes. Pass rate is reported as mismatch counts, not as a composite score.

## 9. Validation Reporting

```mermaid
graph TD
    A[Raw Results] --> B[Calculate Pass Rate]
    B --> C[Identify Failures]
    C --> D[Root Cause Analysis]
    D --> E[Generate Report]
    E --> F[Recommend Fixes]
```

## 10. Continuous Validation

The CI workflow runs `cargo test` (including the committed-fixture differential `tests/game_oracle_differential.rs`) and `python3 scripts/game_oracle.py selftest`. The large 200k-board run and the seeded replays are manual (`scripts/run_game_validation.sh`) and are not scheduled.

## Implementation Record

- Added the independent oracle, differential Rust test target, trace example, fixtures, and `reports/game_validation/2026-10-07/README.md` (method, results, mutation check, tile-bound argument, limitations). The oracle exposed one definitional difference (all-empty board terminal status, unreachable in play) that was resolved by stating terminal as "no legal move". Spawn legality, value set, 10% four-frequency (0.1001 and 0.1002, |z| < 0.3), and cell uniformity (max |z| 2.54) were checked on 392,376 spawns.
- Not covered: the ChaCha8 spawn stream itself, non-power-of-two tiles, and any human peer review.

---

## Verification (definition of done)

1. `test -f plans/09-Quality/02-Validation/02-game-validation.md` exits 0.
2. `grep -q '^# Plan 02 — ' plans/09-Quality/02-Validation/02-game-validation.md` exits 0.
3. `grep -q '^> \\*\\*Status:' plans/09-Quality/02-Validation/02-game-validation.md` exits 0.
4. `grep -q '^\*\*Goal:' plans/09-Quality/02-Validation/02-game-validation.md` exits 0.
5. `grep -q '^## Decision and evidence$' plans/09-Quality/02-Validation/02-game-validation.md` exits 0.
6. `grep -q '^## Open questions$' plans/09-Quality/02-Validation/02-game-validation.md` exits 0.
7. `grep -q '^## Later$' plans/09-Quality/02-Validation/02-game-validation.md` exits 0.
8. `bash /Users/evintleovonzko/Documents/works/kolosal/planout2/v2-ai-express/.claude/skills/writing-planout-plans/check-plan.sh plans/09-Quality/02-Validation/02-game-validation.md` exits 0.

## Open questions

- **A third-party or human-audited rule implementation is still absent.** The oracle was written by the repository author; an external implementation or human audit would strengthen the claim.

## Later

- **Complete the remaining research or implementation work recorded above.** It stays deferred until its prerequisites, compute budget, and measurable acceptance evidence are available.
