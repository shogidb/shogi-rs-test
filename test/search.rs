// Formal search tests: expectations from shogi rules and mate positions

use shogigod::Position;

#[test]
fn search_finds_mate_in_one() {
    let position = Position::from_sfen("8k/9/7G1/9/9/9/9/9/K6R1 b G 1").unwrap();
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
fn search_finds_mate_in_three() {
    // No mate in one; the principal variation mates in three plies
    let position = Position::from_sfen("8k/9/6G2/9/9/9/9/9/K5R2 b - 1").unwrap();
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
