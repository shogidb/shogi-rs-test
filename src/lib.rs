//! Shogi rules, SFEN, USI moves, evaluation, and search.
//!
//! Coordinates follow USI: files 1-9, ranks a-i (rank 1 is `a`, the far
//! side from Black). Black (`b` in SFEN) moves toward rank 1.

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

    // Hand slot index, if droppable
    fn hand_index(self) -> Option<usize> {
        HAND_KINDS.iter().position(|&kind| kind == self)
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

// Position: board, hands, side to move, move number
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Position {
    board: [Option<Piece>; 81],
    hands: [[u8; 7]; 2],
    turn: Color,
    move_number: u32,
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
        Ok(Self {
            board,
            hands,
            turn,
            move_number,
        })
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

    // King square of one side, if present
    fn king_square(&self, color: Color) -> Option<Square> {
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

    // Attack test on one square
    fn is_attacked(&self, target: Square, by: Color) -> bool {
        self.board.iter().enumerate().any(|(index, piece)| {
            let Some(piece) = piece else { return false };
            piece.color == by
                && attacks_from(Square::from_index(index), *piece).any(|square| {
                    square == target && self.path_clear(Square::from_index(index), square)
                })
        })
    }

    // Sliding path clearance between adjacent-ray squares
    fn path_clear(&self, from: Square, to: Square) -> bool {
        let delta_file = i16::from(to.file) - i16::from(from.file);
        let delta_rank = i16::from(to.rank) - i16::from(from.rank);
        // Knight jumps have no path to block
        if delta_file != 0 && delta_rank != 0 && delta_file.abs() != delta_rank.abs() {
            return true;
        }
        let step_file = delta_file.signum();
        let step_rank = (i16::from(to.rank) - i16::from(from.rank)).signum();
        let mut file = i16::from(from.file) + step_file;
        let mut rank = i16::from(from.rank) + step_rank;
        while (file, rank) != (i16::from(to.file), i16::from(to.rank)) {
            let square = Square::new(file as u8, rank as u8).expect("ray stays on board");
            if self.piece_at(square).is_some() {
                return false;
            }
            file += step_file;
            rank += step_rank;
        }
        true
    }

    // Check test for one side
    pub fn is_in_check(&self, color: Color) -> bool {
        self.king_square(color)
            .is_some_and(|king| self.is_attacked(king, color.opposite()))
    }

    // Pseudo-legal moves: piece movement, drops, promotion rules
    fn pseudo_legal_moves(&self) -> Vec<Move> {
        let mut moves = Vec::new();
        for (index, piece) in self.board.iter().enumerate() {
            let Some(piece) = piece else { continue };
            if piece.color != self.turn {
                continue;
            }
            let from = Square::from_index(index);
            for to in attacks_from(from, *piece) {
                if !self.path_clear(from, to) {
                    continue;
                }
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
        // Drops, with nifu and dead-square bans
        for (index, kind) in HAND_KINDS.iter().enumerate() {
            if self.hands[self.turn.index()][index] == 0 {
                continue;
            }
            for square_index in 0..81 {
                let to = Square::from_index(square_index);
                if self.board[square_index].is_some() {
                    continue;
                }
                match kind {
                    PieceKind::Pawn | PieceKind::Lance if self.turn.is_dead_rank(to.rank) => {
                        continue;
                    }
                    PieceKind::Knight if self.turn.is_dead_knight_rank(to.rank) => continue,
                    PieceKind::Pawn if self.has_own_pawn_on_file(to.file) => continue,
                    _ => {}
                }
                moves.push(Move::drop(*kind, to));
            }
        }
        moves
    }

    // Nifu test
    fn has_own_pawn_on_file(&self, file: u8) -> bool {
        (1..=9).any(|rank| {
            self.piece_at(Square { file, rank })
                == Some(Piece {
                    color: self.turn,
                    kind: PieceKind::Pawn,
                })
        })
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

    // Apply a move assumed pseudo-legal
    fn apply_unchecked(&self, mv: Move) -> Self {
        let mut next = self.clone();
        if let Some(captured) = next.board[mv.to.index()].take() {
            let index = captured
                .kind
                .base()
                .hand_index()
                .expect("king is never captured");
            next.hands[self.turn.index()][index] += 1;
        }
        match (mv.from, mv.drop) {
            (Some(from), _) => {
                let mut piece = next.board[from.index()].take().expect("origin occupied");
                if mv.promote {
                    piece.kind = piece.kind.promoted().expect("promotable piece");
                }
                next.board[mv.to.index()] = Some(piece);
            }
            (None, Some(kind)) => {
                let index = kind.hand_index().expect("droppable kind");
                next.hands[self.turn.index()][index] -= 1;
                next.board[mv.to.index()] = Some(Piece {
                    color: self.turn,
                    kind,
                });
            }
            (None, None) => unreachable!("move has neither origin nor drop kind"),
        }
        next.turn = self.turn.opposite();
        next.move_number += 1;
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

    // Static evaluation, side-to-move perspective, centipawns
    pub fn evaluate(&self) -> i32 {
        let mut score = 0i32;
        for (index, piece) in self.board.iter().enumerate() {
            let Some(piece) = piece else { continue };
            let square = Square::from_index(index);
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
                Color::Black => score += value,
                Color::White => score -= value,
            }
        }
        for (index, kind) in HAND_KINDS.iter().enumerate() {
            score += i32::from(self.hands[0][index]) * kind.hand_value();
            score -= i32::from(self.hands[1][index]) * kind.hand_value();
        }
        match self.turn {
            Color::Black => score,
            Color::White => -score,
        }
    }

    // Fixed-depth alpha-beta search with quiescence
    pub fn search(&self, depth: u32) -> SearchResult {
        let mut nodes = 0u64;
        let (score, pv) = self.negamax(depth, -MATE_SCORE - 1, MATE_SCORE + 1, 0, &mut nodes);
        SearchResult {
            best_move: pv.first().copied(),
            score,
            nodes,
            pv,
        }
    }

    // Negamax core
    fn negamax(
        &self,
        depth: u32,
        mut alpha: i32,
        beta: i32,
        ply: u32,
        nodes: &mut u64,
    ) -> (i32, Vec<Move>) {
        *nodes += 1;
        if depth == 0 {
            return (self.quiescence(alpha, beta, ply, nodes), Vec::new());
        }
        let mut moves = self.ordered_moves();
        if moves.is_empty() {
            // No legal move loses, in check or not
            return (-MATE_SCORE + ply as i32, Vec::new());
        }
        let mut best_pv = Vec::new();
        for mv in moves.drain(..) {
            let next = self.apply_unchecked(mv);
            let (child_score, child_pv) = next.negamax(depth - 1, -beta, -alpha, ply + 1, nodes);
            let score = -child_score;
            if score > alpha {
                alpha = score;
                best_pv = std::iter::once(mv).chain(child_pv).collect();
                if alpha >= beta {
                    break;
                }
            }
        }
        (alpha, best_pv)
    }

    // Capture-only quiescence
    fn quiescence(&self, mut alpha: i32, beta: i32, ply: u32, nodes: &mut u64) -> i32 {
        *nodes += 1;
        let in_check = self.is_in_check(self.turn);
        if !in_check {
            let stand_pat = self.evaluate();
            if stand_pat >= beta {
                return stand_pat;
            }
            alpha = alpha.max(stand_pat);
        }
        let moves = self.ordered_moves();
        if moves.is_empty() {
            return -MATE_SCORE + ply as i32;
        }
        for mv in moves {
            if !in_check && !self.is_capture(mv) {
                continue;
            }
            let score = -self
                .apply_unchecked(mv)
                .quiescence(-beta, -alpha, ply + 1, nodes);
            if score >= beta {
                return score;
            }
            alpha = alpha.max(score);
        }
        alpha
    }

    // Capture test
    fn is_capture(&self, mv: Move) -> bool {
        mv.from.is_some() && self.piece_at(mv.to).is_some()
    }

    // Legal moves ordered by capture value, then promotion
    fn ordered_moves(&self) -> Vec<Move> {
        let mut moves = self.legal_moves();
        moves.sort_by_key(|mv| {
            let capture = self.piece_at(mv.to).map_or(0, |target| target.kind.value());
            std::cmp::Reverse(capture + if mv.promote { 200 } else { 0 })
        });
        moves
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
}

// Attacked squares from one piece, ignoring blockers; allocation-free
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

fn attacks_from(from: Square, piece: Piece) -> AttackSquares {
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
    // Sliding rays; blockers handled by caller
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
        }
    }
    squares
}
