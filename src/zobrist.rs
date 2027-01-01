//! Deterministic Zobrist keys.

use crate::types::{Color, Piece, Square};

// SplitMix64 finalizer; deterministic Zobrist key source
const fn splitmix64(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

// Side-to-move Zobrist key, present when White moves
pub(crate) const SIDE_KEY: u64 = splitmix64(0x9E37_79B9_7F4A_7C15);

// Piece-square Zobrist key
pub(crate) fn piece_key(piece: Piece, square: Square) -> u64 {
    let index = ((piece.color.index() * 14 + piece.kind.index()) * 81 + square.index()) as u64;
    splitmix64(0xA076_1D64_78BD_642F ^ index)
}

// Hand-count Zobrist key
pub(crate) fn hand_key(color: Color, hand_index: usize, count: u8) -> u64 {
    let index = ((color.index() * 7 + hand_index) * 64 + usize::from(count)) as u64;
    splitmix64(0xE703_7ED1_A0B4_28DB ^ index)
}
