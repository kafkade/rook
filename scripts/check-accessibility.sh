#!/usr/bin/env bash
# Runs Xcode's accessibility audit on rook's iPhone screens (the RookAccessibility
# scheme) in the iOS Simulator, at the default and largest accessibility text sizes.
# A local check, not part of the required CI tests. Results, screenshots, and allowed
# issues are in the printed result bundle. Set SIMULATOR_UDID to choose a simulator.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
ROOT="$PWD"
export PATH="$ROOT/target/ci-tools/bin:$PATH"
SIMULATOR="$(python3 scripts/simulator.py)"
bash scripts/build-apple.sh simulator
xcrun simctl bootstatus "$SIMULATOR" -b
mkdir -p target/accessibility-results
RESULT="$ROOT/target/accessibility-results/$(date +%Y%m%d-%H%M%S).xcresult"
status=0
xcodebuild -project apple/Rook.xcodeproj -scheme RookAccessibility \
  -destination "platform=iOS Simulator,id=$SIMULATOR" \
  -derivedDataPath target/accessibility -resultBundlePath "$RESULT" \
  -parallel-testing-enabled NO test -quiet || status=$?
printf '\nResult bundle: %s\n' "$RESULT"
exit "$status"
