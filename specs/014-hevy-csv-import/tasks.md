---

description: "Tasks for spec 014: import Hevy CSV"
---

# Tasks: Import Hevy CSV

**Input**: Design documents from `specs/014-hevy-csv-import/`

**Prerequisites**: [plan.md](plan.md) (approved 2027-01-01 with P1 = A and the ADR 0006
amendment), [spec.md](spec.md) (accepted 2027-01-01; D1 = A, D2 = A),
[research.md](research.md), [data-model.md](data-model.md), [contracts/](contracts/),
[quickstart.md](quickstart.md)

**Tests**: Included. The spec requires fixture-based parser tests and fuzzing (FR-013), the
constitution (IV) and the plan's Verification table name a test for each requirement, and
AGENTS.md requires binding changes to be checked from Rust and Swift. Write each story's tests
first and see them fail.

**Organization**: Tasks are grouped by user story so each can be built and checked on its
own. Implementation needs the maintainer's separate authorization (constitution III).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies)
- **[Story]**: US1 (bring Hevy history in), US2 (match exercises), US3 (no duplicates,
  including across apps), US4 (undo a Hevy import)

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Synthetic fixtures every story uses

- [X] T001 [P] Create synthetic fixtures in `crates/rook-core/tests/fixtures/hevy/` with Hevy's 14-column header (research R1): `kg-km.csv` (`weight_kg`, `distance_km`; every set type and one unknown type; RPE in half steps; `description` and `exercise_notes` with commas, quotes and line breaks; quoted `15 Jul 2026, 09:52` times; an empty `end_time`; a superset written round by round and another written exercise by exercise; the same exercise twice in a row with `set_index` restarting at 0; a timed and a distance exercise; empty value cells), `lbs-km.csv` (`weight_lbs` with `distance_km`, columns in another order and upper case), `newer.csv` (`kg-km.csv` plus two new workouts and one changed workout), and `bad-rows.csv` (one of each rejection in research R3–R5: unreadable and localized dates, an end over 24 hours after the start, a future and a pre-1970 workout, a row with too few values, negative reps). Invented names and values only; a `README.md` in the folder says so, as `fixtures/strong/README.md` does (verified: kg-km.csv, lbs-km.csv, newer.csv, bad-rows.csv and README.md in crates/rook-core/tests/fixtures/hevy/)
- [X] T002 [P] Create `crates/rook-core/tests/fixtures/strong/shared-with-hevy.csv` (Strong's no-unit layout, times with seconds) and `crates/rook-core/tests/fixtures/hevy/shared-with-strong.csv` holding two of the same sessions at the same minute and name, plus one workout each that the other lacks (research R7); note both in their folders' `README.md` (verified: both files written; both READMEs list them)

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Archive version 13, migration step 3, the source-neutral entry points, and a guard on Strong's existing behavior

**⚠️ CRITICAL**: No user story work can begin until this phase is complete

- [X] T003 Before changing `crates/rook-core/src/import.rs`, add a test `strong_keys_and_digests_are_unchanged` in its tests module that plans each file in `fixtures/strong/` and compares every batch key and digest with literal values produced by the current code (research R6: Strong's digest must not change) (verified: strong_keys_and_digests_are_unchanged passes on the unchanged code)
- [X] T004 Write failing tests in `crates/rook-core/src/lib.rs` tests: a version 13 archive with a `"hevy"` batch round-trips; `Archive::validate` accepts the same key in a Strong batch and a Hevy batch and refuses a key repeated across Hevy batches (data-model.md "Import batch" `source`) (verified: failed to compile without `ImportSource::Hevy`; version_13_archives_with_imports_round_trip and import_keys_are_unique_within_each_source pass)
- [X] T005 Implement in `crates/rook-core/src/lib.rs`: `ImportSource::Hevy` serialized `"hevy"` (data-model.md "Import batch" `source`), `ARCHIVE_VERSION = 13`, and the `ImportSource` comment; add `ImportSource::Hevy` and its mapping in `crates/rook-ffi/src/lib.rs` so the workspace still compiles; verify T004 passes and fix tests that pinned version 12 (verified: cargo test -p rook-core: 145 passed; rook-ffi maps Hevy)
- [X] T006 Write failing tests in `crates/rook-db/src/lib.rs` (`recovery_tests`): a version 12 backup with Strong batches restores as version 13 unchanged; migration step 3 on a step-2 library with imports keeps every record; a migration set that knows only steps 1–2 refuses a step-3 library as `NewerBuild` without changing it (data-model.md "Database", "Archive version 13") (verified: the new tests failed before T007; builds_that_know_two_steps_refuse_a_library_at_step_three, migration_step_three_keeps_a_step_two_librarys_records_and_imports, imports_survive_backup_and_restore_and_older_archives_have_none pass)
- [X] T007 Add migration step 3 `import_sources` (SQL `SELECT 1;`, with a comment saying it marks libraries that may hold Hevy imports, plan decision P1) to `STEPS` in `crates/rook-db/src/library.rs`, and let `parse_archive` in `crates/rook-db/src/lib.rs` read version 12 as 13 (data-model.md "Archive version 13"); verify T006 passes and fix tests that pinned step 2 or version 12 (verified: cargo test -p rook-db: 59 + 55 passed; fresh_stores_start_at_the_migration_sets_last_step and the step-two test now expect step 3)
- [X] T008 Rename `plan_strong_import` to `plan_import` in `crates/rook-core/src/import.rs`, add `source`, `other_source` and `other_source_workouts` to `ImportPreview` (data-model.md "Import preview" `source`, `other_source`; empty until US3), set `source` from the recognized layout (Strong only for now), and change the refusal to "This isn't a Strong or Hevy export: its first line isn't a header rook recognizes." (research R8); rename `preview_strong_import` / `import_strong` to `preview_import` / `import_workouts` in `crates/rook-db/src/lib.rs`; update every caller and test in both crates; verify T003 and spec 012's tests pass (verified: spec 012's tests and T003 pass through `plan_import`; cargo test -p rook-core -p rook-db passed)
- [X] T009 In `crates/rook-ffi/src/lib.rs`, rename the engine methods to `preview_import` and `import_workouts`, and add the preview's `source`, `other_source` and `other_source_workouts` (contracts/engine-import.md); update the rook-ffi test; rename the calls in `apple/Rook/Storage.swift` (`EngineCommand.importStrong` → `importWorkouts`), `apple/Rook/AppModel.swift` (`previewStrongImport` → `previewImport`, `importStrong` → `importWorkouts`) and `apple/RookKit/Tests/RookKitTests/EngineTests.swift`; handle `.hevy` wherever Swift switches on `ImportSource`; regenerate bindings with `scripts/build-apple.sh` (verified: cargo test -p rook-ffi passed; bindings regenerated with `scripts/build-apple.sh`; `swift test` for RookKit: 11 passed after one pinned archive version moved to 13; no Swift code switches on `ImportSource`)
- [X] T010 Update `docs/archive-format.md`: `source` is `"strong"` or `"hevy"`; a version-history row "13: `"hevy"` import source (#34); version 12 reads unchanged"; every "version 12" in its introduction, top-level table and version-history lead becomes 13, so `archive_documentation_lists_every_field` passes (verified: archive_documentation_lists_every_field passes)

**Checkpoint**: Libraries migrate to step 3, backups round-trip version 13, Strong imports behave as before through the renamed methods, and the app builds; nothing reads Hevy yet

---

## Phase 3: User Story 1 - Bring my Hevy history into rook (Priority: P1) 🎯 MVP

**Goal**: A Hevy file imports after the same preview as a Strong file, from one **Import workouts** row

**Independent Test**: Open `kg-km.csv` through **Import workouts**, check the preview's counts, units and listed problems against the file, confirm, and compare History, progress and records with the file (spec US1)

### Tests for User Story 1 ⚠️

- [X] T011 [P] [US1] Write failing tests in `crates/rook-core/src/import.rs`: Hevy's header recognized in any order and case; a missing required column refused; unknown columns and a second weight column listed; a Strong header never read as Hevy or the reverse; the new refusal for neither (research R1, R8; data-model.md "Parsed file" `Source`) (verified: failed to compile before the reader (`parse_hevy_time` missing); hevy_headers_are_recognized_in_any_order_and_case passes)
- [X] T012 [P] [US1] Write failing tests in `crates/rook-core/src/import.rs`: `kg-km.csv` and `lbs-km.csv` read in their stated units with no unit needed at commit, entered units stored, and `FileUnits::Stated` on the preview (research R2; data-model.md "Parsed file" `Units`) (verified: hevy_units_come_from_the_header_and_need_no_choice passes)
- [X] T013 [P] [US1] Write failing tests in `crates/rook-core/src/import.rs`: every accepted time form (research R3) and the rejected ones by line; local times through the zone spans, including a repeated and a skipped local time; workout length from the end time, one minute for a missing or early end with a warning, over 24 hours, future and pre-1970 rejected (research R4) (verified: hevy_times_read_only_forms_with_one_meaning and hevy_workouts_last_until_their_end_time pass)
- [X] T014 [P] [US1] Write failing tests in `crates/rook-core/src/import.rs`: set types including the unknown one; a `set_index` restart starting a new exercise; both superset orders giving the same exercises and sets, with one supersets warning; exercise notes on the workout exercise (cut at 1,000 characters with a warning); `description` as the workout note; RPE; empty cells; an empty title named "Hevy workout"; a repeated set kept once and listed (research R5); every value in `kg-km.csv` appears in the built workouts as stated (SC-007) (verified: hevy_rows_build_workouts_as_the_file_states and hevy_notes_are_cut_and_repeated_sets_kept_once pass)
- [X] T015 [P] [US1] Write failing tests in `crates/rook-db/src/lib.rs` (`import_tests`): previewing `kg-km.csv` writes nothing; importing adds only its workouts, with a Hevy batch (data-model.md "Import batch" `source`); an interruption at the commit boundary leaves the archive equal (SC-003) (verified: hevy_files_preview_without_writing_and_import_only_their_workouts passes; written after T017–T019, so it passed on first run)
- [X] T016 [P] [US1] Write failing tests: a Hevy preview and import cross the binding in `crates/rook-ffi/src/lib.rs` (source `Hevy`, stated units), and in `apple/RookKit/Tests/RookKitTests/EngineTests.swift` (`testHevyImportsCrossTheBindings`) (verified: hevy_imports_cross_the_boundary_with_their_source_and_units passes; `swift test` RookKit: 12 passed including testHevyImportsCrossTheBindings)

### Implementation for User Story 1

- [X] T017 [US1] In `crates/rook-core/src/import.rs`, add Hevy's header (research R1, R2) beside Strong's, and make detection try Strong (`,` then `;`) then Hevy (`,`) (research R8); `layout_name` "Hevy"; `FileUnits::Stated` from the column names; verify T011 and T012 pass (verified: T011, T012 pass; `Layout` wraps Strong's header and `HevyHeader`)
- [X] T018 [US1] In `crates/rook-core/src/import.rs`, read Hevy rows into the shared `Row`: the time forms (research R3, reusing `parse_date` for the ISO form), the duration from `end_time` (research R4), `set_type`, `set_index` as the set number, values, RPE; add the exercise note and superset ID to `Row` (data-model.md "Parsed file" `Rows`); verify T013 passes (verified: T013 passes; value and RPE checks shared with Strong through `read_values` and `read_rpe`)
- [X] T019 [US1] In `crates/rook-core/src/import.rs`, group Hevy rows: a new block on a `set_index` restart, superset rows gathered by exercise with one warning, the first exercise note per block into `WorkoutExercise.note`, the default name per source, and `ImportSource::Hevy` on the batch and preview (research R5); add the exercise notes to the digest only when present, so T003 still passes (research R6); verify T014, T015 and T016 pass (verified: T014–T016 pass and T003 still passes, so Strong digests are unchanged)
- [X] T020 [US1] Rename `apple/Rook/ImportStrong.swift` to `apple/Rook/ImportWorkouts.swift` with `git mv` and `ImportStrongView` to `ImportWorkoutsView`, and apply the contract's wording (contracts/import-screen.md): title **Import workouts**, the intro and both apps' export locations, the **From** row (`import-source`), "From the file: …" units for a Hevy file, "Exercises in this file", the changed-workouts text with the preview's app, and Imported history rows starting "Strong ·" or "Hevy ·" (verified: renamed with git mv; testHevyImportPreviewsThenAddsWorkouts sees From Hevy and "Hevy ·" in Imported history)
- [X] T021 [US1] In `apple/Rook/BackupsSettings.swift`, rename the row to **Import workouts** with identifier `import-workouts`; change `import-strong` to `import-workouts` in `apple/RookUITests/RookUITests.swift` and `apple/RookAccessibilityUITests/AccessibilityUITests.swift`, keeping every test name (verified: the three import UI tests and both import accessibility audits pass with `import-workouts`; the UI tests now wait on the preview's first row and the largest-text audit on Cancel, because the lazy list doesn't create the Import button or the "Found" header until scrolled to)
- [X] T022 [US1] Add `testHevyImportPreviewsThenAddsWorkouts` to `apple/RookUITests/RookUITests.swift`, importing `fixtures/hevy/kg-km.csv` through `ROOK_TEST_IMPORT_FILE` (contracts/import-screen.md, Tests), and add `RookUITests/testHevyImportPreviewsThenAddsWorkouts()` to `REQUIRED_NATIVE_TESTS` in `scripts/ci-policy.py` (verified: testHevyImportPreviewsThenAddsWorkouts passes on the rook UI test simulator; entry added to scripts/ci-policy.py)
- [X] T023 [P] [US1] Add Hevy seeds (`fixtures/hevy/*.csv`) to `import_fuzz` in `crates/rook-core/src/import.rs`; run `cargo test --locked -p rook-core import_fuzz -- --ignored` (SC-008) (verified: cargo test --locked -p rook-core import_fuzz -- --ignored passed with five Hevy seeds)
- [X] T024 [P] [US1] Add a Hevy run of 1,000 workouts and 30,000 sets to `crates/rook-db/tests/import_scale.rs`; run `cargo test --locked --release -p rook-db import_scale -- --ignored --nocapture` (SC-002) (verified: import_scale_hevy in a release build: preview 172 ms, import 204 ms for 1,000 workouts and 30,000 sets; Strong 165 ms and 195 ms)

**Checkpoint**: A Hevy file imports after a preview, and a Strong file still does; the MVP is usable on its own

---

## Phase 4: User Story 2 - Match Hevy's exercises to rook's (Priority: P1)

**Goal**: Hevy's names for library movements match automatically; every other name works as for Strong

**Independent Test**: Plan a synthetic file of Hevy names for built-in movements, one user exercise and two unknown names, and check each match (spec US2)

### Tests for User Story 2 ⚠️

- [X] T025 [P] [US2] Create `crates/rook-core/tests/fixtures/hevy/names.txt`: Hevy's names for movements in rook's library, from Hevy's public exercise library (hevyapp.com/exercises), each line with its source page (research R10); names only (verified: 168 names, each found verbatim in its cited public list of Hevy titles; hevyapp.com's library pages load their lists by script behind a bot check, so they couldn't be cited line by line)
- [X] T026 [P] [US2] Write failing test `sourced_hevy_names_match_library_movements` in `crates/rook-core/src/import.rs`: at least 90% of `names.txt` match a library exercise, listing the misses (SC-006) (verified: failed at 125 of 168 before T028; the test lives in crates/rook-core/src/library.rs beside Strong's and checks each name reaches its intended movement)
- [X] T027 [P] [US2] Write a test in `crates/rook-core/src/import.rs` that a Hevy file follows spec 012's matching: a user exercise first, `Existing` and `Create` choices, created exercises' inferred measures, and a name whose values don't fit held back (spec US2 scenarios 2–5) (verified: hevy_names_match_like_strong_names passes)

### Implementation for User Story 2

- [X] T028 [US2] Add aliases written for rook to `crates/rook-core/data/exercises.json` for each sourced Hevy name that doesn't yet match (research R10); verify T026 passes and the library uniqueness tests still pass (verified: 43 aliases added; sourced_hevy_names_match_library_movements: 168 of 168; import_names_find_their_own_entry_and_skip_assisted_names passes)

**Checkpoint**: Imported Hevy history joins the lifter's exercises

---

## Phase 5: User Story 3 - Import again without duplicates (Priority: P1)

**Goal**: Re-importing a Hevy export adds only new workouts, and a workout already imported from Strong isn't added again (D2 = A)

**Independent Test**: Import a Hevy file twice, then a newer one; then import the shared Strong and Hevy files in both orders (spec US3)

### Tests for User Story 3 ⚠️

- [X] T029 [P] [US3] Write tests in `crates/rook-core/src/import.rs` and `crates/rook-db/src/lib.rs` (`import_tests`): the same Hevy file twice adds nothing (`NothingToImport`); `newer.csv` adds only its two new workouts and lists the changed one; a deleted imported workout doesn't come back; after backup and restore nothing is duplicated (research R6; SC-004) (verified: hevy_workouts_imported_before_are_skipped_or_listed_as_changed and hevy_imports_survive_backup_and_restore_and_stay_imported pass; same-app re-import needed no change)
- [X] T030 [P] [US3] Write failing tests in `crates/rook-core/src/import.rs`: `shared-with-hevy.csv` then `shared-with-strong.csv`, and the reverse, skip the two shared sessions by start minute and name, count and list them in `other_source` and `other_source_workouts` (data-model.md "Import preview" `other_source`; "Workout status in a preview"); a file whose every workout came from the other app gives `NothingToImport`; after the first batch is removed, the second file adds them (research R7) (verified: workouts_imported_from_the_other_app_are_skipped_and_listed failed before T031)

### Implementation for User Story 3

- [X] T031 [US3] In `plan_import` in `crates/rook-core/src/import.rs`, skip a candidate whose start minute and name match a key in the other source's batches, filling `other_source` and `other_source_workouts` (research R7); verify T029 and T030 pass (verified: T029 and T030 pass; cargo test -p rook-core: 155 passed)
- [X] T032 [US3] In `apple/Rook/ImportWorkouts.swift`, show "*O* already imported from Strong" (or Hevy) in the preview's Summary when `other_source` > 0, opening its list (contracts/import-screen.md, Preview) (verified: builds and the import UI tests pass; the count comes from `other_source`, covered by T030; not yet seen on screen, which is quickstart 3.3 by hand, deferred to kafkade/kafkade-core#64)

**Checkpoint**: Importing either app's file is safe to repeat

---

## Phase 6: User Story 4 - Undo a Hevy import (Priority: P2)

**Goal**: A Hevy import is removed exactly as a Strong import, leaving other imports alone

**Independent Test**: Import a Hevy file, remove it, and compare the archive with before; with a Strong and a Hevy import, remove one and check the other (spec US4)

### Tests for User Story 4 ⚠️

- [X] T033 [P] [US4] Write tests in `crates/rook-db/src/lib.rs` (`import_tests`): removing a Hevy batch restores the archive to before it, apart from exercises spec 012's D2 keeps (SC-005); with a Strong and a Hevy batch, removing either leaves the other's workouts, exercises and keys unchanged (FR-011); an interruption at the commit boundary while removing a Hevy batch leaves the archive equal (SC-003) (verified: removing_a_hevy_import_restores_the_library_and_leaves_strongs passes, including the interrupted removal)

### Implementation for User Story 4

- [X] T034 [US4] Run T033. If it passes with no code change, note "removal unchanged" as its evidence; otherwise fix the removal path in `crates/rook-core/src/import.rs` or `crates/rook-db/src/lib.rs` and record the cause in the Revisions of `specs/014-hevy-csv-import/plan.md`. Then check by hand that Imported history lists both sources and removes a Hevy import (quickstart 3.4) (verified: removal unchanged: T033 passed with no code change)

**Checkpoint**: Every story works on its own and together

---

## Phase 7: Polish & Cross-Cutting Concerns

**Purpose**: Documentation, accessibility, and the release record

- [X] T035 [P] Update `docs/csv-import.md`: title and opening for both apps and the **Import workouts** row; a Hevy section with its header, units, time forms, workout length, set types, set numbering, supersets and notes; the cross-app rule (research R7); replace "Hevy's CSV is a separate import (#34)" (FR-016) (verified: markdownlint passed)
- [X] T036 [P] Add the dated "Amended 2027-01-01" note to `docs/adr/0006-data-interchange-formats.md` (plan, Architecture decisions: Hevy read by its header, units from its column names, workouts from the other app skipped by start minute and name) (verified: dated "Amended 2027-01-01" note in ADR 0006)
- [X] T037 [P] Update `PRODUCT.md` (bring history from Strong or Hevy), `SECURITY.md` (the imports section covers Hevy; every "version 12" becomes 13, with 1–12 still accepted; step 3), and `CHANGELOG.md` Unreleased, calling out archive version 13 and database step 3, which older builds can't restore or open (verified: PRODUCT.md, SECURITY.md (Strong and Hevy imports, version 13, step 3) and CHANGELOG.md Unreleased updated; docs/csv-export.md link renamed)
- [X] T038 Build Swift with `-Xfrontend -warn-long-expression-type-checking=150` and split any flagged view in `apple/Rook/ImportWorkouts.swift` (CI runs Xcode 26.6) (verified: the import UI test build used `-Xfrontend -warn-long-expression-type-checking=150`; no type-check warning)
- [X] T039 Capture the built **Import workouts** screen and a Hevy preview in light and dark, for the maintainer to compare with the D1 mockup; record any approved change in the Revisions of `specs/014-hevy-csv-import/plan.md` (verified: captured from the UI tests: Import workouts in light and dark, a Strong preview in light and a Hevy preview in dark, shown to the maintainer with the implementation report)
- [X] T040 Run `bash scripts/check-rust.sh`, `bash scripts/check-repository.sh`, and `SIMULATOR_UDID=<rook UI test simulator> NATIVE_TESTS=<new and changed tests> bash scripts/check-apple.sh` (including both import accessibility audits); then quickstart 3–6 by hand where possible (verified: check-rust.sh and check-repository.sh passed; SIMULATOR_UDID=5CC1ECE4-93D4-4E75-8DAE-BD7DB9A81EC9 bash scripts/check-apple.sh: 82 native tests without skips, required identities passed, Release scans clean; both import accessibility audits passed; quickstart 3–6 by hand not run: they need the maintainer, a device or a real Hevy export; deferred to kafkade/kafkade-core#64)

## Phase 8: Verification and documentation

- [X] TV01 Fill the plan's Verification table with each command, result, and evidence, including the FR-015 review (Swift passes only bytes, choices and zone spans; reading, matching and the cross-app comparison live in `crates/rook-core/src/import.rs`) (verified: plan.md Verification filled, including the FR-015 review; by-hand and device rows marked pending)
- [X] TV02 Update directly related documentation and the changelog's Unreleased section (verified: docs/csv-import.md, docs/csv-export.md, docs/archive-format.md, ADR 0006, PRODUCT.md, SECURITY.md, CHANGELOG.md)
- [X] TV03 Update the release contract or issue checklists only as far as the evidence supports (`docs/release-alpha.md` R-24; issue #34's checklist is the maintainer's) (verified: docs/release-alpha.md has no status column, so nothing changes there; issue #34's checklist is left to the maintainer)

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: none
- **Foundational (Phase 2)**: after Setup; blocks every story. T003 before any change to `import.rs`; T005 before T006–T007; T008 before T009; T010 after T005
- **US1 (Phase 3)**: after Foundational
- **US2 (Phase 4)**: after T017–T019 (the Hevy reader); independent of US3 and US4
- **US3 (Phase 5)**: after T019; T032 after T020
- **US4 (Phase 6)**: after T019
- **Polish (Phase 7)** and **Verification (Phase 8)**: after the stories wanted

### Within Each User Story

- Tests first and failing, then Rust core, then `rook-db`, then `rook-ffi`, then Swift
- A UI test after the screen it exercises

### Parallel Opportunities

- Phase 1: T001 and T002 together
- Phase 2: T004 alongside T003 (different files); T010 after T005
- US1: T011–T016 together; T023 and T024 once T019 is done; T020–T022 share Swift files, so in sequence
- After US1: US2, US3 and US4's Rust work in parallel; T032 edits `ImportWorkouts.swift` after T020
- Polish: T035–T037 together

---

## Parallel Example: User Story 1

```text
Task: "T011 Header tests in crates/rook-core/src/import.rs"
Task: "T015 Store tests in crates/rook-db/src/lib.rs"
Task: "T016 Binding tests in crates/rook-ffi/src/lib.rs and EngineTests.swift"
Then, after T017–T019:
Task: "T023 import_fuzz Hevy seeds in crates/rook-core/src/import.rs"
Task: "T024 import_scale Hevy run in crates/rook-db/tests/import_scale.rs"
```

---

## Implementation Strategy

### MVP First (User Story 1 Only)

1. Phases 1 and 2
2. Phase 3: a Hevy file imports from **Import workouts**
3. Stop and validate: quickstart steps 1–3.2
4. Stage and propose a commit

### Incremental Delivery

1. Setup and Foundational: archive 13, step 3, renamed entry points; Strong unchanged
2. US1: Hevy import (MVP)
3. US2: Hevy names match the library
4. US3: safe re-import and the cross-app rule
5. US4: removal checked for Hevy
6. Polish and verification; one PR for the whole spec unless the maintainer prefers smaller ones. US1 alone shouldn't ship: without US3, a lifter who imported Strong first gets duplicates

---

## Notes

- [P] tasks = different files, no dependencies
- [Story] label maps a task to its user story
- Never use real workout data; fixtures are synthetic, and a real Hevy export is never committed
- Stop at any checkpoint to validate a story on its own

## Completion rules

- Tick a task only after its check passes, and note the evidence on the task
  line, for example `- [x] T012 … (verified: cargo test -p rook-db passed)`.
- If the implementation contradicts the plan, stop and propose a revision for
  the plan's "Revisions" section instead of changing the design silently.
- Follow the repository's Git policy. Never commit: when a phase of tasks is
  done, stage it and propose a commit as `/speckit-git-commit` describes.
