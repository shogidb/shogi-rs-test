//! Static evaluation: incremental material, mobility, and king-ring terms.

use crate::attacks::{is_attacked, is_defended};
use crate::position::Position;
use crate::types::{Color, HAND_KINDS, Piece, PieceKind, Square};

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
pub(crate) fn signed_eval(piece: Piece, square: Square) -> i32 {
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
pub(crate) fn signed_hand_eval(color: Color, kind: PieceKind) -> i32 {
    match color {
        Color::Black => kind.hand_value(),
        Color::White => -kind.hand_value(),
    }
}

impl Position {
    // Static evaluation, side-to-move perspective, centipawns;
    // incremental material total plus major-piece mobility and
    // king-ring defense, attack, and attack and defense cover
    pub fn evaluate(&self) -> i32 {
        debug_assert_eq!(self.eval_black, compute_eval_black(self));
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
                    if is_attacked(self, square, color.opposite()) {
                        covered += 1;
                    }
                    // Defense cover: own non-king piece defends it
                    if is_defended(self, square, color) {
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
}

// Material evaluation from scratch, Black perspective, mobility
// and king-ring terms excluded; incremental total must agree
pub(crate) fn compute_eval_black(position: &Position) -> i32 {
    let mut score = 0i32;
    for (index, piece) in position.board.iter().enumerate() {
        let Some(piece) = piece else { continue };
        score += signed_eval(*piece, Square::from_index(index));
    }
    for (index, kind) in HAND_KINDS.iter().enumerate() {
        score += i32::from(position.hands[0][index]) * kind.hand_value();
        score -= i32::from(position.hands[1][index]) * kind.hand_value();
    }
    score
}
