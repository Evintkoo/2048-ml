//! Expectimax over bitboards: max nodes over the player's legal moves, chance nodes over every
//! empty cell × {2, 4} spawn, a probability cut-off and a per-root-move transposition cache.
//! Leaves are scored by the row/column evaluation in `bitboard::Tables`.

use super::bitboard::{Bitboard, Tables};
use super::SearchError;
use crate::game_engine::{Direction, RawBoardState};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

/// Multiply-xorshift hasher for u64 board keys (the default SipHash dominated search time).
#[derive(Default)]
struct BoardHasher(u64);

impl Hasher for BoardHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0.rotate_left(8) ^ b as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        }
    }
    fn write_u64(&mut self, x: u64) {
        let h = (x ^ (x >> 31)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        self.0 = h ^ (h >> 29);
    }
}

type BoardMap = HashMap<u64, (u32, f64), BuildHasherDefault<BoardHasher>>;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum DepthRule {
    /// Always search this many player moves below the root move.
    Fixed { depth: u32 },
    /// `max(min, distinct_tiles - k)`: deeper as the board gets more varied.
    DistinctTilesMinus { k: u32, min: u32 },
}

impl DepthRule {
    pub fn depth_for(self, board: Bitboard) -> u32 {
        match self {
            DepthRule::Fixed { depth } => depth,
            DepthRule::DistinctTilesMinus { k, min } => {
                board.distinct_tiles().saturating_sub(k).max(min)
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExpectimaxConfig {
    /// Chance branches whose probability falls below this are scored by the evaluation.
    pub prob_cutoff: f64,
    pub depth_rule: DepthRule,
    pub spawn_prob_4: f64,
    /// Share one transposition cache across the root moves of a decision (faster; values become
    /// slightly path-dependent through the probability cut-off). Off by default.
    #[serde(default)]
    pub shared_cache: bool,
}

impl Default for ExpectimaxConfig {
    fn default() -> Self {
        Self {
            prob_cutoff: 1e-4,
            depth_rule: DepthRule::DistinctTilesMinus { k: 2, min: 3 },
            spawn_prob_4: 0.1,
            shared_cache: false,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct SearchStats {
    pub depth: u32,
    pub nodes: u64,
    pub cache_hits: u64,
    /// Root value per direction (Up, Down, Left, Right); `None` when the move is illegal.
    pub values: [Option<f64>; 4],
}

pub struct Expectimax {
    config: ExpectimaxConfig,
    tables: &'static Tables,
}

struct Search<'a> {
    tables: &'a Tables,
    config: &'a ExpectimaxConfig,
    depth_limit: u32,
    depth: u32,
    nodes: u64,
    cache_hits: u64,
    cache: BoardMap,
}

impl Search<'_> {
    fn chance(&mut self, board: Bitboard, prob: f64) -> f64 {
        if prob < self.config.prob_cutoff || self.depth >= self.depth_limit {
            return board.heuristic(self.tables);
        }
        if let Some(&(depth, value)) = self.cache.get(&board.0) {
            if depth <= self.depth {
                self.cache_hits += 1;
                return value;
            }
        }
        let empty_mask = board.empty_mask();
        let empties = empty_mask.count_ones();
        if empties == 0 {
            return board.heuristic(self.tables);
        }
        let p4 = self.config.spawn_prob_4;
        let cell_prob = prob / empties as f64;
        let mut total = 0.0;
        let mut bits = empty_mask;
        while bits != 0 {
            let shift = bits.trailing_zeros();
            bits &= bits - 1;
            let two = Bitboard(board.0 | (1_u64 << shift));
            let four = Bitboard(board.0 | (2_u64 << shift));
            total += (1.0 - p4) * self.max_node(two, cell_prob * (1.0 - p4));
            total += p4 * self.max_node(four, cell_prob * p4);
        }
        let value = total / empties as f64;
        self.cache.insert(board.0, (self.depth, value));
        value
    }

    /// Best value over legal moves; 0 when none is legal (game over).
    fn max_node(&mut self, board: Bitboard, prob: f64) -> f64 {
        let mut best = 0.0_f64;
        self.depth += 1;
        for next in board.all_moves(self.tables) {
            if next != board {
                self.nodes += 1;
                best = best.max(self.chance(next, prob));
            }
        }
        self.depth -= 1;
        best
    }
}

impl Expectimax {
    pub fn new(config: ExpectimaxConfig) -> Self {
        Self {
            config,
            tables: Tables::global(),
        }
    }

    pub fn config(&self) -> &ExpectimaxConfig {
        &self.config
    }

    /// Root values for every direction at a given depth limit.
    fn root(&self, board: Bitboard, depth_limit: u32) -> SearchStats {
        let mut stats = SearchStats {
            depth: depth_limit,
            ..SearchStats::default()
        };
        let mut shared = BoardMap::default();
        for direction in Direction::ALL {
            let (next, _) = board.apply(direction, self.tables);
            if next == board {
                continue;
            }
            let mut search = Search {
                tables: self.tables,
                config: &self.config,
                depth_limit,
                depth: 0,
                nodes: 1,
                cache_hits: 0,
                cache: if self.config.shared_cache {
                    std::mem::take(&mut shared)
                } else {
                    BoardMap::default()
                },
            };
            let value = search.chance(next, 1.0) + 1e-6;
            stats.nodes += search.nodes;
            stats.cache_hits += search.cache_hits;
            stats.values[direction as usize] = Some(value);
            if self.config.shared_cache {
                shared = search.cache;
            }
        }
        stats
    }

    /// Highest-value legal move; ties go to the lowest direction index (Up, Down, Left, Right).
    pub fn select_move(
        &self,
        board: &RawBoardState,
    ) -> Result<(Direction, SearchStats), SearchError> {
        let bitboard = Bitboard::try_from_grid(&board.grid)?;
        let stats = self.root(bitboard, self.config.depth_rule.depth_for(bitboard));
        let mut best: Option<(Direction, f64)> = None;
        for direction in Direction::ALL {
            if let Some(value) = stats.values[direction as usize] {
                if best.map_or(true, |(_, b)| value > b) {
                    best = Some((direction, value));
                }
            }
        }
        best.map(|(direction, _)| (direction, stats))
            .ok_or(SearchError::NoValidMoves)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::bitboard::row_heuristic;
    use rand::Rng;

    /// Mid-game boards reached by seeded random play.
    fn played_board(seed: u64) -> RawBoardState {
        let (mut board, mut rng) = RawBoardState::with_seed(seed, 0.1).unwrap();
        let moves = rng.gen_range(20..200);
        for _ in 0..moves {
            let valid = board.get_valid_moves();
            if valid.is_empty() {
                break;
            }
            let d = valid[rng.gen_range(0..valid.len())];
            board.execute_move(d).unwrap();
            board.spawn_tile(&mut rng, 0.1).unwrap();
        }
        board
    }

    /// Independent evaluation from the grid: rows and columns through `row_heuristic`.
    fn reference_heuristic(grid: &[u32; 16]) -> f64 {
        let e = |v: u32| if v == 0 { 0 } else { v.trailing_zeros() };
        let mut total = 0.0;
        for r in 0..4 {
            total += row_heuristic([0, 1, 2, 3].map(|c| e(grid[r * 4 + c])));
            total += row_heuristic([0, 1, 2, 3].map(|c| e(grid[c * 4 + r])));
        }
        total
    }

    /// Reference depth-1 expectimax on the game engine: move, every spawn, best reply, evaluate.
    /// No bitboard moves, no cache, no cut-off.
    fn reference_values(board: &RawBoardState) -> [Option<f64>; 4] {
        let mut values = [None; 4];
        for d in board.get_valid_moves() {
            let mut after = *board;
            after.execute_move(d).unwrap();
            let empties: Vec<usize> = (0..16).filter(|&i| after.grid[i] == 0).collect();
            let mut total = 0.0;
            for &i in &empties {
                for (tile, weight) in [(2_u32, 0.9), (4, 0.1)] {
                    let mut spawned = after;
                    spawned.grid[i] = tile;
                    let best = spawned
                        .get_valid_moves()
                        .into_iter()
                        .map(|d2| {
                            let mut reply = spawned;
                            reply.execute_move(d2).unwrap();
                            reference_heuristic(&reply.grid)
                        })
                        .fold(0.0_f64, f64::max);
                    total += weight * best;
                }
            }
            values[d as usize] = Some(total / empties.len() as f64 + 1e-6);
        }
        values
    }

    #[test]
    fn depth_one_values_equal_engine_reference() {
        let search = Expectimax::new(ExpectimaxConfig {
            prob_cutoff: 0.0,
            depth_rule: DepthRule::Fixed { depth: 1 },
            spawn_prob_4: 0.1,
            shared_cache: false,
        });
        for seed in 0..200 {
            let board = played_board(seed);
            if board.is_game_over() {
                continue;
            }
            let (_, stats) = search.select_move(&board).unwrap();
            let expected = reference_values(&board);
            for (d, pair) in stats.values.iter().zip(expected).enumerate() {
                match (*pair.0, pair.1) {
                    (Some(a), Some(b)) => {
                        assert!(
                            (a - b).abs() <= 1e-9 * b.abs().max(1.0),
                            "seed {seed} dir {d}: {a} vs {b}"
                        )
                    }
                    (None, None) => {}
                    other => panic!("seed {seed} dir {d}: legality differs {other:?}"),
                }
            }
        }
    }

    #[test]
    fn chosen_moves_are_legal() {
        let search = Expectimax::new(ExpectimaxConfig {
            depth_rule: DepthRule::Fixed { depth: 2 },
            ..ExpectimaxConfig::default()
        });
        for seed in 1_000..2_000 {
            let board = played_board(seed);
            if board.is_game_over() {
                continue;
            }
            let (d, _) = search.select_move(&board).unwrap();
            assert!(board.would_change(d), "seed {seed}: illegal {d:?}");
        }
    }

    #[test]
    fn search_is_deterministic() {
        let search = Expectimax::new(ExpectimaxConfig::default());
        for seed in 2_000..2_020 {
            let board = played_board(seed);
            if board.is_game_over() {
                continue;
            }
            let a = search.select_move(&board).unwrap();
            let b = search.select_move(&board).unwrap();
            assert_eq!(a.0, b.0);
            assert_eq!(a.1.values, b.1.values);
        }
    }

    #[test]
    fn two_legal_moves_choose_one_of_them() {
        // Full board except the top-left cell, with no equal neighbours: only Left and Up move.
        let grid = [
            0, 4, 2, 4, //
            4, 2, 4, 2, //
            2, 4, 2, 4, //
            4, 2, 4, 2,
        ];
        let board = RawBoardState::from_grid(grid).unwrap();
        let legal = board.get_valid_moves();
        assert_eq!(legal, vec![Direction::Up, Direction::Left]);
        let (d, _) = Expectimax::new(ExpectimaxConfig::default())
            .select_move(&board)
            .unwrap();
        assert!(legal.contains(&d));
    }

    #[test]
    fn terminal_board_has_no_move() {
        let grid = [2, 4, 2, 4, 4, 2, 4, 2, 2, 4, 2, 4, 4, 2, 4, 2];
        let board = RawBoardState::from_grid(grid).unwrap();
        assert_eq!(
            Expectimax::new(ExpectimaxConfig::default())
                .select_move(&board)
                .unwrap_err(),
            SearchError::NoValidMoves
        );
    }

    #[test]
    fn depth_rule_grows_with_distinct_tiles() {
        let rule = DepthRule::DistinctTilesMinus { k: 2, min: 3 };
        let mut grid = [0_u32; 16];
        for (i, cell) in grid.iter_mut().enumerate().take(8) {
            *cell = 2 << i; // 8 distinct tiles
        }
        let b = Bitboard::try_from_grid(&grid).unwrap();
        assert_eq!(rule.depth_for(b), 6);
        assert_eq!(rule.depth_for(Bitboard(0)), 3);
    }
}
