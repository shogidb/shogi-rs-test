//! Core shogi vocabulary: colors, pieces, squares, moves, and errors.

use std::fmt;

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
    pub(crate) fn forward(self) -> i8 {
        match self {
            Self::Black => -1,
            Self::White => 1,
        }
    }

    // Promotion zone test
    pub(crate) fn in_promotion_zone(self, rank: u8) -> bool {
        match self {
            Self::Black => rank <= 3,
            Self::White => rank >= 7,
        }
    }

    // Dead rank test for pawn and lance
    pub(crate) fn is_dead_rank(self, rank: u8) -> bool {
        match self {
            Self::Black => rank == 1,
            Self::White => rank == 9,
        }
    }

    // Dead rank test for knight
    pub(crate) fn is_dead_knight_rank(self, rank: u8) -> bool {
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
    pub(crate) fn from_letter(letter: char, promoted: bool) -> Option<Self> {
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
    pub(crate) fn index(self) -> usize {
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
    pub(crate) fn hand_index(self) -> Option<usize> {
        HAND_KINDS.iter().position(|&kind| kind == self)
    }

    // Major piece test: bishop, rook, and their promoted forms
    pub(crate) fn is_major(self) -> bool {
        matches!(self, Self::Bishop | Self::Rook | Self::Horse | Self::Dragon)
    }

    // Board material value in centipawns
    pub(crate) fn value(self) -> i32 {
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
    pub(crate) fn hand_value(self) -> i32 {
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
    pub(crate) fn index(self) -> usize {
        usize::from(self.rank - 1) * 9 + usize::from(9 - self.file)
    }

    // Square from board array index
    pub(crate) fn from_index(index: usize) -> Self {
        Self {
            file: 9 - (index % 9) as u8,
            rank: (index / 9) as u8 + 1,
        }
    }

    // USI square parse
    pub(crate) fn parse(text: &str) -> Option<Self> {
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
pub(crate) const ALL_SQUARES: u128 = (1u128 << 81) - 1;

// Single-square bitboard
pub(crate) fn square_bit(index: usize) -> u128 {
    1u128 << index
}
