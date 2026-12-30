#!/usr/bin/env bash
# Copy the brand kit's Icon Composer document into the app, or verify it matches.
# The brand kit (brand/build.py and the rook.icon it writes) is the only source.
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."
MODE="${1:-sync}"
SOURCE=brand/assets/app-icon/rook.icon
TARGET=apple/Rook/AppIcon.icon
case "$MODE" in
  sync|--check) ;;
  *) printf 'Usage: bash scripts/app-icon.sh [--check]\n' >&2; exit 2 ;;
esac

if [[ "$MODE" == --check ]]; then
  if ! diff -r "$SOURCE" "$TARGET" >/dev/null 2>&1; then
    printf '%s does not match %s. Run: bash scripts/app-icon.sh\n' "$TARGET" "$SOURCE" >&2
    exit 1
  fi
  # A second AppIcon would make the asset catalog compiler pick one of them.
  if [[ -e apple/Rook/Assets.xcassets/AppIcon.appiconset ]]; then
    printf 'apple/Rook/Assets.xcassets/AppIcon.appiconset duplicates %s; remove it\n' "$TARGET" >&2
    exit 1
  fi
else
  rm -rf "$TARGET"
  cp -R "$SOURCE" "$TARGET"
fi
