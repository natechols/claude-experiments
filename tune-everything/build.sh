#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")" && pwd)"

if ! command -v wasm-pack &>/dev/null; then
  echo "Error: wasm-pack not found. Install with: cargo install wasm-pack"
  exit 1
fi

if ! command -v npm &>/dev/null; then
  echo "Error: npm not found. Install Node.js from https://nodejs.org"
  exit 1
fi

echo "Building Rust → WebAssembly..."
wasm-pack build \
  --target web \
  --out-dir "$ROOT/frontend/src/pkg" \
  --release \
  "$ROOT"

echo ""
echo "Installing frontend dependencies..."
cd "$ROOT/frontend"
npm install

echo ""
echo "Done! To start the dev server:"
echo "  cd frontend && npm run dev"
