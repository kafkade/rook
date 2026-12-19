# Implementation Plan: Plate calculator with bar and plate inventory

**Branch**: `plate-calculator` (created by the maintainer; Spec Kit's Git extension is not installed) | **Date**: 2026-12-15 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/003-plate-calculator/spec.md` (accepted 2026-12-15; D1 = A, D2 = C, D3 = B, D4 = B, D5 = C with mockup B; calculator sheet mockup approved)

**Status**: Implemented 2026-12-16 (merged in #136). Accepted 2026-12-15; implementation authorized 2026-12-15. All local and hosted checks pass.

## Summary

Show barbell lifters what to load. A platform-free Rust module (`rook-core/src/plates.rs`) owns kg and lb inventories, named bars, per-exercise bar choices, validation, and an exact calculation: integer hundredths of the entered unit, heaviest-first with backtracking, and nearest reachable loads below and above when a target can't be made. Swift calls it as a stateless export (like `search_exercises`) to draw a sleeve summary under each barbell and Smith machine row, open the approved calculator sheet, and apply "Use this weight" through the row's existing set edit. Inventories persist in `Settings` (store schema 9 → 10, archive 8 → 9) and are edited in Settings → Plates and bars. See [research.md](research.md) for each decision.

## Technical Context

**Language/Version**: Rust (workspace minimum 1.91, pinned 1.100.1) for `rook-core`, `rook-db`, `rook-ffi`; Swift/SwiftUI for the iOS app (CI Xcode 26.6)

**Primary Dependencies**: SQLCipher (via rusqlite), serde/serde_json (with `float_roundtrip`), UniFFI 0.33, age (backups, unchanged). No new dependencies.

**Storage**: Encrypted SQLite store; the settings row's JSON body gains optional `plates`; schema 9 → 10. Backups: archive 8 → 9.

**Testing**: Rust unit tests (`rook-core`), integration tests (`crates/rook-db/tests/workout_store.rs`) and in-crate store tests; Swift transport tests (`apple/RookKit/Tests/RookKitTests/EngineTests.swift`); UI tests (`apple/RookUITests`) with a new Debug-only `ROOK_FIXTURE=plates`; local accessibility audit (`scripts/check-accessibility.sh`)

**Target Platform**: iOS 17+ iPhone (simulator in CI). macOS app unaffected (it only reads the snapshot).

**Project Type**: Mobile app with a Rust core and UniFFI bindings

**Performance Goals**: A loading computes in under 1 ms for default inventories and under 10 ms at the R6 limits, so rows update while typing; inventory changes are one settings write

**Constraints**: Offline; rules in Rust; store calls off the main thread through the repository actor; stateless exports only for pure computation; no change to workout or routine records; no network, notifications, or telemetry (FR-016)

**Scale/Scope**: Two inventories of at most 15 plate weights and 10 bars each; bar choices for at most every catalog exercise; one calculator sheet at a time

No open unknowns: R1–R12 in [research.md](research.md) resolve them.

## Constitution Check

*Checked before research and again after design (2026-12-15).*

| Principle | Result |
| --- | --- |
| I. `AGENTS.md` governs | Pass. Calculation, eligibility, defaults, and validation live in Rust; bindings are narrow and typed; exports return `RookError`, never panic. |
| II. Product truth and scope | Pass. Traces to R-17 (with R-18, R-10, R-02, N-01, N-04, N-05, N-08). No scope beyond spec 003. R-17's wording was updated with maintainer approval on 2026-12-15. `PRODUCT.md` updates only after implementation is verified. |
| III. Approval gates | Pass. Spec, decisions, mockups, and this plan accepted 2026-12-15; implementation not authorized. |
| IV. Evidence over claims | Pass. Every FR and SC has a named check below; none needs hardware. |
| V. Git and tracker boundaries | Pass. No Git or tracker changes planned. (The maintainer asked for issue #27's update on 2026-12-15.) |
| Security and data boundaries | Pass. No new storage location, key, or plaintext copy; inventories stay in the encrypted store and backups; versioned, data-preserving schema and archive changes; invalid input fails with a message, never a reset. |

No violations; Complexity Tracking is empty.

## Project Structure

### Documentation (this feature)

```text
specs/003-plate-calculator/
├── spec.md
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── plate-bindings.md
│   └── archive-v9.md
├── checklists/requirements.md
└── tasks.md             # created by /speckit-tasks
```

### Source Code (repository root)

```text
crates/rook-core/src/
├── plates.rs        # new: inventories, defaults, validation, loading calculation, eligibility
├── lib.rs           # Settings.plates, ARCHIVE_VERSION 9, archive validation of bar choices
└── manage.rs        # merge carries bar choices like rest defaults; fingerprint includes them
crates/rook-db/
├── src/lib.rs       # schema 10, parse_archive 9, replace inventory, choose bar
└── tests/workout_store.rs
crates/rook-ffi/src/lib.rs   # plate records, stateless exports, engine methods, Snapshot.plates
apple/Rook/
├── PlateCalculator.swift    # new: sleeve shape, row summary line, calculator sheet
├── PlateInventory.swift     # new: Settings → Plates and bars
├── WorkoutView.swift        # SetRow shows the summary line for eligible rows; Use this weight
├── BackupsSettings.swift    # Training section link to Plates and bars
├── Storage.swift            # EngineCommand cases
├── AppModel.swift           # loading cache
└── TestFixtures.swift       # Debug-only `plates` fixture
apple/RookKit/Tests/RookKitTests/EngineTests.swift
apple/RookUITests/RookUITests.swift
apple/RookAccessibilityUITests/AccessibilityUITests.swift
scripts/ci-policy.py         # new required native test identity
```

**Structure Decision**: The existing three-crate Rust core plus the single iPhone app target. A new `plates.rs` keeps the calculation separate from workout rules; two new Swift files keep `WorkoutView.swift` and `BackupsSettings.swift` from growing (and stay within CI's SwiftUI type-check limits).

## Complexity Tracking

None.

## Architecture decisions

- None. The lasting choices are recorded in the accepted spec (D1–D5) and follow existing ADRs: entered units and canonical storage ([ADR 0005](../../docs/adr/0005-set-model-and-measures.md)), versioned archives ([ADR 0006](../../docs/adr/0006-data-interchange-formats.md)), on-device rules ([ADR 0009](../../docs/adr/0009-on-device-training-rules.md)), and per-exercise memory keyed on exercise ID ([ADR 0004](../../docs/adr/0004-exercise-catalog-and-identity.md)).
- **Deviation from the sheet mockup (accepted with the plan, 2026-12-15)**: the sheet has Done only, not Cancel and Done, because it holds nothing to discard (R9).

## Data, security, and recovery design *(mandatory)*

- **Migrations and compatibility**: Schema 9 → 10 through `bump_schema` in one transaction (records unchanged; interruption leaves schema 9). Archive 9 adds optional `settings.plates`; versions 5–8 read unchanged with defaults; newer versions refused ([contract](contracts/archive-v9.md)). Older builds refuse schema 10 stores and version 9 backups with the existing "newer rook version" message, which `Settings`' `deny_unknown_fields` would otherwise turn into a generic error.
- **Failure and interruption handling**: Calculation writes nothing. Each inventory change and bar choice is one immediate transaction: termination before commit leaves the previous settings. Invalid changes return `Operation` and change nothing; Swift shows the message and keeps the stored inventory on screen. "Use this weight" goes through the row's existing pending-edit and flush path, which already persists across termination and never completes a set. Epoch checks reject inventory writes across a restore.
- **Security boundaries**: No new files, keys, or Keychain items. Only inventory numbers, bar names, and exercise IDs cross the FFI; the calculation receives no workout content beyond a target number. Nothing is logged; validation messages name the problem, not the data. Inventories are in backups (encrypted) and will appear with settings in a future plaintext archive export (#32), which already warns.
- **Unchanged guarantees**: Workout and routine records are untouched; opening and dismissing the calculator never changes a set (FR-007, SC-005); entered units read back as entered (R-10); live logging, rest, pauses, history editing, merge semantics for other data, restore, encryption, and archive limits are unchanged.

## Verification *(mandatory)*

Covering checks before review: `bash scripts/check-rust.sh`, `SIMULATOR_UDID=<udid> bash scripts/check-apple.sh`, `bash scripts/check-accessibility.sh`, `bash scripts/check-repository.sh`. Test names are planned; tasks may refine them.

| Criterion | Command or procedure | Result | Evidence |
| --- | --- | --- | --- |
| FR-001 | `rook-core` eligibility tests (weight × reps with barbell or Smith machine only); UI `testPlateCalculatorLoadsTheBarFromTheSetRow`: summary visible with no tap, one tap opens the sheet, empty row opens it too | Passed | `plates::tests::only_barbell_and_smith_machine_weight_reps_offer_plates`; UI `testPlateCalculatorLoadsTheBarFromTheSetRow` (lines with no tap, one tap opens the sheet, the empty fifth row opens it) |
| FR-002 | UI test above: sheet target starts at the row's load in its entered unit; editing it doesn't change the set; `rook-core` lb target table (225 lb entered with kg setting) | Passed | UI test (sheet starts at 140; deleting a digit leaves the row at 140); `fractional_plates_add_up_exactly` (225 lb entered, stored as kg) |
| FR-003 | `rook-core` table: bar, descending per-side plates, loaded total; UI test reads the sheet totals | Passed | `reachable_loads_are_heaviest_first_and_match_greedy` (26 targets); UI test reads the result |
| FR-004 | `rook-core`: same inputs give identical results; heaviest-first equals greedy when greedy succeeds; greedy-miss case (one pair of 15, two pairs of 10, 20 per side) finds 10 + 10 | Passed | `identical_inputs_give_identical_loadings`; greedy comparison in the reachable table; `backtracking_finds_loads_greedy_misses` |
| FR-005 | `rook-core`: counts never exceeded; odd counts leave one plate unused | Passed | `counts_are_never_exceeded_and_odd_plates_stay_unused` |
| FR-006 | `rook-core`: `below_bar`, `beyond_inventory`, `no_combination` with nearest below and above (101 → 100 / 102.5; 10 → bar alone; maximum exceeded → maximum) | Passed | `unreachable_targets_give_a_reason_and_the_nearest_loads` (22 targets, all three reasons) |
| FR-007 | UI test: dismissing leaves the set unchanged and not completed; "Use this weight" on 142.5 sets 142.5 kg and leaves it not completed | Passed | UI test: Done leaves set 3 at 140 and not completed; "Use this weight" makes set 4 142.5 kg, not completed |
| FR-008 | `rook-db`: kg and lb inventories replaced independently and persist across reopen | Passed | `plate_inventories_and_bar_choices_persist_validate_and_restore_on_a_replacement_device`; UI test lb unchanged after a kg edit |
| FR-009 | `rook-core`: `PlateSettings::default()` matches R12; `rook-db`: a new store and an older store read the defaults | Passed | `defaults_validate_and_match_the_documented_inventories`, `default_inventories_reach_every_standard_step`; schema 9 store reads defaults |
| FR-010 | `rook-db`: choice per exercise and unit, default fallback, removal prunes choices; UI test: chosen bar remembered after relaunch | Passed | store test (choice, default fallback, pruning); UI test keeps the Technique bar after relaunch |
| FR-011 | `rook-core` rejection tests for every R6 rule (weights, precision, counts, duplicates, bar count, default bar, names); `rook-db`: rejected change leaves stored settings unchanged | Passed | `invalid_inventories_are_refused` (20 rules); store test: rejections leave the archive equal |
| FR-012 | `rook-db`: backup and restore into a fresh store returns inventories and choices; archives 5–8 restore with defaults; schema 9 store opens with defaults | Passed | store test restores into a fresh store with another key; version test reads archives 5–8 with defaults |
| FR-013 | `rook-core` precision table: 0.25, 0.5, 1.25, 2.5 kg and lb plates; lb values stored as kg read back exactly | Passed | `fractional_plates_add_up_exactly` (0.25–2.5 in kg and lb; lb stored as kg reads back exactly) |
| FR-014 | `rook-core` exposes the loading for an inventory and bar to other Rust code (used by #28); unit test calls it directly | Passed | `PlateInventory::loading` and `plate_loading` are public core functions, called directly by the core tests |
| FR-015 | `bash scripts/check-accessibility.sh` audits the workout with plate lines (top and end), the sheet, the unreachable sheet, and Plates and bars at default and largest text; UI test checks the VoiceOver labels | Passed | 2026-12-16: 4 of 4 passed, including the workout at the default size (see Revisions) |
| FR-016 | Review: no new network, notification, or logging code in the change; `rook-ffi` exports are pure | Passed | Diff review 2026-12-15: no network, notification, Live Activity, or logging code; exports are pure |
| SC-001 | UI test: summary visible with zero taps; sheet after one tap | Passed | UI test: lines visible with no tap; one tap opens the sheet |
| SC-002 | `rook-core` fixture table of at least 50 targets across default and customized kg and lb inventories | Passed | Core tables: 26 reachable, 22 unreachable, and 14 precision targets across default and custom kg and lb inventories, plus every 2.5 kg step to 405 kg and 5 lb step to 735 lb |
| SC-003 | Same table: every unreachable target flagged, never shown as valid, nearest offered when it exists | Passed | Unreachable table: every target flagged, never reachable, nearest offered when it exists |
| SC-004 | Timed automated run of quickstart step 5 (change one count, choose a bar) under 1 minute | Passed | UI test asserts Settings → Plates and bars, four count changes, and the lb check finish in under 60 s (passed each run) |
| SC-005 | Covered by FR-007 checks | Passed | FR-007 evidence |
| SC-006 | Covered by FR-012 checks | Passed | FR-012 evidence |
| Migration | `rook-db`: schema 9 store opens as 10 with records unchanged; interrupted bump leaves 9; archive 9 round-trips; archives 5–8 parse; newer refused | Passed | `schema_nine_stores_and_version_eight_archives_read_with_default_plates_and_mark_schema_ten` |
| Merge | `rook-core`/`rook-db`: bar choices follow rest-defaults merge rules; fingerprint changes when they differ | Passed | `manage::tests::merged_bar_choices_follow_the_rest_default_rule_and_the_fingerprint` |
| Bindings | `EngineTests.swift`: `plate_loading`, `offers_plate_calculator`, `replace_plate_inventory`, `choose_exercise_bar` through real bindings | Passed | `testPlateCalculatorAndInventoriesWorkThroughTheBindings` (swift test, 4 passed) |

The new UI test identity is added to `REQUIRED_NATIVE_TESTS` in `scripts/ci-policy.py`. Build SwiftUI changes with `-Xfrontend -warn-long-expression-type-checking=150` before review (CI's Xcode 26.6 has tighter limits).

Covering runs on 2026-12-15 (local Apple silicon, Xcode 27, dedicated iPhone 17 Pro simulator `rook UI tests`):

- `bash scripts/check-rust.sh`: passed (core 74, store 30 + 19, FFI 1).
- `cargo +1.91 check --workspace --all-targets --all-features --locked`: passed.
- `bash scripts/check-repository.sh`: passed (29 policy tests, Markdown lint, actionlint, ShellCheck, icon check).
- `SIMULATOR_UDID=<dedicated> bash scripts/check-apple.sh`: passed, 46 native tests without skips and all required identities (the two plate tests 18–19 s). The keyboard Done added afterwards was rechecked with the plate tests and the rest test.
- `bash scripts/check-accessibility.sh`: passed, 4 of 4 (rerun 2026-12-16 after the workout-screen fixes, with `check-apple.sh` again passing 46 tests).
- Debug simulator build with `-warn-long-expression-type-checking=150`: no warnings.

Hosted CI (Xcode 26.6, `macos-26`): PR #136's first run [49864813529](https://github.com/kafkade/rook/actions/runs/49864813529) failed one UI test (see Revisions, 2026-12-16 test fix); the final run [49892391559](https://github.com/kafkade/rook/actions/runs/49892391559) passed every job, with Apple validation in 32 minutes. The PR merged on 2026-12-16 as `54a2e6f` and closed #27.

Suggested delivery: two PRs. (1) Rust core, store, archive, FFI, and Swift transport tests. (2) Swift row summary, sheet, inventory screen, fixture, UI and accessibility tests, required identities, and documentation (`docs/architecture.md`, `PRODUCT.md`, `CHANGELOG.md`).

## Revisions

- 2026-12-15 (implementation note, no behavior change): the search in R3 builds per-suffix reachability bitsets (pair counts split into powers of two) and reconstructs the heaviest-first answer from them, instead of memoizing failures. The result is identical (greedy's answer whenever greedy succeeds), but the worst case at the R6 limits stays at a few MB and milliseconds; a memo could reach tens of millions of entries.
- 2026-12-15 (binding refinement): `plate_loading` takes no unit (the calculation is unit-free; the caller passes that unit's bar and plates), and a stateless `plate_bar(plates, exercise_id, unit)` returns the exercise's remembered bar or the default, so that rule stays in Rust rather than being repeated in Swift. Bar lookups return an error rather than panicking for an inventory without bars.
- 2026-12-15 (implementation notes, no design change): the calculator sheet opens full height (medium cut off the result and nearest loads), and the workout screen presents it rather than the set row, because a lazily rebuilt row dismissed it (found by the accessibility audit). "Use this weight" goes through `RookModel`'s pending set edit, the same path as typing. Unreachable loads use a new adaptive `RookColor.warning` from the approved mockup (DESIGN.md). The `plates` fixture adds a fifth set with no weight for the empty-row case.
- 2026-12-15 (accessibility audit scope), superseded 2026-12-16: the workout screen's default-size findings were first left for a follow-up.
- 2026-12-16 (maintainer-requested fix): the workout screen now passes the audit at the default size too, audited at its top and scrolled to its end. Fixes: the reps column is 58 pt with an em dash placeholder (the "Reps" placeholder was clipped); the Set header doesn't truncate; Add workout note, Add set, and Add exercise use a wrapping row action instead of a truncating `Label`; the exercise footer wraps; the summary card's progress bars are one accessibility element (each 4 pt bar was too small a target); the Previous cell is one row-height element whose label includes effort and note details; the completion checkmark scales with its circle instead of a fixed font size; plate-line glyphs are hidden from VoiceOver. The audit's default-size "may be clipped at larger sizes" predictions on static text are logged rather than failed, as its Dynamic Type predictions already were, because the largest-size run renders and audits that size; text fields are still enforced.
- 2026-12-15 (implementation note): the calculator, bar, and plate sheets gain the keyboard Done the workout already has, since the decimal pad has no return key; the accessibility audit found the keyboard could not be dismissed.
- 2026-12-16 (test fix, no design change): on the hosted runner `testCaptureEmptyStartedWorkoutLightDarkAndLargeText` tapped "Remove exercise" as soon as the menu item existed and the tap was ignored (the menu's opening isn't covered by `ROOK_TEST_ANIMATIONS=off`); it now waits with `tapHittable`, like the suite's other menu taps.
- 2026-12-15 (test fix): `testRestAdjustsAndPausingStopsTheWorkoutClock` scrolls to the exercise footer, which the example routine's barbell plate lines can push below the fold.

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-15 | Plan | Maintainer accepted plan 003, including the Done-only calculator sheet. Implementation is not yet authorized. |
| 2026-12-15 | Implementation | Maintainer authorized implementing spec 003 (`/speckit-implement`). |
