#!/usr/bin/env bash
# Builds the browser version into ./site (needs: rustup target add wasm32-unknown-unknown,
# and `cargo install wasm-bindgen-cli --version 0.2.130 --locked`).
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build -p mpesa-web --target wasm32-unknown-unknown --release --locked
rm -rf site && mkdir -p site/pkg site/sample
wasm-bindgen --target web --no-typescript --out-dir site/pkg \
  target/wasm32-unknown-unknown/release/mpesa_web.wasm
cp web/index.html web/app.js web/style.css site/
cp tests/fixtures/synthetic_statement.pdf site/sample/
echo "Built ./site  (serve it: python -m http.server 8080 --directory site)"
