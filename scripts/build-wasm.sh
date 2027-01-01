#!/usr/bin/env bash
# Build the browser USI package with wasm-bindgen --target web.
set -euo pipefail

cd "$(dirname "$0")/.."
cargo build --release --target wasm32-unknown-unknown
wasm-bindgen --target web --out-dir out/wasm \
  target/wasm32-unknown-unknown/release/shogigod.wasm
