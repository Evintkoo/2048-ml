//! Play the corpus labeller itself as an agent, to measure how good its labels can be.
//! Each move is the labeller's choice: the legal move with the highest mean final score over
//! `rollouts` uniformly random continuations (`RolloutLabeler::label`, the corpus labelling rule).
//! Prints one CSV row per game: `game_id,seed,score,max_tile,move_count,game_over`.
//!
//! `rollout_teacher <first_seed> <n_games> [rollouts=100] [max_moves=1000] > teacher.csv`

use game2048_ml::game_engine::{collect_game_with, Direction, RolloutLabeler};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let first: u64 = args.get(1).map_or(1, |v| v.parse().expect("first seed"));
    let games: u64 = args.get(2).map_or(20, |v| v.parse().expect("game count"));
    let rollouts: usize = args.get(3).map_or(100, |v| v.parse().expect("rollouts"));
    let max_moves: u64 = args.get(4).map_or(1000, |v| v.parse().expect("max moves"));
    let labeler = RolloutLabeler {
        n_rollouts: rollouts,
        ..RolloutLabeler::default()
    };
    println!("game_id,seed,score,max_tile,move_count,game_over");
    for game_id in 0..games {
        let seed = first + game_id;
        let game = collect_game_with(game_id, seed, 0.1, max_moves, |board, _rng| {
            let (action, _) = labeler.label(board, seed, game_id, board.move_count)?;
            Ok(Direction::ALL[action as usize])
        })
        .expect("teacher game");
        let r = &game.result;
        println!(
            "{game_id},{seed},{},{},{},{}",
            r.final_score, r.max_tile, r.move_count, r.board.game_over
        );
    }
}
