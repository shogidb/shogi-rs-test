//! Position state, SFEN conversion, incremental hashes, and move application.

use crate::attacks;
use crate::eval::{compute_eval_black, signed_eval, signed_hand_eval};
use crate::types::{
    Color, Error, HAND_KINDS, Move, Piece, PieceKind, STARTPOS_SFEN, Square, square_bit,
};
use crate::zobrist::{SIDE_KEY, hand_key, piece_key};

// Piece-set legality of a parsed position: exactly one king per
// side, and board plus hand counts within the set per base kind.
fn validate_piece_set(position: &Position) -> Option<Error> {
    for color in [Color::Black, Color::White] {
        if position.kings[color.index()].is_none() {
            return Some(Error::InvalidSfen("missing king".to_owned()));
        }
    }
    let mut kings = [0u32; 2];
    let mut counts = [[0u32; 14]; 2];
    for piece in position.board.iter().flatten() {
        counts[piece.color.index()][piece.kind.index()] += 1;
    }
    for color in [Color::Black, Color::White] {
        kings[color.index()] += counts[color.index()][PieceKind::King.index()];
        for kind in HAND_KINDS {
            let hand =
                position.hands[color.index()][kind.hand_index().expect("droppable kind")] as u32;
            counts[color.index()][kind.index()] += hand;
        }
    }
    if kings[0] != 1 || kings[1] != 1 {
        return Some(Error::InvalidSfen(
            "kings must appear exactly once per side".to_owned(),
        ));
    }
    let limits: [(PieceKind, u32); 7] = [
        (PieceKind::Pawn, 18),
        (PieceKind::Lance, 4),
        (PieceKind::Knight, 4),
        (PieceKind::Silver, 4),
        (PieceKind::Gold, 4),
        (PieceKind::Bishop, 2),
        (PieceKind::Rook, 2),
    ];
    for (kind, limit) in limits {
        if counts[0][kind.index()] > limit || counts[1][kind.index()] > limit {
            return Some(Error::InvalidSfen(format!(
                "more than {limit} {} pieces",
                kind.letter()
            )));
        }
    }
    None
}

// Position: board, hands, side to move, move number, plus incremental
// Zobrist hash, Black-perspective evaluation, king squares, and u128
// bitboards (occupied, per-color, unpromoted pawns for nifu,
// major pieces for mobility)
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Position {
    pub(crate) board: [Option<Piece>; 81],
    pub(crate) hands: [[u8; 7]; 2],
    pub(crate) turn: Color,
    pub(crate) move_number: u32,
    hash: u64,
    pub(crate) eval_black: i32,
    pub(crate) kings: [Option<Square>; 2],
    pub(crate) occupied: u128,
    pub(crate) by_color: [u128; 2],
    pub(crate) pawns: [u128; 2],
    pub(crate) majors: [u128; 2],
}

impl Position {
    // Initial position
    pub fn startpos() -> Self {
        Self::from_sfen(STARTPOS_SFEN).expect("startpos SFEN is valid")
    }

    // Side to move
    pub fn turn(&self) -> Color {
        self.turn
    }

    // Move number
    pub fn move_number(&self) -> u32 {
        self.move_number
    }

    // Piece on square
    pub fn piece_at(&self, square: Square) -> Option<Piece> {
        self.board[square.index()]
    }

    // Hand count of one kind
    pub fn hand_count(&self, color: Color, kind: PieceKind) -> u8 {
        kind.hand_index()
            .map_or(0, |index| self.hands[color.index()][index])
    }

    // SFEN parse
    pub fn from_sfen(text: &str) -> Result<Self, Error> {
        let invalid = || Error::InvalidSfen(text.to_owned());
        let fields: Vec<&str> = text.split_whitespace().collect();
        if fields.len() != 4 {
            return Err(invalid());
        }
        let mut board = [None; 81];
        let ranks: Vec<&str> = fields[0].split('/').collect();
        if ranks.len() != 9 {
            return Err(invalid());
        }
        for (rank_index, rank_text) in ranks.iter().enumerate() {
            let mut file_index = 0usize;
            let mut chars = rank_text.chars().peekable();
            while let Some(ch) = chars.next() {
                if let Some(empty) = ch.to_digit(10) {
                    if empty == 0 || empty > 9 {
                        return Err(invalid());
                    }
                    file_index += empty as usize;
                    continue;
                }
                let promoted = ch == '+';
                let letter = if promoted {
                    chars.next().ok_or_else(invalid)?
                } else {
                    ch
                };
                let color = if letter.is_ascii_uppercase() {
                    Color::Black
                } else if letter.is_ascii_lowercase() {
                    Color::White
                } else {
                    return Err(invalid());
                };
                let kind = PieceKind::from_letter(letter.to_ascii_uppercase(), promoted)
                    .ok_or_else(invalid)?;
                if file_index >= 9 {
                    return Err(invalid());
                }
                board[rank_index * 9 + file_index] = Some(Piece { color, kind });
                file_index += 1;
            }
            if file_index != 9 {
                return Err(invalid());
            }
        }
        let turn = match fields[1] {
            "b" => Color::Black,
            "w" => Color::White,
            _ => return Err(invalid()),
        };
        let mut hands = [[0u8; 7]; 2];
        if fields[2] != "-" {
            let mut chars = fields[2].chars().peekable();
            while let Some(ch) = chars.next() {
                let mut count = 1u32;
                let letter = if ch.is_ascii_digit() {
                    let mut digits = String::from(ch);
                    while chars.peek().is_some_and(char::is_ascii_digit) {
                        digits.push(chars.next().expect("peeked digit"));
                    }
                    count = digits.parse().map_err(|_| invalid())?;
                    if count < 2 {
                        return Err(invalid());
                    }
                    chars.next().ok_or_else(invalid)?
                } else {
                    ch
                };
                let color = if letter.is_ascii_uppercase() {
                    Color::Black
                } else if letter.is_ascii_lowercase() {
                    Color::White
                } else {
                    return Err(invalid());
                };
                let kind = PieceKind::from_letter(letter.to_ascii_uppercase(), false)
                    .ok_or_else(invalid)?;
                let index = kind.hand_index().ok_or_else(invalid)?;
                let slot = &mut hands[color.index()][index];
                *slot = slot
                    .checked_add(u8::try_from(count).map_err(|_| invalid())?)
                    .ok_or_else(invalid)?;
            }
        }
        let move_number: u32 = fields[3].parse().map_err(|_| invalid())?;
        if move_number == 0 {
            return Err(invalid());
        }
        let mut position = Self {
            board,
            hands,
            turn,
            move_number,
            hash: 0,
            eval_black: 0,
            kings: [None, None],
            occupied: 0,
            by_color: [0, 0],
            pawns: [0, 0],
            majors: [0, 0],
        };
        (
            position.occupied,
            position.by_color,
            position.pawns,
            position.majors,
        ) = position.compute_bitboards();
        position.hash = position.compute_hash();
        position.eval_black = compute_eval_black(&position);
        position.kings = [
            position.find_king(Color::Black),
            position.find_king(Color::White),
        ];
        if let Some(error) = validate_piece_set(&position) {
            return Err(error);
        }
        Ok(position)
    }

    // Zobrist hash of board, hands, and side to move; move number excluded
    pub fn hash(&self) -> u64 {
        self.hash
    }

    // Hash from scratch; incremental updates must agree
    fn compute_hash(&self) -> u64 {
        let mut hash = 0u64;
        for (index, piece) in self.board.iter().enumerate() {
            if let Some(piece) = piece {
                hash ^= piece_key(*piece, Square::from_index(index));
            }
        }
        for color in [Color::Black, Color::White] {
            for (index, _) in HAND_KINDS.iter().enumerate() {
                hash ^= hand_key(color, index, self.hands[color.index()][index]);
            }
        }
        if self.turn == Color::White {
            hash ^= SIDE_KEY;
        }
        hash
    }

    // SFEN format, canonical hand order
    pub fn to_sfen(&self) -> String {
        let mut out = String::new();
        for rank in 0..9 {
            if rank > 0 {
                out.push('/');
            }
            let mut empty = 0u8;
            for file in 0..9 {
                match self.board[rank * 9 + file] {
                    None => empty += 1,
                    Some(piece) => {
                        if empty > 0 {
                            out.push(char::from(b'0' + empty));
                            empty = 0;
                        }
                        if piece.kind.is_promoted() {
                            out.push('+');
                        }
                        let letter = piece.kind.letter();
                        out.push(match piece.color {
                            Color::Black => letter,
                            Color::White => letter.to_ascii_lowercase(),
                        });
                    }
                }
            }
            if empty > 0 {
                out.push(char::from(b'0' + empty));
            }
        }
        out.push(' ');
        out.push(match self.turn {
            Color::Black => 'b',
            Color::White => 'w',
        });
        out.push(' ');
        let mut hand_text = String::new();
        for color in [Color::Black, Color::White] {
            for (index, kind) in HAND_KINDS.iter().enumerate() {
                let count = self.hands[color.index()][index];
                if count == 0 {
                    continue;
                }
                if count > 1 {
                    hand_text.push_str(&count.to_string());
                }
                let letter = kind.letter();
                hand_text.push(match color {
                    Color::Black => letter,
                    Color::White => letter.to_ascii_lowercase(),
                });
            }
        }
        out.push_str(if hand_text.is_empty() {
            "-"
        } else {
            &hand_text
        });
        out.push(' ');
        out.push_str(&self.move_number.to_string());
        out
    }

    // King square scan, construction only
    fn find_king(&self, color: Color) -> Option<Square> {
        self.board
            .iter()
            .position(|piece| {
                *piece
                    == Some(Piece {
                        color,
                        kind: PieceKind::King,
                    })
            })
            .map(Square::from_index)
    }

    // Cached king square of one side, if present
    pub(crate) fn king_square(&self, color: Color) -> Option<Square> {
        self.kings[color.index()]
    }

    // Bitboards from scratch; incremental updates must agree
    fn compute_bitboards(&self) -> (u128, [u128; 2], [u128; 2], [u128; 2]) {
        let mut occupied = 0u128;
        let mut by_color = [0u128; 2];
        let mut pawns = [0u128; 2];
        let mut majors = [0u128; 2];
        for (index, piece) in self.board.iter().enumerate() {
            if let Some(piece) = piece {
                occupied |= square_bit(index);
                by_color[piece.color.index()] |= square_bit(index);
                if piece.kind == PieceKind::Pawn {
                    pawns[piece.color.index()] |= square_bit(index);
                }
                if piece.kind.is_major() {
                    majors[piece.color.index()] |= square_bit(index);
                }
            }
        }
        (occupied, by_color, pawns, majors)
    }

    // Bitboard set for one placed piece
    fn bb_set(&mut self, piece: Piece, square: Square) {
        let bit = square_bit(square.index());
        self.occupied |= bit;
        self.by_color[piece.color.index()] |= bit;
        if piece.kind == PieceKind::Pawn {
            self.pawns[piece.color.index()] |= bit;
        }
        if piece.kind.is_major() {
            self.majors[piece.color.index()] |= bit;
        }
    }

    // Bitboard clear for one removed piece
    fn bb_clear(&mut self, piece: Piece, square: Square) {
        let bit = !square_bit(square.index());
        self.occupied &= bit;
        self.by_color[piece.color.index()] &= bit;
        if piece.kind == PieceKind::Pawn {
            self.pawns[piece.color.index()] &= bit;
        }
        if piece.kind.is_major() {
            self.majors[piece.color.index()] &= bit;
        }
    }

    // Check test for one side
    pub fn is_in_check(&self, color: Color) -> bool {
        self.king_square(color)
            .is_some_and(|king| attacks::is_attacked(self, king, color.opposite()))
    }

    // Apply a move assumed pseudo-legal; hash, evaluation, and king
    // squares update incrementally
    pub(crate) fn apply_unchecked(&self, mv: Move) -> Self {
        let mut next = self.clone();
        if let Some(captured) = next.board[mv.to.index()].take() {
            next.bb_clear(captured, mv.to);
            let index = captured
                .kind
                .base()
                .hand_index()
                .expect("king is never captured");
            next.hash ^= piece_key(captured, mv.to);
            next.eval_black -= signed_eval(captured, mv.to);
            let slot = &mut next.hands[self.turn.index()][index];
            next.hash ^= hand_key(self.turn, index, *slot);
            *slot += 1;
            next.hash ^= hand_key(self.turn, index, *slot);
            next.eval_black += signed_hand_eval(self.turn, captured.kind.base());
        }
        match (mv.from, mv.drop) {
            (Some(from), _) => {
                let mut piece = next.board[from.index()].take().expect("origin occupied");
                next.bb_clear(piece, from);
                next.hash ^= piece_key(piece, from);
                next.eval_black -= signed_eval(piece, from);
                if mv.promote {
                    piece.kind = piece.kind.promoted().expect("promotable piece");
                }
                if piece.kind == PieceKind::King {
                    next.kings[self.turn.index()] = Some(mv.to);
                }
                next.hash ^= piece_key(piece, mv.to);
                next.eval_black += signed_eval(piece, mv.to);
                next.bb_set(piece, mv.to);
                next.board[mv.to.index()] = Some(piece);
            }
            (None, Some(kind)) => {
                let index = kind.hand_index().expect("droppable kind");
                let slot = &mut next.hands[self.turn.index()][index];
                next.hash ^= hand_key(self.turn, index, *slot);
                *slot -= 1;
                next.hash ^= hand_key(self.turn, index, *slot);
                next.eval_black -= signed_hand_eval(self.turn, kind);
                let piece = Piece {
                    color: self.turn,
                    kind,
                };
                next.hash ^= piece_key(piece, mv.to);
                next.eval_black += signed_eval(piece, mv.to);
                next.bb_set(piece, mv.to);
                next.board[mv.to.index()] = Some(piece);
            }
            (None, None) => unreachable!("move has neither origin nor drop kind"),
        }
        next.hash ^= SIDE_KEY;
        next.turn = self.turn.opposite();
        next.move_number += 1;
        debug_assert_eq!(next.hash, next.compute_hash());
        debug_assert_eq!(next.eval_black, compute_eval_black(&next));
        debug_assert_eq!(next.kings[0], next.find_king(Color::Black));
        debug_assert_eq!(next.kings[1], next.find_king(Color::White));
        debug_assert_eq!(
            (next.occupied, next.by_color, next.pawns, next.majors),
            next.compute_bitboards()
        );
        next
    }

    // Apply a move after legality check
    pub fn apply(&self, mv: Move) -> Result<Self, Error> {
        if self.legal_moves().contains(&mv) {
            Ok(self.apply_unchecked(mv))
        } else {
            Err(Error::IllegalMove(mv.to_usi()))
        }
    }

    // Apply a USI move after legality check
    pub fn apply_usi(&self, text: &str) -> Result<Self, Error> {
        self.apply(Move::from_usi(text)?)
    }

    // Legal move path count to fixed depth
    pub fn perft(&self, depth: u32) -> u64 {
        if depth == 0 {
            return 1;
        }
        self.legal_moves()
            .iter()
            .map(|mv| self.apply_unchecked(*mv).perft(depth - 1))
            .sum()
    }
}
