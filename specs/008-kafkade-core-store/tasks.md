---
description: "Task list for spec 008: adopt kafkade-core's shared store and keys"
---

# Tasks: Adopt kafkade-core's shared store and keys

**Input**: Design documents from `specs/008-kafkade-core-store/` ([plan](plan.md), [spec](spec.md), [research](research.md), [data model](data-model.md), [contract](contracts/ffi.md), [quickstart](quickstart.md))

**Prerequisites**:

- Spec accepted 2026-12-27 (D1 = A, D2 = A, D3 = B, by the maintainer's rule that the shared standard wins).
- Plan: **not yet accepted** (gate G1). These tasks were generated when the maintainer ran `/speckit-tasks` but the acceptance hasn't been recorded. Confirm G1 before relying on them.
- Implementation: **not yet authorized** (gate G3). G2 (version check covers rook) is a maintainer check.

**Tests**: Included. The plan's Verification table names a check for every FR and SC, and `AGENTS.md` requires encryption and recovery tests against wrong or missing keys and interruptions, and binding checks from both languages.

**Organization**: Setup and the shared library layer come first, because every story opens or creates a library through them. Then the P1 stories (US1 open and create, US2 refusals), then the P2 stories (US3 key-check repair, US4 restore).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies on incomplete tasks)
- **[Story]**: US1 open through shared code, US2 refusals explained and kept, US3 key check repairs itself, US4 restore into a new library (from spec.md)

## Path Conventions

- **Rust**: `crates/rook-db/src/library.rs` (new), `crates/rook-db/src/lib.rs` (its `tests` module), `crates/rook-db/tests/workout_store.rs`, `crates/rook-ffi/src/lib.rs`.
- **Swift**: `apple/Rook/`, `apple/RookKit/`, `apple/RookRecoveryTests/`, `apple/RookUITests/`.
- **Generated bindings** under `apple/RookKit/Sources/` and the Xcode project are regenerated with `bash scripts/build-apple.sh simulator`, never edited.
- Test libraries use synthetic keys and data only.

---

## Phase 1: Setup

- [ ] T001 In `Cargo.toml`, add `kafkade-crypt` and `kafkade-store` to `[workspace.dependencies]` from `https://github.com/kafkade/kafkade-core`, `tag = "v0.2.0"`, `version = "0.2.0"`, and change the workspace `rusqlite` feature from `bundled-sqlcipher-vendored-openssl` to `bundled-sqlcipher` (research R1, R2).
- [ ] T002 In `crates/rook-db/Cargo.toml`, depend on `kafkade-crypt` and `kafkade-store` with feature `sqlcipher`, and add a `[target.'cfg(not(target_vendor = "apple"))'.dependencies]` `rusqlite` entry with `bundled-sqlcipher-vendored-openssl` (research R2). Run `cargo check --workspace` once to update `Cargo.lock`, then confirm `cargo tree -p rook-db -i openssl-sys --target aarch64-apple-ios` finds nothing.
- [ ] T003 [P] In `apple/RookKit/Package.swift`, add `.linkedFramework("Security")` and `.linkedFramework("CoreFoundation")` to `RookKit`'s linker settings; add `-framework CoreFoundation` to the `OTHER_LDFLAGS` that link `rook_ffi` in `apple/project.yml` only if the build reports missing symbols (research R3).
- [ ] T004 Run `cargo deny check` and confirm the Git source, its tag rule and the new crates' licenses pass (FR-001).

---

## Phase 2: Foundational (blocks all stories)

**Purpose**: One place in Rust that creates, opens and migrates a library through the shared code, and a binding that exposes it.

- [ ] T005 Create `crates/rook-db/src/library.rs` and declare it from `crates/rook-db/src/lib.rs`. It holds rook's `AppId` (`rook`), the provider chosen with `cfg(target_vendor = "apple")` (research R2), and the migration set `rook` with step 1 `initial_schema`: today's schema 12 creation SQL from `open_with_mode`'s `schema == 0` arm, without `BEGIN`, `COMMIT` or `user_version` (research R5; data-model.md "Schema marking").
- [ ] T006 In `crates/rook-db/src/library.rs`, define `LibraryRefusal` and its conversion from `kafkade_store::OpenError` and `kafkade_store::StoreError` exactly as data-model.md "Refusals" maps them, and add `DataError::Library(LibraryRefusal)` in `crates/rook-db/src/lib.rs` with a message that names the result only (FR-012).
- [ ] T007 In `crates/rook-db/src/library.rs`, define `OpenNotice` with data-model.md `OpenNotice.journal_repaired` and `OpenNotice.key_check_repaired`.
- [ ] T008 In `crates/rook-db/src/lib.rs`, replace `Database::open`, `Database::open_existing` and `open_with_mode` with `Database::create(path, &DatabaseKey)` and `Database::open(path, &DatabaseKey) -> (Database, OpenNotice)` (research R4): call the shared `create` or `open` (with `Repair::AllowIfKeyCheckMatches`), set the connection settings rook uses today (`foreign_keys`, `temp_store`, `journal_mode = DELETE`, `synchronous = FULL`, busy timeout 3 s), run the migration set, and only then repair a key check in state `NeedsRepair`, ignoring a failed repair. A runner refusal closes the library without writing. Read `restore_receipt` as today.
- [ ] T009 In `crates/rook-db/src/lib.rs`, remove `SCHEMA_VERSION` and the other schema constants, `migrate_exercise_catalog`, `migrate_entered_units`, `migrate_routine_layout`, `bump_schema`, the `before_migration_commit` hooks, and every test that builds or migrates an older schema (D1, FR-011, FR-015). Keep archive parsing of versions 1 to 10 unchanged (plan, "Migrations and compatibility").
- [ ] T010 In `crates/rook-db/src/lib.rs`, make `create_restored_with_id` create through `Database::create`, then import the archive and write the receipt in one transaction as today. Point the remaining tests in `crates/rook-db/src/lib.rs` and `crates/rook-db/tests/workout_store.rs` at `Database::create` and `Database::open` with synthetic `DatabaseKey`s, replacing raw `PRAGMA key` fixtures.
- [ ] T011 In `crates/rook-ffi/src/lib.rs`, add per contracts/ffi.md: `new_device_key()`, constructors `RookEngine::create` and `RookEngine::open` (32-byte check before any file is touched, key bytes zeroized), `journal_repaired()`, the `uniffi::Enum` `LibraryRefusal`, and `RookError::Library { refusal }` mapped from `DataError::Library`. Remove `RookEngine::new` and `RookEngine::open_existing`.
- [ ] T012 Run `bash scripts/check-rust.sh` and `cargo +1.91 check --workspace --all-targets --all-features --locked`; both pass on macOS (CommonCrypto).

**Checkpoint**: Rust builds and tests through the shared code; Swift doesn't compile yet.

---

## Phase 3: User Story 1 - My workouts open as before, through the shared code (Priority: P1) 🎯 MVP

**Goal**: Every launch creates or opens the library through kafkade-core, with a key from kafkade-crypt, and nothing visible changes.

**Independent Test**: Fresh install, log a workout, force-quit, relaunch: workout and rest deadline intact; the folder holds `rook.sqlite` and `rook.sqlite.kchk`, and no workout text appears outside the database.

### Tests for User Story 1

- [ ] T013 [P] [US1] In the `tests` module of `crates/rook-db/src/library.rs`, add `provider_is_commoncrypto_on_apple` (FR-002).
- [ ] T014 [P] [US1] In `crates/rook-db/tests/workout_store.rs`, add `creating_writes_a_matching_key_check` (FR-005; data-model.md "Library files") and `no_workout_text_in_any_library_file`, which logs a synthetic workout with a distinctive exercise name and note and searches the database, its journal during a write, and the key check (SC-005).
- [ ] T015 [P] [US1] In `apple/RookKit/Tests/RookKitTests/EngineTests.swift`, move every test to `RookEngine.create` and `RookEngine.open`, and add `testDeviceKeyComesFromTheSharedCode` (32 bytes; two calls differ) (FR-004, SC-003).

### Implementation for User Story 1

- [ ] T016 [US1] In `apple/Rook/Storage.swift`, make `DeviceKey.generate()` call `newDeviceKey()` and drop `SecRandomCopyBytes`, keeping the Keychain service, accounts and accessibility as data-model.md "Device key" lists them (FR-004).
- [ ] T017 [US1] In `apple/Rook/Storage.swift`, create the first library with `RookEngine.create` (key saved first, as today) and open with `RookEngine.open` in `openSelected` (FR-001, FR-003).
- [ ] T018 [US1] In `apple/Rook/Storage.swift` and `apple/Rook/RecoveryStorage.swift`, call `protect` on `rook.sqlite.kchk` wherever it is called on the database (research R8; data-model.md "Library files").
- [ ] T019 [US1] Update the remaining Swift callers of the removed constructors, `apple/Rook/AppModel.swift` (Debug restore source) and `apple/RookRecoveryTests/RecoveryTests.swift`, to `RookEngine.create`.
- [ ] T020 [US1] Run `bash scripts/build-apple.sh simulator` and `swift test --package-path apple/RookKit` as `scripts/check-apple.sh` does; RookKit tests pass.

**Checkpoint**: The app runs on the shared code. US2 to US4 refine failure handling and restore.

---

## Phase 4: User Story 2 - A library that won't open is explained and kept (Priority: P1)

**Goal**: Each refusal names its likely cause and next step, and changes nothing.

**Independent Test**: For each reachable vault-format row, run the case with synthetic libraries and confirm the message and byte-identical files and Keychain.

### Tests for User Story 2

- [ ] T021 [P] [US2] In `crates/rook-db/tests/workout_store.rs`, add one test per reachable row in data-model.md "Refusals": `refusal_l3_wrong_provider` (open with the other provider), `refusal_l4_missing_database`, `refusal_l5_empty_file`, `refusal_l6_plain_sqlite`, `refusal_l7_wrong_key`, `refusal_l8_damaged_page`, `refusal_l9_damaged_without_key_check`, `refusal_l15_busy`, `refusal_l16_already_exists`, each asserting the `LibraryRefusal` and unchanged file bytes and names (FR-006, FR-007, SC-001, SC-002).
- [ ] T022 [P] [US2] In `crates/rook-db/tests/workout_store.rs`, add `a_hot_journal_is_repaired_when_the_key_check_matches` (L13, `OpenNotice.journal_repaired`) and `a_hot_journal_is_kept_without_a_matching_key_check` (L14, files unchanged) (FR-008).
- [ ] T023 [P] [US2] In `crates/rook-db/tests/workout_store.rs`, add `an_earlier_build_library_is_refused_unchanged` (a library made with today's raw-key path and `user_version` 12, no key check written), `a_newer_step_is_refused` and `another_set_is_refused` (FR-011).
- [ ] T024 [P] [US2] In the `tests` module of `crates/rook-db/src/library.rs`, add `refusal_messages_name_no_path_or_key`, covering every `LibraryRefusal` (FR-012).

### Implementation for User Story 2

- [ ] T025 [US2] Create `apple/Rook/LibraryRefusal+Message.swift` with the messages in contracts/ffi.md "User-facing messages", as localizable strings; regenerate the Xcode project with `bash scripts/build-apple.sh simulator`.
- [ ] T026 [US2] In `apple/Rook/Storage.swift`, turn `RookError.Library` into `StorageFailure.recovery` with that message, retry `Busy` once after a short wait, and never create, delete or replace a file or key on any refusal (FR-006, FR-007).
- [ ] T027 [US2] In `apple/Rook/Storage.swift` `reconcile`, append the repaired-journal note from contracts/ffi.md to `result.warnings` when `journal_repaired()` is true (FR-008; data-model.md `OpenNotice.journal_repaired`).
- [ ] T028 [P] [US2] In `apple/RookRecoveryTests/RecoveryTests.swift`, add a test that every `LibraryRefusal` case has a non-empty message without a path, and extend `testMissingAndInvalidKeyRecoveryRetainsOriginalUntilReopen` to assert the new messages and unchanged files.

**Checkpoint**: Every failure from safe opening reaches the person with a cause and a next step.

---

## Phase 5: User Story 3 - A library that opens fixes its own key check (Priority: P2)

**Goal**: A missing or mismatched key check is rewritten after a successful open; a newer one is left alone.

**Independent Test**: Delete or corrupt the key check of a working library, relaunch: it opens and the key check matches again.

- [ ] T029 [P] [US3] In `crates/rook-db/tests/workout_store.rs`, add `a_missing_or_wrong_key_check_is_repaired_on_open` (L10; `OpenNotice.key_check_repaired` true and the key check matches afterwards) and `a_newer_key_check_is_left_alone` (L11; bytes unchanged) (FR-009).
- [ ] T030 [US3] In `apple/Rook/Storage.swift`, call `protect` on the key check after an open, so a repaired key check gets complete protection and backup exclusion (research R8).
- [ ] T031 [P] [US3] In `apple/RookRecoveryTests/RecoveryTests.swift`, add a test that removes `rook.sqlite.kchk`, reopens through `Storage`, and finds it rewritten and protected.

---

## Phase 6: User Story 4 - Restore makes a new library beside the current one (Priority: P2)

**Goal**: Every restore creates a new library with a new key; in-place restore and key reuse are gone.

**Independent Test**: Restore over a library with data, interrupting at every checkpoint; each prepared library has its own new key and key check, and the current one is untouched until the switch.

### Implementation for User Story 4

- [ ] T032 [US4] In `crates/rook-db/src/lib.rs` and `crates/rook-ffi/src/lib.rs`, remove `restore_backup`, `restore_backup_with_id` and `create_restored` (without id), and their tests (contracts/ffi.md "Removed"; D3).
- [ ] T033 [US4] In `apple/Rook/Storage.swift` `restore`, remove the transaction branch: the target is always `StoreReference(generation: id, keyGeneration: id)` with a key from `DeviceKey.generate()`, saved at the existing `key.beforeSave`/`key.afterSave` checkpoints (research R7; FR-010).
- [ ] T034 [US4] In `apple/Rook/RecoveryStorage.swift`, remove data-model.md `RestoreOperation.mode`, and make `removeStore` allow and remove `rook.sqlite.kchk` and `rook.sqlite.kchk.tmp-*` with the database and its journals (data-model.md "Library files").
- [ ] T035 [US4] In `apple/Rook/AppModel.swift`, remove `ROOK_RESTORE_TEST_MODE`; in `apple/RookUITests/RookUITests.swift`, remove `testInterruptedRestoreAfterTransactionCommitOpensCommittedStore` and the `transaction` parameter; in `scripts/ci-policy.py`, remove its two `REQUIRED_NATIVE_TESTS` entries.

### Tests for User Story 4

- [ ] T036 [P] [US4] In `apple/RookRecoveryTests/RecoveryTests.swift`, add a test that restores twice over a readable library and asserts a new generation and a new Keychain account each time, and that cleanup removes the replaced library's database, journal, key check and key (FR-010).
- [ ] T037 [US4] Run the seven `testInterruptedRestore…` UI tests on a dedicated simulator: `xcodebuild -project apple/Rook.xcodeproj -scheme Rook -destination "platform=iOS Simulator,id=<udid>" -only-testing:RookUITests/RookUITests test -quiet` (SC-006).

---

## Phase 7: Polish & Cross-Cutting Concerns

- [ ] T038 [P] In `scripts/check-apple.sh`, extend the Release binary scan to fail on OpenSSL's version string or `OPENSSL_` symbols in the app binary (FR-002, SC-005; research R10).
- [ ] T039 [P] Update `SECURITY.md` "Local storage" and "Restore and loss scenarios": shared create and safe opening, CommonCrypto, the key check, the migration runner and the refusal of earlier libraries, journal repair, and restore always into a new library with a new key (FR-014).
- [ ] T040 [P] Add a status note to `docs/adr/0001-select-encrypted-store-generations.md` that ADR 0017 and spec 008 supersede its in-place restore and key reuse (FR-014).
- [ ] T041 [P] Write `specs/008-kafkade-core-store/pilot-report.md`: each special case found (at least the Linux-only OpenSSL provider for tests, research R2), or "none", for kafkade/kafkade-core#25 (FR-013).
- [ ] T042 Review for FR-001 and FR-015: no `Connection::open*`, `PRAGMA key`, own key generation or migration code left outside tests in `crates/rook-db/src/` and `apple/Rook/`.

## Completion rules

- Tick a task only after its check passes, and note the evidence on the task
  line, for example `- [x] T012 … (verified: cargo test -p core passed)`.
- If the implementation contradicts the plan, stop and propose a revision for
  the plan's "Revisions" section instead of changing the design silently.
- Follow the repository's Git policy. Never commit: when a phase of tasks is
  done, stage it and propose a commit as `/speckit-git-commit` describes.

## Phase 8: Verification and documentation

- [ ] TV01 Fill the plan's Verification table with each command, result, and evidence, including `SIMULATOR_UDID=<udid> bash scripts/check-apple.sh`, `cargo deny check`, and the launch-time comparison in quickstart.md step 4 (SC-004)
- [ ] TV02 Update directly related documentation and the changelog's Unreleased section: a `Changed` entry that rook now opens its encrypted library through kafkade-core's shared code, explains a library that won't open, and always restores into a new library; and that libraries from earlier test builds must be restored from a backup
- [ ] TV03 Update the release contract or issue checklists only as far as the evidence supports (N-02 in `docs/release-alpha.md`, #151)

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: none. T004 after T001 and T002.
- **Foundational (Phase 2)**: after Setup; blocks every story. T005 → T006, T007 → T008 → T009, T010 → T011 → T012.
- **US1 (Phase 3)**: after Foundational. Makes the app compile again, so it comes before US2 to US4 on the Swift side.
- **US2 (Phase 4)**: Rust tests (T021 to T024) can start right after Foundational; Swift tasks after US1.
- **US3 (Phase 5)**: Rust test after Foundational; Swift tasks after US1.
- **US4 (Phase 6)**: after US1. T032 and T033 must land together, because removing the in-place FFI calls breaks Swift until the transaction branch is gone.
- **Polish (Phase 7)** and **Verification (Phase 8)**: after the stories they describe.

### User Story Dependencies

- **US1 (P1)**: the MVP; every other story builds on its Swift call sites.
- **US2 (P1)**: independent of US3 and US4.
- **US3 (P2)**: independent of US2 and US4.
- **US4 (P2)**: independent of US2 and US3; reuses US1's `create`.

### Parallel Opportunities

- T003 runs beside T001 and T002.
- T013, T014 and T015 run together.
- T021, T022, T023 and T024 run together, and alongside US1's Swift work.
- T029 runs beside US2.
- T038 to T041 run together.

---

## Parallel Example: User Story 2

```bash
Task: "refusal_l3_wrong_provider … refusal_l16_already_exists in crates/rook-db/tests/workout_store.rs"
Task: "refusal_messages_name_no_path_or_key in crates/rook-db/src/library.rs"
Task: "LibraryRefusal messages test in apple/RookRecoveryTests/RecoveryTests.swift"
```

---

## Implementation Strategy

### MVP First (User Story 1)

1. Setup and Foundational: Rust on the shared code.
2. US1: Swift creates and opens through it, with the key from kafkade-crypt.
3. Validate with quickstart.md steps 1 and 3.1.

### Incremental Delivery

One pull request is enough: the stories share `Storage.swift` and the binding, and a build between
stories would ship a restore that still uses in-place mode. Stage and propose a commit after each
phase, and run the full `scripts/check-apple.sh` before the pull request.
