# AGENTS.md

- Rust shogi engine and library. Public text in English only.
- Formal tests in `test/`, expectations from shogi rules and SFEN/USI
  notation, never from implementation output.
- Gate: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test`, `cargo build --release`.
- Benchmark: `cargo run --release --bin bench`, fixed suite, JSON lines,
  checkpoint resume. Record nodes, score, and elapsed time; a speed or
  strength claim needs those numbers.
- Undefined design points stay undefined in README until decided; do not
  invent rules, formats, or interfaces.
- Code comments: concise headlinese English per unit.
