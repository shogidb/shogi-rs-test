#!/usr/bin/env bash
# Self-play strength match: current build vs a pinned past commit.
set -euo pipefail
cd "$(dirname "$0")/.."

sha=${1:?baseline commit sha required}
games=${2:-24}
movetime=${3:-100}

cargo build --release --bin shogigod --bin strength
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
git init --object-format=sha256 "$tmp/baseline"
git -C "$tmp/baseline" remote add origin https://github.com/shogigod/shogigod.git
git -C "$tmp/baseline" fetch origin main
git -C "$tmp/baseline" checkout "$sha"
(cd "$tmp/baseline" && CARGO_TARGET_DIR="$tmp/target" cargo build --release --bin shogigod)

./target/release/strength \
  --opponent "$tmp/target/release/shogigod" \
  --games "$games" \
  --movetime-ms "$movetime" \
  --checkpoint strength.checkpoint.jsonl
