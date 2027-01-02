# Local and PR validation

The public repository, main-push workflow, and documentation/code PR paths are
verified. PR/default-branch protection and the SHA-pinned Actions allowlist are
active. `CI Pass` is required on `main`, with strict up-to-date checks.
The failed-prerequisite/recovery proof and infrastructure PR merge are also
verified. A final scoped OpenTofu plan reports no resource changes.

## Verified bootstrap evidence

The [initial CI run](https://github.com/kafkade/rook/actions/runs/38073209917)
at commit `0c6edbe` passed all seven jobs on 2026-10-10, including `CI Pass`.
The Apple job used ARM `macos-26`, Xcode 26.6 (17F113), and the configured
iPhone 17 Pro / iOS 26.5 simulator. It regenerated bindings and the Xcode
project, passed the Rust-backed Swift transport test, compiled the unsigned
device target, and passed all five native UI tests without skips.

This proves the main-push path on that runner, not every PR path or future
runner image. Local source-only regeneration also passed on Xcode 27.
Neither result establishes physical-device, VoiceOver, or independent security
verification.

The initial hosted Swift transport link reported a deployment-target mismatch:
bundled native host objects targeted macOS 26.5 while the Swift package declared
macOS 14. `build-apple.sh` now explicitly exports
`MACOSX_DEPLOYMENT_TARGET=14.0` for the host Rust and bundled SQLCipher
builds. It keeps the separate iPhone target at iOS 17.0.

`check-apple.sh` inspects every reported deployment record in the staged host
archive and the binding-generation dylib before linking the Swift test. Missing
or invalid metadata, non-macOS platforms, or any minimum above macOS 14 fail the
check instead of being accepted as a linker warning. This verifies compiled
deployment metadata, not execution on macOS 14 hardware or the iOS 17 runtime.

On macOS 27 hosts, release proc-macro dylibs built by Rust 1.96.0 with that
floor failed to load (`mis-aligned LINKEDIT string pool`, then `E0463`). The
cause is [rust-lang/rust#157750](https://github.com/rust-lang/rust/issues/157750):
Cargo's default `-C strip=debuginfo` leaves `LC_SYMTAB.stroff` 4-byte aligned
whenever chained fixups are enabled (macOS 12 or later), and macOS 27's dyld
rejects it. Unsetting the variable only avoided it by defaulting to macOS 11.
LLVM fixed the stripper in
[llvm/llvm-project#203680](https://github.com/llvm/llvm-project/pull/203680),
shipped in Rust 1.98.0 by
[rust-lang/rust#158410](https://github.com/rust-lang/rust/pull/158410). The pinned
toolchain moved to 1.100.1 (approved 2026-12-05) to pick up the fix; the
deployment floor and its metadata check are unchanged.

[Documentation PR #1](https://github.com/kafkade/rook/pull/1) passed with
`code=false`, successful hygiene, four intentional code-job skips, and a
successful aggregate. It was squash-merged as `d7bb1ac`.

[Code PR #2](https://github.com/kafkade/rook/pull/2) passed
[run 38108441675](https://github.com/kafkade/rook/actions/runs/38108441675)
with `code=true` and all seven jobs successful, then squash-merged as `17b6768`.
Xcode 26.6 verified 1,787 host archive deployment records and the generation
dylib at macOS 14 or earlier, with no newer-target linker warning. The Swift
transport test, unsigned device build, and five native UI tests passed.

[Enforcement PR #3](https://github.com/kafkade/rook/pull/3) proved failure and
recovery on the same `573b0d6` commit. Its deliberately invalid title caused
[run 38152143962](https://github.com/kafkade/rook/actions/runs/38152143962)
to fail Repository hygiene and `CI Pass`; GitHub reported the PR as `BLOCKED`.
Correcting only the title triggered
[run 38152230683](https://github.com/kafkade/rook/actions/runs/38152230683),
which passed and restored `CLEAN` merge readiness. No bypass or failing merge
was attempted. This documentation records that evidence before the final
source-PR merge.

## Local interrupted-restore implementation evidence

On 2026-10-11, `bash scripts/check-rust.sh` passed formatting, Clippy, and
15 Rust tests, including exact backup-size boundaries, schema migration,
receipts, and controlled transaction-worker termination. Repository checks
passed 24 policy tests, workflow/shell/Markdown lint, and dependency policy.

`SIMULATOR_UDID=340A249F-1F1D-4E77-AFB9-E49632BDB5F1 bash scripts/check-apple.sh`
passed on Xcode 27 / iPhone 17 Pro / iOS 26.5. It regenerated bindings/project,
verified host deployment metadata, passed the Rust-backed Swift transport test,
compiled the unsigned iPhone target, and passed all 20 native tests without
skips. The required test-identity check also passed. The local result bundle is
`target/ci-results/656e76a8-c22d-44de-a853-17b5844ba5f1.xcresult`; it is ignored,
synthetic-only evidence, not a published hosted run.

On 2026-12-03 the first hosted run of that suite (PR #10) exceeded the
120-second per-test allowance: one UI test looped over all eight interrupted
restore boundaries, two cold launches each. Every boundary is now a separate
UI test with its own required identity; the allowance is unchanged. The same
command passed locally with all 27 native tests and no skips; each boundary
test took about 10 seconds.

An additional unsigned Release compilation passed with:

```sh
xcodebuild -project apple/Rook.xcodeproj -scheme Rook -configuration Release \
  -destination 'generic/platform=iOS' -derivedDataPath target/ci-release-device \
  build CODE_SIGNING_ALLOWED=NO -quiet
```

The compiled Release binary did not contain `ROOK_RESTORE_TEST` or
`RookRecoveryTestBoundary` controls. The keyboard-edit invalid-frame runtime
warning remains. Physical-device locking/file protection, VoiceOver, arbitrary
power loss, and independent security assessment remain unverified. These
changes are uncommitted and have not run through hosted Xcode 26.6 CI.

## Toolchain

| Tool | Source of truth |
| --- | --- |
| Rust development/CI | `rust-toolchain.toml`: 1.100.1, minimal profile, formatting/Clippy |
| Rust minimum | `Cargo.toml`: 1.91; full workspace/all-target/all-feature check includes bindgen |
| Xcode CI baseline | `scripts/tool-versions.json`: 26.6, on ARM `macos-26` |
| Simulator CI baseline | iPhone 17 Pro, iOS 26.5; fail if absent or ambiguous |
| XcodeGen | Checksum-pinned 2.45.4 archive, including setting presets |
| Actionlint / ShellCheck | Checksum-pinned releases in `scripts/tool-versions.json` |
| Dependency checker | cargo-deny 0.19.9; `deny.toml` policy |
| Markdown lint | `package.json` and `package-lock.json`; Node 22.17+ |

Python 3.12+ is needed for repository tooling. Full Xcode and Apple Silicon
are required for Apple builds. Use per-command `DEVELOPER_DIR` to select
Xcode; never silently change global `xcode-select` configuration.

The 1.88 declaration was incompatible with the existing lockfile: UUID needed
1.89 and UniFFI's tooling needed 1.91. Raising the declared minimum to 1.91 was
explicitly approved and verified, without dependency downgrades.

## Commands

```sh
python3 scripts/install-tools.py actionlint shellcheck xcodegen
npm ci --ignore-scripts
cargo install cargo-deny --version 0.19.9 --locked
bash scripts/check-repository.sh
bash scripts/check-rust.sh
cargo deny check
SIMULATOR_UDID=<available-iPhone-UUID> bash scripts/check-apple.sh
```

The installer checks publisher SHA-256 digests before extraction and installs
under `target/ci-tools`; it does not install globally. To build outside the
check wrapper using its XcodeGen:

```sh
export PATH="$PWD/target/ci-tools/bin:$PATH"
bash scripts/build-apple.sh simulator
```

`check-apple.sh` copies the brand app icon, regenerates bindings/project, runs the host Swift
transport test, compiles the unsigned iPhone (Release) and macOS (`RookMac`) targets, and runs the entire native
UI and app-hosted recovery suite. It fails if the Release iPhone binary contains
the debug-only `ROOK_TEST`, `ROOK_FIXTURE`, or `ROOK_RESTORE_TEST` controls or
the `RookRecoveryTestBoundary` notification. It checks both a no-skips result summary and
the exact required workout/recovery test identities, so additional old UI
tests cannot conceal a missing recovery target. It also checks the host archive/dylib deployment metadata against
RookKit's macOS 14 floor. It selects exactly one available simulator before doing the work.
`SIMULATOR_NAME` and `SIMULATOR_RUNTIME` may select an exact local pair, or
`SIMULATOR_UDID` may select an already available iPhone on another runtime.
CI still asserts its pinned Xcode version.

Two more checks never decide on a pull request. CI runs the first nightly and by hand (see
"Accessibility audits"); the second is local only:

```sh
bash scripts/check-accessibility.sh               # accessibility audit
bash scripts/run-fixture.sh history-correction    # manual checks on a fixture
```

`check-accessibility.sh` runs the `RookAccessibility` scheme, a separate UI test
target modeled on toku's audit. It runs Xcode's accessibility audit
(`performAccessibilityAudit`: descriptions, contrast, hit regions, clipping,
Dynamic Type, traits) on the History, workout detail, history editor, and
delete/discard confirmation screens, at the default and the largest
accessibility text size. It measures contrast from each element's own pixels.
System-drawn issues are allowed one at a time in `isSystemIssue`, each with its
reason, and listed in the result bundle. `run-fixture.sh` launches a Debug build
in the Simulator with a `ROOK_FIXTURE` store for manual criteria such as a
spec's timing. Both honor `SIMULATOR_UDID`.

UI tests reach past the system's own screens with Debug-only hooks (#184), so fewer checks
wait for a device:

- `ROOK_TEST_SAVE=save|fail|cancel`, or a sequence such as `cancel,fail,save` used one per
  save: "Encrypt and save" and the unencrypted export skip the file exporter or share sheet
  and complete as that outcome, through the app's own completion code
  (`apple/Rook/TestSaves.swift`).
- `ROOK_TEST_FILES=1` (implied by `ROOK_TEST_SAVE`): a 1 pt `test-files` element reports how
  many files were saved, their size, whether the last is an age backup, and how many
  temporary export files remain; `test-files-text` holds the last unencrypted file.
- `ROOK_TEST_REMINDER_AFTER=<seconds>`: the first backup reminder comes that soon, so a test
  sees the system deliver it and taps its banner in SpringBoard. The permission prompt is
  answered with Allow when it appears; it appears only once per simulator, and a simulator
  that once denied rook must be allowed again in Settings.
- `-AppleLocale <id>` (a system launch argument): the region, for checking that exports don't
  follow it.

Still by hand on a device: the app-switcher snapshot, airplane mode, opening a CSV in Numbers,
VoiceOver, Lock Screen delivery, and timing on the long-history fixture (it needs a generated
backup, and `check-apple.sh` allows no skipped tests).

The Rook scheme now includes `RookRecoveryTests` as well as `RookUITests`.
Recovery fixtures and DEBUG-only pause controls require an isolated test UUID;
production builds do not honor those controls. UI tests terminate/relaunch at
metadata, candidate, key, selector, reopen, and transactional commit boundaries.
Injected notification adapters cover ordering/failure without claiming OS
delivery or hardware-lock proof.

Use `xcrun simctl list devices available` to find local identifiers. Each
simulator has its own apps/data. Build-only success does not install rook on
every booted simulator; Xcode Run or explicit `simctl install`/`launch` is needed.

Checks use fresh CI-specific build directories after moving the project, not
the prototype's old DerivedData. XCTest results have unique names under
`target/ci-results`. The CI upload includes only synthetic UI-test bundles,
not application containers, backups, keys, or signing files, and expires after
seven days.

Verbose diagnostic collection is disabled because it stalled local Xcode
report finalization; ordinary results and screenshot attachments remain.
The known keyboard-edit invalid-frame warning is not fixed or suppressed by
this CI work. UI tests use isolated UUID-scoped stores. Compilation/test passes
do not establish hardware, VoiceOver, or independently audited security.

### Differences between local and hosted runs

A local pass on a newer Xcode does not guarantee one on CI's pinned Xcode 26.6:

- **Type-check time.** Xcode 26.6 rejected a large SwiftUI view builder ("unable
  to type-check this expression in reasonable time", PR #117) that Xcode 27
  compiled quickly. Before pushing SwiftUI changes, build with
  `OTHER_SWIFT_FLAGS='$(inherited) -Xfrontend -warn-long-expression-type-checking=150'`
  and split any view builder it reports into smaller functions.
- **Per-test allowance.** Hosted runners are slower, and every failed XCTest wait
  triggers debug capture, which cost about 13 seconds on CI. A UI test that took
  112 seconds on one run exceeded the 120-second allowance on the next (PR #118).
  Wait for any of several expected states with one predicate rather than
  looping over failing waits; keep setup off the path under test. Don't raise
  the allowance.
- **Seeded fixtures.** A UI test that only needs data present launches with
  `ROOK_FIXTURE=<name>` beside its `ROOK_TEST_ID`. A new isolated store is then
  seeded through the Rust engine before the UI appears; the synthetic fixtures
  are in `apple/Rook/TestFixtures.swift` and are compiled into Debug only. Tests
  that cover a setup flow (creating routines or exercises) keep using the UI.
  UI tests wait with `appears(within:)` and `disappears(within:)`, which poll
  every 0.2 seconds; `waitForExistence` first checks after a full second even
  when the element is already present.
- **Typing and screenshots are slow on hosted runners.** In PR #129's first run,
  `testCompletedWorkoutIsCorrectedFromHistory` took 63 s on CI (19 s locally):
  replacing a value by deleting 10 characters and typing 3 cost about 5.5 s
  each time, and a screenshot attachment about 5 s. Type the fewest keys that
  make the change (one delete turns 1000 into 100), and keep capture-only
  screenshots in the `testCapture*` tests. With the suite at about 18 minutes,
  the Apple job ran 32–42 minutes on unchanged code; that run reached the job's
  45-minute limit with every test passing.
- **Animations off for long flows (#122).** Tests launched with
  `ROOK_TEST_ANIMATIONS=off` (Debug only, with `ROOK_TEST_ID`) disable UIKit
  animations, so each wait for idle after a menu or sheet stays short. With it,
  `testMergingFromAnOpenRoutineEditorKeepsItsEntryLinked` went from about 39 s
  to 13 s locally and `testSetKindEffortAndNotesAreRecordedWhileLogging` from
  29 s to 13 s. On hosted CI ([run 48597811529](https://github.com/kafkade/rook/actions/runs/48597811529),
  Xcode 26.6) they took 50 s (was 92.7 s) and 36 s (was 60.8 s); the new
  `testExerciseCreatedFromTheEditorPickerStaysLinked` took 25 s,
  `testRestAdjustsAndPausingStopsTheWorkoutClock` 33 s, and
  `testCaptureRestTimerPauseAndLockScreen` 55 s. The merge test was split:
  picker creation is now
  `testExerciseCreatedFromTheEditorPickerStaysLinked`, and the merge test seeds
  both exercises (`editor-merge`, names sorting first so pickers need no
  search). Tests that set this must tap a text
  view before typing, since focus no longer arrives during an animation.
- **Relaunches cost about 9 s each (#126).** Every `launch()` spends about 6 s
  in XCTest's "Setting up automation session" before the app starts. Relaunch
  only when the test needs it (persistence across termination, a new
  appearance or text size), and combine variants in one launch, such as dark
  with large text. With animations off, fewer relaunches, and fewer keystrokes,
  the four tests at 60–66 s on hosted run
  [49177035021](https://github.com/kafkade/rook/actions/runs/49177035021) went
  from 42 s to 25 s (`testCaptureEmptyStartedWorkoutLightDarkAndLargeText`),
  38 s to 27 s (`testCaptureRestTimerPauseAndLockScreen`), 29 s to 21 s
  (`testCustomExercisesAreCreatedMergedAndArchivedWithHistoryKept`), and 43 s
  to 35 s (`testEmptyWorkoutIsBuiltLiveSurvivesRelaunchAndSavesAsARoutine`)
  locally on Xcode 27. On hosted PR #134 run
  [49395715207](https://github.com/kafkade/rook/actions/runs/49395715207) they
  took 64.6 s, 32.5 s, 24.3 s, and 61.5 s. Screenshots there cost 0.2–0.5 s
  each (2.3 s for the Dynamic Island screen), so the review screenshots stay.
- **The first UI test pays for the simulator's first boot (#126).**
  `check-apple.sh` boots a never-used simulator, which is still migrating data
  when tests start, and XCTest runs tests alphabetically. In run 49395715207
  the first test, `testCaptureEmptyStartedWorkoutLightDarkAndLargeText`, spent
  26.2 s on its first launch (later launches took 4–12 s) and 16.4 s on its
  first menu tap (1.4 s elsewhere); on a never-used local simulator its first
  tap failed after a 60 s accessibility timeout. `RookUITests.setUp()` (the
  class method) now launches an empty isolated store once per run, taps
  History, and terminates, so suite setup absorbs that cost instead of the
  first test's allowance. On a never-used local simulator the test then passed
  in 27.4 s.
  One launch wasn't always enough. On pull requests the first UI test is
  `testCompletedWorkoutIsCorrectedFromHistory`, one of the longest. In run
  [51910291289](https://github.com/kafkade/rook/actions/runs/51910291289) the
  warm-up launch took 31 s, the test's own launch then stalled for 60 s, and the
  test met every assertion in 122.955 s, over its 120 s allowance (it passed in
  51–87 s on the three runs before). The warm-up now repeats, up to four times,
  until a round takes under 15 s (about 4 s locally), and prints each time as
  `Simulator warm-up`.
- **Picker rows without search (#126).**
  `testEmptyWorkoutIsBuiltLiveSurvivesRelaunchAndSavesAsARoutine` picks the
  library's first two rows instead of searching, which
  `testLibraryPickerSearchesAliasesAndLinksAnExercise` covers; its two searched
  picks took 16.7 s hosted. Locally it went from 33–35 s to 30 s, and the
  capture test from 25 s to 23 s in a full run. Hosted, it took 34 s on run
  [51734626896](https://github.com/kafkade/rook/actions/runs/51734626896).
- **Lock Screen capture is opt-in.** `testCaptureRestTimerPauseAndLockScreen`
  captures the Dynamic Island; it locks the simulator for a Lock Screen capture
  only with `TEST_RUNNER_ROOK_CAPTURE_LOCK_SCREEN=1`, because the simulator
  stays locked and later tests then cannot open protected storage. Reboot the
  simulator after such a run.
- **Shared simulator.** Other projects' UI tests on the same simulator cause
  unrelated failures; pass a dedicated simulator with `SIMULATOR_UDID`.
- **A crashed simulator shell.** If a run stops before any test with "Simulator
  device failed to launch com.kafkade.rook" and "The system shell (SpringBoard)
  probably crashed", the simulator, not the change, failed. Restart it with
  `xcrun simctl shutdown <udid>` and `xcrun simctl boot <udid>`, then rerun
  (seen 2026-12-29 on the dedicated simulator; the rerun passed).

## Required check and skips

`CI Pass` is the active required context on `main`.
Its prerequisites are Classify changes, Repository hygiene, Rust validation,
Minimum Rust validation, Dependency policy, and Apple validation.

Every PR runs classification and hygiene. Classification maps each changed
path to the code job groups it can affect, and runs the union:

| Changed paths | Rust + Minimum Rust | Dependency policy | Apple |
| --- | --- | --- | --- |
| Markdown documentation (root, `docs/`, `brand/`, PR template, `.impeccable/surfaces/`), issue forms, Spec Kit (`specs/`, `.specify/`, `.claude/`), and hygiene-only files (Markdown lint tooling, `.gitignore`, `LICENSE`, `CODEOWNERS`, Dependabot config, `scripts/check-repository.sh`) | — | — | — |
| Crate integration tests and benches (`crates/*/tests/`, `crates/*/benches/`), `scripts/check-rust.sh` | Run | — | — |
| Other crate files (sources, embedded data, `uniffi.toml`) | Run | — | Run |
| `deny.toml` | — | Run | — |
| `apple/`, non-Markdown `brand/` files, Apple build scripts | — | — | Run |
| Cargo manifests and lockfile, `rust-toolchain.toml`, workflows, other `scripts/` files, and any unrecognized path | Run | Run | Run |

Crate sources run Apple validation because the app links the Rust FFI library
and its generated bindings; the app icon is copied from `brand/`.
Renames are examined as old and new paths so renaming source to Markdown
cannot hide its removal. Nightly and manual CI runs run everything. Main pushes run
everything except Apple validation, which takes half an hour: strict up-to-date checks mean
that a merge leaves `main` with exactly the files its pull request tested. If that rule is ever
dropped, run Apple validation on pushes again (`classify` in `scripts/ci-policy.py`).
Weekly dependency monitoring still checks advisories when no manifest changes.

The aggregate always evaluates all prerequisites. Classification and hygiene
must succeed; each code job must succeed when its group is required and must
be intentionally skipped otherwise. Missing outputs, failed classification,
unexpected skips or runs, failures, and cancellations cannot produce a green
gate. Unit tests exercise these cases without pretending to run GitHub
orchestration. The required context is still `CI Pass`, so the `github-infra`
ruleset needs no change.

PR title validation supports the types in `CONTRIBUTING.md`; `edited` events
rerun it. Titles and event values are passed through environment variables,
never interpolated into shell source.

## Which UI tests run

UI tests take about 16 of Apple validation's 33 minutes, so a pull request runs only some of them.
Builds, the Swift transport test, and the recovery suite (`RookRecoveryTests`) always run.

| When | UI tests |
| --- | --- |
| Pull request with Apple changes | The key journeys, and every UI test it adds or edits |
| … that changes storage (`crates/rook-db/src/`, `Cargo.lock`, `Storage.swift`, `RecoveryStorage.swift`) | Those, and every interrupted-restore test |
| … that changes what UI tests share (a helper, `setUp`, or anything outside a test in `apple/RookUITests`), or has the label `full-ui` | All |
| Merge to `main` | None; Apple validation doesn't run |
| Every night, if `main` changed | All |
| By hand | All |

`scripts/ci-policy.py` makes the choice and checks that exactly those tests passed: `KEY_JOURNEYS`,
`STORAGE_PATHS`, and `REQUIRED_NATIVE_TESTS`, the full list. `Classify changes` prints it as
`native-tests`. Locally, `check-apple.sh` runs everything unless `NATIVE_TESTS` names tests.

To run everything on a pull request, for example for a change to navigation or to views many
screens share, add the label and choose *Re-run all jobs* (rerunning only the failed jobs keeps
the earlier choice), or start a run by hand:

```sh
gh pr edit <number> --add-label full-ui
gh workflow run ci.yml --ref <branch>
```

Before a release, the full suite must have passed on that exact commit, in a `schedule` or
`workflow_dispatch` run:

```sh
gh run list --workflow ci.yml --commit <sha> --status success
```

A nightly run that fails opens an issue named *Nightly CI failed on main*, adds a comment for each
night that still fails, and closes it when a run passes. The cause is one of the changes merged
since the last nightly run that passed. The nightly run always uses GitHub's runners. When GitHub
has no Mac free, a job is cancelled after about 15 minutes; `ci-retry.yml` reruns such jobs, up to
twice, on pull requests as well. It never reruns a real failure and isn't a required check.

## Accessibility audits

`check-accessibility.sh` runs after Apple validation's other tests on nightly and manual runs, and
on pull requests labelled `full-ui`. Apple's audit is worth having, but its verdicts vary from run
to run with no code change, so it never decides whether a pull request can merge: `CI Pass` doesn't
need it, and editing the audits doesn't run them.

`scripts/run-audits.py` runs the audits that fail once more and counts only the findings both
attempts report. The others show as warnings on the run. *Accessibility audits* then fails, which
marks the run (a release commit needs one without findings), and at night opens its own issue,
*Nightly accessibility audit failed on main*, which lists each screen and element and closes when
the audits pass. *Nightly CI failed on main* never mentions them.

When a finding is real, fix it and pin the fix with an exact check in `apple/RookUITests`: those
give the same answer every time, and run on pull requests that edit them. When a system control
causes it, allow that one report in `isSystemIssue`, with the reason.

## Trust and dependency maintenance

PRs use `pull_request`, read-only token permissions, SHA-pinned actions, and
checkout without persistent credentials. No privileged PR checkout,
production certificate, signing secret, or release workflow is included.
Three jobs can write. Two check out no code: *Nightly report* opens and
closes its issue (nightly runs only), and `ci-retry.yml`, which always runs from
`main`, reruns jobs that never got a runner. *Accessibility audits* checks out
the commit for `report-audits.sh` and may write issues only, which it does on
nightly runs of `main`. It also runs on pull requests labelled `full-ui`; a
fork's gets a read-only token.

The only exception to hosted runners is an opt-in fallback for when GitHub's
macOS runners are short of capacity ([CI on a self-hosted Mac](ci-self-hosted-mac.md)).
It is off unless the repository variable `MACOS_RUNNER` is set, moves only
Apple validation, and never runs a fork's pull request: `Classify changes`
sends only manual runs and pull requests from this repository's own
branches to the maintainer's Mac. That Mac neither restores
nor saves the Rust build cache below.

Apple validation is the only job with a cache: Rust build outputs, added for
its time budget (#130) under these rules:

- **Only `main` writes.** The save step runs in the nightly run of `main` after
  the whole job succeeds. Pull requests and manual dispatches restore and never
  save, so PR code cannot place artifacts that a later `main` run uses. After a
  change to the key, builds are uncached until the next nightly run.
- **Exact key, no fallback.** The key hashes `Cargo.lock`, the root
  `Cargo.toml` (release profile), `rust-toolchain.toml`,
  `scripts/build-apple.sh` (deployment targets and build flags), and the Xcode
  pin from `scripts/tool-versions.json`. There are no `restore-keys`, so a
  change to any of these is a full, uncached build.
- **Dependencies only are reused.** Checkout makes sources newer than cached
  artifacts, so Cargo rebuilds `rook-core`, `rook-db` and `rook-ffi` from the
  commit's source every run, and the Release binary scans check freshly
  linked outputs.
- **Never cached:** Xcode DerivedData, simulators, keychains, `.xcresult`
  bundles, generated bindings, `target/apple-ffi`, `target/ci-*`, incremental
  build state, and test data.
- **Pinned and allowlisted.** `actions/cache/restore` and `actions/cache/save`
  are SHA-pinned like every other action and allowlisted in `github-infra`.
- A cache miss or restore failure is not an error; the job builds from
  scratch. Other jobs stay uncached until timing evidence justifies a cache
  under the same rules.

Measured Apple job times (#130, target under 30 minutes). Both cold runs missed
the cache: PR #134 run
[49395715207](https://github.com/kafkade/rook/actions/runs/49395715207) took
37m26s, and the main run after its merge,
[49403400324](https://github.com/kafkade/rook/actions/runs/49403400324), took
39m53s and saved the cache (31 s). PR #141 run
[51734626896](https://github.com/kafkade/rook/actions/runs/51734626896) hit
the cache and ran only its selected tests (eight UI tests and the recovery
suite, 25 in all): 15m22s. The first nightly run,
[51823225289](https://github.com/kafkade/rook/actions/runs/51823225289), hit
the cache and ran all 49 tests: 32m35s. The `check-apple.sh` phases:

| Phase | PR (cold) | main (cold) | PR (warm, selected tests) | main (warm, nightly) |
| --- | --- | --- | --- | --- |
| Host Rust build (includes target install, crate index) | 2m45s | 3m06s | 0m23s | 0m29s |
| UniFFI bindgen and simulator Rust build | 4m59s | 5m54s | 0m19s | 0m38s |
| Device Rust build | 2m09s | 2m06s | 0m11s | 0m17s |
| Swift transport test | 0m50s | 0m46s | 0m37s | 0m46s |
| Release iPhone and Mac builds | 2m34s | 2m41s | 1m33s | 2m08s |
| Simulator boot (first-boot data migration) | 1m50s | 1m49s | 1m24s | 1m49s |
| UI test build and run (test execution) | 20m57s (15.9 min) | 22m01s (17.1 min) | 10m00s (7.3 min) | 25m04s (18.3 min) |
| Whole job | 37m26s | 39m53s | 15m22s | 32m35s |

Rust work is about 10–11 minutes of a cold job and under two minutes of a warm
one: the workspace crates always rebuild, and their dependencies come from the
cache. Most of a full warm run is UI tests; the slowest took 54 s. The nightly
run saved no cache, because its key already had one, so saving at night is
still untested. It started 6.5 hours after its scheduled time, which GitHub
doesn't guarantee.

Weekly dependency monitoring checks advisories, licenses, sources, and bans
even when no code changes occur. It reports failures in Actions without
publishing vulnerability details automatically into public issues.
Dependabot prepares Cargo, Actions, and documentation-tool update PRs.
Other tool-version updates must change their pin/checksum and pass validation.

`cargo deny` covers Rust packages, not npm tooling or all code vulnerability
classes. Source-level security scanning and binary distribution notices require
separate implementation/review; no unsupported badge or assurance is implied.

## Bootstrap protection

The private `github-infra` project holds `repos/rook`. It manages the public
repository, `main`, squash/PR protection, labels, dependency alerts, and
SHA-pinned allowed Actions. After the main and both PR paths passed, the
maintainer reviewed and applied a saved plan containing exactly one in-place
ruleset update for `required_status_checks = ["CI Pass"]`.
The active ruleset and effective `main` branch rules both report the required
context and strict up-to-date policy. No shared-module policy changes were needed.

The negative/recovery check described above proved that a failed title
prerequisite fails the required aggregate and blocks normal merge readiness.
The title-edit event restored success without changing app code or bypassing
the rule. Do not merge while checks fail. This hosted proof covers a failed
prerequisite; cancellation and unexpected-skip cases have unit coverage but
were not independently staged as hosted failures.

Admin bypass is break-glass, not the normal contribution path. The shared
module requires the check name without a producer binding: GitHub Actions is
the verified emitter, but the rule does not attest which workflow produced it.
Do not introduce another job named `CI Pass`. The reviewed infrastructure
definition and proof are merged into the private repository's `main` at
`0279313`. After synchronizing that checkout, the maintainer saved a final
scoped plan; it reports no resource changes. State and saved plans remain
ignored, not published alongside the source.

The selected provider does not expose private vulnerability reporting or
default workflow token permissions. Those are explicit manual bootstrap
settings, not managed resources. The maintainer enabled private vulnerability
reporting, read-only workflow defaults with no PR-approval permission, and
approval for all external fork contributors. These settings were verified
through the GitHub API, along with secret scanning and push protection.
