<!-- markdownlint-disable-next-line MD033 MD041 -->
<h1><picture><source media="(prefers-color-scheme: dark)" srcset="brand/assets/rook-lockup-horizontal-night.svg"><img src="brand/assets/rook-lockup-horizontal-paper.svg" alt="rook by kafkade" width="300"></picture></h1>

A local-first iPhone training journal. Always learning. Always your record.

This is a native, encrypted **prototype** with public AGPL-3.0-only source at
[kafkade/rook](https://github.com/kafkade/rook), not a distributed signed app or
security-audited product. rook is the working name; App Store reservation,
trademark clearance, and production signing remain undecided.

## Your data is yours

Your workouts live only on your device, in a database encrypted with AES-256
([SQLCipher](https://www.zetetic.net/sqlcipher/)) using a key held in your
device's Keychain. rook has no account, no servers, and no analytics, so we
can't see your training and have nothing to sell. Backups are encrypted with a
passphrase only you know, in the open [age](https://age-encryption.org) format,
so you can always take your data with you.

Optional end-to-end encrypted sync is planned, not built
([ADR 0011](docs/adr/0011-sync-and-multi-platform-principles.md)). See
[SECURITY.md](SECURITY.md) for exact guarantees and limits.

## What works

Create routines with manually named exercises, record each exercise's measure
(weight and repetitions in kg or lb, bodyweight reps with added or assisted
load, reps, time, distance, or distance and time), complete sets, manage rest, and finish into history. Valid edits save
without requiring set completion. An unfinished workout can be resumed after
relaunch. Completed history retains the exercise and routine names recorded at
the time, independently of later routine edits. Routines keep the order you
choose, in collapsible folders, arranged in Organize or from each routine's
menu, and Duplicate starts a variation from an existing routine.

Progress lists your exercises. Each has a page with charts, such as estimated
1RM, session volume, longest time, or distance, its records, and the workouts
behind them, across every routine that uses it. Inline workout charts are deferred. The first run is empty:
the optional example creates a routine structure, not fabricated history or
recommended working weights.

Rest starts when you complete a set, using each exercise's rest (changeable
from its menu and remembered), with −15/+15 and Skip; a Live Activity shows
the countdown on the Lock Screen and in the Dynamic Island, naming the
exercise only if you opt in. Workouts can be paused; Duration excludes paused
time.

Settings provides units, rest timer and Lock Screen preferences, optional
local rest notifications,
passphrase-encrypted backup and restore, the date of the last backup, and
optional backup reminders. Interrupted restore is recognized on
relaunch: rook opens the selected usable store or requires deliberate backup
retry, never an automatic blank-store reset. Closed-store recovery retains the
original until the replacement reopens; cleanup warnings are separate from
data success. There is no account, server, analytics, or network prerequisite.

## Architecture

| Location | Responsibility |
| --- | --- |
| `crates/rook-core` | Platform-independent models, validation, units, and workout rules |
| `crates/rook-db` | SQLCipher persistence, migrations, transactions, and age backups |
| `crates/rook-ffi` | Typed, throwing UniFFI APIs |
| `apple/RookKit` | Generated Swift bindings and transport integration test |
| `apple/Rook` | SwiftUI, Charts, Keychain, notifications, and presentation state |
| `apple/RookMac` | Native macOS review and planning app scaffold (ADR 0013); no storage yet |
| `apple/RookUITests` | Isolated native workflow and appearance tests |
| `apple/RookRestActivity` | Rest countdown Live Activity widget extension (no store or Keychain access) |
| `apple/Shared` | Live Activity attributes shared by the app and extension |
| `apple/RookRecoveryTests` | App-hosted generation, Keychain, interruption, epoch, and outcome tests |

A serial Swift actor calls the synchronous Rust engine off the main actor.
SQLite is the source of truth. Stable IDs preserve exercise series across
renames; historical workouts contain snapshots rather than live routine links.
Rest uses a persisted deadline, not continuous background execution.

## Build and run

Requirements: Apple Silicon macOS, full Xcode with command-line tools selected,
Python 3.12+, the pinned Rust 1.100.1 toolchain (minimum 1.91), and XcodeGen 2.45.4.
The app targets portrait iPhones on iOS 17 or later. Local builds/tests have
passed with Xcode 27. The
[initial hosted CI run](https://github.com/kafkade/rook/actions/runs/38073209917)
also passed with stable Xcode 26.6, including the Swift transport test, all five
native UI tests, and unsigned device compilation. See `docs/ci.md` for the
tested runtime, merge policy, and validation boundaries.

Install missing prerequisites using their normal installers/package managers:

```sh
python3 scripts/install-tools.py xcodegen
export PATH="$PWD/target/ci-tools/bin:$PATH"
rustup target add aarch64-apple-ios-sim aarch64-apple-ios
```

From the project root:

```sh
bash scripts/build-apple.sh simulator
open apple/Rook.xcodeproj
```

Choose the **Rook** scheme and an iPhone simulator, then Run. No signing team
is required for simulator use. The build script copies the app icon from
`brand/assets/app-icon/rook.icon` and generates typed bindings, static Rust archives,
and the Xcode project from `apple/project.yml`.
Do not edit generated bindings or the generated Xcode project.

For an unsigned device compilation:

```sh
bash scripts/build-apple.sh device
xcodebuild -project apple/Rook.xcodeproj -scheme Rook \
  -destination 'generic/platform=iOS' \
  -derivedDataPath target/device-build build CODE_SIGNING_ALLOWED=NO
```

Running on a real iPhone requires selecting your own signing team in Xcode.
Follow [docs/device-readiness.md](docs/device-readiness.md) for physical-device
testing and the path to everyday use.
The permanent bundle identifier is `com.kafkade.rook`
([ADR 0012](docs/adr/0012-permanent-bundle-identifier.md)); only the Kafkade
team signs it. Personal Team builds generate the project with
`ROOK_BUNDLE_ID=dev.rook.prototype bash scripts/build-apple.sh device`.
App-container and Keychain access are tied to the application's identity:
changing the identifier, signing team, or Keychain service strands local data
and requires restoring an encrypted backup.

## Local checks

```sh
bash scripts/check-rust.sh
cargo deny check
SIMULATOR_UDID=<available-iPhone-UUID> bash scripts/check-apple.sh
```

Find the UUID with `xcrun simctl list devices available`. Install the pinned
XcodeGen as shown above. See [docs/ci.md](docs/ci.md) for dependency-checker
installation, repository checks, the complete toolchain, and job/skip policy.
Native UI tests use DEBUG-only UUID-scoped database directories and Keychain
accounts; their synthetic records never populate the normal app store.
Apple static archives are staged separately from the host dylib used for
binding generation so the native linker cannot select the wrong library.
Verbose test diagnostics are disabled in the wrapper because Xcode 27 stalled
finalizing a report on the iOS 18.2 simulator; ordinary test results and
screenshot attachments are still produced. The current suite passes, but the
keyboard-edit test reports a SwiftUI invalid-frame runtime warning. Its cause
has not been established; do not treat the run as warning-free.

## Privacy and recovery

The local database is SQLCipher-encrypted using a random 32-byte device key.
The key is stored in Keychain with
`kSecAttrAccessibleWhenUnlockedThisDeviceOnly`. The database directory uses
complete file protection and is excluded from ordinary iCloud Backup.
rook covers private UI when inactive and closes its database in the background.

**Create an encrypted backup before relying on the app for irreplaceable
records.** Losing the device key without a portable backup loses access to
the records. rook does not silently create a replacement key or erase a
database that cannot be opened. A backup passphrase is not an account password;
there is no provider-assisted passphrase reset.

See [SECURITY.md](SECURITY.md) for the format, limits, threat model, and restore
semantics. Protection at rest is not a guarantee against a compromised,
unlocked device, screenshots taken by the user, or plaintext present in app
memory. This implementation has not received an independent security audit.

## Incremental scope

Apple Watch, HealthKit, run/race tracking, sync,
and web are not implemented yet; [docs/roadmap.md](docs/roadmap.md) orders
them. Reuse the core for those features; do not assume Apple's storage or UI
adapters will run in a browser.

[PRODUCT.md](PRODUCT.md) records product truth, [PROJECT-BRIEF.md](PROJECT-BRIEF.md)
preserves decisions, [DESIGN.md](DESIGN.md) records the built native design system,
and [AGENTS.md](AGENTS.md) defines contribution constraints.
Repository settings are managed separately through `github-infra/repos/rook`,
not by the local build. PR/default-branch protection and the SHA-pinned Actions
allowlist are active. Main, documentation-only, and code-affecting workflows
passed; `CI Pass` is now required on `main` with strict up-to-date checks.
The failed-prerequisite/recovery proof is verified, the infrastructure definition
is merged, and a final scoped plan reports no drift. Admin bypass is emergency-only.

## Contributing and license

Read [CONTRIBUTING.md](CONTRIBUTING.md), [docs/architecture.md](docs/architecture.md),
and [docs/dependencies.md](docs/dependencies.md). Issues and ideas are welcome;
outside code isn't accepted until there's a rule for it
([kafkade's licensing decision](https://github.com/kafkade/kafkade-core/blob/main/docs/licensing.md#what-it-costs)).

rook is licensed under [AGPL-3.0-only](LICENSE): anyone who distributes a changed
version must offer its source. The rook name, mark and icon aren't part of the
licence; see the [names policy](TRADEMARKS.md). Source published before the change
on 2026-12-26 stays available under MIT. Dependencies retain their own obligations,
and [THIRD_PARTY.md](THIRD_PARTY.md) lists content that came from elsewhere.

A link to the original project is appreciated when you build on rook, but is
not an extra license condition. No signed app binary is distributed by this
repository setup; binary distribution requires complete third-party notices
and a separate signing/release decision.
