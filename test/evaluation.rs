// Formal evaluation tests: expectations from shogi rules and the
// documented evaluation terms

use shogigod::Position;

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
