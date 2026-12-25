#!/usr/bin/env bash
# Builds a Debug rook and launches it in the iOS Simulator with a synthetic
# fixture from apple/Rook/TestFixtures.swift, for manual checks such as a
# spec's timing criteria. The app uses an isolated test store, never your data;
# launching rook normally afterwards opens the regular store.
#
# Usage: bash scripts/run-fixture.sh <fixture>   (for example history-correction)
# Set SIMULATOR_UDID to use a specific simulator, and ROOK_FIXTURE_FILE for a
# fixture that reads a file (long-history).
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
FIXTURE="${1:?Usage: bash scripts/run-fixture.sh <fixture>}"
export PATH="$PWD/target/ci-tools/bin:$PATH"
SIMULATOR="$(python3 scripts/simulator.py)"

bash scripts/build-apple.sh simulator
xcodebuild -project apple/Rook.xcodeproj -scheme Rook -configuration Debug \
  -destination "platform=iOS Simulator,id=$SIMULATOR" -derivedDataPath target/manual build -quiet

xcrun simctl boot "$SIMULATOR" 2>/dev/null || true
xcrun simctl bootstatus "$SIMULATOR" -b
# Open the viewer from the selected Xcode: Xcode 27 replaced Simulator with
# Device Hub, and `open -a Simulator` can find an older Xcode's Simulator,
# which crashes against the newer simulator services.
DEVELOPER="$(xcode-select -p)"
if [[ -d "$DEVELOPER/../Applications/DeviceHub.app" ]]; then
  open "$DEVELOPER/../Applications/DeviceHub.app"
  printf 'Select the simulator %s in Device Hub to see it.\n' "$SIMULATOR"
else
  open "$DEVELOPER/Applications/Simulator.app" --args -CurrentDeviceUDID "$SIMULATOR"
fi
APP=target/manual/Build/Products/Debug-iphonesimulator/Rook.app
BUNDLE="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$APP/Info.plist")"
xcrun simctl install "$SIMULATOR" "$APP"
xcrun simctl terminate "$SIMULATOR" "$BUNDLE" 2>/dev/null || true
SIMCTL_CHILD_ROOK_TEST_ID="$(uuidgen)" SIMCTL_CHILD_ROOK_FIXTURE="$FIXTURE" \
  SIMCTL_CHILD_ROOK_FIXTURE_FILE="${ROOK_FIXTURE_FILE:-}" \
  xcrun simctl launch "$SIMULATOR" "$BUNDLE"
printf '\nrook is launching with the "%s" fixture; a first Debug launch can take 30 seconds.\n' "$FIXTURE"
