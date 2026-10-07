//! Parquet storage for the canonical 17-value schema and its metadata sidecar.
//!
//! The Parquet training table has exactly the CSV columns (`grid_0..grid_15`,
//! `score_normalized` as `Float64`, `action` as `UInt8`). The sidecar has
//! `row_index,game_id,move_index,score` as `UInt64`. CSV remains the default
//! format; both formats are interchangeable through [`read_samples`] and
//! [`write_samples`], which dispatch on the file extension.

use crate::{
    data_pipeline::{self, csv_header, validate_sample, DataError, FEATURE_NAMES},
    game_engine::TrainingSample,
    state::STATE_FEATURES,
};
use polars::prelude::{
    Column, DataFrame, DataType, ParquetReader, ParquetWriter, PolarsError, SerReader,
};
use std::{fs::File, path::Path};

const METADATA_COLUMNS: [&str; 4] = ["row_index", "game_id", "move_index", "score"];

impl From<PolarsError> for DataError {
    fn from(error: PolarsError) -> Self {
        DataError::InvalidRow {
            line: 0,
            message: format!("Parquet/dataframe error: {error}"),
        }
    }
}

pub fn is_parquet(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext == "parquet")
}

fn schema_error(message: impl Into<String>) -> DataError {
    DataError::InvalidRow {
        line: 0,
        message: message.into(),
    }
}

fn write_frame(path: &Path, mut frame: DataFrame) -> Result<(), DataError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    ParquetWriter::new(File::create(path)?).finish(&mut frame)?;
    Ok(())
}

pub fn write_samples_parquet(
    training_path: impl AsRef<Path>,
    metadata_path: impl AsRef<Path>,
    samples: &[TrainingSample],
) -> Result<(), DataError> {
    for sample in samples {
        validate_sample(sample).map_err(schema_error)?;
    }
    let mut columns: Vec<Column> = FEATURE_NAMES
        .iter()
        .enumerate()
        .map(|(index, name)| {
            let values: Vec<f64> = samples.iter().map(|s| s.state_features[index]).collect();
            Column::new((*name).into(), values)
        })
        .collect();
    columns.push(Column::new(
        "action".into(),
        samples.iter().map(|s| s.action).collect::<Vec<u8>>(),
    ));
    write_frame(training_path.as_ref(), DataFrame::new(columns)?)?;

    let u64s = |f: fn(&TrainingSample) -> u64| samples.iter().map(f).collect::<Vec<u64>>();
    let metadata = DataFrame::new(vec![
        Column::new(
            METADATA_COLUMNS[0].into(),
            (0..samples.len() as u64).collect::<Vec<u64>>(),
        ),
        Column::new(METADATA_COLUMNS[1].into(), u64s(|s| s.game_id)),
        Column::new(METADATA_COLUMNS[2].into(), u64s(|s| s.move_index)),
        Column::new(METADATA_COLUMNS[3].into(), u64s(|s| s.score)),
    ])?;
    write_frame(metadata_path.as_ref(), metadata)
}

fn read_frame(path: &Path) -> Result<DataFrame, DataError> {
    Ok(ParquetReader::new(File::open(path)?).finish()?)
}

/// Check the exact column names/types of a Parquet training table and apply
/// the same finite/nonnegative/action-range rules as the CSV validator.
pub fn validate_parquet(path: impl AsRef<Path>) -> Result<usize, DataError> {
    let frame = read_frame(path.as_ref())?;
    let expected = csv_header();
    let names = frame.get_column_names();
    if names.iter().map(|n| n.as_str()).ne(expected.split(',')) {
        return Err(schema_error(format!(
            "Parquet columns mismatch; expected {}",
            csv_header()
        )));
    }
    let rows = frame.height();
    for name in &FEATURE_NAMES {
        let column = frame.column(name)?;
        if column.dtype() != &DataType::Float64 || column.null_count() > 0 {
            return Err(schema_error(format!("{name} must be non-null Float64")));
        }
        for (row, value) in column.f64()?.into_no_null_iter().enumerate() {
            if !value.is_finite() || value < 0.0 {
                return Err(DataError::InvalidRow {
                    line: row + 2,
                    message: format!("{name} is out of range: {value}"),
                });
            }
        }
    }
    let action = frame.column("action")?;
    if action.dtype() != &DataType::UInt8 || action.null_count() > 0 {
        return Err(schema_error("action must be non-null UInt8"));
    }
    if let Some((row, value)) = action
        .u8()?
        .into_no_null_iter()
        .enumerate()
        .find(|(_, value)| *value > 3)
    {
        return Err(DataError::InvalidRow {
            line: row + 2,
            message: format!("action must be 0..=3, got {value}"),
        });
    }
    Ok(rows)
}

fn read_metadata_parquet(path: &Path, rows: usize) -> Result<[Vec<u64>; 4], DataError> {
    let frame = read_frame(path)?;
    if frame
        .get_column_names()
        .iter()
        .map(|n| n.as_str())
        .ne(METADATA_COLUMNS)
    {
        return Err(schema_error("Parquet metadata columns mismatch"));
    }
    if frame.height() != rows {
        return Err(schema_error("training and metadata row counts differ"));
    }
    let mut out: [Vec<u64>; 4] = Default::default();
    for (slot, name) in out.iter_mut().zip(METADATA_COLUMNS) {
        let column = frame.column(name)?;
        if column.dtype() != &DataType::UInt64 || column.null_count() > 0 {
            return Err(schema_error(format!("{name} must be non-null UInt64")));
        }
        *slot = column.u64()?.into_no_null_iter().collect();
    }
    if out[0].iter().enumerate().any(|(i, v)| *v != i as u64) {
        return Err(schema_error(
            "metadata row index is missing or out of order",
        ));
    }
    Ok(out)
}

pub fn read_samples_parquet(
    training_path: impl AsRef<Path>,
    metadata_path: impl AsRef<Path>,
) -> Result<Vec<TrainingSample>, DataError> {
    let rows = validate_parquet(training_path.as_ref())?;
    let frame = read_frame(training_path.as_ref())?;
    let meta = read_metadata_parquet(metadata_path.as_ref(), rows)?;
    let mut samples: Vec<TrainingSample> = (0..rows)
        .map(|row| TrainingSample {
            state_features: [0.0; STATE_FEATURES],
            action: 0,
            score: meta[3][row],
            game_id: meta[1][row],
            move_index: meta[2][row],
        })
        .collect();
    for (index, name) in FEATURE_NAMES.iter().enumerate() {
        for (sample, value) in samples
            .iter_mut()
            .zip(frame.column(name)?.f64()?.into_no_null_iter())
        {
            sample.state_features[index] = value;
        }
    }
    for (sample, value) in samples
        .iter_mut()
        .zip(frame.column("action")?.u8()?.into_no_null_iter())
    {
        sample.action = value;
    }
    Ok(samples)
}

/// Validate a training table in either supported format; returns the row count.
pub fn validate_dataset(path: impl AsRef<Path>) -> Result<usize, DataError> {
    let path = path.as_ref();
    if is_parquet(path) {
        validate_parquet(path)
    } else {
        data_pipeline::validate_csv(path)
    }
}

/// Game IDs from a metadata sidecar in either format (for grouped splits).
pub fn read_game_ids(path: impl AsRef<Path>) -> Result<Vec<i64>, DataError> {
    let path = path.as_ref();
    if !is_parquet(path) {
        return data_pipeline::read_game_ids_csv(path);
    }
    let rows = read_frame(path)?.height();
    read_metadata_parquet(path, rows)?[1]
        .iter()
        .map(|&id| i64::try_from(id).map_err(|_| schema_error("game_id must fit i64")))
        .collect()
}

pub fn read_samples(
    training_path: impl AsRef<Path>,
    metadata_path: impl AsRef<Path>,
) -> Result<Vec<TrainingSample>, DataError> {
    if is_parquet(training_path.as_ref()) {
        read_samples_parquet(training_path, metadata_path)
    } else {
        data_pipeline::read_samples_csv(training_path, metadata_path)
    }
}

pub fn write_samples(
    training_path: impl AsRef<Path>,
    metadata_path: impl AsRef<Path>,
    samples: &[TrainingSample],
) -> Result<(), DataError> {
    if is_parquet(training_path.as_ref()) {
        write_samples_parquet(training_path, metadata_path, samples)
    } else {
        data_pipeline::write_samples_csv(training_path, samples)?;
        data_pipeline::write_sample_metadata_csv(metadata_path, samples)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_engine::{collect_random_game, RawBoardState};

    fn samples() -> Vec<TrainingSample> {
        let mut samples: Vec<_> = (0..4)
            .flat_map(|game_id| collect_random_game(game_id, 31 + game_id, 0.1, 12).samples)
            .collect();
        // A board above the 32768 encoding scale must survive both formats.
        let board =
            RawBoardState::from_grid([65536, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2]).unwrap();
        samples.push(TrainingSample {
            state_features: crate::state::BoardStateMl::from_board(&board).0,
            action: 3,
            score: 2_000_000,
            game_id: 9,
            move_index: 0,
        });
        samples
    }

    #[test]
    fn parquet_and_csv_round_trip_bit_exactly() {
        let dir = tempfile::tempdir().unwrap();
        let original = samples();
        let (pq, pq_meta) = (
            dir.path().join("a.parquet"),
            dir.path().join("a.meta.parquet"),
        );
        let (csv, csv_meta) = (dir.path().join("a.csv"), dir.path().join("a.meta.csv"));
        write_samples(&pq, &pq_meta, &original).unwrap();
        write_samples(&csv, &csv_meta, &original).unwrap();
        assert_eq!(validate_dataset(&pq).unwrap(), original.len());
        assert_eq!(validate_dataset(&csv).unwrap(), original.len());
        assert_eq!(read_samples(&pq, &pq_meta).unwrap(), original);
        assert_eq!(read_samples(&csv, &csv_meta).unwrap(), original);

        // CSV -> Parquet -> CSV reproduces identical bytes.
        let (pq2, pq2_meta) = (
            dir.path().join("b.parquet"),
            dir.path().join("b.meta.parquet"),
        );
        let (csv2, csv2_meta) = (dir.path().join("b.csv"), dir.path().join("b.meta.csv"));
        write_samples(&pq2, &pq2_meta, &read_samples(&csv, &csv_meta).unwrap()).unwrap();
        write_samples(&csv2, &csv2_meta, &read_samples(&pq2, &pq2_meta).unwrap()).unwrap();
        assert_eq!(std::fs::read(&csv).unwrap(), std::fs::read(&csv2).unwrap());
        assert_eq!(
            std::fs::read(&csv_meta).unwrap(),
            std::fs::read(&csv2_meta).unwrap()
        );
    }

    #[test]
    fn parquet_validation_rejects_schema_and_value_violations() {
        let dir = tempfile::tempdir().unwrap();
        let mut bad_action = samples();
        bad_action[0].action = 4;
        assert!(write_samples_parquet(
            dir.path().join("x.parquet"),
            dir.path().join("x.meta.parquet"),
            &bad_action
        )
        .is_err());

        // Wrong column set (metadata table used as training table).
        let (pq, meta) = (dir.path().join("a.parquet"), dir.path().join("m.parquet"));
        write_samples_parquet(&pq, &meta, &samples()).unwrap();
        assert!(validate_parquet(&meta).is_err());
        // Row-count mismatch between table and sidecar.
        let (other, other_meta) = (dir.path().join("o.parquet"), dir.path().join("om.parquet"));
        write_samples_parquet(&other, &other_meta, &samples()[..3]).unwrap();
        assert!(read_samples_parquet(&pq, &other_meta).is_err());
    }
}
