#!/usr/bin/env bash
# Build a sandbox-safe macOS DMG installer for Vibe Observer.
#
# Why a custom script instead of `cargo tauri build`'s built-in DMG?
# Tauri 2's bundle_dmg.sh wraps create-dmg, which uses Finder via
# AppleScript to position the app + Applications-shortcut icons.
# On modern macOS (sequoia+) that AppleEvent dance often times out
# under tightened automation/sandbox rules (-1712), and there's no
# way for the user to grant osascript automation permission to
# `cargo` without ad-hoc tccutil hacking.
#
# `hdiutil create` produces a perfectly functional read-only DMG
# with no AppleScript involvement at all — same end-user UX (drag
# the .app into Applications), without the fancy icon layout.
#
# Run AFTER `cargo tauri build` (or call it yourself; it will run
# tauri build if the .app is missing). Output:
#   target/release/bundle/dmg/VibeObserver_<version>_<arch>.dmg
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="$ROOT/target/release/bundle/macos/VibeObserver.app"

# Pull version + arch from the canonical sources so the file name
# matches what Tauri would have produced.
VERSION=$(grep '"version"' "$ROOT/crates/observer-app/tauri.conf.json" \
  | head -1 | sed -E 's/.*"version"[[:space:]]*:[[:space:]]*"([^"]+)".*/\1/')
ARCH=$(uname -m)
case "$ARCH" in
  arm64) ARCH="aarch64" ;;
  x86_64) ARCH="x64" ;;
esac

OUT_DIR="$ROOT/target/release/bundle/dmg"
OUT_DMG="$OUT_DIR/VibeObserver_${VERSION}_${ARCH}.dmg"

if [[ ! -d "$APP" ]]; then
  echo "→ $APP not found; running cargo tauri build first…"
  ( cd "$ROOT" && cargo tauri build --bundles app ) || {
    echo "✗ tauri build failed"; exit 1;
  }
fi

# Stage: copy .app + symlink to /Applications into a clean dir
STAGE=$(mktemp -d)
trap 'rm -rf "$STAGE"' EXIT
cp -R "$APP" "$STAGE/"
ln -s /Applications "$STAGE/Applications"

mkdir -p "$OUT_DIR"
rm -f "$OUT_DMG"

echo "→ packing $(basename "$OUT_DMG")…"
hdiutil create \
  -volname "VibeObserver" \
  -srcfolder "$STAGE" \
  -ov \
  -format UDZO \
  -fs HFS+ \
  "$OUT_DMG" >/dev/null

SIZE=$(du -h "$OUT_DMG" | cut -f1)
echo "✓ $OUT_DMG  ($SIZE)"
