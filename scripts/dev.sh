#!/usr/bin/env bash
set -euo pipefail
project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"
export CARGO_HOME="$project_root/env/cargo"
export RUSTUP_HOME="$project_root/env/rustup"
export CARGO_TARGET_DIR="$project_root/build/target"
export PLAYWRIGHT_BROWSERS_PATH="$project_root/env/playwright"
export TMPDIR="$project_root/env/tmp"
mkdir -p "$TMPDIR"
export PATH="$CARGO_HOME/bin:$PATH"
case "${1:-}" in
  --web) pnpm dev ;;
  --build) pnpm desktop:build ;;
  --test) pnpm test; cargo test --manifest-path src-tauri/Cargo.toml --no-default-features --lib --test store --test sync ;;
  *) pnpm desktop:dev ;;
esac
