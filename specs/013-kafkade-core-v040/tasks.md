---

description: "Tasks for spec 013: adopt kafkade-core v0.4.0"
---

# Tasks: Adopt kafkade-core v0.4.0

**Input**: Design documents from `specs/013-kafkade-core-v040/`

**Prerequisites**: [plan.md](plan.md) (approved 2026-12-31, with research R3), [spec.md](spec.md)
(accepted 2026-12-31; D1 = A), [research.md](research.md), [data-model.md](data-model.md),
[contracts/interfaces.md](contracts/interfaces.md), [quickstart.md](quickstart.md)

**Tests**: Included. The constitution (IV) and the plan's Verification table name a test per
requirement; AGENTS.md requires binding changes checked from Rust and Swift and recovery tested
against interruption. Write each story's tests first and see them fail where behaviour changes.

**Organization**: By user story. Implementation needs the maintainer's separate authorization (G2).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies)
- **[Story]**: US1 (v0.4.0 everywhere), US2 (unreadable protection), US3 (rollback classified),
  US4 (lease), US5 (one cover), US6 (rook's own copies removed)

---

## Phase 1: Setup

**Purpose**: The release

- [X] T001 In `Cargo.toml`, move `kafkade-crypt`, `kafkade-store` and `kafkade-testkit` to `tag = "v0.4.0"`, `version = "0.4.0"` and update their comments' spec references; run `cargo update -p kafkade-store -p kafkade-crypt -p kafkade-testkit` (research R1). The build fails until Phase 2. (verified: `cargo update` moved all three to v0.4.0 (cc5f892))
- [X] T002 [P] In `apple/project.yml`, set `KafkadeKit` to `exactVersion: 0.4.0`; resolve with `xcodebuild -resolvePackageDependencies` and stage `apple/Rook.xcodeproj/project.xcworkspace/xcshareddata/swiftpm/Package.resolved` with `git add -f` (research R1) (verified: `Package.resolved` pins kafkade-core 0.4.0 at cc5f892; staged with `git add -f`)

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: rook compiles against `v0.4.0` with today's behaviour

**⚠️ CRITICAL**: No user story work can begin until this phase is complete

- [X] T003 Make `rook-db` compile on `v0.4.0` in `crates/rook-db/src/library.rs` and `crates/rook-db/src/lib.rs`: `StoreError::StepFailed { at, cause: SqliteFailure }`, `StoreError::Database(SqliteFailure)`, `OpenError::Database(SqliteFailure)`, `StoreError::Busy` and the `#[non_exhaustive]` `Opened`, mapping as today for now (busy to `Busy`, everything else to `Failed`); `cargo check --workspace --all-targets --all-features` passes (verified: `cargo check --workspace --all-targets --all-features` passed)
- [X] T004 [P] Make the app and tests compile on `v0.4.0`: add `exists` and `list` to `ScriptedKeychain` in `apple/RookRecoveryTests/RecoveryTests.swift` (FR-010); update that file's helpers that read `FileProtector().inspect(…)` as a dictionary (the file-class lookup near line 155 and the entries check near line 654) to unwrap `.inspected` and fail the test on `.unreadable`; and switch `apple/Rook/RecoveryStorage.swift` `protectLibraries` over `FolderInspection`, refusing `.unreadable` with "rook’s storage couldn’t be checked. Unlock the device and retry." (data-model.md "Protection check"; refined in US2) (verified: simulator build-for-testing passed; also `FaceID.notRequired`)
- [X] T005 Run `bash scripts/check-rust.sh` and `swift test` for `apple/RookKit` and confirm every existing test passes unchanged in meaning; record any test whose expectation `v0.4.0` changes in plan Revisions (verified: `bash scripts/check-rust.sh` and `swift test` in `check-apple.sh` passed; changed expectations in plan Revisions)

**Checkpoint**: rook builds and behaves as on `v0.3.0`

---

## Phase 3: User Story 1 - rook runs on v0.4.0 everywhere (Priority: P1) 🎯 MVP

**Goal**: The same release in Rust and Swift, every outcome kept, shared checks passing

**Independent Test**: Dependency report at `0.4.0`; every existing storage, recovery, restore and UI test passes; the Release scan is clean (spec US1)

- [X] T006 [US1] In `crates/rook-db/src/lib.rs`, stop boxing `Database`'s connection and correct the comment: `kafkade-store` no longer turns on the statement cache, and rook uses none (research R11; data-model.md `Database.connection`) (verified: `cargo test -p rook-db` passed)
- [X] T007 [US1] Run the shared checks C1–C4 (`cargo test -p rook-db shared_checks`) and update `crates/rook-db/src/shared_checks.rs` only where `v0.4.0`'s interfaces require it, keeping every expectation (FR-003) (verified: shared checks C1–C4 passed in `cargo test -p rook-db`; C2 lists `OutOfSpace`)
- [X] T008 [US1] Run `cargo tree -i kafkade-store`, `cargo tree -e dev -i kafkade-testkit` and `cargo deny check`, and confirm `Package.resolved` shows KafkadeKit `0.4.0` (FR-001) (verified: `cargo tree` shows 0.4.0; `cargo deny check`: advisories, bans, licenses, sources ok)

**Checkpoint**: The MVP: rook runs on `v0.4.0` with today's behaviour

---

## Phase 4: User Story 2 - Storage rook can't check is never treated as protected (Priority: P1)

**Goal**: An unreadable protection report refuses (FR-004)

**Independent Test**: `verifyProtection(.unreadable(…))` refuses, and a launch with it opens nothing (spec US2)

- [X] T009 [US2] Add app-hosted test `testAnUnreadableProtectionReportIsRefused` in `apple/RookRecoveryTests/RecoveryTests.swift`: `verifyProtection` refuses each `.unreadable` reason with the actionable message, accepts a complete, backup-excluded report, and refuses a report with a file missing either; add it to `REQUIRED_NATIVE_TESTS` in `scripts/ci-policy.py` (verified: passed in `check-apple.sh`; registered in `REQUIRED_NATIVE_TESTS`)
- [X] T010 [US2] Extract `verifyProtection(_ inspection: FolderInspection) throws` from `protectLibraries` in `apple/Rook/RecoveryStorage.swift` (research R6; data-model.md "Protection check"), used by launch and by restore's protection step. Confirm by review that every call site in `apple/Rook/Storage.swift` (today five `protectLibraries` calls) verifies protection before anything is opened, and record the review in the plan's Verification row for FR-004 (verify T009) (verified: T009 passed; call sites reviewed (plan Verification FR-004))

---

## Phase 5: User Story 3 - A library behind a rollback is accepted or refused in the same open (Priority: P1)

**Goal**: Classify `opened.header` after any rollback (FR-005)

**Independent Test**: Five standings behind a hot rollback journal: two open, three refused, and refused libraries differ only by the rollback (spec US3)

- [X] T011 [US3] Add tests in `crates/rook-db/tests/workout_store.rs` building synthetic libraries with a hot rollback journal at each standing: set the standing with the keyed `raw` connection as `another_set_is_refused`, `a_newer_step_is_refused` and `a_library_with_no_rook_migrations_is_refused_unchanged` do, then start a child (`kafkade_testkit::child`) that begins an uncommitted write and calls `child::ready()`, and kill it, leaving the hot journal. Standings: part way and complete open; newer, another set's and never migrated refuse with `NewerBuild`, `NotRook` and `Unfinished`; a refused library's archive reads as its last commit and nothing but the rollback changed (vault format L29) (verified: `cargo test -p rook-db --test workout_store` passed)
- [X] T012 [US3] In `crates/rook-db/src/lib.rs` `Database::open` and `resume`, classify `opened.header.standing(&library::MIGRATIONS)` with `library::accept` after opening and before `prepare`, dropping the library on refusal; remove the `Progress::Empty` check (research R4) (verify T011) (verified: T011 passed)

---

## Phase 6: User Story 4 - rook's launch and library changes are serialized by the shared lease (Priority: P2)

**Goal**: The lease as the conventions say (D1 = A), and removal of an obsolete library under it (R3)

**Independent Test**: Two processes never hold the lease exclusively at once; a killed holder frees it; cleanup removes an obsolete library's lease file and folder; a selected library's lease file is never removed (spec US4)

- [X] T013 [P] [US4] Add Rust tests in `crates/rook-db/tests/workout_store.rs` using `kafkade_testkit::child`: a child holding a library open (shared) makes a second process's `Database::open`, `create` or `resume` wait and then fail `Busy` within the limit (L32); two shared holders coexist (L33); killing the holder frees the lease (L34); `LibraryLease::exclusive` on a missing folder refuses `NotFound` and creates nothing (L36) (verified: `cargo test -p rook-db --test workout_store` passed)
- [X] T014 [P] [US4] Add a Rust test in `crates/rook-db/src/library.rs` that `library_folder_contents` reports the lease's file in `lease`, never in `unexpected` (data-model.md `LibraryFolderContents.lease`; vault format L35, L37) (verified: `cargo test -p rook-db --lib library::` passed)
- [X] T015 [US4] Return `kafkade_store::folder`'s groups from `library_folder_contents` in `crates/rook-db/src/library.rs`, adding `lease: bool` and removing rook's own name lists and `LibraryPaths` matching (research R8; data-model.md `LibraryFolderContents.library_files`, `LibraryFolderContents.leftovers`, `LibraryFolderContents.lease`, `LibraryFolderContents.unexpected`) (verify T014) (verified: T014 passed)
- [X] T016 [US4] Give `Database` a `lease` field in `crates/rook-db/src/lib.rs` (data-model.md `Database.lease`): `open`, `resume`, `create` and `create_restored_with_id` take `Lease::exclusive(path, 3 s)` before inspecting or creating, keep it through classifying and migrating, then take `Lease::shared(path, 3 s)` for the open library; `close` and drop release it. Map `LeaseError` as data-model.md "LibraryRefusal" says (research R2). Audit every place one process opens the same library twice (tests in `crates/rook-db/`, restore's reopen in `apple/Rook/Storage.swift`, fixtures): close the first before the second opens, and record any changed expectation in plan Revisions (verify T013) (verified: T013 passed; audit in plan Revisions)
- [X] T017 [US4] Make the folder comparisons in refusal tests ignore kafkade-store's lease file: `snapshot` and `assert_refused_unchanged` in `crates/rook-db/tests/workout_store.rs` and the "refused unchanged" recovery tests in `apple/RookRecoveryTests/RecoveryTests.swift`, so they still prove nothing else changed (spec FR-004 wording; vault format L35, L36) (verified: Rust and Swift refusal tests passed)
- [X] T018 [US4] Add the UniFFI object `LibraryLease` with constructor `exclusive(database_path)` and `LibraryFolderContents.lease` in `crates/rook-ffi/src/lib.rs` (contracts/interfaces.md; data-model.md `LibraryLease`, its 3-second wait), with a Rust test that a held `LibraryLease` makes `RookEngine::open` report `Busy` after that wait (one process: the second lease on the path waits) and that dropping it frees the path (verified: `cargo test -p rook-ffi lease` passed)
- [X] T019 [US4] Extend `testCleanupRemovesFilesSharedCreateLeftInACandidate` in `apple/RookRecoveryTests/RecoveryTests.swift`: an obsolete library's folder with its lease's file is removed entirely, a folder with an unexpected name keeps everything, and the selected library's lease file stays (research R3) (verified: passed in `check-apple.sh`)
- [X] T020 [US4] In `apple/Rook/RecoveryStorage.swift` `removeStore`, hold a `LibraryLease` for the library while removing; remove library files and leftovers, then the lease's file and the folder last, only when nothing else is left; never call it for a selected or open library (research R3; contracts/interfaces.md) (verify T019) (verified: T019 and `testEveryRestoreMakesANewLibraryWithANewKey` passed)

---

## Phase 7: User Story 5 - The privacy cover hides every screen, sheets included (Priority: P2)

**Goal**: One scene-level cover (FR-007)

**Independent Test**: Each sheet open, the app switcher shows only the cover (spec US5; quickstart 4.1)

- [X] T021 [US5] In `apple/Rook/RookApp.swift`, replace `.coverWhenInactive { RookCoverView() }` with `.coverScenesWhenInactive { RookCoverView() }` on the root scene, remove `rookPrivacyCover()` from `apple/Rook/Theme.swift`, and remove every use of it across `apple/Rook/` (research R7) (verified: no `rookPrivacyCover` or `coverWhenInactive` left in `apple/Rook`; `testTheAppSwitcherShowsRooksCover` passed)
- [X] T022 [US5] Update the cover comment in `apple/RookUITests/RookUITests.swift` (it cites `coverWhenInactive`) and check by hand that each sheet listed in quickstart 4.1 shows only the cover in the app switcher (verified: comment updated; the by-hand check of each sheet deferred by the maintainer 2027-01-01 to kafkade/kafkade-core#64)

---

## Phase 8: User Story 6 - rook keeps no copy of what kafkade-core now provides (Priority: P2)

**Goal**: Shared Keychain calls, error categories and child processes (FR-008, FR-009)

**Independent Test**: The removed code is gone; out-of-space, read-only and damaged failures each give their message (spec US6)

- [X] T023 [P] [US6] Add unit tests in `crates/rook-db/src/library.rs` mapping `StoreError::Busy`, `OpenError::Busy`, `LeaseError::Busy` and `SqliteFailure::from_code` for `SQLITE_READONLY`, `SQLITE_FULL`, `SQLITE_CORRUPT`, `SQLITE_IOERR` and `SQLITE_ERROR` to `Busy`, `CantWrite`, `OutOfSpace`, `ProbablyDamaged` and `Failed` (data-model.md "LibraryRefusal"); add `OutOfSpace` to `refusal_messages_name_no_path_or_key` (verified: `cargo test -p rook-db --lib library::` passed)
- [X] T024 [US6] Add `LibraryRefusal::OutOfSpace` and map by `SqliteFailure::category()` in `crates/rook-db/src/library.rs`, removing rook's `busy` helper and its SQLite-code matching (research R5) (verify T023) (verified: T023 passed; no SQLite-code matching left in rook-db)
- [X] T025 [US6] Add `OutOfSpace` to the UniFFI `LibraryRefusal` in `crates/rook-ffi/src/lib.rs`, its message to `apple/Rook/LibraryRefusal+Message.swift` (contracts/interfaces.md), and `.outOfSpace` to `testEveryLibraryRefusalHasAMessageWithoutAPath` in `apple/RookRecoveryTests/RecoveryTests.swift`; remove the 0.3-second busy retry in `apple/Rook/Storage.swift` `library(_:)` (research R5) (verified: `testEveryLibraryRefusalHasAMessageWithoutAPath` passed)
- [X] T026 [US6] Replace the Debug-only `SecItemCopyMatching` and `SecItemDelete` code in `apple/Rook/Storage.swift` `fixtureItems` and `removeFixtureItems` with `DeviceKey.store.list(service:accessGroup:)` and `delete` (research R9); the recovery tests that use them pass (verified: recovery tests passed in `check-apple.sh`)
- [X] T027 [P] [US6] Move the three process-termination tests in `crates/rook-db/src/lib.rs` to `kafkade_testkit::child` (`Child::start`, `child::ready()` at the boundary, `kill`), removing rook's `Command` spawning, environment variables and boundary-file polling (research R10) (verified: `cargo test -p rook-db --lib process_termination` passed)

---

## Phase 9: Polish & Cross-Cutting Concerns

- [X] T028 [P] Update `SECURITY.md` (the lease and its file, unreadable protection refused, failure categories, cover per scene), `docs/dependencies.md` (v0.4.0) and the `CHANGELOG.md` Unreleased section (FR-012) (verified: `bash scripts/check-repository.sh` passed)
- [X] T029 [P] Draft rook's `v0.4.0` pilot report in `specs/013-kafkade-core-v040/pilot-report.md`: what rook removed (folder sort, Keychain queries, SQLite-code mapping, child helpers, per-sheet covers, busy retry) and the special cases (research R2's exclusive-to-shared gap, R3's removal of an obsolete library's lease file), for the maintainer to post on kafkade/kafkade-core#25 (FR-011) (verified: drafted in `pilot-report.md`)
- [X] T030 Run `bash scripts/check-rust.sh`, `cargo +1.91 check --workspace --all-targets --all-features --locked`, `cargo deny check`, `bash scripts/check-repository.sh` and `SIMULATOR_UDID=<rook UI test simulator> bash scripts/check-apple.sh`; time `testEmptyFirstRunHasNoFabricatedHistory` and `testExampleWorkoutPersistsAndFinishesIntoHistory` against spec 010 (SC-007) (verified: all passed; `check-apple.sh` 81 native tests without skips; timings 6.996 s (spec 010: 7.00 s) and 12.86 s (12.56 s, +2.4%))

## Phase 10: Verification and documentation

- [X] TV01 Fill the plan's Verification table with each command, result, and evidence (verified: filled)
- [X] TV02 Confirm T028's documentation and changelog updates match what was built (verified: reviewed)
- [X] TV03 Update the release contract or issue checklists only as far as the evidence supports; the maintainer posts T029's pilot report on kafkade/kafkade-core#25 before the spec is marked Implemented (FR-011) (verified: pilot report posted 2027-01-01, [comment](https://github.com/kafkade/kafkade-core/issues/25#issuecomment-8289088845); quickstart 4.1 deferred to kafkade/kafkade-core#64)

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: none
- **Foundational (Phase 2)**: after Setup; blocks every story
- **US1 (Phase 3)**: after Foundational
- **US2, US3 (Phases 4, 5)**: after Foundational; independent of each other
- **US4 (Phase 6)**: after US3's `open` change (T012), since both edit `Database::open`
- **US5 (Phase 7)**: after Foundational; independent
- **US6 (Phase 8)**: after Foundational; T027's child helper is also used by T011 and T013, which call it directly
- **Polish and Verification**: after the stories

### Within Each User Story

- Tests first and failing where behaviour changes, then Rust, then UniFFI, then Swift
- A UniFFI change is checked from Rust and Swift (regenerate bindings with `scripts/build-apple.sh`)

### Parallel Opportunities

- T002 alongside T001; T004 alongside T003
- US2, US3, US5 and US6 can proceed in parallel after Phase 2 (different files), except that US4 waits for T012
- Within US4: T013 and T014; within US6: T023 and T027, and T026 after T025 (both edit `apple/Rook/Storage.swift`)
- Polish: T028 and T029

---

## Parallel Example: User Story 4

```text
Task: "T013 Lease tests in crates/rook-db/tests/workout_store.rs"
Task: "T014 Folder-sort lease test in crates/rook-db/src/library.rs"
Then T015 → T016 → T017 → T018, and T019 → T020 in Swift
```

---

## Implementation Strategy

### MVP First (User Story 1)

1. Phases 1 and 2: rook compiles and behaves as before on `v0.4.0`
2. Phase 3: confirm the release everywhere and the shared checks
3. Stop and validate: quickstart 1–2

### Incremental Delivery

1. US1: the release
2. US2 and US3: the two safety fixes
3. US4: the lease and cleanup
4. US5 and US6: the cover and the removals
5. Polish and verification; one PR for the whole spec

---

## Notes

- [P] tasks = different files, no dependencies
- Never use real workout data; fixtures are synthetic
- Don't post to kafkade/kafkade-core#25 without the maintainer's go-ahead

## Completion rules

- Tick a task only after its check passes, and note the evidence on the task
  line, for example `- [x] T012 … (verified: cargo test -p rook-db passed)`.
- If the implementation contradicts the plan, stop and propose a revision for
  the plan's "Revisions" section instead of changing the design silently.
- Follow the repository's Git policy. Never commit: when a phase of tasks is
  done, stage it and propose a commit as `/speckit-git-commit` describes.
