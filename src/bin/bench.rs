// Formal benchmark: fixed suite, JSON lines, checkpoint resume

use shogi_rs_test::Position;
use std::collections::HashSet;
use std::fs::OpenOptions;
use std::io::Write;
use std::time::Instant;

// Benchmark case definition
struct Case {
    id: &'static str,
    sfen: &'static str,
    perft_depth: u32,
    search_depth: u32,
}

// Fixed suite; SFENs are rule-level positions, not recorded games.
// Middlegame cases are reached from startpos by the legal move sequences
// recorded in docs/benchmarks.md.
const CASES: &[Case] = &[
    Case {
        id: "startpos",
        sfen: "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 1",
        perft_depth: 3,
        search_depth: 4,
    },
    Case {
        id: "opening-pawn-exchange",
        sfen: "lnsgkg1nl/6sb1/p1ppp3p/5p1R1/1rP3p2/3P5/P3PPP1P/1BG6/LNS1KGSNL b P3p 21",
        perft_depth: 2,
        search_depth: 4,
    },
    Case {
        id: "bishop-exchange",
        sfen: "lnsgk2nl/6gs1/p1pp1p2p/4p1pR1/1r7/2P1P4/P2P1PP1P/2G6/LNS1KGSNL b BPb3p 21",
        perft_depth: 2,
        search_depth: 3,
    },
    Case {
        id: "castle-build",
        sfen: "ln4knl/1rs1g1gs1/p1ppppbpp/6p2/1p5P1/2P6/PPBPPPP1P/1SG1G1SR1/LNK4NL b - 21",
        perft_depth: 3,
        search_depth: 4,
    },
    Case {
        id: "hands",
        sfen: "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b RB2G3Prb2g3p 1",
        perft_depth: 1,
        search_depth: 2,
    },
    Case {
        id: "mate-in-one",
        sfen: "8k/9/7G1/9/9/9/9/9/7R1 b G 1",
        perft_depth: 2,
        search_depth: 3,
    },
    Case {
        id: "mate-in-one-white",
        sfen: "7r1/9/9/9/9/9/7g1/9/8K w g 1",
        perft_depth: 2,
        search_depth: 3,
    },
    Case {
        id: "mate-in-three",
        sfen: "8k/9/6G2/9/9/9/9/9/6R2 b - 1",
        perft_depth: 2,
        search_depth: 4,
    },
];

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let checkpoint = args
        .windows(2)
        .find(|window| window[0] == "--checkpoint")
        .map(|window| window[1].clone());
    // Resume: skip case ids already present in checkpoint
    let done: HashSet<String> = checkpoint
        .as_ref()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .map(|text| {
            text.lines()
                .filter_map(|line| {
                    line.split("\"id\":\"")
                        .nth(1)
                        .and_then(|rest| rest.split('"').next())
                        .map(str::to_owned)
                })
                .collect()
        })
        .unwrap_or_default();

    for case in CASES {
        if done.contains(case.id) {
            println!("{{\"id\":\"{}\",\"skipped\":true}}", case.id);
            continue;
        }
        let position = Position::from_sfen(case.sfen).expect("suite SFEN is valid");
        let started = Instant::now();
        let perft = position.perft(case.perft_depth);
        let perft_ms = started.elapsed().as_secs_f64() * 1000.0;
        let started = Instant::now();
        let result = position.search(case.search_depth);
        let search_ms = started.elapsed().as_secs_f64() * 1000.0;
        let nps = if search_ms > 0.0 {
            result.nodes as f64 / (search_ms / 1000.0)
        } else {
            0.0
        };
        let line = format!(
            "{{\"id\":\"{}\",\"sfen\":\"{}\",\"perft_depth\":{},\"perft\":{},\"perft_ms\":{:.3},\"search_depth\":{},\"score\":{},\"nodes\":{},\"search_ms\":{:.3},\"nps\":{:.0},\"eval\":{},\"bestmove\":\"{}\"}}",
            case.id,
            case.sfen,
            case.perft_depth,
            perft,
            perft_ms,
            case.search_depth,
            result.score,
            result.nodes,
            search_ms,
            nps,
            position.evaluate(),
            result
                .best_move
                .map(|mv| mv.to_usi())
                .unwrap_or_else(|| "resign".to_owned()),
        );
        println!("{line}");
        // Checkpoint append after each case
        if let Some(path) = &checkpoint {
            let mut file = OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
                .expect("checkpoint opens");
            writeln!(file, "{line}").expect("checkpoint writes");
            file.flush().expect("checkpoint flushes");
        }
    }
}
