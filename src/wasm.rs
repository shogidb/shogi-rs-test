//! WASM USI entry point for browser workers.

use crate::UsiEngine;
use wasm_bindgen::prelude::*;

// USI engine driven by one-line commands
#[wasm_bindgen]
pub struct WasmEngine {
    inner: UsiEngine,
}

#[wasm_bindgen]
impl WasmEngine {
    // Fresh engine at the initial position
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            inner: UsiEngine::new(),
        }
    }

    // Process one USI command; response lines joined by '\n'
    pub fn command(&mut self, line: &str) -> String {
        if UsiEngine::is_quit(line) {
            return String::new();
        }
        self.inner.handle_line(line).join("\n")
    }
}

impl Default for WasmEngine {
    fn default() -> Self {
        Self::new()
    }
}
