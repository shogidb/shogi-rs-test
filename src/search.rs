//! Iterative-deepening negamax search with transposition table and quiescence.

use std::collections::HashSet;
use std::time::Duration;

use crate::clock::Instant;
use crate::position::Position;
use crate::types::{Color, Move};

// Mate score magnitude
pub const MATE_SCORE: i32 = 1_000_000;

// Search outcome
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchResult {
    pub best_move: Option<Move>,
    pub score: i32,
    pub nodes: u64,
    pub pv: Vec<Move>,
    // Completed iterative-deepening depth
    pub depth: u32,
}

// Transposition table slots; index is the low hash bits
const TT_SLOTS: usize = 1 << 16;

// Maximum search ply; quiescence stops here
const MAX_PLY: u32 = 128;

// Bound kind stored in the transposition table
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Bound {
    Exact,
    Lower,
    Upper,
}

// Transposition table entry
#[derive(Clone, Copy, Debug)]
struct TtEntry {
    key: u64,
    depth: u32,
    score: i32,
    bound: Bound,
    best: Option<Move>,
}

impl Position {
    // Fixed-depth search: iterative deepening to `depth`, transposition
    // table, killer and history ordering, capture quiescence
    pub fn search(&self, depth: u32) -> SearchResult {
        self.search_inner(depth, None, &[])
    }

    // Time-limited search: iterative deepening until the deadline,
    // keeping the last completed iteration; always returns a legal
    // best move when one exists
    pub fn search_timed(&self, max_depth: u32, limit: Duration) -> SearchResult {
        self.search_inner(max_depth, Some(Instant::now() + limit), &[])
    }

    // Time-limited search aware of the game history before the root:
    // a move repeating any earlier game position scores as a
    // repetition draw.
    pub fn search_timed_history(
        &self,
        max_depth: u32,
        limit: Duration,
        history: &[u64],
    ) -> SearchResult {
        self.search_inner(max_depth, Some(Instant::now() + limit), history)
    }

    // Iterative deepening driver
    fn search_inner(
        &self,
        max_depth: u32,
        deadline: Option<Instant>,
        game_history: &[u64],
    ) -> SearchResult {
        let max_depth = max_depth.min(MAX_PLY);
        let game_hashes: std::collections::HashSet<u64> = game_history.iter().copied().collect();
        let mut searcher = Searcher::new(deadline, game_hashes);
        let mut completed: Option<SearchResult> = None;
        let first_depth = if max_depth == 0 { 0 } else { 1 };
        for depth in first_depth..=max_depth {
            let (score, pv) = searcher.negamax(self, depth, -MATE_SCORE - 1, MATE_SCORE + 1, 0);
            if searcher.aborted {
                break;
            }
            let result = SearchResult {
                best_move: pv.first().copied(),
                score,
                nodes: searcher.nodes,
                pv,
                depth,
            };
            // Proven mate within the nominal depth cannot improve
            let mate_ply = MATE_SCORE - score.abs();
            completed = Some(result);
            if score.abs() > MATE_SCORE - 1000 && mate_ply <= depth as i32 {
                break;
            }
            if deadline.is_some_and(|deadline| Instant::now() >= deadline) {
                break;
            }
        }
        match completed {
            Some(mut result) => {
                result.nodes = searcher.nodes;
                // TT walk can extend a PV truncated by a table cutoff
                let walked = searcher.reconstruct_pv(self, result.depth as usize + 16);
                if walked.first().copied() == result.best_move && walked.len() >= result.pv.len() {
                    result.pv = walked;
                }
                result
            }
            None => {
                // Deadline before depth 1 completed: ordered legal move
                let moves = self.ordered_moves(&searcher, None, 0);
                SearchResult {
                    best_move: moves.first().copied(),
                    score: if moves.is_empty() {
                        -MATE_SCORE
                    } else {
                        self.evaluate()
                    },
                    nodes: searcher.nodes,
                    pv: moves.first().copied().into_iter().collect(),
                    depth: 0,
                }
            }
        }
    }

    // Legal moves ordered: TT move, captures by MVV-LVA, killers,
    // history, quiet promotions ahead of plain quiet moves
    fn ordered_moves(&self, searcher: &Searcher, tt_move: Option<Move>, ply: u32) -> Vec<Move> {
        self.order_moves(self.legal_moves(), searcher, tt_move, ply)
    }

    // Order a given move list; stable sort keeps equal-key order
    fn order_moves(
        &self,
        mut moves: Vec<Move>,
        searcher: &Searcher,
        tt_move: Option<Move>,
        ply: u32,
    ) -> Vec<Move> {
        moves.sort_by_cached_key(|mv| {
            std::cmp::Reverse(searcher.order_score(self, *mv, tt_move, ply))
        });
        moves
    }
}

// Search state: transposition table, killers, history, node count,
// optional deadline
struct Searcher {
    tt: Vec<Option<TtEntry>>,
    killers: [[Option<Move>; 2]; MAX_PLY as usize],
    history: Vec<i32>,
    nodes: u64,
    deadline: Option<Instant>,
    aborted: bool,
    // True while the subtree under evaluation contained a
    // repetition-draw score; such path-dependent values stay out of
    // the transposition table.
    repetition_seen: bool,
    // Game hashes before the root plus the current search path; a
    // position recurring on either is a draw by repetition.
    seen: Vec<u64>,
    game_hashes: std::collections::HashSet<u64>,
}

impl Searcher {
    // Fresh search state
    fn new(deadline: Option<Instant>, game_hashes: std::collections::HashSet<u64>) -> Self {
        Self {
            tt: vec![None; TT_SLOTS],
            killers: [[None; 2]; MAX_PLY as usize],
            history: vec![0; 2 * 88 * 81 * 2],
            nodes: 0,
            deadline,
            aborted: false,
            repetition_seen: false,
            seen: Vec::new(),
            game_hashes,
        }
    }

    // Periodic deadline check
    fn check_deadline(&mut self) {
        if self.nodes % 1024 == 0
            && self
                .deadline
                .is_some_and(|deadline| Instant::now() >= deadline)
        {
            self.aborted = true;
        }
    }

    // Table probe by full key
    fn probe(&self, hash: u64) -> Option<TtEntry> {
        self.tt[(hash as usize) & (TT_SLOTS - 1)].filter(|entry| entry.key == hash)
    }

    // Depth-preferred table store; mate scores stored ply-relative
    fn store(
        &mut self,
        hash: u64,
        depth: u32,
        score: i32,
        bound: Bound,
        best: Option<Move>,
        ply: u32,
    ) {
        let slot = &mut self.tt[(hash as usize) & (TT_SLOTS - 1)];
        if slot.is_some_and(|entry| entry.key == hash && entry.depth > depth) {
            return;
        }
        *slot = Some(TtEntry {
            key: hash,
            depth,
            score: score_to_tt(score, ply),
            bound,
            best,
        });
    }

    // History table index for one move
    fn history_index(color: Color, mv: Move) -> usize {
        let origin = match (mv.from, mv.drop) {
            (Some(from), _) => from.index(),
            (None, Some(kind)) => 81 + kind.hand_index().expect("droppable kind"),
            (None, None) => unreachable!("move has neither origin nor drop kind"),
        };
        ((color.index() * 88 + origin) * 81 + mv.to.index()) * 2 + usize::from(mv.promote)
    }

    // Move ordering score; higher searches first
    fn order_score(&self, position: &Position, mv: Move, tt_move: Option<Move>, ply: u32) -> i32 {
        if tt_move == Some(mv) {
            return 30_000_000;
        }
        if position.is_capture(mv) {
            let victim = position.piece_at(mv.to).expect("capture target").kind;
            let attacker = position
                .piece_at(mv.from.expect("capture origin"))
                .expect("capture attacker")
                .kind;
            return 20_000_000 + victim.value() * 32 - attacker.value() / 32
                + if mv.promote { 100_000 } else { 0 };
        }
        let killers = self.killers[(ply.min(MAX_PLY - 1)) as usize];
        if killers[0] == Some(mv) {
            return 19_000_000;
        }
        if killers[1] == Some(mv) {
            return 18_900_000;
        }
        self.history[Self::history_index(position.turn, mv)].min(18_000_000)
            + if mv.promote { 500_000 } else { 0 }
    }

    // Killer and history update on a quiet beta cutoff
    fn record_cutoff(&mut self, position: &Position, mv: Move, depth: u32, ply: u32) {
        if position.is_capture(mv) {
            return;
        }
        let killers = &mut self.killers[(ply.min(MAX_PLY - 1)) as usize];
        if killers[0] != Some(mv) {
            killers[1] = killers[0];
            killers[0] = Some(mv);
        }
        let index = Self::history_index(position.turn, mv);
        self.history[index] += (depth * depth) as i32;
    }

    // Principal variation by walking table best moves
    fn reconstruct_pv(&self, root: &Position, limit: usize) -> Vec<Move> {
        let mut pv = Vec::new();
        let mut position = root.clone();
        let mut seen = HashSet::new();
        while pv.len() < limit && seen.insert(position.hash()) {
            let Some(best) = self.probe(position.hash()).and_then(|entry| entry.best) else {
                break;
            };
            if !position.legal_moves().contains(&best) {
                break;
            }
            pv.push(best);
            position = position.apply_unchecked(best);
        }
        pv
    }

    // Negamax alpha-beta core with transposition table
    fn negamax(
        &mut self,
        position: &Position,
        depth: u32,
        mut alpha: i32,
        beta: i32,
        ply: u32,
    ) -> (i32, Vec<Move>) {
        self.nodes += 1;
        self.check_deadline();
        if self.aborted {
            return (0, Vec::new());
        }
        // Repetition: a position recurring on the game path or the
        // search path scores as a draw. The root position is exempt
        // (it is the position itself); its hash is still on `seen`
        // for the children. Repetition-draw scores are path-dependent
        // and are never stored in the transposition table.
        if ply > 0
            && (self.seen.contains(&position.hash()) || self.game_hashes.contains(&position.hash()))
        {
            self.repetition_seen = true;
            return (0, Vec::new());
        }
        if depth == 0 {
            return (self.quiescence(position, alpha, beta, ply), Vec::new());
        }
        let alpha_orig = alpha;
        let mut tt_move = None;
        if let Some(entry) = self.probe(position.hash()) {
            tt_move = entry.best;
            if ply > 0 && entry.depth >= depth {
                let score = score_from_tt(entry.score, ply);
                let pv: Vec<Move> = entry.best.into_iter().collect();
                match entry.bound {
                    Bound::Exact => return (score, pv),
                    Bound::Lower if score >= beta => return (score, pv),
                    Bound::Upper if score <= alpha => return (score, pv),
                    _ => {}
                }
            }
        }
        let moves = position.ordered_moves(self, tt_move, ply);
        if moves.is_empty() {
            // No legal move loses, in check or not
            let score = -MATE_SCORE + ply as i32;
            self.store(position.hash(), depth, score, Bound::Exact, None, ply);
            return (score, Vec::new());
        }
        // Track the search path; repetition-draw scores from the
        // subtree keep this node out of the table.
        self.seen.push(position.hash());
        let repetition_before = self.repetition_seen;
        self.repetition_seen = false;
        let mut best_score = i32::MIN;
        let mut best_move = None;
        let mut best_pv = Vec::new();
        for mv in moves {
            let next = position.apply_unchecked(mv);
            let (child_score, child_pv) = self.negamax(&next, depth - 1, -beta, -alpha, ply + 1);
            if self.aborted {
                return (0, Vec::new());
            }
            let score = -child_score;
            if score > best_score {
                best_score = score;
                best_move = Some(mv);
                best_pv = std::iter::once(mv).chain(child_pv).collect();
            }
            if score > alpha {
                alpha = score;
                if alpha >= beta {
                    self.record_cutoff(position, mv, depth, ply);
                    break;
                }
            }
        }
        self.seen.pop();
        let repetition_in_subtree = self.repetition_seen;
        self.repetition_seen = repetition_before || repetition_in_subtree;
        let bound = if best_score <= alpha_orig {
            Bound::Upper
        } else if best_score >= beta {
            Bound::Lower
        } else {
            Bound::Exact
        };
        if !repetition_in_subtree {
            self.store(position.hash(), depth, alpha, bound, best_move, ply);
        }
        (alpha, best_pv)
    }

    // Capture-only quiescence; all evasions when in check
    fn quiescence(&mut self, position: &Position, mut alpha: i32, beta: i32, ply: u32) -> i32 {
        self.nodes += 1;
        self.check_deadline();
        if self.aborted {
            return 0;
        }
        if ply >= MAX_PLY {
            return position.evaluate();
        }
        let in_check = position.is_in_check(position.turn());
        if !in_check {
            let stand_pat = position.evaluate();
            if stand_pat >= beta {
                return stand_pat;
            }
            alpha = alpha.max(stand_pat);
        }
        // In check every evasion is searched; otherwise captures only,
        // generated directly so drops are never enumerated here
        let moves = if in_check {
            position.ordered_moves(self, None, ply)
        } else {
            position.order_moves(position.legal_captures(), self, None, ply)
        };
        if moves.is_empty() {
            // No capture is not mate while a quiet legal move exists
            if in_check || !position.has_legal_move() {
                return -MATE_SCORE + ply as i32;
            }
            return alpha;
        }
        for mv in moves {
            let next = position.apply_unchecked(mv);
            let score = -self.quiescence(&next, -beta, -alpha, ply + 1);
            if self.aborted {
                return 0;
            }
            if score >= beta {
                return score;
            }
            alpha = alpha.max(score);
        }
        alpha
    }
}

// Mate score to ply-relative table form
fn score_to_tt(score: i32, ply: u32) -> i32 {
    if score > MATE_SCORE - 1000 {
        score + ply as i32
    } else if score < -MATE_SCORE + 1000 {
        score - ply as i32
    } else {
        score
    }
}

// Mate score from ply-relative table form
fn score_from_tt(score: i32, ply: u32) -> i32 {
    if score > MATE_SCORE - 1000 {
        score - ply as i32
    } else if score < -MATE_SCORE + 1000 {
        score + ply as i32
    } else {
        score
    }
}
