// Formal USI session tests: expectations from the USI protocol
// and shogi legality rules

use shogigod::{Position, UsiEngine};

#[test]
fn usi_handshake_and_ready() {
    let mut engine = UsiEngine::new();
    assert_eq!(
        engine.handle_line("usi"),
        vec!["id name shogigod", "id author shogigod", "usiok"]
    );
    assert_eq!(engine.handle_line("isready"), vec!["readyok"]);
    assert!(UsiEngine::is_quit("quit"));
    assert!(!UsiEngine::is_quit("go depth 1"));
}

#[test]
fn go_depth_returns_legal_bestmove_from_position_history() {
    let mut engine = UsiEngine::new();
    assert!(
        engine
            .handle_line("position startpos moves 7g7f 3c3d")
            .is_empty()
    );
    let lines = engine.handle_line("go depth 1");
    assert_eq!(lines.len(), 2);
    assert!(lines[0].starts_with("info depth 1 "));
    let usi = lines[1].strip_prefix("bestmove ").expect("bestmove line");
    let position = Position::startpos()
        .apply_usi("7g7f")
        .unwrap()
        .apply_usi("3c3d")
        .unwrap();
    assert!(position.legal_moves().iter().any(|mv| mv.to_usi() == usi));
}

#[test]
fn go_movetime_returns_legal_bestmove_from_sfen() {
    let mut engine = UsiEngine::new();
    let sfen = "8k/9/7G1/9/9/9/9/9/K6R1 b G 1";
    assert!(
        engine
            .handle_line(&format!("position sfen {sfen} moves"))
            .is_empty()
    );
    let lines = engine.handle_line("go movetime 50");
    let last = lines.last().expect("bestmove line");
    let usi = last.strip_prefix("bestmove ").expect("bestmove line");
    let position = Position::from_sfen(sfen).unwrap();
    assert!(position.legal_moves().iter().any(|mv| mv.to_usi() == usi));
}

#[test]
fn usinewgame_resets_to_startpos() {
    let mut engine = UsiEngine::new();
    assert!(
        engine
            .handle_line("position startpos moves 7g7f")
            .is_empty()
    );
    assert!(engine.handle_line("usinewgame").is_empty());
    let lines = engine.handle_line("go depth 1");
    let usi = lines[1].strip_prefix("bestmove ").expect("bestmove line");
    assert!(
        Position::startpos()
            .legal_moves()
            .iter()
            .any(|mv| mv.to_usi() == usi)
    );
}
