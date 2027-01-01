// Formal SFEN, move application, and hash tests: expectations from
// shogi rules and SFEN/USI notation

use shogigod::{Color, PieceKind, Position, STARTPOS_SFEN};

#[test]
fn sfen_round_trip_startpos() {
    assert_eq!(Position::startpos().to_sfen(), STARTPOS_SFEN);
}

#[test]
fn sfen_round_trip_hands_and_promoted() {
    // Canonical hand order: Black RBGSNLP, then White rbgsnlp
    let sfen = "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b RB2G3Prb2g3p 1";
    assert_eq!(Position::from_sfen(sfen).unwrap().to_sfen(), sfen);
    let promoted = "8k/9/7+G1/9/4+P4/9/9/9/8K b - 1";
    // +G is not a piece; promoted gold does not exist
    assert!(Position::from_sfen(promoted).is_err());
    let promoted = "8k/9/9/9/4+P4/9/9/9/8K w - 2";
    assert_eq!(Position::from_sfen(promoted).unwrap().to_sfen(), promoted);
}

#[test]
fn sfen_rejects_malformed() {
    for bad in [
        "",
        "9/9/9 b - 1",
        "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL x - 1",
        "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b K 1",
        "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 0",
        "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSN b - 1",
    ] {
        assert!(Position::from_sfen(bad).is_err(), "{bad}");
    }
}

#[test]
fn apply_moves_updates_sfen() {
    let position = Position::startpos()
        .apply_usi("7g7f")
        .unwrap()
        .apply_usi("3c3d")
        .unwrap();
    assert_eq!(
        position.to_sfen(),
        "lnsgkgsnl/1r5b1/pppppp1pp/6p2/9/2P6/PP1PPPPPP/1B5R1/LNSGKGSNL b - 3"
    );
    assert_eq!(position.turn(), Color::Black);
    assert_eq!(position.move_number(), 3);
}

#[test]
fn capture_goes_to_hand_demoted() {
    // Black rook captures promoted pawn; pawn enters hand unpromoted
    let position = Position::from_sfen("8k/9/9/9/4+p4/9/9/9/4R3K b - 1").unwrap();
    let next = position.apply_usi("5i5e").unwrap();
    assert_eq!(next.hand_count(Color::Black, PieceKind::Pawn), 1);
    assert!(next.to_sfen().contains(" b P ") || next.to_sfen().contains(" w P "));
}

#[test]
fn hash_is_transposition_invariant() {
    // Same position by two move orders: same SFEN, same hash
    let mut first = Position::startpos();
    for mv in ["7g7f", "3c3d", "2g2f", "8c8d"] {
        first = first.apply_usi(mv).unwrap();
    }
    let mut second = Position::startpos();
    for mv in ["2g2f", "8c8d", "7g7f", "3c3d"] {
        second = second.apply_usi(mv).unwrap();
    }
    assert_eq!(first.to_sfen(), second.to_sfen());
    assert_eq!(first.hash(), second.hash());
    // Hand pieces and side to move enter the hash
    let with_pawn =
        Position::from_sfen("lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b P 1")
            .unwrap();
    assert_ne!(with_pawn.hash(), Position::startpos().hash());
    let white_to_move =
        Position::from_sfen("lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w - 1")
            .unwrap();
    assert_ne!(white_to_move.hash(), Position::startpos().hash());
}
