# Implementation Plan: Import Strong CSV

**Branch**: `012-strong-csv-import` | **Date**: 2026-12-31 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/012-strong-csv-import/spec.md` (accepted
2026-12-31; D1 = A, D2 = A, D3 = A; revised during planning to import Strong's three
layouts and ask for units only when the file has none)

## Summary

Import a Strong CSV as finished workouts, additively, after a preview. Rust reads the file
within fixed limits (research R2), recognizes Strong's three layouts by their header
(R1), converts local dates with the export's time-zone spans (R4), matches exercise names
to user exercises and then to library aliases (R7), and builds the workouts in memory.
The preview writes nothing; Import rebuilds the same records inside one transaction and
commits only if the preview's fingerprint still matches (R10). Each import is a batch,
stored in archive version 12 with the key and digest of every workout it imported, so a
re-import adds nothing, a changed workout is listed and skipped (D3), and the batch can
be removed, keeping exercises the lifter has used since (D2, R11). Swift adds two rows
under Settings › Your data, the file picker, the preview and the list of imports.

## Technical Context

**Language/Version**: Rust 1.91 minimum, 1.100.1 pinned; Swift with Xcode 26.6 (CI)

**Primary Dependencies**: UniFFI 0.33, serde/serde_json (existing). New direct
dependency: `sha2` (MIT/Apache-2.0), already built through kafkade-core and age (R6).
No CSV or time-zone crate (R2, R4).

**Storage**: SQLCipher library through kafkade-store: migration step 2 adds `imports`;
workout and exercise bodies gain `import_batch`. Archive version 11 → 12 (R9).

**Testing**: `cargo test` (rook-core, rook-db, rook-ffi) with synthetic fixtures; an
ignored bounded fuzz test and an ignored release-mode scale test; RookKit host tests for
the bindings; one new XCUITest; accessibility audit entries

**Target Platform**: iOS 17+ iPhone (simulator for CI)

**Project Type**: Mobile app with a Rust core

**Performance Goals**: 1,000 workouts / 30,000 sets: preview under 5 s, import under
10 s, app responsive (SC-002)

**Constraints**: Offline; untrusted input with fixed limits (32 MiB, 250,000 rows); no
write before confirmation; one transaction per import or removal; no file content in
logs; rules in Rust

**Scale/Scope**: 5 engine methods, 1 new Rust module (`import`), 1 migration step,
archive v12, about 60 library aliases, 2 SwiftUI screens plus the preview, 2 documents
updated and 1 new

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Check | Result |
| --- | --- | --- |
| I. AGENTS.md governs | Read in full; no template conflict | Pass |
| II. Product truth and scope | Cites R-23, R-19, N-01, N-03, N-04, N-05, N-08 and ADR 0004/0006/0017; within #33; Hevy (#34) out of scope | Pass |
| III. Approval gates | Spec accepted with D1–D3 on 2026-12-31; the layout revision approved by the maintainer during planning and recorded in the spec; this plan awaits approval; implementation needs its own | Pass |
| IV. Evidence over claims | Verification row per FR and SC; one-source facts marked and checked in quickstart 6 or left unverified | Pass |
| V. Git and tracker boundaries | Branch from the hook; work staged, uncommitted | Pass |
| VI. Specs are not releases | Unreleased entries only; release notes must call out archive 12 and step 2 | Pass |
| Product constraints | Offline; additive; the lifter's file and data stay on device; no telemetry | Pass |
| Architecture boundaries | Parsing, matching, fingerprints and building in Rust; Swift picks the file, presents, passes choices; binding change checked from Rust and Swift | Pass |
| Security and data | Untrusted input bounded and fuzzed; encrypted storage unchanged; no copy of the file kept; nothing logged | Pass |
| Implementation and quality | Typed errors (`ImportRefused`, `NothingToImport`); no `unwrap` in user paths; versioned, data-preserving migration and archive bump with round-trip tests | Pass |
| CI and release | New UI test added to `REQUIRED_NATIVE_TESTS`; `ROOK_TEST_` hook covered by the Release scan; no tag or release | Pass |

Re-check after Phase 1 design: unchanged, all pass.

## Project Structure

### Documentation (this feature)

```text
specs/012-strong-csv-import/
├── spec.md
├── plan.md              # this file
├── research.md          # Phase 0
├── data-model.md        # Phase 1
├── quickstart.md        # Phase 1
├── contracts/
│   ├── engine-import.md # UniFFI methods
│   └── import-screen.md # screens, identifiers, wording
├── checklists/requirements.md
└── tasks.md             # /speckit-tasks, not created here
```

### Source Code (repository root)

```text
crates/rook-core/src/import.rs            # new: reader, layouts, values, zone inversion, grouping,
                                          #      matching, fit, fingerprints, preview, planned records
crates/rook-core/src/lib.rs               # pub mod import; ARCHIVE_VERSION 12; ImportBatch;
                                          #      import_batch fields; Archive::validate batch rules
crates/rook-core/src/library.rs           # import name lookup (name and aliases, hyphen-folded)
crates/rook-core/data/exercises.json      # Strong-name aliases (R7)
crates/rook-core/tests/fixtures/strong/   # new: synthetic files for each layout and edge case
crates/rook-db/src/library.rs             # migration step 2: imports table
crates/rook-db/src/lib.rs                 # read/write batches; the five operations; parse_archive
                                          #      reads 1–11 as 12
crates/rook-db/tests/import_scale.rs      # new: ignored release-mode timing
crates/rook-ffi/src/lib.rs                # engine methods, records, ImportRefused, NothingToImport
apple/Rook/ImportStrong.swift             # new: choose file, preview, matches, Imported history
apple/Rook/BackupsSettings.swift          # two rows in Your data
apple/Rook/AppModel.swift                 # worker calls; reuses ExportData's zone spans
apple/Rook/ExercisePicker.swift           # a "Create new exercise" choice when picking for an import
apple/RookUITests/RookUITests.swift       # new import UI test (ROOK_TEST_IMPORT_FILE)
apple/RookAccessibilityUITests/           # audit entries for the two screens
scripts/ci-policy.py                      # REQUIRED_NATIVE_TESTS entry
docs/archive-format.md                    # version 12 fields and history row
docs/csv-import.md                        # new: layouts, limits, matching, duplicates, removal
docs/adr/0006-data-interchange-formats.md # amendment (Architecture decisions)
SECURITY.md, PRODUCT.md, CHANGELOG.md, docs/release-alpha.md (R-23 status)
```

**Structure Decision**: The existing layout: rules in `rook-core`, storage and
transactions in `rook-db`, the boundary in `rook-ffi`, the interface in `apple/Rook`.
One new Rust module keeps import parsing apart from workout rules; it shares the
export's zone spans.

## Complexity Tracking

None: no constitution violations.

## Architecture decisions

- **ADR 0006 amendment (Proposed with this plan)**: duplicates are recognized per
  workout, by the file's local date and workout name with a digest of its rows, kept in
  the import batch; a changed workout is skipped and listed (spec D3 = A, research R6).
  Strong's three layouts are read, and the unit is asked only when the file has none
  (spec revision 2026-12-31). The amendment is a dated "Amended" note at the top of
  ADR 0006, like the ADR 0017 note, written during implementation once the maintainer
  accepts it with this plan.
- No new ADR: storing batches in the archive is spec D1 = A, within ADR 0006's "source
  tag and batch ID".

## Data, security, and recovery design *(mandatory)*

- **Migrations and compatibility**: kafkade-store step 2 creates `imports`, run on open
  like step 1; a library at step 2 is refused by older rook builds (`NewerBuild`), never
  altered. Archive 12 adds optional fields; restore converts 1–11 with no imports. A
  version 12 backup is refused by older builds with the existing "update rook" message.
  The release notes say so (AGENTS.md). Tests: step 2 on a step-1 library with data;
  archive 11 → 12; 12 round trip with batches.
- **Failure and interruption handling**: Preview reads only. Import and removal are each
  one immediate transaction, re-checking the preview's fingerprint inside it (R10);
  termination before commit leaves the earlier state, after commit the new one. A
  fingerprint mismatch returns `Conflict` and the screen previews again. A full disk
  fails the transaction and reports `Storage`. The chosen file is never written to.
- **Security boundaries**: The file is untrusted plaintext the lifter already holds. It
  crosses the FFI boundary as bytes, twice, and lives only in memory; rook keeps no copy.
  The parser bounds size, rows, columns and field length, and is fuzzed. Imported
  records are stored encrypted like any other. Issue reasons carry line numbers, not file
  content; nothing about an import is logged.
- **Unchanged guarantees**: encryption at rest (N-02), backup and restore behaviour, the
  active workout, existing workouts, routines and settings (FR-005), the CSV and JSON
  exports apart from the new archive fields, and every screen except Your data's two rows
  and the exercise picker's create choice in import mode.

## Verification *(mandatory)*

| Criterion | Command or procedure | Result | Evidence |
| --- | --- | --- | --- |
| FR-001 | UI test imports a synthetic file and shows it in History; quickstart 3.8 (airplane mode) | Pass; airplane mode deferred to kafkade/kafkade-core#64 | UI `testStrongImportPreviewsThenAddsWorkouts` imports a synthetic file into History; no network code is involved; quickstart 3.8 deferred |
| FR-002 | Rust tests: preview counts, range, matches, issues with lines; UI test checks the preview | Pass | `each_layout_is_recognized_by_its_header`, `bad_rows_are_listed_by_line_with_a_reason`, `rows_build_valid_workouts_in_order_with_rest_and_matches`; the UI test checks counts and names |
| FR-003 | Rust test: archive equal before and after preview; UI test: History unchanged after Cancel | Pass | `import_tests::preview_writes_nothing_and_import_only_adds`; the UI test cancels and finds History empty |
| FR-004 | Rust tests: no-unit file in each choice; metric and per-row files read as stated; entered units stored; UI test shows the unit picker only for a no-unit file | Pass | `units_follow_the_choice_the_header_or_each_row`; the UI tests show the unit picker for a no-unit file and "From the file: kilograms and metres" for a metric one |
| FR-005 | Rust test: every pre-existing record equal after import | Pass | `preview_writes_nothing_and_import_only_adds`: earlier exercises, workouts, routines, settings and layout unchanged |
| FR-006 | Rust tests: name, start, finish from duration, note, order | Pass | `values_markers_rpe_and_notes_follow_research_r3`, `rows_build_valid_workouts_in_order_with_rest_and_matches` |
| FR-007 | Rust tests: W/D/F/working, values per measure, RPE, notes, completed | Pass | `values_markers_rpe_and_notes_follow_research_r3`, `units_follow_the_choice_the_header_or_each_row` |
| FR-008 | Rust tests: user exercise first; alias match; case, spacing and hyphens; library alias uniqueness test | Pass | `rows_build_valid_workouts_in_order_with_rest_and_matches` (user exercise first), `choices_override_automatic_matches_and_fit_is_checked`, `strong_pattern_names_match_library_movements`, `import_names_find_their_own_entry_and_skip_assisted_names` |
| FR-009 | Rust tests: Existing and Create choices; inferred measures; UI test changes one match | Pass | `choices_override_automatic_matches_and_fit_is_checked`, `created_exercises_infer_their_measure_from_the_values`; the UI test changes a match through the picker |
| FR-010 | Rust tests: fit table; Import refused while a name doesn't fit | Pass | `choices_override_automatic_matches_and_fit_is_checked`, `assisted_loads_never_land_as_added_load`, `import_tests::choices_and_units_are_required_at_commit` |
| FR-011 | Rust tests: same file twice; newer file; changed workout; repeats in one file; after restore; after deleting an imported workout | Pass | `a_previous_batch_marks_workouts_as_imported_or_changed`, `deleted_workouts_stay_imported_and_other_zones_still_match`, `a_repeated_block_in_one_workout_is_imported_once`, `import_tests::imports_survive_backup_and_restore_and_stay_imported`; the UI test's second import adds nothing |
| FR-012 | Rust test: batch with keys and digests; marks on workouts and created exercises | Pass | `rows_build_valid_workouts_in_order_with_rest_and_matches` (keys, marks), `preview_writes_nothing_and_import_only_adds` |
| FR-013 | Rust tests: removal deletes the batch's workouts and unused exercises only; UI test removes a batch | Pass | `removing_a_batch_restores_the_library_before_it`, `removal_keeps_exercises_routines_settings_or_an_active_workout_use`; UI `testStrongImportCanBeRemoved` |
| FR-014 | Rust tests: commit-boundary interruption for import and removal leaves the earlier archive | Pass in Rust; device deferred to kafkade/kafkade-core#64 | A failure at the commit boundary leaves the archive equal for import (`a_changed_library_a_repeat_or_a_failure_changes_nothing`) and removal (`removing_a_batch_restores_the_library_before_it`); quickstart 5 needs a device |
| FR-015 | Rust tests: each limit; bad rows individually; fuzz test | Pass | `reader_limits_columns_field_length_rows_and_size`, `reader_rejects_bad_records_individually_and_reports_unclosed_quotes_where_they_open`, `import_fuzz` |
| FR-016 | Rust tests: unknown header; no importable rows | Pass | `each_layout_is_recognized_by_its_header` (unknown header, header only), `reader_limits_columns_field_length_rows_and_size` (empty, not UTF-8) |
| FR-017 | Rust tests: limits and validation; oversized workout rejected whole; notes cut with a warning | Pass | `limits_and_notes_follow_research_r5_and_r8`, `bad_rows_are_listed_by_line_with_a_reason`; every plan passes `Archive::validate` in the tests and the fuzz test |
| FR-018 | Rust test: records, progress and history include imported workouts and drop them after removal | Pass | `preview_writes_nothing_and_import_only_adds` (progress and records include imported sets), `removing_a_batch_restores_the_library_before_it` (records drop them) |
| FR-019 | Manual with the long-history file (quickstart 3.6); Rust test for a storage failure during import | Pass in Rust; timing deferred to kafkade/kafkade-core#64 | A failing insert (trigger) returns `Storage` and leaves the archive equal (`a_changed_library_a_repeat_or_a_failure_changes_nothing`); progress rows "Reading file…" and "Importing…"; quickstart 3.6 deferred |
| FR-020 | Rust tests: backup → restore keeps batches; JSON export lists them; documentation coverage test | Pass | `import_tests::imports_survive_backup_and_restore_and_stay_imported` (backup, restore, JSON export), `imports_survive_backup_and_restore_and_older_archives_have_none`, `archive_documentation_lists_every_field` |
| FR-021 | Review: no logging; no file copy in Swift (bytes in memory); search the new files for `print`/`Logger` | Pass | Review: `readImportFile` reads into memory only; no `print`, `Logger` or file write in `ImportStrong.swift` or `import.rs` outside tests; issue reasons are fixed sentences (`bad_rows_are_listed_by_line_with_a_reason` checks no name appears) |
| FR-022 | Review: Swift passes bytes, choices and zone spans only | Pass | Review: Swift passes bytes, choices and zone spans; parsing, matching, fingerprints and building are in `rook-core::import` |
| FR-023 | Accessibility audit of both screens; VoiceOver and largest text by hand (quickstart 3.7) | Partial | `testStrongImportScreensPassTheAccessibilityAudit` and `…AtAccessibilityTextSize` pass (plan Revisions: one element-less finding under the tab bar logged); VoiceOver by hand deferred to kafkade/kafkade-core#64 |
| SC-001 | Quickstart 3.5 | Deferred to kafkade/kafkade-core#64 | Quickstart 3.5 deferred |
| SC-002 | `cargo test --locked --release -p rook-db import_scale -- --ignored --nocapture` | Pass | `import_scale` (release, M-series Mac, 2026-12-31): preview 130–156 ms, import 194–485 ms for 1,000 workouts and 30,000 sets |
| SC-003 | Rust interruption tests (FR-014); quickstart 5 on a device | Pass in Rust; device deferred to kafkade/kafkade-core#64 | Commit-boundary failures for import and removal leave the archive equal; quickstart 5 needs a device |
| SC-004 | Rust test and UI test: second import adds 0 | Pass | `a_changed_library_a_repeat_or_a_failure_changes_nothing` (second import `NothingToImport`, archive equal), `a_previous_batch_marks_workouts_as_imported_or_changed`; the UI test's second import |
| SC-005 | Rust test: archive after removal equals the archive before import, apart from kept exercises' cleared marks | Pass | `removing_a_batch_restores_the_library_before_it`: after removing both imports the archive equals the one before, apart from the kept exercise |
| SC-006 | Rust test over a synthetic list of Strong's names for library movements | Pass, thin | `sourced_strong_names_match_library_movements`: both sourced names match; only two are sourced (plan Revisions) |
| SC-007 | Rust test: rook's export of a library covering every measure and set kind, imported into an empty library, reproduces every exported value | Pass | `a_rook_export_imports_with_every_value`: spec 011's `every_measure` export re-exports identically in kg and lb |
| SC-008 | `cargo test --locked -p rook-core import_fuzz -- --ignored` | Pass | `import_fuzz`: 5,000 seeded rounds (2,045 plans, all valid; 2,955 refusals); a 60,000-round run also passed |
| Research one-source facts | Quickstart 6, against a real Strong export if available | Deferred to kafkade/kafkade-core#64 | No real Strong export available yet (quickstart 6) |

## Revisions

- 2026-12-31, during implementation:
  - **Aliases (maintainer, option B)**: public sources show only two Strong names, so the
    library gained 103 aliases in Strong's "Movement (Equipment)" pattern; `names.txt`
    stays sourced-only for SC-006. Import names use the library's own normalization (case,
    spacing and punctuation), so existing aliases such as `Shoulder press machine` cover
    `Shoulder Press (Machine)` and no entry hides another (research R7).
  - **Mockup (T024)**: captured from the built preview in light and dark rather than drawn
    separately; the maintainer approved it. Back is hidden while a preview is open.
  - **Imported history**: **Remove Import** sits in each row's "…" menu; a red Remove
    button in the row failed the contrast audit (3.6:1).
  - **Contracts**: `FileUnits.Stated { weight, distance }` instead of `Metric` (a header
    may state pounds); `import_strong` returns `ImportResult` with the snapshot;
    `remove_import_batch` returns the snapshot; `Snapshot.imports` lists imports.
  - **Values**: rook's spreadsheet guard (`'=`…) is undone on import; workout exercises keep
    the file's name as performed; a negative load infers bodyweight reps; distance-and-time
    sets need both values, as rook's validation does (data-model fit table).
  - **Tests**: SC-007's round trip is in rook-core (`a_rook_export_imports_with_every_value`),
    where spec 011's `every_measure` fixture lives; US3's classification shipped with US1's
    builder, so its Rust tests passed when written. The fuzz test found a panic on a
    multi-byte duration token, fixed with a regression test.
  - **Accessibility audit**: at the largest text size the top of the preview reported
    "Dynamic Type font sizes are unsupported" with no element in three runs, and passed
    when scrolled by one swipe; the audit now logs that element-less finding while the tab
    bar is on screen, as it already does for contrast and clipping.
  - **Existing tests**: tests that pinned archive version 11 or treated migration step 2
    as "newer" were updated.
- 2026-12-31, after `/speckit-analyze` (approved by the maintainer): spec wording aligned with the design (Key Entities, FR-011, 24-hour durations); `(Assisted)` names don't fit bodyweight-reps exercises until verified, and SC-006's names come from a separately sourced fixture (research R7); the `ImportError` conversion moves to `rook-db` (T008); a storage-failure test joins T015; T010 and T048 update every "version 11" mention.
- 2026-12-31, during planning (approved by the maintainer): research found three Strong
  layouts; the spec now imports all three and asks for units only when the file has
  none (spec FR-004, Edge Cases, Assumptions, User Story 1 scenario 3).

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-31 | Plan | Maintainer approved the plan, including the ADR 0006 amendment. Implementation not yet authorized. |
| 2026-12-31 | Implementation | Maintainer authorized implementation by running `/speckit-implement`. |
| 2027-01-01 | Verification | Spec marked Implemented (merged in #175); the by-hand rows above stay pending. |
| 2027-01-01 | Verification | Maintainer moved the by-hand, device and real-export checks (quickstart 3.5–3.8, 5, 6) to kafkade/kafkade-core#64; no results reported there yet. |
