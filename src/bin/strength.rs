// Formal strength benchmark: self-play USI match, JSON lines, checkpoint.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use shogigod::Position;
use shogigod::rules::{GameHistory, RepetitionOutcome};
use shogigod::strength::{
    MatchConfig, Sprt, SprtDecision, candidate_color, draw_model_elo, elo_diff, opening_moves,
    score_rate,
};

// One USI engine subprocess; one fresh process per game.
struct Engine {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl Engine {
    fn spawn(path: &str) -> Self {
        let mut child = Command::new(path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("engine binary spawns");
        let stdin = child.stdin.take().expect("engine stdin");
        let stdout = child.stdout.take().expect("engine stdout");
        let mut engine = Self {
            child,
            stdin,
            stdout: BufReader::new(stdout),
        };
        engine.expect_reply("usi", "usiok");
        engine.send("isready");
        engine.expect_reply("isready", "readyok");
        engine.send("usinewgame");
        engine
    }

    fn send(&mut self, command: &str) {
        writeln!(self.stdin, "{command}").expect("engine stdin writes");
        self.stdin.flush().expect("engine stdin flushes");
    }

    // Read lines until the reply to the last command arrives.
    fn expect_reply(&mut self, command: &str, reply: &str) {
        self.send(command);
        loop {
            let mut line = String::new();
            self.stdout
                .read_line(&mut line)
                .expect("engine stdout reads");
            if line.trim() == reply {
                return;
            }
            if line.is_empty() {
                panic!("engine closed stdout before {reply}");
            }
        }
    }

    // Search the given history and return the bestmove token.
    fn bestmove(&mut self, history: &str, movetime: Duration) -> String {
        self.send(&format!("position startpos moves {history}"));
        self.send(&format!("go movetime {}", movetime.as_millis()));
        loop {
            let mut line = String::new();
            self.stdout
                .read_line(&mut line)
                .expect("engine stdout reads");
            if let Some(token) = line.trim().strip_prefix("bestmove ") {
                return token.to_owned();
            }
            if line.is_empty() {
                panic!("engine closed stdout before bestmove");
            }
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.stdin.write_all(b"quit\n");
        let _ = self.stdin.flush();
        let _ = self.child.wait();
    }
}

// One game outcome.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Outcome {
    CandidateWin,
    OpponentWin,
    Draw,
}

impl Outcome {
    fn name(self) -> &'static str {
        match self {
            Self::CandidateWin => "candidate-win",
            Self::OpponentWin => "opponent-win",
            Self::Draw => "draw",
        }
    }
}

// Run configuration beyond the match protocol itself.
struct RunConfig {
    opponent: Option<String>,
    checkpoint: Option<String>,
    workers: u32,
    sprt: Option<(f64, f64, f64, f64)>,
}

fn value<T: std::str::FromStr>(args: &[String], i: usize, offset: usize) -> T
where
    <T as std::str::FromStr>::Err: std::fmt::Debug,
{
    args.get(i + offset)
        .expect("argument value")
        .parse()
        .expect("argument value parses")
}

fn parse_args() -> (MatchConfig, RunConfig) {
    let args: Vec<String> = std::env::args().collect();
    let mut config = MatchConfig::default();
    let mut run = RunConfig {
        opponent: None,
        checkpoint: None,
        workers: 4,
        sprt: None,
    };
    let mut opponent_movetime_set = false;
    let mut i = 1;
    while i < args.len() {
        // Single-value flags advance one extra slot; --sprt takes four.
        let mut step = 2;
        match args[i].as_str() {
            "--opponent" => run.opponent = Some(args.get(i + 1).expect("argument value").clone()),
            "--checkpoint" => {
                run.checkpoint = Some(args.get(i + 1).expect("argument value").clone())
            }
            "--games" => config.games = value(&args, i, 1),
            "--movetime-ms" => {
                config.movetime = Duration::from_millis(value(&args, i, 1));
            }
            "--opponent-movetime-ms" => {
                config.opponent_movetime = Duration::from_millis(value(&args, i, 1));
                opponent_movetime_set = true;
            }
            "--max-plies" => config.max_plies = value(&args, i, 1),
            "--random-plies" => config.random_plies = value(&args, i, 1),
            "--seed" => config.seed = value(&args, i, 1),
            "--workers" => run.workers = value(&args, i, 1),
            "--sprt" => {
                run.sprt = Some((
                    value(&args, i, 1),
                    value(&args, i, 2),
                    value(&args, i, 3),
                    value(&args, i, 4),
                ));
                step = 5;
            }
            other => panic!("unknown argument {other}"),
        }
        i += step;
    }
    if !opponent_movetime_set {
        config.opponent_movetime = config.movetime;
    }
    (config, run)
}

// One finished game as reported by a worker.
struct Played {
    index: u32,
    outcome: Outcome,
    plies: u32,
}

// Candidate is the engine binary built beside this benchmark.
fn candidate_path() -> String {
    let mut path = std::env::current_exe().expect("current exe resolves");
    path.pop();
    path.push("shogigod");
    path.to_str().expect("candidate path is utf8").to_owned()
}

fn outcome_score(outcome: Outcome) -> f64 {
    match outcome {
        Outcome::CandidateWin => 1.0,
        Outcome::Draw => 0.5,
        Outcome::OpponentWin => 0.0,
    }
}

fn main() {
    let (config, run) = parse_args();
    let candidate = candidate_path();
    let opponent = run.opponent.unwrap_or_else(|| candidate.clone());
    let started = Instant::now();

    // Resume: prior game results from the checkpoint count too.
    let mut results: Vec<Option<(Outcome, u32)>> = vec![None; config.games as usize];
    if let Some(path) = &run.checkpoint
        && let Ok(text) = std::fs::read_to_string(path)
    {
        for line in text.lines() {
            if let Some((index, outcome, plies)) = recorded_result(line)
                && index < config.games as usize
            {
                results[index] = Some((outcome, plies));
            }
        }
    }

    let mut sprt = run
        .sprt
        .map(|(elo0, elo1, alpha, beta)| Sprt::new(elo0, elo1, alpha, beta));
    for slot in results.iter().flatten() {
        if let Some(sprt) = &mut sprt {
            sprt.update(outcome_score(slot.0));
        }
    }

    // Workers pull game indices and report finished games; the SPRT
    // stop flag ends dispatch once a verdict is reached, and in-flight
    // games still finish and count.
    let next_index = AtomicU32::new(0);
    let stop = AtomicBool::new(false);
    let (sender, receiver) = mpsc::channel();
    let checkpoint_path = run.checkpoint.clone();
    let mut checkpoint_file = checkpoint_path.as_ref().map(|path| {
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .expect("checkpoint opens")
    });

    let config = &config;
    thread::scope(|scope| {
        for _ in 0..run.workers {
            let next_index = &next_index;
            let stop = &stop;
            let sender = sender.clone();
            let candidate = &candidate;
            let opponent = &opponent;
            scope.spawn(move || {
                loop {
                    if stop.load(Ordering::Relaxed) {
                        return;
                    }
                    let index = next_index.fetch_add(1, Ordering::Relaxed);
                    if index >= config.games {
                        return;
                    }
                    let (outcome, plies) = play_game(config, candidate, opponent, index);
                    let _ = sender.send(Played {
                        index,
                        outcome,
                        plies,
                    });
                }
            });
        }
        drop(sender);

        while let Ok(played) = receiver.recv() {
            results[played.index as usize] = Some((played.outcome, played.plies));
            let line = game_line(config, played.index, played.outcome, played.plies);
            println!("{line}");
            let _ = std::io::stdout().flush();
            if let Some(file) = &mut checkpoint_file {
                writeln!(file, "{line}").expect("checkpoint writes");
            }
            if let Some(sprt) = &mut sprt {
                sprt.update(outcome_score(played.outcome));
                if sprt.decision().is_some() {
                    stop.store(true, Ordering::Relaxed);
                }
            }
        }
    });

    let played: Vec<(Outcome, u32)> = results.iter().flatten().copied().collect();
    let wins = played
        .iter()
        .filter(|(o, _)| *o == Outcome::CandidateWin)
        .count() as u32;
    let losses = played
        .iter()
        .filter(|(o, _)| *o == Outcome::OpponentWin)
        .count() as u32;
    let draws = played.iter().filter(|(o, _)| *o == Outcome::Draw).count() as u32;
    let rate = score_rate(wins, draws, played.len() as u32);
    let draw_ratio = f64::from(draws) / played.len().max(1) as f64;
    let sprt_text = sprt
        .map(|sprt| {
            let (lower, upper) = sprt.bounds();
            let decision = match sprt.decision() {
                Some(SprtDecision::AcceptH1) => "accept-h1",
                Some(SprtDecision::AcceptH0) => "accept-h0",
                None => "none",
            };
            format!(
                ",\"sprt\":{{\"elo0\":{:.0},\"elo1\":{:.0},\"alpha\":{:.2},\"beta\":{:.2},\"llr\":{:.2},\"lower\":{:.2},\"upper\":{:.2},\"decision\":\"{}\"}}",
                sprt_elo0(&sprt),
                sprt_elo1(&sprt),
                sprt_alpha(&sprt),
                sprt_beta(&sprt),
                sprt.llr(),
                lower,
                upper,
                decision,
            )
        })
        .unwrap_or_default();
    println!(
        "{{\"id\":\"summary\",\"games\":{},\"candidate_wins\":{},\"opponent_wins\":{},\"draws\":{},\"score_rate\":{:.3},\"elo_diff\":{:.0},\"bayes_elo\":{:.0},\"movetime_ms\":{},\"opponent_movetime_ms\":{},\"max_plies\":{},\"random_plies\":{},\"seed\":{},\"workers\":{},\"elapsed_ms\":{}{}}}",
        played.len(),
        wins,
        losses,
        draws,
        rate,
        elo_diff(rate),
        draw_model_elo(rate, draw_ratio),
        config.movetime.as_millis(),
        config.opponent_movetime.as_millis(),
        config.max_plies,
        config.random_plies,
        config.seed,
        run.workers,
        started.elapsed().as_millis(),
        sprt_text,
    );
}

fn sprt_elo0(sprt: &Sprt) -> f64 {
    sprt.parameters().0
}

fn sprt_elo1(sprt: &Sprt) -> f64 {
    sprt.parameters().1
}

fn sprt_alpha(sprt: &Sprt) -> f64 {
    sprt.parameters().2
}

fn sprt_beta(sprt: &Sprt) -> f64 {
    sprt.parameters().3
}

// Recorded (index, outcome, plies) of one checkpoint game line.
fn recorded_result(line: &str) -> Option<(usize, Outcome, u32)> {
    let id = line.split("\"id\":\"").nth(1)?.split('"').next()?;
    let index: usize = id.strip_prefix('g')?.parse().ok()?;
    let outcome = match line.split("\"result\":\"").nth(1)?.split('"').next()? {
        "candidate-win" => Outcome::CandidateWin,
        "opponent-win" => Outcome::OpponentWin,
        "draw" => Outcome::Draw,
        _ => return None,
    };
    let plies = line
        .split("\"plies\":")
        .nth(1)?
        .split([',', '}'])
        .next()?
        .parse()
        .ok()?;
    Some((index, outcome, plies))
}

// One game: harness-driven random opening, then both engines search.
// Repetition and perpetual check are adjudicated by the rules module;
// the engines themselves avoid repetitions through their own
// history-aware search.
fn play_game(
    config: &MatchConfig,
    candidate: &str,
    opponent: &str,
    game_index: u32,
) -> (Outcome, u32) {
    let opening = opening_moves(config, game_index);
    let mut position = Position::startpos();
    let mut game = GameHistory::new(&position);
    let mut history = String::new();
    for mv in &opening {
        append_move(&mut history, &mut position, mv.to_usi());
        game.push(&position);
    }
    let mut candidate_engine = Engine::spawn(candidate);
    let mut opponent_engine = Engine::spawn(opponent);
    let mut plies = opening.len() as u32;
    let outcome = loop {
        if plies >= config.max_plies {
            break (Outcome::Draw, "ply-cap");
        }
        match game.repetition_outcome() {
            RepetitionOutcome::PerpetualLoss { loser, .. } => {
                let candidate_loses = loser == candidate_color(game_index);
                break if candidate_loses {
                    (Outcome::OpponentWin, "perpetual")
                } else {
                    (Outcome::CandidateWin, "perpetual")
                };
            }
            RepetitionOutcome::Draw { .. } => break (Outcome::Draw, "repetition"),
            RepetitionOutcome::None { .. } => {}
        }
        let is_candidate = candidate_color(game_index) == position.turn();
        let token = if is_candidate {
            candidate_engine.bestmove(&history, config.movetime)
        } else {
            opponent_engine.bestmove(&history, config.opponent_movetime)
        };
        if token == "resign" {
            break if is_candidate {
                (Outcome::OpponentWin, "resign")
            } else {
                (Outcome::CandidateWin, "resign")
            };
        }
        let Ok(next) = position.apply_usi(&token) else {
            break if is_candidate {
                (Outcome::OpponentWin, "illegal")
            } else {
                (Outcome::CandidateWin, "illegal")
            };
        };
        history.push(' ');
        history.push_str(&token);
        position = next;
        game.push(&position);
        plies += 1;
        if position.legal_moves().is_empty() {
            break if is_candidate {
                (Outcome::CandidateWin, "mate")
            } else {
                (Outcome::OpponentWin, "mate")
            };
        }
    };
    (outcome.0, plies)
}

fn append_move(history: &mut String, position: &mut Position, token: String) {
    let next = position.apply_usi(&token).expect("opening move is legal");
    history.push_str(&token);
    history.push(' ');
    *position = next;
}

fn game_line(config: &MatchConfig, game_index: u32, outcome: Outcome, plies: u32) -> String {
    let opening = opening_moves(config, game_index)
        .iter()
        .map(|mv| mv.to_usi())
        .collect::<Vec<_>>()
        .join(" ");
    format!(
        "{{\"id\":\"g{:03}\",\"seed\":{},\"candidate_color\":\"{}\",\"opening\":\"{}\",\"plies\":{},\"result\":\"{}\"}}",
        game_index,
        config.seed,
        if candidate_color(game_index) == shogigod::Color::Black {
            "black"
        } else {
            "white"
        },
        opening,
        plies,
        outcome.name(),
    )
}
