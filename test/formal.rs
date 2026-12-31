// Formal tests: expectations from shogi rules and SFEN/USI notation

use shogi_rs_test::{Color, Move, PieceKind, Position, STARTPOS_SFEN};

// Legal move USI list
fn usi_moves(position: &Position) -> Vec<String> {
    position
        .legal_moves()
        .iter()
        .map(|mv| mv.to_usi())
        .collect()
}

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
fn perft_startpos_matches_rule_counts() {
    // Known legal-move path counts from the initial position
    let position = Position::startpos();
    assert_eq!(position.perft(1), 30);
    assert_eq!(position.perft(2), 900);
    assert_eq!(position.perft(3), 25_470);
}

#[test]
fn usi_move_round_trip() {
    for text in ["7g7f", "8h2b+", "P*5e", "9i9h", "1a1b+"] {
        assert_eq!(Move::from_usi(text).unwrap().to_usi(), text);
    }
    for bad in ["", "7g", "7g7", "K*5e", "P*5j", "0g7f", "7g7f++"] {
        assert!(Move::from_usi(bad).is_err(), "{bad}");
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
    let position = Position::from_sfen("8k/6S2/7G1/9/9/9/9/9/7R1 b PL 1").unwrap();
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
fn evaluation_is_antisymmetric_under_color_swap() {
    // Startpos is symmetric; side to move flips the sign convention only
    assert_eq!(Position::startpos().evaluate(), 0);
    // Extra Black pawn in hand is positive for Black to move
    let position =
        Position::from_sfen("lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b P 1")
            .unwrap();
    assert!(position.evaluate() > 0);
    let position =
        Position::from_sfen("lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w p 1")
            .unwrap();
    assert!(position.evaluate() > 0);
}

#[test]
fn search_finds_mate_in_one() {
    let position = Position::from_sfen("8k/9/7G1/9/9/9/9/9/7R1 b G 1").unwrap();
    let result = position.search(2);
    let best = result.best_move.expect("a mating move exists");
    let next = position.apply(best).unwrap();
    assert!(next.legal_moves().is_empty());
    assert!(result.score > 900_000);
    assert!(result.nodes > 0);
}

#[test]
fn search_startpos_returns_legal_move() {
    let position = Position::startpos();
    let result = position.search(2);
    let best = result.best_move.expect("legal move exists");
    assert!(position.legal_moves().contains(&best));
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

#[test]
fn search_finds_mate_in_three() {
    // No mate in one; the principal variation mates in three plies
    let position = Position::from_sfen("8k/9/6G2/9/9/9/9/9/6R2 b - 1").unwrap();
    assert!(position.search(1).score < 900_000);
    let result = position.search(4);
    assert_eq!(result.score, 999_997);
    assert_eq!(result.pv.len(), 3);
    let mut next = position.clone();
    for mv in &result.pv {
        next = next.apply(*mv).unwrap();
    }
    assert!(next.legal_moves().is_empty());
}

#[test]
fn search_is_deterministic_and_pv_legal() {
    let position = Position::startpos();
    let first = position.search(3);
    let second = position.search(3);
    assert_eq!(first.score, second.score);
    assert_eq!(first.best_move, second.best_move);
    assert_eq!(first.nodes, second.nodes);
    assert_eq!(first.depth, 3);
    let mut next = position.clone();
    for mv in &first.pv {
        next = next.apply(*mv).unwrap();
    }
}

#[test]
fn timed_search_returns_legal_move() {
    use std::time::Duration;
    let position = Position::startpos();
    let result = position.search_timed(12, Duration::from_millis(1));
    let best = result.best_move.expect("legal move exists");
    assert!(position.legal_moves().contains(&best));
}

#[test]
fn evaluation_after_capture_matches_material() {
    // Rook captures promoted pawn: rook 1040 plus pawn in hand 115
    // plus rook mobility on 5e (8 file squares and 8 rank squares,
    // 4 centipawns each = 64); White to move sees the negative
    let position = Position::from_sfen("8k/9/9/9/4+p4/9/9/9/4R3K b - 1").unwrap();
    let next = position.apply_usi("5i5e").unwrap();
    assert_eq!(next.evaluate(), -1219);
}

#[test]
fn major_piece_mobility_counts_destinations() {
    // Expectations from bishop movement rules and the defined weight
    // of 4 centipawns per destination square; bishop value is 890.
    // Bishop on 5e: two diagonals have 4 squares, the two toward
    // file 1 stop before the kings on 1a and 1i with 3 each, and
    // king squares are not destinations: 890 + 14*4. The bishop
    // also attacks 2b, a ring square of the White king on 1a,
    // for 10 attack-cover centipawns against White, and defends
    // 2h, a ring square of the Black king on 1i, for 5
    // defense-cover centipawns
    let center = Position::from_sfen("8k/9/9/9/4B4/9/9/9/8K b - 1").unwrap();
    assert_eq!(center.evaluate(), 961);
    // Bishop on 9i reaches only one diagonal, 7 squares before the
    // king on 1a, and attacks ring square 2b: 890 + 7*4 + 10
    let corner = Position::from_sfen("8k/9/9/9/9/9/9/9/B7K b - 1").unwrap();
    assert_eq!(corner.evaluate(), 928);
    // Color-swapped mirror, White to move, evaluates identically
    let mirror = Position::from_sfen("8K/9/9/9/4b4/9/9/9/8k w - 1").unwrap();
    assert_eq!(mirror.evaluate(), center.evaluate());
    // Enemy pawn on 6d is a capture destination and stops that ray
    // (4 squares become 1): mobility 11 squares; White pawn value
    // 100 + advancement 18
    let blocked_by_enemy = Position::from_sfen("8k/9/9/3p5/4B4/9/9/9/8K b - 1").unwrap();
    assert_eq!(blocked_by_enemy.evaluate(), 890 + 11 * 4 - 118 + 10 + 5);
    // Own pawn on 6d is not a destination and stops that ray
    // (4 squares become 0): mobility 10 squares; Black pawn value
    // 100 + advancement 30
    let blocked_by_own = Position::from_sfen("8k/9/9/3P5/4B4/9/9/9/8K b - 1").unwrap();
    assert_eq!(blocked_by_own.evaluate(), 890 + 10 * 4 + 130 + 10 + 5);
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
    let lance = Position::from_sfen("4k4/9/9/9/9/9/9/9/4L4 b - 1").unwrap();
    assert!(lance.is_in_check(Color::White));
    let lance = Position::from_sfen("4L4/9/9/9/9/9/9/9/4k4 b - 1").unwrap();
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

#[test]
fn king_ring_defense_counts_adjacent_defenders() {
    // Expectations from the defined term: 15 centipawns per own
    // gold, silver, or gold-moving promoted piece on a square
    // adjacent to the king; material values gold 690, silver 640
    // plus advancement, pawn 100, promoted pawn 690.
    // Kings alone: no defenders, no mobility
    let bare = Position::from_sfen("8k/9/9/9/9/9/9/9/4K4 b - 1").unwrap();
    assert_eq!(bare.evaluate(), 0);
    // Gold beside the king is one defender and defends ring
    // squares 5h and 4h: 690 + 15 + 2*5 defense cover
    let one_gold = Position::from_sfen("8k/9/9/9/9/9/9/9/4KG3 b - 1").unwrap();
    assert_eq!(one_gold.evaluate(), 715);
    // Gold on 1i is not adjacent to the king on 5i: 690 only
    let far_gold = Position::from_sfen("8k/9/9/9/9/9/9/9/4K3G b - 1").unwrap();
    assert_eq!(far_gold.evaluate(), 690);
    // Golds on both sides of the king are two defenders and
    // together defend ring squares 6h, 5h, and 4h:
    // 2*690 + 30 + 3*5 defense cover
    let two_golds = Position::from_sfen("8k/9/9/9/9/9/9/9/3GKG3 b - 1").unwrap();
    assert_eq!(two_golds.evaluate(), 1425);
    // Silver diagonally adjacent on 4h: 640 + advancement 2 + 15
    let silver = Position::from_sfen("8k/9/9/9/9/9/9/5S3/4K4 b - 1").unwrap();
    assert_eq!(silver.evaluate(), 657);
    // Promoted pawn beside the king defends as gold and covers
    // ring squares 5h and 4h: 690 + 15 + 2*5
    let promoted = Position::from_sfen("8k/9/9/9/9/9/9/9/4K+P3 b - 1").unwrap();
    assert_eq!(promoted.evaluate(), 715);
    // A pawn beside the king is not a defender in this term,
    // but it defends ring square 4h: 100 + 5 defense cover
    let pawn = Position::from_sfen("8k/9/9/9/9/9/9/9/4KP3 b - 1").unwrap();
    assert_eq!(pawn.evaluate(), 105);
    // An enemy gold beside the king is no defender; it is a ring
    // attacker at 20 centipawns and attacks ring square 4h for
    // 10 cover centipawns (see the tests below): White gold on
    // 4i is worth 690 + advancement 16 to White
    let enemy = Position::from_sfen("8k/9/9/9/9/9/9/9/4Kg3 b - 1").unwrap();
    assert_eq!(enemy.evaluate(), -736);
    // Color-swapped mirror, White to move, evaluates identically
    let mirror = Position::from_sfen("4kg3/9/9/9/9/9/9/9/8K w - 1").unwrap();
    assert_eq!(mirror.evaluate(), one_gold.evaluate());
}

#[test]
fn king_ring_attack_counts_adjacent_enemy_pieces() {
    // Expectations from the defined term: 20 centipawns against
    // the king per enemy non-king piece on a square adjacent to
    // it; material values gold 690, pawn 100, plus advancement.
    // Enemy gold beside the king on 4i: White gold is worth
    // 690 + advancement 16, plus the 20 attack penalty and 10
    // cover for ring square 4h, which the gold attacks backward
    let one_gold = Position::from_sfen("8k/9/9/9/9/9/9/9/4Kg3 b - 1").unwrap();
    assert_eq!(one_gold.evaluate(), -736);
    // Enemy golds on both sides: two attackers and two covered
    // ring squares (6h and 4h), 2*(690 + 16 + 20 + 10)
    let two_golds = Position::from_sfen("8k/9/9/9/9/9/9/9/3gKg3 b - 1").unwrap();
    assert_eq!(two_golds.evaluate(), -1472);
    // Enemy gold on 1i is not adjacent to the king on 5i: no
    // attack penalty, material 690 + advancement 16 only
    let far_gold = Position::from_sfen("8k/9/9/9/9/9/9/9/4K3g b - 1").unwrap();
    assert_eq!(far_gold.evaluate(), -706);
    // An enemy pawn beside the king also counts as an attacker,
    // whatever it attacks: pawn 100 + advancement 48 + 20
    let pawn = Position::from_sfen("8k/9/9/9/9/9/9/9/4Kp3 b - 1").unwrap();
    assert_eq!(pawn.evaluate(), -168);
    // Defender and attacker on the same ring net out: Black gold
    // 690 + defense 15 + defense cover 2*5 for ring squares 6h
    // and 5h, White gold 690 + advancement 16, the 20 attack
    // penalty, and 10 cover for ring square 4h
    let both = Position::from_sfen("8k/9/9/9/9/9/9/9/3GKg3 b - 1").unwrap();
    assert_eq!(both.evaluate(), -21);
    // The enemy king on the ring is not an attacker in this
    // term, and its cover of three ring squares (4h, 5h, 4i)
    // is matched by the Black king covering three of its ring
    // squares, so the kings alone still evaluate to zero
    let kings = Position::from_sfen("9/9/9/9/9/9/9/9/4Kk3 b - 1").unwrap();
    assert_eq!(kings.evaluate(), 0);
    // Color-swapped mirror, White to move, evaluates identically:
    // Black gold on 4a attacks the White king on 5a
    let mirror = Position::from_sfen("4kG3/9/9/9/9/9/9/9/8K w - 1").unwrap();
    assert_eq!(mirror.evaluate(), one_gold.evaluate());
}

#[test]
fn king_ring_attack_cover_counts_attacked_ring_squares() {
    // Expectations from the defined term: 10 centipawns against
    // the king per ring square attacked by any enemy piece,
    // counted once per square; material pawn 100 plus
    // advancement 6 per rank progressed, gold 690 plus 2 per
    // rank, rook 1040 plus mobility 4 per destination.
    // White pawn on 5g attacks ring square 5h of the king on
    // 5i: pawn 100 + advancement 36, plus 10 cover
    let one = Position::from_sfen("8k/9/9/9/9/9/4p4/9/4K4 b - 1").unwrap();
    assert_eq!(one.evaluate(), -146);
    // White pawn on 5f attacks 5g, which is not a ring square:
    // pawn 100 + advancement 30, no cover
    let short = Position::from_sfen("8k/9/9/9/9/4p4/9/9/4K4 b - 1").unwrap();
    assert_eq!(short.evaluate(), -130);
    // White pawns on 6g and 4g attack ring squares 6h and 4h:
    // two pawns at 136 and two covered squares at 10
    let two = Position::from_sfen("8k/9/9/9/9/9/3p1p3/9/4K4 b - 1").unwrap();
    assert_eq!(two.evaluate(), -292);
    // White rook on 5a attacks ring square 5h down the file:
    // rook 1040, mobility 14 destinations (7 on rank a before
    // its own king, 7 down file 5 before the Black king), 10
    // cover, and 5 defense cover for its own king's ring
    // square 2a, which the rook defends along rank a
    let rook = Position::from_sfen("4r3k/9/9/9/9/9/9/9/4K4 b - 1").unwrap();
    assert_eq!(rook.evaluate(), -1111);
    // A Black pawn on 5e blocks the rook file, so no ring
    // square is covered: rook mobility falls to 11 destinations
    // (the pawn is a capture destination), pawn 100 + 24, and
    // the rook still defends 2a for 5 defense cover
    let blocked = Position::from_sfen("4r3k/9/9/9/4P4/9/9/9/4K4 b - 1").unwrap();
    assert_eq!(blocked.evaluate(), -965);
    // A defended ring square under attack scores both parts:
    // Black gold on 4h is 690 + advancement 2 + defense 15 and
    // defends ring squares 5h and 4i for 2*5 defense cover,
    // White pawn on 4g is 136 and covers 4h for 10
    let defended = Position::from_sfen("8k/9/9/9/9/9/5p3/5G3/4K4 b - 1").unwrap();
    assert_eq!(defended.evaluate(), 571);
    // Two enemy pieces attacking the same ring square cover it
    // once: White gold on 4i (690 + 16, ring attacker 20) and
    // White pawn on 4g (136) both attack 4h, cover 10 once
    let doubled = Position::from_sfen("8k/9/9/9/9/9/5p3/9/4Kg3 b - 1").unwrap();
    assert_eq!(doubled.evaluate(), -872);
    // Color-swapped mirror, White to move, evaluates identically
    let mirror = Position::from_sfen("4k4/9/4P4/9/9/9/9/9/8K w - 1").unwrap();
    assert_eq!(mirror.evaluate(), one.evaluate());
}

#[test]
fn king_ring_defense_cover_counts_defended_ring_squares() {
    // Expectations from the defined term: 5 centipawns per ring
    // square defended by an own non-king piece, counted once
    // per square; the king itself is excluded because it
    // defends every adjacent square. Material silver 640 and
    // gold 690, plus advancement, pawn 100 plus advancement.
    // Kings alone: the king's own defense scores nothing
    let bare = Position::from_sfen("8k/9/9/9/9/9/9/9/4K4 b - 1").unwrap();
    assert_eq!(bare.evaluate(), 0);
    // Silver on 6g is not on the ring but defends ring square
    // 5h: 640 + advancement 4 + 5 defense cover
    let silver = Position::from_sfen("8k/9/9/9/9/9/3S5/9/4K4 b - 1").unwrap();
    assert_eq!(silver.evaluate(), 649);
    // Gold on 5h, in front of the king, is a ring defender and
    // defends ring squares 6h and 4h: 690 + advancement 2 +
    // defense 15 + 2*5 defense cover
    let gold = Position::from_sfen("8k/9/9/9/9/9/9/4G4/4K4 b - 1").unwrap();
    assert_eq!(gold.evaluate(), 717);
    // Two own pieces defending the same ring square cover it
    // once: gold on 4i (690 + defense 15) defends 5h and 4h,
    // pawn on 5g (100 + advancement 12) also defends 5h, so
    // defense cover is 2*5, not 3*5
    let doubled = Position::from_sfen("8k/9/9/9/9/9/4P4/9/4KG3 b - 1").unwrap();
    assert_eq!(doubled.evaluate(), 827);
    // Color-swapped mirror, White to move, evaluates identically
    let mirror = Position::from_sfen("4k4/9/3s5/9/9/9/9/9/8K w - 1").unwrap();
    assert_eq!(mirror.evaluate(), silver.evaluate());
}
