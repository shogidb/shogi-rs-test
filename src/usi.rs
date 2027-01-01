//! Transport-agnostic USI engine state machine.

use std::time::Duration;

use crate::position::Position;
use crate::rules::GameHistory;

// USI engine session: one command in, zero or more response lines out
pub struct UsiEngine {
    position: Position,
    history: GameHistory,
}

impl UsiEngine {
    // Fresh session at the initial position
    pub fn new() -> Self {
        let position = Position::startpos();
        Self {
            history: GameHistory::new(&position),
            position,
        }
    }

    // Quit command test, handled by the transport driver
    pub fn is_quit(line: &str) -> bool {
        line.split_whitespace().next() == Some("quit")
    }

    // Process one USI command line
    pub fn handle_line(&mut self, line: &str) -> Vec<String> {
        let parts: Vec<&str> = line.split_whitespace().collect();
        match parts.first().copied() {
            Some("usi") => vec![
                "id name shogigod".to_owned(),
                "id author shogigod".to_owned(),
                "usiok".to_owned(),
            ],
            Some("isready") => vec!["readyok".to_owned()],
            Some("usinewgame") => {
                let position = Position::startpos();
                self.history = GameHistory::new(&position);
                self.position = position;
                Vec::new()
            }
            Some("position") => {
                if let Some((position, history)) = parse_position(&parts) {
                    self.position = position;
                    self.history = history;
                }
                Vec::new()
            }
            Some("go") => self.go(&parts),
            _ => Vec::new(),
        }
    }

    // Search the current position and format USI response lines
    fn go(&self, parts: &[&str]) -> Vec<String> {
        // Movetime bounds the search; depth caps it either way.
        // Clock allocation from btime/wtime/byoyomi is undefined.
        let result = match parse_movetime(parts) {
            Some(limit) if parts.contains(&"depth") => {
                self.position
                    .search_timed_history(parse_depth(parts), limit, self.history.hashes())
            }
            Some(limit) => self
                .position
                .search_timed_history(32, limit, self.history.hashes()),
            None => self.position.search(parse_depth(parts)),
        };
        let depth = result.depth;
        let mut lines = Vec::new();
        match result.best_move {
            Some(best) => {
                let pv: Vec<String> = result.pv.iter().map(|mv| mv.to_usi()).collect();
                if result.score.abs() > crate::search::MATE_SCORE - 1000 {
                    let mate_in = (crate::search::MATE_SCORE - result.score.abs() + 1) / 2;
                    let signed = if result.score > 0 { mate_in } else { -mate_in };
                    lines.push(format!(
                        "info depth {depth} score mate {signed} nodes {} pv {}",
                        result.nodes,
                        pv.join(" ")
                    ));
                } else {
                    lines.push(format!(
                        "info depth {depth} score cp {} nodes {} pv {}",
                        result.score,
                        result.nodes,
                        pv.join(" ")
                    ));
                }
                lines.push(format!("bestmove {best}"));
            }
            None => lines.push("bestmove resign".to_owned()),
        }
        lines
    }
}

impl Default for UsiEngine {
    fn default() -> Self {
        Self::new()
    }
}

// Parse position command
fn parse_position(parts: &[&str]) -> Option<(Position, GameHistory)> {
    let mut position;
    let mut history;
    let index;
    match parts.get(1).copied() {
        Some("startpos") => {
            position = Position::startpos();
            history = GameHistory::new(&position);
            index = 2;
        }
        Some("sfen") => {
            let sfen = parts.get(2..6)?.join(" ");
            position = Position::from_sfen(&sfen).ok()?;
            history = GameHistory::new(&position);
            index = 6;
        }
        _ => return None,
    }
    if parts.get(index).copied() == Some("moves") {
        for mv in &parts[index + 1..] {
            position = position.apply_usi(mv).ok()?;
            history.push(&position);
        }
    }
    Some((position, history))
}

// Parse go depth, default 3
fn parse_depth(parts: &[&str]) -> u32 {
    parts
        .windows(2)
        .find(|window| window[0] == "depth")
        .and_then(|window| window[1].parse().ok())
        .unwrap_or(3)
        .clamp(1, 32)
}

// Parse go movetime in milliseconds, if present
fn parse_movetime(parts: &[&str]) -> Option<Duration> {
    parts
        .windows(2)
        .find(|window| window[0] == "movetime")
        .and_then(|window| window[1].parse::<u64>().ok())
        .map(Duration::from_millis)
}
