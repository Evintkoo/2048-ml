#![recursion_limit = "512"]

use clap::{Parser, Subcommand};
use game2048_ml::{
    ablation, cleaning, collection, data_pipeline, evaluation, framework_validation, game_engine,
    hyperopt_config, parquet_io, policy, registry, seeds, state, training, training_config,
};

#[derive(Debug, Parser)]
#[command(
    name = "2048-ml",
    version,
    about = "2048 supervised policy learning research tools"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Simulate headless 2048 games.
    GameEngine {
        #[command(subcommand)]
        command: GameEngineCommand,
    },
    /// Collect and validate supervised policy data.
    DataCollector {
        #[command(subcommand)]
        command: DataCollectorCommand,
    },
    /// Run policy benchmarks and score analysis.
    Benchmark {
        #[command(subcommand)]
        command: BenchmarkCommand,
    },
    /// Run fixed-split framework checks on the acquired standard tabular datasets.
    FrameworkValidate {
        #[arg(long, default_value = "data/framework_validation")]
        data_dir: std::path::PathBuf,
        #[arg(long, default_value = "reports/framework_validation/run-1")]
        output_dir: std::path::PathBuf,
        /// Run one candidate; omit to run all five candidates.
        #[arg(long, value_name = "NAME")]
        model: Option<String>,
        /// Run one dataset; omit to run all three datasets.
        #[arg(long, value_name = "NAME")]
        dataset: Option<String>,
        #[arg(long, default_value_t = 42)]
        seed: u64,
        #[arg(long, default_value_t = 0.2)]
        test_fraction: f64,
        /// Sample process RSS during each fit and report fit-phase incremental peak memory.
        #[arg(long, default_value_t = false)]
        profile_fit_memory: bool,
    },
    /// Load one saved AutoML model JSON and report resident-memory growth from loading it.
    FrameworkModelMemory {
        #[arg(long)]
        model_path: std::path::PathBuf,
    },
    /// Compare AutoML and reference implementations under the same fixed grid-search budget.
    FrameworkSearchValidate {
        #[arg(long, default_value = "data/framework_validation")]
        data_dir: std::path::PathBuf,
        #[arg(
            long,
            default_value = "reports/framework_validation/matched-grid-search"
        )]
        output_dir: std::path::PathBuf,
        /// Run one candidate (random_forest or extra_trees); omit to run both.
        #[arg(long, value_name = "NAME")]
        model: Option<String>,
        /// Run one dataset; omit to run all three datasets.
        #[arg(long, value_name = "NAME")]
        dataset: Option<String>,
        #[arg(long, default_value_t = 42)]
        seed: u64,
        #[arg(long, default_value_t = 0.2)]
        test_fraction: f64,
        #[arg(long, default_value_t = 0.1)]
        validation_fraction: f64,
    },
    /// Run the AutoML optimizer-vs-manual arms (TPE, random, manual default) on a matched-grid protocol's exact splits.
    FrameworkOptimizerArms {
        #[arg(long, default_value = "data/framework_validation")]
        data_dir: std::path::PathBuf,
        /// `matched-search-protocol.json` written by `framework-search-validate`.
        #[arg(long)]
        protocol: std::path::PathBuf,
        #[arg(long)]
        output_dir: std::path::PathBuf,
    },
    /// Run the feature-ablation protocol (full, board-removed, score-removed, optional per-cell) on one corpus.
    Ablation {
        #[arg(long)]
        data: std::path::PathBuf,
        #[arg(long)]
        metadata: std::path::PathBuf,
        #[arg(long, default_value = "reports/ablation/run-1")]
        output_dir: std::path::PathBuf,
        #[arg(long, default_value = "random_forest")]
        model: String,
        #[arg(long, default_value_t = 42)]
        seed: u64,
        #[arg(long, default_value_t = 0.85)]
        development_fraction: f64,
        #[arg(long, default_value_t = 100)]
        n_estimators: usize,
        #[arg(long, default_value_t = 6)]
        max_depth: usize,
        /// Policy games per configuration; every configuration plays the same seeds.
        #[arg(long, default_value_t = 100)]
        eval_games: usize,
        #[arg(long, default_value_t = 104_024)]
        eval_first_seed: u64,
        /// Add the 16 exploratory single-cell removals.
        #[arg(long, default_value_t = false)]
        per_cell: bool,
        #[arg(long)]
        max_wall_seconds: Option<u64>,
        /// Corpus identity recorded in the manifest (e.g. pilot-50-game or corpus-20k).
        #[arg(long, default_value = "unlabeled")]
        corpus_label: String,
        /// Print the declared budget and exit without fitting.
        #[arg(long, default_value_t = false)]
        dry_run: bool,
    },
    /// Train a supervised action classifier through the AutoML framework.
    Train {
        #[arg(long)]
        data: std::path::PathBuf,
        /// Load a versioned YAML training configuration; explicit CLI flags override its values.
        #[arg(long)]
        training_config: Option<std::path::PathBuf>,
        /// Grouped-CV folds (default 5).
        #[arg(long)]
        cv_folds: Option<usize>,
        /// Run HyperOptX trials over RandomForest n_estimators/max_depth before final fitting.
        #[arg(long, conflicts_with = "hyperopt_config")]
        tune_trials: Option<usize>,
        /// Load a versioned JSON HyperOptX search configuration (not a training YAML file).
        #[arg(long, conflicts_with = "tune_trials")]
        hyperopt_config: Option<std::path::PathBuf>,
        /// Legacy override: fraction of games before the held-out test tail. Omit to use the
        /// standalone splitter's 70/15/15 game partition (train + validation develop, its test partition is held out).
        #[arg(long)]
        development_fraction: Option<f64>,
        /// random_forest (default), extra_trees, adaboost, knn, or naive_bayes.
        #[arg(long)]
        model: Option<String>,
        /// Global seed (default 42).
        #[arg(long)]
        seed: Option<u64>,
        /// Load the global seed from a JSON seed file instead of --seed.
        #[arg(long, conflicts_with = "seed")]
        seed_file: Option<std::path::PathBuf>,
        /// Required game-level metadata sidecar (CSV or Parquet). The final chronological 15% is reserved from training.
        #[arg(long)]
        metadata: Option<std::path::PathBuf>,
        #[arg(long, default_value = "models/policy.json")]
        output: std::path::PathBuf,
    },
}

#[derive(Debug, Subcommand)]
enum GameEngineCommand {
    Simulate {
        #[arg(long, default_value_t = 42)]
        seed: u64,
        /// Load the global seed from a JSON seed file instead of --seed.
        #[arg(long, conflicts_with = "seed")]
        seed_file: Option<std::path::PathBuf>,
        #[arg(long, default_value_t = 1)]
        n_games: usize,
    },
}

#[derive(Debug, Subcommand)]
enum DataCollectorCommand {
    Collect {
        #[arg(long, default_value_t = 1)]
        n_games: usize,
        #[arg(long, default_value_t = 42)]
        seed: u64,
        /// Load the global seed from a JSON seed file instead of --seed.
        #[arg(long, conflicts_with = "seed")]
        seed_file: Option<std::path::PathBuf>,
        /// Collect trajectories from this saved AutoML policy instead of uniform random play.
        #[arg(long)]
        policy_model: Option<std::path::PathBuf>,
        /// Probability of replacing a policy move with a uniformly random legal move.
        #[arg(long, default_value_t = 0.1, requires = "policy_model")]
        epsilon: f64,
        /// Also write Parquet copies (`<output>.parquet`, `<output stem>.metadata.parquet`).
        #[arg(long, default_value_t = false)]
        also_parquet: bool,
        #[arg(long, default_value_t = 100)]
        rollouts: usize,
        #[arg(long, default_value_t = 1)]
        threads: usize,
        #[arg(long, default_value_t = 1_000)]
        checkpoint_every: usize,
        #[arg(long, default_value_t = false)]
        resume: bool,
        #[arg(long, default_value = "data/raw/random_play.csv")]
        output: std::path::PathBuf,
    },
    Preprocess {
        #[arg(long)]
        input: std::path::PathBuf,
    },
    /// Validate a training table (CSV or Parquet, by extension).
    Validate {
        #[arg(long)]
        input: std::path::PathBuf,
    },
    /// Convert a table plus sidecar between CSV and Parquet (by extension).
    Convert {
        #[arg(long)]
        input: std::path::PathBuf,
        #[arg(long)]
        metadata: std::path::PathBuf,
        #[arg(long)]
        output: std::path::PathBuf,
        #[arg(long)]
        metadata_output: std::path::PathBuf,
    },
    /// Remove invalid rows and exact duplicate rows, and re-check that each label is a legal move
    /// on the board recovered from the features. Never filters by score.
    Clean {
        #[arg(long)]
        input: std::path::PathBuf,
        #[arg(long)]
        metadata: std::path::PathBuf,
        #[arg(long)]
        output: std::path::PathBuf,
        #[arg(long)]
        metadata_output: std::path::PathBuf,
        /// Skip the board-dependent legality/score-consistency checks.
        #[arg(long, default_value_t = false)]
        skip_legality: bool,
        /// Write the JSON cleaning report here (default: `<output>.cleaning.json`).
        #[arg(long)]
        report: Option<std::path::PathBuf>,
    },
    /// Register a dataset in the immutable content-addressed registry.
    Register {
        #[arg(long)]
        input: std::path::PathBuf,
        #[arg(long)]
        metadata: std::path::PathBuf,
        /// Collection manifest whose hashes and row count must match the files.
        #[arg(long)]
        manifest: Option<std::path::PathBuf>,
        #[arg(long)]
        note: Option<String>,
        #[arg(long, default_value = "data/registry")]
        registry: std::path::PathBuf,
    },
    /// Re-hash and re-validate registered datasets (one `--id`, or all).
    VerifyRegistry {
        #[arg(long)]
        id: Option<String>,
        #[arg(long, default_value = "data/registry")]
        registry: std::path::PathBuf,
        /// Directory that relative file paths in entries resolve against.
        #[arg(long, default_value = ".")]
        root: std::path::PathBuf,
    },
    /// List registered datasets (the dataset catalog).
    Catalog {
        #[arg(long, default_value = "data/registry")]
        registry: std::path::PathBuf,
    },
    Split {
        #[arg(long)]
        input: std::path::PathBuf,
        #[arg(long)]
        metadata: std::path::PathBuf,
        #[arg(long, default_value = "data/processed/splits")]
        output_dir: std::path::PathBuf,
    },
}

#[derive(Debug, Subcommand)]
enum BenchmarkCommand {
    Run {
        #[arg(long)]
        model: std::path::PathBuf,
        #[arg(long, default_value_t = 10_000)]
        n_games: usize,
        #[arg(long, default_value_t = 9_999)]
        seed: u64,
        /// Load the global seed from a JSON seed file instead of --seed.
        #[arg(long, conflicts_with = "seed")]
        seed_file: Option<std::path::PathBuf>,
        #[arg(long, default_value = "results/evaluation.csv")]
        output: std::path::PathBuf,
    },
    /// Uncapped high-score games for any agent, with oracle-format traces and JSON-lines logs.
    Highscore {
        /// random | heuristic | expectimax | rollout | model
        #[arg(long)]
        agent: String,
        /// Saved model JSON (agent = model).
        #[arg(long)]
        model: Option<std::path::PathBuf>,
        #[arg(long)]
        n_games: usize,
        #[arg(long)]
        seed: u64,
        /// Safety limit only; games normally end at game over.
        #[arg(long, default_value_t = 1_000_000)]
        max_moves: u64,
        #[arg(long, default_value_t = 1)]
        threads: usize,
        #[arg(long)]
        output: std::path::PathBuf,
        #[arg(long)]
        trace: Option<std::path::PathBuf>,
        /// Expectimax settings as JSON (ExpectimaxConfig); default prob_cutoff 1e-4, depth max(3, distinct-2).
        #[arg(long)]
        search_config: Option<std::path::PathBuf>,
        #[arg(long, default_value_t = 100)]
        rollouts: usize,
        /// Record expectimax's choice on every board (uses --search-config settings).
        #[arg(long)]
        shadow_expectimax: bool,
        #[arg(long, default_value_t = 0.0)]
        epsilon: f64,
        /// Write visited boards labelled by expectimax as a training corpus (implies --shadow-expectimax).
        #[arg(long)]
        relabel_output: Option<std::path::PathBuf>,
        #[arg(long)]
        debug: bool,
    },
    Baseline {
        #[arg(long, default_value = "heuristic")]
        agent: String,
        #[arg(long, default_value_t = 10_000)]
        n_games: usize,
        #[arg(long, default_value_t = 9_999)]
        seed: u64,
        /// Load the global seed from a JSON seed file instead of --seed.
        #[arg(long, conflicts_with = "seed")]
        seed_file: Option<std::path::PathBuf>,
        #[arg(long, default_value = "results/baseline.csv")]
        output: std::path::PathBuf,
    },
    Compare {
        /// One or more game-result CSV files produced by benchmark run/baseline.
        #[arg(required = true)]
        inputs: Vec<std::path::PathBuf>,
        #[arg(long, default_value = "results/comparison.csv")]
        output: std::path::PathBuf,
        #[arg(long, default_value_t = 42)]
        seed: u64,
    },
    Report {
        /// Game-result CSV files to summarize.
        #[arg(required = true)]
        inputs: Vec<std::path::PathBuf>,
        #[arg(long, default_value = "results/report.csv")]
        output: std::path::PathBuf,
    },
}

#[derive(Clone, Debug)]
struct BenchmarkScores {
    name: String,
    input: std::path::PathBuf,
    seeds: Vec<u64>,
    scores: Vec<u64>,
}

fn read_benchmark_scores(path: &std::path::Path) -> anyhow::Result<BenchmarkScores> {
    use std::io::{BufRead, BufReader};
    let file = std::fs::File::open(path)?;
    let mut lines = BufReader::new(file).lines();
    let header = lines
        .next()
        .transpose()?
        .ok_or_else(|| anyhow::anyhow!("{} is empty", path.display()))?;
    let columns: Vec<&str> = header.split(',').collect();
    let seed_col = columns
        .iter()
        .position(|column| *column == "seed")
        .ok_or_else(|| anyhow::anyhow!("{} has no seed column", path.display()))?;
    let score_col = columns
        .iter()
        .position(|column| *column == "score")
        .ok_or_else(|| anyhow::anyhow!("{} has no score column", path.display()))?;
    let name_col = columns
        .iter()
        .position(|column| matches!(*column, "model" | "agent"));
    let mut scores = Vec::new();
    let mut seeds = Vec::new();
    let mut name = None;
    for (offset, line) in lines.enumerate() {
        let line = line?;
        let fields: Vec<&str> = line.split(',').collect();
        if fields.len() != columns.len() {
            anyhow::bail!(
                "{} line {} has {} fields, expected {}",
                path.display(),
                offset + 2,
                fields.len(),
                columns.len()
            );
        }
        seeds.push(fields[seed_col].parse::<u64>()?);
        scores.push(fields[score_col].parse::<u64>()?);
        if let Some(index) = name_col {
            let value = fields[index].to_owned();
            if name.as_ref().is_some_and(|previous| previous != &value) {
                anyhow::bail!("{} mixes model/agent names", path.display());
            }
            name = Some(value);
        }
    }
    if scores.is_empty() {
        anyhow::bail!("{} contains no game rows", path.display());
    }
    if seeds.iter().collect::<std::collections::HashSet<_>>().len() != seeds.len() {
        anyhow::bail!("{} contains duplicate seeds", path.display());
    }
    if seeds
        .windows(2)
        .any(|pair| pair[1] != pair[0].wrapping_add(1))
    {
        anyhow::bail!(
            "{} game seeds are not in expected consecutive order",
            path.display()
        );
    }
    Ok(BenchmarkScores {
        name: name.unwrap_or_else(|| {
            path.file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        }),
        input: path.to_owned(),
        seeds,
        scores,
    })
}

/// `--seed-file` (versioned JSON) overrides the `--seed` default; the two conflict in clap.
fn resolve_seed(seed: u64, seed_file: Option<&std::path::Path>) -> u64 {
    match seed_file {
        None => seed,
        Some(path) => seeds::SeedManager::from_file(path)
            .unwrap_or_else(|error| {
                eprintln!("{error:#}");
                std::process::exit(2);
            })
            .global_seed(),
    }
}

fn seed_file_provenance(seed_file: Option<&std::path::Path>) -> serde_json::Value {
    serde_json::json!(seed_file.map(|path| serde_json::json!({
        "path": path,
        "sha256": sha256_file(path).ok(),
    })))
}

fn config_source_json(
    policy_model: &Option<std::path::PathBuf>,
    epsilon: f64,
) -> serde_json::Value {
    match policy_model {
        Some(path) => serde_json::json!({
            "type": "policy", "model_path": path, "epsilon": epsilon,
            "note": "moves come from the fitted policy with epsilon-random legal exploration; recorded move discarded and relabeled by rollouts"
        }),
        None => serde_json::json!({"type": "random"}),
    }
}

fn write_json_manifest(output: &std::path::Path, value: &serde_json::Value) -> anyhow::Result<()> {
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let path = output.with_extension("manifest.json");
    std::fs::write(path, serde_json::to_vec_pretty(value)?)?;
    Ok(())
}

fn sha256_file(path: &std::path::Path) -> anyhow::Result<String> {
    use sha2::Digest;
    use std::io::Read;
    let mut file = std::fs::File::open(path)?;
    let mut hasher = sha2::Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

/// Revision of the source tree this binary was built from. Runs `git -C <manifest dir>` so the
/// answer does not depend on the caller's working directory (which may be an unrelated repository).
fn source_revision() -> Option<String> {
    std::process::Command::new("git")
        .args(["-C", env!("CARGO_MANIFEST_DIR"), "rev-parse", "HEAD"])
        .output()
        .ok()
        .filter(|result| result.status.success())
        .map(|result| String::from_utf8_lossy(&result.stdout).trim().to_owned())
}

fn automl_revision() -> Option<String> {
    std::process::Command::new("git")
        .args([
            "-C",
            concat!(env!("CARGO_MANIFEST_DIR"), "/automl"),
            "rev-parse",
            "HEAD",
        ])
        .output()
        .ok()
        .filter(|result| result.status.success())
        .map(|result| String::from_utf8_lossy(&result.stdout).trim().to_owned())
}

/// Persistent-footprint protocol: RSS before vs. after `TrainEngine::load` in a fresh process,
/// with the file bytes read first so the JSON text buffer is freed before the "after" sample.
fn framework_model_memory(path: &std::path::Path) -> anyhow::Result<()> {
    use anyhow::Context;
    let pid = sysinfo::get_current_pid().map_err(anyhow::Error::msg)?;
    let rss = || -> anyhow::Result<u64> {
        let mut system = sysinfo::System::new();
        anyhow::ensure!(system.refresh_process(pid), "cannot sample process RSS");
        Ok(system.process(pid).context("process missing")?.memory())
    };
    let file_bytes = std::fs::metadata(path)?.len();
    let baseline = rss()?;
    let engine = automl::training::TrainEngine::load(path.to_str().context("non-UTF-8 path")?)
        .context("load model")?;
    let after = rss()?;
    std::hint::black_box(&engine);
    println!(
        "{}",
        serde_json::json!({"model_file_bytes": file_bytes, "baseline_rss_bytes": baseline,
            "loaded_rss_bytes": after, "load_incremental_rss_bytes": after.saturating_sub(baseline)})
    );
    Ok(())
}

fn main() {
    let cli = Cli::parse();
    match cli.command {
        None => println!("Select a command. Use --help to see the planned workflows."),
        Some(Commands::FrameworkValidate {
            data_dir,
            output_dir,
            model,
            dataset,
            seed,
            test_fraction,
            profile_fit_memory,
        }) => {
            let result = if profile_fit_memory {
                framework_validation::benchmark::run_standard_datasets_with_memory(
                    &data_dir,
                    &output_dir,
                    model.as_deref(),
                    dataset.as_deref(),
                    seed,
                    test_fraction,
                )
            } else {
                framework_validation::benchmark::run_standard_datasets(
                    &data_dir,
                    &output_dir,
                    model.as_deref(),
                    dataset.as_deref(),
                    seed,
                    test_fraction,
                )
            };
            if let Err(error) = result {
                eprintln!("framework validation failed: {error:#}");
                std::process::exit(2);
            }
        }
        Some(Commands::FrameworkModelMemory { model_path }) => {
            if let Err(error) = framework_model_memory(&model_path) {
                eprintln!("error: {error:#}");
                std::process::exit(1);
            }
        }
        Some(Commands::FrameworkSearchValidate {
            data_dir,
            output_dir,
            model,
            dataset,
            seed,
            test_fraction,
            validation_fraction,
        }) => {
            if let Err(error) = framework_validation::benchmark::run_matched_grid_search(
                &data_dir,
                &output_dir,
                model.as_deref(),
                dataset.as_deref(),
                seed,
                test_fraction,
                validation_fraction,
            ) {
                eprintln!("matched framework search validation failed: {error:#}");
                std::process::exit(2);
            }
        }
        Some(Commands::FrameworkOptimizerArms { data_dir, protocol, output_dir }) => {
            if let Err(error) = framework_validation::benchmark::run_optimizer_arms(&data_dir, &protocol, &output_dir) {
                eprintln!("optimizer arm comparison failed: {error:#}");
                std::process::exit(2);
            }
        }
        Some(Commands::Ablation {
            data,
            metadata,
            output_dir,
            model,
            seed,
            development_fraction,
            n_estimators,
            max_depth,
            eval_games,
            eval_first_seed,
            per_cell,
            max_wall_seconds,
            corpus_label,
            dry_run,
        }) => {
            let args = ablation::AblationArgs {
                data,
                metadata,
                output_dir,
                model,
                seed,
                development_fraction,
                n_estimators,
                max_depth,
                eval_games,
                eval_first_seed,
                per_cell,
                max_wall_seconds,
                corpus_label,
                dry_run,
            };
            if let Err(error) = ablation::run(&args) {
                eprintln!("ablation failed: {error:#}");
                std::process::exit(2);
            }
        }
        Some(Commands::GameEngine {
            command: GameEngineCommand::Simulate { seed, seed_file, n_games },
        }) => {
            let seed = resolve_seed(seed, seed_file.as_deref());
            if n_games == 0 {
                eprintln!("--n-games must be greater than zero");
                std::process::exit(2);
            }
            let seeds = seeds::SeedManager::new(seed);
            for game_id in 0..n_games {
                let game_seed = seeds.game_seed(game_id as u64);
                let result = game_engine::simulate_random_game(game_seed, 0.1, 1000);
                println!(
                    "{game_id},{game_seed},{},{},{}",
                    result.final_score, result.max_tile, result.move_count
                );
            }
        }
        Some(Commands::DataCollector {
            command:
                DataCollectorCommand::Collect {
                    n_games,
                    seed,
                    seed_file,
                    policy_model,
                    epsilon,
                    also_parquet,
                    rollouts,
                    threads,
                    checkpoint_every,
                    resume,
                    output,
                },
        }) => {
            if n_games == 0 || rollouts == 0 || threads == 0 || checkpoint_every == 0 {
                eprintln!("--n-games, --rollouts, --threads, and --checkpoint-every must be greater than zero");
                std::process::exit(2);
            }
            let seed = resolve_seed(seed, seed_file.as_deref());
            let source = match &policy_model {
                Some(model_path) => collection::CollectionSource::Policy {
                    model_path: model_path.clone(),
                    epsilon,
                },
                None => collection::CollectionSource::Random,
            };
            let checkpoint_dir = output.with_extension("checkpoint");
            let progress = indicatif::ProgressBar::new(n_games as u64);
            progress.set_style(indicatif::ProgressStyle::with_template("{wide_bar} {pos}/{len} games ({elapsed_precise}, ETA {eta_precise})").expect("valid progress template"));
            let collection_config = collection::CollectionConfig {
                n_games,
                seed,
                rollouts_per_valid_action: rollouts,
                threads,
                checkpoint_every,
                source,
            };
            let summary = collection::collect(&collection_config, &checkpoint_dir, resume, &progress)
                .unwrap_or_else(|error| {
                    eprintln!("rollout collection failed: {error:#}");
                    std::process::exit(2);
                });
            let metadata_path = output.with_extension("metadata.csv");
            let rows = collection::assemble(&checkpoint_dir, &output, &metadata_path)
                .expect("failed to assemble or validate collected dataset");
            progress.finish_with_message("collection complete");
            let parquet_paths = also_parquet.then(|| {
                let training = output.with_extension("parquet");
                let metadata = metadata_path.with_extension("parquet");
                let samples = parquet_io::read_samples(&output, &metadata_path)
                    .expect("failed to re-read collected CSV for Parquet export");
                parquet_io::write_samples(&training, &metadata, &samples)
                    .expect("failed to write Parquet export");
                parquet_io::validate_dataset(&training).expect("Parquet export failed validation");
                (training, metadata)
            });
            let split_assignment = collection::SplitAssignment::for_games(n_games);
            let seeds = seeds::SeedManager::new(seed);
            let manifest = output.with_extension("manifest.json");
            let manifest_data = serde_json::json!({
                "created_utc": chrono::Utc::now().to_rfc3339(),
                "project_version": env!("CARGO_PKG_VERSION"),
                "dataset_schema": "2048-action-policy-v2",
                "automl_commit": automl_revision(),
                "toolchain": {
                    "rustc": std::process::Command::new("rustc").arg("--version").output().ok().filter(|result| result.status.success()).map(|result| String::from_utf8_lossy(&result.stdout).trim().to_owned()),
                    "cargo_lock_sha256": sha256_file(std::path::Path::new("Cargo.lock")).ok()
                },
                "source_revision": source_revision(),
                "global_seed": seed,
                "game_seeds": {"derivation": "SeedManager::game_seed(game_id) = global_seed.wrapping_add(game_id)", "first": seeds.game_seed(0), "last": seeds.game_seed((n_games - 1) as u64)},
                "data_sampling_seed": seeds.data_sampling_seed(),
                "games": n_games,
                "rollouts_per_valid_action": rollouts,
                "threads": threads,
                "spawn_probability_for_four": 0.1,
                "training_rows": rows,
                "states_collected": summary.states_collected,
                "rollouts_evaluated": summary.rollouts_evaluated,
                "label_cache": {
                    "kind": "checkpoint parts keyed by the checkpoint-verified collection configuration",
                    "rollouts_reused": summary.rollouts_reused,
                    "rollouts_computed": summary.rollouts_computed
                },
                "label_cache_hits": summary.rollouts_reused,
                "label_cache_misses": summary.rollouts_computed,
                "collection_source": config_source_json(&policy_model, epsilon),
                "policy_model_sha256": policy_model.as_ref().and_then(|path| sha256_file(path).ok()),
                "seed_file": seed_file_provenance(seed_file.as_deref()),
                "labeling_protocol": "post-split: the chronological 70/15/15 game-ID assignment is fixed from n_games before any trajectory is generated or labeled; labels are a pure function of one game's own boards and (seed, game_id, move_index, rollout config), so no label uses another split's data",
                "split_assignment": split_assignment.map(|a| serde_json::json!({
                    "rule": "data_pipeline::split_boundaries over chronological game IDs",
                    "train_game_ids": [0, a.train_end],
                    "validation_game_ids": [a.train_end, a.validation_end],
                    "test_game_ids": [a.validation_end, a.n_games],
                    "ranges": "half-open [start, end)"
                })),
                "parquet_training": parquet_paths.as_ref().map(|(t, _)| t),
                "parquet_training_sha256": parquet_paths.as_ref().and_then(|(t, _)| sha256_file(t).ok()),
                "parquet_metadata": parquet_paths.as_ref().map(|(_, m)| m),
                "parquet_metadata_sha256": parquet_paths.as_ref().and_then(|(_, m)| sha256_file(m).ok()),
                "elapsed_seconds": summary.elapsed_seconds,
                "labeling_rows_per_second": rows as f64 / summary.elapsed_seconds.max(f64::MIN_POSITIVE),
                "checkpoint_every_games": checkpoint_every,
                "resumed": summary.resumed,
                "checkpoint_dir": summary.checkpoint_dir,
                "training_csv": output,
                "metadata_csv": metadata_path,
                "training_csv_sha256": sha256_file(&output).ok(),
                "metadata_csv_sha256": sha256_file(&metadata_path).ok(),
                "labeling": "rollout_mean_final_score_argmax"
            });
            std::fs::write(&manifest, serde_json::to_vec_pretty(&manifest_data).unwrap())
                .expect("failed to write collection manifest");
            println!(
                "validated {rows} rows in {}; metadata={} manifest={} elapsed_secs={:.2}",
                output.display(),
                metadata_path.display(),
                manifest.display(),
                summary.elapsed_seconds
            );
        }
        Some(Commands::DataCollector { command: DataCollectorCommand::Convert { input, metadata, output, metadata_output } }) => {
            let samples = parquet_io::read_samples(&input, &metadata).unwrap_or_else(|error| {
                eprintln!("cannot read {}: {error}", input.display());
                std::process::exit(2);
            });
            parquet_io::write_samples(&output, &metadata_output, &samples).expect("failed to write converted dataset");
            let rows = parquet_io::validate_dataset(&output).expect("converted dataset failed validation");
            println!("converted {rows} rows to {} (+ {})", output.display(), metadata_output.display());
        }
        Some(Commands::DataCollector { command: DataCollectorCommand::Clean { input, metadata, output, metadata_output, skip_legality, report } }) => {
            let samples = parquet_io::read_samples(&input, &metadata).unwrap_or_else(|error| {
                eprintln!("cannot read {}: {error}", input.display());
                std::process::exit(2);
            });
            let (cleaned, summary) = cleaning::clean_samples(&samples, cleaning::CleaningConfig {
                remove_exact_duplicates: true,
                check_legality: !skip_legality,
            });
            parquet_io::write_samples(&output, &metadata_output, &cleaned).expect("failed to write cleaned dataset");
            let report_path = report.unwrap_or_else(|| output.with_extension("cleaning.json"));
            std::fs::write(&report_path, serde_json::to_vec_pretty(&serde_json::json!({
                "created_utc": chrono::Utc::now().to_rfc3339(),
                "input": input, "input_sha256": sha256_file(&input).ok(),
                "output": output, "output_sha256": sha256_file(&output).ok(),
                "legality_checked": !skip_legality,
                "policy": "remove invalid rows and exact (game_id, move_index, row) duplicates only; board-state duplicates and all scores are kept",
                "report": summary,
            })).unwrap()).expect("failed to write cleaning report");
            println!("cleaned {} -> {} rows; report={}", summary.rows_in, summary.rows_out, report_path.display());
        }
        Some(Commands::DataCollector { command: DataCollectorCommand::Register { input, metadata, manifest, note, registry: registry_dir } }) => {
            let request = registry::RegisterRequest {
                training: &input,
                metadata: &metadata,
                collection_manifest: manifest.as_deref(),
                source_revision: std::process::Command::new("git").args(["rev-parse", "HEAD"]).output().ok().filter(|result| result.status.success()).map(|result| String::from_utf8_lossy(&result.stdout).trim().to_owned()),
                note,
            };
            match registry::register(&registry_dir, request) {
                Ok(registry::Registration::Created(entry)) => println!("registered {} ({} rows, {} games)", entry.dataset_id, entry.rows, entry.games),
                Ok(registry::Registration::AlreadyRegistered(entry)) => println!("already registered {} (unchanged)", entry.dataset_id),
                Err(error) => {
                    eprintln!("registration failed: {error:#}");
                    std::process::exit(2);
                }
            }
        }
        Some(Commands::DataCollector { command: DataCollectorCommand::VerifyRegistry { id, registry: registry_dir, root } }) => {
            match registry::verify(&registry_dir, id.as_deref(), &root) {
                Ok(ids) => {
                    for id in &ids {
                        println!("verified {id}");
                    }
                }
                Err(error) => {
                    eprintln!("registry verification failed: {error:#}");
                    std::process::exit(2);
                }
            }
        }
        Some(Commands::DataCollector { command: DataCollectorCommand::Catalog { registry: registry_dir } }) => {
            let entries = registry::catalog(&registry_dir).expect("failed to read registry");
            println!("dataset_id\tformat\trows\tgames\tregistered_utc\ttraining");
            for entry in entries {
                println!("{}\t{}\t{}\t{}\t{}\t{}", entry.dataset_id, entry.format, entry.rows, entry.games, entry.registered_utc, entry.training.path.display());
            }
        }
        Some(Commands::DataCollector { command: DataCollectorCommand::Validate { input } }) => {
            match parquet_io::validate_dataset(&input) {
                Ok(rows) => println!("valid: {rows} rows"),
                Err(error) => {
                    eprintln!("invalid dataset: {error}");
                    std::process::exit(2);
                }
            }
        }
        Some(Commands::DataCollector { command: DataCollectorCommand::Preprocess { input } }) => {
            match data_pipeline::validate_csv(&input) {
                Ok(rows) => println!("validated {rows} rows; deterministic features need no fitted preprocessing for the current collection pipeline"),
                Err(error) => {
                    eprintln!("invalid dataset: {error}");
                    std::process::exit(2);
                }
            }
        }
        Some(Commands::DataCollector { command: DataCollectorCommand::Split { input, metadata, output_dir } }) => {
            data_pipeline::split_csv_by_game(input, metadata, &output_dir)
                .expect("failed to split dataset by game");
            for split in ["train", "validation", "test"] {
                let path = output_dir.join(format!("{split}.csv"));
                let rows = data_pipeline::validate_csv(&path).expect("split CSV validation failed");
                println!("{split}: {rows} rows");
            }
        }
        Some(Commands::Train { data, metadata, training_config: training_config_path, cv_folds, tune_trials, hyperopt_config, development_fraction, model, seed, seed_file, output }) => {
            let file_config = training_config_path.as_ref().map(|path| {
                training_config::TrainingConfigFile::read(path).unwrap_or_else(|error| {
                    eprintln!("invalid training configuration {}: {error}", path.display());
                    std::process::exit(2);
                })
            });
            let cv_folds = cv_folds.or(file_config.as_ref().and_then(|c| c.validation.cv_folds)).unwrap_or(5);
            let development_fraction = development_fraction.or(file_config.as_ref().and_then(|c| c.validation.development_fraction));
            let model = model.or(file_config.as_ref().and_then(|c| c.training.model.clone())).unwrap_or_else(|| "random_forest".to_string());
            let seed = resolve_seed(seed.or(file_config.as_ref().and_then(|c| c.seed)).unwrap_or(42), seed_file.as_deref());
            let seeds = seeds::SeedManager::new(seed);
            if parquet_io::validate_dataset(&data).is_err() {
                eprintln!(
                    "training input must satisfy the canonical {}-column schema",
                    state::STATE_FEATURES + 1
                );
                std::process::exit(2);
            }
            let model_type = match model.to_ascii_lowercase().as_str() {
                "random_forest" | "randomforest" => automl::training::ModelType::RandomForest,
                "extra_trees" | "extratrees" => automl::training::ModelType::ExtraTrees,
                "adaboost" => automl::training::ModelType::AdaBoost,
                "knn" => automl::training::ModelType::KNN,
                "naive_bayes" | "naivebayes" => automl::training::ModelType::NaiveBayes,
                _ => {
                    eprintln!("unsupported four-class model {model}; choose random_forest, extra_trees, adaboost, knn, or naive_bayes");
                    std::process::exit(2);
                }
            };
            let mut data_frame = automl::cli::load_data(&data).expect("failed to read training CSV");
            let (group_ids, holdout_data, holdout_game_ids, holdout_row_indices, holdout_row_game_ids) = if let Some(metadata_path) = metadata.as_ref() {
                if development_fraction.is_some_and(|fraction| !(0.5..1.0).contains(&fraction)) {
                    eprintln!("--development-fraction must be >= 0.5 and < 1.0");
                    std::process::exit(2);
                }
                let groups = parquet_io::read_game_ids(metadata_path).expect("failed to read training group metadata");
                if groups.len() != data_frame.height() {
                    eprintln!("training data and group metadata row counts differ");
                    std::process::exit(2);
                }
                let distinct: std::collections::BTreeSet<_> = groups.iter().copied().collect();
                // The clamp below needs cv_folds + 1 development games plus >= 1 reserved test game.
                if distinct.len() < cv_folds + 2 {
                    eprintln!("metadata requires at least cv_folds + 2 distinct games (cv_folds + 1 development games and one reserved chronological test game)");
                    std::process::exit(2);
                }
                let all: Vec<_> = distinct.into_iter().collect();
                let test_start = match development_fraction {
                    Some(fraction) => ((all.len() as f64 * fraction).floor() as usize).clamp(cv_folds + 1, all.len() - 1),
                    None => {
                        // Same partition the standalone splitter writes: development = train + validation games.
                        let (_, validation_end) = data_pipeline::split_boundaries(all.len()).unwrap_or_else(|error| {
                            eprintln!("cannot apply the 70/15/15 game split: {error}");
                            std::process::exit(2);
                        });
                        if validation_end < cv_folds {
                            eprintln!("the splitter's development pool has {validation_end} games, fewer than --cv-folds {cv_folds}");
                            std::process::exit(2);
                        }
                        validation_end
                    }
                };
                let training_groups: std::collections::HashSet<_> = all[..test_start].iter().copied().collect();
                let holdout_groups = &all[test_start..];
                let training_indices: Vec<usize> = groups.iter().enumerate().filter_map(|(i, group)| training_groups.contains(group).then_some(i)).collect();
                let holdout_row_indices: Vec<usize> = groups.iter().enumerate().filter_map(|(i, group)| holdout_groups.contains(group).then_some(i)).collect();
                let holdout_row_game_ids: Vec<i64> = holdout_row_indices.iter().map(|&i| groups[i]).collect();
                let holdout_index_ca = polars::prelude::IdxCa::from_vec("idx".into(), holdout_row_indices.iter().map(|&i| polars::prelude::IdxSize::try_from(i).expect("index fits Polars")).collect());
                let holdout_data = data_frame.take(&holdout_index_ca).expect("failed to select chronological holdout games");
                let training_index_ca = polars::prelude::IdxCa::from_vec("idx".into(), training_indices.iter().map(|&i| polars::prelude::IdxSize::try_from(i).expect("index fits Polars")).collect());
                data_frame = data_frame.take(&training_index_ca).expect("failed to select pre-test games");
                let training_groups: Vec<_> = training_indices.iter().map(|&i| groups[i]).collect();
                let holdout_game_ids = holdout_groups.to_vec();
                println!("reserved final {} chronological games as test (unused during fitting); {} earlier games available for grouped CV and fitting", holdout_game_ids.len(), test_start);
                (training_groups, holdout_data, holdout_game_ids, holdout_row_indices, holdout_row_game_ids)
            } else {
                eprintln!("--metadata is required: game IDs are needed to keep the final chronological holdout out of training");
                std::process::exit(2);
            };
            let development_game_count = group_ids.iter().collect::<std::collections::BTreeSet<_>>().len();
            let effective_development_fraction = development_fraction.unwrap_or(
                development_game_count as f64 / (development_game_count + holdout_game_ids.len()) as f64,
            );
            let split_protocol = if development_fraction.is_some() {
                "legacy-development-fraction"
            } else {
                "standalone-splitter-70-15-15"
            };
            let mut selected_n_estimators = file_config.as_ref().and_then(|c| c.training.n_estimators).unwrap_or(100);
            let mut selected_max_depth = file_config.as_ref().and_then(|c| c.training.max_depth).unwrap_or(6);
            let mut pruned_trials: Option<usize> = None;
            let search_config = hyperopt_config
                .as_ref()
                .map(|path| {
                    hyperopt_config::HyperOptSearchConfig::read(path).unwrap_or_else(|error| {
                        eprintln!("invalid HyperOpt configuration {}: {error}", path.display());
                        std::process::exit(2);
                    })
                })
                .or_else(|| tune_trials.map(hyperopt_config::HyperOptSearchConfig::defaults))
                .or_else(|| {
                    // A YAML optimizer section applies only when no search flag was given.
                    let (config, path) = file_config.as_ref().zip(training_config_path.as_ref())?;
                    config.search_config(path).unwrap_or_else(|error| {
                        eprintln!("invalid optimizer section in {}: {error}", path.display());
                        std::process::exit(2);
                    })
                });
            if let Some(search_config) = search_config.as_ref() {
                let n_trials = search_config.n_trials;
                if !matches!(&model_type, automl::training::ModelType::RandomForest | automl::training::ModelType::ExtraTrees) {
                    eprintln!("--tune-trials currently supports random_forest and extra_trees only; their adapters both apply n_estimators and max_depth");
                    std::process::exit(2);
                }
                let search_space = automl::optimizer::SearchSpace::new()
                    .int("n_estimators", search_config.n_estimators.low, search_config.n_estimators.high)
                    .int("max_depth", search_config.max_depth.low, search_config.max_depth.high);
                let mut optimization_config = automl::optimizer::OptimizationConfig::default()
                    .with_n_trials(n_trials)
                    .with_direction(automl::optimizer::OptimizeDirection::Maximize)
                    .with_sampler(automl::optimizer::SamplerType::TPE)
                    .with_metric("grouped_cv_accuracy");
                optimization_config.random_state = Some(seeds.hyperopt_seed());
                // HyperOptX's current optimize loop runs objective calls serially. Do not
                // advertise its n_jobs option as effective parallel search here.
                optimization_config.n_jobs = 1;
                optimization_config.cv_folds = cv_folds;
                // Pruning is opt-in through the search config's `pruner`; each CV fold
                // reports its running-mean accuracy to the pruner as one step.
                optimization_config.pruning = search_config.pruner.is_some();
                // HyperOptX's TPE honours n_startup_trials (the pinned default of 10 would
                // make short searches pure random search); use half the budget, at least one.
                optimization_config.n_startup_trials = (n_trials / 2).max(1);
                let pruner_config = search_config.pruner.as_ref().map(|p| p.to_automl()).unwrap_or_default();
                let mut optimizer = automl::optimizer::HyperOptX::new(optimization_config, search_space);
                let study = optimizer.optimize_with_pruner(pruner_config, |params, reporter| {
                    let n_estimators = params.get("n_estimators")
                        .and_then(automl::optimizer::ParameterValue::as_int)
                        .ok_or_else(|| automl::AutoMLError::InvalidInput("missing n_estimators trial parameter".to_string()))? as usize;
                    let max_depth = params.get("max_depth")
                        .and_then(automl::optimizer::ParameterValue::as_int)
                        .ok_or_else(|| automl::AutoMLError::InvalidInput("missing max_depth trial parameter".to_string()))? as usize;
                    let cv = training::grouped_cross_validate_with_progress(
                        &data_frame,
                        &group_ids,
                        model_type.clone(),
                        seeds.cross_validation_seed(),
                        cv_folds,
                        n_estimators,
                        max_depth,
                        &mut |fold, running_accuracy| reporter.report(fold, running_accuracy),
                    ).map_err(|error| automl::AutoMLError::ValidationError(error.to_string()))?;
                    Ok(cv.mean_accuracy)
                }).expect("HyperOptX optimization failed").clone();
                pruned_trials = Some(study.trials.iter().filter(|trial| trial.pruned).count());
                let best = study.best_params().expect("HyperOptX produced no successful trial");
                selected_n_estimators = best.get("n_estimators")
                    .and_then(automl::optimizer::ParameterValue::as_int)
                    .expect("best trial is missing n_estimators") as usize;
                selected_max_depth = best.get("max_depth")
                    .and_then(automl::optimizer::ParameterValue::as_int)
                    .expect("best trial is missing max_depth") as usize;
                if let Some(parent) = output.parent() {
                    std::fs::create_dir_all(parent).expect("failed to create study output directory");
                }
                let study_path = output.with_extension("study.json");
                optimizer.save_study(study_path.to_str().expect("study path is not valid UTF-8"))
                    .expect("failed to save HyperOptX study");
                println!("hyperopt_best_grouped_cv_accuracy={:.4} trials={} n_estimators={} max_depth={} study={}",
                    study.best_value().unwrap_or_default(), study.trials.len(), selected_n_estimators, selected_max_depth, study_path.display());
            }
            let cv = training::grouped_cross_validate_configured(
                &data_frame,
                &group_ids,
                model_type.clone(),
                seeds.cross_validation_seed(),
                cv_folds,
                selected_n_estimators,
                selected_max_depth,
            ).expect("grouped cross-validation failed");
            println!("grouped_cv_accuracy={:.4} ± {:.4} folds={}", cv.mean_accuracy, cv.std_accuracy, cv.fold_accuracy.len());
            let config = training::policy_training_config(
                model_type,
                seeds.training_seed(),
                selected_n_estimators,
                selected_max_depth,
            );
            let mut engine = automl::training::TrainEngine::new(config);
            engine.fit(&data_frame).expect("AutoML training failed");
            let probability_check = engine.predict_proba(&data_frame.slice(0, 1))
                .expect("model probability smoke failed before serialization");
            if probability_check.ncols() != 4 {
                eprintln!("selected model/data produced {} probability columns; the 2048 policy requires four classes", probability_check.ncols());
                std::process::exit(2);
            }
            let holdout_predictions: Vec<usize> = engine.predict(&holdout_data).expect("held-out action prediction failed")
                .iter().map(|&action| action as usize).collect();
            let holdout_actual = holdout_data.column("action").expect("held-out action column is required")
                .cast(&polars::prelude::DataType::Float64).expect("held-out actions must be numeric");
            let holdout_actual: Vec<usize> = holdout_actual.f64().expect("held-out actions must be numeric")
                .into_no_null_iter().map(|action| action as usize).collect();
            let holdout_summary = evaluation::summarize_classification(&holdout_actual, &holdout_predictions, 4)
                .expect("held-out action labels must be in the four-action range");
            if let Some(parent) = output.parent() {
                std::fs::create_dir_all(parent).expect("failed to create model output directory");
            }
            let holdout_predictions_path = output.with_extension("holdout-predictions.csv");
            use std::io::Write;
            let mut holdout_file = std::fs::File::create(&holdout_predictions_path).expect("failed to create holdout prediction artifact");
            writeln!(holdout_file, "row_index,game_id,actual_action,predicted_action").expect("failed to write holdout prediction header");
            for ((&row_index, &game_id), (&actual, &predicted)) in holdout_row_indices.iter().zip(&holdout_row_game_ids).zip(holdout_actual.iter().zip(&holdout_predictions)) {
                writeln!(holdout_file, "{row_index},{game_id},{actual},{predicted}").expect("failed to write holdout prediction row");
            }
            holdout_file.flush().expect("failed to flush holdout prediction artifact");
            engine.save(output.to_str().expect("model output path is not valid UTF-8"))
                .expect("failed to save model artifact");
            let study_path = search_config.as_ref().map(|_| output.with_extension("study.json"));
            let hyperopt_manifest = search_config.as_ref().map(|config| serde_json::json!({
                "schema_version": config.schema_version,
                "enabled": true,
                "optimizer": "HyperOptX",
                "sampler": config.sampler,
                "direction": "maximize",
                "objective": "grouped_cv_accuracy",
                "n_trials": config.n_trials,
                "n_jobs": 1,
                "seed": seeds.hyperopt_seed(),
                "cv_strategy": "GroupKFold",
                "cv_folds": cv_folds,
                "pruner": match config.pruner.as_ref() {
                    Some(pruner) => serde_json::json!({
                        "enabled": true,
                        "kind": pruner.kind,
                        "n_startup_trials": pruner.n_startup_trials,
                        "n_warmup_steps": pruner.n_warmup_steps,
                        "step": "grouped-CV fold index",
                        "reported_value": "running mean of fold accuracy; maximize",
                        "pruned_trials": pruned_trials,
                        "api": "HyperOptX::optimize_with_pruner (AutoML feature/intermediate-reporting-pruning)"
                    }),
                    None => serde_json::json!({"enabled": false, "reason": "no pruner in the search configuration"}),
                },
                "n_startup_trials": (config.n_trials / 2).max(1),
                "search_space": config,
                "selected_parameters": {
                    "n_estimators": selected_n_estimators,
                    "max_depth": selected_max_depth
                },
                "input_config": hyperopt_config,
                "input_config_sha256": hyperopt_config.as_ref().and_then(|path| sha256_file(path).ok())
            }));
            let holdout_metrics = serde_json::json!({
                "n_rows": holdout_summary.n,
                "accuracy": holdout_summary.accuracy,
                "macro_precision": holdout_summary.macro_precision,
                "macro_recall": holdout_summary.macro_recall,
                "macro_f1": holdout_summary.macro_f1,
                "per_action_f1": holdout_summary.per_class_f1,
                "confusion_matrix_actual_rows_predicted_columns": holdout_summary.confusion_matrix,
                "actions": ["up", "down", "left", "right"],
                "game_ids": holdout_game_ids,
                "predictions_csv": holdout_predictions_path,
                "predictions_csv_sha256": sha256_file(&holdout_predictions_path).ok(),
                "interpretation": "development diagnostic on chronological held-out games; not a confirmatory policy-quality estimate"
            });
            write_json_manifest(&output, &serde_json::json!({
                "manifest_schema": "game2048-ml.training-run",
                "manifest_schema_version": 1,
                "created_utc": chrono::Utc::now().to_rfc3339(),
                "project_version": env!("CARGO_PKG_VERSION"),
                "automl_commit": automl_revision(),
                "source_revision": source_revision(),
                "model_artifact": output,
                "model_artifact_sha256": sha256_file(&output).ok(),
                "training_data": data,
                "dataset_schema": "2048-action-policy-v2",
                "state_feature_count": state::STATE_FEATURES,
                "training_data_sha256": sha256_file(&data).ok(),
                "metadata": metadata,
                "metadata_sha256": metadata.as_ref().and_then(|path| sha256_file(path).ok()),
                "training_config": training_config_path,
                "training_config_sha256": training_config_path.as_ref().and_then(|path| sha256_file(path).ok()),
                "model": model,
                "training_configuration": {
                    "schema_version": 1,
                    "task_type": "MultiClassification",
                    "target_column": "action",
                "state_feature_count": state::STATE_FEATURES,
                    "model": model,
                    "cv_strategy": "GroupKFold",
                    "cv_folds": cv_folds,
                    "development_fraction": effective_development_fraction,
                    "split_protocol": split_protocol,
                    "final_fit_seed": seeds.training_seed(),
                    "selected_n_estimators": selected_n_estimators,
                    "selected_max_depth": selected_max_depth,
                    "early_stopping_enabled": false,
                    "feature_preprocessing": "canonical state encoder; deterministic scaling"
                },
                "hyperparameter_optimization": hyperopt_manifest,
                "global_seed": seeds.global_seed(),
                "component_seeds": {
                    "game_base": seeds.game_seed(0),
                    "training": seeds.training_seed(),
                    "hyperopt": seeds.hyperopt_seed(),
                    "data_sampling": seeds.data_sampling_seed(),
                    "cross_validation": seeds.cross_validation_seed()
                },
                "cv_folds": cv_folds,
                "development_fraction": effective_development_fraction,
                "split_protocol": split_protocol,
                "split_assignment": {
                    "rule": "data_pipeline::split_boundaries (shared with `data-collector split`) when --development-fraction is omitted",
                    "development_games": development_game_count,
                    "held_out_test_games": holdout_game_ids.len(),
                    "validation_games_in_development_pool": "folded into grouped CV; no separate validation score is reported"
                },
                "automl_internal_validation": {
                    "validation_split": 0.2,
                    "row_level_seeded_stratified": true,
                    "game_disjoint": false,
                    "note": "AutoML fit() reserves rows internally for its own validation_accuracy; this is a framework implementation detail and is not used for reported results (grouped CV and the game-disjoint held-out games are)"
                },
                "seed_file": seed_file_provenance(seed_file.as_deref()),
                "tune_trials": search_config.as_ref().map(|config| config.n_trials),
                "selected_n_estimators": selected_n_estimators,
                "selected_max_depth": selected_max_depth,
                "grouped_cv_evaluation": {
                    "strategy": "GroupKFold",
                    "n_splits": cv.fold_accuracy.len(),
                    "fold_accuracy": cv.fold_accuracy,
                    "mean_accuracy": cv.mean_accuracy,
                    "std_accuracy": cv.std_accuracy,
                    "fold_classification_metrics": cv.fold_metrics.iter().map(|summary| serde_json::json!({
                        "n_rows": summary.n,
                        "accuracy": summary.accuracy,
                        "macro_precision": summary.macro_precision,
                        "macro_recall": summary.macro_recall,
                        "macro_f1": summary.macro_f1,
                        "per_action_f1": summary.per_class_f1,
                        "confusion_matrix_actual_rows_predicted_columns": summary.confusion_matrix
                    })).collect::<Vec<_>>(),
                    "mean_macro_f1": cv.mean_macro_f1,
                    "std_macro_f1": cv.std_macro_f1
                },
                "study_artifact": study_path,
                "held_out_evaluation": holdout_metrics
            })).expect("failed to write training manifest");
            if let Some(metrics) = engine.metrics() {
                println!("saved {}; samples={} features={} validation_accuracy={:?} heldout_rows={} heldout_accuracy={:.4} heldout_macro_f1={:.4} training_secs={:.3} manifest={}", output.display(), metrics.n_samples, metrics.n_features, metrics.accuracy, holdout_summary.n, holdout_summary.accuracy, holdout_summary.macro_f1, metrics.training_time_secs, output.with_extension("manifest.json").display());
            }
        }
        Some(Commands::Benchmark { command: BenchmarkCommand::Run { model, n_games, seed, seed_file, output } }) => {
            let seed = resolve_seed(seed, seed_file.as_deref());
            if n_games == 0 {
                eprintln!("--n-games must be greater than zero");
                std::process::exit(2);
            }
            let seeds = seeds::SeedManager::new(seed);
            let model_path = model.to_str().expect("model path is not valid UTF-8");
            let policy = policy::ModelPolicy::load(model_path).expect("failed to load four-class model");
            if let Some(parent) = output.parent() {
                std::fs::create_dir_all(parent).expect("failed to create result directory");
            }
            let mut file = std::fs::File::create(&output).expect("failed to create benchmark results");
            use std::io::Write;
            writeln!(file, "game_id,seed,score,max_tile,move_count,game_over,up_moves,down_moves,left_moves,right_moves,model").expect("failed to write results header");
            let start = std::time::Instant::now();
            let mut scores = Vec::with_capacity(n_games);
            let mut per_game_action_counts = Vec::with_capacity(n_games);
            for game_id in 0..n_games {
                let game_seed = seeds.game_seed(game_id as u64);
                let result = policy::simulate_model_game(game_seed, &policy, 1000)
                    .unwrap_or_else(|error| panic!("game {game_id} failed: {error}"));
                scores.push(result.final_score);
                let action_counts = result.action_counts();
                per_game_action_counts.push(action_counts);
                writeln!(file, "{game_id},{game_seed},{},{},{},{},{},{},{},{},{}", result.final_score, result.max_tile, result.move_count, result.board.game_over, action_counts[0], action_counts[1], action_counts[2], action_counts[3], model.display())
                    .expect("failed to write benchmark result row");
            }
            file.flush().expect("failed to flush benchmark results");
            let summary = evaluation::summarize_scores(&scores, seeds.score_summary_seed(), 2_000)
                .expect("benchmark produced at least one game score");
            let action_frequency_summary = evaluation::summarize_action_frequencies(
                &per_game_action_counts,
                seeds.action_frequency_seed(),
                2_000,
            ).expect("policy games must contain recorded moves");
            let action_total: u64 = per_game_action_counts.iter().flatten().sum();
            let action_frequency: Vec<_> = action_frequency_summary.iter().enumerate().map(|(action, summary)| {
                let direction = ["up", "down", "left", "right"][action];
                serde_json::json!({
                    "action": action,
                    "direction": direction,
                    "count": summary.count,
                    "total_moves": action_total,
                    "proportion": summary.proportion,
                    "game_cluster_bootstrap_95_ci": summary.ci_95
                })
            }).collect();
            let elapsed = start.elapsed().as_secs_f64();
            write_json_manifest(&output, &serde_json::json!({
                "created_utc": chrono::Utc::now().to_rfc3339(),
                "project_version": env!("CARGO_PKG_VERSION"),
                "automl_commit": automl_revision(),
                "source_revision": source_revision(),
                "sha256": sha256_file(&output).ok(),
                "benchmark": "model_policy",
                "action_frequency_unit": "selected moves across all games",
                "action_frequency_interval": "95% game-cluster bootstrap percentile interval (2000 replicates)",
                "per_game_action_counts": {"columns": ["up_moves", "down_moves", "left_moves", "right_moves"], "action_ids": [0, 1, 2, 3], "source": "GameResult.move_history"},
                "model": model,
                "games": n_games,
                "global_seed": seed,
                "seed_derivation": "global_seed.wrapping_add(game_id)",
                "first_game_seed": seed,
                "last_game_seed": seeds.game_seed((n_games - 1) as u64),
                "score_summary_seed": seeds.score_summary_seed(),
                "action_frequency_bootstrap_seed": seeds.action_frequency_seed(),
                "action_total": action_total,
                "action_frequency": action_frequency,
                "spawn_probability_for_four": 0.1,
                "max_moves": 1000,
                "elapsed_seconds": elapsed,
                "results_csv": output,
                "summary": {"mean": summary.mean, "sample_std_dev": summary.sample_std_dev, "median": summary.median, "p90": summary.percentile_90, "p99": summary.percentile_99, "min": summary.min, "max": summary.max, "games_above_2048": summary.games_above_2048, "games_above_4096": summary.games_above_4096, "games_above_8192": summary.games_above_8192, "mean_ci_95": summary.mean_ci_95}
            })).expect("failed to write benchmark manifest");
            println!("games={} mean_score={:.2} sd={:.2} median={:.0} p90={:.0} p99={:.0} min={} max={} >=2048:{} >=4096:{} >=8192:{} mean_ci95=[{:.2},{:.2}] elapsed_secs={elapsed:.2} results={}", summary.n, summary.mean, summary.sample_std_dev, summary.median, summary.percentile_90, summary.percentile_99, summary.min, summary.max, summary.games_above_2048, summary.games_above_4096, summary.games_above_8192, summary.mean_ci_95.0, summary.mean_ci_95.1, output.display());
        }
        Some(Commands::Benchmark { command: BenchmarkCommand::Highscore { agent, model, n_games, seed, max_moves, threads, output, trace, search_config, rollouts, shadow_expectimax, epsilon, relabel_output, debug } }) => {
            use game2048_ml::highscore::{self, AgentKind, RunConfig};
            use game2048_ml::search::expectimax::ExpectimaxConfig;
            let search: ExpectimaxConfig = match &search_config {
                Some(path) => serde_json::from_slice(&std::fs::read(path).unwrap_or_else(|e| {
                    eprintln!("cannot read --search-config {}: {e}", path.display());
                    std::process::exit(2)
                }))
                .unwrap_or_else(|e| {
                    eprintln!("invalid --search-config: {e}");
                    std::process::exit(2)
                }),
                None => ExpectimaxConfig::default(),
            };
            let agent = match (agent.as_str(), model) {
                ("random", None) => AgentKind::Random,
                ("heuristic", None) => AgentKind::Heuristic,
                ("expectimax", None) => AgentKind::Expectimax(search),
                ("rollout", None) => AgentKind::Rollout { rollouts },
                ("model", Some(path)) => AgentKind::Model { path },
                _ => {
                    eprintln!("--agent must be random|heuristic|expectimax|rollout, or model with --model");
                    std::process::exit(2)
                }
            };
            if n_games == 0 || max_moves == 0 {
                eprintln!("--n-games and --max-moves must be greater than zero");
                std::process::exit(2);
            }
            let config = RunConfig {
                agent,
                n_games,
                global_seed: seed,
                max_moves,
                threads,
                output,
                trace,
                shadow: (shadow_expectimax || relabel_output.is_some()).then_some(search),
                epsilon,
                relabel_output,
                debug,
            };
            if let Err(error) = highscore::run(&config) {
                eprintln!("highscore run failed: {error}");
                std::process::exit(1);
            }
        }
        Some(Commands::Benchmark { command: BenchmarkCommand::Baseline { agent, n_games, seed, seed_file, output } }) => {
            let seed = resolve_seed(seed, seed_file.as_deref());
            if n_games == 0 {
                eprintln!("--n-games must be greater than zero");
                std::process::exit(2);
            }
            let seeds = seeds::SeedManager::new(seed);
            if agent != "random" && agent != "heuristic" {
                eprintln!("baseline --agent must be random or heuristic");
                std::process::exit(2);
            }
            if let Some(parent) = output.parent() {
                std::fs::create_dir_all(parent).expect("failed to create result directory");
            }
            use std::io::Write;
            let mut file = std::fs::File::create(&output).expect("failed to create baseline results");
            writeln!(file, "game_id,seed,score,max_tile,move_count,game_over,up_moves,down_moves,left_moves,right_moves,agent").expect("failed to write results header");
            let start = std::time::Instant::now();
            let mut scores = Vec::with_capacity(n_games);
            let mut per_game_action_counts = Vec::with_capacity(n_games);
            for game_id in 0..n_games {
                let game_seed = seeds.game_seed(game_id as u64);
                let result = match agent.as_str() {
                    "random" => game_engine::simulate_random_game(game_seed, 0.1, 1000),
                    "heuristic" => policy::simulate_heuristic_game(game_seed, 1000)
                        .unwrap_or_else(|error| panic!("game {game_id} failed: {error}")),
                    _ => unreachable!(),
                };
                scores.push(result.final_score);
                let game_action_counts = result.action_counts();
                per_game_action_counts.push(game_action_counts);
                writeln!(file, "{game_id},{game_seed},{},{},{},{},{},{},{},{},{}", result.final_score, result.max_tile, result.move_count, result.board.game_over, game_action_counts[0], game_action_counts[1], game_action_counts[2], game_action_counts[3], agent)
                    .expect("failed to write baseline result row");
            }
            file.flush().expect("failed to flush baseline results");
            let summary = evaluation::summarize_scores(&scores, seeds.score_summary_seed(), 2_000).unwrap();
            let elapsed = start.elapsed().as_secs_f64();
            let action_frequency_summary = evaluation::summarize_action_frequencies(
                &per_game_action_counts,
                seeds.action_frequency_seed(),
                2_000,
            ).expect("baseline games must contain recorded moves");
            let action_total: u64 = per_game_action_counts.iter().flatten().sum();
            let action_frequency: Vec<_> = action_frequency_summary.iter().enumerate().map(|(action, summary)| {
                let direction = ["up", "down", "left", "right"][action];
                serde_json::json!({
                    "action": action,
                    "direction": direction,
                    "count": summary.count,
                    "total_moves": action_total,
                    "proportion": summary.proportion,
                    "game_cluster_bootstrap_95_ci": summary.ci_95
                })
            }).collect();
            write_json_manifest(&output, &serde_json::json!({
                "created_utc": chrono::Utc::now().to_rfc3339(),
                "project_version": env!("CARGO_PKG_VERSION"),
                "source_revision": source_revision(),
                "sha256": sha256_file(&output).ok(),
                "benchmark": "baseline",
                "agent": agent,
                "games": n_games,
                "global_seed": seed,
                "seed_derivation": "global_seed.wrapping_add(game_id)",
                "first_game_seed": seed,
                "last_game_seed": seeds.game_seed((n_games - 1) as u64),
                "spawn_probability_for_four": 0.1,
                "max_moves": 1000,
                "elapsed_seconds": elapsed,
                "results_csv": output,
                "action_frequency_unit": "selected moves across all games",
                "action_frequency_interval": "95% game-cluster bootstrap percentile interval (2000 replicates)",
                "per_game_action_counts": {"columns": ["up_moves", "down_moves", "left_moves", "right_moves"], "action_ids": [0, 1, 2, 3], "source": "GameResult.move_history"},
                "score_summary_seed": seeds.score_summary_seed(),
                "action_frequency_bootstrap_seed": seeds.action_frequency_seed(),
                "action_total": action_total,
                "action_frequency": action_frequency,
                "summary": {"mean": summary.mean, "sample_std_dev": summary.sample_std_dev, "median": summary.median, "p90": summary.percentile_90, "p99": summary.percentile_99, "min": summary.min, "max": summary.max, "games_above_2048": summary.games_above_2048, "games_above_4096": summary.games_above_4096, "games_above_8192": summary.games_above_8192, "mean_ci_95": summary.mean_ci_95}
            })).expect("failed to write baseline manifest");
            println!("agent={agent} games={} mean_score={:.2} sd={:.2} median={:.0} p90={:.0} p99={:.0} min={} max={} >=2048:{} >=4096:{} >=8192:{} mean_ci95=[{:.2},{:.2}] elapsed_secs={elapsed:.2} results={}", summary.n, summary.mean, summary.sample_std_dev, summary.median, summary.percentile_90, summary.percentile_99, summary.min, summary.max, summary.games_above_2048, summary.games_above_4096, summary.games_above_8192, summary.mean_ci_95.0, summary.mean_ci_95.1, output.display());
        }
        Some(Commands::Benchmark { command: BenchmarkCommand::Compare { inputs, output, seed } }) => {
            let datasets: Vec<_> = inputs.iter().map(|path| read_benchmark_scores(path).unwrap_or_else(|error| panic!("failed reading {}: {error}", path.display()))).collect();
            let mut comparisons = Vec::new();
            for (index, first) in datasets.iter().enumerate() {
                for second in datasets.iter().skip(index + 1) {
                    let same_seed_set = first.seeds.len() == second.seeds.len() && {
                        let mut a = first.seeds.clone();
                        let mut b = second.seeds.clone();
                        a.sort_unstable();
                        b.sort_unstable();
                        a == b
                    };
                    let paired = same_seed_set;
                    let mut first_scores = first.scores.clone();
                    let mut second_scores = second.scores.clone();
                    if paired {
                        let first_by_seed: std::collections::HashMap<_, _> = first
                            .seeds
                            .iter()
                            .copied()
                            .zip(first.scores.iter().copied())
                            .collect();
                        let second_by_seed: std::collections::HashMap<_, _> = second
                            .seeds
                            .iter()
                            .copied()
                            .zip(second.scores.iter().copied())
                            .collect();
                        let mut common: Vec<_> = first_by_seed.keys().copied().collect();
                        common.sort_unstable();
                        first_scores = common.iter().map(|seed| first_by_seed[seed]).collect();
                        second_scores = common.iter().map(|seed| second_by_seed[seed]).collect();
                    }
                    let (p_value, test) = if paired {
                        (evaluation::paired_sign_test_pvalue(&first_scores, &second_scores), "paired_exact_sign_test".to_string())
                    } else {
                        (evaluation::mann_whitney_u_pvalue(&first.scores, &second.scores), "mann_whitney_u_independent".to_string())
                    };
                    let comparison_seed = seeds::SeedManager::new(seed).comparison_seed(comparisons.len());
                    let interval = if paired {
                        evaluation::paired_bootstrap_mean_difference_ci(&first_scores, &second_scores, comparison_seed, 5_000)
                    } else {
                        evaluation::bootstrap_mean_difference_ci(&first_scores, &second_scores, comparison_seed, 5_000)
                    };
                    let (effect_size, effect_method) = if paired {
                        (evaluation::paired_cohens_dz(&first_scores, &second_scores), "cohens_dz_paired")
                    } else {
                        (evaluation::cohens_d(&first_scores, &second_scores), "cohens_d_independent")
                    };
                    comparisons.push((first.name.clone(), second.name.clone(), p_value.unwrap_or(1.0), test,
                        interval, effect_size, effect_method, paired));
                }
            }
            let adjusted = evaluation::holm_adjust(&comparisons.iter().map(|row| row.2).collect::<Vec<_>>());
            if let Some(parent) = output.parent() { std::fs::create_dir_all(parent).expect("failed to create comparison directory"); }
            use std::io::Write;
            let mut file = std::fs::File::create(&output).expect("failed to create comparison CSV");
            writeln!(file, "first,second,first_n,second_n,first_mean,second_mean,test,p_value,holm_p,mean_difference_ci95_low,mean_difference_ci95_high,effect_size,effect_size_method,seed_sets_match,first_input,second_input").unwrap();
            for (index, (first_name, second_name, p, test, ci, d, effect_method, paired)) in comparisons.iter().enumerate() {
                let first = datasets.iter().find(|data| &data.name == first_name).unwrap();
                let second = datasets.iter().find(|data| &data.name == second_name).unwrap();
                let ci = ci.unwrap_or((f64::NAN, f64::NAN));
                let d = d.unwrap_or(f64::NAN);
                writeln!(file, "{first_name},{second_name},{},{},{:.6},{:.6},{test},{p:.8},{:.8},{:.6},{:.6},{d:.6},{effect_method},{paired},{},{}", first.scores.len(), second.scores.len(), first.scores.iter().map(|&x| x as f64).sum::<f64>() / first.scores.len() as f64, second.scores.iter().map(|&x| x as f64).sum::<f64>() / second.scores.len() as f64, adjusted[index], ci.0, ci.1, first.input.display(), second.input.display()).unwrap();
            }
            file.flush().unwrap();
            write_json_manifest(&output, &serde_json::json!({"created_utc": chrono::Utc::now().to_rfc3339(), "project_version": env!("CARGO_PKG_VERSION"), "analysis": "matched seed sets use paired exact sign tests, paired bootstrap intervals, and Cohen's dz; unmatched runs use independent Mann-Whitney U, independent bootstrap intervals, and Cohen's d; Holm adjustment applies to all p-values", "paired_test_limitation": "sign test uses direction and ignores ties; it is conservative and is not Wilcoxon", "bootstrap_replicates": 5000, "seed_sets_checked_for_equality": true, "input_files": datasets.iter().map(|data| &data.input).collect::<Vec<_>>(), "comparison_csv": output})).expect("failed to write comparison manifest");
            let manifest_path = output.with_extension("manifest.json");
            let mut manifest: serde_json::Value = serde_json::from_slice(&std::fs::read(&manifest_path).unwrap()).unwrap();
            manifest["source_revision"] = serde_json::json!(source_revision());
            manifest["sha256"] = serde_json::json!(sha256_file(&output).ok());
            std::fs::write(&manifest_path, serde_json::to_vec_pretty(&manifest).unwrap()).unwrap();
            println!("compared {} runs ({} pairwise comparisons); output={} manifest={}", datasets.len(), comparisons.len(), output.display(), output.with_extension("manifest.json").display());
        }
        Some(Commands::Benchmark { command: BenchmarkCommand::Report { inputs, output } }) => {
            let datasets: Vec<_> = inputs.iter().map(|path| read_benchmark_scores(path).unwrap_or_else(|error| panic!("failed reading {}: {error}", path.display()))).collect();
            if let Some(parent) = output.parent() { std::fs::create_dir_all(parent).expect("failed to create report directory"); }
            use std::io::Write;
            let mut file = std::fs::File::create(&output).expect("failed to create report CSV");
            writeln!(file, "name,n,mean,sample_std_dev,median,p90,p99,min,max,games_above_2048,games_above_4096,games_above_8192,mean_ci95_low,mean_ci95_high,input").unwrap();
            for (index, data) in datasets.iter().enumerate() {
                let summary = evaluation::summarize_scores(&data.scores, seeds::SeedManager::new(71).game_seed(index as u64), 5_000).unwrap();
                writeln!(file, "{},{},{:.6},{:.6},{:.6},{:.6},{:.6},{},{},{},{},{},{:.6},{:.6},{}", data.name, summary.n, summary.mean, summary.sample_std_dev, summary.median, summary.percentile_90, summary.percentile_99, summary.min, summary.max, summary.games_above_2048, summary.games_above_4096, summary.games_above_8192, summary.mean_ci_95.0, summary.mean_ci_95.1, data.input.display()).unwrap();
            }
            file.flush().unwrap();
            write_json_manifest(&output, &serde_json::json!({"created_utc": chrono::Utc::now().to_rfc3339(), "project_version": env!("CARGO_PKG_VERSION"), "analysis": "descriptive game-score statistics with percentile bootstrap mean CI", "bootstrap_replicates": 5000, "inputs": datasets.iter().map(|data| &data.input).collect::<Vec<_>>(), "report_csv": output})).expect("failed to write report manifest");
            let manifest_path = output.with_extension("manifest.json");
            let mut manifest: serde_json::Value = serde_json::from_slice(&std::fs::read(&manifest_path).unwrap()).unwrap();
            manifest["source_revision"] = serde_json::json!(source_revision());
            manifest["sha256"] = serde_json::json!(sha256_file(&output).ok());
            std::fs::write(&manifest_path, serde_json::to_vec_pretty(&manifest).unwrap()).unwrap();
            println!("summarized {} runs to {}", datasets.len(), output.display());
        }
    }
}

#[cfg(test)]
mod provenance_tests {
    use super::automl_revision;

    #[test]
    fn reports_the_checked_out_automl_revision() {
        let expected = std::process::Command::new("git")
            .args(["-C", "automl", "rev-parse", "HEAD"])
            .output()
            .expect("git should report the AutoML checkout revision");
        assert!(expected.status.success());
        assert_eq!(
            automl_revision().as_deref(),
            Some(String::from_utf8_lossy(&expected.stdout).trim())
        );
    }
}
