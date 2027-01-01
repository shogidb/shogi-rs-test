# shogigod

[WIP] Shogi engine and library in Rust.

## Status

- Legal move generation: piece movement, drops, promotion (optional and
  forced), nifu, dead-square drop bans, uchifuzume, king safety.
  Mailbox board with incrementally maintained `u128` bitboards;
  attack tests look outward from the target square.
- Game rules: piece-set validation on SFEN input (one king per side,
  counts within the set), fourfold-repetition draw with
  perpetual-check loss, entering-king declaration (the 27-point rule
  and the official 31-point declaration), and repetition-aware
  search that scores recurring positions as draws and keeps those
  path-dependent scores out of the transposition table.
- SFEN parse and format with canonical hand order.
- USI move parse and format; USI engine loop (`usi`, `isready`,
  `position`, `go depth`, `go movetime`, `quit`).
- Static evaluation: material, hand values, and advancement bonus
  maintained incrementally, plus major-piece (bishop, rook, horse,
  dragon) mobility at 4 centipawns per pseudo-legal destination
  square and king-ring defense at 15 centipawns per own gold,
  silver, or gold-moving promoted piece on a square adjacent to
  the king, minus 20 centipawns per enemy non-king piece on
  those squares, minus 10 centipawns per square adjacent
  to the king that an enemy piece attacks (attack cover), and
  plus 5 centipawns per square adjacent to the king that an
  own non-king piece defends (defense cover).
  Sources for these terms are cited in the source.
- Search: iterative-deepening negamax alpha-beta, Zobrist
  transposition table, MVV-LVA capture ordering, killer moves,
  history heuristic, capture quiescence, mate scores, and a
  time-limited mode that keeps the last completed iteration.
- Formal benchmark binary over a fixed suite (initial, middlegame,
  and mate positions), JSON lines output, checkpoint append and
  resume. Suite provenance and recorded node counts are in
  `docs/benchmarks.md`.
- Self-play strength benchmark: a USI match against any engine
  binary (a pinned past commit via `scripts/strength.sh`), with
  random legal openings, color-swapped pairs, ply-cap draw
  adjudication, parallel workers, SPRT early stopping, and the
  logistic and draw-model Elo estimates of the score rate; JSON
  lines output with checkpoint resume. The protocol and recorded
  matches are in `docs/benchmarks.md`.
- Browser USI package: `wasm32-unknown-unknown` build with
  `wasm-bindgen --target web`. `WasmEngine::command` takes one USI
  command line and returns response lines joined by `\n`; the wall
  clock uses `performance.now()` on wasm32.

## Usage

```sh
cargo run --release            # USI engine on stdin/stdout
cargo run --release --bin bench
cargo run --release --bin bench -- --checkpoint bench.checkpoint.jsonl
cargo run --release --bin strength -- --opponent <usi-binary>
scripts/strength.sh <baseline-sha>   # current build vs a past commit
./scripts/build-wasm.sh     # wasm-bindgen CLI 0.2.132 -> out/wasm/
```

## Gate

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
cargo clippy --target wasm32-unknown-unknown --all-targets -- -D warnings
```

Formal tests live in `test/*.rs`. Expectations come from the rules
of shogi and SFEN/USI notation, including initial-position perft counts
30 / 900 / 25470 at depths 1-3.

## Undefined

Not yet decided, and not invented here: clock allocation from
`btime`/`wtime`/`byoyomi`, opening book, parallel search,
make/unmake move application, evaluation model beyond the
hand-written baseline, and any GUI or network interface.
