//! Error-path and boundary contracts of the public library API (actions, CSV schema,
//! group metadata and splits, evaluation helpers, search-config files).

use game2048_ml::actions::{decide_action, masked_argmax, valid_actions, ActionError};
use game2048_ml::data_pipeline::{
    csv_header, read_game_ids_csv, split_csv_by_game, validate_csv, validate_sample,
};
use game2048_ml::evaluation::{
    bootstrap_mean_difference_ci, cohens_d, mann_whitney_u_pvalue, summarize_classification,
    valid_action_prediction_rate,
};
use game2048_ml::game_engine::{Direction, RawBoardState, TrainingSample};
use game2048_ml::hyperopt_config::HyperOptSearchConfig;
use std::path::Path;

fn write(dir: &Path, name: &str, text: &str) -> std::path::PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, text).unwrap();
    path
}

fn row(prefix: &[&str], action: &str) -> String {
    let mut fields: Vec<&str> = prefix.to_vec();
    fields.resize(17, "0.0");
    format!("{},{action}", fields.join(","))
}

#[test]
fn action_selection_masks_illegal_moves_and_rejects_bad_scores() {
    let board = RawBoardState::from_grid([2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]).unwrap();
    // The lone tile cannot move up or left, so only down (1) and right (3) are legal.
    assert_eq!(valid_actions(&board), vec![1, 3]);
    assert_eq!(
        decide_action(&[9.0, 0.1, 9.0, 0.2], &board),
        Ok(Direction::Right)
    );
    assert_eq!(
        masked_argmax(&[f64::NAN, 1.0, 0.0, 0.0], &[0, 1]),
        Err(ActionError::NonFiniteScore)
    );
    assert_eq!(
        masked_argmax(&[0.0; 4], &[4]),
        Err(ActionError::InvalidAction(4))
    );
    let terminal =
        RawBoardState::from_grid([2, 4, 2, 4, 4, 2, 4, 2, 2, 4, 2, 4, 4, 2, 4, 2]).unwrap();
    assert_eq!(
        decide_action(&[1.0; 4], &terminal),
        Err(ActionError::NoValidActions)
    );
}

#[test]
fn training_csv_validation_names_the_offending_line_and_reason() {
    let dir = tempfile::tempdir().unwrap();
    let header = csv_header();
    let cases = [
        ("wrong header\n".to_string(), "header mismatch"),
        (
            format!("{header}\n0.0,1.0,2.0\n"),
            "expected 18 training columns",
        ),
        (
            format!("{header}\n{}\n", row(&["x"], "0")),
            "feature 0 is not a number",
        ),
        (
            format!("{header}\n{}\n", row(&["-1.0"], "0")),
            "out of range",
        ),
        (
            format!("{header}\n{}\n", row(&["NaN"], "0")),
            "out of range",
        ),
        (
            format!("{header}\n{}\n", row(&[], "a")),
            "action is not an integer",
        ),
        (
            format!("{header}\n{}\n", row(&[], "4")),
            "action must be 0..=3",
        ),
    ];
    for (index, (text, expected)) in cases.iter().enumerate() {
        let path = write(dir.path(), &format!("c{index}.csv"), text);
        let error = validate_csv(&path).unwrap_err().to_string();
        assert!(error.contains(expected), "{error} !~ {expected}");
    }
    let good = write(
        dir.path(),
        "ok.csv",
        &format!("{header}\n{}\n", row(&["0.5"], "3")),
    );
    assert_eq!(validate_csv(&good).unwrap(), 1);
    assert!(validate_csv(dir.path().join("missing.csv")).is_err());

    let mut sample = TrainingSample {
        state_features: [0.0; 17],
        action: 0,
        score: 0,
        game_id: 0,
        move_index: 0,
    };
    assert!(validate_sample(&sample).is_ok());
    sample.state_features[3] = f64::INFINITY;
    assert!(validate_sample(&sample).unwrap_err().contains("feature 3"));
    sample.state_features[3] = 0.0;
    sample.action = 9;
    assert!(validate_sample(&sample).unwrap_err().contains("0..=3"));
}

#[test]
fn game_metadata_and_split_reject_misaligned_or_too_small_inputs() {
    let dir = tempfile::tempdir().unwrap();
    let header = "row_index,game_id,move_index,score";
    let bad = [
        ("bad header\n0,1,0,0\n".to_string(), "header mismatch"),
        (format!("{header}\n1,1,0,0\n"), "out of order"),
        (format!("{header}\n0,1,0\n"), "out of order"),
        (format!("{header}\n0,x,0,0\n"), "game_id"),
        (format!("{header}\n0,1,x,0\n"), "move_index"),
        (format!("{header}\n0,1,0,-5\n"), "score"),
    ];
    for (index, (text, expected)) in bad.iter().enumerate() {
        let path = write(dir.path(), &format!("m{index}.csv"), text);
        let error = read_game_ids_csv(&path).unwrap_err().to_string();
        assert!(error.contains(expected), "{error} !~ {expected}");
    }
    let meta = write(
        dir.path(),
        "meta.csv",
        &format!("{header}\n0,7,0,0\n1,7,1,2\n"),
    );
    assert_eq!(read_game_ids_csv(&meta).unwrap(), vec![7, 7]);

    let data = write(
        dir.path(),
        "d.csv",
        &format!("{}\n{}\n{}\n", csv_header(), row(&[], "0"), row(&[], "1")),
    );
    let out = dir.path().join("out");
    // two rows from one game: fewer than the three games a train/validation/test split needs
    let error = split_csv_by_game(&data, &meta, &out)
        .unwrap_err()
        .to_string();
    assert!(error.contains("at least 3 distinct games"), "{error}");
    let short_meta = write(dir.path(), "short.csv", &format!("{header}\n0,7,0,0\n"));
    let error = split_csv_by_game(&data, &short_meta, &out)
        .unwrap_err()
        .to_string();
    assert!(error.contains("row counts differ"), "{error}");
    let wrong_header = write(dir.path(), "h.csv", "nope\n");
    assert!(split_csv_by_game(&wrong_header, &meta, &out).is_err());
    let bad_meta_header = write(dir.path(), "bh.csv", "nope\n0,7,0,0\n1,7,1,2\n");
    assert!(split_csv_by_game(&data, &bad_meta_header, &out).is_err());
}

#[test]
fn evaluation_helpers_reject_degenerate_inputs_and_summarize_valid_ones() {
    assert_eq!(summarize_classification(&[], &[], 4), None);
    assert_eq!(summarize_classification(&[0], &[4], 4), None);
    assert_eq!(summarize_classification(&[0, 1], &[0], 4), None);
    let summary = summarize_classification(&[0, 1, 2, 3], &[0, 1, 2, 2], 4).unwrap();
    assert!((summary.accuracy - 0.75).abs() < 1e-12);
    assert_eq!(summary.confusion_matrix[3][2], 1);

    let legal = [[true, false, true, false], [false, true, false, true]];
    assert_eq!(valid_action_prediction_rate(&[0, 0], &legal), Some(0.5));
    assert_eq!(valid_action_prediction_rate(&[0], &legal), None);
    assert_eq!(valid_action_prediction_rate(&[0, 4], &legal), None);
    assert_eq!(valid_action_prediction_rate(&[], &[]), None);

    let low = [1_u64, 2, 3, 4, 5, 6, 7, 8];
    let high = [20_u64, 21, 22, 23, 24, 25, 26, 27];
    let (lo, hi) = bootstrap_mean_difference_ci(&high, &low, 5, 500).unwrap();
    assert!(lo > 0.0 && hi > lo, "{lo} {hi}");
    assert_eq!(bootstrap_mean_difference_ci(&[], &low, 5, 10), None);
    assert_eq!(bootstrap_mean_difference_ci(&low, &high, 5, 0), None);
    assert_eq!(cohens_d(&[1], &low), None);
    assert!(cohens_d(&high, &low).unwrap() > 1.0);
    assert!(mann_whitney_u_pvalue(&low, &high).unwrap() < 0.01);
    assert_eq!(mann_whitney_u_pvalue(&[], &high), None);
}

#[test]
fn search_config_files_are_validated_on_read() {
    let dir = tempfile::tempdir().unwrap();
    let valid = r#"{"schema_version":1,"n_trials":3,"sampler":"tpe","n_estimators":{"low":5,"high":9},"max_depth":{"low":2,"high":4}}"#;
    let path = write(dir.path(), "ok.json", valid);
    assert_eq!(HyperOptSearchConfig::read(&path).unwrap().n_trials, 3);
    let unknown_field = valid.replace("\"n_trials\":3", "\"n_trials\":3,\"extra\":1");
    assert!(HyperOptSearchConfig::read(&write(dir.path(), "u.json", &unknown_field)).is_err());
    let zero_trials = valid.replace("\"n_trials\":3", "\"n_trials\":0");
    assert!(HyperOptSearchConfig::read(&write(dir.path(), "z.json", &zero_trials)).is_err());
    assert!(HyperOptSearchConfig::read(&write(dir.path(), "bad.json", "{")).is_err());
    assert!(HyperOptSearchConfig::read(&dir.path().join("none.json")).is_err());
}
