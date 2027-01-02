# Implementation Plan: Adopt kafkade-core v0.4.1: remove obsolete libraries through kafkade-store

**Branch**: `016-kafkade-core-v041` | **Date**: 2027-01-01 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/016-kafkade-core-v041/spec.md`, accepted 2027-01-01 with D1 = A
(follow the shared removal).

## Summary

rook moves every kafkade-core dependency, Rust and Swift, to `v0.4.1` (research R1). Its removal of an obsolete
library after a restore keeps its exclusive `LibraryLease` and hands it to a new `removeLibrary()` call that runs
`kafkade_store::remove` with the folder to go when empty; rook's own listing, file deletion, lease-file `unlink` and
folder `rmdir` go (R2, R3). A folder kept because it holds other names counts as removed, with one cleanup warning
and no retry; a stopped removal throws and is retried at the next launch, as today (R4). Four removal tests change
their expected result as D1 decides, and one covers a half-removed library (R5, R6). See [research.md](research.md).

## Technical Context

**Language/Version**: Rust 2024 (minimum 1.91, pinned 1.100.1); Swift 6, Xcode 26.6 in CI

**Primary Dependencies**: kafkade-core `v0.4.1` (`352eab8`): `kafkade-crypt`, `kafkade-store` (`sqlcipher`),
`kafkade-testkit` (dev only), Swift `KafkadeKit` 0.4.1; UniFFI 0.33

**Storage**: SQLCipher libraries in `Application Support/Rook/stores/<library_id>/rook.sqlite` with
`rook.sqlite.lease`, keys in device-only Keychain items; unchanged

**Testing**: `cargo test` (rook-db, rook-ffi); RookKit host tests; app-hosted `RookRecoveryTests` and UI tests on the
iOS simulator, through `scripts/check-rust.sh` and `scripts/check-apple.sh`

**Target Platform**: iOS 17+; macOS 14+ host tests and the RookMac scaffold; Linux Rust CI

**Project Type**: Mobile app with a Rust core behind UniFFI

**Performance Goals**: None new; a removal is a handful of file deletions

**Constraints**: Never remove the selected or open library; never delete a name that isn't kafkade-store's; messages
without paths, ids or content; no plaintext fallback, reset or new key

**Scale/Scope**: One library per phone, plus up to four obsolete ones during restore recovery

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle (`AGENTS.md`) | How the plan meets it | Result |
| --- | --- | --- |
| Product Constraints | Offline, no account; after a restore the old library's data is gone, as the lifter expects | Pass |
| Architecture Boundaries | Removal stays in Rust beside kafkade-store; Swift keeps which libraries are obsolete, the metadata checks and the Keychain; one narrow method and one record cross UniFFI | Pass |
| Security and Data Boundaries | Removal needs no key and reads nothing; no reset, replacement or new key; keys forgotten only after their library's removal; nothing logged | Pass |
| Implementation and Quality | Typed errors, no panic across the boundary; no schema or archive change; every removal test keeps an exact result | Pass |
| Git Policy | Agents stage and propose commits | Pass |
| CI and Release Policies | Bindings checked from Rust and Swift; `Unreleased` entry, no release; no new UI test (any new app-hosted test registered in `REQUIRED_NATIVE_TESTS`) | Pass |
| Shared code (spec 008's guiding rule) | rook's own removal goes; spec 013's approved departure (rook removing the lease's file, its research R3) ends | Pass |

Re-checked after Phase 1 design: unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/016-kafkade-core-v041/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/interfaces.md
├── checklists/requirements.md
├── pilot-report.md     # during implementation, for the maintainer to post
└── tasks.md            # /speckit-tasks
```

### Source Code (repository root)

```text
Cargo.toml, Cargo.lock                      # v0.4.1 tags
crates/rook-db/src/library.rs               # LibraryLease::remove, LibraryRemoval, the stopped-removal error
crates/rook-db/src/lib.rs                   # re-exports if needed
crates/rook-db/tests/workout_store.rs       # removal of a closed library, half-removed, a folder in place of a file
crates/rook-ffi/src/lib.rs                  # LibraryLease.remove_library, LibraryRemoval record, error mapping, test
apple/project.yml                           # KafkadeKit 0.4.1
apple/Rook.xcodeproj/.../Package.resolved   # KafkadeKit 0.4.1 (committed)
apple/RookKit/Tests/RookKitTests/EngineTests.swift  # the method from Swift
apple/Rook/RecoveryStorage.swift            # removeStore through removeLibrary(); ObsoleteStoreRemoval
apple/Rook/Storage.swift                    # cleanup and retry use the outcome; one warning for a kept folder
apple/RookRecoveryTests/RecoveryTests.swift # research R5's table
SECURITY.md, docs/dependencies.md, CHANGELOG.md
```

**Structure Decision**: No new crate, target or module.

## Complexity Tracking

None: the plan removes rook's one departure from the shared code.

## Architecture decisions

- No new ADR. ADR 0017 covers the adoption; D1 applies the shared removal as is.

## Data, security, and recovery design *(mandatory)*

- **Migrations and compatibility**: Schema, migration set, archive, selector, recovery operation, Keychain items and
  backup unchanged ([data-model.md](data-model.md)). An older rook build reading a kept folder treats it as today:
  unexpected files, kept.
- **Failure and interruption handling**: The removal holds the exclusive lease and deletes the database first and the
  lease's file last (row L41), so any stop leaves nothing that opens; rook's recovery operation stays until cleanup
  finishes, so the next launch continues (R6). A busy lease or a stopped removal throws, keeps the key and the
  operation, and shows the existing cleanup warning. A kept folder is a success with one warning (R4).
- **Security boundaries**: No key crosses for removal; the binding returns two booleans or an error without a path.
  Keys are forgotten only after a removal succeeds. No logging.
- **Unchanged guarantees**: Bundle id, Keychain service and items (ADR 0012); safe opening and refusals (spec 008);
  first launch and resume (spec 010); the lease while open (spec 013); spec 001's interrupted-restore guarantees;
  the selected or open library is never removed.

## Verification *(mandatory)*

| Criterion | Command or procedure | Result | Evidence |
| --- | --- | --- | --- |
| FR-001 | `cargo tree -i kafkade-store`; `cargo tree -e dev -i kafkade-testkit`; committed `Package.resolved`; `cargo deny check` (quickstart 1) | Pass | `cargo tree`: kafkade-store, kafkade-crypt, kafkade-testkit v0.4.1 (`352eab8`); `Package.resolved`: KafkadeKit 0.4.1 at `352eab8`; no `0.4.0` left; `cargo deny check` ok |
| FR-002 | Review: `removeStore` takes `LibraryLease.exclusive` and calls `removeLibrary()`; rook-db test of `LibraryLease::remove` | Pass | `removeStore` takes `LibraryLease.exclusive` and calls `removeLibrary()` (`RecoveryStorage.swift`); rook-db `removing_a_closed_library_removes_every_store_name_and_its_folder` |
| FR-003 | Review: no rook deletion of a store name or library folder (quickstart 3) | Pass | Review: no `unlink`, `rmdir` or `removeItem` of a store name or library folder in `apple/Rook`; the only `unlink` is `RecoveryFiles.remove(_:)` for recovery metadata; the Debug restore scaffold uses `removeLibrary()` |
| FR-004 | Existing cleanup tests: metadata checks before each removal; key removed after; selected library never passed | Pass | `cleanup` keeps its metadata checks before each removal and forgets a key only after `removeStore` returns; `testEveryRestoreMakesANewLibraryWithANewKey`, `testAnOldLibraryWhoseRemovalStopsIsFinishedOnceTheCauseIsGone` (key kept while the removal can't finish) |
| FR-005 | `RecoveryTests`: a held library throws and keeps everything; cleanup keeps the key and operation | Pass | `testCleanupRemovesFilesSharedCreateLeftInACandidate` (held library throws, nothing removed); `testCleanupFailureIsWarningNotFailedRestore`; `testAnOldLibraryWhoseRemovalStopsIsFinishedOnceTheCauseIsGone` |
| FR-006 | `RecoveryTests` (R5): unexpected and look-alike names kept with the folder, `.folderKept`; the warning text has no path | Pass | `testCleanupRemovesFilesSharedCreateLeftInACandidate` (three D1 cases `.folderKept`, names kept); `testAReplacedLibraryBesideAnotherFileIsRemovedWithOneWarning` (exactly `keptFolderNote`, no path or id; no warning on the next open) |
| FR-007 | `RecoveryTests`: a half-removed library is finished by the next cleanup; existing cleanup-failure tests at `cleanup.beforeRemove` keep the key and operation | Pass | `testAnOldLibraryHalfRemovedIsFinishedAtTheNextLaunch`; `testAnOldLibraryWhoseRemovalStopsIsFinishedOnceTheCauseIsGone`; existing `cleanup.beforeRemove` failure tests pass |
| FR-008 | Review: no `print`/`Logger`; the new messages hold no path or id | Pass | Review: no `print`, `Logger`, `println` or `tracing` in the changed code; `RemovedName` and `io::ErrorKind` only in messages (`a_folder_in_place_of_the_key_check_stops_the_removal_and_is_kept` checks no path) |
| FR-009 | rook-ffi test (`remove_library`, twice); RookKit host test from Swift | Pass | `a_library_lease_removes_its_library_once` (rook-ffi); `testLibraryRemovalCrossesTheBindings` (RookKit); errors are `RookError::Storage`, no panic |
| FR-010 | `RecoveryTests` matches research R5's table; a link among the names (row L45) is left to kafkade-core's own tests | Pass | `testCleanupRemovesFilesSharedCreateLeftInACandidate` matches research R5; links (row L45) left to kafkade-core's tests |
| FR-011 | `pilot-report.md` drafted; the maintainer posts it on kafkade-core#25 | Drafted; posting pending | `pilot-report.md`; the maintainer posts it on kafkade-core#25 |
| SC-001 | As FR-001 | Pass | As FR-001 |
| SC-002 | Existing restore tests (`testEveryRestoreMakesANewLibraryWithANewKey` and cleanup tests) pass; quickstart 4.1–4.2 | Pass | `testEveryRestoreMakesANewLibraryWithANewKey` (no store name, folder or key left; data matches); `testAReplacedLibraryBesideAnotherFileIsRemovedWithOneWarning` |
| SC-003 | rook-db tests (T003): each state a stop can leave is refused as a library and removing again finishes; `RecoveryTests` (T012): the next open's cleanup finishes | Pass | `every_state_a_stopped_removal_leaves_never_opens_and_removing_again_finishes` (six states); `testAnOldLibraryHalfRemovedIsFinishedAtTheNextLaunch` |
| SC-004 | As FR-003 | Pass | As FR-003 |
| SC-005 | `bash scripts/check-rust.sh`; `SIMULATOR_UDID=<rook UI test simulator> bash scripts/check-apple.sh`; changed expectations only as R5 | Pass | `bash scripts/check-rust.sh` (287 tests); `SIMULATOR_UDID=5CC1ECE4-93D4-4E75-8DAE-BD7DB9A81EC9 bash scripts/check-apple.sh` (101 native tests without skips, all required identities); only the R5 expectations changed |
| SC-006 | As FR-011 | Drafted; posting pending | As FR-011 |

## Revisions

- 2027-01-01, implementation notes: (1) the kept-folder test's reopen found that `RecoveryFiles.hasArtifacts`
  counted a kept folder as an interrupted restore, so every launch warned; with a library selected it now skips a
  folder that holds none of the store's names and something else, and with none selected every folder still counts,
  so rook never creates a library beside unrecognised files (spec edge cases). (2) Clippy flagged
  `Database::close`'s error at 136 bytes because kafkade-store's lease grew in 0.4.1; `Database` now boxes its
  lease. (3) The `cleanup.beforeRemove` checkpoint now runs before the removal, not between files. (4) The Debug-only
  restore scaffold in `AppModel.swift` removes its synthetic source library through `removeLibrary()` too. (5) A
  new `DataError::Removal` carries a stopped removal to `RookError::Storage`. Quickstart 4 wasn't run by hand; its
  outcomes are covered by recovery tests. Scope unchanged.
- 2027-01-01, after `/speckit-analyze` (approved by the maintainer): data-model entities named
  `LibraryRemoval` and `ObsoleteStoreRemoval` so task citations resolve; T003 covers each state a stop can leave
  (SC-003); T012 adds a kept folder to the first-launch refusal test; T002 names the resolve command; US1's
  independent test doesn't expect R5's results; FR-011 and SC-006 say the maintainer posts the report; the user-facing
  word is "old library" (R4, contract). Scope unchanged.

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2027-01-01 | Plan | The maintainer proceeded to `/speckit-tasks`, taken as accepting the plan. Implementation not yet authorized. |
| 2027-01-01 | Implementation | Maintainer authorized implementation by running `/speckit-implement`. |
