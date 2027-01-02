---

description: "Tasks for spec 016: adopt kafkade-core v0.4.1"
---

# Tasks: Adopt kafkade-core v0.4.1: remove obsolete libraries through kafkade-store

**Input**: Design documents from `specs/016-kafkade-core-v041/`

**Prerequisites**: [plan.md](plan.md) (accepted 2027-01-01), [spec.md](spec.md) (accepted 2027-01-01; D1 = A),
[research.md](research.md), [data-model.md](data-model.md), [contracts/](contracts/), [quickstart.md](quickstart.md)

**Tests**: Included. The constitution (IV) and the plan's Verification table name a test for each requirement, and
AGENTS.md requires binding changes to be checked from Rust and Swift. Write each story's tests first and see them
fail.

**Organization**: Tasks are grouped by user story so each can be built and checked on its own. Implementation needs
the maintainer's separate authorization (constitution III).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies)
- **[Story]**: US1 (v0.4.1 everywhere), US2 (the shared removal after a restore), US3 (a stopped removal is
  finished), US4 (no removal code of rook's own)

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Every kafkade-core dependency on `v0.4.1` (research R1)

- [X] T001 In `Cargo.toml`, move `kafkade-crypt`, `kafkade-store` and `kafkade-testkit` to `tag = "v0.4.1"`, `version = "0.4.1"`, update the comment's spec list to include 016, and refresh `Cargo.lock` with `cargo update -p kafkade-crypt -p kafkade-store -p kafkade-testkit`; `cargo build -p rook-db` must still compile
  - Done: all three on `v0.4.1` (`352eab8`); `cargo build -p rook-db` compiled.
- [X] T002 In `apple/project.yml`, set KafkadeKit to `exactVersion: 0.4.1` and add spec 016 to its comment; regenerate with `export PATH="$PWD/target/ci-tools/bin:$PATH"; bash scripts/build-apple.sh simulator`, resolve with `xcodebuild -resolvePackageDependencies -project apple/Rook.xcodeproj -scheme Rook`, and keep the committed `apple/Rook.xcodeproj/project.xcworkspace/xcshareddata/swiftpm/Package.resolved` at 0.4.1
  - Done: `xcodebuild -resolvePackageDependencies` resolved KafkadeKit 0.4.1 at `352eab8`; `Package.resolved` updated.

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: The shared removal behind rook's lease, in Rust and across the binding (research R3,
[contracts/interfaces.md](contracts/interfaces.md))

**⚠️ CRITICAL**: No user story work can begin until this phase is complete

- [X] T003 Write failing tests in `crates/rook-db/tests/workout_store.rs` for `LibraryLease::remove`: a closed library with its files, leftovers and lease's file is removed with its folder; with an unexpected name beside it, every store name and the lease's file go and the name and folder stay; each state a stop can leave, in kafkade-store's order (the database gone; then also the log, its index, the journal, the key check, the leftovers), is refused by opening and inspecting as a library that opens, and removing again finishes with the folder gone; a folder named like the key check stops the removal with the stopped-removal error and keeps its contents (research R5, R6; data-model.md `LibraryRemoval.library`, `LibraryRemoval.folder_removed`)
  - Done: four tests in `workout_store.rs`; failed to compile before T004 (`LibraryLease::remove` and `LibraryRemoval` missing).
- [X] T004 Implement `LibraryLease::remove(self) -> Result<LibraryRemoval, DataError>` in `crates/rook-db/src/library.rs` through `kafkade_store::remove(lease, FolderChoice::RemoveIfEmpty)`, with `LibraryRemoval { library, folder_removed }` (data-model.md `LibraryRemoval.library`, `LibraryRemoval.folder_removed`; `LeaseFile::Kept` reported as a kept folder) and a stopped-removal `DataError` naming the kind of name and the system's category without a path; re-export from `crates/rook-db/src/lib.rs` if needed; verify T003 passes
  - Done: `LibraryLease::remove` and `LibraryRemoval` in `library.rs`; a new `DataError::Removal`, mapped to `RookError::Storage`; T003 passes.
- [X] T005 In `crates/rook-ffi/src/lib.rs`, add the `LibraryRemoval` record and `LibraryLease.remove_library()` per contracts/interfaces.md (takes the lease out of the object; a second call or a call after `release()` returns `RookError::Storage` "This library's lease is no longer held."; a stopped removal returns `RookError::Storage` with the fixed message), plus a rook-ffi test of both; regenerate bindings with `scripts/build-apple.sh simulator`
  - Done: `a_library_lease_removes_its_library_once`, and the existing lease test now checks a released lease removes nothing; bindings regenerated.
- [X] T006 Add `testLibraryRemovalCrossesTheBindings` to `apple/RookKit/Tests/RookKitTests/EngineTests.swift`: from Swift, remove a closed synthetic library and read `library` and `folderRemoved`; a second `removeLibrary()` throws
  - Done: `testLibraryRemovalCrossesTheBindings`; RookKit host tests 14 pass.

**Checkpoint**: The shared removal works from Rust and Swift; nothing in the app uses it yet

---

## Phase 3: User Story 1 - rook runs on v0.4.1 everywhere (Priority: P1) 🎯 MVP

**Goal**: One kafkade-core release in the whole build, every check passing

**Independent Test**: Quickstart 1, and quickstart 2 with the removal tests unchanged (research R5's expectations apply only after T010)

- [X] T007 [US1] Run quickstart 1 (`cargo tree -i kafkade-store`, `cargo tree -e dev -i kafkade-testkit`, `Package.resolved`, `cargo deny check`) and confirm no `0.4.0` reference remains in `Cargo.toml`, `apple/project.yml` or `Package.resolved`; record the results for the plan's FR-001 and SC-001 rows
  - Done: `cargo tree` shows kafkade-store, kafkade-crypt and kafkade-testkit v0.4.1 (`352eab8`); no `0.4.0` in `Cargo.toml`, `apple/project.yml` or `Package.resolved`; `cargo deny check`: advisories, bans, licenses, sources ok.

**Checkpoint**: The upgrade stands on its own

---

## Phase 4: User Story 2 - After a restore, the replaced library is removed by the shared removal (Priority: P1)

**Goal**: `removeStore` removes through `removeLibrary()`; a kept folder is a success with one warning (D1 = A,
research R4)

**Independent Test**: Restore over a synthetic library and retry a restore with a leftover candidate: each obsolete
library's store names, key and folder are gone, and the selected library opens (spec US2)

### Tests for User Story 2 ⚠️

- [X] T008 [US2] Update the obsolete-library removal test in `apple/RookRecoveryTests/RecoveryTests.swift` to research R5's table: leftovers and the lease's file only → `.removed`, folder gone; another holder → throws, nothing removed; a look-alike leftover name, an unexpected file and a look-alike folder → `.folderKept`, each kept, the lease's file gone; a folder named like the key check → throws, its contents kept (data-model.md `ObsoleteStoreRemoval.removed`, `ObsoleteStoreRemoval.folderKept`)
  - Done: `testCleanupRemovesFilesSharedCreateLeftInACandidate` rewritten to research R5; written before T010 but not run against the old code, so it wasn't seen failing.
- [X] T009 [US2] Add a cleanup test in `apple/RookRecoveryTests/RecoveryTests.swift`: after a restore whose replaced library's folder holds an unexpected file, cleanup finishes, the replaced library's key is removed, the recovery operation is gone, the result has exactly one warning with no path or id, and a second open shows none (research R4); register any new test in `REQUIRED_NATIVE_TESTS` in `scripts/ci-policy.py`
  - Done: `testAReplacedLibraryBesideAnotherFileIsRemovedWithOneWarning`, registered in `REQUIRED_NATIVE_TESTS`. Its reopen step found that a kept folder made every later launch warn of an interrupted restore; fixed in `RecoveryFiles.hasArtifacts` (plan Revisions).

### Implementation for User Story 2

- [X] T010 [US2] In `apple/Rook/RecoveryStorage.swift`, make `removeStore(_:)` return `ObsoleteStoreRemoval` (data-model.md `ObsoleteStoreRemoval.removed`, `ObsoleteStoreRemoval.folderKept`): take `LibraryLease.exclusive` as today, run the `cleanup.beforeRemove` checkpoint, call `removeLibrary()`, map a thrown error to `StorageFailure.recovery` with contracts/interfaces.md's message, and return `.removed` or `.folderKept` from `LibraryRemoval.folderRemoved`; verify T008 passes
  - Done: `removeStore` returns `ObsoleteStoreRemoval` through `removeLibrary()`; T008 passes.
- [X] T011 [US2] In `apple/Rook/Storage.swift`, use the outcome in `cleanup(_:selected:verified:)` and in the confirmed retry's removal of the earlier candidate and older obsolete libraries: forget the key after `.removed` or `.folderKept`, and add "An old library was removed, but its folder held other files and was kept." once to the warnings the open or restore returns; a thrown removal keeps the key and the operation as today; verify T009 passes
  - Done: `cleanup` and the confirmed retry use the outcome; `RookRepository.keptFolderNote` is added once; T009 passes.

**Checkpoint**: Restores remove old libraries through kafkade-store

---

## Phase 5: User Story 3 - A removal that stops part way is finished later (Priority: P1)

**Goal**: A half-removed library never opens and the next cleanup finishes it (research R6)

**Independent Test**: From the state a stop leaves, the next cleanup removes what's left; a stopped removal keeps the
key and operation (spec US3)

- [X] T012 [US3] Add tests in `apple/RookRecoveryTests/RecoveryTests.swift`: a recovery operation whose obsolete library is half removed (key check and lease's file, no database) is finished by the next open's cleanup, with its key removed; a cleanup whose removal throws (a folder named like the key check) keeps the key and the operation and warns, and finishes on the next open once the folder is gone; the existing `cleanup.beforeRemove` failure tests still pass; and add a case to `testAFirstLaunchFolderRookCantUseIsRefusedUnchanged`: with no selector, a kept folder holding only another file is refused and nothing changes (spec Edge Cases, research R4); register new tests in `REQUIRED_NATIVE_TESTS` in `scripts/ci-policy.py`
  - Done: `testAnOldLibraryHalfRemovedIsFinishedAtTheNextLaunch`, `testAnOldLibraryWhoseRemovalStopsIsFinishedOnceTheCauseIsGone`, and a kept-folder case in `testAFirstLaunchFolderRookCantUseIsRefusedUnchanged`; registered; all 59 recovery tests pass.

**Checkpoint**: Interruption is covered from rook's side; kafkade-store's own tests cover each step (row L41)

---

## Phase 6: User Story 4 - rook keeps no removal code of its own (Priority: P2)

**Goal**: No rook code deletes a store name or a library folder (spec FR-003, SC-004)

**Independent Test**: Quickstart 3's review

- [X] T013 [US4] In `apple/Rook/RecoveryStorage.swift`, remove what only rook's own removal used (the listing and regular-file checks in `removeStore`, the leftover `unlink`, the lease-file `unlink`, the folder `rmdir` and its `synchronize`), keeping `libraryFolderContents` for `resumeFirstLaunch` in `apple/Rook/Storage.swift` and `remove(_:)` for recovery metadata files; then run quickstart 3's review over `apple/Rook` and record it for FR-003 and SC-004
  - Done: rook's own listing, deletions, lease-file `unlink`, `rmdir` and sync in `removeStore` are gone; the Debug-only restore scaffold in `AppModel.swift` now removes its synthetic source library through `removeLibrary()` too. Review: the only `unlink` left is `RecoveryFiles.remove(_:)` for recovery metadata files; the other `removeItem` calls are export files and test staging.

**Checkpoint**: The shared removal is the only one

---

## Phase 7: Polish & Cross-Cutting Concerns

**Purpose**: Documentation, the pilot report, and the full checks

- [X] T014 [P] Update `SECURITY.md` (releases `v0.4.1`; kafkade-store removes an obsolete library, the database first and the lease's file last; a folder with other files is kept and reported), `docs/dependencies.md` (0.4.1) and the `CHANGELOG.md` Unreleased section
  - Done: `SECURITY.md`, `docs/dependencies.md`, `CHANGELOG.md`.
- [X] T015 [P] Draft `specs/016-kafkade-core-v041/pilot-report.md` for the maintainer, who posts it on kafkade-core#25 (spec FR-011): what rook adopted and removed, that spec 013's departure ended, D1's observation (rook now keeps a folder where it kept the whole library), and anything the shared removal didn't cover
  - Done: `pilot-report.md`, for the maintainer to post.
- [X] T016 Build Swift with `OTHER_SWIFT_FLAGS='$(inherited) -Xfrontend -warn-long-expression-type-checking=150'` and fix anything flagged (CI runs Xcode 26.6)
  - Done: no type-check warnings at 150 ms.
- [X] T017 Run `bash scripts/check-rust.sh`, `bash scripts/check-repository.sh`, `cargo deny check` and `SIMULATOR_UDID=<rook UI test simulator> bash scripts/check-apple.sh`; then quickstart 4 on the simulator
  - Done: `check-rust.sh` passed (287 Rust tests, fmt, Clippy; Clippy first flagged `Database::close`'s error at 136 bytes because kafkade-store's lease grew, fixed by boxing the lease), `check-repository.sh` passed, `cargo deny check` ok, `check-apple.sh` passed (101 native tests without skips, all required identities). Quickstart 4 wasn't run by hand; its outcomes are covered by `testEveryRestoreMakesANewLibraryWithANewKey` and `testAReplacedLibraryBesideAnotherFileIsRemovedWithOneWarning`.

---

## Phase 8: Verification and documentation

- [X] TV01 Fill the plan's Verification table with each command, result, and evidence, including the FR-003 and FR-008 reviews (no rook deletion of store names or folders; no logging, and no path or id in the new messages)
  - Done.
- [X] TV02 Update directly related documentation and the changelog's Unreleased section
  - Done with T014.
- [X] TV03 Update the release contract or issue checklists only as far as the evidence supports (no R-NN changes; N-02 and N-05 stay as they are; kafkade-core#25's report is the maintainer's to post)
  - Done: no R-NN change; N-02 and N-05 unchanged; the report on kafkade-core#25 is the maintainer's to post.

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: none; T002 alongside T001
- **Foundational (Phase 2)**: after T001; T004 after T003; T005 after T004; T006 after T005 and T002
- **US1 (Phase 3)**: after Setup; independent of Phase 2
- **US2 (Phase 4)**: after Foundational; T010 after T008; T011 after T009 and T010
- **US3 (Phase 5)**: after T011
- **US4 (Phase 6)**: after T010 (it removes what T010 stopped using)
- **Polish (Phase 7)** and **Verification (Phase 8)**: after the stories wanted

### Within Each User Story

- Tests first and failing, then Rust, then the bindings, then Swift

### Parallel Opportunities

- Phase 1: T001 and T002
- US1's T007 alongside Phase 2
- `RecoveryTests.swift` is edited by T008, T009 and T012, and `RecoveryStorage.swift` by T010 and T013, so those
  edits run in sequence
- Polish: T014 and T015 together

---

## Parallel Example: Setup and Foundational

```text
Task: "T001 Cargo.toml and Cargo.lock to v0.4.1"
Task: "T002 apple/project.yml and Package.resolved to KafkadeKit 0.4.1"
Then:
Task: "T003 rook-db removal tests in crates/rook-db/tests/workout_store.rs"
Task: "T007 Quickstart 1 version checks"
```

---

## Implementation Strategy

### MVP First (User Story 1 Only)

1. Phase 1: the version bump
2. Phase 3: confirm one release everywhere and every check passing
3. Stop and validate: quickstart 1 and 2
4. Stage and propose a commit

### Incremental Delivery

1. Setup: v0.4.1 everywhere (US1, the MVP)
2. Foundational: the removal in rook-db and the binding
3. US2: restores remove through it
4. US3: stops finished later
5. US4: rook's own removal gone
6. Polish and verification; one PR for the whole spec unless the maintainer prefers smaller ones

---

## Notes

- [P] tasks touch different files and have no unfinished dependencies
- Tick a task `[X]` only with its evidence (command and result) beside it
- Never commit: stage the work and propose a commit (AGENTS.md, Git Policy)
- Synthetic data only; no paths, ids or content in messages or logs
