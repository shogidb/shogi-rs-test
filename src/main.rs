// Native USI engine entry point

use shogigod::UsiEngine;
use std::io::{self, BufRead, Write};

fn main() {
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    let mut engine = UsiEngine::new();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if UsiEngine::is_quit(&line) {
            break;
        }
        for response in engine.handle_line(&line) {
            let _ = writeln!(stdout, "{response}");
        }
        let _ = stdout.flush();
    }
}
