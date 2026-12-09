#!/bin/bash
set -e

echo "Running rusty-radial-menu tests..."
cargo test

if cargo fmt --version >/dev/null 2>&1; then
    cargo fmt --check
fi
if cargo clippy --version >/dev/null 2>&1; then
    cargo clippy --all-targets -- -D warnings
fi
cargo build --release
