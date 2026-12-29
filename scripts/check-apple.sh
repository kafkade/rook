#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
ROOT="$PWD"
export PATH="$ROOT/target/ci-tools/bin:$PATH"
if [[ "${CI:-}" == true ]]; then
  EXPECTED="$(python3 -c 'import json; print(json.load(open("scripts/tool-versions.json"))["xcode"])')"
  if [[ "$(xcodebuild -version | head -1)" != "Xcode $EXPECTED" ]]; then
    if [[ "${ROOK_CI_SELF_HOSTED:-}" == true ]]; then
      # The temporary self-hosted Mac (docs/ci-self-hosted-mac.md) runs its own Xcode.
      printf '::warning::The self-hosted Mac runs %s, not the pinned Xcode %s.\n' \
        "$(xcodebuild -version | head -1)" "$EXPECTED"
    else
      printf 'CI requires Xcode %s; set DEVELOPER_DIR to the pinned installation.\n' "$EXPECTED" >&2
      exit 1
    fi
  fi
fi
SIMULATOR="$(python3 scripts/simulator.py)"
rustup target add aarch64-apple-ios-sim aarch64-apple-ios
bash scripts/build-apple.sh all
xcrun llvm-objdump --macho --private-headers target/apple-ffi/macos/librook_ffi.a \
  | python3 scripts/ci-policy.py host-deployment
xcrun vtool -show-build target/release/librook_ffi.dylib \
  | python3 scripts/ci-policy.py host-deployment
swift test --package-path apple/RookKit \
  --scratch-path "$ROOT/target/ci-swift" \
  -Xlinker -L -Xlinker "$ROOT/target/apple-ffi/macos" --quiet
xcodebuild -project apple/Rook.xcodeproj -scheme Rook -configuration Release \
  -destination 'generic/platform=iOS' -derivedDataPath target/ci-device \
  build CODE_SIGNING_ALLOWED=NO -quiet
# Debug-only test controls (isolated stores, fixtures, restore boundaries) must
# not be compiled into Release.
RELEASE_APP=target/ci-device/Build/Products/Release-iphoneos/Rook.app
EXTENSION="$RELEASE_APP/PlugIns/RookRestActivity.appex"
for RELEASE_BINARY in "$RELEASE_APP/Rook" "$EXTENSION/RookRestActivity"; do
  [[ -s "$RELEASE_BINARY" ]] || { printf 'Missing Release binary %s\n' "$RELEASE_BINARY" >&2; exit 1; }
  if grep -a -q -E 'ROOK_(TEST|FIXTURE|RESTORE_TEST)|RookRecoveryTestBoundary' "$RELEASE_BINARY"; then
    printf 'The Release binary %s contains debug-only test controls.\n' "$RELEASE_BINARY" >&2
    exit 1
  fi
  # kafkade-core's test code is for tests only (spec 009, SC-006).
  if grep -a -q -E 'KafkadeTestSupport|kafkade_testkit' "$RELEASE_BINARY"; then
    printf 'The Release binary %s contains kafkade-core test code.\n' "$RELEASE_BINARY" >&2
    exit 1
  fi
done
# SQLCipher uses Apple's CommonCrypto; no OpenSSL ships in the app (ADR 0017, spec 008).
if grep -a -q -E 'OpenSSL [0-9]+\.[0-9]+|OPENSSL_init|EVP_CIPHER_CTX_new' "$RELEASE_APP/Rook"; then
  printf 'The Release binary %s contains OpenSSL.\n' "$RELEASE_APP/Rook" >&2
  exit 1
fi
# The rest Live Activity (#24) needs the host opt-in and an embedded WidgetKit extension.
[[ "$(/usr/libexec/PlistBuddy -c 'Print :NSSupportsLiveActivities' "$RELEASE_APP/Info.plist")" == true ]] \
  || { printf 'The Release app does not declare NSSupportsLiveActivities.\n' >&2; exit 1; }
[[ "$(/usr/libexec/PlistBuddy -c 'Print :NSExtension:NSExtensionPointIdentifier' "$EXTENSION/Info.plist")" \
  == com.apple.widgetkit-extension ]] \
  || { printf 'The rest Live Activity extension is not a WidgetKit extension.\n' >&2; exit 1; }
xcodebuild -project apple/Rook.xcodeproj -scheme RookMac \
  -destination 'generic/platform=macOS' -derivedDataPath target/ci-mac \
  build CODE_SIGNING_ALLOWED=NO -quiet
xcrun simctl bootstatus "$SIMULATOR" -b
mkdir -p target/ci-results
RESULT="$ROOT/target/ci-results/$(python3 -c 'import uuid; print(uuid.uuid4())').xcresult"
# Everything, unless CI chose UI tests for a pull request (NATIVE_TESTS, docs/ci.md).
ARGUMENTS="$(python3 scripts/ci-policy.py native-arguments)"
SELECTION=()
while IFS= read -r ARGUMENT; do
  [[ -z "$ARGUMENT" ]] || SELECTION+=("$ARGUMENT")
done <<<"$ARGUMENTS"
printf 'Native tests: %s\n' "${NATIVE_TESTS:-full}"
# The job checked this when it started, but building takes minutes, in which another
# project's tests can start.
if [[ "${ROOK_CI_SELF_HOSTED:-}" == true ]]; then
  bash scripts/wait-for-xcodebuild.sh
fi
xcodebuild -project apple/Rook.xcodeproj -scheme Rook \
  -destination "platform=iOS Simulator,id=$SIMULATOR" \
  -derivedDataPath target/ci-apple -resultBundlePath "$RESULT" \
  -collect-test-diagnostics never -parallel-testing-enabled NO \
  -test-timeouts-enabled YES -maximum-test-execution-time-allowance 120 \
  ${SELECTION[@]+"${SELECTION[@]}"} test -quiet
xcrun xcresulttool get test-results summary --path "$RESULT" --compact \
  | python3 scripts/ci-policy.py native-result
xcrun xcresulttool get test-results tests --path "$RESULT" --compact \
  | python3 scripts/ci-policy.py native-tests
