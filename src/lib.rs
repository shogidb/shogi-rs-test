//! Shogi rules, SFEN, USI moves, evaluation, and search.
//!
//! Coordinates follow USI: files 1-9, ranks a-i (rank 1 is `a`, the far
//! side from Black). Black (`b` in SFEN) moves toward rank 1.

use std::collections::HashSet;
use std::fmt;
use std::time::{Duration, Instant};

// Side to move
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Color {
    Black,
    White,
}

impl Color {
    // Opposite side
    pub fn opposite(self) -> Self {
        match self {
            Self::Black => Self::White,
            Self::White => Self::Black,
        }
    }

    // Array index
    pub fn index(self) -> usize {
        match self {
            Self::Black => 0,
            Self::White => 1,
        }
    }

    // Rank delta of one forward step
    fn forward(self) -> i8 {
        match self {
            Self::Black => -1,
            Self::White => 1,
        }
    }

    // Promotion zone test
    fn in_promotion_zone(self, rank: u8) -> bool {
        match self {
            Self::Black => rank <= 3,
            Self::White => rank >= 7,
        }
    }

    // Dead rank test for pawn and lance
    fn is_dead_rank(self, rank: u8) -> bool {
        match self {
            Self::Black => rank == 1,
            Self::White => rank == 9,
        }
    }

    // Dead rank test for knight
    fn is_dead_knight_rank(self, rank: u8) -> bool {
        match self {
            Self::Black => rank <= 2,
            Self::White => rank >= 8,
        }
    }
}

// Piece kinds, promoted forms included
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PieceKind {
    Pawn,
    Lance,
    Knight,
    Silver,
    Gold,
    Bishop,
    Rook,
    King,
    PromPawn,
    PromLance,
    PromKnight,
    PromSilver,
    Horse,
    Dragon,
}

// Hand kinds in canonical SFEN order
pub const HAND_KINDS: [PieceKind; 7] = [
    PieceKind::Rook,
    PieceKind::Bishop,
    PieceKind::Gold,
    PieceKind::Silver,
    PieceKind::Knight,
    PieceKind::Lance,
    PieceKind::Pawn,
];

impl PieceKind {
    // SFEN letter, uppercase form
    pub fn letter(self) -> char {
        match self {
            Self::Pawn | Self::PromPawn => 'P',
            Self::Lance | Self::PromLance => 'L',
            Self::Knight | Self::PromKnight => 'N',
            Self::Silver | Self::PromSilver => 'S',
            Self::Gold => 'G',
            Self::Bishop | Self::Horse => 'B',
            Self::Rook | Self::Dragon => 'R',
            Self::King => 'K',
        }
    }

    // Kind from SFEN letter
    fn from_letter(letter: char, promoted: bool) -> Option<Self> {
        Some(match (letter, promoted) {
            ('P', false) => Self::Pawn,
            ('P', true) => Self::PromPawn,
            ('L', false) => Self::Lance,
            ('L', true) => Self::PromLance,
            ('N', false) => Self::Knight,
            ('N', true) => Self::PromKnight,
            ('S', false) => Self::Silver,
            ('S', true) => Self::PromSilver,
            ('G', false) => Self::Gold,
            ('B', false) => Self::Bishop,
            ('B', true) => Self::Horse,
            ('R', false) => Self::Rook,
            ('R', true) => Self::Dragon,
            ('K', false) => Self::King,
            _ => return None,
        })
    }

    // Promoted form test
    pub fn is_promoted(self) -> bool {
        matches!(
            self,
            Self::PromPawn
                | Self::PromLance
                | Self::PromKnight
                | Self::PromSilver
                | Self::Horse
                | Self::Dragon
        )
    }

    // Unpromoted base kind
    pub fn base(self) -> Self {
        match self {
            Self::PromPawn => Self::Pawn,
            Self::PromLance => Self::Lance,
            Self::PromKnight => Self::Knight,
            Self::PromSilver => Self::Silver,
            Self::Horse => Self::Bishop,
            Self::Dragon => Self::Rook,
            other => other,
        }
    }

    // Promoted form, if any
    pub fn promoted(self) -> Option<Self> {
        Some(match self {
            Self::Pawn => Self::PromPawn,
            Self::Lance => Self::PromLance,
            Self::Knight => Self::PromKnight,
            Self::Silver => Self::PromSilver,
            Self::Bishop => Self::Horse,
            Self::Rook => Self::Dragon,
            _ => return None,
        })
    }

    // Dense kind index for hashing and history tables
    fn index(self) -> usize {
        match self {
            Self::Pawn => 0,
            Self::Lance => 1,
            Self::Knight => 2,
            Self::Silver => 3,
            Self::Gold => 4,
            Self::Bishop => 5,
            Self::Rook => 6,
            Self::King => 7,
            Self::PromPawn => 8,
            Self::PromLance => 9,
            Self::PromKnight => 10,
            Self::PromSilver => 11,
            Self::Horse => 12,
            Self::Dragon => 13,
        }
    }

    // Hand slot index, if droppable
    fn hand_index(self) -> Option<usize> {
        HAND_KINDS.iter().position(|&kind| kind == self)
    }

    // Major piece test: bishop, rook, and their promoted forms
    fn is_major(self) -> bool {
        matches!(self, Self::Bishop | Self::Rook | Self::Horse | Self::Dragon)
    }

    // Board material value in centipawns
    fn value(self) -> i32 {
        match self {
            Self::Pawn => 100,
            Self::Lance => 430,
            Self::Knight => 450,
            Self::Silver => 640,
            Self::Gold => 690,
            Self::Bishop => 890,
            Self::Rook => 1040,
            Self::King => 0,
            Self::PromPawn | Self::PromLance | Self::PromKnight | Self::PromSilver => 690,
            Self::Horse => 1150,
            Self::Dragon => 1300,
        }
    }

    // Hand material value in centipawns
    fn hand_value(self) -> i32 {
        match self {
            Self::Pawn => 115,
            Self::Lance => 480,
            Self::Knight => 510,
            Self::Silver => 720,
            Self::Gold => 780,
            Self::Bishop => 1110,
            Self::Rook => 1270,
            _ => 0,
        }
    }
}

// Owned piece
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Piece {
    pub color: Color,
    pub kind: PieceKind,
}

// Board square, file 1-9 and rank 1-9
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Square {
    pub file: u8,
    pub rank: u8,
}

impl Square {
    // Checked constructor
    pub fn new(file: u8, rank: u8) -> Option<Self> {
        ((1..=9).contains(&file) && (1..=9).contains(&rank)).then_some(Self { file, rank })
    }

    // Board array index, SFEN scan order
    fn index(self) -> usize {
        usize::from(self.rank - 1) * 9 + usize::from(9 - self.file)
    }

    // Square from board array index
    fn from_index(index: usize) -> Self {
        Self {
            file: 9 - (index % 9) as u8,
            rank: (index / 9) as u8 + 1,
        }
    }

    // USI square parse
    fn parse(text: &str) -> Option<Self> {
        let mut chars = text.chars();
        let file = chars.next()?.to_digit(10)? as u8;
        let rank = match chars.next()? {
            rank @ 'a'..='i' => rank as u8 - b'a' + 1,
            _ => return None,
        };
        if chars.next().is_some() {
            return None;
        }
        Self::new(file, rank)
    }
}

impl fmt::Display for Square {
    // USI square format
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.file, (b'a' + self.rank - 1) as char)
    }
}

// Move: board move or drop
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Move {
    pub from: Option<Square>,
    pub drop: Option<PieceKind>,
    pub to: Square,
    pub promote: bool,
}

impl Move {
    // Board move constructor
    pub fn board(from: Square, to: Square, promote: bool) -> Self {
        Self {
            from: Some(from),
            drop: None,
            to,
            promote,
        }
    }

    // Drop move constructor
    pub fn drop(kind: PieceKind, to: Square) -> Self {
        Self {
            from: None,
            drop: Some(kind),
            to,
            promote: false,
        }
    }

    // USI move format
    pub fn to_usi(self) -> String {
        match (self.from, self.drop) {
            (Some(from), _) => format!("{from}{}{}", self.to, if self.promote { "+" } else { "" }),
            (None, Some(kind)) => format!("{}*{}", kind.letter(), self.to),
            (None, None) => unreachable!("move has neither origin nor drop kind"),
        }
    }

    // USI move parse
    pub fn from_usi(text: &str) -> Result<Self, Error> {
        let bytes = text.as_bytes();
        if bytes.len() == 4 && bytes[1] == b'*' {
            let kind = PieceKind::from_letter(bytes[0] as char, false)
                .filter(|kind| kind.hand_index().is_some())
                .ok_or_else(|| Error::InvalidMove(text.to_owned()))?;
            let to =
                Square::parse(&text[2..]).ok_or_else(|| Error::InvalidMove(text.to_owned()))?;
            return Ok(Self::drop(kind, to));
        }
        if bytes.len() == 4 || (bytes.len() == 5 && bytes[4] == b'+') {
            let from =
                Square::parse(&text[0..2]).ok_or_else(|| Error::InvalidMove(text.to_owned()))?;
            let to =
                Square::parse(&text[2..4]).ok_or_else(|| Error::InvalidMove(text.to_owned()))?;
            return Ok(Self::board(from, to, bytes.len() == 5));
        }
        Err(Error::InvalidMove(text.to_owned()))
    }
}

impl fmt::Display for Move {
    // USI move display
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_usi())
    }
}

// Parse and legality errors
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    InvalidSfen(String),
    InvalidMove(String),
    IllegalMove(String),
}

impl fmt::Display for Error {
    // Error display
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSfen(text) => write!(f, "invalid SFEN: {text}"),
            Self::InvalidMove(text) => write!(f, "invalid move: {text}"),
            Self::IllegalMove(text) => write!(f, "illegal move: {text}"),
        }
    }
}

impl std::error::Error for Error {}

// Initial position SFEN
pub const STARTPOS_SFEN: &str = "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 1";

// All 81 squares as a u128 bitboard, bit = board array index
const ALL_SQUARES: u128 = (1u128 << 81) - 1;

// Single-square bitboard
fn square_bit(index: usize) -> u128 {
    1u128 << index
}

// Position: board, hands, side to move, move number, plus incremental
// Zobrist hash, Black-perspective evaluation, king squares, and u128
// bitboards (occupied, per-color, unpromoted pawns for nifu,
// major pieces for mobility)
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Position {
    board: [Option<Piece>; 81],
    hands: [[u8; 7]; 2],
    turn: Color,
    move_number: u32,
    hash: u64,
    eval_black: i32,
    kings: [Option<Square>; 2],
    occupied: u128,
    by_color: [u128; 2],
    pawns: [u128; 2],
    majors: [u128; 2],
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
        position.eval_black = position.compute_eval_black();
        position.kings = [
            position.find_king(Color::Black),
            position.find_king(Color::White),
        ];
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
    fn king_square(&self, color: Color) -> Option<Square> {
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

    // Step attacker test: piece of `by` at target minus (df, dr);
    // the king counts as an attacker only when `include_king`
    fn attacked_by_step(
        &self,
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
        self.piece_at(square).is_some_and(|piece| {
            piece.color == by
                && kinds.contains(&piece.kind)
                && (include_king || piece.kind != PieceKind::King)
        })
    }

    // Attack test on one square, king included as an attacker
    fn is_attacked(&self, target: Square, by: Color) -> bool {
        self.is_attacked_by(target, by, true)
    }

    // Defense test on one square: attacked by a non-king piece
    // of `by`; the king defends every adjacent square, so king
    // defense carries no information and is excluded here
    fn is_defended(&self, target: Square, by: Color) -> bool {
        self.is_attacked_by(target, by, false)
    }

    // Attack test on one square, reverse lookup from the target:
    // leaper offsets plus first-occupied piece on each slider ray
    fn is_attacked_by(&self, target: Square, by: Color, include_king: bool) -> bool {
        use PieceKind::{
            Bishop, Dragon, Gold, Horse, King, Knight, Lance, Pawn, PromKnight, PromLance,
            PromPawn, PromSilver, Rook, Silver,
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
            .any(|&(df, dr, kinds)| self.attacked_by_step(target, by, df, dr, kinds, include_king))
        {
            return true;
        }
        // Gold-like offsets: forward three, sides, straight back
        if [(-1, f), (0, f), (1, f), (-1, 0), (1, 0), (0, -f)]
            .iter()
            .any(|&(df, dr)| self.attacked_by_step(target, by, df, dr, GOLD_LIKE, include_king))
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
                let Some(piece) = self.piece_at(square) else {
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

    // Check test for one side
    pub fn is_in_check(&self, color: Color) -> bool {
        self.king_square(color)
            .is_some_and(|king| self.is_attacked(king, color.opposite()))
    }

    // Pseudo-legal moves: piece movement, drops, promotion rules.
    // Order is board-index order for board moves, then hand-kind and
    // board-index order for drops; search node counts depend on it
    fn pseudo_legal_moves(&self) -> Vec<Move> {
        let mut moves = Vec::new();
        let mut own = self.by_color[self.turn.index()];
        while own != 0 {
            let index = own.trailing_zeros() as usize;
            own &= own - 1;
            let piece = self.board[index].expect("bitboard matches board");
            let from = Square::from_index(index);
            for to in attacks_from(from, piece, self.occupied) {
                match self.piece_at(to) {
                    Some(target) if target.color == self.turn => continue,
                    Some(target) if target.kind == PieceKind::King => continue,
                    _ => {}
                }
                let can_promote = piece.kind.promoted().is_some()
                    && (self.turn.in_promotion_zone(from.rank)
                        || self.turn.in_promotion_zone(to.rank));
                let must_promote = match piece.kind {
                    PieceKind::Pawn | PieceKind::Lance => self.turn.is_dead_rank(to.rank),
                    PieceKind::Knight => self.turn.is_dead_knight_rank(to.rank),
                    _ => false,
                };
                if can_promote {
                    moves.push(Move::board(from, to, true));
                }
                if !must_promote {
                    moves.push(Move::board(from, to, false));
                }
            }
        }
        // Drops on empty squares, with nifu and dead-square bans
        let empty = !self.occupied & ALL_SQUARES;
        // Files already holding an own unpromoted pawn, for nifu
        let mut pawn_files = [false; 10];
        let mut pawns = self.pawns[self.turn.index()];
        while pawns != 0 {
            let index = pawns.trailing_zeros() as usize;
            pawns &= pawns - 1;
            pawn_files[usize::from(Square::from_index(index).file)] = true;
        }
        for (index, kind) in HAND_KINDS.iter().enumerate() {
            if self.hands[self.turn.index()][index] == 0 {
                continue;
            }
            let mut targets = empty;
            while targets != 0 {
                let square_index = targets.trailing_zeros() as usize;
                targets &= targets - 1;
                let to = Square::from_index(square_index);
                match kind {
                    PieceKind::Pawn | PieceKind::Lance if self.turn.is_dead_rank(to.rank) => {
                        continue;
                    }
                    PieceKind::Knight if self.turn.is_dead_knight_rank(to.rank) => continue,
                    PieceKind::Pawn if pawn_files[usize::from(to.file)] => continue,
                    _ => {}
                }
                moves.push(Move::drop(*kind, to));
            }
        }
        moves
    }

    // Single-move legality: king safety and uchifuzume
    fn is_legal(&self, mv: Move) -> bool {
        let next = self.apply_unchecked(mv);
        if next.is_in_check(self.turn) {
            return false;
        }
        // Uchifuzume: mate by pawn drop is illegal
        !(mv.drop == Some(PieceKind::Pawn) && next.is_in_check(next.turn) && !next.has_legal_move())
    }

    // Any legal move exists, early exit
    fn has_legal_move(&self) -> bool {
        self.pseudo_legal_moves()
            .into_iter()
            .any(|mv| self.is_legal(mv))
    }

    // Legal moves, king safety and uchifuzume applied
    pub fn legal_moves(&self) -> Vec<Move> {
        self.pseudo_legal_moves()
            .into_iter()
            .filter(|mv| self.is_legal(*mv))
            .collect()
    }

    // Legal captures only, same relative order as in `legal_moves`;
    // quiescence outside check searches no quiet move or drop
    fn legal_captures(&self) -> Vec<Move> {
        self.pseudo_legal_moves()
            .into_iter()
            .filter(|mv| self.is_capture(*mv) && self.is_legal(*mv))
            .collect()
    }

    // Apply a move assumed pseudo-legal; hash, evaluation, and king
    // squares update incrementally
    fn apply_unchecked(&self, mv: Move) -> Self {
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
        debug_assert_eq!(next.eval_black, next.compute_eval_black());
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

    // Static evaluation, side-to-move perspective, centipawns;
    // incremental material total plus major-piece mobility and
    // king-ring defense, attack, and attack and defense cover
    pub fn evaluate(&self) -> i32 {
        debug_assert_eq!(self.eval_black, self.compute_eval_black());
        let total_black = self.eval_black + self.mobility_black() + self.king_ring_black();
        match self.turn {
            Color::Black => total_black,
            Color::White => -total_black,
        }
    }

    // Major-piece mobility, Black perspective, centipawns. The term
    // form follows the mobility term in C. E. Shannon, "Programming
    // a Computer for Playing Chess", Philosophical Magazine, 1950,
    // https://doi.org/10.1080/14786445008521796 adapted here to
    // bishop, rook, horse, and dragon only: each counts its
    // pseudo-legal destinations (empty or enemy-occupied squares,
    // king capture excluded, king safety ignored) at
    // MOBILITY_WEIGHT centipawns per square. Major-piece mobility
    // as a shogi evaluation feature is also named in T. Takizawa,
    // "Computer Shogi 2000 through 2004",
    // https://waseda.repo.nii.ac.jp/record/6910/files/KyoyoShogakuKenkyu_118_Takizawa.pdf
    // The weight is a hand-set constant of this engine, not a value
    // from either paper. No code or constants are taken from any
    // existing engine.
    fn mobility_black(&self) -> i32 {
        let mut score = 0i32;
        let mut majors = self.majors[0] | self.majors[1];
        while majors != 0 {
            let index = majors.trailing_zeros() as usize;
            majors &= majors - 1;
            let piece = self.board[index].expect("bitboard matches board");
            let destinations = self.major_destinations(piece, Square::from_index(index));
            match piece.color {
                Color::Black => score += destinations * MOBILITY_WEIGHT,
                Color::White => score -= destinations * MOBILITY_WEIGHT,
            }
        }
        score
    }

    // Pseudo-legal destination count of one major piece: rays stop
    // at the first occupied square, counted only for an enemy
    // non-king; horse and dragon add their step squares the same way
    fn major_destinations(&self, piece: Piece, from: Square) -> i32 {
        // Board direction pairs
        type Directions = &'static [(i16, i16)];
        const DIAGONALS: [(i16, i16); 4] = [(-1, -1), (1, -1), (-1, 1), (1, 1)];
        const ORTHOGONALS: [(i16, i16); 4] = [(0, -1), (0, 1), (-1, 0), (1, 0)];
        let (slides, steps): (Directions, Directions) = match piece.kind {
            PieceKind::Bishop => (&DIAGONALS, &[]),
            PieceKind::Rook => (&ORTHOGONALS, &[]),
            PieceKind::Horse => (&DIAGONALS, &ORTHOGONALS),
            PieceKind::Dragon => (&ORTHOGONALS, &DIAGONALS),
            _ => unreachable!("major piece only"),
        };
        // Board index delta of one step: rank step is 9, file
        // step is -1, in SFEN scan order
        let delta = |df: i16, dr: i16| isize::from(9 * dr - df);
        // Destination test for one board index
        let is_destination = |index: usize| match self.board[index] {
            None => true,
            Some(target) => target.color != piece.color && target.kind != PieceKind::King,
        };
        let mut count = 0i32;
        for &(df, dr) in slides {
            let (mut file, mut rank) = (i16::from(from.file), i16::from(from.rank));
            let mut index = from.index() as isize;
            loop {
                file += df;
                rank += dr;
                if !(1..=9).contains(&file) || !(1..=9).contains(&rank) {
                    break;
                }
                index += delta(df, dr);
                if is_destination(index as usize) {
                    count += 1;
                }
                // Any occupied square ends the ray
                if self.board[index as usize].is_some() {
                    break;
                }
            }
        }
        for &(df, dr) in steps {
            let file = i16::from(from.file) + df;
            let rank = i16::from(from.rank) + dr;
            if (1..=9).contains(&file)
                && (1..=9).contains(&rank)
                && is_destination((from.index() as isize + delta(df, dr)) as usize)
            {
                count += 1;
            }
        }
        count
    }

    // King-ring defense, attack, and attack and defense cover,
    // Black perspective, centipawns. Castle formations --
    // gold and silver gathered around the king as its
    // defending pieces -- as a shogi evaluation concept are
    // treated in R. Grimbergen and
    // J. Rollason, "Board Maps and Hill-Climbing for Opening
    // and Middle Game Play in Shogi", Computers and Games 2002,
    // LNCS 2883, pp. 171-187,
    // https://doi.org/10.1007/978-3-540-40031-8_12
    // The balance of attack cover and defense cover on the
    // squares around the king is named as an evaluation feature
    // in R. Grimbergen, "18th CSA Computer Shogi Championships",
    // 2008,
    // https://www2.teu.ac.jp/gamelab/shogi/CSA2008/18csa.html
    // Attack and defense counts on the eight squares adjacent
    // to the king also define the king threats in R. Grimbergen,
    // "Threat Analysis to Reduce the Effects of the Horizon
    // Problem in Shogi",
    // https://www2.teu.ac.jp/gamelab/RESEARCH/pyiwit02.pdf
    // The term form here is this engine's own, in four parts
    // on the eight squares adjacent to each king, Black minus
    // White. Defense: KING_RING_WEIGHT centipawns per own
    // defending piece -- gold, silver, or a promoted minor
    // piece moving as gold -- standing on a ring square.
    // Attack: minus KING_RING_ATTACK_WEIGHT centipawns per
    // enemy non-king piece standing on a ring square, the
    // symmetric counterpart of defense on the same ring.
    // Attack cover: minus KING_RING_COVER_WEIGHT centipawns
    // per ring square attacked by any enemy piece, the enemy
    // king included, whether the square is empty or occupied
    // by either side and however many enemy pieces attack it;
    // a defended ring square under attack scores both its
    // defense and cover parts. Defense cover: plus
    // KING_RING_DEFENSE_COVER_WEIGHT centipawns per ring
    // square defended by an own non-king piece, counted once
    // per square the same way; the king itself is excluded
    // because it defends every adjacent square, so its
    // defense is constant -- the Grimbergen threat analysis
    // notes the same baseline for its defense count D(Si).
    // These are the attack-cover and defense-cover counts on
    // the king's adjacent squares named in the Grimbergen
    // sources above, restricted here to per-square counts
    // with no weighting by attacker or defender kind or
    // distance. Whether an enemy piece attacks the king
    // square itself is not tested by any part. Pieces beyond the ring and king position
    // itself score nothing in this term. The weights are
    // hand-set constants of this engine, not values from any
    // of these sources. No code or constants are taken from
    // any existing engine.
    fn king_ring_black(&self) -> i32 {
        // Defending piece test: gold, silver, gold-moving promoted
        fn is_defender(kind: PieceKind) -> bool {
            matches!(
                kind,
                PieceKind::Gold
                    | PieceKind::Silver
                    | PieceKind::PromPawn
                    | PieceKind::PromLance
                    | PieceKind::PromKnight
                    | PieceKind::PromSilver
            )
        }
        let mut score = 0i32;
        for color in [Color::Black, Color::White] {
            let Some(king) = self.king_square(color) else {
                continue;
            };
            let mut defenders = 0i32;
            let mut attackers = 0i32;
            let mut covered = 0i32;
            let mut defended = 0i32;
            // Ring squares around the king, by board index:
            // rank step is 9, file step is -1, in SFEN scan order
            for df in -1i16..=1 {
                for dr in -1i16..=1 {
                    if df == 0 && dr == 0 {
                        continue;
                    }
                    let file = i16::from(king.file) + df;
                    let rank = i16::from(king.rank) + dr;
                    if !(1..=9).contains(&file) || !(1..=9).contains(&rank) {
                        continue;
                    }
                    let index = (king.index() as isize + isize::from(9 * dr - df)) as usize;
                    match self.board[index] {
                        // Own defending piece on the ring
                        Some(piece) if piece.color == color && is_defender(piece.kind) => {
                            defenders += 1;
                        }
                        // Enemy non-king piece on the ring
                        Some(piece) if piece.color != color && piece.kind != PieceKind::King => {
                            attackers += 1;
                        }
                        _ => {}
                    }
                    // Attack cover: enemy attacks this ring square
                    let square = Square::new(file as u8, rank as u8).expect("ring square on board");
                    if self.is_attacked(square, color.opposite()) {
                        covered += 1;
                    }
                    // Defense cover: own non-king piece defends it
                    if self.is_defended(square, color) {
                        defended += 1;
                    }
                }
            }
            // Ring total for this king, before color sign
            let ring = defenders * KING_RING_WEIGHT
                - attackers * KING_RING_ATTACK_WEIGHT
                - covered * KING_RING_COVER_WEIGHT
                + defended * KING_RING_DEFENSE_COVER_WEIGHT;
            match color {
                Color::Black => score += ring,
                Color::White => score -= ring,
            }
        }
        score
    }

    // Material evaluation from scratch, Black perspective, mobility
    // and king-ring terms excluded; incremental total must agree
    fn compute_eval_black(&self) -> i32 {
        let mut score = 0i32;
        for (index, piece) in self.board.iter().enumerate() {
            let Some(piece) = piece else { continue };
            score += signed_eval(*piece, Square::from_index(index));
        }
        for (index, kind) in HAND_KINDS.iter().enumerate() {
            score += i32::from(self.hands[0][index]) * kind.hand_value();
            score -= i32::from(self.hands[1][index]) * kind.hand_value();
        }
        score
    }

    // Fixed-depth search: iterative deepening to `depth`, transposition
    // table, killer and history ordering, capture quiescence
    pub fn search(&self, depth: u32) -> SearchResult {
        self.search_inner(depth, None)
    }

    // Time-limited search: iterative deepening until the deadline,
    // keeping the last completed iteration; always returns a legal
    // best move when one exists
    pub fn search_timed(&self, max_depth: u32, limit: Duration) -> SearchResult {
        self.search_inner(max_depth, Some(Instant::now() + limit))
    }

    // Iterative deepening driver
    fn search_inner(&self, max_depth: u32, deadline: Option<Instant>) -> SearchResult {
        let max_depth = max_depth.min(MAX_PLY);
        let mut searcher = Searcher::new(deadline);
        let mut completed: Option<SearchResult> = None;
        let first_depth = if max_depth == 0 { 0 } else { 1 };
        for depth in first_depth..=max_depth {
            let (score, pv) = searcher.negamax(self, depth, -MATE_SCORE - 1, MATE_SCORE + 1, 0);
            if searcher.aborted {
                break;
            }
            let result = SearchResult {
                best_move: pv.first().copied(),
                score,
                nodes: searcher.nodes,
                pv,
                depth,
            };
            // Proven mate within the nominal depth cannot improve
            let mate_ply = MATE_SCORE - score.abs();
            completed = Some(result);
            if score.abs() > MATE_SCORE - 1000 && mate_ply <= depth as i32 {
                break;
            }
            if deadline.is_some_and(|deadline| Instant::now() >= deadline) {
                break;
            }
        }
        match completed {
            Some(mut result) => {
                result.nodes = searcher.nodes;
                // TT walk can extend a PV truncated by a table cutoff
                let walked = searcher.reconstruct_pv(self, result.depth as usize + 16);
                if walked.first().copied() == result.best_move && walked.len() >= result.pv.len() {
                    result.pv = walked;
                }
                result
            }
            None => {
                // Deadline before depth 1 completed: ordered legal move
                let moves = self.ordered_moves(&searcher, None, 0);
                SearchResult {
                    best_move: moves.first().copied(),
                    score: if moves.is_empty() {
                        -MATE_SCORE
                    } else {
                        self.evaluate()
                    },
                    nodes: searcher.nodes,
                    pv: moves.first().copied().into_iter().collect(),
                    depth: 0,
                }
            }
        }
    }

    // Capture test
    fn is_capture(&self, mv: Move) -> bool {
        mv.from.is_some() && self.piece_at(mv.to).is_some()
    }

    // Legal moves ordered: TT move, captures by MVV-LVA, killers,
    // history, quiet promotions ahead of plain quiet moves
    fn ordered_moves(&self, searcher: &Searcher, tt_move: Option<Move>, ply: u32) -> Vec<Move> {
        self.order_moves(self.legal_moves(), searcher, tt_move, ply)
    }

    // Order a given move list; stable sort keeps equal-key order
    fn order_moves(
        &self,
        mut moves: Vec<Move>,
        searcher: &Searcher,
        tt_move: Option<Move>,
        ply: u32,
    ) -> Vec<Move> {
        moves.sort_by_cached_key(|mv| {
            std::cmp::Reverse(searcher.order_score(self, *mv, tt_move, ply))
        });
        moves
    }
}

// Search state: transposition table, killers, history, node count,
// optional deadline
struct Searcher {
    tt: Vec<Option<TtEntry>>,
    killers: [[Option<Move>; 2]; MAX_PLY as usize],
    history: Vec<i32>,
    nodes: u64,
    deadline: Option<Instant>,
    aborted: bool,
}

// Bound kind stored in the transposition table
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Bound {
    Exact,
    Lower,
    Upper,
}

// Transposition table entry
#[derive(Clone, Copy, Debug)]
struct TtEntry {
    key: u64,
    depth: u32,
    score: i32,
    bound: Bound,
    best: Option<Move>,
}

// Transposition table slots; index is the low hash bits
const TT_SLOTS: usize = 1 << 16;

// Maximum search ply; quiescence stops here
const MAX_PLY: u32 = 128;

impl Searcher {
    // Fresh search state
    fn new(deadline: Option<Instant>) -> Self {
        Self {
            tt: vec![None; TT_SLOTS],
            killers: [[None; 2]; MAX_PLY as usize],
            history: vec![0; 2 * 88 * 81 * 2],
            nodes: 0,
            deadline,
            aborted: false,
        }
    }

    // Periodic deadline check
    fn check_deadline(&mut self) {
        if self.nodes % 1024 == 0
            && self
                .deadline
                .is_some_and(|deadline| Instant::now() >= deadline)
        {
            self.aborted = true;
        }
    }

    // Table probe by full key
    fn probe(&self, hash: u64) -> Option<TtEntry> {
        self.tt[(hash as usize) & (TT_SLOTS - 1)].filter(|entry| entry.key == hash)
    }

    // Depth-preferred table store; mate scores stored ply-relative
    fn store(
        &mut self,
        hash: u64,
        depth: u32,
        score: i32,
        bound: Bound,
        best: Option<Move>,
        ply: u32,
    ) {
        let slot = &mut self.tt[(hash as usize) & (TT_SLOTS - 1)];
        if slot.is_some_and(|entry| entry.key == hash && entry.depth > depth) {
            return;
        }
        *slot = Some(TtEntry {
            key: hash,
            depth,
            score: score_to_tt(score, ply),
            bound,
            best,
        });
    }

    // History table index for one move
    fn history_index(color: Color, mv: Move) -> usize {
        let origin = match (mv.from, mv.drop) {
            (Some(from), _) => from.index(),
            (None, Some(kind)) => 81 + kind.hand_index().expect("droppable kind"),
            (None, None) => unreachable!("move has neither origin nor drop kind"),
        };
        ((color.index() * 88 + origin) * 81 + mv.to.index()) * 2 + usize::from(mv.promote)
    }

    // Move ordering score; higher searches first
    fn order_score(&self, position: &Position, mv: Move, tt_move: Option<Move>, ply: u32) -> i32 {
        if tt_move == Some(mv) {
            return 30_000_000;
        }
        if position.is_capture(mv) {
            let victim = position.piece_at(mv.to).expect("capture target").kind;
            let attacker = position
                .piece_at(mv.from.expect("capture origin"))
                .expect("capture attacker")
                .kind;
            return 20_000_000 + victim.value() * 32 - attacker.value() / 32
                + if mv.promote { 100_000 } else { 0 };
        }
        let killers = self.killers[(ply.min(MAX_PLY - 1)) as usize];
        if killers[0] == Some(mv) {
            return 19_000_000;
        }
        if killers[1] == Some(mv) {
            return 18_900_000;
        }
        self.history[Self::history_index(position.turn, mv)].min(18_000_000)
            + if mv.promote { 500_000 } else { 0 }
    }

    // Killer and history update on a quiet beta cutoff
    fn record_cutoff(&mut self, position: &Position, mv: Move, depth: u32, ply: u32) {
        if position.is_capture(mv) {
            return;
        }
        let killers = &mut self.killers[(ply.min(MAX_PLY - 1)) as usize];
        if killers[0] != Some(mv) {
            killers[1] = killers[0];
            killers[0] = Some(mv);
        }
        let index = Self::history_index(position.turn, mv);
        self.history[index] += (depth * depth) as i32;
    }

    // Principal variation by walking table best moves
    fn reconstruct_pv(&self, root: &Position, limit: usize) -> Vec<Move> {
        let mut pv = Vec::new();
        let mut position = root.clone();
        let mut seen = HashSet::new();
        while pv.len() < limit && seen.insert(position.hash) {
            let Some(best) = self.probe(position.hash).and_then(|entry| entry.best) else {
                break;
            };
            if !position.legal_moves().contains(&best) {
                break;
            }
            pv.push(best);
            position = position.apply_unchecked(best);
        }
        pv
    }

    // Negamax alpha-beta core with transposition table
    fn negamax(
        &mut self,
        position: &Position,
        depth: u32,
        mut alpha: i32,
        beta: i32,
        ply: u32,
    ) -> (i32, Vec<Move>) {
        self.nodes += 1;
        self.check_deadline();
        if self.aborted {
            return (0, Vec::new());
        }
        if depth == 0 {
            return (self.quiescence(position, alpha, beta, ply), Vec::new());
        }
        let alpha_orig = alpha;
        let mut tt_move = None;
        if let Some(entry) = self.probe(position.hash) {
            tt_move = entry.best;
            if ply > 0 && entry.depth >= depth {
                let score = score_from_tt(entry.score, ply);
                let pv: Vec<Move> = entry.best.into_iter().collect();
                match entry.bound {
                    Bound::Exact => return (score, pv),
                    Bound::Lower if score >= beta => return (score, pv),
                    Bound::Upper if score <= alpha => return (score, pv),
                    _ => {}
                }
            }
        }
        let moves = position.ordered_moves(self, tt_move, ply);
        if moves.is_empty() {
            // No legal move loses, in check or not
            let score = -MATE_SCORE + ply as i32;
            self.store(position.hash, depth, score, Bound::Exact, None, ply);
            return (score, Vec::new());
        }
        let mut best_score = i32::MIN;
        let mut best_move = None;
        let mut best_pv = Vec::new();
        for mv in moves {
            let next = position.apply_unchecked(mv);
            let (child_score, child_pv) = self.negamax(&next, depth - 1, -beta, -alpha, ply + 1);
            if self.aborted {
                return (0, Vec::new());
            }
            let score = -child_score;
            if score > best_score {
                best_score = score;
                best_move = Some(mv);
                best_pv = std::iter::once(mv).chain(child_pv).collect();
            }
            if score > alpha {
                alpha = score;
                if alpha >= beta {
                    self.record_cutoff(position, mv, depth, ply);
                    break;
                }
            }
        }
        let bound = if best_score <= alpha_orig {
            Bound::Upper
        } else if best_score >= beta {
            Bound::Lower
        } else {
            Bound::Exact
        };
        self.store(position.hash, depth, alpha, bound, best_move, ply);
        (alpha, best_pv)
    }

    // Capture-only quiescence; all evasions when in check
    fn quiescence(&mut self, position: &Position, mut alpha: i32, beta: i32, ply: u32) -> i32 {
        self.nodes += 1;
        self.check_deadline();
        if self.aborted {
            return 0;
        }
        if ply >= MAX_PLY {
            return position.evaluate();
        }
        let in_check = position.is_in_check(position.turn);
        if !in_check {
            let stand_pat = position.evaluate();
            if stand_pat >= beta {
                return stand_pat;
            }
            alpha = alpha.max(stand_pat);
        }
        // In check every evasion is searched; otherwise captures only,
        // generated directly so drops are never enumerated here
        let moves = if in_check {
            position.ordered_moves(self, None, ply)
        } else {
            position.order_moves(position.legal_captures(), self, None, ply)
        };
        if moves.is_empty() {
            // No capture is not mate while a quiet legal move exists
            if in_check || !position.has_legal_move() {
                return -MATE_SCORE + ply as i32;
            }
            return alpha;
        }
        for mv in moves {
            let next = position.apply_unchecked(mv);
            let score = -self.quiescence(&next, -beta, -alpha, ply + 1);
            if self.aborted {
                return 0;
            }
            if score >= beta {
                return score;
            }
            alpha = alpha.max(score);
        }
        alpha
    }
}

// Mate score to ply-relative table form
fn score_to_tt(score: i32, ply: u32) -> i32 {
    if score > MATE_SCORE - 1000 {
        score + ply as i32
    } else if score < -MATE_SCORE + 1000 {
        score - ply as i32
    } else {
        score
    }
}

// Mate score from ply-relative table form
fn score_from_tt(score: i32, ply: u32) -> i32 {
    if score > MATE_SCORE - 1000 {
        score - ply as i32
    } else if score < -MATE_SCORE + 1000 {
        score + ply as i32
    } else {
        score
    }
}

// SplitMix64 finalizer; deterministic Zobrist key source
const fn splitmix64(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

// Side-to-move Zobrist key, present when White moves
const SIDE_KEY: u64 = splitmix64(0x9E37_79B9_7F4A_7C15);

// Piece-square Zobrist key
fn piece_key(piece: Piece, square: Square) -> u64 {
    let index = ((piece.color.index() * 14 + piece.kind.index()) * 81 + square.index()) as u64;
    splitmix64(0xA076_1D64_78BD_642F ^ index)
}

// Hand-count Zobrist key
fn hand_key(color: Color, hand_index: usize, count: u8) -> u64 {
    let index = ((color.index() * 7 + hand_index) * 64 + usize::from(count)) as u64;
    splitmix64(0xE703_7ED1_A0B4_28DB ^ index)
}

// Mobility weight, centipawns per major-piece destination square;
// see `mobility_black` for the term definition and its source
const MOBILITY_WEIGHT: i32 = 4;

// King-ring defense weight, centipawns per defending piece on a
// square adjacent to the king; see `king_ring_black` for the term
// definition and its source
const KING_RING_WEIGHT: i32 = 15;

// King-ring attack weight, centipawns per enemy non-king piece on
// a square adjacent to the king; see `king_ring_black`
const KING_RING_ATTACK_WEIGHT: i32 = 20;

// King-ring attack-cover weight, centipawns per square adjacent
// to the king that an enemy piece attacks; see `king_ring_black`
const KING_RING_COVER_WEIGHT: i32 = 10;

// King-ring defense-cover weight, centipawns per square adjacent
// to the king that an own non-king piece defends; see
// `king_ring_black`
const KING_RING_DEFENSE_COVER_WEIGHT: i32 = 5;

// Board piece evaluation contribution, Black perspective
fn signed_eval(piece: Piece, square: Square) -> i32 {
    let progress = i32::from(match piece.color {
        Color::Black => 9 - square.rank,
        Color::White => square.rank - 1,
    });
    let advancement = match piece.kind {
        PieceKind::Pawn => progress * 6,
        PieceKind::Lance | PieceKind::Knight => progress * 3,
        PieceKind::Silver | PieceKind::Gold => progress * 2,
        _ => 0,
    };
    let value = piece.kind.value() + advancement;
    match piece.color {
        Color::Black => value,
        Color::White => -value,
    }
}

// Hand piece evaluation contribution, Black perspective
fn signed_hand_eval(color: Color, kind: PieceKind) -> i32 {
    match color {
        Color::Black => kind.hand_value(),
        Color::White => -kind.hand_value(),
    }
}

// Mate score magnitude
pub const MATE_SCORE: i32 = 1_000_000;

// Search outcome
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchResult {
    pub best_move: Option<Move>,
    pub score: i32,
    pub nodes: u64,
    pub pv: Vec<Move>,
    // Completed iterative-deepening depth
    pub depth: u32,
}

// Attacked squares from one piece; slider rays stop at the first
// occupied square, inclusive; allocation-free
struct AttackSquares {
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

fn attacks_from(from: Square, piece: Piece, occupied: u128) -> AttackSquares {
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
