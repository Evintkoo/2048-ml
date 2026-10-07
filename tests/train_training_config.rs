//! `train --training-config` wiring: YAML defaults, early-stopping rejection, and fold-level pruning.

use std::{fs, path::Path, process::Command};

const FIXTURE: &str = "reports/configuration_smokes/2026-09-27";

fn train(config: &Path, output: &Path) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_game2048-ml"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["train", "--data"])
        .arg(format!("{FIXTURE}/synthetic-training.csv"))
        .arg("--metadata")
        .arg(format!("{FIXTURE}/synthetic-metadata.csv"))
        .arg("--training-config")
        .arg(config)
        .arg("--output")
        .arg(output)
        .output()
        .expect("run 2048-ml train")
}

#[test]
fn yaml_requesting_early_stopping_is_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("c.yaml");
    fs::write(
        &config,
        "schema_version: 1\nvalidation: {early_stopping: true}\n",
    )
    .unwrap();
    let result = train(&config, &dir.path().join("m.json"));
    assert_eq!(result.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&result.stderr).contains("early_stopping"));
}

#[test]
fn yaml_drives_tuning_and_fold_level_pruning() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("c.yaml");
    fs::write(
        &config,
        "schema_version: 1\nseed: 90628\n\
         training: {model: random_forest}\n\
         validation: {cv_folds: 4, development_fraction: 0.8, early_stopping: false}\n\
         optimizer:\n  enabled: true\n  n_trials: 8\n  pruner: {kind: median, n_startup_trials: 2}\n",
    )
    .unwrap();
    let model = dir.path().join("m.json");
    let result = train(&config, &model);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let study: serde_json::Value =
        serde_json::from_slice(&fs::read(dir.path().join("m.study.json")).unwrap()).unwrap();
    let trials = study["trials"].as_array().unwrap();
    assert_eq!(trials.len(), 8);
    for trial in trials {
        let steps = trial["intermediate_values"].as_array().unwrap().len();
        assert!((1..=4).contains(&steps));
        if !trial["pruned"].as_bool().unwrap() {
            assert_eq!(steps, 4, "an unpruned trial completes every fold");
        }
    }
    let manifest: serde_json::Value =
        serde_json::from_slice(&fs::read(dir.path().join("m.manifest.json")).unwrap()).unwrap();
    assert_eq!(
        manifest["hyperparameter_optimization"]["pruner"]["enabled"],
        true
    );
    assert_eq!(
        manifest["training_configuration"]["early_stopping_enabled"],
        false
    );
    assert_eq!(manifest["training_configuration"]["cv_folds"], 4);
    assert_eq!(manifest["global_seed"], 90628);
    assert!(manifest["training_config_sha256"].is_string());
}
