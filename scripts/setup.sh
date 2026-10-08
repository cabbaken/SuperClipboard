#!/usr/bin/env bash
set -euo pipefail
project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"
export CARGO_HOME="$project_root/env/cargo"
export RUSTUP_HOME="$project_root/env/rustup"
export CARGO_TARGET_DIR="$project_root/build/target"
export PLAYWRIGHT_BROWSERS_PATH="$project_root/env/playwright"
export TMPDIR="$project_root/env/tmp"
mkdir -p env/node_modules "$TMPDIR"
if [ ! -e node_modules ]; then ln -s env/node_modules node_modules; fi
if [ ! -L node_modules ] || [ "$(cd node_modules && pwd -P)" != "$(cd env/node_modules && pwd -P)" ]; then
  echo 'node_modules must link to env/node_modules. Move any existing dependency directory yourself, then rerun setup.' >&2
  exit 1
fi
if [ "${1:-}" = "--rust" ] && [ ! -x "$CARGO_HOME/bin/cargo" ]; then
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs -o env/rustup-init.sh
  sh env/rustup-init.sh -y --no-modify-path --profile minimal
fi
export PATH="$CARGO_HOME/bin:$PATH"
pnpm install --config.confirmModulesPurge=false --store-dir ./env/pnpm-store --modules-dir ./node_modules --virtual-store-dir ./node_modules/.pnpm
