//! Dedicated end-to-end integration target (plan 09-Quality/01-Testing/02-integration-testing.md).
//!
//! Drives the real CLI binary through the full research pipeline on a tiny corpus:
//! game simulation -> rollout collection -> validation -> game-level split ->
//! AutoML training -> policy evaluation -> baseline comparison/report. Sizes are
//! deliberately tiny: this checks wiring and artifact contracts, not policy quality.

use serde_json::Value;
use std::path::Path;
use std::process::{Command, Output};

fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_game2048-ml"))
        .args(args)
        .output()
        .expect("CLI binary must start")
}

fn ok(args: &[&str]) -> String {
    let output = cli(args);
    assert!(
        output.status.success(),
        "{args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn failure(args: &[&str]) -> String {
    let output = cli(args);
    assert!(!output.status.success(), "{args:?} unexpectedly succeeded");
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn s(path: &Path) -> &str {
    path.to_str().unwrap()
}

fn json(path: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

fn lines(path: &Path) -> Vec<String> {
    std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect()
}

#[test]
fn game_to_collect_to_split_to_train_to_policy_evaluation() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();

    // Level 1: game engine through the CLI is deterministic for a fixed seed.
    let first = ok(&["game-engine", "simulate", "--seed", "7", "--n-games", "3"]);
    assert_eq!(
        first,
        ok(&["game-engine", "simulate", "--seed", "7", "--n-games", "3"])
    );
    assert_eq!(first.lines().count(), 3);

    // Level 2: collect a tiny corpus (12 games, 2 rollouts per action), validate, split.
    let raw = root.join("raw/training.csv");
    let collected = ok(&[
        "data-collector",
        "collect",
        "--n-games",
        "12",
        "--seed",
        "100",
        "--rollouts",
        "2",
        "--threads",
        "1",
        "--checkpoint-every",
        "5",
        "--output",
        s(&raw),
    ]);
    assert!(collected.contains("validated"), "{collected}");
    let manifest = json(&raw.with_extension("manifest.json"));
    assert_eq!(manifest["games"], 12);
    assert_eq!(manifest["dataset_schema"], "2048-action-policy-v2");
    let rows = manifest["training_rows"].as_u64().unwrap() as usize;
    assert_eq!(lines(&raw).len(), rows + 1);
    assert_eq!(lines(&raw.with_extension("metadata.csv")).len(), rows + 1);
    assert!(ok(&["data-collector", "validate", "--input", s(&raw)]).contains("valid"));
    assert!(ok(&["data-collector", "preprocess", "--input", s(&raw)]).contains("validated"));

    let splits = root.join("splits");
    let split_out = ok(&[
        "data-collector",
        "split",
        "--input",
        s(&raw),
        "--metadata",
        s(&raw.with_extension("metadata.csv")),
        "--output-dir",
        s(&splits),
    ]);
    for name in ["train", "validation", "test"] {
        assert!(split_out.contains(&format!("{name}: ")), "{split_out}");
    }
    let games_in = |name: &str| -> std::collections::BTreeSet<String> {
        lines(&splits.join(format!("{name}.metadata.csv")))
            .iter()
            .skip(1)
            .map(|line| line.split(',').nth(1).unwrap().to_owned())
            .collect()
    };
    let (train_games, val_games, test_games) =
        (games_in("train"), games_in("validation"), games_in("test"));
    assert!(
        train_games.is_disjoint(&val_games)
            && train_games.is_disjoint(&test_games)
            && val_games.is_disjoint(&test_games)
    );
    assert_eq!(train_games.len() + val_games.len() + test_games.len(), 12);

    // Level 3: train through AutoML (grouped CV + chronological holdout), then evaluate as a policy.
    let model = root.join("models/policy.json");
    let trained = ok(&[
        "train",
        "--data",
        s(&splits.join("train.csv")),
        "--metadata",
        s(&splits.join("train.metadata.csv")),
        "--cv-folds",
        "2",
        "--model",
        "random_forest",
        "--seed",
        "11",
        "--output",
        s(&model),
    ]);
    assert!(trained.contains("grouped_cv_accuracy="), "{trained}");
    assert!(model.exists());
    let train_manifest = json(&model.with_extension("manifest.json"));
    assert_eq!(train_manifest["state_feature_count"], 17);
    assert_eq!(train_manifest["cv_folds"], 2);
    assert_eq!(
        train_manifest["grouped_cv_evaluation"]["strategy"],
        "GroupKFold"
    );
    let holdout = lines(&model.with_extension("holdout-predictions.csv"));
    assert!(holdout.len() > 1);
    for row in holdout.iter().skip(1) {
        let fields: Vec<&str> = row.split(',').collect();
        assert!(fields[2].parse::<u8>().unwrap() < 4 && fields[3].parse::<u8>().unwrap() < 4);
    }
    let train_ids: std::collections::BTreeSet<_> = lines(&splits.join("train.metadata.csv"))
        .iter()
        .skip(1)
        .map(|l| l.split(',').nth(1).unwrap().to_owned())
        .collect();
    let reserved: Vec<String> = train_manifest["held_out_evaluation"]["game_ids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.to_string())
        .collect();
    assert!(!reserved.is_empty() && reserved.iter().all(|id| train_ids.contains(id)));

    // Level 4: model policy vs. random baseline on the same seeds, compared and summarized.
    let model_scores = root.join("results/model.csv");
    let random_scores = root.join("results/random.csv");
    let model_run = ok(&[
        "benchmark",
        "run",
        "--model",
        s(&model),
        "--n-games",
        "3",
        "--seed",
        "500",
        "--output",
        s(&model_scores),
    ]);
    assert!(model_run.contains("games=3"), "{model_run}");
    ok(&[
        "benchmark",
        "baseline",
        "--agent",
        "random",
        "--n-games",
        "3",
        "--seed",
        "500",
        "--output",
        s(&random_scores),
    ]);
    for path in [&model_scores, &random_scores] {
        let rows = lines(path);
        assert_eq!(rows.len(), 4);
        assert!(rows[0].starts_with("game_id,seed,score,max_tile,move_count,game_over"));
        assert!(path.with_extension("manifest.json").exists());
    }
    let comparison = root.join("results/comparison.csv");
    let report = root.join("results/report.csv");
    ok(&[
        "benchmark",
        "compare",
        s(&model_scores),
        s(&random_scores),
        "--output",
        s(&comparison),
    ]);
    ok(&[
        "benchmark",
        "report",
        s(&model_scores),
        s(&random_scores),
        "--output",
        s(&report),
    ]);
    assert_eq!(lines(&comparison).len(), 2);
    assert!(lines(&comparison)[1].contains("paired_exact_sign_test"));
    assert_eq!(lines(&report).len(), 3);

    // Resource checks on the saved artifact and heuristic baseline.
    let memory = ok(&["framework-model-memory", "--model-path", s(&model)]);
    assert!(memory.contains("model_file_bytes"));
    ok(&[
        "benchmark",
        "baseline",
        "--agent",
        "heuristic",
        "--n-games",
        "1",
        "--seed",
        "500",
        "--output",
        s(&root.join("results/heuristic.csv")),
    ]);
}

#[test]
fn collection_resume_and_hyperopt_paths_are_wired() {
    let dir = tempfile::tempdir().unwrap();
    let raw = dir.path().join("c.csv");
    let args = [
        "data-collector",
        "collect",
        "--n-games",
        "6",
        "--seed",
        "3",
        "--rollouts",
        "1",
        "--threads",
        "1",
        "--checkpoint-every",
        "2",
        "--output",
        s(&raw),
    ];
    ok(&args);
    // A finished checkpoint directory cannot be overwritten silently, but can be resumed idempotently.
    assert!(!cli(&args).status.success());
    let before = std::fs::read(&raw).unwrap();
    let mut resumed = args.to_vec();
    resumed.push("--resume");
    ok(&resumed);
    assert_eq!(before, std::fs::read(&raw).unwrap());

    let model = dir.path().join("tuned.json");
    let out = ok(&[
        "train",
        "--data",
        s(&raw),
        "--metadata",
        s(&raw.with_extension("metadata.csv")),
        "--cv-folds",
        "2",
        "--tune-trials",
        "2",
        "--model",
        "extra_trees",
        "--output",
        s(&model),
    ]);
    assert!(out.contains("hyperopt_best_grouped_cv_accuracy="), "{out}");
    assert!(model.with_extension("study.json").exists());
}

#[test]
fn invalid_requests_fail_with_diagnostics_instead_of_producing_artifacts() {
    let dir = tempfile::tempdir().unwrap();
    let p = |name: &str| dir.path().join(name);
    assert!(failure(&["game-engine", "simulate", "--n-games", "0"]).contains("greater than zero"));
    assert!(failure(&[
        "benchmark",
        "baseline",
        "--agent",
        "oracle",
        "--output",
        s(&p("x.csv"))
    ])
    .contains("random or heuristic"));
    assert!(failure(&[
        "benchmark",
        "baseline",
        "--n-games",
        "0",
        "--output",
        s(&p("x.csv"))
    ])
    .contains("greater than zero"));
    assert!(failure(&[
        "data-collector",
        "collect",
        "--rollouts",
        "0",
        "--output",
        s(&p("y.csv"))
    ])
    .contains("greater than zero"));
    assert!(failure(&[
        "data-collector",
        "collect",
        "--rollouts",
        "251",
        "--output",
        s(&p("z.csv"))
    ])
    .contains("must not exceed 250"));
    assert!(failure(&[
        "data-collector",
        "validate",
        "--input",
        s(&p("missing.csv"))
    ])
    .contains("invalid dataset"));
    std::fs::write(p("bad.csv"), "not,a,dataset\n1,2,3\n").unwrap();
    assert!(failure(&[
        "train",
        "--data",
        s(&p("bad.csv")),
        "--output",
        s(&p("m.json"))
    ])
    .contains("canonical"));
    assert!(!p("m.json").exists());
}

#[test]
fn training_requires_enough_distinct_games_for_cv_plus_a_holdout() {
    let dir = tempfile::tempdir().unwrap();
    let raw = dir.path().join("c.csv");
    ok(&[
        "data-collector",
        "collect",
        "--n-games",
        "3",
        "--seed",
        "9",
        "--rollouts",
        "1",
        "--output",
        s(&raw),
    ]);
    let meta = raw.with_extension("metadata.csv");
    // 3 games with 2 folds is the boundary: it must be rejected cleanly, never panic.
    let stderr = failure(&[
        "train",
        "--data",
        s(&raw),
        "--metadata",
        s(&meta),
        "--cv-folds",
        "2",
        "--output",
        s(&dir.path().join("m.json")),
    ]);
    assert!(stderr.contains("distinct games"), "{stderr}");
    assert!(!stderr.contains("panicked"), "{stderr}");
    let stderr = failure(&[
        "train",
        "--data",
        s(&raw),
        "--cv-folds",
        "2",
        "--output",
        s(&dir.path().join("m.json")),
    ]);
    assert!(stderr.contains("--metadata is required"), "{stderr}");
}

#[test]
fn provenance_revisions_do_not_depend_on_the_working_directory() {
    let revision = |dir: &str| {
        let out = Command::new("git")
            .args(["-C", dir, "rev-parse", "HEAD"])
            .output()
            .expect("git must be available");
        assert!(out.status.success());
        String::from_utf8_lossy(&out.stdout).trim().to_owned()
    };
    let root = env!("CARGO_MANIFEST_DIR");
    let elsewhere = tempfile::tempdir().unwrap();
    let output = elsewhere.path().join("p.csv");
    let run = Command::new(env!("CARGO_BIN_EXE_game2048-ml"))
        .current_dir(elsewhere.path())
        .args([
            "data-collector",
            "collect",
            "--n-games",
            "1",
            "--rollouts",
            "1",
            "--output",
            s(&output),
        ])
        .output()
        .unwrap();
    assert!(run.status.success());
    let manifest = json(&output.with_extension("manifest.json"));
    assert_eq!(manifest["source_revision"], revision(root));
    assert_eq!(
        manifest["automl_commit"],
        revision(&format!("{root}/automl"))
    );
}

#[test]
fn ablation_runner_writes_declared_budget_paired_comparisons_and_manifest() {
    let dir = tempfile::tempdir().unwrap();
    let raw = dir.path().join("c.csv");
    ok(&[
        "data-collector",
        "collect",
        "--n-games",
        "8",
        "--seed",
        "21",
        "--rollouts",
        "1",
        "--output",
        s(&raw),
    ]);
    let meta = raw.with_extension("metadata.csv");
    let out = dir.path().join("ablation");
    let common = [
        "ablation",
        "--data",
        s(&raw),
        "--metadata",
        s(&meta),
        "--output-dir",
        s(&out),
        "--n-estimators",
        "10",
        "--max-depth",
        "4",
        "--eval-games",
        "4",
        "--corpus-label",
        "unit-tiny",
    ];
    let mut dry = common.to_vec();
    dry.push("--dry-run");
    let budget: Value = serde_json::from_str(&ok(&dry)).unwrap();
    assert_eq!(budget["configurations"], 3);
    assert_eq!(budget["policy_games_total"], 12);
    assert!(!out.exists(), "dry run must not create artifacts");

    ok(&common);
    let manifest = json(&out.join("ablation-manifest.json"));
    assert_eq!(manifest["status"], "complete_for_this_corpus");
    assert_eq!(manifest["corpus_label"], "unit-tiny");
    assert_eq!(manifest["declared_budget"]["policy_games_total"], 12);
    let names: Vec<&str> = manifest["configurations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["full", "remove_board", "remove_score"]);
    assert_eq!(manifest["configurations"][1]["n_features"], 1);
    assert_eq!(manifest["comparisons"].as_array().unwrap().len(), 2);
    for config in manifest["configurations"].as_array().unwrap() {
        let scores = lines(&out.join(format!("scores/{}.csv", config["name"].as_str().unwrap())));
        assert_eq!(scores.len(), 5);
    }
    assert_eq!(lines(&out.join("ablation-comparisons.csv")).len(), 3);

    // The wall-clock cap is checked before each configuration, so a zero cap runs nothing and is reported.
    let capped = dir.path().join("capped");
    let mut cap = common.to_vec();
    cap[6] = s(&capped);
    cap.extend(["--max-wall-seconds", "0"]);
    ok(&cap);
    assert_eq!(
        json(&capped.join("ablation-manifest.json"))["status"],
        "incomplete_budget_exhausted"
    );
    assert!(failure(&[
        "ablation",
        "--data",
        s(&raw),
        "--metadata",
        s(&meta),
        "--eval-games",
        "0"
    ])
    .contains("greater than zero"));
}
