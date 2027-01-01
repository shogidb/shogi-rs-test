//! Game-level rules: repetition, perpetual check, and entering-king
//! declaration. Semantics follow the official rules as documented in
//! the companion TypeScript implementation (shogi-js-test `rules.ts`,
//! same repository family), restated here from the rules themselves.

use crate::position::Position;
use crate::types::Color;

// Outcome of repetition adjudication at a game's final position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RepetitionOutcome {
    // Fewer than four occurrences of the final position.
    None { occurrences: u32 },
    // Fourfold repetition; `mutual` marks mutual perpetual check
    // (both sides checked on their cycle moves), which is a draw
    // because the loss rule names one side only.
    Draw { occurrences: u32, mutual: bool },
    // Fourfold repetition with exactly one side checking on all of
    // its cycle moves; that side loses.
    PerpetualLoss { occurrences: u32, loser: Color },
}

// Game history for adjudication: position identity hashes plus,
// per position after the first, whether the move into it gave
// check. Position identity is board, hands, and side to move only,
// which the incremental Zobrist hash already encodes (move number
// excluded).
#[derive(Clone, Debug)]
pub struct GameHistory {
    initial_turn: Color,
    hashes: Vec<u64>,
    checks: Vec<bool>,
}

impl GameHistory {
    pub fn new(position: &Position) -> Self {
        Self {
            initial_turn: position.turn(),
            hashes: vec![position.hash()],
            checks: vec![false],
        }
    }

    // Record one applied position; `check` says whether the move
    // into it left the side to move in check.
    pub fn push(&mut self, position: &Position) {
        self.hashes.push(position.hash());
        self.checks.push(position.is_in_check(position.turn()));
    }

    pub fn hashes(&self) -> &[u64] {
        &self.hashes
    }

    // Repetition adjudication at the final position.
    pub fn repetition_outcome(&self) -> RepetitionOutcome {
        let Some(&final_hash) = self.hashes.last() else {
            return RepetitionOutcome::None { occurrences: 0 };
        };
        let indices: Vec<usize> = self
            .hashes
            .iter()
            .enumerate()
            .filter(|&(_, &hash)| hash == final_hash)
            .map(|(index, _)| index)
            .collect();
        let occurrences = indices.len() as u32;
        if occurrences < 4 {
            return RepetitionOutcome::None { occurrences };
        }
        // Cycle moves run from the first occurrence to the fourth;
        // play past the fourth cannot change the outcome.
        let start = indices[0];
        let fourth = indices[3];
        let mut perpetual: [bool; 2] = [false, false];
        for color in [Color::Black, Color::White] {
            let index = color.index();
            let mut own_moves = 0u32;
            let mut all_check = true;
            for i in start..fourth {
                // The transition i -> i + 1 belongs to the mover of
                // position i + 1; the initial position has no mover.
                if i == 0 || self.mover(i + 1) != color {
                    continue;
                }
                own_moves += 1;
                if !self.checks[i + 1] {
                    all_check = false;
                }
            }
            if own_moves > 0 && all_check {
                perpetual[index] = true;
            }
        }
        if perpetual[0] && !perpetual[1] {
            return RepetitionOutcome::PerpetualLoss {
                occurrences,
                loser: Color::Black,
            };
        }
        if perpetual[1] && !perpetual[0] {
            return RepetitionOutcome::PerpetualLoss {
                occurrences,
                loser: Color::White,
            };
        }
        RepetitionOutcome::Draw {
            occurrences,
            mutual: perpetual[0] && perpetual[1],
        }
    }

    // Side that moved into position `i` (i >= 1).
    fn mover(&self, i: usize) -> Color {
        if (i - 1) % 2 == 0 {
            self.initial_turn
        } else {
            self.initial_turn.opposite()
        }
    }
}

// Enemy camp ranks for a color: 1-3 for Black, 7-9 for White.
fn in_enemy_camp(color: Color, rank: u8) -> bool {
    match color {
        Color::Black => rank <= 3,
        Color::White => rank >= 7,
    }
}

// Declaration points: enemy-camp pieces plus hand; rook and bishop
// count 5, everything else 1; the king is excluded.
pub fn entering_king_points(position: &Position, color: Color) -> u32 {
    let mut points = 0u32;
    for file in 1..=9u8 {
        for rank in 1..=9u8 {
            let Some(square) = crate::types::Square::new(file, rank) else {
                continue;
            };
            let Some(piece) = position.piece_at(square) else {
                continue;
            };
            if piece.color != color || piece.kind == crate::types::PieceKind::King {
                continue;
            }
            if !in_enemy_camp(color, rank) {
                continue;
            }
            points += match piece.kind.base() {
                crate::types::PieceKind::Rook | crate::types::PieceKind::Bishop => 5,
                _ => 1,
            };
        }
    }
    for kind in crate::types::HAND_KINDS {
        let count = position.hand_count(color, kind);
        points += match kind {
            crate::types::PieceKind::Rook | crate::types::PieceKind::Bishop => 5 * count,
            _ => count,
        } as u32;
    }
    points
}

// Own pieces in the enemy camp, king excluded.
pub fn pieces_in_enemy_camp(position: &Position, color: Color) -> u32 {
    (1..=9u8)
        .flat_map(|file| (1..=9u8).map(move |rank| (file, rank)))
        .filter(|&(file, rank)| {
            in_enemy_camp(color, rank)
                && position
                    .piece_at(crate::types::Square::new(file, rank).expect("square on board"))
                    .is_some_and(|piece| {
                        piece.color == color && piece.kind != crate::types::PieceKind::King
                    })
        })
        .count() as u32
}

// Whether the king stands in the enemy camp.
pub fn king_in_enemy_camp(position: &Position, color: Color) -> bool {
    position
        .king_square(color)
        .is_some_and(|king| in_enemy_camp(color, king.rank))
}

// 27-point declaration threshold: Black 28, White 27.
pub fn entering_king_threshold(color: Color) -> u32 {
    match color {
        Color::Black => 28,
        Color::White => 27,
    }
}

// 27-point entering-king declaration eligibility for one color.
pub fn can_declare_entering_king(position: &Position, color: Color) -> bool {
    king_in_enemy_camp(position, color)
        && pieces_in_enemy_camp(position, color) >= 10
        && entering_king_points(position, color) >= entering_king_threshold(color)
        && !position.is_in_check(color)
}

// Why a declaration is not valid, in declaration-procedure terms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeclarationRejection {
    NotOwnTurn,
    KingNotInEnemyCamp,
    FewerThan10PiecesInEnemyCamp,
    InsufficientPoints,
    InCheck,
    MoveCount500OrMore,
}

impl DeclarationRejection {
    pub fn name(self) -> &'static str {
        match self {
            Self::NotOwnTurn => "not-own-turn",
            Self::KingNotInEnemyCamp => "king-not-in-enemy-camp",
            Self::FewerThan10PiecesInEnemyCamp => "fewer-than-10-pieces-in-enemy-camp",
            Self::InsufficientPoints => "insufficient-points",
            Self::InCheck => "in-check",
            Self::MoveCount500OrMore => "move-count-500-or-more",
        }
    }
}

// Declaration procedure check result.
#[derive(Clone, Debug)]
pub struct DeclarationCheck {
    pub valid: bool,
    pub points: u32,
    pub threshold: u32,
    pub rejections: Vec<DeclarationRejection>,
}

// Shared declaration conditions, points threshold aside.
fn declaration_rejections(
    position: &Position,
    color: Color,
    rejections: &mut Vec<DeclarationRejection>,
) {
    if position.turn() != color {
        rejections.push(DeclarationRejection::NotOwnTurn);
    }
    if !king_in_enemy_camp(position, color) {
        rejections.push(DeclarationRejection::KingNotInEnemyCamp);
    }
    if pieces_in_enemy_camp(position, color) < 10 {
        rejections.push(DeclarationRejection::FewerThan10PiecesInEnemyCamp);
    }
    if position.is_in_check(color) {
        rejections.push(DeclarationRejection::InCheck);
    }
}

// Check a 27-point declaration, listing every failure.
pub fn check_entering_king_declaration(position: &Position, color: Color) -> DeclarationCheck {
    let points = entering_king_points(position, color);
    let threshold = entering_king_threshold(color);
    let mut rejections = Vec::new();
    declaration_rejections(position, color, &mut rejections);
    if points < threshold {
        rejections.push(DeclarationRejection::InsufficientPoints);
    }
    DeclarationCheck {
        valid: rejections.is_empty(),
        points,
        threshold,
        rejections,
    }
}

// Official entering-king declaration result: 31+ wins, 24-30 draws,
// any unmet condition loses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OfficialOutcome {
    Win,
    Draw,
    Loss,
}

#[derive(Clone, Debug)]
pub struct OfficialDeclarationCheck {
    pub valid: bool,
    pub outcome: OfficialOutcome,
    pub points: u32,
    pub rejections: Vec<DeclarationRejection>,
}

// Check an official entering-king declaration. Points count hand
// plus enemy-camp pieces only. A declaration below 500 moves wins
// at 31+ points and draws at 24-30; any unmet condition loses for
// the declaring side.
pub fn check_official_entering_king_declaration(
    position: &Position,
    color: Color,
    move_count: Option<u32>,
) -> OfficialDeclarationCheck {
    let points = entering_king_points(position, color);
    let mut rejections = Vec::new();
    declaration_rejections(position, color, &mut rejections);
    if points < 24 {
        rejections.push(DeclarationRejection::InsufficientPoints);
    }
    if move_count.is_some_and(|count| count >= 500) {
        rejections.push(DeclarationRejection::MoveCount500OrMore);
    }
    let valid = rejections.is_empty();
    let outcome = if !valid {
        OfficialOutcome::Loss
    } else if points >= 31 {
        OfficialOutcome::Win
    } else {
        OfficialOutcome::Draw
    };
    OfficialDeclarationCheck {
        valid,
        outcome,
        points,
        rejections,
    }
}
