// Formal strength-match protocol tests: expectations from the
// documented match protocol and the standard Elo estimate, never
// from implementation output.

use std::time::Duration;

use shogigod::strength::{
    MatchConfig, Sprt, SprtDecision, candidate_color, draw_model_elo, elo_diff, opening_moves,
    score_rate,
};
use shogigod::{Color, Position};

#[test]
fn opening_moves_are_deterministic_legal_and_counted() {
    let config = MatchConfig::default();
    let first = opening_moves(&config, 3);
    let second = opening_moves(&config, 3);
    assert_eq!(first.len() as u32, config.random_plies);
    assert_eq!(first, second);
    let mut position = Position::startpos();
    for mv in &first {
        assert!(position.legal_moves().contains(mv));
        position = position.apply(*mv).unwrap();
    }
}

#[test]
fn different_seeds_give_different_openings() {
    let first = MatchConfig {
        seed: 1,
        ..MatchConfig::default()
    };
    let second = MatchConfig {
        seed: 2,
        ..MatchConfig::default()
    };
    assert_ne!(opening_moves(&first, 0), opening_moves(&second, 0));
}

#[test]
fn pairs_swap_colors() {
    assert_eq!(candidate_color(0), Color::Black);
    assert_eq!(candidate_color(1), Color::White);
    assert_eq!(candidate_color(2), Color::Black);
}

#[test]
fn elo_uses_the_logistic_estimate() {
    assert_eq!(elo_diff(0.5), 0.0);
    assert!((elo_diff(0.75) - 190.8).abs() < 0.1);
    assert!((elo_diff(0.25) + 190.8).abs() < 0.1);
    assert_eq!(elo_diff(1.0), 800.0);
    assert_eq!(elo_diff(0.0), -800.0);
}

#[test]
fn score_rate_counts_draws_as_half() {
    assert_eq!(score_rate(2, 2, 4), 0.75);
    assert_eq!(score_rate(0, 0, 0), 0.5);
}

#[test]
fn sprt_bounds_are_wald_bounds() {
    let sprt = Sprt::new(0.0, 100.0, 0.05, 0.10);
    let (lower, upper) = sprt.bounds();
    assert!((lower - (0.10f64 / 0.95).ln()).abs() < 1e-9);
    assert!((upper - (0.90f64 / 0.05).ln()).abs() < 1e-9);
}

#[test]
fn sprt_accepts_h1_on_decisive_wins() {
    let mut sprt = Sprt::new(0.0, 200.0, 0.05, 0.10);
    assert_eq!(sprt.decision(), None);
    for _ in 0..20 {
        sprt.update(1.0);
    }
    assert_eq!(sprt.decision(), Some(SprtDecision::AcceptH1));
}

#[test]
fn sprt_starts_neutral() {
    let sprt = Sprt::new(0.0, 100.0, 0.05, 0.10);
    assert_eq!(sprt.games(), 0);
    assert_eq!(sprt.llr(), 0.0);
    assert_eq!(sprt.decision(), None);
}

#[test]
fn draw_model_elo_reduces_to_logistic_without_draws() {
    assert_eq!(draw_model_elo(0.5, 0.0), 0.0);
    assert!((draw_model_elo(0.75, 0.0) - 190.8).abs() < 0.1);
}

#[test]
fn draw_model_elo_uses_the_win_loss_ratio_with_draws() {
    // Score 0.7 with draw ratio 0.3: win 0.55, loss 0.15.
    assert!((draw_model_elo(0.7, 0.3) - 225.8).abs() < 0.1);
}

#[test]
fn defaults_match_the_documented_protocol() {
    let config = MatchConfig::default();
    assert_eq!(config.games % 2, 0, "games pair into color-swapped rounds");
    assert_eq!(config.movetime, Duration::from_millis(100));
    assert_eq!(config.opponent_movetime, Duration::from_millis(100));
    assert_eq!(config.max_plies, 200);
    assert_eq!(config.random_plies, 8);
    assert_eq!(config.seed, 1);
}
