//! Self-play strength match protocol: openings, pairing, and Elo.
//!
//! The match design follows public engine-testing practice, not any
//! existing engine's code: random legal openings to avoid repeat
//! games, color-swapped pairs, ply-cap draw adjudication, short time
//! controls with many games, and the logistic Elo estimate. Sources:
//! Elo rating system, https://en.wikipedia.org/wiki/Elo_rating_system ;
//! engine testing (SPRT, opening randomization, adjudication),
//! https://www.chessprogramming.org/Engine_Testing and
//! https://www.chessprogramming.org/SPRT .

use std::time::Duration;

use crate::position::Position;
use crate::types::{Color, Move};

// Match parameters; defaults keep one full match within minutes.
#[derive(Clone, Debug)]
pub struct MatchConfig {
    pub games: u32,
    pub movetime: Duration,
    pub opponent_movetime: Duration,
    pub max_plies: u32,
    pub random_plies: u32,
    pub seed: u64,
}

impl Default for MatchConfig {
    fn default() -> Self {
        Self {
            games: 24,
            movetime: Duration::from_millis(100),
            opponent_movetime: Duration::from_millis(100),
            max_plies: 200,
            random_plies: 8,
            seed: 1,
        }
    }
}

// Side the candidate takes in one game; pairs swap colors so the
// first-move advantage cancels.
pub fn candidate_color(game_index: u32) -> Color {
    if game_index % 2 == 0 {
        Color::Black
    } else {
        Color::White
    }
}

// SplitMix64 finalizer; deterministic opening randomness without
// external crates.
fn splitmix64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

// Deterministic legal opening randomization: `random_plies` random
// legal moves from the initial position, seeded per game, so the same
// seed and game index always produce the same opening.
pub fn opening_moves(config: &MatchConfig, game_index: u32) -> Vec<Move> {
    let mut state = config.seed ^ (game_index as u64).wrapping_mul(0xD1B5_4A32_D192_ED03);
    let mut position = Position::startpos();
    let mut moves = Vec::new();
    for _ in 0..config.random_plies {
        let legal = position.legal_moves();
        if legal.is_empty() {
            break;
        }
        let picked = legal[(splitmix64(&mut state) % legal.len() as u64) as usize];
        position = position.apply_unchecked(picked);
        moves.push(picked);
    }
    moves
}

// Elo difference from the candidate's score rate (1 win, 0.5 draw,
// 0 loss), the standard logistic estimate; ±800 caps the perfect
// and zero scores.
pub fn elo_diff(score_rate: f64) -> f64 {
    let rate = score_rate.clamp(0.0, 1.0);
    if rate >= 1.0 {
        return 800.0;
    }
    if rate <= 0.0 {
        return -800.0;
    }
    -400.0 * (1.0 / rate - 1.0).log10()
}

// Candidate score rate over a match.
pub fn score_rate(wins: u32, draws: u32, games: u32) -> f64 {
    if games == 0 {
        return 0.5;
    }
    (f64::from(wins) + 0.5 * f64::from(draws)) / f64::from(games)
}

// Logistic expected score of one Elo difference.
fn logistic(elo: f64) -> f64 {
    1.0 / (1.0 + 10.0_f64.powf(-elo / 400.0))
}

// Draw-model Elo (BayesElo style): with the empirical draw ratio `d`,
// the win and loss probabilities of a score rate `s` are `s - d/2` and
// `1 - s - d/2`, and Elo is 400 log10 of their ratio. Degenerate
// ratios (a zero side probability) fall back to the no-draw logistic.
// Sources: https://www.chessprogramming.org/SPRT and
// R. Coulom, "BayesElo",
// https://remi.coulom.free.fr/Bayesian-Elo/Bayesian-Elo.pdf
pub fn draw_model_elo(score_rate: f64, draw_ratio: f64) -> f64 {
    let s = score_rate.clamp(0.0, 1.0);
    let d = draw_ratio.clamp(0.0, 1.0);
    let win = s - d / 2.0;
    let loss = 1.0 - s - d / 2.0;
    if win <= 0.0 {
        return -800.0;
    }
    if loss <= 0.0 {
        return 800.0;
    }
    400.0 * (win / loss).log10()
}

// Wald sequential probability ratio test between H0: elo0 and
// H1: elo1, with type-I error `alpha` and type-II error `beta`. The
// log-likelihood ratio accumulates over games under the trinomial
// win/draw/loss model with the empirical draw ratio, as described on
// https://www.chessprogramming.org/SPRT .
#[derive(Clone, Debug)]
pub struct Sprt {
    elo0: f64,
    elo1: f64,
    alpha: f64,
    beta: f64,
    wins: u32,
    draws: u32,
    losses: u32,
}

// SPRT verdict once a bound is crossed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SprtDecision {
    AcceptH0,
    AcceptH1,
}

impl Sprt {
    pub fn new(elo0: f64, elo1: f64, alpha: f64, beta: f64) -> Self {
        Self {
            elo0,
            elo1,
            alpha,
            beta,
            wins: 0,
            draws: 0,
            losses: 0,
        }
    }

    // Score one game: 1.0 win, 0.5 draw, 0.0 loss from the
    // candidate's perspective.
    pub fn update(&mut self, score: f64) {
        if score > 0.75 {
            self.wins += 1;
        } else if score < 0.25 {
            self.losses += 1;
        } else {
            self.draws += 1;
        }
    }

    // Games counted so far.
    pub fn games(&self) -> u32 {
        self.wins + self.draws + self.losses
    }

    // Configured (elo0, elo1, alpha, beta).
    pub fn parameters(&self) -> (f64, f64, f64, f64) {
        (self.elo0, self.elo1, self.alpha, self.beta)
    }

    // Lower and upper log-likelihood-ratio bounds:
    // H0 is accepted at or below the lower, H1 at or above the upper.
    pub fn bounds(&self) -> (f64, f64) {
        (
            (self.beta / (1.0 - self.alpha)).ln(),
            ((1.0 - self.beta) / self.alpha).ln(),
        )
    }

    // Current log-likelihood ratio under the trinomial model with the
    // empirical draw ratio; 0.0 before any game exists.
    pub fn llr(&self) -> f64 {
        let games = self.games();
        if games == 0 {
            return 0.0;
        }
        let draw_ratio = f64::from(self.draws) / f64::from(games);
        let probs = |elo: f64| {
            let s = logistic(elo);
            let win = (s - draw_ratio / 2.0).max(1e-9);
            let loss = (1.0 - s - draw_ratio / 2.0).max(1e-9);
            (win, draw_ratio.max(1e-9), loss)
        };
        let (w0, d0, l0) = probs(self.elo0);
        let (w1, d1, l1) = probs(self.elo1);
        f64::from(self.wins) * (w1 / w0).ln()
            + f64::from(self.draws) * (d1 / d0).ln()
            + f64::from(self.losses) * (l1 / l0).ln()
    }

    // Verdict at the current ratio, if a bound is crossed.
    pub fn decision(&self) -> Option<SprtDecision> {
        let (lower, upper) = self.bounds();
        let llr = self.llr();
        if llr >= upper {
            Some(SprtDecision::AcceptH1)
        } else if llr <= lower {
            Some(SprtDecision::AcceptH0)
        } else {
            None
        }
    }
}
