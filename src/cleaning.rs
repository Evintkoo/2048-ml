//! Row cleaning and board-dependent validation for canonical training rows.
//!
//! The 16 grid features are `tile / 32768`, so each board is exactly
//! recoverable from the canonical row; no separate board-bearing audit table
//! is required to re-check that a label is a legal move. Cleaning removes only
//! invalid rows and true ingest duplicates; it never filters by score.

use crate::{
    data_pipeline::validate_sample,
    game_engine::{RawBoardState, TrainingSample},
    state::SCORE_FEATURE_INDEX,
};
use serde::Serialize;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug)]
pub struct CleaningConfig {
    /// Drop a repeated `(game_id, move_index)` whose full row is bit-identical.
    pub remove_exact_duplicates: bool,
    /// Rebuild each board from the features and require the label to be legal.
    pub check_legality: bool,
}

impl Default for CleaningConfig {
    fn default() -> Self {
        Self {
            remove_exact_duplicates: true,
            check_legality: true,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct CleaningReport {
    pub rows_in: usize,
    pub rows_out: usize,
    pub invalid_rows_removed: usize,
    pub undecodable_board_rows_removed: usize,
    pub score_mismatch_rows_removed: usize,
    pub illegal_action_rows_removed: usize,
    pub exact_duplicate_rows_removed: usize,
    /// Same `(game_id, move_index)` with different content: kept ("if in
    /// doubt, keep the row") but reported so the caller can investigate.
    pub conflicting_key_rows_kept: usize,
}

/// Recover the board from the canonical features. Fails unless every cell is
/// exactly `tile / 32768` for a power-of-two (or zero) tile.
pub fn decode_board(
    features: &[f64; crate::state::STATE_FEATURES],
) -> Result<RawBoardState, String> {
    let mut grid = [0_u32; 16];
    for (cell, &feature) in grid.iter_mut().zip(features) {
        let tile = (feature * 32768.0).round();
        if !(0.0..2_147_483_648.0).contains(&tile) || tile / 32768.0 != feature {
            return Err(format!("cell value {feature} is not tile/32768"));
        }
        *cell = tile as u32;
    }
    RawBoardState::from_grid(grid).map_err(|error| error.to_string())
}

fn score_matches(sample: &TrainingSample) -> bool {
    let expected = (sample.score as f64 + 1.0).log10() / 6.0;
    (sample.state_features[SCORE_FEATURE_INDEX] - expected).abs() <= 1e-9
}

type RowBits = (Vec<u64>, u8, u64);

fn row_bits(sample: &TrainingSample) -> RowBits {
    (
        sample.state_features.iter().map(|v| v.to_bits()).collect(),
        sample.action,
        sample.score,
    )
}

pub fn clean_samples(
    samples: &[TrainingSample],
    config: CleaningConfig,
) -> (Vec<TrainingSample>, CleaningReport) {
    let mut report = CleaningReport {
        rows_in: samples.len(),
        ..CleaningReport::default()
    };
    let mut kept = Vec::with_capacity(samples.len());
    let mut seen: HashMap<(u64, u64), HashSet<RowBits>> = HashMap::new();
    for sample in samples {
        if validate_sample(sample).is_err() {
            report.invalid_rows_removed += 1;
            continue;
        }
        if config.check_legality {
            let Ok(board) = decode_board(&sample.state_features) else {
                report.undecodable_board_rows_removed += 1;
                continue;
            };
            if !score_matches(sample) {
                report.score_mismatch_rows_removed += 1;
                continue;
            }
            if !board
                .get_valid_moves()
                .iter()
                .any(|direction| *direction as u8 == sample.action)
            {
                report.illegal_action_rows_removed += 1;
                continue;
            }
        }
        let variants = seen.entry((sample.game_id, sample.move_index)).or_default();
        let is_new = variants.insert(row_bits(sample));
        if !is_new && config.remove_exact_duplicates {
            report.exact_duplicate_rows_removed += 1;
            continue;
        }
        if is_new && variants.len() > 1 {
            report.conflicting_key_rows_kept += 1;
        }
        kept.push(sample.clone());
    }
    report.rows_out = kept.len();
    (kept, report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_engine::{collect_random_game, Direction, RolloutLabeler};
    use crate::state::BoardStateMl;

    fn sample_for(grid: [u32; 16], action: u8, game_id: u64, move_index: u64) -> TrainingSample {
        let mut board = RawBoardState::from_grid(grid).unwrap();
        board.score = 100;
        TrainingSample {
            state_features: BoardStateMl::from_board(&board).0,
            action,
            score: 100,
            game_id,
            move_index,
        }
    }

    #[test]
    fn decode_round_trips_every_collected_board() {
        let game = collect_random_game(1, 5, 0.1, 60);
        for (sample, board) in game.samples.iter().zip(&game.states) {
            assert_eq!(
                decode_board(&sample.state_features).unwrap().grid,
                board.grid
            );
        }
        let mut features = game.samples[0].state_features;
        features[0] = 0.3;
        assert!(decode_board(&features).is_err());
        features[0] = 3.0 / 32768.0; // not a power of two
        assert!(decode_board(&features).is_err());
    }

    #[test]
    fn relabeled_collected_rows_are_all_legal_and_unchanged() {
        let mut game = collect_random_game(2, 9, 0.1, 40);
        let labeler = RolloutLabeler {
            n_rollouts: 2,
            max_moves: 60,
            spawn_prob_4: 0.1,
        };
        crate::game_engine::relabel_game(&mut game, &labeler, 7).unwrap();
        let (cleaned, report) = clean_samples(&game.samples, CleaningConfig::default());
        assert_eq!(cleaned, game.samples);
        assert_eq!(report.rows_out, report.rows_in);
    }

    #[test]
    fn removes_illegal_duplicate_and_inconsistent_rows_but_keeps_others() {
        let mut grid = [0_u32; 16];
        grid[0] = 2; // top-left only: Up and Left do not change the board
        let legal = sample_for(grid, Direction::Down as u8, 0, 0);
        let illegal = sample_for(grid, Direction::Up as u8, 0, 1);
        let mut bad_score = sample_for(grid, Direction::Right as u8, 0, 2);
        bad_score.score = 5_000;
        let mut bad_tile = sample_for(grid, Direction::Down as u8, 0, 3);
        bad_tile.state_features[1] = 3.0 / 32768.0;
        let mut negative = sample_for(grid, Direction::Down as u8, 0, 4);
        negative.state_features[2] = -1.0;
        let duplicate = legal.clone();
        let mut conflict = legal.clone();
        conflict.action = Direction::Right as u8;
        // Same board at another game: a legitimate repeated state, must stay.
        let repeated_state = sample_for(grid, Direction::Down as u8, 1, 0);

        let rows = vec![
            legal.clone(),
            illegal,
            bad_score,
            bad_tile,
            negative,
            duplicate,
            conflict.clone(),
            repeated_state.clone(),
        ];
        let (cleaned, report) = clean_samples(&rows, CleaningConfig::default());
        assert_eq!(cleaned, vec![legal, conflict, repeated_state]);
        assert_eq!(
            report,
            CleaningReport {
                rows_in: 8,
                rows_out: 3,
                invalid_rows_removed: 1,
                undecodable_board_rows_removed: 1,
                score_mismatch_rows_removed: 1,
                illegal_action_rows_removed: 1,
                exact_duplicate_rows_removed: 1,
                conflicting_key_rows_kept: 1,
            }
        );
        // Legality can be disabled; the illegal row then survives.
        let (loose, loose_report) = clean_samples(
            &rows,
            CleaningConfig {
                check_legality: false,
                ..CleaningConfig::default()
            },
        );
        assert_eq!(loose_report.illegal_action_rows_removed, 0);
        assert!(loose.len() > cleaned.len());
    }
}
