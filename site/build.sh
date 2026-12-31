#!/bin/sh
# Builds the site into dist/. It takes the wasm32-unknown-unknown target of Rust, and wasm-bindgen in the version of Cargo.lock.
set -eu
cd "$(dirname "$0")"
cargo build --locked --release --target wasm32-unknown-unknown
rm -rf dist
"${WASM_BINDGEN:-wasm-bindgen}" --target web --no-typescript --remove-name-section --out-dir dist target/wasm32-unknown-unknown/release/viewr-ops-site.wasm
cp web/* dist/
