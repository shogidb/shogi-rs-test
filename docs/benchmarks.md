# Benchmarks

The formal benchmark is `cargo run --release --bin bench`: a fixed
suite, JSON lines output, checkpoint append and resume with
`--checkpoint <path>`. Each case reports perft, search score, nodes,
elapsed time, and nodes per second. Scores and node counts are
deterministic and are the regression signal; elapsed time and nps
depend on the machine.

## Suite provenance

Middlegame cases are reached from the initial position by legal move
sequences, not recorded games:

- `opening-pawn-exchange`: 7g7f 3c3d 2g2f 8c8d 2f2e 8d8e 6i7h 3a3b
  2e2d 2c2d 2h2d 8e8f 8g8f 8b8f P*8e 8f8e 7f7e 3d3e 6g6f 4c4d
- `bishop-exchange`: 7g7f 3c3d 8h2b+ 3a2b 2g2f 8c8d 2f2e 8d8e 2e2d
  2c2d 2h2d 8e8f 8g8f 8b8f P*8e 8f8e 6i7h 4a3b 5g5f 5c5d
- `castle-build`: 7g7f 3c3d 6i7h 4a3b 8h7g 2b3c 7i8h 3a2b 5i6i 5a4a
  6i7i 4a3a 3i3h 7a7b 4i5h 6a5b 2g2f 8c8d 2f2e 8d8e

Mate cases are constructed positions: mate in one for each side, and
`mate-in-three`, which has no mate in one and mates in three plies.

## Recorded change: transposition table and ordering

Baseline is plain fixed-depth alpha-beta with capture-value ordering.
After adds iterative deepening, a Zobrist transposition table
(depth-preferred, exact/lower/upper bounds, mate scores ply-relative),
MVV-LVA capture ordering, killer moves, history heuristic, incremental
hash and evaluation, and an early stop once a mate inside the nominal
depth is proven. Node counts include every iterative-deepening pass.

| Case | Depth | Score before | Score after | Nodes before | Nodes after |
| --- | ---: | ---: | ---: | ---: | ---: |
| startpos | 4 | 0 | 0 | 25301 | 5847 |
| opening-pawn-exchange | 4 | 2241 | 2241 | 30324 | 27831 |
| bishop-exchange | 3 | 7 | 7 | 17723 | 21618 |
| castle-build | 4 | 0 | 0 | 31032 | 13151 |
| hands | 2 | 0 | 0 | 1904 | 2275 |
| mate-in-one | 3 | 999999 | 999999 | 7502 | 198 |
| mate-in-one-white | 3 | 999999 | 999999 | 7501 | 198 |
| mate-in-three | 4 | 999997 | 999997 | 1490 | 1074 |
| total | | | | 122777 | 72192 |

Scores are unchanged on every case. Node counts rise on the two
shallow drop-heavy cases (`bishop-exchange`, `hands`), where the
iterative-deepening passes cost more than the table saves at that
depth; deeper cases and mate cases fall sharply.

A measured and rejected ordering experiment: a flat bonus for drops
and for moves landing beside the enemy king raised total nodes from
72192 to 106904, with `hands` alone rising from 2275 to 8100. It is
not in the code.

## Undefined

Bitboard move generation, evaluation terms beyond the hand-written
baseline (piece-square tables, king safety, mobility), self-play
strength measurement, and clock allocation from `btime`/`wtime`/
`byoyomi` are not decided. `go movetime` is supported as a deadline;
how a clock budget maps to a deadline is open.
