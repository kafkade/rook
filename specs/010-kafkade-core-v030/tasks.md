---
description: "Task list for spec 010: adopt kafkade-core v0.3.0"
---

# Tasks: Adopt kafkade-core v0.3.0: inspect, and create a library only once it is migrated

**Input**: Design documents from `specs/010-kafkade-core-v030/` ([plan](plan.md), [spec](spec.md), [research](research.md), [data model](data-model.md), [contract](contracts/interfaces.md), [quickstart](quickstart.md))

**Prerequisites**:

- Spec accepted 2026-12-29 (D1 B, D2 A).
- Plan accepted 2026-12-29 (G1). Implementation needs the maintainer's separate authorization (G2).

**Tests**: Included. The plan's Verification table names a check for each FR and SC, and the shared checks are a requirement (FR-010).

**Organization**: Setup moves both languages to v0.3.0. `create`'s new signature breaks the build, so Foundational makes rook compile on it and adds what several stories share: the two new refusals and folder classification. Then the P1 stories in spec order (US1 a new library is complete before it exists, US2 an interrupted first launch finishes), then the P2 stories (US3 deciding from inspection, US4 v0.3.0 everywhere).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies on incomplete tasks)
- **[Story]**: US1 complete before it exists, US2 interrupted first launch finishes, US3 decide from inspection and shared names, US4 v0.3.0 everywhere

## Path Conventions

- **Rust**: `crates/rook-db/src/lib.rs`, `crates/rook-db/src/library.rs`, `crates/rook-db/src/shared_checks.rs`, `crates/rook-db/tests/workout_store.rs`, `crates/rook-ffi/src/lib.rs`.
- **Swift**: `apple/Rook/Storage.swift`, `apple/Rook/RecoveryStorage.swift`, `apple/Rook/LibraryRefusal+Message.swift`, `apple/RookRecoveryTests/RecoveryTests.swift`; project in `apple/project.yml`.
- Regenerate bindings and the Xcode project with `bash scripts/build-apple.sh simulator` (pinned XcodeGen on `PATH` from `target/ci-tools/bin`, `ROOK_BUNDLE_ID=com.kafkade.rook`). Never edit generated files.
- Apple checks run on a dedicated simulator (`SIMULATOR_UDID`); check `ps` for other projects' `xcodebuild` runs first.
- Synthetic data, made-up markers and keys only.

---

## Phase 1: Setup

- [X] T001 In `Cargo.toml`, move `kafkade-crypt`, `kafkade-store` and `kafkade-testkit` to `tag = "v0.3.0"`, `version = "0.3.0"` and update the spec references in their comments (research R1). Update `Cargo.lock` with `cargo update -p kafkade-store -p kafkade-crypt -p kafkade-testkit` (the build fails until T003). (verified: `cargo update` moved kafkade-store and kafkade-testkit to v0.3.0 `#b8be6546`)
- [X] T002 [P] In `apple/project.yml`, set `KafkadeKit` to `exactVersion: 0.3.0`; resolve with `xcodebuild -resolvePackageDependencies` and stage the updated `apple/Rook.xcodeproj/project.xcworkspace/xcshareddata/swiftpm/Package.resolved` with `git add -f` (contracts/interfaces.md "Build configuration"). (verified: `xcodebuild -resolvePackageDependencies` resolved KafkadeKit 0.3.0 at b8be654; `Package.resolved` updated)

---

## Phase 2: Foundational (blocks all stories)

**Purpose**: rook builds on v0.3.0, and the shared refusals and folder classification exist in Rust, UniFFI and Swift.

- [X] T003 In `crates/rook-db/src/lib.rs` `Database::create`, call `kafkade_store::create(path, key, &app, library::PROVIDER, &library::MIGRATIONS, library::MIGRATIONS.last_step())`, keeping the following `prepare` (research R2); map the error with a temporary `LibraryRefusal::Failed` until T008. Update the doc comment. `cargo check --workspace --all-targets` passes. (verified: `cargo test -p rook-db` passed)
- [X] T004 In `crates/rook-db/src/library.rs`, add `LibraryRefusal::Unfinished` and `LibraryRefusal::CreatedNotOpened` with path-free `describe` texts, and add both to `refusal_messages_name_no_path_or_key` (data-model.md "Refusals"). (verified: `refusal_messages_name_no_path_or_key` passed)
- [X] T005 In `crates/rook-db/src/library.rs`, add `pub struct LibraryFolderContents { library_files, leftovers, unexpected }` and `pub fn library_folder_contents(database: &Path) -> Result<LibraryFolderContents, DataError>`, sorting each name of the database's folder by `kafkade_store::LibraryPaths` (data-model.md `Library folder contents.library_files`, `Library folder contents.leftovers`, `Library folder contents.unexpected`; research R7). Opens no file; a missing folder gives three empty lists; errors name no path. Re-export from `crates/rook-db/src/lib.rs`. (verified: `folder_contents_use_kafkade_stores_exact_names` passed)
- [X] T006 Add a Rust unit test in `crates/rook-db/src/library.rs` for T005: each library file name, exact leftovers made from 16 lowercase hex digits (with and without `-journal`), look-alikes (`rook.sqlite.creating-a1b2`, uppercase hex, 15 digits) reported `unexpected`, other names `unexpected`, a missing folder empty. (verified: passed; an uppercase look-alike collides with the real leftover on macOS's case-insensitive disk, so the test uses a non-hex look-alike instead)
- [X] T007 In `crates/rook-ffi/src/lib.rs`, add the two refusal variants to `LibraryRefusal` and its `From`, the `LibraryFolderContents` record and the exported `library_folder_contents(database_path: String)` (contracts/interfaces.md "Added"); in `apple/Rook/LibraryRefusal+Message.swift`, add localized messages: `.unfinished` ("This library was never finished, so rook didn't open it. It was left as it is. Restore an encrypted backup.") and `.createdNotOpened` ("rook set up your library but couldn't open it. Nothing was lost. Try again."). Regenerate with `bash scripts/build-apple.sh simulator`; `testEveryLibraryRefusalHasAMessageWithoutAPath` covers both. (verified: `cargo test -p rook-ffi` passed; bindings regenerated by `build-apple.sh simulator`; `testEveryLibraryRefusalHasAMessageWithoutAPath` passed)

**Checkpoint**: `bash scripts/check-rust.sh` passes, and the app builds for the simulator.

---

## Phase 3: User Story 1 - A new library is complete before it exists (Priority: P1) 🎯 MVP

**Goal**: Every library, first and restored, appears only at rook's creation step, and creation failures say what they left.

**Independent Test**: Interrupt creation at every point the shared checks reach; the folder holds no library file or a library at rook's last step.

- [X] T008 [US1] In `crates/rook-db/src/library.rs`, add `impl From<CreateError> for LibraryRefusal` as data-model.md "Creation outcome mapping" lists, and use it in `Database::create` in place of T003's placeholder (research R3). (verified: `cargo test -p rook-db` passed)
- [X] T009 [P] [US1] Unit test in `crates/rook-db/src/library.rs`: each `CreateError` variant (`NotCreated(AlreadyExists)`, `NotCreated(Busy)`, `Migration(InvalidSet)`, `PublishedWithoutKeyCheck(_)`, `Published(_)`) maps to its refusal. (verified: `creation_failures_say_whether_the_library_is_there` passed)
- [X] T010 [P] [US1] In `crates/rook-db/tests/workout_store.rs`, add `a_new_library_is_migrated_with_a_matching_key_check`: after `Database::create`, `kafkade_store::inspect` reports `Readable` with standing `Complete { step: last }` and key check `Matches`, and the restored path (`create_restored_with_id`) does too. (verified: `a_new_library_is_migrated_with_a_matching_key_check` passed; the exact last step stays checked by `fresh_stores_start_at_the_migration_sets_last_step`, since rook's migration set isn't visible to integration tests)
- [X] T011 [US1] In `crates/rook-db/src/shared_checks.rs`, confirm `c3_c4_an_interrupted_first_launch` passes on v0.3.0 unchanged and update its doc comment: "not found" holds until the library is linked into place (research R9). (verified: `c3_c4_an_interrupted_first_launch` passed unchanged on v0.3.0)

**Checkpoint**: US1 passes `cargo test -p rook-db` and `shared_checks`.

---

## Phase 4: User Story 2 - An interrupted first launch finishes on the next launch (Priority: P1)

**Goal**: D1 B: the single unselected library folder is resumed, creating with the saved key when none of its files is there and opening otherwise; selected libraries are never recreated.

**Independent Test**: Stop the first launch at each step, relaunch, and reach the start screen with one library and one key item, or a refusal with files unchanged.

- [X] T012 [US2] In `crates/rook-db/src/lib.rs`, add `Database::resume(path, key) -> Result<(Self, OpenNotice), DataError>`: `kafkade_store::inspect`; if `present.any_library_file()` is false, `Self::create`; otherwise `Self::open` (research R5). In `crates/rook-ffi/src/lib.rs`, export the constructor `RookEngine.resume(path, key)` setting `journal_repaired` from the notice (contracts/interfaces.md). (verified: `cargo test -p rook-db` and `-p rook-ffi` passed)
- [X] T013 [P] [US2] In `crates/rook-db/src/shared_checks.rs`, add `c3_c4_an_interrupted_first_launch_resumes`: the operation is the first launch; after every stop, the check calls `Database::resume` and requires a library at rook's last step holding no workout, with C4's scan before it (research R9, FR-010). (verified: `c3_c4_an_interrupted_first_launch_resumes` passed; the check makes the library's folder first, as the app does)
- [X] T014 [P] [US2] In `crates/rook-db/tests/workout_store.rs`, add `resume_creates_only_without_library_files_and_otherwise_opens`: empty folder → created; leftovers only → created and leftovers gone; a complete library → opened with its data; a library with the wrong key → refused, files byte-identical. (verified: `resume_creates_only_without_library_files_and_otherwise_opens` passed)
- [X] T015 [US2] In `apple/Rook/Storage.swift` `reconcile`, reorder first launch as research R6: new library id → create the library's folder → new key → save key → create → protect → selector. Regenerate bindings first (`bash scripts/build-apple.sh simulator`). (verified: `testAnExistingKeyItemIsNeverReplaced` and the recovery suite passed, 40/40)
- [X] T016 [US2] In `apple/Rook/RecoveryStorage.swift`, add `firstLaunchCandidate() throws -> StoreReference?`: the storage root holds only `stores/`, which holds exactly one entry, a real folder (not a link) whose name validates as a library id (data-model.md "First-launch candidate"). (verified: recovery suite passed)
- [X] T017 [US2] In `apple/Rook/Storage.swift` `reconcile`, before the fresh first-launch branch and only with no selector and no operation: for a candidate, call `libraryFolderContents`, then apply data-model.md "First-launch candidate" row by row (unexpected → refuse; no library files and no key → new key saved under the same id; key `notAvailableNow` → `StorageFailure.unavailable`; library files and no key → the existing missing-key recovery message), then `RookEngine.resume` through `library { … }`, protect, write the selector. A fresh first launch still requires `hasArtifacts()` to be false. (verified: `testAnInterruptedFirstLaunchFinishesOnTheNextLaunch`, `testAFirstLaunchFolderRookCantUseIsRefusedUnchanged` passed)
- [X] T018 [US2] In `apple/RookRecoveryTests/RecoveryTests.swift`, add `testAnInterruptedFirstLaunchFinishesOnTheNextLaunch` covering: folder only; folder and key; folder, key and synthetic exact-name leftovers; folder, key and a complete library made with `RookEngine.create` and no selector. Each reopens to an empty library with one folder, one key item `database.<id>` for that same id, and the selector set. (verified: passed)
- [X] T019 [US2] In `apple/RookRecoveryTests/RecoveryTests.swift`, add `testAFirstLaunchFolderRookCantUseIsRefusedUnchanged`: library files without a key, two library folders, an unexpected file in the folder, a library under a different key, and a locked Keychain (`ScriptedKeychain(read: .notAvailableNow)`); each refuses with files and Keychain unchanged and no selector. (verified: passed)
- [X] T020 [US2] In `apple/RookRecoveryTests/RecoveryTests.swift`, add `testAMissingSelectedLibraryIsNeverRecreated`: seed, close, remove the selected library's files (keep the key), reopen → `StorageFailure.recovery`, no library file created, Keychain unchanged (FR-005, SC-002). (verified: passed)
- [X] T021 [US2] In `apple/RookRecoveryTests/RecoveryTests.swift` `testAnExistingKeyItemIsNeverReplaced`, replace the "no `stores` folder" assertion: the library's folder may exist, empty of library files, with no selector (research R6, R10). (verified: passed)
- [X] T022 [US2] Add T018–T020's identities to `REQUIRED_NATIVE_TESTS` in `scripts/ci-policy.py`, and run `python3 -m unittest discover -s scripts/tests`. (verified: `python3 -m unittest discover -s scripts/tests` 47 tests OK)

**Checkpoint**: `-only-testing:RookRecoveryTests` passes on the dedicated simulator.

---

## Phase 5: User Story 3 - rook decides at launch from the shared inspection (Priority: P2)

**Goal**: `open` inspects first and refuses what rook won't accept (D2); library files and leftovers are recognised only by kafkade-store's names.

**Independent Test**: Build each state in a library folder, launch, and confirm the outcome and that only the intended files changed.

- [X] T023 [US3] In `crates/rook-db/src/lib.rs` `Database::open`, call `kafkade_store::inspect` first and, for `Database::Readable(header)`, refuse by `header.standing(&library::MIGRATIONS)` as data-model.md "Launch states for an open" lists before `kafkade_store::open`; after `open`, make the existing `MIGRATIONS.progress` check refuse `Progress::Empty` as `Unfinished` (research R4, D2). Map inspection errors through `From<OpenError>`. Rewrite the comment about first launches stopped before the schema. (verified: `cargo test -p rook-db` passed, including every existing refusal, repair and busy test)
- [X] T024 [P] [US3] In `crates/rook-db/tests/workout_store.rs`, replace `a_first_launch_stopped_before_the_schema_continues_on_the_next_open` with `a_library_with_no_rook_migrations_is_refused_unchanged`: an encrypted database with no tables made with the `raw` helper, with and without a key check, refused `Unfinished` with every file byte-identical (research R10). (verified: failed before T023 and passed after it)
- [X] T025 [P] [US3] In `crates/rook-db/tests/workout_store.rs`, add `a_library_rook_wont_accept_is_refused_before_anything_changes`: newer step, another set and an unmarked non-empty database, each refused with its refusal and every file byte-identical, including a stray journal beside one. (verified: already covered by `a_newer_step_is_refused`, `another_set_is_refused` and `an_earlier_build_library_is_refused_unchanged`, which assert every file byte-identical; they pass with T023's inspection first, so no new test was added)
- [X] T026 [US3] In `apple/Rook/RecoveryStorage.swift` `removeStore`, use `libraryFolderContents` (data-model.md `Library folder contents.unexpected` → keep the folder and refuse; `Library folder contents.library_files` and `Library folder contents.leftovers` → `remove`/`unlink` regular files only, as today). Delete `librarySuffixes`, `sharedWritePrefixes` and `isSharedWriteFile` (research R7). (verified: `testCleanupRemovesFilesSharedCreateLeftInACandidate` and the restore cleanup tests passed)
- [X] T027 [US3] In `apple/RookRecoveryTests/RecoveryTests.swift` `testCleanupRemovesFilesSharedCreateLeftInACandidate`, use exact leftover names (16 lowercase hex digits) and assert that `rook.sqlite.creating-a1b2` is kept as unexpected. (verified: passed)

**Checkpoint**: `bash scripts/check-rust.sh` and `-only-testing:RookRecoveryTests` pass.

---

## Phase 6: User Story 4 - rook runs on v0.3.0 everywhere (Priority: P2)

**Goal**: One kafkade-core release in both languages; no test-only code in Release.

**Independent Test**: The dependency report and `Package.resolved` show 0.3.0; the Release scan passes.

- [X] T028 [US4] Run `cargo tree -i kafkade-store -e normal`, `cargo tree -i kafkade-testkit -e dev` and `cargo deny check`; confirm `v0.3.0` from `?tag=v0.3.0`, the testkit dev-only and absent from `rook-ffi`, and KafkadeKit `0.3.0` in `Package.resolved`. (verified: `cargo tree` shows kafkade-store v0.3.0 and kafkade-testkit v0.3.0 (dev only, absent from rook-ffi) from `?tag=v0.3.0#b8be6546`; KafkadeKit 0.3.0 in `Package.resolved`; `cargo deny check` ok)
- [X] T029 [US4] Run `SIMULATOR_UDID=<id> bash scripts/check-apple.sh`; every native test passes and its Release scan finds no `KafkadeTestSupport` or `kafkade_testkit`. (verified: `SIMULATOR_UDID=5CC1ECE4-… bash scripts/check-apple.sh` exit 0: 73 native tests without skips, every required identity passed, Release scan clean)

---

## Phase 7: Polish & Cross-Cutting Concerns

- [X] T030 [P] Update `SECURITY.md`: creation migrates before the library appears, open inspects first, D1's resume rule and key reuse, D2's refusal, serialized launch on the `RookRepository` actor (FR-007, FR-013). (verified: SECURITY.md updated)
- [X] T031 [P] Update `docs/dependencies.md` (v0.3.0, what rook uses), the N-02 note in `docs/release-alpha.md`, and `CHANGELOG.md` `Unreleased` (an interrupted first launch now finishes; kafkade-core v0.3.0) (FR-013). (verified: docs/dependencies.md, docs/release-alpha.md and CHANGELOG.md updated)
- [X] T032 Review: no Swift list of library file names or leftover prefixes remains (`rg "creating-|kchk.tmp|librarySuffixes" apple/Rook`), every storage call stays on the `RookRepository` actor, and new messages name no path, key or id (SC-006, FR-007, FR-011). (verified: no `creating-`, `kchk.tmp` or suffix lists in `apple/Rook/`; every library call is in `Storage.swift` on the `RookRepository` actor; new messages name no path, key or id)
- [X] T033 Measure `testEmptyFirstRunHasNoFabricatedHistory` and `testExampleWorkoutPersistsAndFinishesIntoHistory` on the same simulator as spec 009 and compare (SC-005). (verified: 6.95 s → 7.00 s and 12.42 s → 12.56 s on the same simulator as spec 009, within 10%)
- [X] T034 Post the special cases found to the pilot report on kafkade/kafkade-core#25 (FR-012), after the maintainer agrees to the comment's text. (verified: approved and posted, [comment](https://github.com/kafkade/kafkade-core/issues/25#issuecomment-8209915348))
- [X] T035 Run [quickstart.md](quickstart.md) in full, including `cargo +1.91 check --workspace --all-targets --all-features --locked` and `bash scripts/check-repository.sh`. (verified: `check-rust.sh`, `cargo +1.91 check … --locked`, `cargo deny check`, `check-repository.sh` and `check-apple.sh` all passed)

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: none. T001 leaves the Rust build broken until T003.
- **Foundational (Phase 2)**: after Setup; blocks every story. T007 needs T004 and T005.
- **US1 (Phase 3)**: after Foundational.
- **US2 (Phase 4)**: after US1 (resume calls the new `create` and its mapping, T008). T015–T017 need T012's binding.
- **US3 (Phase 5)**: after Foundational; T023 changes `Database::open`, which `resume` (T012) calls, so run US3's Rust tests after T012 or before it, not during.
- **US4 (Phase 6)**: after US1–US3.
- **Polish (Phase 7)**: after US4. T034 needs the maintainer.

### Within Each Story

- Rust before UniFFI before Swift; regenerate bindings after any FFI change.
- Tests marked [P] can be written beside the implementation in the same story.

### Parallel Opportunities

- T001 and T002 (different languages).
- T009 and T010; T013 and T014; T024 and T025 (different files).
- US3's Swift task T026–T027 can proceed alongside US2's Swift tasks only if they don't both edit `RecoveryStorage.swift` at once; prefer sequential.
- T030 and T031.

## Parallel Example: User Story 2

```bash
Task: "c3_c4_an_interrupted_first_launch_resumes in crates/rook-db/src/shared_checks.rs"
Task: "resume_creates_only_without_library_files_and_otherwise_opens in crates/rook-db/tests/workout_store.rs"
```

## Implementation Strategy

### MVP First (User Story 1)

1. Setup and Foundational: rook builds and runs on v0.3.0 with libraries created migrated.
2. US1: mapping and tests. **Stop and validate** with `bash scripts/check-rust.sh`.

### Incremental Delivery

1. US2 fixes the stranded first launch: the user-visible gain.
2. US3 removes rook's own names and adds D2.
3. US4 and Polish close the evidence and documentation.

## Completion rules

- Tick a task only after its check passes, and note the evidence on the task
  line, for example `- [x] T012 … (verified: cargo test -p core passed)`.
- If the implementation contradicts the plan, stop and propose a revision for
  the plan's "Revisions" section instead of changing the design silently.
- Follow the repository's Git policy. Never commit: when a phase of tasks is
  done, stage it and propose a commit as `/speckit-git-commit` describes.

## Phase 8: Verification and documentation

- [X] TV01 Fill the plan's Verification table with each command, result, and evidence (verified: Verification table filled; FR-012 and SC-004 recorded after #165 merged)
- [X] TV02 Update directly related documentation and the changelog's Unreleased section (verified: T030, T031)
- [X] TV03 Update the release contract or issue checklists only as far as the evidence supports (verified: release contract N-02 note added; tracking issue #166, roadmap #97 updated)
