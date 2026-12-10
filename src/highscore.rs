//! Uncapped high-score games for any agent, with per-game traces in the `scripts/game_oracle.py`
//! replay format and JSON-lines run logs on stderr. Games are always played by `game_engine`.

use crate::data_pipeline::{csv_header, write_sample_row};
use crate::game_engine::{Direction, RawBoardState, RolloutLabeler, TrainingSample};
use crate::policy::{HeuristicPolicy, ModelPolicy};
use crate::search::expectimax::{Expectimax, ExpectimaxConfig};
use crate::search::SearchError;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::Instant;

pub const MAX_THREADS: usize = 4;
pub const SPAWN_PROB_4: f64 = 0.1;

#[derive(Clone, Debug)]
pub enum AgentKind {
    Random,
    Heuristic,
    Expectimax(ExpectimaxConfig),
    Rollout { rollouts: usize },
    Model { path: PathBuf },
}

impl AgentKind {
    pub fn name(&self) -> &'static str {
        match self {
            AgentKind::Random => "random",
            AgentKind::Heuristic => "heuristic",
            AgentKind::Expectimax(_) => "expectimax",
            AgentKind::Rollout { .. } => "rollout",
            AgentKind::Model { .. } => "model",
        }
    }
}

#[derive(Clone, Debug)]
pub struct RunConfig {
    pub agent: AgentKind,
    pub n_games: usize,
    pub global_seed: u64,
    pub max_moves: u64,
    pub threads: usize,
    pub output: PathBuf,
    pub trace: Option<PathBuf>,
    /// Record expectimax's choice on every visited board (teacher-learner disagreement).
    pub shadow: Option<ExpectimaxConfig>,
    /// Probability of replacing the agent's move with a uniformly random legal move (DAgger).
    pub epsilon: f64,
    /// Write visited boards labelled by this expectimax as a training corpus (DAgger relabel).
    pub relabel_output: Option<PathBuf>,
    pub debug: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndReason {
    GameOver,
    MoveLimit,
    UnrepresentableTile,
}

impl EndReason {
    pub fn as_str(self) -> &'static str {
        match self {
            EndReason::GameOver => "game_over",
            EndReason::MoveLimit => "move_limit",
            EndReason::UnrepresentableTile => "unrepresentable_tile",
        }
    }
    /// The oracle's `ended_by` vocabulary.
    fn oracle_label(self) -> &'static str {
        match self {
            EndReason::GameOver => "terminal",
            EndReason::MoveLimit => "move_cap",
            EndReason::UnrepresentableTile => "unrepresentable_tile",
        }
    }
}

#[derive(Clone, Debug)]
pub struct GameRecord {
    pub game_id: u64,
    pub seed: u64,
    pub score: u64,
    pub max_tile: u32,
    pub move_count: u64,
    pub game_over: bool,
    pub action_counts: [u64; 4],
    pub end_reason: EndReason,
    pub ms: u128,
    pub trace_line: Option<String>,
    /// (board before the move, teacher label) when relabelling.
    pub relabelled: Vec<(RawBoardState, u8)>,
}

pub fn log_event(level: &str, event: &str, fields: Value) {
    let mut line = json!({"ts": chrono::Utc::now().to_rfc3339(), "level": level, "event": event});
    if let (Some(obj), Value::Object(extra)) = (line.as_object_mut(), fields) {
        obj.extend(extra);
    }
    eprintln!("{line}");
}

enum Chosen {
    Move(Direction),
    Unrepresentable,
}

/// Per-game decision function. Model policies are shared (single-threaded runs only).
struct Chooser<'a> {
    kind: &'a AgentKind,
    model: Option<&'a ModelPolicy>,
    expectimax: Option<Expectimax>,
    rng: ChaCha8Rng,
    seed: u64,
    game_id: u64,
    debug: bool,
}

impl Chooser<'_> {
    fn choose(&mut self, board: &RawBoardState) -> Result<Chosen, String> {
        let direction = match self.kind {
            AgentKind::Random => {
                let valid = board.get_valid_moves();
                valid[self.rng.gen_range(0..valid.len())]
            }
            AgentKind::Heuristic => HeuristicPolicy
                .select_move(board)
                .map_err(|e| e.to_string())?,
            AgentKind::Expectimax(_) => {
                let started = Instant::now();
                let search = self
                    .expectimax
                    .as_ref()
                    .expect("expectimax agent has a search");
                match search.select_move(board) {
                    Ok((direction, stats)) => {
                        if self.debug {
                            log_event(
                                "debug",
                                "search_move",
                                json!({
                                "game_id": self.game_id, "move_index": board.move_count,
                                "depth": stats.depth, "nodes": stats.nodes, "cache_hits": stats.cache_hits,
                                "ms": started.elapsed().as_secs_f64() * 1e3, "chosen": direction as u8,
                                "values": stats.values}),
                            );
                        }
                        direction
                    }
                    Err(SearchError::UnrepresentableTile(_)) => return Ok(Chosen::Unrepresentable),
                    Err(e) => return Err(e.to_string()),
                }
            }
            AgentKind::Rollout { rollouts } => {
                let labeler = RolloutLabeler {
                    n_rollouts: *rollouts,
                    ..RolloutLabeler::default()
                };
                let (action, _) = labeler
                    .label(board, self.seed, self.game_id, board.move_count)
                    .map_err(|e| e.to_string())?;
                Direction::try_from_action(action).map_err(|e| e.to_string())?
            }
            AgentKind::Model { .. } => self
                .model
                .expect("model agent has a loaded policy")
                .select_move(board)
                .map_err(|e| e.to_string())?,
        };
        Ok(Chosen::Move(direction))
    }
}

/// Play one game to the end (or `max_moves`). Deterministic for a given (agent, seed, game_id).
pub fn play_game(
    config: &RunConfig,
    model: Option<&ModelPolicy>,
    game_id: u64,
    seed: u64,
) -> Result<GameRecord, String> {
    let started = Instant::now();
    let (mut board, mut spawn_rng) =
        RawBoardState::with_seed(seed, SPAWN_PROB_4).map_err(|e| e.to_string())?;
    let initial = board.grid;
    let mut chooser = Chooser {
        kind: &config.agent,
        model,
        expectimax: match &config.agent {
            AgentKind::Expectimax(c) => Some(Expectimax::new(*c)),
            _ => None,
        },
        rng: ChaCha8Rng::seed_from_u64(seed ^ 0x9e37_79b9_7f4a_7c15),
        seed,
        game_id,
        debug: config.debug,
    };
    // An expectimax agent labelled by an identical expectimax: reuse its own choice, don't search twice.
    let self_labelled =
        matches!(&config.agent, AgentKind::Expectimax(c) if config.shadow == Some(*c));
    let shadow = if self_labelled {
        None
    } else {
        config.shadow.map(Expectimax::new)
    };
    let mut explore_rng = ChaCha8Rng::seed_from_u64(seed ^ 0x5bd1_e995_2d0f_1a2b);
    let mut steps = Vec::new();
    let mut counts = [0_u64; 4];
    let mut relabelled = Vec::new();
    let mut end_reason = EndReason::GameOver;
    while !board.is_game_over() {
        if board.move_count >= config.max_moves {
            end_reason = EndReason::MoveLimit;
            break;
        }
        let mut teacher = match &shadow {
            Some(search) => match search.select_move(&board) {
                Ok((d, _)) => Some(d as u8),
                Err(SearchError::UnrepresentableTile(_)) => {
                    end_reason = EndReason::UnrepresentableTile;
                    break;
                }
                Err(e) => return Err(e.to_string()),
            },
            None => None,
        };
        let mut direction = match chooser.choose(&board)? {
            Chosen::Move(d) => d,
            Chosen::Unrepresentable => {
                end_reason = EndReason::UnrepresentableTile;
                break;
            }
        };
        if self_labelled {
            teacher = Some(direction as u8);
        }
        let explored = config.epsilon > 0.0 && explore_rng.gen_bool(config.epsilon);
        if explored {
            let valid = board.get_valid_moves();
            direction = valid[explore_rng.gen_range(0..valid.len())];
        }
        if !board.would_change(direction) {
            return Err(format!(
                "agent chose illegal move {direction:?} at move {}",
                board.move_count
            ));
        }
        if let Some(label) = teacher {
            if config.relabel_output.is_some() {
                relabelled.push((board, label));
            }
        }
        let mask_before = board.valid_mask();
        let result = board.execute_move(direction).map_err(|e| e.to_string())?;
        counts[direction as usize] += 1;
        let after_move = board.grid;
        let spawn = board
            .spawn_tile(&mut spawn_rng, SPAWN_PROB_4)
            .map_err(|e| e.to_string())?;
        if config.trace.is_some() {
            let mut step = json!({
                "action": direction as u8, "mask_before": mask_before, "after_move": after_move,
                "gain": result.score_gained, "score": board.score,
                "spawn_index": spawn.map(|(i, _)| i), "spawn_value": spawn.map(|(_, v)| v),
                "after_spawn": board.grid, "game_over_after": board.is_game_over()});
            if let Some(label) = teacher {
                step["teacher_action"] = json!(label);
            }
            if explored {
                step["explored"] = json!(true);
            }
            steps.push(step);
        }
    }
    let max_tile = board.max_tile();
    let trace_line = config.trace.as_ref().map(|_| {
        json!({"seed": seed, "game_id": game_id, "agent": config.agent.name(), "initial": initial,
               "steps": steps, "final_score": board.score, "final_board": board.grid,
               "ended_by": end_reason.oracle_label(), "end_reason": end_reason.as_str(),
               "max_tile": max_tile, "move_count": board.move_count})
        .to_string()
    });
    Ok(GameRecord {
        game_id,
        seed,
        score: board.score,
        max_tile,
        move_count: board.move_count,
        game_over: board.is_game_over(),
        action_counts: counts,
        end_reason,
        ms: started.elapsed().as_millis(),
        trace_line,
        relabelled,
    })
}

pub const CSV_HEADER: &str = "game_id,seed,score,max_tile,move_count,game_over,up_moves,down_moves,left_moves,right_moves,agent,end_reason,ms";

/// Game ids already present in an existing results CSV (resume support).
pub fn completed_games(output: &Path) -> std::io::Result<BTreeSet<u64>> {
    if !output.exists() {
        return Ok(BTreeSet::new());
    }
    let mut done = BTreeSet::new();
    for line in BufReader::new(std::fs::File::open(output)?).lines().skip(1) {
        if let Some(id) = line?.split(',').next().and_then(|v| v.parse().ok()) {
            done.insert(id);
        }
    }
    Ok(done)
}

#[derive(Debug)]
pub struct RunSummary {
    pub games: usize,
    pub scores: Vec<u64>,
    pub max_tiles: Vec<u32>,
}

/// Play `n_games` (skipping game ids already in `output`), writing CSV rows, trace lines and
/// relabelled corpus rows as games finish. Seeds are `global_seed + game_id`.
pub fn run(config: &RunConfig) -> Result<RunSummary, String> {
    if config.threads == 0 || config.threads > MAX_THREADS {
        return Err(format!(
            "threads must be in 1..={MAX_THREADS}, got {}",
            config.threads
        ));
    }
    if !(0.0..=1.0).contains(&config.epsilon) {
        return Err("epsilon must be in [0, 1]".into());
    }
    if config.relabel_output.is_some() && config.shadow.is_none() {
        return Err("relabel output needs a shadow expectimax".into());
    }
    let model = match &config.agent {
        AgentKind::Model { path } => {
            if config.threads != 1 {
                return Err("model agents run with --threads 1".into());
            }
            Some(ModelPolicy::load(&path.to_string_lossy()).map_err(|e| e.to_string())?)
        }
        _ => None,
    };
    let done = completed_games(&config.output).map_err(|e| e.to_string())?;
    let todo: Vec<u64> = (0..config.n_games as u64)
        .filter(|id| !done.contains(id))
        .collect();
    if let Some(parent) = config.output.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let open_append = |path: &Path, header: Option<&str>| -> Result<std::fs::File, String> {
        let fresh = !path.exists();
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        if fresh {
            if let Some(h) = header {
                writeln!(f, "{h}").map_err(|e| e.to_string())?;
            }
        }
        Ok(f)
    };
    let mut csv = open_append(&config.output, Some(CSV_HEADER))?;
    let mut trace = match &config.trace {
        Some(p) => Some(open_append(p, None).map_err(|e| {
            log_event(
                "error",
                "run_failed",
                json!({"phase": "write_trace", "error_kind": "open"}),
            );
            e
        })?),
        None => None,
    };
    let mut corpus = match &config.relabel_output {
        Some(p) => {
            let meta = p.with_extension("metadata.csv");
            Some((
                std::io::BufWriter::new(open_append(p, Some(&csv_header()))?),
                std::io::BufWriter::new(open_append(
                    &meta,
                    Some("row_index,game_id,move_index,score"),
                )?),
                count_rows(p)?,
            ))
        }
        None => None,
    };
    log_event(
        "info",
        "run_start",
        json!({
        "agent": config.agent.name(), "n_games": config.n_games, "already_done": done.len(),
        "seed": config.global_seed, "max_moves": config.max_moves, "threads": config.threads,
        "epsilon": config.epsilon,
        "search": match &config.agent { AgentKind::Expectimax(c) => serde_json::to_value(c).unwrap(), _ => Value::Null },
        "shadow": config.shadow.map(|c| serde_json::to_value(c).unwrap()),
        "model": match &config.agent { AgentKind::Model { path } => json!(path), _ => Value::Null },
        "revision": option_env!("GIT_REVISION").unwrap_or("unknown")}),
    );
    let started = Instant::now();
    let next = AtomicUsize::new(0);
    let (tx, rx) = mpsc::channel::<Result<GameRecord, (u64, String)>>();
    let mut summary = RunSummary {
        games: 0,
        scores: Vec::new(),
        max_tiles: Vec::new(),
    };
    let mut failure: Option<String> = None;
    std::thread::scope(|scope| {
        for _ in 0..config.threads {
            let tx = tx.clone();
            let (next, todo, model) = (&next, &todo, model.as_ref());
            scope.spawn(move || loop {
                let i = next.fetch_add(1, Ordering::SeqCst);
                let Some(&game_id) = todo.get(i) else { break };
                let seed = config.global_seed.wrapping_add(game_id);
                let outcome = play_game(config, model, game_id, seed).map_err(|e| (game_id, e));
                let failed = outcome.is_err();
                if tx.send(outcome).is_err() || failed {
                    // Stop handing out work after a failure.
                    next.store(usize::MAX / 2, Ordering::SeqCst);
                    break;
                }
            });
        }
        drop(tx);
        for outcome in rx {
            match outcome {
                Ok(record) => {
                    if let Err(e) =
                        write_record(&record, config, &mut csv, trace.as_mut(), corpus.as_mut())
                    {
                        log_event(
                            "error",
                            "run_failed",
                            json!({"phase": e.0, "game_id": record.game_id, "error_kind": "io"}),
                        );
                        failure.get_or_insert(e.1);
                        next.store(usize::MAX / 2, Ordering::SeqCst);
                        continue;
                    }
                    log_event(
                        "info",
                        "game_end",
                        json!({
                        "game_id": record.game_id, "seed": record.seed, "score": record.score,
                        "max_tile": record.max_tile, "move_count": record.move_count,
                        "game_over": record.game_over, "ms": record.ms,
                        "ms_per_move": record.ms as f64 / record.move_count.max(1) as f64,
                        "end_reason": record.end_reason.as_str()}),
                    );
                    summary.games += 1;
                    summary.scores.push(record.score);
                    summary.max_tiles.push(record.max_tile);
                }
                Err((game_id, e)) => {
                    log_event(
                        "error",
                        "run_failed",
                        json!({"phase": "play", "game_id": game_id, "error_kind": "game"}),
                    );
                    failure.get_or_insert(format!("game {game_id}: {e}"));
                }
            }
        }
    });
    if let Some(e) = failure {
        return Err(e);
    }
    let reach = |tile: u32| {
        let n = summary.max_tiles.len().max(1) as f64;
        summary.max_tiles.iter().filter(|&&t| t >= tile).count() as f64 / n
    };
    let mean = summary.scores.iter().sum::<u64>() as f64 / summary.scores.len().max(1) as f64;
    log_event(
        "info",
        "run_end",
        json!({
        "games": summary.games, "mean_score": mean, "max_score": summary.scores.iter().max(),
        "reach": {"2048": reach(2048), "4096": reach(4096), "8192": reach(8192),
                  "16384": reach(16384), "32768": reach(32768)},
        "elapsed_s": started.elapsed().as_secs_f64(), "output": config.output}),
    );
    Ok(summary)
}

fn count_rows(path: &Path) -> Result<usize, String> {
    if !path.exists() {
        return Ok(0);
    }
    let lines = BufReader::new(std::fs::File::open(path).map_err(|e| e.to_string())?)
        .lines()
        .count();
    Ok(lines.saturating_sub(1))
}

/// Buffered corpus writers (one row is 18 formatted fields) and the next row index.
type Corpus = (
    std::io::BufWriter<std::fs::File>,
    std::io::BufWriter<std::fs::File>,
    usize,
);

fn write_record(
    record: &GameRecord,
    config: &RunConfig,
    csv: &mut std::fs::File,
    trace: Option<&mut std::fs::File>,
    corpus: Option<&mut Corpus>,
) -> Result<(), (&'static str, String)> {
    let c = record.action_counts;
    writeln!(
        csv,
        "{},{},{},{},{},{},{},{},{},{},{},{},{}",
        record.game_id,
        record.seed,
        record.score,
        record.max_tile,
        record.move_count,
        record.game_over,
        c[0],
        c[1],
        c[2],
        c[3],
        config.agent.name(),
        record.end_reason.as_str(),
        record.ms
    )
    .and_then(|_| csv.flush())
    .map_err(|e| ("write_csv", e.to_string()))?;
    if let (Some(file), Some(line)) = (trace, &record.trace_line) {
        writeln!(file, "{line}")
            .and_then(|_| file.flush())
            .map_err(|e| ("write_trace", e.to_string()))?;
    }
    if let Some((data, meta, rows)) = corpus {
        for (board, label) in &record.relabelled {
            let sample = TrainingSample {
                state_features: crate::state::BoardStateMl::from_board(board).0,
                action: *label,
                score: board.score,
                game_id: record.game_id,
                move_index: board.move_count,
            };
            write_sample_row(data, &sample).map_err(|e| ("write_corpus", e.to_string()))?;
            writeln!(
                meta,
                "{},{},{},{}",
                *rows, record.game_id, board.move_count, board.score
            )
            .map_err(|e| ("write_corpus", e.to_string()))?;
            *rows += 1;
        }
        data.flush()
            .and_then(|_| meta.flush())
            .map_err(|e| ("write_corpus", e.to_string()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::expectimax::DepthRule;

    fn config(agent: AgentKind, dir: &Path) -> RunConfig {
        RunConfig {
            agent,
            n_games: 2,
            global_seed: 77,
            max_moves: 1_000_000,
            threads: 2,
            output: dir.join("games.csv"),
            trace: Some(dir.join("trace.jsonl")),
            shadow: None,
            epsilon: 0.0,
            relabel_output: None,
            debug: false,
        }
    }

    fn fast_search() -> ExpectimaxConfig {
        ExpectimaxConfig {
            depth_rule: DepthRule::Fixed { depth: 1 },
            ..ExpectimaxConfig::default()
        }
    }

    #[test]
    fn games_are_deterministic_and_traces_match_results() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = config(AgentKind::Expectimax(fast_search()), dir.path());
        let a = play_game(&cfg, None, 3, 80).unwrap();
        let b = play_game(&cfg, None, 3, 80).unwrap();
        assert_eq!(a.trace_line, b.trace_line);
        let trace: Value = serde_json::from_str(a.trace_line.as_ref().unwrap()).unwrap();
        assert_eq!(
            trace["steps"].as_array().unwrap().len() as u64,
            a.move_count
        );
        assert_eq!(trace["final_score"], json!(a.score));
        assert_eq!(a.action_counts.iter().sum::<u64>(), a.move_count);
        assert_eq!(a.end_reason, EndReason::GameOver);
    }

    #[test]
    fn run_writes_rows_and_resumes_without_duplicates() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = config(AgentKind::Random, dir.path());
        run(&cfg).unwrap();
        cfg.n_games = 3;
        let summary = run(&cfg).unwrap();
        assert_eq!(summary.games, 1, "only the new game is played");
        let ids = completed_games(&cfg.output).unwrap();
        assert_eq!(ids.into_iter().collect::<Vec<_>>(), vec![0, 1, 2]);
        let traces = std::fs::read_to_string(cfg.trace.unwrap()).unwrap();
        assert_eq!(traces.lines().count(), 3);
    }

    #[test]
    fn thread_cap_is_enforced() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = config(AgentKind::Random, dir.path());
        cfg.threads = 5;
        assert!(run(&cfg).unwrap_err().contains("threads"));
        assert!(!cfg.output.exists(), "nothing is written when refused");
    }

    #[test]
    fn move_limit_ends_game() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = config(AgentKind::Heuristic, dir.path());
        cfg.max_moves = 10;
        let r = play_game(&cfg, None, 0, 5).unwrap();
        assert_eq!((r.move_count, r.end_reason), (10, EndReason::MoveLimit));
    }

    #[test]
    fn shadow_labels_are_expectimax_choices_and_relabel_rows_written() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = config(AgentKind::Random, dir.path());
        cfg.shadow = Some(fast_search());
        cfg.relabel_output = Some(dir.path().join("corpus.csv"));
        cfg.max_moves = 30;
        let r = play_game(&cfg, None, 0, 9).unwrap();
        let teacher = Expectimax::new(fast_search());
        assert_eq!(r.relabelled.len() as u64, r.move_count);
        for (board, label) in &r.relabelled {
            assert_eq!(teacher.select_move(board).unwrap().0 as u8, *label);
        }
        cfg.n_games = 1;
        cfg.threads = 1;
        run(&cfg).unwrap();
        let rows = std::fs::read_to_string(dir.path().join("corpus.csv")).unwrap();
        assert_eq!(rows.lines().count() as u64, 1 + 30);
        let meta = std::fs::read_to_string(dir.path().join("corpus.metadata.csv")).unwrap();
        assert_eq!(meta.lines().count() as u64, 1 + 30);
    }

    #[test]
    fn self_labelled_expectimax_labels_equal_its_moves() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = config(AgentKind::Expectimax(fast_search()), dir.path());
        cfg.shadow = Some(fast_search());
        cfg.relabel_output = Some(dir.path().join("corpus.csv"));
        cfg.max_moves = 40;
        let r = play_game(&cfg, None, 0, 21).unwrap();
        let trace: Value = serde_json::from_str(r.trace_line.as_ref().unwrap()).unwrap();
        let actions: Vec<u8> = trace["steps"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["action"].as_u64().unwrap() as u8)
            .collect();
        let labels: Vec<u8> = r.relabelled.iter().map(|(_, l)| *l).collect();
        assert_eq!(actions, labels);
        let teacher = Expectimax::new(fast_search());
        for (board, label) in &r.relabelled {
            assert_eq!(teacher.select_move(board).unwrap().0 as u8, *label);
        }
    }

    #[test]
    fn epsilon_exploration_is_seeded() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = config(AgentKind::Heuristic, dir.path());
        cfg.epsilon = 0.1;
        cfg.max_moves = 200;
        let a = play_game(&cfg, None, 1, 42).unwrap();
        let b = play_game(&cfg, None, 1, 42).unwrap();
        assert_eq!(a.trace_line, b.trace_line);
        assert!(a.trace_line.unwrap().contains("\"explored\":true"));
    }

    #[test]
    fn unwritable_trace_fails_before_playing() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = config(AgentKind::Random, dir.path());
        cfg.trace = Some(dir.path().join("missing-dir/trace.jsonl"));
        assert!(run(&cfg).is_err());
    }
}
