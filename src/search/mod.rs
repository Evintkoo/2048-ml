//! High-score search agents. The bitboard is an internal, proven-equal copy of the game rules
//! used only to look ahead; real games are always played by `game_engine`.

pub mod bitboard;
pub mod expectimax;

use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum SearchError {
    /// 4-bit cells hold tile exponents up to 15 (32,768); 65,536 and above cannot be represented.
    #[error("tile {0} cannot be represented in a 4-bit cell (maximum 32768)")]
    UnrepresentableTile(u32),
    #[error("tile at index {index} is not zero or a power of two: {value}")]
    InvalidTile { index: usize, value: u32 },
    #[error("no valid moves on terminal board")]
    NoValidMoves,
}
