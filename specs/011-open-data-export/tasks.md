---

description: "Tasks for spec 011: open data export"
---

# Tasks: Open data export

**Input**: Design documents from `specs/011-open-data-export/`

**Prerequisites**: [plan.md](plan.md) (approved 2026-12-31), [spec.md](spec.md) (accepted
2026-12-31; D1 = A, D2 = C, D3 = A), [research.md](research.md),
[data-model.md](data-model.md), [contracts/](contracts/), [quickstart.md](quickstart.md)

**Tests**: Included. The constitution (IV, evidence over claims) and the plan's
Verification table name a test for each requirement, and AGENTS.md requires binding
changes to be checked from Rust and Swift. Write each story's tests first and see them
fail.

**Organization**: Tasks are grouped by user story so each can be built and checked on
its own. Implementation needs the maintainer's separate authorization (constitution III).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies)
- **[Story]**: US1 (Strong CSV), US2 (JSON archive), US3 (documentation)

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: The new Rust module

- [X] T001 Create `crates/rook-core/src/export.rs` with a module comment pointing to `specs/011-open-data-export/research.md`, and register it with `pub mod export;` in `crates/rook-core/src/lib.rs` (verified: `cargo test -p rook-core export` passed)

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Types, the boundary's shape, and the export screen with its warning and temporary-file handling, which both export formats use

**⚠️ CRITICAL**: No user story work can begin until this phase is complete

- [X] T002 Define `CsvUnit` (data-model.md `CsvUnit`) and `ZoneSpan` (data-model.md `ZoneSpan.from_ms`, `ZoneSpan.offset_seconds`) with `validate_zone` and `offset_at(spans, instant_ms)` (research R5: an instant before the first span uses the first span's offset), plus unit tests for every validation rule and for daylight-saving boundaries, in `crates/rook-core/src/export.rs` (verified: `zone_rules`, `offset_follows_daylight_saving_changes` passed)
- [X] T003 Add the `NothingToExport { message }` case to `RookError`, and UniFFI mirrors of `CsvUnit` and `ZoneSpan` with `From` conversions, in `crates/rook-ffi/src/lib.rs` (contracts/engine-export.md) (verified: rook-ffi `exports_cross_the_boundary_with_typed_errors` passed)
- [X] T004 [P] Add `ExportFiles` in `apple/Rook/ExportData.swift`: write bytes to `tmp/Exports/<uuid>/<file name>` with complete file protection, remove one export's folder, and sweep everything under `tmp/Exports/` (research R7). A failed write throws and removes the partly written folder (verified: ExportFilesTests passed)
- [X] T005 [P] Add app-hosted tests in `apple/RookRecoveryTests/ExportFilesTests.swift`: `ExportFiles` (write, protection attribute, remove, sweep, and a failed write into a read-only folder leaves no folder) and `ExportSession` (cancelled → nothing written; completed, cancelled or failed sharing → folder removed) (verified: 4 ExportFilesTests passed on the simulator; the simulator reports no protection class, so `.complete` is asserted only when present)
- [X] T006 Call `ExportFiles.sweep()` at launch in `apple/Rook/RookApp.swift` (verified: `ExportFiles.sweep()` in `RookApp.init`; sweep covered by ExportFilesTests)
- [X] T007 Build the export screen in `apple/Rook/ExportData.swift` per contracts/export-screen.md: format picker (`export-format`), the not-encrypted note, the **Export…** button (`export-start`) with progress, the warning alert (`export-confirm`, `export-cancel`) shown before any file exists, a share-sheet wrapper, and a sweep when the screen appears. Put the write-then-remove flow in an `ExportSession` type that the view only presents, so it can be tested without the share sheet; show the existing issue alert when writing fails (including a full disk). All strings are localization-ready, as AGENTS.md requires. Producing each format's bytes is left to US1 and US2 (verified: UI test passed; the button reads **Export** with the share icon (plan Revisions))
- [X] T008 Add the **Export unencrypted copy** row (`export-data`) after the restore row in Settings › Your data in `apple/Rook/BackupsSettings.swift`, keeping the encrypted backup first (FR-001) (verified: UI test asserts the backup row is first)

**Checkpoint**: The screen opens, warns, and cancels cleanly; no format produces a file yet

---

## Phase 3: User Story 1 - Take my training history to another app (Priority: P1) 🎯 MVP

**Goal**: A Strong-compatible CSV of every completed set, in the unit the lifter picks, after the warning

**Independent Test**: Export the CSV from a fixture with every measure type and set kind in both units; check the header byte for byte, one row per completed set in order, values matching the history screens, and that it opens in Numbers with no formula evaluated (spec US1)

### Tests for User Story 1 ⚠️

> Write these first and see them fail

- [X] T009 [P] [US1] Add a synthetic archive builder covering every `MeasureType`, every `SetKind` (including a generated warm-up), loads entered in kg and lb, assisted and added bodyweight, notes on sets, exercises and workouts, RPE and RIR, pauses, an edited finished workout, an incomplete set and an active workout, in the test module of `crates/rook-core/src/export.rs` (verified: `every_measure()` in export.rs tests)
- [X] T010 [P] [US1] Add CSV tests in `crates/rook-core/src/export.rs`: exact header (FR-007); rows only for completed sets of finished workouts, in start, exercise and set order; Set Order `1..N` with `W`, `D`, `F` (R2); each measure's columns in both `CsvUnit` values equal to `display_load`/`display_distance` (FR-008, data-model.md `CsvUnit`); Duration tokens excluding pauses; Date through `offset_at`; notes joined as `exercise note | set note` (R3); RPE kept, RIR empty; RFC 4180 quoting of commas, quotes and line breaks; the `'` prefix on text columns only and never on `-20.0` (R4); `NothingToExport` with no completed set (FR-014) (verified: 7 of 9 failed against a stub, then all passed)

### Implementation for User Story 1

- [X] T011 [US1] Implement `strong_csv(archive: &Archive, unit: CsvUnit, zone: &[ZoneSpan]) -> Result<String, ExportError>` in `crates/rook-core/src/export.rs` following research R1–R5 and the data-model rules (inclusion, Set Order, measures, notes, escaping), with no locale input (FR-009) (verified: `cargo test -p rook-core export` 11 passed)
- [X] T012 [US1] Add `Database::export_strong_csv` reading `self.archive()` and mapping `NothingToExport` in `crates/rook-db/src/lib.rs` (verified: rook-db `export_tests` passed (written with the code))
- [X] T013 [US1] Add the engine method `export_strong_csv(unit, zone)` and a Rust test of its error mapping in `crates/rook-ffi/src/lib.rs` (contracts/engine-export.md) (verified: rook-ffi test passed)
- [X] T014 [P] [US1] Add a Swift binding test calling `exportStrongCsv` on a seeded engine, including `NothingToExport`, in `apple/RookKit/Tests/RookKitTests/EngineTests.swift` (verified: `swift test --filter EngineTests` 10 passed)
- [X] T015 [US1] Add `RookModel.exportStrongCSV(unit:)` in `apple/Rook/AppModel.swift`: build `ZoneSpan`s from `TimeZone.current` from 2000-01-01 to a day after now (research R5; data-model.md `ZoneSpan.from_ms`, `ZoneSpan.offset_seconds`), call the engine on the serial worker, and map `NothingToExport` to "No completed workouts to export." (verified: UI test passed; `NothingToExport` mapped in `exportUnencrypted`)
- [X] T016 [P] [US1] Add an app-hosted test of the zone-span builder across a daylight-saving change in `apple/RookRecoveryTests/ExportFilesTests.swift` (verified: `testZoneSpansFollowDaylightSavingChanges` passed)
- [X] T017 [US1] Add the CSV option to the export screen in `apple/Rook/ExportData.swift`: the unit picker (`export-unit`, data-model.md `CsvUnit`) preselected from the lifter's unit with the footer "Hevy reads only kilograms.", and the file name `rook-strong-kg|lb-YYYY-MM-DD.csv` (FR-013). All strings are localization-ready (verified: UI test sees the units and Hevy note)
- [X] T018 [US1] Add a Debug-only fixture with every measure type and set kind, if no existing one fits, in `apple/Rook/TestFixtures.swift` (verified: not needed; the UI test reuses `history-correction` and the Rust tests cover every measure)
- [X] T019 [US1] Add the UI test `testUnencryptedExportWarnsBeforeAnyFileAndShares` in `apple/RookUITests/RookUITests.swift`: Cancel at the warning shows no share sheet; confirming a CSV export shows the share sheet; the unit is on screen; closing the sheet returns to the export screen. Use one launch for every case. Temporary files are checked by T005, not here (verified: passed in 10.7 s)
- [X] T020 [US1] Add the new UI test to `REQUIRED_NATIVE_TESTS` in `scripts/ci-policy.py`, and update `scripts/tests/test_ci_policy.py` if it counts them (verified: `python3 -m unittest discover -s scripts/tests` OK; ExportFilesTests registered too)
- [X] T021 [P] [US1] Add the ignored timing test `export_scale` (1,000 workouts, 30,000 sets, CSV under 5 s in release; SC-003) in `crates/rook-db/tests/export_scale.rs` (verified: CSV 29 ms in release)

**Checkpoint**: The CSV export works end to end and is testable on its own (MVP)

---

## Phase 4: User Story 2 - Keep a complete, readable copy of everything (Priority: P1)

**Goal**: The JSON archive, the same records as an encrypted backup, after the same warning

**Independent Test**: Export the JSON from a synthetic library and confirm it parses to the same archive as an encrypted backup's plaintext made at the same moment (spec US2)

### Tests for User Story 2 ⚠️

- [X] T022 [P] [US2] Add tests in `crates/rook-db/src/lib.rs`: the exported JSON parses to the same `Archive` as the decrypted plaintext of `export_backup` (FR-006); it is pretty-printed and states version 11; it holds no key or passphrase (FR-004); over 64 MiB returns `Operation` (verified: rook-db `export_tests` passed)

### Implementation for User Story 2

- [X] T023 [US2] Add `Database::export_archive_json` (pretty-printed `archive()`, with the backup's 64 MiB limit; research R6) in `crates/rook-db/src/lib.rs` (verified: rook-db `export_tests` passed)
- [X] T024 [US2] Add the engine method `export_archive_json` and a Rust test in `crates/rook-ffi/src/lib.rs` (verified: rook-ffi test passed)
- [X] T025 [P] [US2] Add a Swift binding test calling `exportArchiveJson` in `apple/RookKit/Tests/RookKitTests/EngineTests.swift` (verified: `testUnencryptedExportsCrossTheBindings` passed)
- [X] T026 [US2] Add `RookModel.exportArchiveJSON()` in `apple/Rook/AppModel.swift` and the JSON option with the file name `rook-YYYY-MM-DD.json` in `apple/Rook/ExportData.swift` (verified: UI test exports JSON)
- [X] T027 [US2] Extend `testUnencryptedExportWarnsBeforeAnyFileAndShares` to export the JSON in the same launch, in `apple/RookUITests/RookUITests.swift` (verified: UI test passed)
- [X] T028 [P] [US2] Extend `export_scale` with the JSON export (under 5 s) in `crates/rook-db/tests/export_scale.rs` (verified: JSON 32 ms in release)

**Checkpoint**: Both exports work independently

---

## Phase 5: User Story 3 - Understand the archive format and its history (Priority: P2)

**Goal**: One document for the archive with its version history, one for the CSV mapping, and a test that keeps the archive document complete

**Independent Test**: Review both documents against an exported JSON and CSV; the coverage test passes (spec US3, SC-004)

### Tests for User Story 3 ⚠️

- [X] T029 [P] [US3] Add the documentation-coverage tests (research R9) in `crates/rook-core/src/export.rs`: every key of a fully populated archive appears in `docs/archive-format.md`, and the 12 header names appear in `docs/csv-export.md` (both read with `include_str!`) (verified: both coverage tests passed (caught `scale`/`value`))

### Implementation for User Story 3

- [X] T030 [P] [US3] Write `docs/archive-format.md`: every field with its type, unit and meaning; IDs, UTC-millisecond times, kilogram weights and entered units; enumeration values as serialized (including `WeightUnit`'s `Kg`/`Lb` spelling); validation rules; built-in exercise names by ID from `crates/rook-core/data/exercises.json`; the version history 1–11 and how rook reads older versions today, from `migrate_v1` and the restore code in `crates/rook-db/src/lib.rs` (FR-012) (verified: coverage test and markdownlint passed)
- [X] T031 [P] [US3] Write `docs/csv-export.md`: the 12 columns with their formats, the mapping of each measure, set kind, note and effort, what is left out, the units, the escaping rules, and notes for Strong and Hevy importers (FR-011; research R1–R4) (verified: coverage test and markdownlint passed)
- [X] T032 [US3] Point `SECURITY.md`'s archive paragraph to `docs/archive-format.md`, and add the plaintext export (warning, temporary copy, no keys) to `SECURITY.md` (verified: markdownlint passed)

**Checkpoint**: All stories work and are documented

---

## Phase 6: Polish & Cross-Cutting Concerns

- [X] T033 [P] Add the export screen to the accessibility audits, as an audit and a large-text pair, in `apple/RookAccessibilityUITests/AccessibilityUITests.swift`, and register them as `scripts/ci-policy.py` requires (partial: the default size passes; the largest size fails on one "Text clipped" finding the screenshot doesn't show; left failing by the maintainer's choice and tracked in #172; closed out 2027-01-01 with #172 open; #172 fixed 2027-01-01: both audits pass)
- [X] T034 [P] Update `PRODUCT.md` (data ownership: the two exports exist), and in `docs/architecture.md` add one paragraph on exports and link `docs/archive-format.md` from the archive-history section instead of duplicating it (verified: markdownlint passed)
- [X] T035 Build Swift with `-Xfrontend -warn-long-expression-type-checking=150` and split any flagged view in `apple/Rook/ExportData.swift` (CI runs Xcode 26.6) (verified: no type-check or new warnings in changed files)
- [X] T036 Run `bash scripts/check-rust.sh`, `bash scripts/check-repository.sh`, and `SIMULATOR_UDID=<rook UI test simulator> NATIVE_TESTS=<new tests> bash scripts/check-apple.sh`; fix what fails (verified: check-rust.sh, check-repository.sh passed; check-apple.sh: 45 native tests without skips, all required identities passed)
- [X] T037 Run quickstart.md steps 3 (including the SC-001 timing) and 5 by hand (Numbers, another language and region, airplane mode, a real Strong export if available) and record the results in `specs/011-open-data-export/plan.md` (deferred by the maintainer 2027-01-01 to kafkade/kafkade-core#64, which lists quickstart 3 and 5; recorded as deferred in the plan's Verification table)

---

## Phase 7: Verification and documentation

- [X] TV01 Fill the plan's Verification table with each command, result, and evidence in `specs/011-open-data-export/plan.md` (verified: every row filled in plan.md)
- [X] TV02 Update directly related documentation and the changelog's Unreleased section (`CHANGELOG.md`: the two exports and the format documents) (verified: CHANGELOG Unreleased entries added)
- [X] TV03 Update the release contract (`docs/release-alpha.md` R-22) and #32's checklist only as far as the evidence supports (verified: the release contract tracks no status; #32 and roadmap #97 updates proposed for after merge)

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: none
- **Foundational (Phase 2)**: after Setup; blocks every story
- **US1 (Phase 3)** and **US2 (Phase 4)**: after Foundational; independent of each other
- **US3 (Phase 5)**: T030 and T031 can start after Setup; T029 needs T009 (the fully populated archive) and both documents
- **Polish (Phase 6)** and **Verification (Phase 7)**: after the stories they check

### User Story Dependencies

- **US1**: Foundational only
- **US2**: Foundational only. T027 extends US1's UI test, so if US2 is built first, it creates that test instead
- **US3**: its coverage test reuses US1's archive builder (T009)

### Within Each User Story

- Tests first and failing, then Rust core, then `rook-db`, then `rook-ffi`, then Swift
- The UI test after the screen option it exercises

### Parallel Opportunities

- Phase 2: T004 and T005 alongside T002 and T003 (Swift and Rust)
- US1: T009 and T010 together; T014, T016 and T021 alongside the Swift screen work
- US2 can run alongside US1 after Phase 2
- US3: T030 and T031 alongside any story

---

## Parallel Example: User Story 1

```text
Task: "T009 Synthetic archive builder in crates/rook-core/src/export.rs"
Task: "T010 CSV tests in crates/rook-core/src/export.rs"
Then, after T011–T013:
Task: "T014 Swift binding test in apple/RookKit/Tests/RookKitTests/EngineTests.swift"
Task: "T016 Zone-span builder test in apple/RookRecoveryTests/ExportFilesTests.swift"
Task: "T021 export_scale in crates/rook-db/tests/export_scale.rs"
```

---

## Implementation Strategy

### MVP First (User Story 1 Only)

1. Phases 1 and 2
2. Phase 3 (CSV)
3. Stop and validate: quickstart steps 1–3 for the CSV
4. Stage and propose a commit

### Incremental Delivery

1. Setup and Foundational: the screen and warning, no file yet
2. US1: the CSV export (MVP)
3. US2: the JSON export
4. US3: the documents and their coverage test
5. Polish and verification; one PR for the whole spec unless the maintainer prefers smaller ones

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
