# Implementation Plan: Open data export

**Branch**: `011-open-data-export` | **Date**: 2026-12-31 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/011-open-data-export/spec.md` (accepted
2026-12-31; D1 = A, D2 = C, D3 = A)

## Summary

Add two unencrypted exports beside the encrypted backup: the JSON archive and a
Strong-compatible CSV. Rust builds both files: the archive the backup contains, pretty
printed, and a 12-column CSV with one row per completed set, using Strong's conventions
for dates, durations, set markers and notes (research R1–R4). Swift adds an export screen
under Settings › Your data that asks for the format and, for CSV, the unit. It warns before
every export, then hands the bytes to the share sheet through a temporary file it deletes
afterwards (R7). Two documents in `docs/` describe the archive, with its version history,
and the CSV mapping, and a test keeps the archive document complete (R9). The
unencrypted-copy rules follow kafkade-core's design in rook until its Phase 2 shared code
ships (D1 = A).

## Technical Context

**Language/Version**: Rust 1.91 minimum, 1.100.1 pinned; Swift with Xcode 26.6 (CI)

**Primary Dependencies**: UniFFI 0.33, serde/serde_json (existing). No new dependency
(R5 avoids a time-zone crate).

**Storage**: Unchanged (SQLCipher library; archive version 11). Temporary export files in
the app's `tmp/Exports/`, deleted after sharing.

**Testing**: `cargo test` (rook-core, rook-db, rook-ffi); RookKit host tests; one new
XCUITest; a documentation-coverage test (R9)

**Target Platform**: iOS 17+ iPhone (simulator for CI)

**Project Type**: Mobile app with a Rust core

**Performance Goals**: 1,000 workouts / 30,000 sets exported in under 5 s each, app
responsive (SC-003)

**Constraints**: Offline; plaintext only after the warning; no keys in files; output
identical across languages and regions; formatting in Rust

**Scale/Scope**: 2 engine methods, 1 new Rust module, 1 new SwiftUI screen, 2 documents

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Check | Result |
| --- | --- | --- |
| I. AGENTS.md governs | Read in full; no template conflict | Pass |
| II. Product truth and scope | Cites R-22, N-01, N-03, N-05, N-08 and ADR 0006/0017; stays within #32 | Pass |
| III. Approval gates | Spec accepted and D1–D3 chosen by the maintainer on 2026-12-31; this plan awaits approval; implementation needs its own | Pass |
| IV. Evidence over claims | Verification table names a check per FR and SC; one-source facts marked unverified until checked | Pass |
| V. Git and tracker boundaries | Branch from the hook; work left staged, uncommitted | Pass |
| VI. Specs are not releases | Adds Unreleased entries only | Pass |
| Product constraints | Offline (N-01); ownership is the goal; privacy: only on request, after the warning | Pass |
| Architecture boundaries | Rules and formatting in Rust; Swift presents and moves bytes; UniFFI change checked from Rust and Swift | Pass |
| Security and data | Encryption unchanged; no keys in exports; temporary copies removed and swept; no logging of contents | Pass |
| Implementation and quality | Typed errors (`NothingToExport`); no `unwrap` in user paths; no schema change | Pass |
| CI and release | New UI test added to `REQUIRED_NATIVE_TESTS`; no tag or release | Pass |

Re-check after Phase 1 design: unchanged, all pass.

## Project Structure

### Documentation (this feature)

```text
specs/011-open-data-export/
├── spec.md
├── plan.md              # this file
├── research.md          # Phase 0
├── data-model.md        # Phase 1
├── quickstart.md        # Phase 1
├── contracts/
│   ├── engine-export.md # UniFFI methods
│   └── export-screen.md # screen, warning, identifiers
├── checklists/requirements.md
└── tasks.md             # /speckit-tasks, not created here
```

### Source Code (repository root)

```text
crates/rook-core/src/export.rs      # new: CSV rows, formatting, escaping, zone spans
crates/rook-core/src/lib.rs         # pub mod export
crates/rook-db/src/lib.rs           # export_archive_json, export_strong_csv on Database
crates/rook-ffi/src/lib.rs          # engine methods, CsvUnit, ZoneSpan, NothingToExport
apple/Rook/ExportData.swift         # new: export screen, warning, share sheet, ExportFiles, ExportSession
apple/Rook/BackupsSettings.swift    # "Export unencrypted copy" row in Your data
apple/Rook/AppModel.swift           # worker calls and zone spans
apple/Rook/RookApp.swift            # sweep tmp/Exports at launch
apple/Rook/TestFixtures.swift       # fixture with every measure type and set kind, if none fits
apple/RookUITests/RookUITests.swift # new export UI test
scripts/ci-policy.py                # REQUIRED_NATIVE_TESTS entry
docs/archive-format.md              # new: JSON archive and version history
docs/csv-export.md                  # new: Strong CSV mapping
SECURITY.md, PRODUCT.md, CHANGELOG.md, docs/release-alpha.md (R-22 status)
```

**Structure Decision**: The existing layout: rules in `rook-core`, storage access in
`rook-db`, the boundary in `rook-ffi`, the interface in `apple/Rook`. One new Rust module
keeps export formatting apart from workout rules.

## Complexity Tracking

None: no constitution violations.

## Architecture decisions

- None new. ADR 0006 already decides the formats, the warning and the unit in the file
  name; ADR 0017 makes the unencrypted export a separate choice. The rook-side
  implementation of kafkade-core's unencrypted-copy rules (D1 = A) is temporary, and is
  replaced when rook adopts kafkade-core Phase 2; that adoption gets its own spec.

## Data, security, and recovery design *(mandatory)*

- **Migrations and compatibility**: Unchanged. No schema, store, or archive version
  change. The JSON export is version 11 and restore already reads it; importing it isn't
  offered (out of scope).
- **Failure and interruption handling**: Export reads only. A failure in Rust returns a
  typed error and nothing is written. A failure writing the temporary file reports the
  error and removes the folder. Termination while the share sheet is open leaves a
  temporary folder, which the launch sweep removes. Cancel at the warning writes nothing.
- **Security boundaries**: Plaintext crosses the FFI boundary as bytes only after
  confirmation, and lives in memory and the protected temporary file until sharing ends.
  No key, passphrase, or path crosses. Nothing about an export is logged. The database,
  its key, and encrypted backups are unchanged.
- **Unchanged guarantees**: encryption at rest (N-02), backup and restore, the active
  workout, history and records, and every existing screen except the new row in Your
  data.

## Verification *(mandatory)*

| Criterion | Command or procedure | Result | Evidence |
| --- | --- | --- | --- |
| FR-001 | UI test: Your data lists backup first, then the export row; manual review | Pass | `testUnencryptedExportWarnsBeforeAnyFileAndShares`: the encrypted-backup row is above `export-data` |
| FR-002 | UI test: the warning appears before the share sheet, and Cancel shows no share sheet. App-hosted test: a cancelled `ExportSession` writes nothing to `tmp/Exports` | Pass | UI test: warning before the share sheet, Cancel shows none; `ExportFilesTests.testASessionKeepsItsFileOnlyWhileSharing`: a cancelled session writes nothing |
| FR-003 | Code review: no export call outside the confirmed action | Pass | Review: `RookModel.exportUnencrypted` is called only from the warning's Export action (`ExportData.swift`) |
| FR-004 | Rust test: exported JSON and CSV contain no key or passphrase fields; review of the archive model | Pass | `export_tests::json_export_is_the_backups_archive` (no key, passphrase or secret); the CSV is built only from set, exercise and workout fields |
| FR-005 | App-hosted tests: `ExportSession` removes its folder when sharing completes, is cancelled, or fails, and a failed write leaves no folder; the launch sweep removes leftovers | Pass; protection class on a device deferred to kafkade/kafkade-core#64 | `ExportFilesTests` (remove, sweep, failed write, session); launch sweep in `RookApp.init`. UI tests (#184): closing the real share sheet leaves no temporary file (`testUnencryptedExportWarnsBeforeAnyFileAndShares`), nor does a save of each format (`testUnencryptedExportsAreSavedAndDontFollowTheRegion`). The simulator reports no file protection class, so `.complete` needs a device (quickstart 3) |
| FR-006 | Rust test: exported JSON parses to the same `Archive` as the backup's plaintext | Pass | `export_tests::json_export_is_the_backups_archive`: equal to the decrypted backup, includes the active workout |
| FR-007 | Rust tests: exact header; row per completed set; order | Pass | `export::tests::header_and_rows_follow_strong`, `rows_run_in_start_order` |
| FR-008 | Rust test: values equal `display_load`/`display_distance` in each unit; UI test checks the unit on screen and in the file name | Pass | `export::tests::values_match_the_history_screens` (kg and lb, `display_load`/`display_distance`); UI test shows the units |
| FR-009 | Rust test: output has no locale input; quickstart step 3.4 | Pass | Formatting takes no locale input (`export.rs`). `testUnencryptedExportsAreSavedAndDontFollowTheRegion` (#184) exports under `en_US` and `de_DE` (where rook formats 1.5 as "1,5"): ISO dates, "129.27" and "220.46", and every field after the date identical |
| FR-010 | Rust tests: quoting and formula prefixes (R4) | Pass | `export::tests::formula_prefix_only_on_text`, `workout_notes_repeat_and_quote_line_breaks` |
| FR-011 | Review of `docs/csv-export.md`; Rust test that it lists the 12 columns (R9) | Pass | `export::tests::csv_documentation_lists_the_header`; `docs/csv-export.md` reviewed |
| FR-012 | Rust documentation-coverage test (R9); review of version history 1–11 | Pass | `export::tests::archive_documentation_lists_every_field` (it caught `scale`/`value` missing, since fixed); version history 1–11 from the commits that raised `ARCHIVE_VERSION` |
| FR-013 | Review of file names in the UI test and `contracts/export-screen.md` | Pass | Review: `UnencryptedExport.fileName(on:)` gives `rook-YYYY-MM-DD.json` and `rook-strong-kg-YYYY-MM-DD.csv` or `rook-strong-lb-…`, local date |
| FR-014 | Rust test: `NothingToExport`; UI test or manual check of the message | Pass; message manual | `export::tests::nothing_to_export_without_a_completed_set`, `export_tests::csv_export_with_nothing_finished`, `EngineTests.testUnencryptedExportsCrossTheBindings`; the alert wording is in `AppModel.exportUnencrypted` |
| FR-015 | Manual with the long-history fixture: progress within 0.5 s, controls keep responding; app-hosted test of the failed-write path | Pass; timing deferred to kafkade/kafkade-core#64 | `ExportFilesTests.testAFailedWriteLeavesNoFolder`; progress row in `ExportData.swift`; quickstart 3.6 not yet run |
| FR-016 | Manual: export in airplane mode | Deferred to kafkade/kafkade-core#64 | No network code is involved; quickstart (airplane mode) not yet run |
| FR-017 | Accessibility audit of the export screen (existing audit target); VoiceOver and largest text by hand | Pass (automated); VoiceOver by hand deferred to kafkade/kafkade-core#64 | `testUnencryptedExportScreensPassTheAccessibilityAudit` and `…AtAccessibilityTextSize` pass since #172 was fixed (2027-01-01): the Export button's label is an icon and text instead of a `Label` |
| FR-018 | Review: formatting only in `rook-core::export`; Swift passes unit and zone spans | Pass | Review: formatting in `rook-core::export`; Swift passes the unit and `ZoneSpan`s and moves bytes |
| SC-001 | Manual timing from Settings to a saved file | Deferred to kafkade/kafkade-core#64 | Quickstart 3.5 not yet run |
| SC-002 | UI test (FR-002) | Pass | `testUnencryptedExportWarnsBeforeAnyFileAndShares` (10.7 s) |
| SC-003 | `cargo test --locked --release -p rook-db export_scale -- --ignored` | Pass | `export_scale` (release, M-series Mac, 2026-12-31): CSV 29 ms, JSON 32 ms for 1,000 workouts and 30,000 sets |
| SC-004 | Documentation-coverage test (R9) | Pass | `archive_documentation_lists_every_field` |
| SC-005 | Rust test of a library covering every measure and set kind; quickstart 3.3 in Numbers | Pass in Rust; Numbers deferred to kafkade/kafkade-core#64 | Every measure and set kind in `export::tests`; quickstart 3.3 not yet run |
| SC-006 | Quickstart 3.4 | Pass | `testUnencryptedExportsAreSavedAndDontFollowTheRegion` (#184): both CSVs match apart from the date column, which differs by the seconds between launches because the fixture dates workouts from launch time |
| Research one-source facts | Quickstart step 5, against a real Strong export if available | Deferred to kafkade/kafkade-core#64 | No real Strong export available yet (quickstart 5) |

## Revisions

- 2026-12-31, during implementation:
  - **Screen**: the button reads **Export** with the share icon (not "Export…"), and the
    format and unit pickers are inline under **Format** and **Units** headers, so long
    labels wrap at accessibility sizes. contracts/export-screen.md updated.
  - **Accessibility audit**: at the largest text size the audit reports the Export label
    as clipped on the JSON screen, though its screenshot shows it whole. A plain-text
    label instead trips "Dynamic Type partially unsupported" at the default size. The
    maintainer chose to leave the audit failing and track it in #172.
  - **#172 fixed (2027-01-01)**: the finding followed the Label wherever it sat on screen
    (mid-screen too) and whatever its word ("Share" too), so it wasn't the tab bar's fade.
    An `HStack` of the icon, hidden from VoiceOver, and the text passes at every size and
    looks the same; the whole accessibility suite passes.
  - **Tests**: the rook-db export tests live in `lib.rs`'s `export_tests` module and were
    written with the code; the CSV tests in `rook-core` were written first and failed (7
    of 9) against a stub. App-hosted `ExportFilesTests` are also listed in
    `REQUIRED_NATIVE_TESTS`, as app-hosted tests are.
  - **Fixture**: no new Swift fixture; the UI test reuses `history-correction`, and the
    Rust tests cover every measure and set kind.

- 2026-12-31, after `/speckit-analyze` (approved by the maintainer): the screen's write-then-remove flow moves into an `ExportSession` type, so app-hosted tests can check that cancelled, completed and failed exports leave no temporary file (a UI test can't see the app's `tmp/`). FR-002, FR-005 and FR-015 verification rows updated; SC-003 is measured in a release build on the CI Mac; the spec wording fixes are listed in its Approval table.

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-31 | Plan | Maintainer approved the plan. Implementation not yet authorized. |
| 2026-12-31 | Implementation | Maintainer authorized implementation by running `/speckit-implement`. |
| 2027-01-01 | Verification | Maintainer deferred quickstart 3 and 5 by hand to kafkade/kafkade-core#64; no results reported there yet. The largest-text audit finding stays open in #172. Spec marked Implemented (merged in #173). |
