# Benchmarks

The formal benchmark is `cargo run --release --bin bench`: a fixed
suite, JSON lines output, checkpoint append and resume with
`--checkpoint <path>`. Each case reports perft, search score, nodes,
elapsed time, and nodes per second. Scores and node counts are
deterministic and are the regression signal; elapsed time and nps
depend on the machine.

Machine note: the suite runs in well under a second of search on the
2027-01-02 Apple Silicon Mac (total 105-142 ms of search over 92229
suite nodes, nps 0.42M-3.6M by case). The 92229 total includes the
mate suite cases, which now carry both kings (see the game-rules
change below).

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

## Recorded change: bitboard move generation

Mailbox board plus incrementally maintained `u128` bitboards
(occupied, per-color, unpromoted pawns). Move generation iterates set
bits in board-index order, drops iterate empty squares with a
precomputed nifu file mask, slider rays stop at the first occupied
square, and attack tests look outward from the target square (leaper
offsets plus first-occupied piece per ray) instead of scanning the
board. Quiescence outside check generates legal captures directly
instead of enumerating drops and quiet moves. Move order is unchanged,
so scores, node counts, and best moves are identical on every case;
only elapsed time moves. Times below are single runs on a shared VM
and vary between runs; the invariant columns are the regression
signal.

| Case | Score | Nodes | Search ms before | Search ms after |
| --- | ---: | ---: | ---: | ---: |
| startpos | 0 | 5847 | 316.2 | 8.0 |
| opening-pawn-exchange | 2241 | 27831 | 2705.7 | 79.7 |
| bishop-exchange | 7 | 21618 | 1332.1 | 50.9 |
| castle-build | 0 | 13151 | 693.8 | 24.7 |
| hands | 0 | 2275 | 324.0 | 10.7 |
| mate-in-one | 999999 | 198 | 0.16 | 0.09 |
| mate-in-one-white | 999999 | 198 | 0.12 | 0.07 |
| mate-in-three | 999997 | 1074 | 0.80 | 0.47 |
| total | | 72192 | 5372.9 | 174.7 |

Perft totals move the same way: 334.5 ms before, 15.1 ms after, with
perft counts unchanged (startpos depth 3 is 25470 in both).

## Recorded change: major-piece mobility

One evaluation term added: bishop, rook, horse, and dragon each
score 4 centipawns per pseudo-legal destination square (empty or
enemy-occupied, king capture excluded, king safety ignored), Black
minus White. Sources are cited in the source code at the term.
Scores and node counts are deterministic; elapsed times in this
measurement varied widely between repeated runs on the shared VM
(total search 361 ms and 680 ms in consecutive runs, against
156.6 ms in one pre-change run), so no elapsed-time claim is made
from them. Playing strength is not measured; self-play conditions
are undefined.

| Case | Score before | Score after | Nodes before | Nodes after |
| --- | ---: | ---: | ---: | ---: |
| startpos | 0 | 4 | 5847 | 14234 |
| opening-pawn-exchange | 2241 | 2269 | 27831 | 30901 |
| bishop-exchange | 7 | -21 | 21618 | 22572 |
| castle-build | 0 | 0 | 13151 | 20231 |
| hands | 0 | 0 | 2275 | 2689 |
| mate-in-one | 999999 | 999999 | 198 | 198 |
| mate-in-one-white | 999999 | 999999 | 198 | 198 |
| mate-in-three | 999997 | 999997 | 1074 | 1144 |
| total | | | 72192 | 92167 |

Mate scores are unchanged. Node counts rise on every non-mate
case: the mobility term changes leaf scores and therefore
alpha-beta cutoffs and transposition-table hits at these depths.
That is a measured search cost, not a strength measurement.

## Recorded change: king-ring defense

One evaluation term added: each king scores 15 centipawns per own
defending piece (gold, silver, or a promoted minor piece moving
as gold) on the eight squares adjacent to the king, Black minus
White. Attackers on the ring and pieces beyond it score nothing
in this term. Sources are cited in the source code at the term.
Scores and node counts are deterministic; elapsed times varied
widely between repeated runs on the shared VM, so no
elapsed-time claim is made from them. Playing strength is not
measured; self-play conditions are undefined.

| Case | Score before | Score after | Nodes before | Nodes after |
| --- | ---: | ---: | ---: | ---: |
| startpos | 4 | 4 | 14234 | 13940 |
| opening-pawn-exchange | 2269 | 2254 | 30901 | 30987 |
| bishop-exchange | -21 | -21 | 22572 | 22477 |
| castle-build | 0 | 0 | 20231 | 20615 |
| hands | 0 | 0 | 2689 | 2795 |
| mate-in-one | 999999 | 999999 | 198 | 198 |
| mate-in-one-white | 999999 | 999999 | 198 | 198 |
| mate-in-three | 999997 | 999997 | 1144 | 1144 |
| total | | | 92167 | 92354 |

Mate scores are unchanged, and only `opening-pawn-exchange`
changes score, by exactly one ring defender (15 centipawns).
Node counts move in both directions as leaf scores change
alpha-beta cutoffs and transposition-table hits; the total rises
by 187 nodes. That is a measured search cost, not a strength
measurement.

## Recorded change: king-ring attack

One evaluation term added: each king loses 20 centipawns per
enemy non-king piece on the eight squares adjacent to the king,
the symmetric counterpart of king-ring defense on the same ring.
Sources are cited in the source code at the term. Scores and
node counts are deterministic; elapsed times varied widely
between repeated runs on the shared VM, so no elapsed-time claim
is made from them. Playing strength is not measured; self-play
conditions are undefined.

| Case | Score before | Score after | Nodes before | Nodes after |
| --- | ---: | ---: | ---: | ---: |
| startpos | 4 | 4 | 13940 | 13940 |
| opening-pawn-exchange | 2254 | 2254 | 30987 | 30987 |
| bishop-exchange | -21 | -21 | 22477 | 22485 |
| castle-build | 0 | 0 | 20615 | 20671 |
| hands | 0 | 0 | 2795 | 2795 |
| mate-in-one | 999999 | 999999 | 198 | 198 |
| mate-in-one-white | 999999 | 999999 | 198 | 198 |
| mate-in-three | 999997 | 999997 | 1144 | 1144 |
| total | | | 92354 | 92418 |

Scores are unchanged on every case; no suite root position has
an enemy piece on either king ring. Node counts rise by 64 in
total on the two cases whose search trees reach ring-attacker
leaf positions, as leaf scores change alpha-beta cutoffs and
transposition-table hits. That is a measured search cost, not a
strength measurement.

## Recorded change: evaluation index arithmetic

Major-piece mobility and king-ring evaluation now walk board
indices directly (rank step 9, file step -1 in SFEN scan order)
instead of constructing squares and re-deriving indices per
square. Semantics are unchanged: scores, node counts, and best
moves are identical on every case (total 92418 nodes). Total
search time over five consecutive suite runs on the shared VM
was 595-1039 ms (median 831 ms) before and 301-400 ms (median
371 ms) after; load from parallel work on the same VM varies
between runs, so the elapsed-time difference is recorded as
measured, not claimed as the change's isolated effect.

## Recorded change: king-ring attack cover

One evaluation term added: each king loses 10 centipawns per
square adjacent to it that any enemy piece attacks, the enemy
king included, counted once per square whether empty or
occupied. Sources are cited in the source code at the term.
Scores and node counts are deterministic; elapsed times varied
widely between repeated runs on the shared VM (total search
737-2306 ms over five consecutive suite runs), so no
elapsed-time claim is made from them. Playing strength is not
measured; self-play conditions are undefined.

| Case | Score before | Score after | Nodes before | Nodes after |
| --- | ---: | ---: | ---: | ---: |
| startpos | 4 | 4 | 13940 | 13956 |
| opening-pawn-exchange | 2254 | 2254 | 30987 | 31040 |
| bishop-exchange | -21 | -11 | 22485 | 22806 |
| castle-build | 0 | 0 | 20671 | 20868 |
| hands | 0 | 0 | 2795 | 2619 |
| mate-in-one | 999999 | 999999 | 198 | 198 |
| mate-in-one-white | 999999 | 999999 | 198 | 198 |
| mate-in-three | 999997 | 999997 | 1144 | 1071 |
| total | | | 92418 | 92756 |

Mate scores are unchanged, and only `bishop-exchange` changes
score, by exactly one covered ring square (10 centipawns).
Node counts move in both directions as leaf scores change
alpha-beta cutoffs and transposition-table hits; the total
rises by 338 nodes. That is a measured search cost, not a
strength measurement.

## Recorded change: king-ring defense cover

One evaluation term added: each king scores 5 centipawns per
square adjacent to it that an own non-king piece defends,
counted once per square whether empty or occupied; the king
itself is excluded because it defends every adjacent square.
Sources are cited in the source code at the term. Scores and
node counts are deterministic; elapsed times varied widely
between repeated runs on the shared VM (total search
1345-2414 ms over three consecutive suite runs), so no
elapsed-time claim is made from them. Playing strength is not
measured; self-play conditions are undefined.

| Case | Score before | Score after | Nodes before | Nodes after |
| --- | ---: | ---: | ---: | ---: |
| startpos | 4 | 4 | 13956 | 14349 |
| opening-pawn-exchange | 2254 | 2249 | 31040 | 31162 |
| bishop-exchange | -11 | -16 | 22806 | 22762 |
| castle-build | 0 | 0 | 20868 | 19665 |
| hands | 0 | 0 | 2619 | 2627 |
| mate-in-one | 999999 | 999999 | 198 | 198 |
| mate-in-one-white | 999999 | 999999 | 198 | 198 |
| mate-in-three | 999997 | 999997 | 1071 | 1071 |
| total | | | 92756 | 92032 |

Mate scores are unchanged. `opening-pawn-exchange` and
`bishop-exchange` each change score by exactly one defended
ring square (5 centipawns), and `castle-build` changes best
move at the same score. Node counts move in both directions
as leaf scores change alpha-beta cutoffs and
transposition-table hits; the total falls by 724 nodes. That
is a measured search cost, not a strength measurement.

## Self-play strength

The formal strength benchmark is `cargo run --release --bin
strength`: a USI match between two engine binaries, one JSON line
per game plus a summary line, checkpoint append and resume with
`--checkpoint <path>`. Defaults: 24 games in color-swapped pairs,
100 ms movetime per side (`--opponent-movetime-ms` to differ),
200-ply draw adjudication, and 8 deterministic random legal opening
plies per game (`--seed`), so repeated runs with one seed replay the
same openings. The candidate is the engine binary built beside the
benchmark; `--opponent <path>` takes any USI engine binary, and
`scripts/strength.sh <sha> [games] [movetime-ms]` builds a pinned
past commit as the opponent.

The score rate maps to Elo two ways: the plain logistic estimate
(`elo_diff`, ±800 caps) and the draw-model estimate (`bayes_elo`,
win/loss odds at the empirical draw ratio, the BayesElo form).
`--workers N` (default 4) plays games concurrently; wall-clock
movetime under CPU contention shifts both engines equally, so
recorded cross-version runs that compare node-exact play use
`--workers 1`. `--sprt elo0 elo1 alpha beta` runs a Wald sequential
probability ratio test between H0: elo0 and H1: elo1 and stops
dispatching games once the log-likelihood ratio crosses a bound;
in-flight games still finish and count. The protocol follows public
engine-testing practice. Sources: Elo rating system,
https://en.wikipedia.org/wiki/Elo_rating_system ; engine testing,
opening randomization, and adjudication,
https://www.chessprogramming.org/Engine_Testing ; SPRT,
https://www.chessprogramming.org/SPRT ; draw-model Elo,
R. Coulom, "BayesElo",
https://remi.coulom.free.fr/Bayesian-Elo/Bayesian-Elo.pdf .

Strength runs are expensive by design (minutes, not seconds); a
strength claim records the full summary line, the opponent identity,
and both movetimes.

Recorded harness validation (Apple Silicon Mac, 2027-01-02, same
build as candidate and opponent, seed 1, defaults otherwise):

- Candidate 100 ms vs opponent 10 ms, sequential, 24 games: 22-2,
  score rate 0.917, Elo +417, no draws, elapsed 107 s. The harness
  separates a ten-times time difference decisively.
- Candidate 100 ms vs opponent 100 ms, sequential, 12 games (smoke
  check only): 4-8, score rate 0.333, Elo -120. Twelve games carry
  roughly ±0.28 score-rate noise at one standard deviation, so a
  symmetric claim needs SPRT or many more games.
- SPRT 0/100 at alpha 0.05 beta 0.10, candidate 100 ms vs opponent
  10 ms, 4 workers, stopped at 16 games: 16-0, LLR 3.95 above the
  2.89 upper bound, accept-h1, elapsed 19.8 s. Parallel wall-clock
  play shifts ply counts against the sequential run, as expected
  under CPU contention.

## Recorded change: game rules and repetition-aware search

Four rule systems added, specified from the rules of shogi and
mirroring the companion TypeScript implementation (`shogi-js-test`,
same repository family):

- Piece-set validation on SFEN input: exactly one king per side and
  board-plus-hand counts within the set per base kind. The mate
  suite cases had been built without the mating side's king and are
  fixed to carry it; their scores are unchanged and their node
  counts move (`mate-in-one` 198 to 200, `mate-in-one-white` 198 to
  200, `mate-in-three` 1071 to 1265), lifting the suite total from
  92032 to 92229 nodes.
- Repetition adjudication at game level (`GameHistory`): a position
  recurring four times is a draw, unless exactly one side checked on
  all of its cycle moves, which loses for that side (perpetual
  check); both sides checking is a mutual-perpetual draw.
- Entering-king declaration: camp-plus-hand points (rook and bishop
  5, others 1, king excluded), the 27-point rule (Black 28, White
  27, king in camp, ten camp pieces, not in check), and the official
  declaration (31+ wins, 24-30 draws, any unmet condition loses,
  500-move bound).
- Repetition-aware search: the searcher carries the game hashes and
  the search path; a move recurring on either scores as a draw, and
  path-dependent draw scores stay out of the transposition table.
  `castle-build` loses one node (19665 to 19664) to a leaf that now
  scores as a search-path repetition; every other non-mate case is
  node-identical. The USI engine tracks its game history and
  searches with it, and the strength match adjudicates repetition
  and perpetual check instead of playing to the ply cap.

| Case | Score | Nodes before | Nodes after |
| --- | ---: | ---: | ---: |
| startpos | 4 | 14349 | 14349 |
| opening-pawn-exchange | 2249 | 31162 | 31162 |
| bishop-exchange | -16 | 22762 | 22762 |
| castle-build | 0 | 19665 | 19664 |
| hands | 0 | 2627 | 2627 |
| mate-in-one | 999999 | 198 | 200 |
| mate-in-one-white | 999999 | 198 | 200 |
| mate-in-three | 999997 | 1071 | 1265 |
| total | | 92032 | 92229 |

Strength validation re-run under the new adjudication (Apple Silicon
Mac, 2027-01-02, same build both sides, seed 1, 4 workers): candidate
100 ms vs opponent 10 ms, 24 games: 23-1, score rate 0.958, Elo +545,
no draws, elapsed 28 s. Earlier recorded runs predate repetition
adjudication and the parallel workers.

## Undefined

Evaluation terms beyond the hand-written baseline plus major-piece
mobility and king-ring defense, attack, and attack and defense
cover (piece-square tables, piece values), clock allocation from
`btime`/`wtime`/`byoyomi`, a parameter-tuning framework for the
evaluation constants, and make/unmake move application (positions
still clone per node) are not decided.
`go movetime` is supported as a deadline; how a clock budget maps
to a deadline is open.
