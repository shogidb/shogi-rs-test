//! Shogi rules, SFEN, USI moves, evaluation, and search.
//!
//! Coordinates follow USI: files 1-9, ranks a-i (rank 1 is `a`, the far
//! side from Black). Black (`b` in SFEN) moves toward rank 1.

mod attacks;
mod clock;
mod eval;
mod moves;
mod position;
pub mod rules;
mod search;
pub mod strength;
mod types;
mod usi;
mod zobrist;

#[cfg(target_arch = "wasm32")]
mod wasm;

pub use position::Position;
pub use search::{MATE_SCORE, SearchResult};
pub use strength::MatchConfig;
pub use types::{Color, Error, HAND_KINDS, Move, Piece, PieceKind, STARTPOS_SFEN, Square};
pub use usi::UsiEngine;

#[cfg(target_arch = "wasm32")]
pub use wasm::WasmEngine;
