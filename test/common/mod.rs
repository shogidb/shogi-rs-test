// Shared formal-test helper

use shogigod::Position;

// Legal move USI list
pub fn usi_moves(position: &Position) -> Vec<String> {
    position
        .legal_moves()
        .iter()
        .map(|mv| mv.to_usi())
        .collect()
}
