---

description: "Tasks for spec 012: import Strong CSV"
---

# Tasks: Import Strong CSV

**Input**: Design documents from `specs/012-strong-csv-import/`

**Prerequisites**: [plan.md](plan.md) (approved 2026-12-31, with the ADR 0006 amendment),
[spec.md](spec.md) (accepted 2026-12-31; D1 = A, D2 = A, D3 = A; revised for Strong's
three layouts), [research.md](research.md), [data-model.md](data-model.md),
[contracts/](contracts/), [quickstart.md](quickstart.md)

**Tests**: Included. The constitution (IV, evidence over claims) and the plan's
Verification table name a test for each requirement, and AGENTS.md requires binding
changes to be checked from Rust and Swift and encryption and recovery work to be tested
against interruption. Write each story's tests first and see them fail.

**Organization**: Tasks are grouped by user story so each can be built and checked on
its own. Implementation needs the maintainer's separate authorization (constitution III).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies)
- **[Story]**: US1 (bring history in), US2 (match exercises), US3 (no duplicates),
  US4 (undo an import)

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: The new module, its dependency and its fixtures

- [X] T001 Create `crates/rook-core/src/import.rs` with a module comment pointing to `specs/012-strong-csv-import/research.md`, and register it with `pub mod import;` in `crates/rook-core/src/lib.rs` (verified: cargo build -p rook-core passed)
- [X] T002 Add `sha2` to `[workspace.dependencies]` in `Cargo.toml` and to `crates/rook-core/Cargo.toml`, at the version already in `Cargo.lock` (research R6); run `cargo deny check` to confirm it passes `deny.toml` (verified: cargo deny check: advisories, bans, licenses, sources ok)
- [X] T003 [P] Create synthetic fixtures in `crates/rook-core/tests/fixtures/strong/`: `no-unit.csv` (comma, `1h 5m` durations, W/D/F, Rest Timer rows, RPE, quoted notes with commas and line breaks), `metric.csv` (semicolon, all quoted, `Workout #`, `Duration (sec)`, `Weight (kg)`, `Distance (meters)`), `per-row.csv` (`Weight Unit`, `Distance Unit`, `Workout Duration`, kg and lbs rows), `bad-rows.csv` (one of each rejection in research R2/R3), `newer.csv` (the no-unit file plus two new workouts and one changed workout), and `names.txt` (Strong exercise names seen in public sources, each with its source; research R7). Invented names and values only; a `README.md` in the folder says so (verified: 6 fixtures and README in crates/rook-core/tests/fixtures/strong/)

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Archive version 12, migration step 2, typed errors, and the shared types every story uses

**⚠️ CRITICAL**: No user story work can begin until this phase is complete

- [X] T004 Write failing tests in `crates/rook-core/src/lib.rs` tests: a version 12 archive with batches round-trips; `Archive::validate` refuses a workout or exercise whose `import_batch` names no batch, a batch on an unfinished workout, duplicate batch IDs, a key repeated within one batch or across batches of one source, and a source other than `strong` (data-model.md `ImportBatch.id`, `ImportBatch.source`, `ImportBatch.workouts`, `Workout.import_batch`, `Exercise.import_batch`) (verified: failed to compile without the v12 types; version_12_archives_with_imports_round_trip and archives_refuse_inconsistent_imports pass)
- [X] T005 Implement archive version 12 in `crates/rook-core/src/lib.rs`: `ARCHIVE_VERSION = 12`; `ImportBatch { id, source, imported_ms, workouts: Vec<ImportedWorkout { key, digest }> }` and `ImportSource::Strong` serialized `"strong"` (data-model.md `ImportBatch.id`, `ImportBatch.source`, `ImportBatch.imported_ms`, `ImportBatch.workouts`); `Archive.imports` (default empty, left out when empty); optional `import_batch` on `Workout` and `Exercise` (data-model.md `Workout.import_batch`, `Exercise.import_batch`); the validation rules from T004; `sort_canonical` orders batches by ID (verify T004 passes) (verified: cargo test -p rook-core --lib: 120 passed)
- [X] T006 Write failing tests in `crates/rook-db/src/lib.rs` (`recovery_tests`): migration step 2 on a step-1 library with data keeps every record and adds an empty `imports` table; `archive()` reads batches; a version 11 backup restores with no imports; a version 12 backup with batches restores them; `replace_archive` replaces batches (verified: failed to compile before T007; migration_step_two_adds_imports_to_a_step_one_library_keeping_its_records and imports_survive_backup_and_restore_and_older_archives_have_none pass)
- [X] T007 Add migration step 2 `import_batches` (`CREATE TABLE imports (id TEXT PRIMARY KEY, body TEXT NOT NULL);`) to `STEPS` in `crates/rook-db/src/library.rs` (data-model.md Database); read batches in `read_records`, write them in `write_records`, delete them in `replace_archive_observed`, and let `parse_archive` convert versions 1–11 to 12 with no imports, in `crates/rook-db/src/lib.rs` (verify T006 passes) (verified: cargo test -p rook-db --lib: 50 passed; two tests that pinned version 11 updated)
- [X] T008 Add the `ImportRefused { message }` and `NothingToImport { message }` cases to `DataError` with `impl From<ImportError> for DataError` (after T009; like the `ExportError` impl, it lives beside `DataError`) in `crates/rook-db/src/lib.rs`, and to `RookError` with their mapping in `crates/rook-ffi/src/lib.rs` (contracts/engine-import.md) (verified: cargo test -p rook-ffi: 4 passed)
- [X] T009 Define in `crates/rook-core/src/import.rs` the types shared by every story: `ImportChoices { unit: Option<CsvUnit>, targets }` and `TargetChoice` (data-model.md `ImportChoices.unit`, `ImportChoices.targets`), `FileUnits`, `IssueKind`, `ImportIssue`, `ImportMatch`, `ImportPreview`, `ImportSummary`, `ImportError` (its conversion to `DataError` is in T008), and the limits from research R2 as constants (verified: cargo build -p rook-core)
- [X] T010 Add the version 12 fields and a version-history row ("12: `imports` and `import_batch` (#33); versions 1–11 read with no imports") to `docs/archive-format.md`, and change every "version 11" in its introduction, top-level table and version-history lead to 12, so the existing coverage test `archive_documentation_lists_every_field` passes with T005's fields (verified: archive_documentation_lists_every_field failed on the six new keys, then passed)

**Checkpoint**: Libraries migrate to step 2, backups round-trip version 12, and the shared types compile; nothing imports yet

---

## Phase 3: User Story 1 - Bring my Strong history into rook (Priority: P1) 🎯 MVP

**Goal**: Choose a Strong CSV in any of the three layouts, see a preview that writes nothing, choose units when the file has none, and import its workouts as one batch

**Independent Test**: With the Phase 1 fixtures, preview each layout and check counts, date range, issues with line numbers and units; confirm; compare History, progress and records with the file (spec US1)

### Tests for User Story 1 ⚠️

> Write these first and see them fail

- [X] T011 [P] [US1] Reader tests in `crates/rook-core/src/import.rs`: RFC 4180 quoting with commas, doubled quotes and quoted line breaks; `\n`, `\r\n`, `\r`; byte-order mark; non-UTF-8 refused; each limit in research R2 (size, rows, columns, field length) refused or rejected as specified; physical line numbers after a quoted line break; an unclosed quote reported where it opened (verified: 3 reader tests failed to compile first, then passed)
- [X] T012 [P] [US1] Layout and value tests in `crates/rook-core/src/import.rs`: each fixture's layout and `FileUnits` (research R1); unknown header refused; unknown columns listed; dates, durations, numbers, Set Order, RPE and notes per research R3, including a decimal comma only in the semicolon layout; units: a no-unit file in `Kilograms` and `Pounds`, metric as stated, per-row kg and lbs, each stored with its entered unit (FR-004) (verified: layout, unit and value tests pass)
- [X] T013 [P] [US1] Time tests in `crates/rook-core/src/import.rs`: local date to instant through `ZoneSpan`s in UTC and across a daylight-saving change, with a repeated local time taking the earlier instant and a missing one moving forward; future and pre-1970 workouts rejected (research R4) (verified: local_times_convert_through_the_zone_spans, workouts_in_the_future_or_before_1970_are_rejected pass)
- [X] T014 [P] [US1] Building tests in `crates/rook-core/src/import.rs`: grouping rows into workouts and exercise blocks in order; finish from duration, defaulting to one minute; rest from `rest_defaults` or 90 s; values placed per measure (data-model.md fit table); sets complete; notes cut with a warning (research R8); a workout over 50 exercises or an exercise over 100 sets rejected whole; a workout with no set left not created; automatic matching to a user exercise by exact name before the library's existing names and aliases; unmatched names create user exercises with the inferred measure (research R7); every planned workout passes `Workout::validate` and the final archive `Archive::validate` (verified: building, inference, limits and fingerprint tests pass)
- [X] T015 [P] [US1] Store tests in `crates/rook-db/src/lib.rs` (`import_tests`): preview leaves the archive equal (FR-003); import adds one batch with a key and digest per workout (data-model.md `ImportBatch.workouts`), marks its workouts and created exercises (data-model.md `Workout.import_batch`, `Exercise.import_batch`), and changes no earlier record (FR-005); a changed library between preview and import returns `Conflict`; an import with no new workout returns `NothingToImport` and writes nothing; an interruption at the commit boundary leaves the earlier archive (FR-014, SC-003); records, progress and exercise history include the imported sets (FR-018); a backup made after import keeps the batch (FR-020); a storage failure during the write (for example a trigger that fails the last insert) returns `Storage` and leaves the archive equal (FR-019) (verified: failed to compile first; 4 import_tests pass, including the commit-boundary failure and a trigger-failed insert)
- [X] T016 [P] [US1] Round-trip test in `crates/rook-db/src/lib.rs` (`import_tests`): export spec 011's `every_measure` library as Strong CSV in kg, import it into an empty library, and check every exported value is reproduced (SC-007) (verified: a_rook_export_imports_with_every_value passes in kg and lb; written in rook-core's import tests, where spec 011's every_measure fixture is (plan Revisions))

### Implementation for User Story 1

- [X] T017 [US1] Implement the bounded reader in `crates/rook-core/src/import.rs` (research R2): bytes in, records with physical line numbers out, limits as constants, no panics on any input (verify T011) (verified: reader tests pass)
- [X] T018 [US1] Implement layout detection and value parsing in `crates/rook-core/src/import.rs` (research R1, R3), producing parsed rows and issues (verify T012) (verified: layout and value tests pass)
- [X] T019 [US1] Implement `instant_for_local(date_time, zone)` beside `offset_at` in `crates/rook-core/src/export.rs`, following research R4 (verify T013) (verified: instant_for_local in export.rs; zone tests pass)
- [X] T020 [US1] Implement building in `crates/rook-core/src/import.rs`: group rows (research R5), match automatically (user exercise by exact normalized name, then the library's names and aliases; research R7), infer measures for created exercises, place values (data-model.md fit table), apply research R8, compute each workout's key and SHA-256 digest (research R6; data-model.md `ImportBatch.workouts`), and return the planned exercises, workouts and preview (verify T014) (verified: cargo test -p rook-core --lib import: 17 passed)
- [X] T021 [US1] Implement `preview_strong_import` and `import_strong` on `Database` in `crates/rook-db/src/lib.rs`: preview reads the archive and builds without writing; import rebuilds inside one immediate transaction, compares the preview's fingerprint (research R10, a digest of the planned records and the records they depend on), writes the batch (data-model.md `ImportBatch.imported_ms` from the clock), exercises and workouts, and commits; add a commit-boundary hook like `replace_archive_observed` for the interruption test (verify T015, T016) (verified: cargo test -p rook-db --lib import_tests: 4 passed)
- [X] T022 [US1] Expose `preview_strong_import` and `import_strong` with the records in contracts/engine-import.md on `RookEngine` in `crates/rook-ffi/src/lib.rs`, with a Rust test that a fixture previews and imports through the engine and that a bad file returns `ImportRefused` (verified: strong_imports_cross_the_boundary_with_typed_errors passes; check-rust.sh passes)
- [X] T023 [P] [US1] Add a Swift binding test in `apple/RookKit/Tests/RookKitTests/EngineTests.swift`: preview and import a small synthetic CSV, then read the imported workout from history; an empty file gives `ImportRefused` (verified: testStrongImportsCrossTheBindings passes in swift test (11 tests))
- [X] T024 [US1] Render a mockup of the Import from Strong and preview screens (contracts/import-screen.md) for the maintainer, in light and dark, and record any change they choose in contracts/import-screen.md before building them (AGENTS.md: visual choices shown as mockups) (verified: maintainer approved the light and dark captures of the built preview on 2026-12-31; the screen was captured from the running app rather than drawn separately (plan Revisions))
- [X] T025 [US1] Build `apple/Rook/ImportStrong.swift` per contracts/import-screen.md: the explanation and **Choose file** (`import-choose`); `fileImporter` with `.commaSeparatedText`, `.plainText` and `.data`, security-scoped reading refused over 32 MiB before reading (research R12); progress within 0.5 s (FR-019); the preview (`import-preview`) with Summary, Units (`import-unit`, shown only for `FileUnits.Unstated`), Exercises (read-only rows in this story), Problems, and **Import *N* workouts** (`import-confirm`); Cancel; the success alert; `Conflict` re-previews. Calls go through the serial worker in `apple/Rook/AppModel.swift`, passing the zone spans from `ExportData.swift`. Bytes stay in memory; nothing is written or logged (FR-021). Localization-ready strings. A Debug-only `ROOK_TEST_IMPORT_FILE` path replaces the picker (research R12) (verified: Debug simulator build with -warn-long-expression-type-checking=150: no warnings; UI test passes)
- [X] T026 [US1] Add the **Import from Strong** row (`import-strong`) after **Export unencrypted copy** in Settings › Your data in `apple/Rook/BackupsSettings.swift` (verified: the UI test opens import-strong)
- [X] T027 [US1] Add UI test `testStrongImportPreviewsThenAddsWorkouts` in `apple/RookUITests/RookUITests.swift` using `ROOK_TEST_IMPORT_FILE` with a no-unit fixture: the unit picker shows; Cancel leaves History unchanged; Import adds the workouts to History; add it to `REQUIRED_NATIVE_TESTS` in `scripts/ci-policy.py` (verified: testStrongImportPreviewsThenAddsWorkouts passes (10.9 s); added to REQUIRED_NATIVE_TESTS)
- [X] T028 [P] [US1] Add the ignored fuzz test `import_fuzz` in `crates/rook-core/src/import.rs`: a bounded number of seeded random and mutated fixture inputs never panic, and every result is a refusal or a preview within the limits (SC-008) (verified: import_fuzz: 5,000 rounds (2,045 planned, 2,955 refused) pass; it found a panic on a multi-byte duration token, fixed with a regression test; a 60,000-round run also passed)
- [X] T029 [P] [US1] Add the ignored release-mode test `crates/rook-db/tests/import_scale.rs`: a synthetic 1,000-workout, 30,000-set file previews in under 5 s and imports in under 10 s; print both times (SC-002) (verified: import_scale (release, M-series Mac, 2026-12-31): preview 130 ms, import 485 ms for 1,000 workouts and 30,000 sets)

**Checkpoint**: A Strong file in any layout imports after a preview; the MVP is usable on its own

---

## Phase 4: User Story 2 - Match Strong's exercises to rook's (Priority: P1)

**Goal**: Strong's names for library movements match automatically, and the lifter can change any match or create a new exercise; rows that don't fit are held back

**Independent Test**: A file using Strong's names for built-in exercises, one name matching a user exercise and two unknown names: check each match, change one, and confirm only unmatched names create exercises (spec US2)

### Tests for User Story 2 ⚠️

- [X] T030 [P] [US2] Matching tests in `crates/rook-core/src/import.rs`: hyphens folded with spaces; an `(Assisted)` name with a non-zero weight doesn't fit a bodyweight-reps exercise (data-model.md fit table, research R7); an archived user exercise matches after active ones; `TargetChoice::Existing` and `TargetChoice::Create` override the automatic match for every row of that name (data-model.md `ImportChoices.targets`); a non-fitting choice is flagged and `import_strong` refuses with `Operation` until a fitting one is chosen (FR-010, data-model.md fit table); a name created by one import matches the same exercise in the next (verified: choices_override_automatic_matches_and_fit_is_checked and assisted_loads_never_land_as_added_load pass; they passed on first run because T020's matcher already applied choices)
- [X] T031 [P] [US2] Alias tests in `crates/rook-core/src/library.rs`: the names in `crates/rook-core/tests/fixtures/strong/names.txt`, each with its public source (research R7) and kept apart from `exercises.json`, match at least 90% (SC-006); `(Assisted)` names are not aliased yet (research R7); the existing uniqueness check covers the new aliases (verified: sourced_strong_names_match_library_movements and import_names_find_their_own_entry_and_skip_assisted_names failed before T032, then passed)

### Implementation for User Story 2

- [X] T032 [US2] Add Strong-style aliases, written for rook (for example `Bench Press (Barbell)`, `Squat (Barbell)`, `Pull Up`, `Running`), to `crates/rook-core/data/exercises.json`, and an import lookup over names and aliases with hyphen folding in `crates/rook-core/src/library.rs` (research R7) (verify T031) (verified: 103 Strong-pattern aliases (maintainer chose option B, 2026-12-31); import names use the library's punctuation-insensitive rule (plan Revisions); cargo test -p rook-core --lib: 143 passed)
- [X] T033 [US2] Apply `ImportChoices.targets` and the fit check in building in `crates/rook-core/src/import.rs`, and refuse a commit with an unfitting name in `crates/rook-db/src/lib.rs` (verify T030) (verified: choices and the fit check in import.rs; import_tests::choices_and_units_are_required_at_commit passes)
- [X] T034 [US2] Make the Exercises rows in `apple/Rook/ImportStrong.swift` open the exercise picker, with a **Create new exercise** choice added for import use in `apple/Rook/ExercisePicker.swift`; choosing re-runs the preview; non-fitting rows show "Values don't fit this exercise" and disable Import (contracts/import-screen.md) (verified: Debug simulator build with type-check timing: no warnings)
- [X] T035 [US2] Extend `testStrongImportPreviewsThenAddsWorkouts` in `apple/RookUITests/RookUITests.swift` to change one match to an existing exercise and check the imported workout uses it (verified: testStrongImportPreviewsThenAddsWorkouts passes with the match change (14.2 s))

**Checkpoint**: Imported history joins the lifter's exercises

---

## Phase 5: User Story 3 - Import again without duplicates (Priority: P1)

**Goal**: Re-importing a file adds nothing, a newer export adds only new workouts, and a workout changed in Strong is listed and skipped (D3 = A)

**Independent Test**: Import a fixture twice and see nothing added; import `newer.csv` and see only the new workouts, with the changed one listed (spec US3)

### Tests for User Story 3 ⚠️

- [X] T036 [P] [US3] Duplicate tests in `crates/rook-core/src/import.rs` and `crates/rook-db/src/lib.rs` (`import_tests`): same file twice adds 0 workouts and 0 sets (SC-004); `newer.csv` adds only new workouts and lists the changed one (data-model.md workout status); a key matched by normalized name and the file's date text, so a different device time zone still matches (research R6); repeats in one file kept once and listed (research R5); an imported workout deleted in rook doesn't come back; after backup and restore the same file adds nothing (FR-011, FR-020) (verified: a_previous_batch_marks_workouts_as_imported_or_changed, deleted_workouts_stay_imported_and_other_zones_still_match, a_repeated_block_in_one_workout_is_imported_once, and import_tests::imports_survive_backup_and_restore_and_stay_imported pass; written with US1 because classification is part of the same builder)

### Implementation for User Story 3

- [X] T037 [US3] Classify each built workout as new, already imported or changed against every batch of the same source, and repeats within the file, in `crates/rook-core/src/import.rs`; count them and list changed workouts in the preview (data-model.md workout status, `ImportBatch.workouts`) (verify T036) (verified: classification in plan_strong_import; tests above pass)
- [X] T038 [US3] Show "*K* already imported" and "*C* changed since import, not updated" with their lists in the preview's Summary in `apple/Rook/ImportStrong.swift`, and disable Import when nothing is new (contracts/import-screen.md) (verified: Found section shows Already imported and Changed since import; Import disabled when nothing is new)
- [X] T039 [US3] Extend `testStrongImportPreviewsThenAddsWorkouts` in `apple/RookUITests/RookUITests.swift`: opening the same file again shows everything already imported and Import disabled (verified: testStrongImportPreviewsThenAddsWorkouts passes with the second import (14.1 s))

**Checkpoint**: Importing is safe to repeat

---

## Phase 6: User Story 4 - Undo an import (Priority: P2)

**Goal**: List imports and remove one, deleting its workouts and the exercises it created that nothing else uses (D2 = A)

**Independent Test**: Record a synthetic library's archive, import, remove, and compare with the record (spec US4)

### Tests for User Story 4 ⚠️

- [X] T040 [P] [US4] Removal tests in `crates/rook-db/src/lib.rs` (`import_tests`): the archive after removal equals the archive before import apart from kept exercises' cleared `import_batch` (SC-005; data-model.md `Exercise.import_batch`); edited workouts are removed and counted; a created exercise used by a routine, a non-imported workout, an active workout, another batch, `rest_defaults` or a bar choice is kept (research R11); removing an earlier batch leaves a later one's workouts; an interruption at the commit boundary leaves the earlier archive; records and progress drop the removed sets (FR-018); a missing batch returns `Operation` (verified: failed to compile first; removing_a_batch_restores_the_library_before_it and removal_keeps_exercises_routines_settings_or_an_active_workout_use pass)

### Implementation for User Story 4

- [X] T041 [US4] Implement `import_batches`, `preview_batch_removal` and `remove_import_batch` on `Database` in `crates/rook-db/src/lib.rs` (research R11), removal in one immediate transaction with a commit-boundary hook (verify T040) (verified: cargo test -p rook-db --lib import_tests: 6 passed)
- [X] T042 [US4] Expose the three methods and `ImportBatchSummary`, `BatchRemovalPreview` on `RookEngine` in `crates/rook-ffi/src/lib.rs` (contracts/engine-import.md), with a Rust test through the engine, and extend `apple/RookKit/Tests/RookKitTests/EngineTests.swift` to list and remove a batch from Swift (verified: rook-ffi strong_imports_cross_the_boundary_with_typed_errors and RookKit testStrongImportsCrossTheBindings pass with removal; Snapshot gains imports)
- [X] T043 [US4] Build Imported history in `apple/Rook/ImportStrong.swift` (rows newest first, **Remove** with the confirmation dialog stating workouts, edited, removed and kept exercises), and add the **Imported history** row (`import-batches`), shown when a batch exists, in `apple/Rook/BackupsSettings.swift` (contracts/import-screen.md) (verified: Debug simulator build with type-check timing: no warnings)
- [X] T044 [US4] Add UI test `testStrongImportCanBeRemoved` in `apple/RookUITests/RookUITests.swift`: import, remove from Imported history after confirming, and History returns to before; add it to `REQUIRED_NATIVE_TESTS` in `scripts/ci-policy.py` (verified: testStrongImportCanBeRemoved passes (9.2 s); added to REQUIRED_NATIVE_TESTS)

**Checkpoint**: Every story works on its own and together

---

## Phase 7: Polish & Cross-Cutting Concerns

**Purpose**: Documentation, accessibility, and the release record

- [X] T045 [P] Write `docs/csv-import.md`: the three layouts and how each is recognized, units, limits, value rules, matching and aliases, duplicates and changed workouts, removal, and what isn't imported; link it from `docs/csv-export.md`'s "For importers" (verified: docs/csv-import.md written and linked from docs/csv-export.md)
- [X] T046 [P] Add the dated "Amended 2026-12-31" note to `docs/adr/0006-data-interchange-formats.md` (plan, Architecture decisions: per-workout duplicates with a digest kept in the batch; three layouts; units asked only when the file has none) (verified: dated amendment note in ADR 0006, accepted with the plan)
- [X] T047 [P] Add audit entries for the preview and Imported history screens, at the default and largest text sizes, in `apple/RookAccessibilityUITests/AccessibilityUITests.swift` (FR-023) (verified: testStrongImportScreensPassTheAccessibilityAudit and testStrongImportScreensAtAccessibilityTextSize pass; the Remove button moved to a row menu after a contrast finding (plan Revisions))
- [X] T048 [P] Update `PRODUCT.md` (Strong import), `SECURITY.md` (imported files are untrusted and read in memory; every "version 11" becomes 12, with versions 1–11 still accepted), and the `CHANGELOG.md` Unreleased section, calling out archive version 12 and database step 2, which older builds can't open or restore (verified: PRODUCT.md, SECURITY.md (Strong imports section, version 12, step 2) and CHANGELOG.md Unreleased updated)
- [X] T049 Run `bash scripts/check-rust.sh` and the quickstart's steps 1–2; then quickstart 3–5 by hand where possible (verified: check-rust.sh passes; SIMULATOR_UDID=<rook UI tests> bash scripts/check-apple.sh: 80 native tests passed, required identities present, Release scan clean; quickstart 3–6 by hand pending (plan Verification))

## Phase 8: Verification and documentation

- [X] TV01 Fill the plan's Verification table with each command, result, and evidence (verified: plan.md Verification filled; manual and device rows marked pending)
- [X] TV02 Update directly related documentation and the changelog's Unreleased section (verified: csv-import.md, csv-export.md, archive-format.md, ADR 0006, PRODUCT.md, SECURITY.md, CHANGELOG.md)
- [X] TV03 Update the release contract (`docs/release-alpha.md` R-23) or issue #33's checklist only as far as the evidence supports (verified: docs/release-alpha.md has no status column, so nothing changes there; issue #33's checklist is left to the maintainer)

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: none
- **Foundational (Phase 2)**: after Setup; blocks every story
- **US1 (Phase 3)**: after Foundational
- **US2, US3 (Phases 4, 5)**: after US1's builder (T020) and store operations (T021); their Swift tasks after T025
- **US4 (Phase 6)**: after US1's import (T021) creates batches; independent of US2 and US3
- **Polish (Phase 7)** and **Verification (Phase 8)**: after the stories wanted

### Within Each User Story

- Tests first and failing, then Rust core, then `rook-db`, then `rook-ffi`, then Swift
- The mockup (T024) before the screens (T025)
- A UI test after the screen it exercises

### Parallel Opportunities

- Phase 1: T003 alongside T001–T002
- Phase 2: T009 alongside T004–T007 (different crates); T008 after T009; T010 after T005
- US1: T011–T016 together; T023, T028 and T029 alongside the Swift work once T022 is done
- After US1: US2, US3 and US4 can proceed in parallel in Rust; their Swift edits share `ImportStrong.swift` and `RookUITests.swift`, so do those in sequence
- Polish: T045–T048 together

---

## Parallel Example: User Story 1

```text
Task: "T011 Reader tests in crates/rook-core/src/import.rs"
Task: "T013 Time tests in crates/rook-core/src/import.rs"
Task: "T015 Store tests in crates/rook-db/src/lib.rs"
Then, after T017–T022:
Task: "T023 Swift binding test in apple/RookKit/Tests/RookKitTests/EngineTests.swift"
Task: "T028 import_fuzz in crates/rook-core/src/import.rs"
Task: "T029 import_scale in crates/rook-db/tests/import_scale.rs"
```

---

## Implementation Strategy

### MVP First (User Story 1 Only)

1. Phases 1 and 2
2. Phase 3: import with automatic matching
3. Stop and validate: quickstart steps 1–3 for a single import
4. Stage and propose a commit

### Incremental Delivery

1. Setup and Foundational: archive 12 and step 2, nothing imports yet
2. US1: import after a preview (MVP)
3. US2: review and change matches
4. US3: safe re-import
5. US4: remove an import
6. Polish and verification; one PR for the whole spec unless the maintainer prefers smaller ones. US1 alone shouldn't ship: without US3, a second import duplicates

---

## Notes

- [P] tasks = different files, no dependencies
- [Story] label maps a task to its user story
- Never use real workout data; fixtures are synthetic
- Stop at any checkpoint to validate a story on its own

## Completion rules

- Tick a task only after its check passes, and note the evidence on the task
  line, for example `- [x] T012 … (verified: cargo test -p rook-db passed)`.
- If the implementation contradicts the plan, stop and propose a revision for
  the plan's "Revisions" section instead of changing the design silently.
- Follow the repository's Git policy. Never commit: when a phase of tasks is
  done, stage it and propose a commit as `/speckit-git-commit` describes.
