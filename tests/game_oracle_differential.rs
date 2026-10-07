//! Differential test of `game_engine` against vectors computed by the independent
//! Python oracle (`scripts/game_oracle.py`). The oracle shares no code with the
//! engine. Regenerate fixtures with the commands in `reports/game_validation/`.
//!
//! Set `GAME_ORACLE_VECTORS=<file>` to run a larger oracle-generated file.

use game2048_ml::game_engine::{slide, slide_row_left, Direction, RawBoardState};
use serde_json::Value;
use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/game_oracle")
        .join(name)
}

fn jsonl(path: &PathBuf) -> Vec<Value> {
    std::fs::read_to_string(path)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()))
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn grid(value: &Value) -> [u32; 16] {
    let cells: Vec<u32> = value
        .as_array()
        .unwrap()
        .iter()
        .map(|cell| cell.as_u64().unwrap() as u32)
        .collect();
    cells.try_into().unwrap()
}

#[test]
fn every_row_of_the_exhaustive_line_alphabet_matches_the_oracle() {
    let rows = jsonl(&fixture("line_vectors.jsonl"));
    assert_eq!(rows.len(), 6 * 6 * 6 * 6);
    for case in rows {
        let input: Vec<u32> = case["row"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_u64().unwrap() as u32)
            .collect();
        let expected: Vec<u32> = case["out"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_u64().unwrap() as u32)
            .collect();
        let (out, gain) = slide_row_left(input.clone().try_into().unwrap()).unwrap();
        assert_eq!(out.to_vec(), expected, "row {input:?}");
        assert_eq!(gain, case["gain"].as_u64().unwrap(), "row {input:?}");
    }
}

#[test]
fn board_moves_masks_and_terminal_state_match_the_oracle() {
    let path = std::env::var_os("GAME_ORACLE_VECTORS")
        .map(PathBuf::from)
        .unwrap_or_else(|| fixture("board_vectors.jsonl"));
    let cases = jsonl(&path);
    assert!(cases.len() >= 1_000, "too few oracle vectors");
    for case in &cases {
        let start = grid(&case["grid"]);
        let board = RawBoardState::from_grid(start).unwrap();
        let moves = case["moves"].as_array().unwrap();
        for (action, direction) in Direction::ALL.into_iter().enumerate() {
            assert_eq!(
                direction as usize, action,
                "action ids are part of the spec"
            );
            let expected = &moves[action];
            let expected_after = grid(&expected["out"]);
            let expected_gain = expected["gain"].as_u64().unwrap();
            let expected_changed = expected["changed"].as_bool().unwrap();

            let (after, gain) = slide(start, direction).unwrap();
            assert_eq!(after, expected_after, "slide {start:?} {direction:?}");
            assert_eq!(gain, expected_gain, "slide gain {start:?} {direction:?}");
            assert_eq!(board.would_change(direction), expected_changed);

            let mut played = board;
            let result = played.execute_move(direction).unwrap();
            assert_eq!(result.changed, expected_changed);
            if expected_changed {
                assert_eq!(played.grid, expected_after);
                assert_eq!(played.score, expected_gain);
                assert_eq!(result.score_gained, expected_gain);
                assert_eq!(played.move_count, 1);
                assert_eq!(
                    result.merges.iter().map(|m| m.score_gained).sum::<u64>(),
                    expected_gain
                );
            } else {
                assert_eq!(played, board, "no-op move must leave the board untouched");
                assert_eq!(result.score_gained, 0);
            }
        }
        let mask: Vec<bool> = case["mask"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_bool().unwrap())
            .collect();
        assert_eq!(board.valid_mask().to_vec(), mask, "mask {start:?}");
        assert_eq!(
            board.is_game_over(),
            case["game_over"].as_bool().unwrap(),
            "terminal {start:?}"
        );
    }
}

/// Rigorous bound used in reports/game_validation: merges conserve the tile sum and each executed
/// move adds exactly one spawn of at most 4, so after m moves every tile is <= sum <= 4 * (m + 2).
/// Also checks the engine's u32 tile edge: merging two 2^31 tiles must fail atomically.
#[test]
fn tile_sum_is_conserved_and_bounded_by_total_spawned_value() {
    use game2048_ml::game_engine::{simulate_random_game, GameError};
    for seed in 0..200 {
        let game = simulate_random_game(seed, 0.1, 1_000);
        let sum: u64 = game.board.grid.iter().map(|&t| t as u64).sum();
        let spawned_upper = 4 * (game.move_count + 2);
        assert!(sum <= spawned_upper, "seed {seed}");
        assert!(sum >= 2 * (game.move_count + 2), "each spawn is at least 2");
        assert!(u64::from(game.max_tile) <= sum);
    }
    let mut edge = [0_u32; 16];
    edge[0] = 1 << 31;
    edge[1] = 1 << 31;
    let mut board = RawBoardState::from_grid(edge).unwrap();
    assert_eq!(
        board.execute_move(Direction::Left),
        Err(GameError::TileOverflow)
    );
    assert_eq!(board.grid, edge, "failed merge must not mutate the board");
}

#[test]
fn engine_error_contracts_for_invalid_tiles_and_rollout_counts() {
    use game2048_ml::game_engine::{GameError, RolloutLabeler, MAX_ROLLOUTS_PER_ACTION};
    // The reported index is the position in the row, not in the compacted row.
    assert_eq!(
        slide_row_left([0, 0, 3, 0]),
        Err(GameError::InvalidTile { index: 2, value: 3 })
    );
    let board = RawBoardState::from_grid([2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]).unwrap();
    let labeler = RolloutLabeler {
        n_rollouts: MAX_ROLLOUTS_PER_ACTION + 1,
        ..Default::default()
    };
    assert_eq!(
        labeler.label(&board, 1, 0, 0),
        Err(GameError::TooManyRollouts(MAX_ROLLOUTS_PER_ACTION + 1))
    );
    let zero = RolloutLabeler {
        n_rollouts: 0,
        ..Default::default()
    };
    assert_eq!(
        zero.label(&board, 1, 0, 0),
        Err(GameError::InvalidRolloutCount)
    );
}
