#!/usr/bin/env sh
# Builds HexaBit and runs all checks and tests afterwards.
# Usage: ./scripts/build.sh [--screenshots]
set -eu
cd "$(dirname "$0")/.."

step() {
    name=$1; shift
    printf '\033[36m==> %s\033[0m\n' "$name"
    "$@" || { printf '\033[31mFAILED: %s\033[0m\n' "$name"; exit 1; }
}

step "Check formatting"    cargo fmt --all -- --check
step "Clippy (lints)"      cargo clippy --all-targets -- -D warnings
step "Clippy (web/wasm)"   cargo clippy --target wasm32-unknown-unknown -- -D warnings
step "Release build"       cargo build --release
step "Tests"               cargo test
if [ "${1:-}" = "--screenshots" ]; then
    step "Screenshots" cargo test --test screenshots -- --ignored
fi

printf '\033[32mOK – build and all tests passed: target/release/\033[0m\n'
