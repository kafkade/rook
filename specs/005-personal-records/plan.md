# Implementation Plan: Estimated 1RM and personal records

**Branch**: chosen by the maintainer (Spec Kit's Git extension is not installed) | **Date**: 2026-12-23 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/005-personal-records/spec.md` (accepted 2026-12-23; D1 = C, D2 = B, D3 = B, D4 = A, D5 = C with mockup A)

**Status**: Implemented 2026-12-23 (merged in #140). Accepted 2026-12-23; implementation authorized 2026-12-23. All local and hosted checks pass.

## Summary

Show records honestly, when they happen and in History. A new platform-free Rust module (`rook-core/src/records.rs`) computes a record book in one chronological pass over the stored sets each time a snapshot is built:

- **Markers:** each set's record types, with the first session of each exercise as a baseline (D3) and markers kept on the sets that were records when performed (D4).
- **Records list:** each exercise and measure's current bests, including the most reps at each weight on an at-or-above basis (D2), and Epley e1RM for 1–12 reps.

Nothing is stored, so edits, deletions, merges, restores, and future imports are reflected automatically. Swift shows treatment A's quiet line ("Record · Heaviest weight · Estimated 1RM") under completed set rows and History rows, and a Records section in Progress after the chart. There's no schema or archive change. See [research.md](research.md) for each decision.

## Technical Context

**Language/Version**: Rust (workspace minimum 1.91, pinned 1.100.1) for `rook-core` and `rook-ffi`; Swift/SwiftUI for the iOS app (CI Xcode 26.6).

**Primary Dependencies**: UniFFI 0.33; serde and SQLCipher unchanged. No new dependencies.

**Storage**: Unchanged. Records are derived in memory; store schema 11 and archive 10 stay as they are.

**Testing**:

- Rust unit tests in `rook-core`, including a release-mode timing test that is ignored by default.
- A `rook-db` restore test and `rook-ffi` tests.
- Swift transport tests (`EngineTests.swift`).
- One UI test with the Debug-only `ROOK_FIXTURE=records-history`.
- The local accessibility audit.

**Target Platform**: iPhone on iOS 17+ (simulator in CI). The macOS app's records view is #109.

**Project Type**: A mobile app with a Rust core and UniFFI bindings.

**Performance Goals**: The record book for 1,000 workouts of 20 sets builds in under 50 ms in a release build (SC-004, R9). Markers update with the snapshot that follows a set completion.

**Constraints**:

- Rules live in Rust (N-05); nothing is stored (ADR 0007).
- No gamification: no streaks, badges, sounds, or notifications (FR-014).
- Offline (N-01).
- The Apple CI time budget (#126, #130): one new UI test with no relaunch.

**Scale/Scope**: Every completed set in the archive per snapshot; nine record types; one Progress section.

R1–R10 in [research.md](research.md) resolve every unknown. The Progress records list mockup (`records-list.png`, R8) was approved with the plan.

## Constitution Check

*Checked before research and again after design (2026-12-23).*

| Principle | Result |
| --- | --- |
| I. `AGENTS.md` governs | Pass. The rules (counting, ordering, Epley, record types, baseline, ties) are in Rust; Swift only formats and lays out. The new export returns an optional value and never panics. |
| II. Product truth and scope | Pass. Traces to R-19, with R-16, R-23, R-20, R-10, N-01, N-03, N-05, and N-08. Nothing beyond spec 005; Progress's chart calculation stays as it is for #30. |
| III. Approval gates | Pass. Spec, D1–D5, and D5's treatment were accepted on 2026-12-23. Plan and the records list mockup accepted 2026-12-23; implementation isn't authorized. |
| IV. Evidence over claims | Pass. Every FR and SC has a named check below; none needs hardware. |
| V. Git and tracker boundaries | Pass. No Git or tracker changes are planned. |
| Security and data boundaries | Pass. No storage, key, export, or format change. Derived values stay in memory and on screen. |

No violations; Complexity Tracking is empty.

## Project Structure

### Documentation (this feature)

```text
specs/005-personal-records/
├── spec.md
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   └── records-bindings.md
├── checklists/requirements.md
└── tasks.md             # created by /speckit-tasks
```

### Source Code (repository root)

```text
crates/rook-core/src/
├── records.rs       # new: RecordKind, Epley, RecordBook (markers and series), ordering, baseline
└── lib.rs           # module declaration and re-export
crates/rook-db/tests/workout_store.rs   # records survive restore on a replacement device
crates/rook-ffi/src/lib.rs   # RecordKind/RecordEntry/SeriesRecords records, WorkoutSet.records,
                             # Snapshot.records, estimated_one_rep_max export
apple/Rook/
├── Records.swift            # new: RecordLine, RecordsSection, RecordText
├── WorkoutView.swift        # SetRow shows RecordLine under the plate line
├── HistoryProgress.swift    # History detail rows show RecordLine; Progress shows RecordsSection
└── TestFixtures.swift       # Debug-only `records-history` fixture
apple/RookKit/Tests/RookKitTests/EngineTests.swift
apple/RookUITests/RookUITests.swift
apple/RookAccessibilityUITests/AccessibilityUITests.swift
scripts/ci-policy.py         # new required native test identity
```

**Structure Decision**: The existing Rust core and the single iPhone app target. `records.rs` sits beside `warmups.rs` and `plates.rs`. The new Swift file keeps `WorkoutView.swift` and `HistoryProgress.swift` from growing past CI's SwiftUI type-check limits.

## Complexity Tracking

None.

## Architecture decisions

- None. The lasting choices are in the accepted spec (D1–D5) and follow [ADR 0007](../../docs/adr/0007-derived-metrics-and-records.md) (derived, never stored; Epley; set inclusion; no gamification) and [ADR 0005](../../docs/adr/0005-set-model-and-measures.md) (kinds, entered units). The record book is described in `docs/architecture.md` with the implementation.
- **Interpretations for review**:
  - Best session volume is listed but never marked on a set, because it belongs to a workout (R3).
  - "Most reps at a weight" is left off a marker that already says heaviest weight, because the two say the same thing (R3).
  - The active workout counts as the latest session even if an edited finished workout now starts later (R2).

## Data, security, and recovery design *(mandatory)*

- **Migrations and compatibility**: None. No schema, archive, or settings change. Older builds read the same stores and backups. Records appear for existing history on first launch, because they're computed from the stored sets.
- **Failure and interruption handling**: Nothing is written, so interruption can't leave records inconsistent. If the book can't be built (it only reads validated records), the snapshot fails as it does today, rather than showing partial records.
- **Security boundaries**: Only derived numbers and IDs cross the FFI. Nothing is logged, and there's no new file, key, or network access.
- **Unchanged guarantees**:
  - set logging, rest, pause, warm-ups, plates, history editing, merge, restore, encryption, and backups;
  - the Progress chart and its per-workout bests (#30 decides their future);
  - entered units read back as entered (R-10).

## Verification *(mandatory)*

Covering checks before review: `bash scripts/check-rust.sh`, `cargo test --release -p rook-core records -- --ignored`, `SIMULATOR_UDID=<udid> bash scripts/check-apple.sh`, `bash scripts/check-accessibility.sh`, and `bash scripts/check-repository.sh`. The test names are planned; tasks may refine them.

| Criterion | Command or procedure | Result | Evidence |
| --- | --- | --- | --- |
| FR-001 | Review: no record field is stored and the schema and archive are unchanged; `rook-core` tests build records only from workouts | Pass | No record table, column, or archive field; schema and archive versions unchanged; `RecordBook::build` takes only workouts |
| FR-002 | `rook-core` table: hand-marked and generated warm-ups, incomplete sets, and other measures' rows never contribute; drop and failure sets do | Pass | `every_set_in_the_table_gets_exactly_the_expected_markers`: hand-marked and generated warm-ups, incomplete sets, and drop/failure rows |
| FR-003 | `rook-core` Epley table: 1, 5, 12, and 13 reps, zero and negative weight; FFI `estimated_one_rep_max`; UI and list footers name Epley | Pass | `epley_covers_one_to_twelve_reps_and_nothing_else`; `testRecordsWorkThroughTheBindings` (145 × 5 ≈ 169.17, 13 reps nil); the Progress Records footer names Epley |
| FR-004 | `rook-core` weight × reps table: heaviest weight, e1RM, set volume, session volume, and the at-or-above rep frontier | Pass | 52-row table and `series_list_the_current_bests_with_the_earliest_holder` |
| FR-005 | `rook-core` tables for bodyweight reps, reps only, duration, distance, and distance × duration (D1 = C, no pace) | Pass | Same table: bodyweight, reps, duration, distance, and distance × duration rows; no pace |
| FR-006 | `rook-core`: the same exercise in two measures gives two series; merged rows combine; two rows in one workout count in order | Pass | `entered_units_and_measures_stay_separate`; merged second row in `order_is_start_then_row_then_set_and_the_active_workout_is_last` |
| FR-007 | `rook-core`: ties keep the earliest; the order is workout start, then row, then set; the active workout comes last | Pass | `order_is_start_then_row_then_set_and_the_active_workout_is_last`; tie rows in the table |
| FR-008 | UI `testRecordIsMarkedWhenSetAndListedInProgress`: completing 145 × 5 shows the line, labelled "Record: heaviest weight, estimated 1RM"; 140 × 5 shows none; un-completing removes it | Pass | `testRecordIsMarkedWhenSetAndListedInProgress` (check-apple.sh, 48 tests): VoiceOver reads "Completed. Record: Heaviest weight, Estimated 1RM" as the completion value (Revisions) |
| FR-009 | Same UI test: History detail shows the line on 145 × 5 and none on the baseline; `rook-core`: later bests don't remove earlier markers (D4) | Pass | Same UI test (History detail); table rows keep earlier markers after later bests |
| FR-010 | Same UI test: Progress Records rows and values; tapping a row opens the workout | Pass | Same UI test: Progress values and heaviest-weight row opens the workout |
| FR-011 | `rook-core`/FFI: lb-entered records return their unit and canonical value; Swift formats 225 lb as 225 lb | Pass | `entered_units_and_measures_stay_separate` |
| FR-012 | `rook-core`: after a history edit, a deletion, and a merge, the book equals a fresh computation; `rook-db`: equal after restore on a replacement device | Pass | `records_follow_history_edits_deletions_merges_and_restores` (rook-db): edit, delete, merge, and replacement-device restore (Revisions) |
| FR-013 | `rook-core`: the first session of a series has no markers but sets the list; an active first session has none either | Pass | Table baseline rows; active first session in the ordering test |
| FR-014 | Diff review: no streak, badge, sound, notification, or animation code | Pass | Diff review: none added |
| FR-015 | Accessibility audit: the workout with a record line, History detail, and Progress Records at the default and largest sizes; the line uses text, not color alone | Pass | `check-accessibility.sh`: 8 audits passed, including record screens at default and largest sizes; the line has the word "Record" |
| FR-016 | Diff review: no network, telemetry, or notification code | Pass | Diff review: none added |
| SC-001 | `rook-core` fixture table of at least 50 sets across all measures and edge cases; all values match | Pass | 52-row table across all measures |
| SC-002 | Covered by FR-002 checks | Pass | FR-002 evidence |
| SC-003 | Covered by FR-012 checks | Pass | FR-012 evidence |
| SC-004 | `cargo test --release -p rook-core records -- --ignored`: 1,000 workouts × 20 sets build in under 50 ms | Pass | `a_thousand_workouts_build_in_under_fifty_milliseconds` passed in release |
| SC-005 | Covered by FR-008: the line appears on completion with no extra taps | Pass | FR-008 evidence |
| SC-006 | Covered by FR-008 and FR-015 | Pass | FR-008 and FR-015 evidence |
| Bindings | `EngineTests.swift`: `WorkoutSet.records`, `Snapshot.records`, and `estimatedOneRepMax` through the real bindings | Pass | `testRecordsWorkThroughTheBindings` (6 transport tests) and the UI test |

Hosted CI: on PR #140, run [51503385998](https://github.com/kafkade/rook/actions/runs/51503385998) passed every job, with Apple validation in 32 minutes (see #130). The PR merged on 2026-12-24 (UTC) as `d26fcbb`, and the `main` run [51508044725](https://github.com/kafkade/rook/actions/runs/51508044725) passed. Issue #29's acceptance criteria were ticked with an evidence comment, and the issue was closed on 2026-12-23 with the maintainer's authorization.

The new UI test identity goes into `REQUIRED_NATIVE_TESTS` in `scripts/ci-policy.py`. Before review, build SwiftUI changes with `-Xfrontend -warn-long-expression-type-checking=150`.

Suggested delivery is one PR. The change is smaller than spec 004 (no storage), and the Rust and Swift halves are only meaningful together. Documentation goes in it: `docs/architecture.md`, `PRODUCT.md`, `CHANGELOG.md`, and the surface brief.

## Revisions

| Date | Change | Reason |
| --- | --- | --- |
| 2026-12-23 | The workout's record line is hidden from VoiceOver; the completion button's value reads "Completed. Record: …" | The separate line failed the audit's hit-area check. Names keep their case so "1RM" reads correctly |
| 2026-12-23 | Progress chart values and footer, and the Records headers, use `RookColor.secondary`; Records values use primary | The system grays measured 3.3–3.4:1 in the audit |
| 2026-12-23 | The record audit skips rest before auditing the workout, and raises History detail's record row above the tab bar | The rest buttons sat under the navigation bar, and the record row was under the tab bar, so the line wasn't being audited |
| 2026-12-23 | The audit allows issues on elements under the navigation bar, and element-less "potentially inaccessible text" when a tab bar is present; both are still logged | Scroll-edge fading under the bars, confirmed in screenshots |
| 2026-12-23 | FR-012's recompute checks live in `rook-db` instead of `rook-core` | Edit, delete, merge, and restore are store operations; the test compares the book before and after each |

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-23 | Plan | Maintainer accepted plan 005. Implementation is not yet authorized. |
| 2026-12-23 | Records list mockup | Maintainer approved the Progress records list mockup (`records-list.png`). |
| 2026-12-23 | Implementation | Maintainer authorized implementing spec 005 (`/speckit-implement`). |
