#!/bin/sh
set -eu
cd "$(dirname "$0")"
python3 scripts/fetch.py
npm ci --ignore-scripts --no-audit --no-fund
npm run build
cargo test --locked
cargo build --locked --release --target aarch64-unknown-linux-musl
python3 scripts/package.py
