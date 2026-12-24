# Implementation Plan: Warm-up set generator

**Branch**: chosen by the maintainer (Spec Kit's Git extension is not installed) | **Date**: 2026-12-22 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/004-warmup-set-generator/spec.md` (accepted 2026-12-22; D1 = A, D2 = B, D3 = A, D4 = A)

**Status**: Implemented 2026-12-22 (merged in #139). Accepted 2026-12-22; implementation authorized 2026-12-22. All local and hosted checks pass.

## Summary

Add warm-up sets toward a barbell lift's working weight in two taps. A new platform-free Rust module (`rook-core/src/warmups.rs`) owns:

- the warm-up scheme, its default (bar × 10, 40% × 5, 60% × 3, 80% × 2), and its validation;
- the target rule: the heaviest set that isn't a warm-up, in its entered unit;
- rounding through spec 003's `PlateInventory::loading` with the exercise's bar;
- `Workout::add_warmups`, which replaces the row's incomplete generated warm-ups with new ones before its first working set, in one transaction.

Generated sets carry a `generated` mark that set matching skips (D2), so the next workout's kinds, prefill, and Previous values stay aligned. Swift adds an "Add warm-ups · to 140 kg" item (or "Redo warm-ups") to the exercise's actions menu (D4) and a Settings › Warm-ups editor. Store schema goes 10 → 11 and the archive 9 → 10. See [research.md](research.md) for each decision.

## Technical Context

**Language/Version**: Rust (workspace minimum 1.91, pinned 1.100.1) for `rook-core`, `rook-db`, and `rook-ffi`; Swift/SwiftUI for the iOS app (CI uses Xcode 26.6).

**Primary Dependencies**: SQLCipher (through rusqlite), serde/serde_json (with `float_roundtrip`), UniFFI 0.33, and age (backups, unchanged). No new dependencies.

**Storage**: The encrypted SQLite store. The settings JSON gains an optional `warmups` field, and workout set JSON gains an optional `generated` field. Store schema 10 → 11; backup archive 9 → 10.

**Testing**:

- Rust unit tests (`rook-core`) and store tests (`crates/rook-db/tests/workout_store.rs` and in-crate).
- Swift transport tests (`apple/RookKit/Tests/RookKitTests/EngineTests.swift`).
- One UI test in `apple/RookUITests` with the Debug-only `ROOK_FIXTURE=warmup-workout`.
- The local accessibility audit (`scripts/check-accessibility.sh`).

**Target Platform**: iPhone on iOS 17+ (simulator in CI). The macOS app only reads snapshots; it gets the new fields and doesn't need to show them.

**Project Type**: A mobile app with a Rust core and UniFFI bindings.

**Performance Goals**: Generation is at most 8 plate calculations, well under 10 ms. The menu label's target is computed per menu render from at most 100 sets.

**Constraints**:

- Offline; rules live in Rust.
- Store calls run off the main thread through the repository actor.
- Exports are stateless and pure.
- No change to routines or to hand-marked warm-ups.
- No network, notifications, or telemetry (FR-015).
- The Apple CI time budget (#126, #130): one new UI test with no relaunch.

**Scale/Scope**: One scheme of up to 8 steps; up to 8 generated sets per row; rows of up to 100 sets.

R1–R11 in [research.md](research.md) resolve every unknown. One item needs the maintainer: approving the scheme editor mockup (R10).

## Constitution Check

*Checked before research and again after design (2026-12-22).*

| Principle | Result |
| --- | --- |
| I. `AGENTS.md` governs | Pass. The target, rounding, insertion, validation, and matching live in Rust. Swift calls one command, one pure target export, and one scheme replacement. Errors return `RookError` and never panic. |
| II. Product truth and scope | Pass. Traces to R-18, with R-17, R-19, R-10, R-02, N-01, N-04, N-05, and N-08. No scope beyond spec 004. `PRODUCT.md` is updated only after implementation is verified. |
| III. Approval gates | Pass. Spec and D1–D4 accepted (2026-12-21/22). Plan accepted 2026-12-22; implementation is not authorized. |
| IV. Evidence over claims | Pass. Every FR and SC has a named check below; none needs hardware. |
| V. Git and tracker boundaries | Pass. No Git or tracker changes are planned. |
| Security and data boundaries | Pass. No new storage location, key, or plaintext copy. The scheme and marks stay in the encrypted store and backups. Schema and archive changes are versioned and data-preserving. Invalid input fails with a message, never a reset. |

No violations; Complexity Tracking is empty.

## Project Structure

### Documentation (this feature)

```text
specs/004-warmup-set-generator/
├── spec.md
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── warmup-bindings.md
│   └── archive-v10.md
├── checklists/requirements.md
└── tasks.md             # created by /speckit-tasks
```

### Source Code (repository root)

```text
crates/rook-core/src/
├── warmups.rs       # new: scheme, default, validation, target, rounding, Workout::add_warmups
├── lib.rs           # Settings.warmups, WorkoutSet.generated, ARCHIVE_VERSION 10, validation;
│                    # PreviousSessions and from_routine use non-generated positions (R6)
├── live.rs          # add_exercise and Routine::from_workout skip generated sets (R6)
└── history.rs       # set_kind clears `generated`
crates/rook-db/
├── src/lib.rs       # schema 11, parse_archive 10, add_warmups, replace_warmup_scheme, set_set_kind clears the mark
└── tests/workout_store.rs
crates/rook-ffi/src/lib.rs   # WarmupStep/Scheme/Source/Target records, generated + matched previous,
                             # Snapshot.warmups, engine methods, pure exports
apple/Rook/
├── WarmupScheme.swift       # new: Settings › Warm-ups editor
├── WorkoutView.swift        # ExerciseHeader menu item: Add/Redo warm-ups with target subtitle
├── BackupsSettings.swift    # Training section link to Warm-ups
├── Storage.swift            # EngineCommand cases
├── AppModel.swift           # warmupTarget(for:), changeWarmups(_:), announcement
└── TestFixtures.swift       # Debug-only `warmup-workout` fixture
apple/RookKit/Tests/RookKitTests/EngineTests.swift
apple/RookUITests/RookUITests.swift
apple/RookAccessibilityUITests/AccessibilityUITests.swift
scripts/ci-policy.py         # new required native test identity
```

**Structure Decision**: The existing three-crate Rust core and the single iPhone app target. `warmups.rs` sits beside `plates.rs` and calls into it. The scheme editor gets its own Swift file, as Plates and bars did, so `BackupsSettings.swift` stays small and within CI's SwiftUI type-check limits.

## Complexity Tracking

None.

## Architecture decisions

- None. The lasting choices are in the accepted spec (D1–D4) and follow existing ADRs:
  - set kinds and entered units: [ADR 0005](../../docs/adr/0005-set-model-and-measures.md);
  - warm-ups excluded from records: [ADR 0007](../../docs/adr/0007-derived-metrics-and-records.md);
  - versioned archives: [ADR 0006](../../docs/adr/0006-data-interchange-formats.md);
  - on-device training rules: [ADR 0009](../../docs/adr/0009-on-device-training-rules.md).

  The `generated` mark and the matching rule (R5, R6) are recorded in `docs/architecture.md` with the implementation.
- **Interpretation for review** (R4): a target equal to or lighter than the bar adds nothing, so empty-bar steps are "always kept" only when it comes to duplicate removal (spec FR-004 and User Story 1, scenario 5).

## Data, security, and recovery design *(mandatory)*

- **Migrations and compatibility**: Schema 10 → 11 goes through `bump_schema` in one transaction; records are unchanged, and an interruption leaves schema 10. Archive 10 adds optional `settings.warmups` and set `generated`. Versions 5–9 read unchanged, with the default scheme and no generated sets; newer versions are refused ([contract](contracts/archive-v10.md)). Older builds refuse schema 11 stores and version 10 backups with the existing "newer rook version" message; without the bump, `deny_unknown_fields` would turn them into a generic error.
- **Failure and interruption handling**: `add_warmups` computes everything before changing the row and commits once. Any failure (not eligible, no target, nothing lighter, set limit, stale epoch) changes nothing and shows Rust's message. Termination before commit leaves the previous sets. Scheme changes are one transaction each; a rejected change leaves the stored scheme, which the editor shows. Pending set drafts are flushed before the command, as for every command, so the target the menu shows is the one used.
- **Security boundaries**: No new files, keys, or Keychain items. Only loads, units, kinds, scheme numbers, and IDs cross the FFI. Nothing is logged, and validation messages name rules, not data. The scheme and marks are in encrypted backups, and will be in a future plaintext export (#32), which already warns.
- **Unchanged guarantees**:
  - routines, hand-marked warm-ups, and completed generated sets are never rewritten;
  - warm-ups stay out of volume, Progress, usage, and records through the existing `counts_as_work` (FR-008);
  - rest, pause, Live Activity, history editing, merge, restore, encryption, and archive limits are unchanged;
  - entered units read back as entered (R-10).

## Verification *(mandatory)*

Covering checks before review: `bash scripts/check-rust.sh`, `SIMULATOR_UDID=<udid> bash scripts/check-apple.sh`, `bash scripts/check-accessibility.sh`, and `bash scripts/check-repository.sh`. The test names are planned; tasks may refine them.

| Criterion | Command or procedure | Result | Evidence |
| --- | --- | --- | --- |
| FR-001 | `rook-core`: `add_warmups` refuses ineligible rows (dumbbell, bodyweight, timed, no equipment). UI `testWarmUpsAreAddedFromTheExerciseMenu`: the menu offers the item, with subtitle "to 140 kg", between Rest timer and Move up; it adds without a preview; it reads "Redo warm-ups" afterwards | Passed | `refused_warm_ups_change_nothing` (dumbbell, no equipment, bodyweight); UI test: the item sits between Rest timer and Move up, is labelled "Add warm-ups, to 140 kg", adds without a preview, then reads "Redo warm-ups, to 140 kg" |
| FR-002 | `rook-core` target table: heaviest non-warm-up, mixed units, ties, completed sets count, no weight → none; UI: item disabled with "Enter a working weight first" | Passed | `the_target_is_the_heaviest_set_that_is_not_a_warm_up`; `refused_warm_ups_change_nothing` ("Enter a working weight first"); `warmup_target` nil in the transport test. The disabled item is not UI-tested. |
| FR-003 | `rook-core`: percentage and empty-bar steps give the raw loads (140 × 40% = 56) | Passed | `steps_round_to_the_nearest_load_the_plates_make` (140 × 40% = 56 → 55) |
| FR-004 | `rook-core` rounding table: 100, 140, 225 lb, 30 kg, 102.5 × 35% (precision), ties to the lighter, below bar → bar, dropped at or above target, percent duplicates dropped, repeated bar steps kept, custom bar (15 kg), custom inventory without 2.5 kg, target equal to bar → error | Passed | `steps_round_to_the_nearest_load_the_plates_make`, `ties_round_lighter_and_loads_at_the_target_are_dropped` |
| FR-005 | `rook-core`: inserted before the first non-warm-up set, after hand-marked warm-ups; kind, reps, entered unit, not completed, no effort or note; ascending | Passed | `warm_ups_go_before_the_first_working_set_and_redo_replaces_only_incomplete_ones`, `warm_ups_use_the_entered_unit_and_the_chosen_bar` |
| FR-006 | `rook-core`: redo replaces only incomplete generated sets; completed generated and hand-marked warm-ups stay | Passed | Same redo test: the completed bar set and the hand-marked 60 kg warm-up stay |
| FR-007 | `rook-core`/`rook-db`: set limit, no target, and nothing lighter leave the stored workout byte-identical | Passed | `refused_warm_ups_change_nothing` (workouts compare equal); store test: refusals leave the archive equal |
| FR-008 | `rook-core`: a workout with completed generated warm-ups has the same `volume_kg`, Progress values, and usage counts as without them; it still counts them as completed sets | Passed | `completed_warm_ups_count_as_sets_but_not_as_work` (volume 2,100 kg, 7 completed sets) |
| FR-009 | `rook-core`/`rook-db`: kind change clears `generated` (live and history editor); weight edit keeps it; Add set never copies it | Passed | `a_kind_change_makes_a_generated_warm_up_ordinary_and_other_edits_keep_it` (history editor, Add set); store test (live kind change, weight edit) |
| FR-010 | `rook-core` matching tests: after a session of 4 generated + 3 working sets, `from_routine` (3 planned) gives working kinds and 140 × 5 prefill; `add_exercise` creates 3 sets; FFI Previous for working rows points at working sets and is nil for generated ones; `Routine::from_workout` plans 3 sets; hand-marked warm-ups behave as before | Passed | `generated_warm_ups_are_left_out_when_matching_sets_between_sessions`, `a_session_with_only_generated_warm_ups_completed_is_not_the_previous_one`, `the_next_session_skips_generated_warm_ups_but_keeps_hand_marked_ones`, FFI `generated_warm_ups_have_no_previous_and_working_sets_match_working_sets` |
| FR-011 | `rook-core` rejection tests for every rule in [data-model.md](data-model.md); `rook-db`: a rejected scheme leaves the stored settings unchanged; UI: an invalid reorder is refused with a message | Passed | `invalid_schemes_are_refused` (10 cases); store and transport tests: a rejected scheme changes nothing; UI test: 60% → 40% is refused with "Warm-up percentages must rise from step to step." and the stored scheme stays |
| FR-012 | `rook-core`: `WarmupScheme::default()` matches FR-012; UI: Restore default returns it | Passed | `the_default_scheme_matches_the_spec_and_validates`; UI test: Restore default returns 80% and hides itself |
| FR-013 | `rook-db`: scheme and marks persist across reopen; backup → restore into a fresh store with another key returns both; archives 5–9 and a schema 10 store read the default scheme with sets unchanged | Passed | `warm_ups_and_the_scheme_persist_validate_and_restore_on_a_replacement_device`; version test: archives 5–9 and a schema 10 store read the default scheme |
| FR-014 | `bash scripts/check-accessibility.sh` audits the workout with generated rows and Settings › Warm-ups at the default and largest sizes; UI test checks the announcement is posted (or the item's accessibility label) | Passed | Accessibility audits 6 of 6 passed (2026-12-22), including `testWarmUpScreensPassTheAccessibilityAudit` and `testWarmUpScreensAtAccessibilityTextSize`; the item's VoiceOver label includes the target (Revisions). The "Added N warm-up sets" announcement is posted in code but not asserted. |
| FR-015 | Diff review: no network, notification, Live Activity, or logging code; exports are pure | Passed | Diff review 2026-12-22: no network, notification, Live Activity, or logging code; exports are pure |
| SC-001 | UI test: two taps (menu, item) add the warm-ups with no typing | Passed | UI test: menu, then item; no typing |
| SC-002 | `rook-core` fixture table of at least 40 targets across default and customized kg and lb inventories, schemes, and bars; every load is checked reachable with `PlateInventory::loading` | Passed | `every_generated_load_is_reachable_lighter_and_ascending`: 110 targets across default, coarse, and no-25 kg inventories, lb inventories, 15/20/35/45 bars, and three schemes; every load reachable |
| SC-003 | Covered by FR-008 checks | Passed | FR-008 evidence |
| SC-004 | Covered by FR-010 checks (from_routine and Previous after a session with generated warm-ups) | Passed | FR-010 evidence |
| SC-005 | UI test asserts the scheme edit (one step changed) finishes in under 60 s | Passed | UI test asserts the scheme edits finish in under 60 s (passed) |
| SC-006 | Covered by FR-013 checks | Passed | FR-013 evidence |
| Migration | `rook-db`: a schema 10 store opens as 11 with records unchanged; an interrupted bump leaves 10; archive 10 round-trips; archives 5–9 parse; newer versions are refused; a `generated` non-warm-up set is rejected | Passed | `schema_ten_stores_and_version_nine_archives_read_with_the_default_scheme_and_mark_schema_eleven` |
| Bindings | `EngineTests.swift`: `add_warmups`, `replace_warmup_scheme`, `warmup_target`, `default_warmup_scheme` through the real bindings | Passed | `testWarmUpsWorkThroughTheBindings` (swift test, 5 passed) |

The new UI test identity goes into `REQUIRED_NATIVE_TESTS` in `scripts/ci-policy.py`. Before review, build SwiftUI changes with `-Xfrontend -warn-long-expression-type-checking=150`, because CI's Xcode 26.6 has tighter limits.

Covering runs on 2026-12-22 (local Apple silicon, Xcode 27, dedicated iPhone 17 Pro simulator `rook UI tests`):

- `bash scripts/check-rust.sh`: passed (core 89, store 31 + 20, FFI 2).
- `cargo +1.91 check --workspace --all-targets --all-features --locked`: passed.
- `bash scripts/check-repository.sh`: passed.
- `SIMULATOR_UDID=<dedicated> bash scripts/check-apple.sh`: passed, 47 native tests without skips and all required identities (`testWarmUpsAreAddedFromTheExerciseMenu` 19 s).
- The accessibility audits (the `RookAccessibility` scheme, as `scripts/check-accessibility.sh` runs it): 6 of 6 passed.
- Debug simulator build with `-warn-long-expression-type-checking=150`: no warnings.

Hosted CI: on PR #139, run [51131261860](https://github.com/kafkade/rook/actions/runs/51131261860) ended with `CI Pass` failing because Apple validation was cancelled, while the branch also moved Apple validation to a self-hosted runner (`docs/ci-self-hosted-mac.md`, outside this spec). No spec 004 check failed. The final run [51211132933](https://github.com/kafkade/rook/actions/runs/51211132933) passed every job, with Apple validation in 14 minutes. The PR merged on 2026-12-23 (UTC) as `0dcb021`. Issue #28's acceptance criteria were ticked with an evidence comment, and the issue was closed on 2026-12-23 with the maintainer's authorization.

Suggested delivery is two PRs:

1. Rust core, store, archive, FFI, and the Swift transport tests.
2. The Swift menu item, the scheme editor, the fixture, the UI and accessibility tests, the required identity, and documentation (`docs/architecture.md`, `SECURITY.md` versions, `PRODUCT.md`, `CHANGELOG.md`).

## Revisions

- 2026-12-22 (implementation note, accessibility fix): the warm-up menu item's subtitle ("to 140 kg", or "Enter a working weight first") isn't read by VoiceOver for a menu `Button`, unlike the Rest timer submenu, so the item sets its accessibility label to "Add warm-ups, to 140 kg" (FR-014). The UI test asserts that label.
- 2026-12-22 (fix found by the new audit, outside the warm-up feature): the active-workout exercise title used the system's section-header gray, which measures 3.3:1 on the canvas. The existing plate-screen audit now failed on it as well, on code this change didn't touch. The title uses `RookColor.secondary`, as the exercise footer and other section headers already do (DESIGN.md) and as the approved mockups draw it.
- 2026-12-22 (test design, no behavior change): the UI test makes the refused scheme change with a picker (step 3, 60% → 40%, which doesn't rise), not by dragging the empty-bar step. Drag-to-reorder in UI tests is unreliable, and both reach the same Rust validation. The 20-item percentage menu also scrolls, so the test picks values near the current one.
- 2026-12-22 (approval note): the Settings › Warm-ups editor was built as the rendered mockup `warmups-scheme.png` shows, with native menu pickers and edit-mode delete and move controls. The maintainer approved the mockup on 2026-12-22, after implementation.
- 2026-12-22 (implementation note): `RowAction` in `WorkoutView.swift` is no longer `private`, so the scheme editor's "Add step" row reuses it.

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-22 | Plan | Maintainer accepted plan 004. The scheme editor mockup (R10) has not been separately approved. Implementation is not yet authorized. |
| 2026-12-22 | Implementation | Maintainer authorized implementing spec 004 (`/speckit-implement`). |
| 2026-12-22 | Scheme editor mockup | Maintainer approved the Settings › Warm-ups mockup (`warmups-scheme.png`) the editor follows. |
