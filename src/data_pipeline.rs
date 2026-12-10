//! CSV storage and validation for the canonical 17-value supervised state.

use crate::{game_engine::TrainingSample, state::STATE_FEATURES};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    path::Path,
};
use thiserror::Error;

pub const FEATURE_NAMES: [&str; STATE_FEATURES] = [
    "grid_0",
    "grid_1",
    "grid_2",
    "grid_3",
    "grid_4",
    "grid_5",
    "grid_6",
    "grid_7",
    "grid_8",
    "grid_9",
    "grid_10",
    "grid_11",
    "grid_12",
    "grid_13",
    "grid_14",
    "grid_15",
    "score_normalized",
];

#[derive(Debug, Error)]
pub enum DataError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid dataset at line {line}: {message}")]
    InvalidRow { line: usize, message: String },
}

pub fn csv_header() -> String {
    format!("{},action", FEATURE_NAMES.join(","))
}

/// Append one validated training row in the `csv_header()` column order.
pub fn write_sample_row(writer: &mut impl Write, sample: &TrainingSample) -> Result<(), DataError> {
    validate_sample(sample).map_err(|message| DataError::InvalidRow { line: 0, message })?;
    for feature in sample.state_features {
        write!(writer, "{feature:.17},")?;
    }
    writeln!(writer, "{}", sample.action)?;
    Ok(())
}

pub fn write_samples_csv(
    path: impl AsRef<Path>,
    samples: &[TrainingSample],
) -> Result<(), DataError> {
    let path = path.as_ref();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut file = fs::File::create(path)?;
    writeln!(file, "{}", csv_header())?;
    for sample in samples {
        validate_sample(sample).map_err(|message| DataError::InvalidRow { line: 0, message })?;
        for feature in sample.state_features {
            write!(file, "{feature:.17},")?;
        }
        writeln!(file, "{}", sample.action)?;
    }
    file.flush()?;
    Ok(())
}

/// Write row-aligned provenance metadata separately from the training CSV,
/// preserving game groups without leaking IDs as features.
pub fn write_sample_metadata_csv(
    path: impl AsRef<Path>,
    samples: &[TrainingSample],
) -> Result<(), DataError> {
    let path = path.as_ref();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut file = fs::File::create(path)?;
    writeln!(file, "row_index,game_id,move_index,score")?;
    for (row_index, sample) in samples.iter().enumerate() {
        writeln!(
            file,
            "{row_index},{},{},{}",
            sample.game_id, sample.move_index, sample.score
        )?;
    }
    file.flush()?;
    Ok(())
}

pub fn validate_csv(path: impl AsRef<Path>) -> Result<usize, DataError> {
    let file = fs::File::open(path)?;
    let mut reader = BufReader::new(file);
    let mut header = String::new();
    reader.read_line(&mut header)?;
    let expected = csv_header();
    if header.trim_end() != expected {
        return Err(DataError::InvalidRow {
            line: 1,
            message: format!("header mismatch; expected {expected}"),
        });
    }
    let mut count = 0;
    for (offset, line) in reader.lines().enumerate() {
        let line_num = offset + 2;
        let line = line?;
        let fields: Vec<&str> = line.split(',').collect();
        if fields.len() != STATE_FEATURES + 1 {
            return Err(DataError::InvalidRow {
                line: line_num,
                message: format!(
                    "expected {} training columns, got {}",
                    STATE_FEATURES + 1,
                    fields.len()
                ),
            });
        }
        for (index, field) in fields[..STATE_FEATURES].iter().enumerate() {
            let value: f64 = field.parse().map_err(|_| DataError::InvalidRow {
                line: line_num,
                message: format!("feature {index} is not a number"),
            })?;
            if !value.is_finite() || value < 0.0 {
                return Err(DataError::InvalidRow {
                    line: line_num,
                    message: format!("feature {index} is out of range: {value}"),
                });
            }
        }
        let action: u8 = fields[STATE_FEATURES]
            .parse()
            .map_err(|_| DataError::InvalidRow {
                line: line_num,
                message: "action is not an integer".to_string(),
            })?;
        if action > 3 {
            return Err(DataError::InvalidRow {
                line: line_num,
                message: format!("action must be 0..=3, got {action}"),
            });
        }
        count += 1;
    }
    Ok(count)
}

pub fn validate_sample(sample: &TrainingSample) -> Result<(), String> {
    for (index, value) in sample.state_features.iter().copied().enumerate() {
        if !value.is_finite() || value < 0.0 {
            return Err(format!("feature {index} is out of range: {value}"));
        }
    }
    if sample.action > 3 {
        return Err(format!("action must be 0..=3, got {}", sample.action));
    }
    Ok(())
}

pub fn read_game_ids_csv(path: impl AsRef<Path>) -> Result<Vec<i64>, DataError> {
    let mut lines = BufReader::new(fs::File::open(path)?).lines();
    let header = lines.next().transpose()?.unwrap_or_default();
    if header != "row_index,game_id,move_index,score" {
        return Err(DataError::InvalidRow {
            line: 1,
            message: "metadata CSV header mismatch".to_string(),
        });
    }
    let mut game_ids = Vec::new();
    for (offset, line) in lines.enumerate() {
        let line_num = offset + 2;
        let line = line?;
        let fields: Vec<&str> = line.split(',').collect();
        if fields.len() != 4 || fields[0].parse::<usize>().ok() != Some(offset) {
            return Err(DataError::InvalidRow {
                line: line_num,
                message: "metadata row index is missing or out of order".to_string(),
            });
        }
        game_ids.push(
            fields[1]
                .parse::<i64>()
                .map_err(|_| DataError::InvalidRow {
                    line: line_num,
                    message: "game_id must fit i64".to_string(),
                })?,
        );
        fields[2]
            .parse::<u64>()
            .map_err(|_| DataError::InvalidRow {
                line: line_num,
                message: "move_index must be u64".to_string(),
            })?;
        fields[3]
            .parse::<u64>()
            .map_err(|_| DataError::InvalidRow {
                line: line_num,
                message: "score must be u64".to_string(),
            })?;
    }
    Ok(game_ids)
}

/// Read the training CSV and its row-aligned metadata sidecar back into
/// samples (features parse losslessly because they are written with 17
/// fractional digits). Every row is checked with [`validate_sample`].
pub fn read_samples_csv(
    training_path: impl AsRef<Path>,
    metadata_path: impl AsRef<Path>,
) -> Result<Vec<TrainingSample>, DataError> {
    validate_csv(training_path.as_ref())?;
    let bad = |line: usize, message: &str| DataError::InvalidRow {
        line,
        message: message.to_string(),
    };
    let mut metadata = BufReader::new(fs::File::open(metadata_path)?).lines();
    if metadata.next().transpose()?.as_deref() != Some("row_index,game_id,move_index,score") {
        return Err(bad(1, "metadata CSV header mismatch"));
    }
    let mut samples = Vec::new();
    let mut rows = BufReader::new(fs::File::open(training_path)?)
        .lines()
        .skip(1);
    for (offset, row) in rows.by_ref().enumerate() {
        let line = offset + 2;
        let row = row?;
        let fields: Vec<&str> = row.split(',').collect();
        let meta_line = metadata
            .next()
            .transpose()?
            .ok_or_else(|| bad(line, "metadata has fewer rows than training data"))?;
        let meta: Vec<&str> = meta_line.split(',').collect();
        if meta.len() != 4 || meta[0].parse::<usize>().ok() != Some(offset) {
            return Err(bad(line, "metadata row index is missing or out of order"));
        }
        let mut state_features = [0.0; STATE_FEATURES];
        for (slot, field) in state_features.iter_mut().zip(&fields) {
            *slot = field
                .parse()
                .map_err(|_| bad(line, "feature is not a number"))?;
        }
        let number = |text: &str| {
            text.parse::<u64>()
                .map_err(|_| bad(line, "metadata value must be u64"))
        };
        samples.push(TrainingSample {
            state_features,
            action: fields[STATE_FEATURES]
                .parse()
                .map_err(|_| bad(line, "action is not an integer"))?,
            score: number(meta[3])?,
            game_id: number(meta[1])?,
            move_index: number(meta[2])?,
        });
    }
    if metadata.next().is_some() {
        return Err(bad(0, "metadata has more rows than training data"));
    }
    Ok(samples)
}

/// Single source of truth for the chronological 70/15/15 game partition:
/// returns `(train_end, validation_end)` indices into the sorted unique game
/// IDs. The splitter command, the trainer's held-out test tail, and the
/// collector's pre-labeling assignment all call this function.
pub fn split_boundaries(n_games: usize) -> Result<(usize, usize), DataError> {
    if n_games < 3 {
        return Err(DataError::InvalidRow {
            line: 0,
            message: "at least 3 distinct games are required for train/validation/test".to_string(),
        });
    }
    let train_end = (n_games * 70 / 100).max(1).min(n_games - 2);
    let validation_count = (n_games * 15 / 100).max(1).min(n_games - train_end - 1);
    Ok((train_end, train_end + validation_count))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameDataSplit {
    pub train_indices: Vec<usize>,
    pub validation_indices: Vec<usize>,
    pub test_indices: Vec<usize>,
    pub train_games: Vec<u64>,
    pub validation_games: Vec<u64>,
    pub test_games: Vec<u64>,
}

/// Chronological 70/15/15 split on unique game IDs. Rows from a game always
/// stay together, and metadata IDs never enter the model feature matrix.
pub fn chronological_game_split(samples: &[TrainingSample]) -> Result<GameDataSplit, DataError> {
    let mut games: Vec<u64> = samples.iter().map(|sample| sample.game_id).collect();
    games.sort_unstable();
    games.dedup();
    let (train_end, validation_end) = split_boundaries(games.len())?;
    let train_games = games[..train_end].to_vec();
    let validation_games = games[train_end..validation_end].to_vec();
    let test_games = games[validation_end..].to_vec();
    let train_set: std::collections::HashSet<u64> = train_games.iter().copied().collect();
    let validation_set: std::collections::HashSet<u64> = validation_games.iter().copied().collect();
    let test_set: std::collections::HashSet<u64> = test_games.iter().copied().collect();
    let mut split = GameDataSplit {
        train_indices: Vec::new(),
        validation_indices: Vec::new(),
        test_indices: Vec::new(),
        train_games,
        validation_games,
        test_games,
    };
    for (index, sample) in samples.iter().enumerate() {
        if train_set.contains(&sample.game_id) {
            split.train_indices.push(index);
        } else if validation_set.contains(&sample.game_id) {
            split.validation_indices.push(index);
        } else if test_set.contains(&sample.game_id) {
            split.test_indices.push(index);
        } else {
            return Err(DataError::InvalidRow {
                line: index + 2,
                message: "sample game_id missing from split".to_string(),
            });
        }
    }
    Ok(split)
}

pub fn split_csv_by_game(
    training_path: impl AsRef<Path>,
    metadata_path: impl AsRef<Path>,
    output_dir: impl AsRef<Path>,
) -> Result<(), DataError> {
    let data_lines: Vec<String> = BufReader::new(fs::File::open(training_path)?)
        .lines()
        .collect::<Result<_, _>>()?;
    let metadata_lines: Vec<String> = BufReader::new(fs::File::open(metadata_path)?)
        .lines()
        .collect::<Result<_, _>>()?;
    if data_lines.first().map(String::as_str) != Some(csv_header().as_str()) {
        return Err(DataError::InvalidRow {
            line: 1,
            message: "training CSV header does not match canonical schema".to_string(),
        });
    }
    if metadata_lines.first().map(String::as_str) != Some("row_index,game_id,move_index,score") {
        return Err(DataError::InvalidRow {
            line: 1,
            message: "metadata CSV header mismatch".to_string(),
        });
    }
    if data_lines.len() != metadata_lines.len() {
        return Err(DataError::InvalidRow {
            line: 0,
            message: "training and metadata row counts differ".to_string(),
        });
    }
    let mut game_ids = Vec::with_capacity(data_lines.len().saturating_sub(1));
    for (offset, line) in metadata_lines.iter().skip(1).enumerate() {
        let fields: Vec<&str> = line.split(',').collect();
        if fields.len() != 4 || fields[0].parse::<usize>().ok() != Some(offset) {
            return Err(DataError::InvalidRow {
                line: offset + 2,
                message: "metadata row index is missing or out of order".to_string(),
            });
        }
        game_ids.push(
            fields[1]
                .parse::<u64>()
                .map_err(|_| DataError::InvalidRow {
                    line: offset + 2,
                    message: "game_id must be u64".to_string(),
                })?,
        );
    }
    let mut unique_games = game_ids.clone();
    unique_games.sort_unstable();
    unique_games.dedup();
    let (train_end, validation_end) = split_boundaries(unique_games.len())?;
    let train: std::collections::HashSet<u64> = unique_games[..train_end].iter().copied().collect();
    let validation: std::collections::HashSet<u64> = unique_games[train_end..validation_end]
        .iter()
        .copied()
        .collect();
    let test: std::collections::HashSet<u64> =
        unique_games[validation_end..].iter().copied().collect();

    fs::create_dir_all(output_dir.as_ref())?;
    for (name, group_set) in [
        ("train", &train),
        ("validation", &validation),
        ("test", &test),
    ] {
        let data_out = fs::File::create(output_dir.as_ref().join(format!("{name}.csv")))?;
        let mut data_writer = std::io::BufWriter::new(data_out);
        let metadata_out =
            fs::File::create(output_dir.as_ref().join(format!("{name}.metadata.csv")))?;
        let mut metadata_writer = std::io::BufWriter::new(metadata_out);
        writeln!(data_writer, "{}", data_lines[0])?;
        writeln!(metadata_writer, "row_index,game_id,move_index,score")?;
        let mut row_index = 0;
        for (index, &game_id) in game_ids.iter().enumerate() {
            if !group_set.contains(&game_id) {
                continue;
            }
            writeln!(data_writer, "{}", data_lines[index + 1])?;
            let fields: Vec<&str> = metadata_lines[index + 1].split(',').collect();
            writeln!(
                metadata_writer,
                "{row_index},{},{},{}",
                fields[1], fields[2], fields[3]
            )?;
            row_index += 1;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_engine::{collect_random_game, RawBoardState, TrainingSample};

    #[test]
    fn csv_roundtrip_validates_rows_and_header() {
        let game = collect_random_game(3, 45, 0.1, 1000);
        let path = std::env::temp_dir().join(format!(
            "2048-ml-{}-{}.csv",
            std::process::id(),
            game.result.seed
        ));
        write_samples_csv(&path, &game.samples).unwrap();
        assert_eq!(validate_csv(&path).unwrap(), game.samples.len());
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn canonical_csv_accepts_large_tile_and_score_encodings() {
        let board =
            RawBoardState::from_grid([65536, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]).unwrap();
        let sample = TrainingSample {
            state_features: crate::state::BoardStateMl::from_board(&board).0,
            action: 0,
            score: 2_000_000,
            game_id: 1,
            move_index: 0,
        };
        assert!(validate_sample(&sample).is_ok());
        let path =
            std::env::temp_dir().join(format!("2048-ml-large-state-{}.csv", std::process::id()));
        write_samples_csv(&path, &[sample]).unwrap();
        assert_eq!(validate_csv(&path).unwrap(), 1);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn rollout_relabeling_keeps_only_legal_actions() {
        let mut game = collect_random_game(3, 45, 0.1, 20);
        let labeler = crate::game_engine::RolloutLabeler {
            n_rollouts: 2,
            max_moves: 100,
            spawn_prob_4: 0.1,
        };
        crate::game_engine::relabel_game(&mut game, &labeler, 99).unwrap();
        for (sample, board) in game.samples.iter().zip(&game.states) {
            assert!(board
                .get_valid_moves()
                .iter()
                .any(|direction| *direction as u8 == sample.action));
        }
    }

    #[test]
    fn chronological_split_keeps_games_disjoint_and_ordered() {
        let samples: Vec<_> = (0..20)
            .flat_map(|game_id| collect_random_game(game_id, 42 + game_id, 0.1, 2).samples)
            .collect();
        let split = chronological_game_split(&samples).unwrap();
        assert_eq!(split.train_games.len(), 14);
        assert_eq!(split.validation_games.len(), 3);
        assert_eq!(split.test_games.len(), 3);
        assert!(split.train_games.last() < split.validation_games.first());
        assert!(split.validation_games.last() < split.test_games.first());
        assert!(split
            .train_indices
            .iter()
            .all(|&i| split.train_games.contains(&samples[i].game_id)));
    }

    #[test]
    fn trainer_test_tail_equals_standalone_splitter_test_partition() {
        // `train` (without --development-fraction) holds out the games after
        // `split_boundaries(n).1`; the splitter must assign exactly those to test.
        for n_games in 3..40_u64 {
            let samples: Vec<_> = (0..n_games)
                .flat_map(|game_id| collect_random_game(game_id, 7 + game_id, 0.1, 1).samples)
                .collect();
            let (train_end, validation_end) = split_boundaries(n_games as usize).unwrap();
            let split = chronological_game_split(&samples).unwrap();
            let expected_test: Vec<u64> = (validation_end as u64..n_games).collect();
            assert_eq!(split.test_games, expected_test, "n={n_games}");
            assert_eq!(split.train_games.len(), train_end);
            assert!(!split.validation_games.is_empty() && !split.test_games.is_empty());
        }
        assert!(split_boundaries(2).is_err());
    }

    #[test]
    fn model_input_is_exactly_the_canonical_seventeen_values() {
        // Plan 00: 16 cells + normalized score; no heuristic, history, or
        // move-count columns may enter the training table.
        assert_eq!(STATE_FEATURES, 17);
        assert!(FEATURE_NAMES[..16]
            .iter()
            .enumerate()
            .all(|(i, name)| *name == format!("grid_{i}")));
        assert_eq!(FEATURE_NAMES[16], "score_normalized");
        assert_eq!(csv_header().split(',').count(), 18);
        for heuristic in [
            "empty_fraction",
            "monotonicity",
            "smoothness",
            "merges_fraction",
            "corner_max",
            "move_count",
        ] {
            assert!(!csv_header().contains(heuristic));
        }
    }

    #[test]
    fn csv_split_writes_three_group_disjoint_parts() {
        let samples: Vec<_> = (0..20)
            .flat_map(|game_id| collect_random_game(game_id, 900 + game_id, 0.1, 3).samples)
            .collect();
        let root = std::env::temp_dir().join(format!("2048-ml-split-{}", std::process::id()));
        let input = root.join("all.csv");
        let metadata = root.join("all.metadata.csv");
        write_samples_csv(&input, &samples).unwrap();
        write_sample_metadata_csv(&metadata, &samples).unwrap();
        let output = root.join("splits");
        split_csv_by_game(&input, &metadata, &output).unwrap();
        let train = validate_csv(output.join("train.csv")).unwrap();
        let validation = validate_csv(output.join("validation.csv")).unwrap();
        let test = validate_csv(output.join("test.csv")).unwrap();
        assert_eq!(train + validation + test, samples.len());
        fs::remove_dir_all(root).unwrap();
    }
}
