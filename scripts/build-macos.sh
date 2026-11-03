#!/usr/bin/env bash
set -euo pipefail

usage() {
  printf '%s\n' 'Usage: bash scripts/build-macos.sh [universal|apple-silicon|intel]' \
    'Run on macOS after: bash scripts/setup.sh --rust' \
    'Builds an ad-hoc signed .app and a ZIP for personal testing.'
}
case "${1:-universal}" in
  --help|-h) usage; exit 0 ;;
  universal) target=universal-apple-darwin; architecture=universal; arches=(arm64 x86_64); rust_targets=(aarch64-apple-darwin x86_64-apple-darwin) ;;
  apple-silicon) target=aarch64-apple-darwin; architecture=arm64; arches=(arm64); rust_targets=(aarch64-apple-darwin) ;;
  intel) target=x86_64-apple-darwin; architecture=x64; arches=(x86_64); rust_targets=(x86_64-apple-darwin) ;;
  *) usage >&2; exit 2 ;;
esac
if [[ $# -gt 1 ]]; then usage >&2; exit 2; fi
if [[ "$(uname -s)" != Darwin ]]; then
  printf '%s\n' 'macOS packaging requires a Mac with Xcode Command Line Tools. Run this script on the Mac, not Windows or WSL.' >&2
  exit 1
fi

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"
export CARGO_HOME="$project_root/env/cargo"
export RUSTUP_HOME="$project_root/env/rustup"
export CARGO_TARGET_DIR="$project_root/build/target"
export TMPDIR="$project_root/env/tmp"
export PATH="$CARGO_HOME/bin:$PATH"
for tool in node pnpm cargo rustup xcrun ditto plutil codesign shasum unzip; do
  if ! command -v "$tool" >/dev/null; then
    printf 'Missing build tool: %s. Install Xcode Command Line Tools, Node.js and pnpm, then run bash scripts/setup.sh --rust.\n' "$tool" >&2
    exit 1
  fi
done
xcrun --find clang >/dev/null
xcrun --find lipo >/dev/null
node scripts/version.mjs check
version="$(node -p "require('./package.json').version")"
binary_name="$(node -p "require('./src-tauri/tauri.conf.json').mainBinaryName")"
releases="$project_root/build/releases"
name="SuperClipboard-$version-macos-$architecture"
archive="$releases/$name.zip"
for existing in "$archive" "$archive.sha256"; do
  if [[ -e "$existing" ]]; then
    printf 'Release already exists: %s. Preserve it and choose a new version before building again.\n' "$existing" >&2
    exit 1
  fi
done

mkdir -p "$TMPDIR" "$releases"
rustup target add "${rust_targets[@]}"
pnpm desktop:build --target "$target" --bundles app --ci
app="$CARGO_TARGET_DIR/$target/release/bundle/macos/SuperClipboard.app"
binary="$app/Contents/MacOS/$binary_name"
if [[ ! -f "$binary" ]]; then
  printf 'Expected app executable was not built: %s\n' "$binary" >&2
  exit 1
fi
# Check separately for lipo versions that accept only one -verify_arch value.
for arch in "${arches[@]}"; do
  xcrun lipo "$binary" -verify_arch "$arch"
done
embedded_version="$(plutil -extract CFBundleShortVersionString raw -o - "$app/Contents/Info.plist")"
if [[ "$embedded_version" != "$version" ]]; then
  printf 'Bundle version %s does not match source version %s.\n' "$embedded_version" "$version" >&2
  exit 1
fi
codesign --verify --deep --strict "$app"

# ditto preserves the executable permissions and bundle links when unpacked on a Mac.
# Stage output before committing either immutable release file.
stage="$(mktemp -d "$releases/.macos-package.XXXXXXXX")"
trap 'rm -f "$stage/package.zip" "$stage/package.sha256"; rmdir "$stage"' EXIT
ditto -c -k --sequesterRsrc --keepParent "$app" "$stage/package.zip"
unzip -tq "$stage/package.zip"
hash="$(shasum -a 256 "$stage/package.zip")"
hash="${hash%% *}"
printf '%s  %s.zip\n' "$hash" "$name" > "$stage/package.sha256"
# Hard links fail on an existing destination, including a concurrent build.
ln "$stage/package.zip" "$archive"
if ! ln "$stage/package.sha256" "$archive.sha256"; then
  rm -f "$archive"
  exit 1
fi
printf 'App: %s\nZIP: %s\nSHA-256: %s\n' "$app" "$archive" "$hash"
printf '%s\n' 'This app is ad-hoc signed for personal testing; it is not Developer ID signed or notarized.'
