//! Monotonic wall clock; std::time::Instant panics on wasm32.

#[cfg(target_arch = "wasm32")]
use std::time::Duration;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) type Instant = std::time::Instant;

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = performance)]
    fn now() -> f64;
}

// Milliseconds since the time origin, via performance.now()
#[cfg(target_arch = "wasm32")]
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub(crate) struct Instant(f64);

#[cfg(target_arch = "wasm32")]
impl Instant {
    // Current time
    pub(crate) fn now() -> Self {
        Self(now())
    }
}

#[cfg(target_arch = "wasm32")]
impl std::ops::Add<Duration> for Instant {
    type Output = Self;

    // Deadline after a duration
    fn add(self, rhs: Duration) -> Self {
        Self(self.0 + rhs.as_secs_f64() * 1000.0)
    }
}
