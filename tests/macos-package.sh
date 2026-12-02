#!/usr/bin/env bash
set -euo pipefail
if [[ "$(uname -s)" != Darwin ]]; then
  printf '%s\n' 'Run this package test on macOS after bash scripts/build-macos.sh.' >&2
  exit 1
fi
project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"
version="$(node -p "require('./package.json').version")"
binary_name="$(node -p "require('./src-tauri/tauri.conf.json').mainBinaryName")"
identifier="$(node -p "require('./src-tauri/tauri.conf.json').identifier")"
archive="$project_root/build/releases/SuperClipboard-$version-macos-universal.zip"
mkdir -p build/qa
qa="$(mktemp -d "$project_root/build/qa/mac-package.XXXXXXXX")"
(cd build/releases; shasum -a 256 -c "$(basename "$archive").sha256")
unzip -Z1 "$archive" > "$qa/archive-entries.txt"
while IFS= read -r entry; do
  case "$entry" in
    *history.sqlite3*|*.scclip*|*/env/*|*/.git/*) printf 'Local data was packaged: %s\n' "$entry" >&2; exit 1 ;;
    SuperClipboard.app/*|__MACOSX/*) ;;
    *) printf 'Unexpected ZIP entry: %s\n' "$entry" >&2; exit 1 ;;
  esac
done < "$qa/archive-entries.txt"
ditto -xk "$archive" "$qa/extracted"
app="$qa/extracted/SuperClipboard.app"
binary="$app/Contents/MacOS/$binary_name"
test -x "$binary"
[[ "$(plutil -extract CFBundleShortVersionString raw -o - "$app/Contents/Info.plist")" == "$version" ]]
[[ "$(plutil -extract CFBundleIdentifier raw -o - "$app/Contents/Info.plist")" == "$identifier" ]]
[[ "$(plutil -extract LSUIElement raw -o - "$app/Contents/Info.plist")" == "true" ]]
for arch in arm64 x86_64; do xcrun lipo "$binary" -verify_arch "$arch"; done
codesign --verify --deep --strict "$app"
# A missing Intel slice must fail the same check used by the packager.
xcrun lipo "$binary" -thin arm64 -o "$qa/arm64-only"
xcrun lipo "$qa/arm64-only" -verify_arch arm64
if xcrun lipo "$qa/arm64-only" -verify_arch x86_64 2> "$qa/missing-architecture.txt"; then
  printf '%s\n' 'Architecture verification accepted an absent Intel slice.' >&2
  exit 1
fi
printf 'Mac universal package checks passed. Evidence: %s\n' "$qa"
