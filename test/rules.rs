// Formal game-rules tests: expectations from the rules of shogi
// (fourfold repetition, perpetual-check loss, entering-king
// declaration, piece-set legality), never from implementation output.

use shogigod::rules::{
    GameHistory, OfficialOutcome, RepetitionOutcome, can_declare_entering_king,
    check_entering_king_declaration, check_official_entering_king_declaration,
    entering_king_points,
};
use shogigod::{Color, Position};

#[test]
fn fourfold_repetition_is_a_draw() {
    // Two bare kings and two golds shuffling sideways; the position
    // after every four plies is identical, and no check is given.
    let start = Position::from_sfen("4k4/9/9/9/5G3/3g5/9/9/4K4 b - 1").unwrap();
    let mut history = GameHistory::new(&start);
    let mut position = start.clone();
    for mv in [
        "4e5e", "6f6e", "5e4e", "6e6f", "4e5e", "6f6e", "5e4e", "6e6f",
    ] {
        position = position.apply_usi(mv).unwrap();
        history.push(&position);
    }
    match history.repetition_outcome() {
        RepetitionOutcome::None { occurrences } => {
            assert_eq!(occurrences, 3);
        }
        other => panic!("expected no adjudication before four occurrences: {other:?}"),
    }
    for mv in ["4e5e", "6f6e", "5e4e", "6e6f"] {
        position = position.apply_usi(mv).unwrap();
        history.push(&position);
    }
    match history.repetition_outcome() {
        RepetitionOutcome::Draw {
            occurrences,
            mutual,
        } => {
            assert_eq!(occurrences, 4);
            assert!(!mutual);
        }
        other => panic!("expected a fourfold draw: {other:?}"),
    }
}

#[test]
fn perpetual_check_loses_for_the_checker() {
    // A rook shuttles between files 5 and 4, checking the king after
    // each of its own moves; the checker (Black) loses on the fourth
    // occurrence.
    let start = Position::from_sfen("4k4/9/9/4R4/9/9/9/9/4K4 w - 1").unwrap();
    assert!(start.is_in_check(Color::White));
    let mut history = GameHistory::new(&start);
    let mut position = start.clone();
    for mv in [
        "5a4a", "5d4d", "4a5a", "4d5d", "5a4a", "5d4d", "4a5a", "4d5d",
    ] {
        position = position.apply_usi(mv).unwrap();
        history.push(&position);
    }
    match history.repetition_outcome() {
        RepetitionOutcome::None { occurrences } => {
            assert_eq!(occurrences, 3);
        }
        other => panic!("expected no adjudication before four occurrences: {other:?}"),
    }
    for mv in ["5a4a", "5d4d", "4a5a", "4d5d"] {
        position = position.apply_usi(mv).unwrap();
        history.push(&position);
    }
    match history.repetition_outcome() {
        RepetitionOutcome::PerpetualLoss { occurrences, loser } => {
            assert_eq!(occurrences, 4);
            assert_eq!(loser, Color::Black);
        }
        other => panic!("expected a perpetual-check loss: {other:?}"),
    }
}

#[test]
fn entering_king_declaration_passes_at_the_threshold() {
    // Black king 9a with rook, bishop, two golds, and seven pawns in
    // the camp (11 pieces, 19 points) plus rook and bishop in hand
    // (10 points, 29 total): declarable under the 27-point rule, a
    // draw under the official 24-30 band. Golds count 1 point each.
    let position = Position::from_sfen("K1R1B1PPP/2GG4P/6PPP/9/9/9/9/9/4k4 b RB 1").unwrap();
    assert_eq!(entering_king_points(&position, Color::Black), 29);
    assert!(can_declare_entering_king(&position, Color::Black));
    let check = check_entering_king_declaration(&position, Color::Black);
    assert!(check.valid);
    assert!(check.rejections.is_empty());
    let official = check_official_entering_king_declaration(&position, Color::Black, Some(10));
    assert!(official.valid);
    assert_eq!(official.outcome, OfficialOutcome::Draw);
}

#[test]
fn official_declaration_rejects_and_loses_below_the_conditions() {
    // King in camp but only two camp pawns and no hand: not
    // declarable, and an attempted official declaration loses.
    let position = Position::from_sfen("K6PP/9/9/9/9/9/9/9/4k4 b - 1").unwrap();
    assert!(!can_declare_entering_king(&position, Color::Black));
    let official = check_official_entering_king_declaration(&position, Color::Black, Some(10));
    assert!(!official.valid);
    assert_eq!(official.outcome, OfficialOutcome::Loss);
    assert!(
        official
            .rejections
            .iter()
            .any(|r| r.name() == "fewer-than-10-pieces-in-enemy-camp")
    );
    assert!(
        official
            .rejections
            .iter()
            .any(|r| r.name() == "insufficient-points")
    );
}

#[test]
fn piece_set_validation_rejects_illegal_positions() {
    // Two Black kings.
    assert!(Position::from_sfen("4k4/9/9/9/9/9/9/4K4/4K4 b - 1").is_err());
    // No Black king.
    assert!(Position::from_sfen("4k4/9/9/9/9/9/9/9/9 b - 1").is_err());
    // Nineteen Black pawns on board and hand.
    assert!(Position::from_sfen("4K4/PPPPPPPPP/PPPPPPPPP/9/9/9/9/9/4k4 b P 1").is_err());
    // Three Black rooks (two on board, one in hand).
    assert!(Position::from_sfen("4k4/9/9/9/9/9/9/R7/R3K3 b R 1").is_err());
    // The piece set of the initial position is legal.
    assert!(Position::startpos().to_sfen().ends_with(" b - 1"));
}
