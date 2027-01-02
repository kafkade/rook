# Implementation Plan: Import Hevy CSV

**Branch**: `014-hevy-csv-import` | **Date**: 2027-01-01 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/014-hevy-csv-import/spec.md` (accepted
2027-01-01; D1 = A, D2 = A)

## Summary

Add Hevy's workout export to spec 012's import. Rust recognizes Hevy's header beside
Strong's three layouts (research R1, R8), reads its stated units, dates, end times, set
types, exercise notes and supersets into spec 012's rows (R2–R5), and from there the
existing grouping, matching, fingerprinting, preview, commit and removal run unchanged.
A workout already imported from the other app is skipped by start minute and name and
listed (D2 = A, R7). `ImportSource` gains Hevy, so the archive moves to version 13 (R9).
Swift replaces **Import from Strong** with one **Import workouts** row that takes either
app's file (D1 = A), and the preview and Imported history name the app.

## Technical Context

**Language/Version**: Rust 1.91 minimum, 1.100.1 pinned; Swift with Xcode 26.6 (CI)

**Primary Dependencies**: UniFFI 0.33, serde/serde_json, sha2 (all existing). No new
dependency: dates are fixed forms read by hand, as for Strong (R3).

**Storage**: SQLCipher library through kafkade-store v0.4.0; no table change (batches are
JSON bodies). Archive version 12 → 13. Migration step 3, which changes no structure (P1 = A).

**Testing**: `cargo test` (rook-core, rook-db, rook-ffi) with synthetic Hevy fixtures; the
ignored fuzz and release-mode scale tests extended to Hevy; RookKit host tests for the
renamed bindings; one new XCUITest; existing UI and accessibility tests moved to the new
row identifier

**Target Platform**: iOS 17+ iPhone (simulator for CI)

**Project Type**: Mobile app with a Rust core

**Performance Goals**: 1,000 workouts / 30,000 sets: preview under 5 s, import under 10 s,
app responsive (SC-002), as for Strong

**Constraints**: Offline; untrusted input within spec 012's limits; no write before
confirmation; one transaction per import or removal; nothing from the file logged; rules
in Rust; Strong imports behave exactly as before apart from the row's name and D2

**Scale/Scope**: 1 reader added to `rook-core::import` (header, row, grouping rules);
2 engine methods renamed, 1 enum value and 3 preview fields added; archive v13 and migration
step 3; Hevy aliases as research R10 finds; 1 SwiftUI screen renamed and reworded; 7 documents
updated (csv-import, archive-format, ADR 0006, PRODUCT, SECURITY, CHANGELOG, release-alpha)

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Check | Result |
| --- | --- | --- |
| I. AGENTS.md governs | Read in full; no template conflict | Pass |
| II. Product truth and scope | Cites R-24, R-23, R-19, N-01, N-03, N-04, N-05, N-08 and ADR 0004/0006; within #34; supersets (#39) out of scope | Pass |
| III. Approval gates | Spec accepted with D1 = A, D2 = A on 2027-01-01; plan approved with P1 = A on 2027-01-01; implementation needs its own | Pass |
| IV. Evidence over claims | Verification row per FR and SC; one-source and unverified facts marked and checked in quickstart 6 or left unverified | Pass |
| V. Git and tracker boundaries | Branch from the hook; work staged, uncommitted | Pass |
| VI. Specs are not releases | Unreleased entries only; release notes must call out archive 13 and step 3 | Pass |
| Product constraints | Offline; additive; the file stays on device and in memory; no telemetry | Pass |
| Architecture boundaries | Reading, matching, cross-app comparison and building in Rust; Swift picks the file, presents, passes choices; binding change checked from Rust and Swift | Pass |
| Security and data | Untrusted input bounded and fuzzed with Hevy seeds; encrypted storage unchanged; no copy of the file kept; nothing logged | Pass |
| Implementation and quality | Typed errors reused; no `unwrap` in user paths; versioned, data-preserving archive bump with round-trip tests; Strong digests unchanged | Pass |
| CI and release | New UI test added to `REQUIRED_NATIVE_TESTS`; existing test identities unchanged; no tag or release | Pass |

Re-check after Phase 1 design: unchanged, all pass.

## Project Structure

### Documentation (this feature)

```text
specs/014-hevy-csv-import/
├── spec.md
├── plan.md              # this file
├── research.md          # Phase 0
├── data-model.md        # Phase 1
├── quickstart.md        # Phase 1
├── contracts/
│   ├── engine-import.md # UniFFI changes
│   └── import-screen.md # screen changes, identifiers, wording
├── checklists/requirements.md
└── tasks.md             # /speckit-tasks, not created here
```

### Source Code (repository root)

```text
crates/rook-core/src/import.rs            # plan_import (renamed); Hevy header and rows; set-index
                                          #      restarts and superset gathering; Hevy digest part;
                                          #      cross-source skip (R7); source on the preview
crates/rook-core/src/lib.rs               # ImportSource::Hevy; ARCHIVE_VERSION 13
crates/rook-core/data/exercises.json      # Hevy-name aliases (R10)
crates/rook-core/tests/fixtures/hevy/     # new: synthetic files, names.txt, README.md
crates/rook-db/src/lib.rs                 # renamed operations; parse_archive reads 12 as 13
crates/rook-db/src/library.rs             # migration step 3 (P1 = A)
crates/rook-db/tests/import_scale.rs      # a Hevy run
crates/rook-ffi/src/lib.rs                # renamed methods; ImportSource::Hevy; preview fields
apple/Rook/ImportWorkouts.swift           # renamed from ImportStrong.swift; wording per contract
apple/Rook/BackupsSettings.swift          # "Import workouts" row
apple/Rook/AppModel.swift, Storage.swift  # renamed calls
apple/RookKit/Tests/RookKitTests/EngineTests.swift  # renamed methods; a Hevy import
apple/RookUITests/RookUITests.swift       # import-workouts; new Hevy UI test and fixture
apple/RookAccessibilityUITests/AccessibilityUITests.swift  # import-workouts
scripts/ci-policy.py                      # REQUIRED_NATIVE_TESTS entry
docs/csv-import.md                        # Hevy layout, cross-app rule
docs/archive-format.md                    # version 13
docs/adr/0006-data-interchange-formats.md # amendment note (Architecture decisions)
SECURITY.md, PRODUCT.md, CHANGELOG.md, docs/release-alpha.md (R-24 status)
```

**Structure Decision**: The existing layout, as spec 012: rules in `rook-core`, storage
and transactions in `rook-db`, the boundary in `rook-ffi`, the interface in `apple/Rook`.
The Hevy reader lives in the same `import` module so both readers produce one row type.

## Complexity Tracking

None: no constitution violations.

## Architecture decisions

- **ADR 0006 amendment (Proposed with this plan)**: Hevy's workout export is read by its
  header; its units come from its column names; and a workout imported from one app is
  skipped when the other app's file has it with the same start minute and name (spec
  D2 = A, research R7). Written during implementation as a dated "Amended" note at the
  top of ADR 0006, like spec 012's, once the maintainer accepts it with this plan.
- **Plan decision P1: mark libraries holding a Hevy import for older builds**.
  A Hevy batch is stored in the existing `imports` table, which a build from spec 012
  knows. Such a build would open the library, fail to read the batch's `"hevy"` source,
  and report a storage error; nothing is changed (research R9).
  - **Options**: A: add migration step 3 (`import_sources`, SQL `SELECT 1;`), run on every
    open, so builds that know two steps refuse the library with "made by a newer rook"
    and ask for an update, as spec 012's step 2 did. Costs one step that changes no
    structure, which kafkade-store allows. B: no step; an older build shows a storage
    error on a library with a Hevy import. C: no step now; older builds aren't in use
    and no real data exists, so accept B's behaviour until a later step adds structure.
  - **Recommendation**: A. An older build then says what's wrong instead of looking like
    a damaged library, and it's the path spec 012 already tested. B and C leave a
    misleading error if an earlier build is ever installed over this one.
  - **Status**: Decided 2027-01-01: A (the recommendation)
- No new ADR: the source value is within ADR 0006's "source tag".

## Data, security, and recovery design *(mandatory)*

- **Migrations and compatibility**: Archive 13 adds the `"hevy"` source value; version 12
  reads unchanged; a version 13 backup is refused by older builds with the existing
  "newer rook version" message. Step 3 (P1 = A) marks every library on its next open;
  older builds then refuse it as `NewerBuild`, never altering it. Strong batches and their
  digests are unchanged, so every existing import stays "already imported". The release
  notes call out archive 13 and step 3. Tests: archive 12 → 13; 13 round trip with a
  Hevy batch; step 3 on a step-2 library with imports.
- **Failure and interruption handling**: Unchanged from spec 012: preview reads only;
  import and removal are each one transaction re-checking the preview's fingerprint; a
  full disk reports `Storage` and changes nothing.
- **Security boundaries**: Unchanged: the file is untrusted plaintext, crosses the FFI
  boundary as bytes and lives only in memory; the Hevy reader is bounded by the same
  limits and fuzzed; issue reasons are fixed sentences with line numbers only; nothing
  about an import is logged.
- **Unchanged guarantees**: encryption at rest (N-02); backup and restore; existing
  workouts, routines, exercises and settings (spec 012, FR-005); Strong imports' reading,
  keys and digests; the CSV and JSON exports apart from the archive version; every screen
  except Your data's row and the import screens' wording.

## Verification *(mandatory)*

| Criterion | Command or procedure | Result | Evidence |
| --- | --- | --- | --- |
| FR-001 | UI test `testHevyImportPreviewsThenAddsWorkouts`; quickstart 3.6 (airplane mode) | Pass; airplane mode deferred to kafkade/kafkade-core#64 | UI `testHevyImportPreviewsThenAddsWorkouts` imports a synthetic Hevy file into History; no network code is involved; quickstart 3.6 deferred |
| FR-002 | Rust tests reusing spec 012's preview, choices, commit and removal with Hevy fixtures; spec 012's tests pass through `plan_import` | Pass | Spec 012's tests pass through `plan_import`; Hevy files use the same preview, choices, commit and removal (`hevy_files_preview_without_writing_and_import_only_their_workouts`, `hevy_names_match_like_strong_names`, `removing_a_hevy_import_restores_the_library_and_leaves_strongs`) |
| FR-003 | Rust test: Hevy header in any order and case; missing required column refused; unknown columns listed | Pass | `hevy_headers_are_recognized_in_any_order_and_case`: upper case and another order, a missing `set_type`, a header with no value column, and unknown and repeated columns listed |
| FR-004 | Rust test: each weight and distance unit combination; entered units stored; no unit needed at commit; UI test sees no unit picker | Pass | `hevy_units_come_from_the_header_and_need_no_choice`: kg with km, lb with km, entered units stored, commit with no unit; the UI test finds no unit picker |
| FR-005 | Rust tests: grouping by start and title; end time; description as note; file order | Pass | `hevy_workouts_last_until_their_end_time`, `hevy_rows_build_workouts_as_the_file_states` (start, end, description as the note, file order) |
| FR-006 | Rust tests: exercise blocks by title and set-index restart; superset gathering; exercise notes | Pass | `hevy_rows_build_workouts_as_the_file_states`: both superset orders give the same exercises, a `set_index` restart starts a new exercise, exercise notes kept; `hevy_notes_are_cut_and_repeated_sets_kept_once` |
| FR-007 | Rust test: set types, values per measure, RPE, completed | Pass | `hevy_rows_build_workouts_as_the_file_states`: warm-up, working, drop, failure and an unknown type with a warning; weights, reps, time, distance and RPE; every set complete |
| FR-008 | Rust test over `fixtures/hevy/names.txt` (SC-006); library alias uniqueness test | Pass | `sourced_hevy_names_match_library_movements`: 168 of 168; `import_names_find_their_own_entry_and_skip_assisted_names` passes with the 43 new aliases |
| FR-009 | Rust tests: same Hevy file twice; newer file; changed workout; after deleting an imported workout; after restore; Strong digests unchanged | Pass | `hevy_workouts_imported_before_are_skipped_or_listed_as_changed` (twice, newer, changed, deleted), `hevy_imports_survive_backup_and_restore_and_stay_imported`, `strong_keys_and_digests_are_unchanged` |
| FR-010 | Rust tests: Strong then Hevy, Hevy then Strong; listed as imported from the other app; re-import after removal adds them | Pass | `workouts_imported_from_the_other_app_are_skipped_and_listed`: both orders, matched to the minute, listed, `NothingToImport` when every workout came from the other app, added after the first import is removed |
| FR-011 | Rust test: batch source Hevy; removal of one source's batch leaves the other's; UI test finds "Hevy ·" in Imported history | Pass | `removing_a_hevy_import_restores_the_library_and_leaves_strongs`; `hevy_files_preview_without_writing_and_import_only_their_workouts` (source Hevy); the UI test finds "Hevy ·" in Imported history |
| FR-012 | Rust tests: unknown header refused with the new message; a Strong header never read as Hevy or the reverse | Pass | `hevy_headers_are_recognized_in_any_order_and_case` (new refusal; Strong still Strong; semicolons refused), `each_layout_is_recognized_by_its_header` |
| FR-013 | Fixture-based Rust tests above; `cargo test --locked -p rook-core import_fuzz -- --ignored` with Hevy seeds | Pass | Fixtures in `crates/rook-core/tests/fixtures/hevy/`; the tests above; `cargo test --locked -p rook-core import_fuzz -- --ignored` passed with Hevy seeds |
| FR-014 | UI test opens **Import workouts**; accessibility audits with `import-workouts`; VoiceOver and largest text by hand (quickstart 3.6) | Pass (automated); VoiceOver by hand deferred to kafkade/kafkade-core#64 | UI tests open **Import workouts** (`import-workouts`); `testStrongImportScreensPassTheAccessibilityAudit` and `…AtAccessibilityTextSize` pass; quickstart 3.6 deferred |
| FR-015 | Review: Swift passes bytes, choices and zone spans only; reading and matching in `rook-core::import` | Pass | Review: Swift passes only bytes, choices and zone spans (`AppModel.previewImport`, `EngineCommand.importWorkouts`); reading, matching and the cross-app comparison are in `crates/rook-core/src/import.rs` |
| FR-016 | Review of `docs/csv-import.md`; markdownlint | Pass | `docs/csv-import.md` describes Hevy's layout, each column and the cross-app rule; markdownlint passed |
| SC-001 | Quickstart 3.5 | Deferred to kafkade/kafkade-core#64 | Quickstart 3.5 deferred |
| SC-002 | `cargo test --locked --release -p rook-db import_scale -- --ignored --nocapture` (Hevy run) | Pass | `import_scale_hevy` (release, M-series Mac, 2027-01-01): preview 172 ms, import 204 ms for 1,000 workouts and 30,000 sets |
| SC-003 | Rust interruption tests with a Hevy file (spec 012's commit-boundary tests); quickstart 5 on a device | Pass in Rust; device deferred to kafkade/kafkade-core#64 | An interruption at the commit boundary leaves the archive equal for a Hevy import and removal (`hevy_files_preview_without_writing_and_import_only_their_workouts`, `removing_a_hevy_import_restores_the_library_and_leaves_strongs`); quickstart 5 needs a device |
| SC-004 | Rust test and UI test: a second Hevy import adds 0 | Pass | `hevy_workouts_imported_before_are_skipped_or_listed_as_changed`: a second plan adds 0 and commits `NothingToImport` |
| SC-005 | Rust test: archive after removing a Hevy batch equals the archive before it, apart from kept exercises | Pass | `removing_a_hevy_import_restores_the_library_and_leaves_strongs`: the archive after removal equals the one before |
| SC-006 | Rust test over the sourced Hevy names fixture: at least 90% match | Pass | `sourced_hevy_names_match_library_movements`: 168 of 168 sourced names reach their movement (125 before the aliases) |
| SC-007 | Rust test: every fixture value appears in the built workouts as stated | Pass | `hevy_rows_build_workouts_as_the_file_states` checks every value in `kg-km.csv`; `hevy_units_come_from_the_header_and_need_no_choice` the pound file |
| SC-008 | `cargo test --locked -p rook-core import_fuzz -- --ignored` | Pass | `cargo test --locked -p rook-core import_fuzz -- --ignored`: 5,000 seeded rounds with ten seeds, no panic, every plan valid |
| Research one-source and unverified facts | Quickstart 6, against a real Hevy export if available | Deferred to kafkade/kafkade-core#64 | No real Hevy export available yet (quickstart 6) |

## Revisions

- 2027-01-01, during implementation:
  - **Hevy names (research R10)**: hevyapp.com's exercise pages load their lists by script
    behind a bot check, so `fixtures/hevy/names.txt` cites public lists of Hevy's titles
    (FitNotes2Hevy's `hevy.txt` and mapping, and an API-derived registry); each of the 168
    names was checked verbatim against its source. 43 became aliases. The SC-006 test sits
    in `crates/rook-core/src/library.rs` beside Strong's and checks each name reaches the
    movement it names, not just any exercise.
  - **Reader**: value and RPE checks are shared by both readers (`read_values`, `read_rpe`);
    a row's unreadable duration now carries its own warning, so Hevy says the end time is
    missing. `RowOutcome::Row` is boxed (Clippy, larger row). Strong's keys and digests are
    pinned by `strong_keys_and_digests_are_unchanged`.
  - **Tests**: adding the **From** row lengthened the preview, and the lazy list doesn't
    create **Import** or the "Found" header until scrolled to, so the import UI tests wait on
    `import-source` and the largest-text audit on Cancel. The preview's other-app row has the
    identifier `import-other-source`. The Strong UI test captures the start screen in light;
    the Hevy UI test runs in dark and captures the start screen and preview.
  - **Removal**: T033 passed with no change; removal is source-independent as planned.

- 2027-01-01, after `/speckit-analyze` (approved by the maintainer): the spec's data section names
  migration step 3, its file-from-either-app edge case states D1 = A's outcome, and unknown set
  types warn; the data model splits `other_source` into a count and `other_source_workouts`;
  the scope line is corrected; T005 maps the new source in `rook-ffi` so the workspace keeps
  building, T033 adds an interrupted Hevy removal, T034 has a definite outcome, and TV01 names
  the FR-015 review. Scope unchanged.

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2027-01-01 | Plan | Maintainer approved the plan with the recommendations: P1 = A and the ADR 0006 amendment. Implementation not yet authorized. |
| 2027-01-01 | Implementation | Maintainer authorized implementation by running `/speckit-implement`. |
| 2027-01-01 | Verification | Merged in #181. Maintainer moved the by-hand, device and real-export checks (quickstart 3, 5, 6) to kafkade/kafkade-core#64; no results reported there yet. Spec marked Implemented. |
