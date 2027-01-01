// Formal perft tests: expectations from shogi rules

use shogigod::Position;

#[test]
fn perft_startpos_matches_rule_counts() {
    // Known legal-move path counts from the initial position
    let position = Position::startpos();
    assert_eq!(position.perft(1), 30);
    assert_eq!(position.perft(2), 900);
    assert_eq!(position.perft(3), 25_470);
}
