//! Feature-ablation runner (plans/08-Research-Report/02-Methodology/04-ablation-study.md).
//!
//! Protocol: every configuration removes a fixed set of canonical state columns, retrains the
//! same AutoML model on the same development games with the same seed and hyperparameters,
//! predicts the same reserved chronological held-out games, and plays the same evaluation
//! game seeds with the masked policy. The inferential unit is the evaluation game seed (paired
//! against the full-feature configuration). One fitted model per configuration is trained, so
//! the intervals are conditional on that fit and do not include training-seed variability.

use crate::{
    data_pipeline::{self, FEATURE_NAMES},
    evaluation, policy, seeds, state, training,
};
use anyhow::{ensure, Context, Result};
use polars::prelude::{DataFrame, DataType, IdxCa, IdxSize};
use sha2::Digest;
use std::{
    collections::BTreeSet,
    io::Write,
    path::{Path, PathBuf},
    time::Instant,
};

/// Declared before any run: a degradation is called practically relevant only when the
/// Holm-adjusted paired sign test rejects at 0.05 AND the mean score falls by at least this
/// fraction of the full-feature mean. A pilot-stage convention, not an approved research threshold.
pub const PRACTICAL_RELATIVE_THRESHOLD: f64 = 0.10;
pub const FAMILY_ALPHA: f64 = 0.05;
const BOOTSTRAP_REPLICATES: usize = 5_000;
const MAX_MOVES: u64 = 1_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AblationSpec {
    pub name: String,
    /// Canonical state indices removed (0..=15 cells, 16 score).
    pub removed: Vec<usize>,
}

/// Full-feature control plus the two canonical groups; optionally 16 exploratory single-cell removals.
pub fn canonical_specs(per_cell: bool) -> Vec<AblationSpec> {
    let mut specs = vec![
        AblationSpec {
            name: "full".into(),
            removed: vec![],
        },
        AblationSpec {
            name: "remove_board".into(),
            removed: (0..state::SCORE_FEATURE_INDEX).collect(),
        },
        AblationSpec {
            name: "remove_score".into(),
            removed: vec![state::SCORE_FEATURE_INDEX],
        },
    ];
    if per_cell {
        specs.extend((0..state::SCORE_FEATURE_INDEX).map(|cell| AblationSpec {
            name: format!("remove_cell_{cell:02}"),
            removed: vec![cell],
        }));
    }
    specs
}

/// Canonical indices that remain after removal, in the original column order.
pub fn kept_features(removed: &[usize]) -> Result<Vec<usize>> {
    ensure!(
        removed.iter().all(|&i| i < state::STATE_FEATURES),
        "removed feature index outside 0..{}",
        state::STATE_FEATURES
    );
    let kept: Vec<usize> = (0..state::STATE_FEATURES)
        .filter(|i| !removed.contains(i))
        .collect();
    ensure!(
        !kept.is_empty(),
        "an ablation must keep at least one feature"
    );
    Ok(kept)
}

/// Keep only the retained feature columns plus the action label.
pub fn drop_features(data: &DataFrame, removed: &[usize]) -> Result<DataFrame> {
    let mut columns: Vec<&str> = kept_features(removed)?
        .into_iter()
        .map(|i| FEATURE_NAMES[i])
        .collect();
    columns.push("action");
    Ok(data.select(columns)?)
}

pub struct AblationArgs {
    pub data: PathBuf,
    pub metadata: PathBuf,
    pub output_dir: PathBuf,
    pub model: String,
    pub seed: u64,
    pub development_fraction: f64,
    pub n_estimators: usize,
    pub max_depth: usize,
    pub eval_games: usize,
    pub eval_first_seed: u64,
    pub per_cell: bool,
    pub max_wall_seconds: Option<u64>,
    /// Free-text corpus identity recorded in the manifest, e.g. "pilot-50-game" or "corpus-20k".
    pub corpus_label: String,
    pub dry_run: bool,
}

fn sha256(path: &Path) -> Result<String> {
    Ok(format!("{:x}", sha2::Sha256::digest(std::fs::read(path)?)))
}

fn model_type(name: &str) -> Result<automl::training::ModelType> {
    use automl::training::ModelType::*;
    Ok(match name.to_ascii_lowercase().as_str() {
        "random_forest" => RandomForest,
        "extra_trees" => ExtraTrees,
        "adaboost" => AdaBoost,
        "knn" => KNN,
        "naive_bayes" => NaiveBayes,
        other => anyhow::bail!("unsupported four-class model {other}"),
    })
}

fn take_rows(data: &DataFrame, rows: &[usize]) -> Result<DataFrame> {
    let indices: Vec<IdxSize> = rows
        .iter()
        .map(|&i| IdxSize::try_from(i).context("row index exceeds Polars capacity"))
        .collect::<Result<_>>()?;
    Ok(data.take(&IdxCa::from_vec("idx".into(), indices))?)
}

/// Declared budget, written to the manifest before any model is fit.
fn declared_budget(args: &AblationArgs, n_configs: usize) -> serde_json::Value {
    serde_json::json!({
        "configurations": n_configs,
        "model_fits": n_configs,
        "policy_games_per_configuration": args.eval_games,
        "policy_games_total": n_configs * args.eval_games,
        "max_moves_per_game": MAX_MOVES,
        "wall_clock_cap_seconds": args.max_wall_seconds,
        "cap_semantics": "checked before starting each configuration; a started configuration always completes. The run is marked incomplete if configurations remain.",
        "estimate_rule": "scale a pilot run's measured fit_seconds by target_rows/pilot_rows (assumes roughly linear tree-fit cost) and its measured eval_seconds by target games/pilot games; --dry-run only echoes this declaration",
    })
}

pub fn run(args: &AblationArgs) -> Result<()> {
    ensure!(
        args.eval_games > 0,
        "--eval-games must be greater than zero"
    );
    ensure!(
        (0.5..1.0).contains(&args.development_fraction),
        "--development-fraction must be >= 0.5 and < 1.0"
    );
    let specs = canonical_specs(args.per_cell);
    let budget = declared_budget(args, specs.len());
    if args.dry_run {
        println!("{}", serde_json::to_string_pretty(&budget)?);
        return Ok(());
    }
    let model = model_type(&args.model)?;
    let data = automl::cli::load_data(&args.data).context("read training CSV")?;
    data_pipeline::validate_csv(&args.data)
        .context("training CSV must satisfy the canonical schema")?;
    let groups = data_pipeline::read_game_ids_csv(&args.metadata).context("read game metadata")?;
    ensure!(
        groups.len() == data.height(),
        "training data and metadata row counts differ"
    );
    let games: Vec<i64> = groups
        .iter()
        .copied()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    ensure!(
        games.len() >= 4,
        "ablation needs at least four distinct games"
    );
    let split = ((games.len() as f64 * args.development_fraction).floor() as usize)
        .clamp(2, games.len() - 1);
    let development: BTreeSet<i64> = games[..split].iter().copied().collect();
    let dev_rows: Vec<usize> = (0..groups.len())
        .filter(|&i| development.contains(&groups[i]))
        .collect();
    let test_rows: Vec<usize> = (0..groups.len())
        .filter(|&i| !development.contains(&groups[i]))
        .collect();
    let train = take_rows(&data, &dev_rows)?;
    let test = take_rows(&data, &test_rows)?;
    let actual: Vec<usize> = test
        .column("action")?
        .cast(&DataType::Float64)?
        .f64()?
        .into_no_null_iter()
        .map(|a| a as usize)
        .collect();

    std::fs::create_dir_all(args.output_dir.join("scores"))?;
    std::fs::create_dir_all(args.output_dir.join("models"))?;
    let seeds_m = seeds::SeedManager::new(args.seed);
    let started = Instant::now();
    let mut rows = Vec::new();
    let mut per_config_scores: Vec<(String, Vec<u64>)> = Vec::new();
    let mut completed = 0;
    for spec in &specs {
        if let Some(cap) = args.max_wall_seconds {
            if started.elapsed().as_secs() >= cap {
                break;
            }
        }
        let kept = kept_features(&spec.removed)?;
        let fit_started = Instant::now();
        let config = training::policy_training_config(
            model.clone(),
            seeds_m.training_seed(),
            args.n_estimators,
            args.max_depth,
        );
        let mut engine = automl::training::TrainEngine::new(config);
        engine.fit(&drop_features(&train, &spec.removed)?)?;
        let predicted: Vec<usize> = engine
            .predict(&drop_features(&test, &spec.removed)?)?
            .iter()
            .map(|&a| a as usize)
            .collect();
        let fit_seconds = fit_started.elapsed().as_secs_f64();
        let classification = evaluation::summarize_classification(&actual, &predicted, 4)
            .context("held-out labels or predictions outside the four actions")?;
        let model_path = args
            .output_dir
            .join("models")
            .join(format!("{}.json", spec.name));
        engine.save(model_path.to_str().context("non-UTF-8 model path")?)?;

        let eval_started = Instant::now();
        let policy = policy::ModelPolicy::load_with_features(
            model_path.to_str().context("non-UTF-8 model path")?,
            &kept,
        )?;
        let score_path = args
            .output_dir
            .join("scores")
            .join(format!("{}.csv", spec.name));
        let mut file = std::fs::File::create(&score_path)?;
        writeln!(file, "game_id,seed,score,max_tile,move_count")?;
        let mut scores = Vec::with_capacity(args.eval_games);
        for game in 0..args.eval_games {
            let seed = args.eval_first_seed + game as u64;
            let result = policy::simulate_model_game(seed, &policy, MAX_MOVES)
                .map_err(|e| anyhow::anyhow!("{} game seed {seed}: {e}", spec.name))?;
            writeln!(
                file,
                "{game},{seed},{},{},{}",
                result.final_score, result.max_tile, result.move_count
            )?;
            scores.push(result.final_score);
        }
        file.flush()?;
        let summary = evaluation::summarize_scores(&scores, seeds_m.score_summary_seed(), 2_000)
            .context("score summary")?;
        rows.push(serde_json::json!({
            "name": spec.name, "removed_features": spec.removed, "n_features": kept.len(),
            "train_rows": train.height(), "heldout_rows": test.height(),
            "heldout_accuracy": classification.accuracy, "heldout_macro_f1": classification.macro_f1,
            "mean_score": summary.mean, "score_sd": summary.sample_std_dev, "median_score": summary.median,
            "mean_ci95": [summary.mean_ci_95.0, summary.mean_ci_95.1],
            "games": scores.len(), "fit_seconds": fit_seconds,
            "eval_seconds": eval_started.elapsed().as_secs_f64(),
            "model": model_path, "scores_csv": score_path,
        }));
        per_config_scores.push((spec.name.clone(), scores));
        completed += 1;
        println!(
            "{}: n_features={} heldout_acc={:.4} mean_score={:.1}",
            spec.name,
            kept.len(),
            classification.accuracy,
            summary.mean
        );
    }

    // Paired comparisons against the full-feature control, Holm over the whole ablation family.
    let mut comparisons = Vec::new();
    if let Some((_, full)) = per_config_scores.iter().find(|(name, _)| name == "full") {
        let others: Vec<&(String, Vec<u64>)> = per_config_scores
            .iter()
            .filter(|(n, _)| n != "full")
            .collect();
        let p_values: Vec<f64> = others
            .iter()
            .map(|(_, s)| evaluation::paired_sign_test_pvalue(s, full).unwrap_or(1.0))
            .collect();
        let adjusted = evaluation::holm_adjust(&p_values);
        let full_mean = full.iter().map(|&x| x as f64).sum::<f64>() / full.len() as f64;
        for (index, (name, scores)) in others.iter().enumerate() {
            let mean = scores.iter().map(|&x| x as f64).sum::<f64>() / scores.len() as f64;
            let ci = evaluation::paired_bootstrap_mean_difference_ci(
                scores,
                full,
                seeds_m.comparison_seed(index),
                BOOTSTRAP_REPLICATES,
            );
            let relative = (mean - full_mean) / full_mean;
            let practically_worse =
                adjusted[index] < FAMILY_ALPHA && relative <= -PRACTICAL_RELATIVE_THRESHOLD;
            comparisons.push(serde_json::json!({
                "ablation": name, "versus": "full", "mean_difference": mean - full_mean,
                "relative_difference": relative, "paired_bootstrap_ci95": ci.map(|(a, b)| [a, b]),
                "paired_cohens_dz": evaluation::paired_cohens_dz(scores, full),
                "sign_test_p": p_values[index], "holm_p": adjusted[index],
                "practically_relevant_degradation": practically_worse,
            }));
        }
    }

    let incomplete = completed < specs.len();
    let manifest = serde_json::json!({
        "manifest_schema": "game2048-ml.ablation-run", "manifest_schema_version": 1,
        "status": if incomplete { "incomplete_budget_exhausted" } else { "complete_for_this_corpus" },
        "corpus_label": args.corpus_label,
        "interpretation": "exploratory feature-removal diagnostic; one fitted model per configuration; intervals are conditional on that fit",
        "training_data": args.data, "training_data_sha256": sha256(&args.data)?,
        "metadata": args.metadata, "metadata_sha256": sha256(&args.metadata)?,
        "development_games": split, "heldout_games": games.len() - split,
        "model": args.model, "n_estimators": args.n_estimators, "max_depth": args.max_depth,
        "global_seed": args.seed, "training_seed": seeds_m.training_seed(),
        "evaluation_seed_range": [args.eval_first_seed, args.eval_first_seed + args.eval_games as u64 - 1],
        "spawn_probability_for_four": 0.1,
        "declared_budget": declared_budget(args, specs.len()),
        "measured": {"wall_seconds": started.elapsed().as_secs_f64(), "configurations_completed": completed},
        "protocol": {
            "inferential_unit": "evaluation game seed, paired with the full-feature configuration",
            "test": "exact two-sided paired sign test (ties ignored), Holm across all ablations vs full",
            "interval": "paired percentile bootstrap, 5000 replicates",
            "practical_relative_threshold": PRACTICAL_RELATIVE_THRESHOLD, "family_alpha": FAMILY_ALPHA,
            "controls": "same development games, hyperparameters, seed, evaluation seeds for every configuration",
        },
        "configurations": rows, "comparisons": comparisons,
        "source_revision": std::process::Command::new("git").args(["-C", env!("CARGO_MANIFEST_DIR"), "rev-parse", "HEAD"]).output().ok()
            .filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned()),
        "automl_commit": std::process::Command::new("git").args(["-C", concat!(env!("CARGO_MANIFEST_DIR"), "/automl"), "rev-parse", "HEAD"]).output().ok()
            .filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned()),
    });
    std::fs::write(
        args.output_dir.join("ablation-manifest.json"),
        serde_json::to_vec_pretty(&manifest)?,
    )?;
    let mut csv = std::fs::File::create(args.output_dir.join("ablation-results.csv"))?;
    writeln!(csv, "name,n_features,heldout_accuracy,heldout_macro_f1,mean_score,score_sd,games,fit_seconds,eval_seconds")?;
    for r in &rows {
        writeln!(
            csv,
            "{},{},{:.6},{:.6},{:.3},{:.3},{},{:.3},{:.3}",
            r["name"].as_str().unwrap_or(""),
            r["n_features"],
            r["heldout_accuracy"].as_f64().unwrap_or(f64::NAN),
            r["heldout_macro_f1"].as_f64().unwrap_or(f64::NAN),
            r["mean_score"].as_f64().unwrap_or(f64::NAN),
            r["score_sd"].as_f64().unwrap_or(f64::NAN),
            r["games"],
            r["fit_seconds"].as_f64().unwrap_or(f64::NAN),
            r["eval_seconds"].as_f64().unwrap_or(f64::NAN)
        )?;
    }
    let mut cmp = std::fs::File::create(args.output_dir.join("ablation-comparisons.csv"))?;
    writeln!(cmp, "ablation,mean_difference,relative_difference,ci95_low,ci95_high,paired_dz,sign_test_p,holm_p,practically_relevant_degradation")?;
    for c in &comparisons {
        let ci = &c["paired_bootstrap_ci95"];
        writeln!(
            cmp,
            "{},{:.3},{:.4},{},{},{},{:.6},{:.6},{}",
            c["ablation"].as_str().unwrap_or(""),
            c["mean_difference"].as_f64().unwrap_or(f64::NAN),
            c["relative_difference"].as_f64().unwrap_or(f64::NAN),
            ci[0],
            ci[1],
            c["paired_cohens_dz"],
            c["sign_test_p"].as_f64().unwrap_or(f64::NAN),
            c["holm_p"].as_f64().unwrap_or(f64::NAN),
            c["practically_relevant_degradation"]
        )?;
    }
    println!(
        "status={} manifest={}",
        manifest["status"].as_str().unwrap_or(""),
        args.output_dir.join("ablation-manifest.json").display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_specs_map_to_the_17_value_state() {
        let specs = canonical_specs(true);
        assert_eq!(specs.len(), 3 + 16);
        assert_eq!(specs[1].removed, (0..16).collect::<Vec<_>>());
        assert_eq!(specs[2].removed, vec![16]);
        assert_eq!(kept_features(&specs[1].removed).unwrap(), vec![16]);
        assert_eq!(kept_features(&specs[2].removed).unwrap().len(), 16);
        assert_eq!(kept_features(&[]).unwrap().len(), 17);
        assert!(kept_features(&(0..17).collect::<Vec<_>>()).is_err());
        assert!(kept_features(&[17]).is_err());
    }

    #[test]
    fn dropping_features_keeps_the_label_and_column_order() {
        let mut columns: Vec<polars::prelude::Column> = FEATURE_NAMES
            .iter()
            .enumerate()
            .map(|(i, name)| polars::prelude::Column::new((*name).into(), [i as f64, i as f64]))
            .collect();
        columns.push(polars::prelude::Column::new("action".into(), [0.0, 1.0]));
        let frame = DataFrame::new(columns).unwrap();
        let reduced = drop_features(&frame, &[2, 16]).unwrap();
        let names: Vec<String> = reduced
            .get_column_names()
            .iter()
            .map(|n| n.to_string())
            .collect();
        assert_eq!(names.len(), 16);
        assert!(
            !names.contains(&"grid_2".to_string())
                && !names.contains(&"score_normalized".to_string())
        );
        assert_eq!(names.last().unwrap(), "action");
        assert_eq!(names[2], "grid_3");
    }
}
