// Formal legal-move and check tests: expectations from shogi rules

mod common;

use common::usi_moves;
use shogigod::{Color, Position};

#[test]
fn promotion_optional_and_forced() {
    // Bishop entering the zone may promote or not
    let position = Position::startpos();
    let moves = usi_moves(&position);
    assert!(moves.contains(&"7g7f".to_owned()));
    // Pawn on the last rank must promote
    let position = Position::from_sfen("8k/4P4/9/9/9/9/9/9/8K b - 1").unwrap();
    let moves = usi_moves(&position);
    assert!(moves.contains(&"5b5a+".to_owned()));
    assert!(!moves.contains(&"5b5a".to_owned()));
    // Knight reaching the last two ranks must promote
    let position = Position::from_sfen("8k/9/4N4/9/9/9/9/9/8K b - 1").unwrap();
    let moves = usi_moves(&position);
    assert!(moves.contains(&"5c4a+".to_owned()));
    assert!(!moves.contains(&"5c4a".to_owned()));
    // Bishop move inside the zone offers both forms
    let position = Position::from_sfen("8k/9/9/9/9/9/9/1B7/8K b - 1").unwrap();
    let moves = usi_moves(&position);
    assert!(moves.contains(&"8h2b+".to_owned()));
    assert!(moves.contains(&"8h2b".to_owned()));
}

#[test]
fn drop_bans_nifu_and_dead_squares() {
    let position = Position::from_sfen("8k/9/9/9/9/9/2P6/9/8K b PLNG 1").unwrap();
    let moves = usi_moves(&position);
    // Nifu: file 7 already has a Black pawn
    assert!(!moves.iter().any(|mv| mv.starts_with("P*7")));
    assert!(moves.contains(&"P*6e".to_owned()));
    // Dead squares
    assert!(!moves.contains(&"P*5a".to_owned()));
    assert!(!moves.contains(&"L*5a".to_owned()));
    assert!(!moves.contains(&"N*5a".to_owned()));
    assert!(!moves.contains(&"N*5b".to_owned()));
    // Gold drop has no dead square
    assert!(moves.contains(&"G*5a".to_owned()));
}

#[test]
fn uchifuzume_pawn_drop_mate_is_illegal() {
    // P*1b would be checkmate by pawn drop; L*1b mate is legal
    let position = Position::from_sfen("8k/6S2/7G1/9/9/9/9/9/K6R1 b PL 1").unwrap();
    let moves = usi_moves(&position);
    assert!(!moves.contains(&"P*1b".to_owned()));
    assert!(moves.contains(&"L*1b".to_owned()));
}

#[test]
fn king_safety_and_check_evasion() {
    // Black king in check from rook on file 5; only evasions are legal
    let position = Position::from_sfen("4r3k/9/9/9/9/9/9/9/4K4 b - 1").unwrap();
    assert!(position.is_in_check(Color::Black));
    let moves = usi_moves(&position);
    assert!(moves.contains(&"5i4i".to_owned()));
    assert!(moves.contains(&"5i6i".to_owned()));
    assert!(!moves.contains(&"5i5h".to_owned()));
}

#[test]
fn pinned_piece_cannot_expose_king() {
    // Silver on file 5 shields the king from the rook
    let position = Position::from_sfen("4r3k/9/9/9/9/9/9/4S4/4K4 b - 1").unwrap();
    let moves = usi_moves(&position);
    assert!(!moves.contains(&"5h4g".to_owned()));
    assert!(moves.contains(&"5h5g".to_owned()));
}

#[test]
fn knight_jumps_over_pieces() {
    let position = Position::from_sfen("8k/9/9/9/4P4/4P4/4N4/9/8K b - 1").unwrap();
    let moves = usi_moves(&position);
    assert!(moves.contains(&"5g4e".to_owned()));
    assert!(moves.contains(&"5g6e".to_owned()));
}

#[test]
fn check_detection_by_piece_kind() {
    // Expectations from piece movement rules; Black king on 5e unless noted
    let black_in_check = |sfen: &str| Position::from_sfen(sfen).unwrap().is_in_check(Color::Black);
    // Rook ray blocked by an intervening pawn; unblocked ray checks
    assert!(!black_in_check("4r3k/9/9/9/4P4/9/9/4K4/9 b - 1"));
    assert!(black_in_check("4r3k/9/9/9/9/9/9/4K4/9 b - 1"));
    // White lance slides toward rank 9; a pawn blocks it
    assert!(black_in_check("4l3k/9/9/9/9/9/9/9/4K4 b - 1"));
    assert!(!black_in_check("4l3k/9/9/9/4P4/9/9/9/4K4 b - 1"));
    // Black lance checks only toward rank 1
    let lance = Position::from_sfen("4k4/9/9/9/9/9/9/9/K3L4 b - 1").unwrap();
    assert!(lance.is_in_check(Color::White));
    let lance = Position::from_sfen("K3L4/9/9/9/9/9/9/9/4k4 b - 1").unwrap();
    assert!(!lance.is_in_check(Color::White));
    // Horse: orthogonal step and diagonal slide, no orthogonal slide
    assert!(black_in_check("8k/9/9/4+b4/4K4/9/9/9/9 b - 1"));
    assert!(!black_in_check("8k/9/4+b4/9/4K4/9/9/9/9 b - 1"));
    assert!(black_in_check("8k/9/6+b2/9/4K4/9/9/9/9 b - 1"));
    // Dragon: diagonal step and orthogonal slide, no diagonal slide
    assert!(black_in_check("8k/9/9/5+r3/4K4/9/9/9/9 b - 1"));
    assert!(!black_in_check("8k/9/6+r2/9/4K4/9/9/9/9 b - 1"));
    assert!(black_in_check("4+r3k/9/9/9/4K4/9/9/9/9 b - 1"));
    // Knight jumps two ranks forward, never backward
    assert!(black_in_check("8k/9/5n3/9/4K4/9/9/9/9 b - 1"));
    assert!(!black_in_check("8k/9/9/9/4K4/9/5n3/9/9 b - 1"));
    // Gold and promoted pawn: no back-diagonal attack, straight back yes
    assert!(!black_in_check("8k/9/9/9/4K4/5g3/9/9/9 b - 1"));
    assert!(black_in_check("8k/9/9/9/4K4/4g4/9/9/9 b - 1"));
    assert!(!black_in_check("8k/9/9/9/4K4/5+p3/9/9/9 b - 1"));
    assert!(black_in_check("8k/9/9/9/4K4/4+p4/9/9/9 b - 1"));
    // Silver: back-diagonal yes, sideways no
    assert!(black_in_check("8k/9/9/9/4K4/5s3/9/9/9 b - 1"));
    assert!(!black_in_check("8k/9/9/9/4Ks3/9/9/9/9 b - 1"));
    // Pawn attacks straight forward only
    assert!(black_in_check("8k/9/9/4p4/4K4/9/9/9/9 b - 1"));
    assert!(!black_in_check("8k/9/9/9/4K4/4p4/9/9/9 b - 1"));
}
