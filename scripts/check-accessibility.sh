#!/usr/bin/env bash
# Runs Xcode's accessibility audit on rook's iPhone screens (the RookAccessibility
# scheme) in the iOS Simulator, at the default and largest accessibility text sizes.
# CI runs it nightly and by hand, never to decide on a pull request (docs/ci.md). A failed
# audit runs again, and only what both attempts report fails. Results, screenshots, and
# allowed issues are in the printed folder. Set SIMULATOR_UDID to choose a simulator.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
ROOT="$PWD"
export PATH="$ROOT/target/ci-tools/bin:$PATH"
SIMULATOR="$(python3 scripts/simulator.py)"
bash scripts/build-apple.sh simulator
xcrun simctl bootstatus "$SIMULATOR" -b
RESULTS="$ROOT/target/accessibility-results/$(date +%Y%m%d-%H%M%S)"
if [[ "${ROOK_CI_SELF_HOSTED:-}" == true ]]; then
  bash scripts/wait-for-xcodebuild.sh
fi
status=0
python3 scripts/run-audits.py --out "$RESULTS" \
  --tests RookAccessibilityUITests/AccessibilityUITests -- \
  xcodebuild -project apple/Rook.xcodeproj -scheme RookAccessibility \
  -destination "platform=iOS Simulator,id=$SIMULATOR" \
  -derivedDataPath target/accessibility -parallel-testing-enabled NO test || status=$?
printf '\nResults: %s\n' "$RESULTS"
exit "$status"
