---
description: "Task list for spec 009: adopt kafkade-core v0.2.1"
---

# Tasks: Adopt kafkade-core v0.2.1: KafkadeKit and the shared checks

**Input**: Design documents from `specs/009-kafkade-core-v021/` ([plan](plan.md), [spec](spec.md), [research](research.md), [data model](data-model.md), [contract](contracts/interfaces.md), [quickstart](quickstart.md))

**Prerequisites**:

- Spec accepted 2026-12-28 (D1 A, D2 A, D3 A).
- Plan accepted and implementation authorized 2026-12-28 by the maintainer running `/speckit-implement` (G1, G2). G3 (version check covers rook on v0.2.1) is a maintainer check.

**Tests**: Included. The plan's Verification table names a check for each FR and SC, and the shared checks are themselves a requirement (FR-008).

**Organization**: Setup moves both languages to v0.2.1. Foundational work gives every library an id, the `stores/<library_id>/` layout and the access group, because the Keychain, protection and shared-check stories all need them. Then the P1 stories in spec order (US1 Keychain, US2 protection and cover, US3 shared checks), then US4 (P2).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies on incomplete tasks)
- **[Story]**: US1 shared Keychain, US2 shared protection and cover, US3 shared checks, US4 v0.2.1 everywhere

## Path Conventions

- **Rust**: `crates/rook-db/src/` (incl. the new `shared_checks.rs`), `crates/rook-db/tests/workout_store.rs`, `crates/rook-ffi/src/lib.rs`.
- **Swift**: `apple/Rook/`, `apple/RookRecoveryTests/`, `apple/RookUITests/`; project in `apple/project.yml`.
- Regenerate bindings and the Xcode project with `bash scripts/build-apple.sh simulator` (pinned XcodeGen on `PATH` from `target/ci-tools/bin`). Never edit generated files.
- Synthetic data, made-up markers and keys only.

---

## Phase 1: Setup

- [X] T001 In `Cargo.toml`, move `kafkade-crypt` and `kafkade-store` to `tag = "v0.2.1"`, `version = "0.2.1"`, and add `kafkade-testkit` from the same tag; in `crates/rook-db/Cargo.toml` add `kafkade-testkit` and rusqlite's `hooks` feature under `[dev-dependencies]` only (research R1, R7). Run `cargo check --workspace` once to update `Cargo.lock`, then `cargo deny check`. (verified: `cargo tree` shows kafkade-store and kafkade-testkit (dev) at v0.2.1 from 317929b; `cargo deny check` ok)
- [X] T002 In `apple/project.yml`, add the `KafkadeKit` package (`url: https://github.com/kafkade/kafkade-core`, `exactVersion: 0.2.1`) and give the `Rook` target the `KafkadeKeychain` and `KafkadeProtection` products only (contracts/interfaces.md "Build configuration"). (verified: `xcodebuild -resolvePackageDependencies` resolved KafkadeKit 0.2.1 at 317929b)
- [X] T003 In `apple/project.yml`, give `Rook` an entitlements file (`apple/Rook/Rook.entitlements`) with `keychain-access-groups: ["$(AppIdentifierPrefix)$(ROOK_BUNDLE_ID)"]`, and an Info.plist key `RookKeychainAccessGroup` with the same value, keeping today's generated keys (research R4; data-model.md "Device key item" `Access group`). (verified: XcodeGen writes `apple/Rook/Info.plist` and `apple/Rook/Rook.entitlements`; versions come from the build settings)
- [X] T004 Regenerate with `bash scripts/build-apple.sh simulator`; in `.gitignore` re-include only `apple/Rook.xcodeproj/project.xcworkspace/xcshareddata/swiftpm/Package.resolved`, and in `scripts/ci-policy.py` `check_files` allow exactly that path (with a test in `scripts/tests/test_ci_policy.py`); stage it with `git add -f`. (verified: committed with `git add -f` per the conventions, not a `.gitignore` exception; `ci-policy.py files` passes; policy tests pass)
- [X] T005 Prove research R4's risk first: on the dedicated simulator, a throwaway XCTest in `apple/RookRecoveryTests/RecoveryTests.swift` reads `RookKeychainAccessGroup` from the bundle and saves, reads and deletes a `KafkadeKeychain` item under it. Record the expanded group (prefix or none) in the plan's Revisions before continuing. (verified: `testTheInfoPlistAccessGroupKeepsASharedKeychainItem` passed; the group expands to 27 characters locally; kept as a permanent test)

---

## Phase 2: Foundational (blocks all stories)

**Purpose**: Every library has a library id and lives in `stores/<library_id>/`, chosen through the selector from first launch on.

- [X] T006 In `crates/rook-db/src/library.rs` add `new_library_id()` wrapping `kafkade_crypt::LibraryId::generate`, and export it from `crates/rook-ffi/src/lib.rs` as `new_library_id() -> Result<Vec<u8>, RookError>` (contracts/interfaces.md), with a Rust test that ids are 16 bytes and differ. (verified: `new_library_id_is_sixteen_random_bytes` passes in `check-rust.sh`)
- [X] T007 In `apple/Rook/RecoveryStorage.swift`, replace `StoreReference { generation, keyGeneration }` and `.legacy` with `{ library }`, validated as data-model.md `StoreReference.library` and "Library id"; `database(_:)` always returns `stores/<library>/rook.sqlite`. (verified: `testStoreReferencesNameALibraryByItsSixteenByteID`; recovery suite 33/33)
- [X] T008 In `apple/Rook/RecoveryStorage.swift`, validate data-model.md `RestoreOperation.target` (a library id different from `selectedBefore`, `original` and every `obsolete` entry), keeping `RestoreOperation.id` as the UUID receipt; drop the `target.generation == id` rule. (verified: `testMetadataRejectsUnknownOversizedAndSymlinkedState`, recovery suite)
- [X] T009 In `apple/Rook/RecoveryStorage.swift`, make `hasArtifacts` count root `rook.sqlite*` files left by earlier builds, as data-model.md "Files" says, and make `removeStore` work for library-id folders only. (verified: `testRootLibraryFilesFromEarlierBuildsChangeNeitherFilesNorKeychain`, `testCleanupRemovesFilesSharedCreateLeftInACandidate`)
- [X] T010 In `apple/Rook/Storage.swift`, rewrite first launch in `reconcile` to research R2's order: library id and key, save the key item, create `stores/<id>/` and the library, protect the folder (US2 wiring lands in T021), write the selector. Remove every `.legacy` path in `reconcile`, `openSelected`, `restore` and `cleanup`; restore targets get a new library id from `newLibraryId()`. (verified: recovery suite and the seven interrupted-restore UI tests. First launch now writes the selector through the metadata checkpoints, so tests and the UI-test boundary arm their failure points only after seeding (`RookRepository.testBoundaryArmed`). With no library selected, an interrupted restore after corrupt metadata reports `needsRecovery`, and the failed candidate's key goes on the retry: `testARetryAfterCorruptMetadataRemovesTheFailedCandidatesKey`)
- [X] T011 Update `apple/RookRecoveryTests/RecoveryTests.swift` and `apple/RookUITests/RookUITests.swift` for the new references and layout (every `.legacy`, `stores/<uuid>` and `rook.sqlite`-at-root assumption), keeping each test's intent; add a test that an earlier root `rook.sqlite` leads to the restore prompt and stays untouched. (verified: recovery tests use the selected library throughout; an earlier build's root `rook.sqlite`, `.kchk` or journal leads to a refusal with files and Keychain unchanged: `testRootLibraryFilesFromEarlierBuildsChangeNeitherFilesNorKeychain`. RookUITests needed no path changes)
- [X] T012 Run `bash scripts/check-rust.sh` and `-only-testing:RookRecoveryTests` on the dedicated simulator; both pass. (verified: `bash scripts/check-rust.sh` passed; `-only-testing:RookRecoveryTests` 33 tests passed on the dedicated simulator)

**Checkpoint**: The new layout works end to end with rook's existing Keychain code.

---

## Phase 3: User Story 1 - The key is kept by the shared Keychain code (Priority: P1) 🎯 MVP

**Goal**: `KafkadeKeychain` keeps the device key as `database.<library_id>`, and each outcome maps as the data model says.

**Independent Test**: Fresh install, log, relaunch; the app's Keychain holds one `database.<id>` item in rook's service.

- [X] T013 [P] [US1] In `apple/RookRecoveryTests/RecoveryTests.swift`, add `testTheKeyIsKeptByTheSharedKeychainUnderTheLibraryID` (one item per library, named after the selector's library id, none for removed libraries: SC-001) and a test that an existing item makes first launch refuse without replacing it (FR-004). (verified: `testTheKeyIsKeptByTheSharedKeychainUnderTheLibraryID`, `testAnExistingKeyItemIsNeverReplaced`)
- [X] T014 [US1] In `apple/Rook/Storage.swift`, rewrite `DeviceKey` as an adapter over `SystemKeychain` and `KeychainItem.databaseKey` (data-model.md "Device key item" `Service`, `Name`, `Access group`, `Availability`, `Face ID`, `Contents`), reading the group from `RookKeychainAccessGroup` once and failing startup if it's missing; save with `replacing: false`. (verified: `testTheInfoPlistAccessGroupKeepsASharedKeychainItem`, recovery suite)
- [X] T015 [US1] Map every `KafkadeKeychain` result as data-model.md "Keychain outcomes" lists, in `apple/Rook/Storage.swift`; `notAvailableNow` becomes `StorageFailure.unavailable`, never a missing key (FR-003). (verified: `testALockedKeychainIsNeverAMissingKey`)
- [X] T016 [US1] Keep the Debug-only fixture helpers (`fixtureAccounts`, `removeFixtureAccounts`, `saveInvalidFixture`) in `apple/Rook/Storage.swift` on SecItem queries limited to test ids, now matching `database.<id>` names under the access group (research R3). (verified: `fixtureItems(service:)`, `removeFixtureItems(service:)`, `saveInvalidFixture(_:service:)` are `#if DEBUG` and refuse non-test services; used by the recovery suite)
- [X] T017 [US1] Delete keys in `cleanup` and restore retries through the adapter's `delete` (research R8); a `failed` delete is a cleanup warning. (verified: `testEveryRestoreMakesANewLibraryWithANewKey` (one key left), `testARetryAfterAnUnreadableCandidateRemovesThatCandidatesKey`; a failed delete throws inside `cleanup`, which `reconcile` reports as a cleanup warning)
- [X] T018 [US1] Run `-only-testing:RookRecoveryTests` and the seven `testInterruptedRestore…` UI tests; both pass. (verified: `-only-testing:RookRecoveryTests` passed; the seven `testInterruptedRestore…` UI tests passed, 7/7)
- [X] T018a [US1] In `apple/RookRecoveryTests/RecoveryTests.swift`, add `testALockedKeychainIsNeverAMissingKey`: inject a `KeychainStore` double whose `read` returns `.notAvailableNow`, and assert opening reports "unavailable", offers no restore, and creates nothing (FR-003). (verified: `testALockedKeychainIsNeverAMissingKey` passes with a `ScriptedKeychain` double)

---

## Phase 4: User Story 2 - The library's folder is protected by the shared code (Priority: P1)

**Goal**: `KafkadeProtection` protects, excludes and reads back each library folder, and draws the app-switcher cover.

**Independent Test**: After create and restore, `FileProtector.inspect` reports every entry excluded (and the class on hardware); backgrounding shows rook's cover.

- [X] T019 [P] [US2] In `apple/RookRecoveryTests/RecoveryTests.swift`, add a test that reads `FileProtector().inspect` for the selected library folder after first launch and after a restore: every entry excluded; class asserted on hardware only (`#if !targetEnvironment(simulator)`). (verified: `testEveryLibraryFolderIsProtectedAndKeptOutOfBackups`; class asserted only on hardware, #36)
- [X] T020 [US2] In `apple/Rook/Storage.swift` / `apple/Rook/RecoveryStorage.swift`, add `protectLibrary(folder)` per data-model.md "Protection outcomes": `protect(_:with: .complete)`, `excludeFromBackup`, then `inspect`, refusing on any mismatch with a fixed message; also protect `Rook/` itself for the metadata files. (verified: `RecoveryFiles.protectLibraries()` protects and excludes `Rook/` recursively, then inspects and refuses on a mismatch; `testEveryLibraryFolderIsProtectedAndKeptOutOfBackups`)
- [X] T021 [US2] Call `protectLibrary` after creating a library (first launch, restore candidate) and after every open in `openSelected`; remove `RecoveryFiles.protect`, `protectKeyCheck` and per-file protection calls (FR-005). (verified: called in `location()`, after first launch, after every `openSelected` and after a restore candidate is prepared; `RecoveryFiles.protect`/`protectKeyCheck` removed; `testAMissingKeyCheckIsRewrittenAndProtectedOnOpen`)
- [X] T022 [US2] In `apple/Rook/Theme.swift` and `apple/Rook/RookApp.swift`, move today's cover design into `RookCoverView` and draw it with `coverWhenInactive { RookCoverView() }` on the root and in `rookPrivacyCover()`; `model.privacyCover` keeps driving storage and restore behaviour only (research R6, FR-006). (verified: `RookCoverView` in `Theme.swift`; `RookRoot` and `rookPrivacyCover()` use `coverWhenInactive { RookCoverView() }`; the sheets now show the same cover as the root)
- [X] T023 [US2] In `apple/RookUITests/RookUITests.swift`, add `testTheAppSwitcherShowsRooksCover`: background the app with a workout open and assert the cover's text is shown and the workout isn't (FR-006); then run it, `-only-testing:RookRecoveryTests` and the accessibility audits. (verified: `testTheAppSwitcherShowsRooksCover` passes: Notification Center makes the scene inactive and both the root and the presented workout show the cover; XCUITest still lists a hidden List's rows, so hiding is kafkade-core's own `CoverTests`; pilot report)

---

## Phase 5: User Story 3 - rook passes the shared checks (Priority: P1)

**Goal**: C1–C4 run in rook's Rust tests on rook's library journeys.

**Independent Test**: `cargo test -p rook-db shared_checks` passes, and fails when a marker or key is planted on purpose.

- [X] T024 [US3] In `crates/rook-db/src/lib.rs`, add a `#[cfg(test)]` way to install a progress handler on a `Database`'s connection that calls `kafkade_testkit::interrupt::tick()`. (verified: `shared_checks::TICKS` makes `Database::prepare` install the progress handler; 265 ticks per save)
- [X] T025 [US3] Create `crates/rook-db/src/shared_checks.rs` (`#[cfg(test)]`, declared from `lib.rs`) with C1/C2 at rest: create a library, log and finish a workout with a made-up marker in exercise names and notes, restore a backup into a second library, then `Scan` the folder with the marker and made-up keys (research R7). (verified: `c1_c2_nothing_readable_and_no_key_at_rest`, including the exported backup file)
- [X] T026 [US3] In `crates/rook-db/src/shared_checks.rs`, add C2 for texts: every `DataError`/`LibraryRefusal` message rook-db can produce through `secrecy::check` with the made-up keys. (verified: `c2_no_key_in_error_text` over every refusal and each journey error)
- [X] T027 [US3] In `crates/rook-db/src/shared_checks.rs`, add C3/C4 `Interruption`s for first launch (create, migrate), opening, one save (`update_set` completing a set) and restoring into a new library, with points around each commit, ticks on rook's connection, `expect_points`/`expect_ticks`, and a check that reopens with `Database::open` and accepts open, needs repair, or the expected refusal. (verified: `c3_c4_an_interrupted_first_launch`, `_open`, `_save`, `_restore_into_a_new_library`; restore reads the archive from the original instead of decrypting, so each run stays fast; six checks in about 4 s)
- [X] T028 [US3] Prove the checks bite: temporarily plant the marker in a library file and a key in a message, confirm the tests fail, restore, and note it on these tasks. (verified 2026-12-28, then reverted: a marker in `planted.txt` failed C1 ("planted.txt: marker 1"); the key in hex in a message failed C2 (`Leak { form: Hex }`); plaintext written during a save failed C4 ("1 findings"); a check rejecting tick stops failed at tick 66 of 265)

---

## Phase 6: User Story 4 - rook runs on v0.2.1 everywhere (Priority: P2)

**Goal**: One kafkade-core version on both sides, nothing test-only in the app.

**Independent Test**: The dependency report and the committed `Package.resolved` show 0.2.1; the Release scan finds no test-only kafkade code.

- [X] T029 [US4] In `scripts/check-apple.sh`, extend the Release binary scan to fail on `KafkadeTestSupport` or `kafkade_testkit` (SC-006). (verified: `scripts/check-apple.sh` scans both Release binaries for `KafkadeTestSupport|kafkade_testkit`)
- [X] T030 [US4] Check `cargo tree -p rook-db -i kafkade-store`, `-e dev -i kafkade-testkit`, and the committed `Package.resolved`: all 0.2.1 from the tag (FR-001). (verified: `cargo tree` shows kafkade-store and kafkade-testkit v0.2.1 `?tag=v0.2.1#317929b4`, testkit only under `[dev-dependencies]` and absent from rook-ffi's normal graph; `Package.resolved` pins KafkadeKit 0.2.1 at 317929b)

---

## Phase 7: Polish & Cross-Cutting Concerns

- [X] T031 [P] Update `SECURITY.md` (Keychain items, access group, folder protection, cover, shared checks, layout) and `docs/dependencies.md` (versions, KafkadeKit, testkit dev-only) (FR-011). (done: SECURITY.md (layout, Keychain items and group, folder protection, cover, shared checks) and docs/dependencies.md (0.2.1, KafkadeKit, testkit dev-only, `Package.resolved`))
- [X] T032 [P] Add a note to `docs/adr/0001-select-encrypted-store-generations.md` that generations are now library ids in `stores/<library_id>/` (plan "Architecture decisions"). (done)
- [X] T033 [P] Add research R9's special cases and anything new to the pilot report on kafkade/kafkade-core#25 (FR-010). (done: https://github.com/kafkade/kafkade-core/issues/25#issuecomment-8177015679)
- [X] T033a Register every new native test (T005 if kept, T011, T013, T018a, T019, T023) in `REQUIRED_NATIVE_TESTS` in `scripts/ci-policy.py`, and remove T005's test if it was only a probe. (done: six new tests registered, three renamed; the T005 test is kept as the entitlement check; `scripts/tests` 47 passed)
- [X] T034 Review for FR-003/FR-005/SC-006: no SecItem calls outside the Debug fixtures and no rook file-protection code for libraries remain in `apple/Rook/`. (verified: SecItem calls only in `DeviceKey`'s `#if DEBUG` fixture helpers; no `protectionKey`/`isExcludedFromBackup`/`setResourceValues` in `apple/Rook/`)

## Completion rules

- Tick a task only after its check passes, and note the evidence on the task
  line, for example `- [x] T012 … (verified: cargo test -p core passed)`.
- If the implementation contradicts the plan, stop and propose a revision for
  the plan's "Revisions" section instead of changing the design silently.
- Follow the repository's Git policy. Never commit: when a phase of tasks is
  done, stage it and propose a commit as `/speckit-git-commit` describes.

## Phase 8: Verification and documentation

- [X] TV01 Fill the plan's Verification table with each command, result, and evidence, including `SIMULATOR_UDID=<udid> bash scripts/check-apple.sh`, `cargo deny check`, and the launch-time comparison against spec 008 (SC-004) (done: plan Verification filled; SC-002 waits for the pull request's CI)
- [X] TV02 Update directly related documentation and the changelog's Unreleased section (a `Changed` entry: keys and folder protection through kafkade-core's shared Swift code; libraries from earlier test builds need a backup restore) (done: CHANGELOG Unreleased › Changed, SECURITY.md, docs/dependencies.md, ADR 0001)
- [X] TV03 Update the release contract or issue checklists only as far as the evidence supports (`docs/release-alpha.md` N-02, #158, kafkade/kafkade-core#26) (done: `docs/release-alpha.md` N-02 note; #158 and kafkade/kafkade-core#26 are updated when the PR merges, as with #151)

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (1)**: T001–T004 in any order; T005 after T002–T004, and before anything relies on the access group.
- **Foundational (2)**: after Setup; T006 → T007 → T008, T009 → T010 → T011 → T012. Blocks every story.
- **US1 (3)**: after Foundational. **US2 (4)**: after Foundational; T021 completes T010's protection step. **US3 (5)**: after T006 only (Rust); can run beside US1 and US2. **US4 (6)**: after Setup.
- **Polish (7)** and **Verification (8)**: after the stories they describe.

### User Story Dependencies

- US1 and US2 touch `Storage.swift`; run them one after the other.
- US3 is Rust-only and independent of US1/US2.
- US4 is independent.

### Parallel Opportunities

- T013 and T019 (tests) beside their stories' implementation planning.
- All of US3 beside US1/US2.
- T029–T030 any time after Setup; T031–T033 together.

---

## Parallel Example: User Story 3 beside User Story 1

```bash
Task: "C1/C2 at rest in crates/rook-db/src/shared_checks.rs"
Task: "DeviceKey adapter over KafkadeKeychain in apple/Rook/Storage.swift"
```

---

## Implementation Strategy

### MVP First

Setup, T005's proof, Foundational, then US1: rook on v0.2.1 with shared keys and the new layout.

### Incremental Delivery

One pull request: the layout, Keychain naming and protection change together, and a build between
them would strand keys. Stage and propose a commit after each phase; run the full
`scripts/check-apple.sh` before the pull request.
