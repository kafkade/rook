# Quickstart: validating spec 008

**Spec**: [spec.md](spec.md) | **Plan**: [plan.md](plan.md) | **Contract**: [contracts/ffi.md](contracts/ffi.md)

How to prove the change works end to end. Use synthetic data only.

## Prerequisites

- Apple Silicon Mac with the pinned Xcode (`scripts/tool-versions.json`) and Rust 1.100.1.
- Network access once, so Cargo can fetch kafkade-core `v0.2.0` from GitHub.
- A dedicated iPhone simulator if another project is running UI tests (`docs/ci.md`).

## 1. Rust: the shared code, the mapping and the plaintext checks

```bash
bash scripts/check-rust.sh
cargo +1.91 check --workspace --all-targets --all-features --locked
cargo deny check
```

Expected: formatting, Clippy and every test pass on macOS (CommonCrypto) and, in CI, on Linux
(test-only OpenSSL). Among them, the `rook-db` tests named in the plan's verification table:
one per reachable vault-format row (L3 to L16, see [data-model.md](data-model.md#refusals)), the
runner refusals for an earlier, newer or foreign library, key-check repair, and the scan that
finds no workout text in the database, journal or key check. `cargo deny` accepts the Git source
from its tag and the new crates' licenses.

## 2. Bindings and the app

```bash
SIMULATOR_UDID=<dedicated-iPhone-UUID> bash scripts/check-apple.sh
```

Expected: bindings regenerate, `RookKit`'s host tests pass through `RookEngine.create` and
`RookEngine.open`, the Release app builds, its binary scan finds no OpenSSL, and the native tests
pass, including every `testInterruptedRestore…` case.

To run only the restore interruptions:

```bash
xcodebuild -project apple/Rook.xcodeproj -scheme Rook \
  -destination "platform=iOS Simulator,id=<dedicated-iPhone-UUID>" \
  -only-testing:RookUITests/RookUITests test -quiet
```

## 3. By hand on the simulator

1. Install a fresh build (`bash scripts/run-fixture.sh` or Xcode), launch, add a routine, start
   and finish a workout, start another and leave it running. Force-quit and relaunch: everything is
   there, including the rest timer.
2. In the simulator's data container, `Library/Application Support/Rook/` holds `rook.sqlite` and
   `rook.sqlite.kchk`, and no other library files.
3. Make an encrypted backup, restore it, and confirm: a new `stores/<uuid>/` folder with its own
   database and key check, a new Keychain account for it, and the old library and key removed after
   verification.
4. Install a build from before this change, create a library, then install this build over it:
   rook shows the "earlier test build" message, the old files are unchanged (compare checksums),
   and restoring a backup made by the old build works.

## 4. Launch time (SC-004)

Run the first UI test five times before and after the change on the same simulator and compare the
median "Launch" activity time in the result bundles. Expected: within 10%.

## 5. Report

Fill `pilot-report.md` with each special case found, or "none", and give it to the maintainer for
kafkade/kafkade-core#25.
