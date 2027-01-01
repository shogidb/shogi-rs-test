//! Legal move generation and move classification.

use crate::attacks::attacks_from;
use crate::position::Position;
use crate::types::{ALL_SQUARES, HAND_KINDS, Move, PieceKind, Square};

impl Position {
    // Pseudo-legal moves: piece movement, drops, promotion rules.
    // Order is board-index order for board moves, then hand-kind and
    // board-index order for drops; search node counts depend on it
    pub(crate) fn pseudo_legal_moves(&self) -> Vec<Move> {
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
    pub(crate) fn is_legal(&self, mv: Move) -> bool {
        let next = self.apply_unchecked(mv);
        if next.is_in_check(self.turn) {
            return false;
        }
        // Uchifuzume: mate by pawn drop is illegal
        !(mv.drop == Some(PieceKind::Pawn) && next.is_in_check(next.turn) && !next.has_legal_move())
    }

    // Any legal move exists, early exit
    pub(crate) fn has_legal_move(&self) -> bool {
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
    pub(crate) fn legal_captures(&self) -> Vec<Move> {
        self.pseudo_legal_moves()
            .into_iter()
            .filter(|mv| self.is_capture(*mv) && self.is_legal(*mv))
            .collect()
    }

    // Capture test
    pub(crate) fn is_capture(&self, mv: Move) -> bool {
        mv.from.is_some() && self.piece_at(mv.to).is_some()
    }
}
