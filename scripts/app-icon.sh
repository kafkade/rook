#!/usr/bin/env bash
# Copy the brand kit's app icons into the asset catalog, or verify they match.
# The brand kit (brand/build.py and its exported PNGs) is the only source.
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."
MODE="${1:-sync}"
SOURCE=brand/assets/app-icon
TARGET=apple/Rook/Assets.xcassets/AppIcon.appiconset
case "$MODE" in
  sync|--check) ;;
  *) printf 'Usage: bash scripts/app-icon.sh [--check]\n' >&2; exit 2 ;;
esac

status=0
for appearance in light dark tinted; do
  src="$SOURCE/rook-appicon-$appearance-1024.png"
  dst="$TARGET/AppIcon-$appearance.png"
  if [[ "$MODE" == --check ]]; then
    if ! cmp -s "$src" "$dst"; then
      printf '%s does not match %s. Run: bash scripts/app-icon.sh\n' "$dst" "$src" >&2
      status=1
    fi
  else
    cp "$src" "$dst"
  fi
done
exit "$status"
