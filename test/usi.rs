// Formal USI move notation tests

use shogigod::Move;

#[test]
fn usi_move_round_trip() {
    for text in ["7g7f", "8h2b+", "P*5e", "9i9h", "1a1b+"] {
        assert_eq!(Move::from_usi(text).unwrap().to_usi(), text);
    }
    for bad in ["", "7g", "7g7", "K*5e", "P*5j", "0g7f", "7g7f++"] {
        assert!(Move::from_usi(bad).is_err(), "{bad}");
    }
}
