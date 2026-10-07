//! Emit seeded random-play traces from the engine as JSON lines for replay by the
//! independent oracle:
//! `game_trace <first_seed> <n_games> [max_moves] [random|heuristic] > trace.jsonl; python3 scripts/game_oracle.py replay trace.jsonl`.
//!
//! The random chooser is a ChaCha8 stream private to this example; the heuristic chooser is the
//! repository's `HeuristicPolicy` and reaches much larger tiles and longer games. The engine owns spawning.

use game2048_ml::game_engine::{Direction, RawBoardState};
use game2048_ml::policy::HeuristicPolicy;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use serde_json::json;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let first: u64 = args.get(1).map_or(1, |v| v.parse().expect("first seed"));
    let games: u64 = args.get(2).map_or(10, |v| v.parse().expect("game count"));
    let max_moves: u64 = args.get(3).map_or(1000, |v| v.parse().expect("max moves"));
    let heuristic = args.get(4).is_some_and(|v| v == "heuristic");
    for seed in first..first + games {
        let (mut board, mut rng) = RawBoardState::with_seed(seed, 0.1).unwrap();
        let mut chooser = ChaCha8Rng::seed_from_u64(seed ^ 0x9e37_79b9_7f4a_7c15);
        let initial = board.grid;
        let mut steps = Vec::new();
        while !board.is_game_over() && board.move_count < max_moves {
            let mask_before = board.valid_mask();
            let valid = board.get_valid_moves();
            let direction: Direction = if heuristic {
                HeuristicPolicy.select_move(&board).unwrap()
            } else {
                valid[chooser.gen_range(0..valid.len())]
            };
            let result = board.execute_move(direction).unwrap();
            let after_move = board.grid;
            let spawn = board.spawn_tile(&mut rng, 0.1).unwrap();
            steps.push(json!({
                "action": direction as u8,
                "mask_before": mask_before,
                "after_move": after_move,
                "gain": result.score_gained,
                "score": board.score,
                "spawn_index": spawn.map(|(i, _)| i),
                "spawn_value": spawn.map(|(_, v)| v),
                "after_spawn": board.grid,
                "game_over_after": board.is_game_over(),
            }));
        }
        let ended_by = if board.is_game_over() {
            "terminal"
        } else {
            "move_cap"
        };
        println!(
            "{}",
            json!({"seed": seed, "initial": initial, "steps": steps, "final_score": board.score,
                   "final_board": board.grid, "ended_by": ended_by})
        );
    }
}
