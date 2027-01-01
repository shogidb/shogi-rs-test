//! Piece attack squares and reverse square-attack detection.

use crate::position::Position;
use crate::types::{Color, Piece, PieceKind, Square, square_bit};

// Attacked squares from one piece; slider rays stop at the first
// occupied square, inclusive; allocation-free
pub(crate) struct AttackSquares {
    buffer: [Square; 32],
    len: usize,
    next: usize,
}

impl Iterator for AttackSquares {
    type Item = Square;

    // Next attacked square
    fn next(&mut self) -> Option<Square> {
        if self.next >= self.len {
            return None;
        }
        let square = self.buffer[self.next];
        self.next += 1;
        Some(square)
    }
}

// Step and slide offsets; second component counts forward steps
type Offsets = &'static [(i8, i8)];

// Forward step and slide squares of one piece
pub(crate) fn attacks_from(from: Square, piece: Piece, occupied: u128) -> AttackSquares {
    let (steps, slides): (Offsets, Offsets) = match piece.kind {
        PieceKind::Pawn => (&[(0, 1)], &[]),
        PieceKind::Lance => (&[], &[(0, 1)]),
        PieceKind::Knight => (&[(-1, 2), (1, 2)], &[]),
        PieceKind::Silver => (&[(-1, 1), (0, 1), (1, 1), (-1, -1), (1, -1)], &[]),
        PieceKind::Gold
        | PieceKind::PromPawn
        | PieceKind::PromLance
        | PieceKind::PromKnight
        | PieceKind::PromSilver => (&[(-1, 1), (0, 1), (1, 1), (-1, 0), (1, 0), (0, -1)], &[]),
        PieceKind::Bishop => (&[], &[(-1, -1), (1, -1), (-1, 1), (1, 1)]),
        PieceKind::Rook => (&[], &[(0, -1), (0, 1), (-1, 0), (1, 0)]),
        PieceKind::King => (
            &[
                (-1, -1),
                (0, -1),
                (1, -1),
                (-1, 0),
                (1, 0),
                (-1, 1),
                (0, 1),
                (1, 1),
            ],
            &[],
        ),
        PieceKind::Horse => (
            &[(0, -1), (0, 1), (-1, 0), (1, 0)],
            &[(-1, -1), (1, -1), (-1, 1), (1, 1)],
        ),
        PieceKind::Dragon => (
            &[(-1, -1), (1, -1), (-1, 1), (1, 1)],
            &[(0, -1), (0, 1), (-1, 0), (1, 0)],
        ),
    };
    let forward = piece.color.forward();
    let mut squares = AttackSquares {
        buffer: [from; 32],
        len: 0,
        next: 0,
    };
    // Step moves
    for &(df, forward_steps) in steps {
        let file = i16::from(from.file) + i16::from(df);
        let rank = i16::from(from.rank) + i16::from(forward_steps * forward);
        if let (Ok(file), Ok(rank)) = (u8::try_from(file), u8::try_from(rank))
            && let Some(square) = Square::new(file, rank)
        {
            squares.buffer[squares.len] = square;
            squares.len += 1;
        }
    }
    // Sliding rays, truncated at the first occupied square
    for &(df, forward_steps) in slides {
        let mut file = i16::from(from.file);
        let mut rank = i16::from(from.rank);
        loop {
            file += i16::from(df);
            rank += i16::from(forward_steps * forward);
            let (Ok(f), Ok(r)) = (u8::try_from(file), u8::try_from(rank)) else {
                break;
            };
            let Some(square) = Square::new(f, r) else {
                break;
            };
            squares.buffer[squares.len] = square;
            squares.len += 1;
            if occupied & square_bit(square.index()) != 0 {
                break;
            }
        }
    }
    squares
}

// Step attacker test: piece of `by` at target minus (df, dr);
// the king counts as an attacker only when `include_king`
fn attacked_by_step(
    position: &Position,
    target: Square,
    by: Color,
    df: i16,
    dr: i16,
    kinds: &[PieceKind],
    include_king: bool,
) -> bool {
    let file = i16::from(target.file) - df;
    let rank = i16::from(target.rank) - dr;
    let (Ok(file), Ok(rank)) = (u8::try_from(file), u8::try_from(rank)) else {
        return false;
    };
    let Some(square) = Square::new(file, rank) else {
        return false;
    };
    position.piece_at(square).is_some_and(|piece| {
        piece.color == by
            && kinds.contains(&piece.kind)
            && (include_king || piece.kind != PieceKind::King)
    })
}

// Attack test on one square, king included as an attacker
pub(crate) fn is_attacked(position: &Position, target: Square, by: Color) -> bool {
    is_attacked_by(position, target, by, true)
}

// Defense test on one square: attacked by a non-king piece
// of `by`; the king defends every adjacent square, so king
// defense carries no information and is excluded here
pub(crate) fn is_defended(position: &Position, target: Square, by: Color) -> bool {
    is_attacked_by(position, target, by, false)
}

// Attack test on one square, reverse lookup from the target:
// leaper offsets plus first-occupied piece on each slider ray
pub(crate) fn is_attacked_by(
    position: &Position,
    target: Square,
    by: Color,
    include_king: bool,
) -> bool {
    use PieceKind::{
        Bishop, Dragon, Gold, Horse, King, Knight, Lance, Pawn, PromKnight, PromLance, PromPawn,
        PromSilver, Rook, Silver,
    };
    // Gold-movement kinds
    const GOLD_LIKE: &[PieceKind] = &[Gold, PromPawn, PromLance, PromKnight, PromSilver];
    let f = i16::from(by.forward());
    // Leaper offsets, attacker-to-target deltas
    let steps: [(i16, i16, &[PieceKind]); 10] = [
        (0, f, &[Pawn, Silver, King, Horse]),
        (-1, f, &[Silver, King, Dragon]),
        (1, f, &[Silver, King, Dragon]),
        (-1, 0, &[King, Horse]),
        (1, 0, &[King, Horse]),
        (0, -f, &[King, Horse]),
        (-1, -f, &[Silver, King, Dragon]),
        (1, -f, &[Silver, King, Dragon]),
        (-1, 2 * f, &[Knight]),
        (1, 2 * f, &[Knight]),
    ];
    if steps
        .iter()
        .any(|&(df, dr, kinds)| attacked_by_step(position, target, by, df, dr, kinds, include_king))
    {
        return true;
    }
    // Gold-like offsets: forward three, sides, straight back
    if [(-1, f), (0, f), (1, f), (-1, 0), (1, 0), (0, -f)]
        .iter()
        .any(|&(df, dr)| attacked_by_step(position, target, by, df, dr, GOLD_LIKE, include_king))
    {
        return true;
    }
    // Slider rays: first occupied piece decides
    for (df, dr) in [
        (-1, -1),
        (0, -1),
        (1, -1),
        (-1, 0),
        (1, 0),
        (-1, 1),
        (0, 1),
        (1, 1),
    ] {
        let mut file = i16::from(target.file);
        let mut rank = i16::from(target.rank);
        loop {
            file += df;
            rank += dr;
            let (Ok(f2), Ok(r2)) = (u8::try_from(file), u8::try_from(rank)) else {
                break;
            };
            let Some(square) = Square::new(f2, r2) else {
                break;
            };
            let Some(piece) = position.piece_at(square) else {
                continue;
            };
            if piece.color == by {
                let diagonal = df != 0 && dr != 0;
                let slides = match piece.kind {
                    Bishop | Horse => diagonal,
                    Rook | Dragon => !diagonal,
                    // Lance slides forward; attacker sits behind target
                    Lance => df == 0 && dr == -f,
                    _ => false,
                };
                if slides {
                    return true;
                }
            }
            break;
        }
    }
    false
}
