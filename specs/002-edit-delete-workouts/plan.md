# Implementation Plan: Edit and delete completed workouts

**Branch**: Not used (Spec Kit's Git extension is not installed) | **Date**: 2026-12-11 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/002-edit-delete-workouts/spec.md` (accepted 2026-12-11; D1 = A, D2 = B, D3 approved, D4 = B)

**Status**: Implemented 2026-12-13. Accepted 2026-12-11; implementation authorized 2026-12-11. All checks pass; SC-001 is verified by automated evidence, accepted by the maintainer.

## Summary

Make completed workouts correctable and keep deletion explicit. A Rust-owned, in-memory **history edit draft** reuses live logging's validation and editing functions; Swift renders the draft in a new editor sheet opened from the workout detail. **Save** replaces the stored workout in one transaction, only if it still equals the copy the draft started from, and stamps an optional **`edited_ms`**. Store schema 8 → 9 and backup archive 7 → 8 mark the new field. Delete keeps its confirmation, gains backup wording, and gets its first automated tests. Progress, summaries, and previous performance already derive from stored history, so they reflect saved edits without new code. See [research.md](research.md) for each decision.

## Technical Context

**Language/Version**: Rust (workspace minimum 1.91, pinned 1.100.1) for `rook-core`, `rook-db`, `rook-ffi`; Swift/SwiftUI for the iOS app (CI Xcode 26.6)

**Primary Dependencies**: SQLCipher (via rusqlite), serde/serde_json (with `float_roundtrip`), UniFFI 0.33, age (backups, unchanged)

**Storage**: Encrypted SQLite store, one JSON body per workout row; schema 8 → 9. Backups: archive 7 → 8.

**Testing**: Rust unit tests (`rook-core`), integration tests (`crates/rook-db/tests/workout_store.rs`) and commit-boundary child-process tests (`rook-db`); Swift transport tests (`apple/RookKit/Tests/RookKitTests/EngineTests.swift`); UI tests (`apple/RookUITests`) with Debug-only `ROOK_FIXTURE` seeding

**Target Platform**: iOS 17+ iPhone (simulator in CI). macOS app unaffected.

**Project Type**: Mobile app with a Rust core and UniFFI bindings

**Performance Goals**: Save and delete feel immediate (single-row write); SC-001 under 30 s for a one-value correction

**Constraints**: Offline; no plaintext copies; Rust calls off the main thread through the repository actor; no change to routines; existing archive limits

**Scale/Scope**: One workout edited at a time; workouts up to 50 exercises and `MAX_SETS` sets per exercise (existing limits)

No open unknowns: R1–R9 in [research.md](research.md) resolve them. R7 needs the maintainer's confirmation (see Architecture decisions).

## Constitution Check

*Checked before research and again after design (2026-12-11).*

| Principle | Result |
| --- | --- |
| I. `AGENTS.md` governs | Pass. Rules stay in Rust; the bindings are narrow and typed; no panics cross the boundary (new methods return `RookError`). |
| II. Product truth and scope | Pass. Traces to R-16 (and R-10, R-11, R-15, R-19, R-20, N-02, N-04). No new scope beyond spec 002. `PRODUCT.md` updates only after implementation is verified. |
| III. Approval gates | Pass. Spec, this plan, ADR 0015, and the R7 clarification accepted 2026-12-11; implementation not yet authorized. |
| IV. Evidence over claims | Pass. Every FR and SC has a named check below; device-only checks are none for this feature. |
| V. Git and tracker boundaries | Pass. No Git or issue changes planned. |
| Security and data boundaries | Pass. No new storage location or key; edits stay in the encrypted store; the draft lives only in memory; versioned, data-preserving schema and format changes; no silent fallback (conflicts and failures surface). |

No violations; Complexity Tracking is empty.

## Project Structure

### Documentation (this feature)

```text
specs/002-edit-delete-workouts/
├── spec.md
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── history-edit-bindings.md
│   └── archive-v8.md
├── checklists/requirements.md
└── tasks.md             # created by /speckit-tasks
```

### Source Code (repository root)

```text
crates/rook-core/src/
├── lib.rs           # Workout.edited_ms, ARCHIVE_VERSION 8, validation
├── live.rs          # editing functions usable on a history draft
└── history.rs       # new: HistoryEdit draft (base, draft, context) and its operations
crates/rook-db/
├── src/lib.rs       # schema 9, parse_archive 8, begin/save history edit, Conflict error
└── tests/workout_store.rs
crates/rook-ffi/src/lib.rs   # HistoryEdit object, engine methods, edited_ms, RookError::Conflict
apple/Rook/
├── HistoryEditor.swift      # new: editor sheet (sets, notes, timing, structure)
├── HistoryProgress.swift    # Edit entry point, "Edited" label, delete wording
├── Storage.swift            # repository: begin/apply/save history edit with epoch check
├── AppModel.swift           # editor state hand-off and messages
└── TestFixtures.swift       # Debug-only fixture with a known wrong set
apple/RookKit/Tests/RookKitTests/EngineTests.swift
apple/RookUITests/RookUITests.swift
scripts/ci-policy.py         # new required native test identities
```

**Structure Decision**: The existing three-crate Rust core plus the single iPhone app target. A new `history.rs` module keeps draft logic separate from `live.rs` while calling its shared functions.

## Complexity Tracking

None.

## Architecture decisions

- [ADR 0015](../../docs/adr/0015-edit-completed-workouts-by-validated-replacement.md) (Proposed): completed workouts become correctable only through an explicit edit; Rust draft with whole-record replacement, stale check, and an `edited_ms` mark; schema 9 and archive 8.
- **R7 clarification (accepted 2026-12-11)**: the spec's FR-014 says only workouts started afterwards see corrected previous performance. Filled values in an active workout never change, but its "previous" hints are recomputed from history and will show corrected values right away. Accepted as the intended reading; see Revisions.

## Data, security, and recovery design *(mandatory)*

- **Migrations and compatibility**: Schema 8 → 9 through `bump_schema` in one transaction (records unchanged; interruption leaves schema 8). Archive 8 adds optional `edited_ms`; 5–7 read unchanged; newer versions refused ([contract](contracts/archive-v8.md)). Older builds refuse schema 9 stores with the existing "newer rook version" error rather than failing on unknown fields.
- **Failure and interruption handling**: The draft is in memory: termination or Cancel leaves the store unchanged. Save is one immediate SQLite transaction containing the stale check and the write; termination before commit leaves the old workout, after commit the new one (tested with the existing child-process commit-boundary pattern). Conflict (deleted, restored, or changed) returns `RookError::Conflict` and changes nothing; Swift closes the editor with an explanation. The repository epoch check rejects saves across a restore. Delete stays a single-statement transaction.
- **Security boundaries**: No new files, keys, or Keychain items. Edited content crosses the FFI only as the existing `Workout` record shape. No workout content in logs or errors (conflict and validation messages are generic). The draft's content stays in process memory like the current snapshot; the privacy cover still applies when backgrounded.
- **Unchanged guarantees**: Routines never change from history edits or deletes; routine edits never change history; live logging still can't change finished workouts; the active workout's stored values aren't touched; backups made earlier keep their content; restore semantics, archive limits, and encryption unchanged.

## Verification *(mandatory)*

Covering checks before review: `bash scripts/check-rust.sh`, `SIMULATOR_UDID=<udid> bash scripts/check-apple.sh`, `bash scripts/check-repository.sh`. Test names are planned; tasks may refine them.

| Criterion | Command or procedure | Result | Evidence |
| --- | --- | --- | --- |
| FR-001 | UI `testCompletedWorkoutIsCorrectedFromHistory`: open, edit, save; and cancel path | Passed | UI `testCompletedWorkoutIsCorrectedFromHistory` (sim iOS 26.5, Xcode 27 local) |
| FR-002 | `rook-core` history tests: set values per measure, entered unit, kind, effort, note; UI test above | Passed | `history::tests::values_units_kind_effort_and_notes_change_and_invalid_input_leaves_the_draft`; UI test |
| FR-003 | `rook-core` history tests: workout and exercise notes with limits | Passed | same core test (notes and limits) |
| FR-004 | `rook-core` timing tests; UI `testEditedTimingChangesDuration` | Passed | `history::tests::timing_follows_the_session_rules_and_updates_duration`; UI `testEditedTimingChangesDuration` |
| FR-005 | `rook-core` structure tests: add/remove sets and exercises, reorder, last-set row removal, earlier-session prefill | Passed | `sets_and_exercises_are_added_removed_and_reordered`, `removing_the_last_completed_set_removes_its_row_but_never_the_last_completed_set`, `added_exercises_prefill_only_from_earlier_sessions_and_refuse_archived_ones`, `an_added_first_occurrence_copies_the_earlier_session` |
| FR-006 | `rook-core` rejection tests (invalid values, effort, notes, timing, zero completed sets); `rook-db` future-finish rejection | Passed | core rejection tests; `a_finish_in_the_future_is_refused_on_save` |
| FR-007 | `rook-db` child-process termination before and after the save commit; reopened store equals before or after exactly | Passed | `process_termination_leaves_a_history_edit_saved_entirely_or_not_at_all` (before and after commit) |
| FR-008 | `rook-db`/FFI: snapshot after save shows new completed sets, volume, duration; previous performance for a later workout uses corrected values; UI test checks detail and Progress | Passed | `a_saved_history_edit_persists_marks_the_workout_and_leaves_routines_alone` (volume), `a_corrected_workout_feeds_previous_performance_and_keeps_entered_units`; UI test checks detail volume and Progress |
| FR-009 | `rook-db`: lb and kg values read back as entered after save, in both unit settings | Passed | `a_corrected_workout_feeds_previous_performance_and_keeps_entered_units` (kg and lb settings) |
| FR-010 | `rook-db`: routines byte-equal before and after edits and deletes; existing routine-edit test unchanged | Passed | `a_saved_history_edit_persists_marks_the_workout_and_leaves_routines_alone`; `deleting_removes_only_finished_workouts_and_keeps_routines` |
| FR-011 | UI `testDeletingAWorkoutAsksForConfirmation` (cancel keeps, confirm removes, persists after relaunch, wording mentions backups); `rook-db` delete tests | Passed | UI `testDeletingAWorkoutAsksForConfirmation`; `deleting_removes_only_finished_workouts_and_keeps_routines` |
| FR-012 | `rook-db`: `edited_ms` set on save, absent when never edited, survives backup/restore, caller can't set it; UI test checks "Edited" label | Passed | `edits_and_deletes_follow_backups_made_afterwards_and_earlier_backups_restore_them`; core mark validation; UI test checks the Edited row |
| FR-013 | `rook-db`: save after delete, after restore with same ID, and after another change returns Conflict with no change; Swift test: stale epoch rejected | Passed | `stale_history_edits_conflict_and_change_nothing` (another save, restore with same ID, delete); Swift `testCompletedWorkoutsAreEditedThroughTheBindingsAndStaleEditsConflict`; epoch check in `saveHistoryEdit` |
| FR-014 | `rook-db`/EngineTests: edit history with an active workout; active stored values unchanged; history drafts refuse the active workout | Passed | `history_edits_keep_the_active_workout_and_refuse_to_edit_it` |
| FR-015 | `rook-db`: backup after edit/delete reflects it; restoring an earlier backup restores earlier state | Passed | `edits_and_deletes_follow_backups_made_afterwards_and_earlier_backups_restore_them` |
| FR-016 | UI test cancel path shows discard confirmation only when `is_changed()` | Passed | UI test cancel path confirms discard and leaves the workout unchanged |
| SC-001 | Automated run of [quickstart](quickstart.md) step 1's flow, counting taps and timing each step | Passed 2026-12-13 | 5 taps plus one keystroke; saved with "Edited" shown 7.5–7.6 s after the Routines screen, in 3 automated runs (local, Xcode 27.2, iPhone 17 Pro simulator on iOS 27.0, animations on). Maintainer accepted this instead of a stopwatch timing on 2026-12-13. The app's share is about 7.6 s of the 30 s budget; a person's reading and typing time is not measured. `testCompletedWorkoutIsCorrectedFromHistory` follows the same 5-tap path in CI. |
| SC-002 | Covered by FR-008 checks | Passed | FR-008 evidence |
| SC-003 | Covered by FR-007 termination tests | Passed | FR-007 evidence |
| SC-004 | Covered by FR-010 checks | Passed | FR-010 evidence |
| SC-005 | Covered by FR-011 checks | Passed | FR-011 evidence |
| SC-006 | Covered by FR-009 checks | Passed | FR-009 evidence |
| Migration | `rook-db`: schema 8 store opens as 9 with records unchanged; interrupted bump leaves 8; archives 5–7 parse; 9-only store refused by an 8 build's rule | Passed | `schema_eight_stores_and_version_seven_archives_read_unchanged_and_mark_schema_nine`; existing newer-version refusal tests |
| Bindings | `EngineTests.swift`: begin, edit, save, conflict through real bindings | Passed | `swift test --filter EngineTests` (3 passed) |
| Accessibility (N-08) | `bash scripts/check-accessibility.sh`: Xcode accessibility audit of History, workout detail, editor, and delete/discard confirmations at default and largest text size | Passed | Two runs 2026-12-11 (sim iOS 26.5); allowed issues listed in the result bundle; local check, not a CI gate |

New UI test identities are added to `REQUIRED_NATIVE_TESTS` in `scripts/ci-policy.py`.

Covering runs on 2026-12-11 (local Apple silicon, Xcode 27, iPhone 17 Pro simulator on iOS 26.5):

- `bash scripts/check-rust.sh`: passed (core 58, store 29 + 18, FFI 1).
- `cargo +1.91 check --workspace --all-targets --all-features --locked`: passed.
- `bash scripts/check-repository.sh`: passed (29 policy tests, Markdown lint, actionlint, ShellCheck, icon check).
- `SIMULATOR_UDID=<dedicated> bash scripts/check-apple.sh`: passed, 44 native tests without skips and all required identities.
- Debug simulator build with `-warn-long-expression-type-checking=150`: no warnings.

Hosted CI (Xcode 26.6, `macos-26`): PR #129's final run [49177035021](https://github.com/kafkade/rook/actions/runs/49177035021) passed every job; Apple validation took 37 minutes, with 44 native tests passed without skips. `testCompletedWorkoutIsCorrectedFromHistory` took 48.8 s, `testDeletingAWorkoutAsksForConfirmation` 26.2 s, and `testEditedTimingChangesDuration` 16.3 s. The PR merged on 2026-12-13 as `e1c3914` and closed #26.

SC-001 was first deferred (2026-12-11), then verified by automated evidence that the maintainer accepted (2026-12-13): see the Verification table.

Suggested delivery: two PRs. (1) Rust core, store, archive, FFI, and Swift transport tests. (2) Swift editor, delete wording, UI tests, required identities, and documentation (`docs/architecture.md`, `live.rs` docs, `PRODUCT.md`, `CHANGELOG.md`).

## Revisions

- 2026-12-13 (verification method, maintainer decision): SC-001 is verified by an automated run of the correction flow (tap count and app time) instead of a stopwatch timing. A walk-through with the Mac keyboard in Xcode 27's Device Hub lost keystrokes on every screen (also the active workout), so a manual time measured the simulator's input rather than rook. A timing check on a phone remains optional.
- 2026-12-13 (fix found in the SC-001 walk-through, no design change): rejected edits showed "RookKit.RookError.Operation(message: …)" because UniFFI describes errors with `String(reflecting:)`. `RookError` now describes itself with the Rust message, which fixes every screen that shows a Rust error; `EngineTests` checks it through the bindings.
- 2026-12-13 (test fix, no design change): PR #129's first hosted run reached the Apple job's 45-minute limit with all 44 tests passing. `testCompletedWorkoutIsCorrectedFromHistory` took 63 s, above the 60 s per-test goal (#119): replacing a value by typing cost about 5.5 s per edit on the runner, and review-only screenshots about 5 s. It now edits with one keystroke each time and keeps no screenshots; the final run took 48.8 s (see `docs/ci.md`).
- 2026-12-11 (maintainer-requested addition): a local accessibility audit (`apple/RookAccessibilityUITests`, scheme `RookAccessibility`, `scripts/check-accessibility.sh`) modeled on toku's. Its first run found section headers and footers at about 3.3:1 contrast; they now use the approved `RookColor.secondary` token (DESIGN.md).
- 2026-12-11 (implementation note, no design change): the editor binds typed set values directly and applies draft changes one at a time, after a UI test caught Save storing an intermediate keystroke (10 kg instead of 100 kg) when typed text reached the editor through `onChange`.
- 2026-12-11 (R7, accepted): FR-014's "only workouts started afterwards see corrected previous performance" applies to values filled into sets. The active workout's stored values never change from a history edit; its "previous" hints are recomputed from history and show corrected values immediately.

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-11 | Plan | Maintainer accepted plan 002, ADR 0015, and the R7 clarification. Implementation is not yet authorized. |
| 2026-12-11 | Implementation | Maintainer authorized implementing spec 002 ("implement spec 002"). |
| 2026-12-11 | Verification | Maintainer deferred SC-001's manual timing until later. |
| 2026-12-13 | Verification | Maintainer accepted automated SC-001 evidence (5 taps, 7.6 s app time) instead of manual timing; spec 002 Implemented. |
