// USI engine entry point

use shogi_rs_test::{MATE_SCORE, Position};
use std::io::{self, BufRead, Write};
use std::time::Duration;

// Parse position command
fn parse_position(parts: &[&str]) -> Option<Position> {
    let mut position;
    let index;
    match parts.get(1).copied() {
        Some("startpos") => {
            position = Position::startpos();
            index = 2;
        }
        Some("sfen") => {
            let sfen = parts.get(2..6)?.join(" ");
            position = Position::from_sfen(&sfen).ok()?;
            index = 6;
        }
        _ => return None,
    }
    if parts.get(index).copied() == Some("moves") {
        for mv in &parts[index + 1..] {
            position = position.apply_usi(mv).ok()?;
        }
    }
    Some(position)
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

fn main() {
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    let mut position = Position::startpos();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let parts: Vec<&str> = line.split_whitespace().collect();
        match parts.first().copied() {
            Some("usi") => {
                let _ = writeln!(stdout, "id name shogi-rs-test");
                let _ = writeln!(stdout, "id author shogigod");
                let _ = writeln!(stdout, "usiok");
            }
            Some("isready") => {
                let _ = writeln!(stdout, "readyok");
            }
            Some("usinewgame") => position = Position::startpos(),
            Some("position") => {
                if let Some(parsed) = parse_position(&parts) {
                    position = parsed;
                }
            }
            Some("go") => {
                // Movetime bounds the search; depth caps it either way.
                // Clock allocation from btime/wtime/byoyomi is undefined.
                let result = match parse_movetime(&parts) {
                    Some(limit) if parts.contains(&"depth") => {
                        position.search_timed(parse_depth(&parts), limit)
                    }
                    Some(limit) => position.search_timed(32, limit),
                    None => position.search(parse_depth(&parts)),
                };
                let depth = result.depth;
                match result.best_move {
                    Some(best) => {
                        let pv: Vec<String> = result.pv.iter().map(|mv| mv.to_usi()).collect();
                        if result.score.abs() > MATE_SCORE - 1000 {
                            let mate_in = (MATE_SCORE - result.score.abs() + 1) / 2;
                            let signed = if result.score > 0 { mate_in } else { -mate_in };
                            let _ = writeln!(
                                stdout,
                                "info depth {depth} score mate {signed} nodes {} pv {}",
                                result.nodes,
                                pv.join(" ")
                            );
                        } else {
                            let _ = writeln!(
                                stdout,
                                "info depth {depth} score cp {} nodes {} pv {}",
                                result.score,
                                result.nodes,
                                pv.join(" ")
                            );
                        }
                        let _ = writeln!(stdout, "bestmove {best}");
                    }
                    None => {
                        let _ = writeln!(stdout, "bestmove resign");
                    }
                }
            }
            Some("quit") => break,
            _ => {}
        }
        let _ = stdout.flush();
    }
}
