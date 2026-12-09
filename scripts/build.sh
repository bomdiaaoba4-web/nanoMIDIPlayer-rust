#!/usr/bin/env sh
set -eu
cd "$(dirname "$0")/.."
command -v cargo >/dev/null || { echo 'Install stable Rust from https://rustup.rs first.' >&2; exit 1; }
cargo test --all-targets
cargo build --release
printf 'Executable: %s\n' 'target/release/nanomidiplayer-rust'
