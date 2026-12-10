//! 64-bit board: cell `r * 4 + c` (row-major, as `RawBoardState::grid`) is the 4-bit tile exponent
//! at bits `4 * (r * 4 + c)`; 0 is empty, `k` is tile `2^k`. Moves use 65,536-entry row tables.

use super::SearchError;
use crate::game_engine::Direction;
use std::sync::OnceLock;

/// Largest representable exponent (tile 32,768).
pub const MAX_EXPONENT: u32 = 15;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Bitboard(pub u64);

/// Precomputed per-row results. Index = 16-bit row with column 0 in the low nibble.
pub struct Tables {
    left: Vec<u16>,
    right: Vec<u16>,
    gain_left: Vec<u32>,
    gain_right: Vec<u32>,
    /// A 32,768 + 32,768 merge happened (result saturated to exponent 15 in `left`/`right`).
    overflow_left: Vec<bool>,
    overflow_right: Vec<bool>,
    /// Board-evaluation score of a single row (summed over rows and columns).
    pub(crate) heuristic: Vec<f64>,
}

/// Evaluation weights of the public nneonneo 2048 expectimax solver.
pub mod weights {
    pub const LOST_PENALTY: f64 = 200_000.0;
    pub const MONOTONICITY_POWER: f64 = 4.0;
    pub const MONOTONICITY_WEIGHT: f64 = 47.0;
    pub const SUM_POWER: f64 = 3.5;
    pub const SUM_WEIGHT: f64 = 11.0;
    pub const MERGES_WEIGHT: f64 = 700.0;
    pub const EMPTY_WEIGHT: f64 = 270.0;
}

fn unpack(row: u16) -> [u32; 4] {
    [0, 1, 2, 3].map(|i| ((row >> (4 * i)) & 0xF) as u32)
}

fn pack(line: [u32; 4]) -> u16 {
    line.iter()
        .enumerate()
        .fold(0, |acc, (i, &e)| acc | ((e as u16) << (4 * i)))
}

fn reverse_row(row: u16) -> u16 {
    let l = unpack(row);
    pack([l[3], l[2], l[1], l[0]])
}

/// Slide one row toward column 0; each tile merges at most once. Returns (row, gain, overflow).
fn slide_line_left(line: [u32; 4]) -> ([u32; 4], u32, bool) {
    let tiles: Vec<u32> = line.into_iter().filter(|&e| e != 0).collect();
    let mut out = [0_u32; 4];
    let (mut gain, mut overflow, mut i, mut o) = (0_u32, false, 0, 0);
    while i < tiles.len() {
        if i + 1 < tiles.len() && tiles[i] == tiles[i + 1] {
            let merged = tiles[i] + 1;
            gain += 1 << merged;
            if merged > MAX_EXPONENT {
                overflow = true;
            }
            out[o] = merged.min(MAX_EXPONENT);
            i += 2;
        } else {
            out[o] = tiles[i];
            i += 1;
        }
        o += 1;
    }
    (out, gain, overflow)
}

pub(crate) fn row_heuristic(line: [u32; 4]) -> f64 {
    use weights::*;
    let (mut sum, mut empty, mut merges, mut prev, mut counter) = (0.0, 0_u32, 0_u32, 0_u32, 0_u32);
    for &rank in &line {
        sum += (rank as f64).powf(SUM_POWER);
        if rank == 0 {
            empty += 1;
        } else {
            if prev == rank {
                counter += 1;
            } else if counter > 0 {
                merges += 1 + counter;
                counter = 0;
            }
            prev = rank;
        }
    }
    if counter > 0 {
        merges += 1 + counter;
    }
    let (mut mono_left, mut mono_right) = (0.0, 0.0);
    for i in 1..4 {
        let (a, b) = (line[i - 1] as f64, line[i] as f64);
        if a > b {
            mono_left += a.powf(MONOTONICITY_POWER) - b.powf(MONOTONICITY_POWER);
        } else {
            mono_right += b.powf(MONOTONICITY_POWER) - a.powf(MONOTONICITY_POWER);
        }
    }
    LOST_PENALTY + EMPTY_WEIGHT * empty as f64 + MERGES_WEIGHT * merges as f64
        - MONOTONICITY_WEIGHT * f64::min(mono_left, mono_right)
        - SUM_WEIGHT * sum
}

impl Tables {
    pub fn build() -> Self {
        let n = 1 << 16;
        let mut t = Tables {
            left: vec![0; n],
            right: vec![0; n],
            gain_left: vec![0; n],
            gain_right: vec![0; n],
            overflow_left: vec![false; n],
            overflow_right: vec![false; n],
            heuristic: vec![0.0; n],
        };
        for row in 0..n {
            let row16 = row as u16;
            let line = unpack(row16);
            let (out, gain, overflow) = slide_line_left(line);
            t.left[row] = pack(out);
            t.gain_left[row] = gain;
            t.overflow_left[row] = overflow;
            t.heuristic[row] = row_heuristic(line);
            let reversed = reverse_row(row16);
            let (rout, rgain, roverflow) = slide_line_left(unpack(reversed));
            t.right[row] = reverse_row(pack(rout));
            t.gain_right[row] = rgain;
            t.overflow_right[row] = roverflow;
        }
        t
    }

    /// Process-wide tables, built once (about 2 MB).
    pub fn global() -> &'static Tables {
        static TABLES: OnceLock<Tables> = OnceLock::new();
        TABLES.get_or_init(Tables::build)
    }
}

impl Bitboard {
    pub fn try_from_grid(grid: &[u32; 16]) -> Result<Self, SearchError> {
        let mut bits = 0_u64;
        for (index, &value) in grid.iter().enumerate() {
            if value == 0 {
                continue;
            }
            if !value.is_power_of_two() || value == 1 {
                return Err(SearchError::InvalidTile { index, value });
            }
            let exponent = value.trailing_zeros();
            if exponent > MAX_EXPONENT {
                return Err(SearchError::UnrepresentableTile(value));
            }
            bits |= (exponent as u64) << (4 * index);
        }
        Ok(Bitboard(bits))
    }

    pub fn to_grid(self) -> [u32; 16] {
        let mut grid = [0_u32; 16];
        for (index, cell) in grid.iter_mut().enumerate() {
            let e = (self.0 >> (4 * index)) & 0xF;
            *cell = if e == 0 { 0 } else { 1 << e };
        }
        grid
    }

    #[inline]
    pub fn exponent(self, index: usize) -> u32 {
        ((self.0 >> (4 * index)) & 0xF) as u32
    }

    /// Swap cell (r, c) with (c, r).
    #[inline]
    pub fn transpose(self) -> Bitboard {
        let x = self.0;
        let a1 = x & 0xF0F0_0F0F_F0F0_0F0F;
        let a2 = x & 0x0000_F0F0_0000_F0F0;
        let a3 = x & 0x0F0F_0000_0F0F_0000;
        let a = a1 | (a2 << 12) | (a3 >> 12);
        let b1 = a & 0xFF00_FF00_00FF_00FF;
        let b2 = a & 0x00FF_00FF_0000_0000;
        let b3 = a & 0x0000_0000_FF00_FF00;
        Bitboard(b1 | (b2 >> 24) | (b3 << 24))
    }

    #[inline]
    fn rows_apply(self, result: &[u16], gains: &[u32], overflow: &[bool]) -> (Bitboard, u64, bool) {
        let (mut out, mut gain, mut over) = (0_u64, 0_u64, false);
        for r in 0..4 {
            let row = ((self.0 >> (16 * r)) & 0xFFFF) as usize;
            out |= (result[row] as u64) << (16 * r);
            gain += gains[row] as u64;
            over |= overflow[row];
        }
        (Bitboard(out), gain, over)
    }

    fn apply_full(self, direction: Direction, t: &Tables) -> (Bitboard, u64, bool) {
        match direction {
            Direction::Left => self.rows_apply(&t.left, &t.gain_left, &t.overflow_left),
            Direction::Right => self.rows_apply(&t.right, &t.gain_right, &t.overflow_right),
            Direction::Up => {
                let (b, g, o) =
                    self.transpose()
                        .rows_apply(&t.left, &t.gain_left, &t.overflow_left);
                (b.transpose(), g, o)
            }
            Direction::Down => {
                let (b, g, o) =
                    self.transpose()
                        .rows_apply(&t.right, &t.gain_right, &t.overflow_right);
                (b.transpose(), g, o)
            }
        }
    }

    /// Search move: a 32,768 + 32,768 merge saturates at 32,768 (gain still counted).
    /// The board is unchanged (same value) when the move is illegal.
    #[inline]
    pub fn apply(self, direction: Direction, t: &Tables) -> (Bitboard, u64) {
        let (b, g, _) = self.apply_full(direction, t);
        (b, g)
    }

    /// Exact move: errors when the result would need a 65,536 tile.
    pub fn apply_checked(
        self,
        direction: Direction,
        t: &Tables,
    ) -> Result<(Bitboard, u64), SearchError> {
        let (b, g, overflow) = self.apply_full(direction, t);
        if overflow {
            Err(SearchError::UnrepresentableTile(65_536))
        } else {
            Ok((b, g))
        }
    }

    /// Bit `4 * i` is set for every empty cell `i` (the lowest bit of each empty nibble).
    #[inline]
    pub fn empty_mask(self) -> u64 {
        let mut x = self.0;
        x |= x >> 2;
        x |= x >> 1;
        !x & 0x1111_1111_1111_1111
    }

    /// Boards after Up, Down, Left, Right (unchanged value when a move is illegal); one transpose.
    #[inline]
    pub fn all_moves(self, t: &Tables) -> [Bitboard; 4] {
        let rows = |b: Bitboard, result: &[u16]| -> Bitboard {
            let mut out = 0_u64;
            for r in 0..4 {
                out |= (result[((b.0 >> (16 * r)) & 0xFFFF) as usize] as u64) << (16 * r);
            }
            Bitboard(out)
        };
        let tr = self.transpose();
        [
            rows(tr, &t.left).transpose(),
            rows(tr, &t.right).transpose(),
            rows(self, &t.left),
            rows(self, &t.right),
        ]
    }

    #[inline]
    pub fn empty_count(self) -> u32 {
        (0..16).filter(|&i| self.exponent(i) == 0).count() as u32
    }

    /// Number of distinct non-empty tile values.
    #[inline]
    pub fn distinct_tiles(self) -> u32 {
        let mut seen = 0_u32;
        for i in 0..16 {
            let e = self.exponent(i);
            if e != 0 {
                seen |= 1 << e;
            }
        }
        seen.count_ones()
    }

    /// Sum of the row heuristic over the 4 rows and 4 columns.
    #[inline]
    pub fn heuristic(self, t: &Tables) -> f64 {
        let rows = |b: u64| -> f64 {
            (0..4)
                .map(|r| t.heuristic[((b >> (16 * r)) & 0xFFFF) as usize])
                .sum()
        };
        rows(self.0) + rows(self.transpose().0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_engine::RawBoardState;
    use rand::{Rng, SeedableRng};
    use rand_chacha::ChaCha8Rng;

    /// Half the boards use small exponents (many empties and merges), half the full range.
    fn random_grid(rng: &mut ChaCha8Rng) -> [u32; 16] {
        let max_exp = if rng.gen_bool(0.5) { 4 } else { MAX_EXPONENT };
        let mut grid = [0_u32; 16];
        for cell in &mut grid {
            let e = rng.gen_range(0..=max_exp);
            *cell = if e == 0 { 0 } else { 1 << e };
        }
        grid
    }

    #[test]
    fn roundtrip_grid_bitboard() {
        let mut rng = ChaCha8Rng::seed_from_u64(11);
        for _ in 0..100_000 {
            let g = random_grid(&mut rng);
            assert_eq!(Bitboard::try_from_grid(&g).unwrap().to_grid(), g);
        }
    }

    #[test]
    fn transpose_swaps_rows_and_columns() {
        let mut rng = ChaCha8Rng::seed_from_u64(12);
        for _ in 0..10_000 {
            let g = random_grid(&mut rng);
            let t = Bitboard::try_from_grid(&g).unwrap().transpose().to_grid();
            for r in 0..4 {
                for c in 0..4 {
                    assert_eq!(t[c * 4 + r], g[r * 4 + c]);
                }
            }
        }
    }

    /// H1: the bitboard equals the game engine on 10^6 seeded boards x 4 directions.
    #[test]
    fn bitboard_moves_equal_game_engine() {
        let t = Tables::global();
        let mut rng = ChaCha8Rng::seed_from_u64(13);
        let (mut checked, mut overflows) = (0_u64, 0_u64);
        for _ in 0..1_000_000 {
            let g = random_grid(&mut rng);
            let bb = Bitboard::try_from_grid(&g).unwrap();
            for d in Direction::ALL {
                let mut engine = RawBoardState::from_grid(g).unwrap();
                let result = engine.execute_move(d).unwrap();
                match bb.apply_checked(d, t) {
                    Ok((next, gain)) => {
                        assert_eq!(next.to_grid(), engine.grid, "grid {g:?} {d:?}");
                        assert_eq!(gain, result.score_gained, "gain {g:?} {d:?}");
                        assert_eq!(next != bb, result.changed, "changed {g:?} {d:?}");
                        checked += 1;
                    }
                    Err(SearchError::UnrepresentableTile(_)) => {
                        assert!(engine.grid.contains(&65_536), "false overflow {g:?} {d:?}");
                        overflows += 1;
                    }
                    Err(e) => panic!("unexpected {e}"),
                }
            }
        }
        assert!(checked > 3_900_000, "too few exact comparisons: {checked}");
        assert!(
            overflows > 0,
            "the 65,536 overflow path was never exercised"
        );
    }

    #[test]
    fn merge_rules_and_gains() {
        let t = Tables::global();
        let mut g = [0_u32; 16];
        g[..4].copy_from_slice(&[2, 2, 4, 4]);
        let (b, gain) = Bitboard::try_from_grid(&g)
            .unwrap()
            .apply(Direction::Left, t);
        assert_eq!(&b.to_grid()[..4], &[4, 8, 0, 0]);
        assert_eq!(gain, 12);
        g[..4].copy_from_slice(&[2, 2, 2, 2]);
        let (b, gain) = Bitboard::try_from_grid(&g)
            .unwrap()
            .apply(Direction::Left, t);
        assert_eq!(&b.to_grid()[..4], &[4, 4, 0, 0]);
        assert_eq!(gain, 8);
    }

    #[test]
    fn tile_65536_is_unrepresentable() {
        let mut g = [0_u32; 16];
        g[0] = 65_536;
        assert_eq!(
            Bitboard::try_from_grid(&g),
            Err(SearchError::UnrepresentableTile(65_536))
        );
    }

    #[test]
    fn empty_mask_and_all_moves_agree_with_slow_paths() {
        let t = Tables::global();
        let mut rng = ChaCha8Rng::seed_from_u64(14);
        for _ in 0..200_000 {
            let b = Bitboard::try_from_grid(&random_grid(&mut rng)).unwrap();
            let mask = b.empty_mask();
            for i in 0..16 {
                assert_eq!(mask >> (4 * i) & 1 == 1, b.exponent(i) == 0);
            }
            assert_eq!(mask.count_ones(), b.empty_count());
            let all = b.all_moves(t);
            for d in Direction::ALL {
                assert_eq!(all[d as usize], b.apply(d, t).0);
            }
        }
    }

    #[test]
    fn counts_empty_and_distinct() {
        let mut g = [0_u32; 16];
        g[0] = 2;
        g[1] = 2;
        g[5] = 8;
        let b = Bitboard::try_from_grid(&g).unwrap();
        assert_eq!(b.empty_count(), 13);
        assert_eq!(b.distinct_tiles(), 2);
    }
}
