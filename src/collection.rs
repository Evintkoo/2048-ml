//! Resumable, game-batched rollout collection.

use crate::{
    data_pipeline::{self, csv_header},
    game_engine::{self, TrainingSample},
    policy::ModelPolicy,
    seeds::SeedManager,
};
use indicatif::ProgressBar;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{BufRead, BufReader, BufWriter, Write},
    path::{Path, PathBuf},
    time::Instant,
};

const CHECKPOINT_SCHEMA_VERSION: u32 = 2;

/// Where trajectory moves come from. Labels are always rollout labels, so
/// the source only determines which states are visited.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CollectionSource {
    /// Uniformly random legal moves (the original collector).
    #[default]
    Random,
    /// A saved fitted AutoML policy with epsilon-random exploration.
    Policy { model_path: PathBuf, epsilon: f64 },
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct CollectionConfig {
    pub n_games: usize,
    pub seed: u64,
    pub rollouts_per_valid_action: usize,
    pub threads: usize,
    pub checkpoint_every: usize,
    /// Absent in pre-policy checkpoints, which were all random-play runs.
    #[serde(default)]
    pub source: CollectionSource,
}

/// Chronological 70/15/15 game-ID assignment, fixed from `n_games` alone
/// before any trajectory is generated or labeled. Game IDs are collection
/// order, so ID ranges are the chronological partition.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct SplitAssignment {
    pub train_end: usize,
    pub validation_end: usize,
    pub n_games: usize,
}

impl SplitAssignment {
    /// `None` for fewer than three games (no valid three-way split).
    pub fn for_games(n_games: usize) -> Option<Self> {
        data_pipeline::split_boundaries(n_games)
            .ok()
            .map(|(train_end, validation_end)| Self {
                train_end,
                validation_end,
                n_games,
            })
    }

    pub fn split_of(&self, game_id: usize) -> &'static str {
        if game_id < self.train_end {
            "train"
        } else if game_id < self.validation_end {
            "validation"
        } else {
            "test"
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct Checkpoint {
    schema_version: u32,
    config: CollectionConfig,
    next_game_id: usize,
    rows: usize,
    states_collected: usize,
    rollouts_evaluated: usize,
    elapsed_seconds: f64,
    chunks: Vec<Chunk>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct Chunk {
    first_game_id: usize,
    end_game_id_exclusive: usize,
    rows: usize,
}

#[derive(Clone, Debug)]
pub struct CollectionSummary {
    pub rows: usize,
    pub states_collected: usize,
    pub rollouts_evaluated: usize,
    pub elapsed_seconds: f64,
    pub resumed: bool,
    /// Rollouts already stored in checkpoint parts when this run started
    /// (the persistent label cache); these were not recomputed.
    pub rollouts_reused: usize,
    pub rollouts_computed: usize,
    pub checkpoint_dir: PathBuf,
}

pub fn collect(
    config: &CollectionConfig,
    checkpoint_dir: &Path,
    resume: bool,
    progress: &ProgressBar,
) -> anyhow::Result<CollectionSummary> {
    anyhow::ensure!(config.n_games > 0, "n_games must be greater than zero");
    anyhow::ensure!(
        config.rollouts_per_valid_action > 0,
        "rollouts must be greater than zero"
    );
    anyhow::ensure!(
        config.rollouts_per_valid_action <= game_engine::MAX_ROLLOUTS_PER_ACTION,
        "rollouts must not exceed {} (per-move rollout seeds would collide)",
        game_engine::MAX_ROLLOUTS_PER_ACTION
    );
    anyhow::ensure!(config.threads > 0, "threads must be greater than zero");
    anyhow::ensure!(
        config.checkpoint_every > 0,
        "checkpoint_every must be greater than zero"
    );
    if let CollectionSource::Policy {
        model_path,
        epsilon,
    } = &config.source
    {
        game_engine::validate_epsilon(*epsilon)?;
        anyhow::ensure!(
            model_path.is_file(),
            "policy model {} does not exist",
            model_path.display()
        );
    }

    let checkpoint_path = checkpoint_dir.join("checkpoint.json");
    let (mut checkpoint, is_new) = if resume {
        let checkpoint: Checkpoint = serde_json::from_slice(&fs::read(&checkpoint_path)?)?;
        anyhow::ensure!(
            checkpoint.schema_version == CHECKPOINT_SCHEMA_VERSION,
            "unsupported collection checkpoint schema version"
        );
        anyhow::ensure!(
            checkpoint.config == *config,
            "resume configuration does not match the checkpoint"
        );
        anyhow::ensure!(
            checkpoint.next_game_id <= config.n_games,
            "checkpoint game index exceeds requested game count"
        );
        (checkpoint, false)
    } else {
        anyhow::ensure!(
            !checkpoint_dir.exists(),
            "checkpoint directory already exists; use --resume or choose another output path"
        );
        fs::create_dir_all(checkpoint_dir.join("parts"))?;
        (
            Checkpoint {
                schema_version: CHECKPOINT_SCHEMA_VERSION,
                config: config.clone(),
                next_game_id: 0,
                rows: 0,
                states_collected: 0,
                rollouts_evaluated: 0,
                elapsed_seconds: 0.0,
                chunks: Vec::new(),
            },
            true,
        )
    };
    fs::create_dir_all(checkpoint_dir.join("parts"))?;
    if is_new {
        write_checkpoint(&checkpoint_path, &checkpoint)?;
    }
    progress.set_position(checkpoint.next_game_id as u64);
    let rollouts_reused = checkpoint.rollouts_evaluated;
    let labeler = game_engine::RolloutLabeler {
        n_rollouts: config.rollouts_per_valid_action,
        ..Default::default()
    };
    let seeds = SeedManager::new(config.seed);
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(config.threads)
        .build()?;

    while checkpoint.next_game_id < config.n_games {
        let first = checkpoint.next_game_id;
        let end = first
            .saturating_add(config.checkpoint_every)
            .min(config.n_games);
        let batch_started = Instant::now();
        // Phase 1: trajectories only. The split of every game ID was fixed
        // from `n_games` before this point and labeling cannot depend on it.
        let games = pool.install(|| {
            (first..end)
                .into_par_iter()
                .map_init(
                    || load_policy(&config.source),
                    |policy, game_id| {
                        collect_game(
                            config,
                            policy,
                            game_id as u64,
                            seeds.game_seed(game_id as u64),
                        )
                    },
                )
                .collect::<Result<Vec<_>, _>>()
        })?;
        // Phase 2: rollout labels, a pure function of each game's own boards
        // and (seed, game_id, move_index, rollout config).
        let games = pool.install(|| {
            games
                .into_par_iter()
                .map(|mut game| {
                    game_engine::relabel_game(&mut game, &labeler, seeds.data_sampling_seed())?;
                    progress.inc(1);
                    Ok::<_, game_engine::GameError>(game)
                })
                .collect::<Result<Vec<_>, _>>()
        })?;

        let states_collected = games.iter().map(|game| game.samples.len()).sum::<usize>();
        let rollouts_evaluated = games
            .iter()
            .flat_map(|game| game.states.iter())
            .map(|board| board.get_valid_moves().len() * config.rollouts_per_valid_action)
            .sum::<usize>();
        let samples: Vec<TrainingSample> =
            games.into_iter().flat_map(|game| game.samples).collect();
        let chunk = Chunk {
            first_game_id: first,
            end_game_id_exclusive: end,
            rows: samples.len(),
        };
        let (data_part, metadata_part) = part_paths(checkpoint_dir, &chunk);
        data_pipeline::write_samples_csv(&data_part, &samples)?;
        data_pipeline::write_sample_metadata_csv(&metadata_part, &samples)?;

        checkpoint.rows += chunk.rows;
        checkpoint.states_collected += states_collected;
        checkpoint.rollouts_evaluated += rollouts_evaluated;
        checkpoint.next_game_id = end;
        checkpoint.elapsed_seconds += batch_started.elapsed().as_secs_f64();
        checkpoint.chunks.push(chunk);
        write_checkpoint(&checkpoint_path, &checkpoint)?;
    }

    Ok(CollectionSummary {
        rows: checkpoint.rows,
        states_collected: checkpoint.states_collected,
        rollouts_evaluated: checkpoint.rollouts_evaluated,
        elapsed_seconds: checkpoint.elapsed_seconds,
        resumed: resume,
        rollouts_reused,
        rollouts_computed: checkpoint.rollouts_evaluated - rollouts_reused,
        checkpoint_dir: checkpoint_dir.to_owned(),
    })
}

/// One policy instance per Rayon worker (the inference engine is not shared
/// across threads); `None` for random play.
fn load_policy(source: &CollectionSource) -> Result<Option<ModelPolicy>, String> {
    match source {
        CollectionSource::Random => Ok(None),
        CollectionSource::Policy { model_path, .. } => ModelPolicy::load(
            model_path
                .to_str()
                .ok_or("policy model path is not valid UTF-8")?,
        )
        .map(Some)
        .map_err(|error| error.to_string()),
    }
}

fn collect_game(
    config: &CollectionConfig,
    policy: &Result<Option<ModelPolicy>, String>,
    game_id: u64,
    seed: u64,
) -> Result<game_engine::RecordedGame, game_engine::GameError> {
    let loaded = policy
        .as_ref()
        .map_err(|error| game_engine::GameError::ModelInference(error.clone()))?;
    match (&config.source, loaded) {
        (CollectionSource::Policy { epsilon, .. }, Some(model)) => {
            game_engine::collect_policy_game(game_id, seed, 0.1, 1000, *epsilon, |board| {
                model
                    .select_move(board)
                    .map_err(|error| game_engine::GameError::ModelInference(error.to_string()))
            })
        }
        _ => Ok(game_engine::collect_random_game(game_id, seed, 0.1, 1000)),
    }
}

pub fn assemble(
    checkpoint_dir: &Path,
    output: &Path,
    metadata_output: &Path,
) -> anyhow::Result<usize> {
    let checkpoint: Checkpoint =
        serde_json::from_slice(&fs::read(checkpoint_dir.join("checkpoint.json"))?)?;
    anyhow::ensure!(
        checkpoint.next_game_id == checkpoint.config.n_games,
        "collection is incomplete; cannot assemble final dataset"
    );
    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent)?;
    }
    if let Some(parent) = metadata_output.parent() {
        fs::create_dir_all(parent)?;
    }
    let data_tmp = output.with_extension("csv.tmp");
    let metadata_tmp = metadata_output.with_extension("csv.tmp");
    let mut data_writer = BufWriter::new(File::create(&data_tmp)?);
    let mut metadata_writer = BufWriter::new(File::create(&metadata_tmp)?);
    writeln!(data_writer, "{}", csv_header())?;
    writeln!(metadata_writer, "row_index,game_id,move_index,score")?;
    let mut global_row = 0_usize;
    for chunk in &checkpoint.chunks {
        let (data_part, metadata_part) = part_paths(checkpoint_dir, chunk);
        let mut data_lines = BufReader::new(File::open(data_part)?).lines();
        anyhow::ensure!(
            data_lines.next().transpose()?.as_deref() == Some(csv_header().as_str()),
            "checkpoint data part has an invalid schema"
        );
        let mut metadata_lines = BufReader::new(File::open(metadata_part)?).lines();
        anyhow::ensure!(
            metadata_lines.next().transpose()?.as_deref()
                == Some("row_index,game_id,move_index,score"),
            "checkpoint metadata part has an invalid schema"
        );
        let mut chunk_rows = 0;
        loop {
            match (data_lines.next(), metadata_lines.next()) {
                (Some(data_line), Some(metadata_line)) => {
                    writeln!(data_writer, "{}", data_line?)?;
                    let fields: Vec<String> =
                        metadata_line?.split(',').map(str::to_owned).collect();
                    anyhow::ensure!(
                        fields.len() == 4,
                        "checkpoint metadata row has an invalid column count"
                    );
                    writeln!(
                        metadata_writer,
                        "{global_row},{},{},{}",
                        fields[1], fields[2], fields[3]
                    )?;
                    global_row += 1;
                    chunk_rows += 1;
                }
                (None, None) => break,
                _ => anyhow::bail!("checkpoint data and metadata parts have different row counts"),
            }
        }
        anyhow::ensure!(
            chunk_rows == chunk.rows,
            "checkpoint part row count differs from checkpoint"
        );
    }
    data_writer.flush()?;
    metadata_writer.flush()?;
    fs::rename(data_tmp, output)?;
    fs::rename(metadata_tmp, metadata_output)?;
    anyhow::ensure!(
        global_row == checkpoint.rows,
        "assembled row count differs from checkpoint"
    );
    data_pipeline::validate_csv(output)?;
    data_pipeline::read_game_ids_csv(metadata_output)?;
    Ok(global_row)
}

fn part_paths(checkpoint_dir: &Path, chunk: &Chunk) -> (PathBuf, PathBuf) {
    let stem = format!(
        "games-{:08}-{:08}",
        chunk.first_game_id, chunk.end_game_id_exclusive
    );
    let parts = checkpoint_dir.join("parts");
    (
        parts.join(format!("{stem}.csv")),
        parts.join(format!("{stem}.metadata.csv")),
    )
}

fn write_checkpoint(path: &Path, checkpoint: &Checkpoint) -> anyhow::Result<()> {
    let tmp_path = path.with_extension("json.tmp");
    fs::write(&tmp_path, serde_json::to_vec_pretty(checkpoint)?)?;
    fs::rename(tmp_path, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn checkpoint_resume_assembles_complete_ordered_dataset() {
        let root = std::env::temp_dir().join(format!("2048-collection-{}", uuid::Uuid::new_v4()));
        let checkpoint_dir = root.join("policy.checkpoint");
        let output = root.join("policy.csv");
        let metadata = root.join("policy.metadata.csv");
        let progress = ProgressBar::hidden();
        let first_config = CollectionConfig {
            n_games: 2,
            seed: 77,
            rollouts_per_valid_action: 1,
            threads: 2,
            checkpoint_every: 1,
            source: CollectionSource::Random,
        };
        collect(&first_config, &checkpoint_dir, false, &progress).unwrap();

        let checkpoint_path = checkpoint_dir.join("checkpoint.json");
        let mut checkpoint: Checkpoint =
            serde_json::from_slice(&fs::read(&checkpoint_path).unwrap()).unwrap();
        checkpoint.config.n_games = 4;
        fs::write(
            &checkpoint_path,
            serde_json::to_vec_pretty(&checkpoint).unwrap(),
        )
        .unwrap();

        let resumed_config = CollectionConfig {
            n_games: 4,
            ..first_config
        };
        let summary = collect(&resumed_config, &checkpoint_dir, true, &progress).unwrap();
        assert!(summary.resumed);
        assert_eq!(summary.rows, summary.states_collected);
        assert_eq!(
            assemble(&checkpoint_dir, &output, &metadata).unwrap(),
            summary.rows
        );
        let game_ids = data_pipeline::read_game_ids_csv(&metadata).unwrap();
        assert_eq!(
            game_ids.iter().copied().collect::<BTreeSet<_>>(),
            [0, 1, 2, 3].into_iter().collect()
        );
        assert_eq!(data_pipeline::validate_csv(&output).unwrap(), summary.rows);

        let mismatch = CollectionConfig {
            seed: 78,
            ..resumed_config
        };
        assert!(collect(&mismatch, &checkpoint_dir, true, &progress).is_err());
        fs::remove_dir_all(root).unwrap();
    }

    fn config(n_games: usize, source: CollectionSource, threads: usize) -> CollectionConfig {
        CollectionConfig {
            n_games,
            seed: 31,
            rollouts_per_valid_action: 1,
            threads,
            checkpoint_every: 2,
            source,
        }
    }

    fn run(config: &CollectionConfig, dir: &Path, name: &str) -> (PathBuf, PathBuf) {
        let checkpoint = dir.join(format!("{name}.checkpoint"));
        collect(config, &checkpoint, false, &ProgressBar::hidden()).unwrap();
        let (csv, metadata) = (
            dir.join(format!("{name}.csv")),
            dir.join(format!("{name}.metadata.csv")),
        );
        assemble(&checkpoint, &csv, &metadata).unwrap();
        (csv, metadata)
    }

    fn fitted_policy(dir: &Path) -> PathBuf {
        let samples: Vec<TrainingSample> = (0..8)
            .flat_map(|id| game_engine::collect_random_game(id, 500 + id, 0.1, 80).samples)
            .collect();
        let csv = dir.join("fit.csv");
        data_pipeline::write_samples_csv(&csv, &samples).unwrap();
        let frame = automl::cli::load_data(&csv).unwrap();
        let mut engine =
            automl::training::TrainEngine::new(crate::training::policy_training_config(
                automl::training::ModelType::RandomForest,
                1,
                8,
                4,
            ));
        engine.fit(&frame).unwrap();
        let model = dir.join("policy.json");
        engine.save(model.to_str().unwrap()).unwrap();
        model
    }

    #[test]
    fn labels_depend_only_on_each_games_own_boards_and_split_is_fixed_up_front() {
        let dir = tempfile::tempdir().unwrap();
        let (csv, metadata) = run(&config(6, CollectionSource::Random, 2), dir.path(), "all");
        let all = data_pipeline::read_samples_csv(&csv, &metadata).unwrap();

        // Re-derive game 4 alone: generate it and label it with no other game
        // present. Its rows must equal that game's rows in the 6-game run.
        let seeds = SeedManager::new(31);
        let mut alone = game_engine::collect_random_game(4, seeds.game_seed(4), 0.1, 1000);
        let labeler = game_engine::RolloutLabeler {
            n_rollouts: 1,
            ..Default::default()
        };
        game_engine::relabel_game(&mut alone, &labeler, seeds.data_sampling_seed()).unwrap();
        let in_run: Vec<_> = all.iter().filter(|s| s.game_id == 4).cloned().collect();
        assert_eq!(alone.samples, in_run);

        let assignment = SplitAssignment::for_games(6).unwrap();
        let splits: Vec<_> = (0..6).map(|id| assignment.split_of(id)).collect();
        assert_eq!(
            splits,
            ["train", "train", "train", "train", "validation", "test"]
        );
        // The standalone splitter partitions the collected data identically.
        let split = data_pipeline::chronological_game_split(&all).unwrap();
        assert_eq!(split.train_games, [0, 1, 2, 3]);
        assert_eq!(split.validation_games, [4]);
        assert_eq!(split.test_games, [5]);
        assert!(SplitAssignment::for_games(2).is_none());
    }

    #[test]
    fn policy_source_collects_deterministic_legal_rollout_labeled_games() {
        let dir = tempfile::tempdir().unwrap();
        let model = fitted_policy(dir.path());
        let source = CollectionSource::Policy {
            model_path: model.clone(),
            epsilon: 0.2,
        };
        let (csv_1, meta_1) = run(&config(3, source.clone(), 1), dir.path(), "p1");
        let (csv_2, meta_2) = run(&config(3, source.clone(), 2), dir.path(), "p2");
        // Thread count never changes the collected bytes.
        assert_eq!(fs::read(&csv_1).unwrap(), fs::read(&csv_2).unwrap());
        assert_eq!(fs::read(&meta_1).unwrap(), fs::read(&meta_2).unwrap());

        let rows = data_pipeline::read_samples_csv(&csv_1, &meta_1).unwrap();
        assert_eq!(data_pipeline::validate_csv(&csv_1).unwrap(), rows.len());
        // Rollout labels are legal on the recovered boards (cleaning keeps all).
        let (clean, report) =
            crate::cleaning::clean_samples(&rows, crate::cleaning::CleaningConfig::default());
        assert_eq!(clean.len(), rows.len(), "{report:?}");

        // The policy source visits different states than random play.
        let (random_csv, _) = run(&config(3, CollectionSource::Random, 1), dir.path(), "r");
        assert_ne!(fs::read(&csv_1).unwrap(), fs::read(random_csv).unwrap());

        // Invalid sources fail before any work is done.
        for bad in [
            CollectionSource::Policy {
                model_path: model,
                epsilon: 1.5,
            },
            CollectionSource::Policy {
                model_path: dir.path().join("missing.json"),
                epsilon: 0.1,
            },
        ] {
            let result = collect(
                &config(2, bad, 1),
                &dir.path().join("bad.checkpoint"),
                false,
                &ProgressBar::hidden(),
            );
            assert!(result.is_err());
        }
    }

    #[test]
    fn pre_policy_checkpoints_deserialize_as_random_play() {
        let json = r#"{"n_games":2,"seed":1,"rollouts_per_valid_action":1,"threads":1,"checkpoint_every":1}"#;
        let config: CollectionConfig = serde_json::from_str(json).unwrap();
        assert_eq!(config.source, CollectionSource::Random);
    }
}
