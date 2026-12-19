---
description: "Task list for spec 003: plate calculator with bar and plate inventory"
---

# Tasks: Plate calculator with bar and plate inventory

**Input**: Design documents from `specs/003-plate-calculator/` ([plan](plan.md), [spec](spec.md), [research](research.md), [data model](data-model.md), [contracts](contracts/), [quickstart](quickstart.md))

**Prerequisites**: Spec accepted 2026-12-15 (D1 = A, D2 = C, D3 = B, D4 = B, D5 = C with mockup B; sheet mockup approved). Plan accepted 2026-12-15, including the Done-only sheet. Implementation authorized by the maintainer 2026-12-15.

**Tests**: Included. R-17 requires Rust tests, the plan's Verification table names a check for every FR and SC, and `AGENTS.md` requires Rust and native checks for binding changes.

**Organization**: Shared foundations first (types, validation, settings field, versions, binding records), then one phase per user story in spec priority order.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies on incomplete tasks)
- **[Story]**: US1 see what to load, US2 unreachable loads, US3 own bars and plates (from spec.md)

## Path Conventions

Rust: `crates/rook-core/src/` (unit tests in each module's `tests`), `crates/rook-db/src/lib.rs` (its `tests` module holds version and migration tests), `crates/rook-db/tests/workout_store.rs`, `crates/rook-ffi/src/lib.rs`. Swift: `apple/Rook/`, `apple/RookKit/Tests/RookKitTests/`, `apple/RookUITests/`, `apple/RookAccessibilityUITests/`. Generated bindings under `apple/RookKit/Sources/` are regenerated with `bash scripts/build-apple.sh simulator`, never edited.

---

## Phase 1: Setup

- [x] T001 Create `crates/rook-core/src/plates.rs` with a module doc stating that it owns plate inventories and the loading calculation in integer hundredths of the entered unit (research R1, R2), and declare and re-export it from `crates/rook-core/src/lib.rs` (verified: cargo test -p rook-core passed (74))
- [x] T002 [P] Add a Debug-only `ROOK_FIXTURE` value `plates` in `apple/Rook/TestFixtures.swift`, seeded through the engine: unit kg; an active workout with the library exercise `rook:barbell-back-squat` (weight × reps) whose sets are a completed warm-up 60 kg × 5, a completed 140 kg × 5, then 140 kg × 5 and 141 kg × 5 not completed, all entered in kg; default inventories (an added Technique bar comes in T040) (verified: fixture seeds in testPlateCalculatorLoadsTheBarFromTheSetRow; adds a fifth set with no weight for the empty-row case)

---

## Phase 2: Foundational (blocks all stories)

- [x] T003 Define `PlateSettings`, `PlateInventory`, `PlateCount`, `Bar`, and `BarChoice` in `crates/rook-core/src/plates.rs` per data-model.md (`PlateSettings.kg`, `PlateSettings.lb`, `PlateSettings.bar_choices`, `PlateInventory.plates`, `PlateInventory.bars`, `PlateInventory.default_bar`, `PlateCount.weight`, `PlateCount.count`, `Bar.id`, `Bar.name`, `Bar.weight`, `BarChoice.kg`, `BarChoice.lb`), with serde `deny_unknown_fields`, and `Default` producing the R12 inventories with the fixed default bar IDs from data-model.md `Bar.id` (verified: plates::tests::defaults_validate_and_match_the_documented_inventories)
- [x] T004 Implement validation in `crates/rook-core/src/plates.rs` for every rule in data-model.md `PlateCount.weight`, `PlateCount.count`, `Bar.name`, `Bar.weight`, `Bar.id`, `PlateInventory.plates`, `PlateInventory.bars`, `PlateInventory.default_bar`, `BarChoice.kg`, and `BarChoice.lb`, reusing `require_precision` for two-decimal weights; return typed `ValidationError` messages that name the rule, not the data (FR-011) (verified: plates::tests::invalid_inventories_are_refused)
- [x] T005 Add `Settings.plates` in `crates/rook-core/src/lib.rs` (serde default, omitted while it equals `PlateSettings::default()`, research R4) and validate it in `Archive::validate` next to `rest_defaults`, requiring data-model.md `PlateSettings.bar_choices` keys to reference known exercises (verified: rook-db version test; archives without plates read as defaults)
- [x] T006 Bump `ARCHIVE_VERSION` to 9 in `crates/rook-core/src/lib.rs` and make `parse_archive` in `crates/rook-db/src/lib.rs` read versions 5–8 unchanged, per contracts/archive-v9.md; update its version comment (verified: schema_nine_stores_and_version_eight_archives_read_with_default_plates_and_mark_schema_ten)
- [x] T007 Bump `SCHEMA_VERSION` to 10 in `crates/rook-db/src/lib.rs` with a 9 → 10 step through `bump_schema` (records unchanged), and extend the schema doc comment for `Settings.plates` (verified: same test; interrupted bump leaves schema 9)
- [x] T008 [P] Add version tests to the `tests` module of `crates/rook-db/src/lib.rs`: a schema 9 store opens as 10 with identical records and default inventories; an interrupted 9 → 10 bump (via `before_migration_commit`) leaves schema 9; archives 5–8 parse with defaults; archive 9 round-trips; an archive whose inventories are default has no `settings.plates`; archive 10 and schema 11 are refused with the "newer rook version" messages (verified: cargo test -p rook-db --lib passed (30))
- [x] T009 [P] Add unit tests in `crates/rook-core/src/plates.rs`: defaults equal R12 and validate; each R6 limit and rule in T004 is rejected (FR-009, FR-011) (verified: plates::tests::invalid_inventories_are_refused, defaults test)
- [x] T010 Add the plate records (`PlateSettings`, `PlateInventory`, `PlateCount`, `Bar`, `BarChoice` as a list like `RestDefault`) and `Snapshot.plates` (always populated) in `crates/rook-ffi/src/lib.rs`, per contracts/plate-bindings.md (verified: cargo clippy --workspace passed; Swift transport test reads snapshot.plates)
- [x] T011 Regenerate the Swift bindings with `bash scripts/build-apple.sh simulator` and confirm `apple/RookKit` and the app build (verified: bash scripts/build-apple.sh simulator)

**Checkpoint**: Stores and backups carry inventories with the right versions; snapshots show the defaults in Swift.

---

## Phase 3: User Story 1 - See what to load for this set (Priority: P1) 🎯 MVP

**Goal**: Barbell and Smith machine rows show the plates per side with no tap and open the calculator in one.

**Independent Test**: With `ROOK_FIXTURE=plates`, rows read 20 and 25 · 25 · 10; tapping set 2 opens the sheet at 140 kg with a 20 kg bar, and dismissing it changes nothing.

### Tests for User Story 1

- [x] T012 [P] [US1] Add reachable-loading tests in `crates/rook-core/src/plates.rs`: 60 → 20, 100 → 25 · 15, 140 → 25 · 25 · 10, the bar alone, 225 lb → 45 · 45 with lb defaults; 0.25, 0.5, 1.25, and 2.5 plates in kg and lb; an lb load stored as kg and rounded by `display_load` loads exactly; identical inputs give identical results; heaviest-first equals greedy when greedy succeeds; the greedy-miss case (one pair of 15, two pairs of 10, 20 per side) gives 10 + 10; counts are never exceeded and odd counts leave a plate unused; defaults reach every 2.5 kg step to 405 kg and every 5 lb step to 735 lb (FR-003, FR-004, FR-005, FR-009, FR-013, FR-014) (verified: reachable_loads_are_heaviest_first_and_match_greedy, backtracking_finds_loads_greedy_misses, counts_are_never_exceeded_and_odd_plates_stay_unused, fractional_plates_add_up_exactly, default_inventories_reach_every_standard_step, identical_inputs_give_identical_loadings)
- [x] T013 [P] [US1] Add eligibility tests in `crates/rook-core/src/plates.rs`: true only for weight × reps with barbell or Smith machine; false for other measures, other equipment, and no equipment (FR-001, D1) (verified: only_barbell_and_smith_machine_weight_reps_offer_plates)

### Implementation for User Story 1

- [x] T014 [US1] Implement `PlateInventory::loading(target, bar_weight)` in `crates/rook-core/src/plates.rs` per research R2–R3 and data-model.md `PlateLoading.target`, `PlateLoading.bar_weight`, and `PlateLoading.outcome`: integer hundredths, memoized heaviest-first search with backtracking, descending per-side list; until T024, targets it can't make return `Unreachable` with no nearest loads; usable from other Rust code for #28 (FR-014) (verified: plates tests; search replaced by per-suffix reachability bitsets (plan Revisions))
- [x] T015 [US1] Implement `offers_plate_calculator(measure, equipment)` in `crates/rook-core/src/plates.rs` (research R7) (verified: only_barbell_and_smith_machine_weight_reps_offer_plates)
- [x] T016 [US1] Export `plate_loading`, `offers_plate_calculator`, and `default_plate_settings` with the `PlateLoading`, `LoadOption`, `PlateOutcome`, and `UnreachableReason` records in `crates/rook-ffi/src/lib.rs` per contracts/plate-bindings.md (invalid input returns `Operation`, never panics), then regenerate bindings with `bash scripts/build-apple.sh simulator` (verified: bash scripts/build-apple.sh simulator; also exports plate_bar (plan Revisions))
- [x] T017 [P] [US1] Add a transport test to `apple/RookKit/Tests/RookKitTests/EngineTests.swift`: `plateLoading` for 140 kg returns 25 · 25 · 10; `offersPlateCalculator` true and false cases; `snapshot.plates` equals `defaultPlateSettings()` (verified: swift test --filter EngineTests passed (4))
- [x] T018 [US1] Add a loading cache to `RookModel` in `apple/Rook/AppModel.swift`, keyed by target, unit, bar, and inventory; the bar for an exercise and unit is its data-model.md `BarChoice.kg` or `BarChoice.lb` entry, otherwise that inventory's `PlateInventory.default_bar`; failed calculations return nil rather than showing an error per row (verified: UI test reads cached loadings on every row)
- [x] T019 [US1] Create `apple/Rook/PlateCalculator.swift` with the sleeve shape (plates sized by weight, heaviest at the collar, height from `@ScaledMetric`) and the row summary line per research R8: interaction tint for sets not completed, `RookColor.secondary` for completed sets, "Plates" when the load is empty or zero, the bar alone, a VoiceOver label such as "Plates per side: 25, 25, 10 kilograms" with the hint "Opens the plate calculator", localization-ready strings, and the identifier `plate-summary-{position}-{index}` (verified: UI test labels; captures in .impeccable/review/plates/)
- [x] T020 [US1] In `SetRow` in `apple/Rook/WorkoutView.swift`, show the summary line for rows where `offersPlateCalculator(measure:equipment:)` is true (performed measure, catalog equipment), in both the standard and accessibility layouts (under the weight field), computed from the row's current load text and entered unit so it follows typing; one tap opens the calculator sheet (verified: testPlateCalculatorLoadsTheBarFromTheSetRow; standard and XXXL layouts captured)
- [x] T021 [US1] Add the calculator sheet to `apple/Rook/PlateCalculator.swift` per the approved sheet mockup and research R9: medium and large detents, Done only, target field starting at the row's load (local, never written back), the bar's name and weight, drawn sleeve with labelled plates, per-side and loaded totals, privacy cover; it writes nothing (verified: UI test; full-height sheet (plan Revisions))
- [x] T022 [US1] Add UI test `testPlateCalculatorLoadsTheBarFromTheSetRow` in `apple/RookUITests/RookUITests.swift` with `ROOK_FIXTURE=plates`: summaries read 20 and 25 · 25 · 10 with no tap and have the VoiceOver label; tapping set 2 opens the sheet at 140 kg with a 20 kg bar; editing the sheet's target doesn't change the set; Done leaves the set unchanged and not completed; a row with its load cleared still opens the calculator; and add the identity to `REQUIRED_NATIVE_TESTS` in `scripts/ci-policy.py` (FR-001, FR-002, FR-003, FR-007, SC-001, SC-005) (verified: testPlateCalculatorLoadsTheBarFromTheSetRow passed; in REQUIRED_NATIVE_TESTS)

**Checkpoint**: User Story 1 works with default inventories; it's a viable increment on its own.

---

## Phase 4: User Story 2 - Know when a load can't be made (Priority: P1)

**Goal**: Unreachable loads are flagged with a reason and the nearest loads, and "Use this weight" applies one.

**Independent Test**: Set 3 (141 kg) shows "Can't make 141 · try 140 or 142.5"; in the sheet, "Use this weight" on 142.5 makes the row 142.5 kg, not completed.

### Tests for User Story 2

- [x] T023 [P] [US2] Add unreachable tests in `crates/rook-core/src/plates.rs`: `below_bar` (10 kg → bar alone as nearest above), `beyond_inventory` (above the maximum → the maximum as nearest below; targets above 2000), `no_combination` (101 → 100 and 102.5; 141 → 140 and 142.5; an odd hundredth per side); none is ever reported reachable; and complete the fixture table to at least 50 targets across default and customized kg and lb inventories, including an empty inventory (FR-006, SC-002, SC-003) (verified: unreachable_targets_give_a_reason_and_the_nearest_loads, large_inventories_stay_bounded)

### Implementation for User Story 2

- [x] T024 [US2] Implement reasons and nearest loads in `crates/rook-core/src/plates.rs` per research R3 and data-model.md `PlateLoading.reason`, `PlateLoading.below`, and `PlateLoading.above`: a subset-sum over achievable per-side sums scaled by the plates' greatest common divisor, with each nearest total decomposed by the T014 search (verified: same tests)
- [x] T025 [US2] Add an adaptive `RookColor.warning` to `apple/Rook/Theme.swift` (the mockup's light `#9A3412`, dark `#F6B98A`, at least 4.5:1 on the surface), and show the unreachable summary line in `apple/Rook/PlateCalculator.swift`: a drawn warning glyph and "Can't make 141 · try 140 or 142.5" (localization-ready, with a VoiceOver label naming both options) (verified: capture and accessibility audits)
- [x] T026 [US2] Add the sheet's unreachable state to `apple/Rook/PlateCalculator.swift`: a flag with a reason-specific explanation, "Nearest loads" with each total and its plates, and "Use this weight" that sets the row's load text in its entered unit and flushes it through the row's existing pending-edit path in `apple/Rook/WorkoutView.swift`, then closes the sheet without completing the set (D4, research R9) (verified: UI test Use this weight on 142.5; sheet presented by the workout screen (plan Revisions))
- [x] T027 [US2] Extend `testPlateCalculatorLoadsTheBarFromTheSetRow` in `apple/RookUITests/RookUITests.swift`: set 3 shows the unreachable line; its sheet offers 140 and 142.5 kg; "Use this weight" on 142.5 makes the row read 142.5 and leaves it not completed (FR-006, FR-007) (verified: same UI test)

**Checkpoint**: User Stories 1 and 2 work with default inventories.

---

## Phase 5: User Story 3 - Set up my own bars and plates (Priority: P2)

**Goal**: Edit kg and lb inventories and bars in Settings, and choose a bar per exercise from the calculator.

**Independent Test**: With a Technique bar (15 kg) chosen for back squat, the sheet uses 15 kg after relaunch; setting 25 kg plates to 0 changes the rows; the lb inventory is unaffected; inventories and the choice survive backup and restore into a fresh store.

### Tests for User Story 3

- [x] T028 [P] [US3] Add unit tests in `crates/rook-core/src/plates.rs` for the data-model.md state changes: replacing an inventory prunes that unit's bar choices whose bar is gone; choosing a bar sets data-model.md `BarChoice.kg` or `BarChoice.lb`, and choosing the default clears it; an entry with neither is removed (verified: replacing_an_inventory_prunes_choices_for_removed_bars, choosing_the_default_bar_clears_the_choice)
- [x] T029 [P] [US3] Add merge tests in `crates/rook-core/src/manage.rs`: the target keeps its bar choices, otherwise the smallest source ID's choices move to it, sources' entries are removed, and the merge fingerprint changes when choices differ (research R5) (verified: manage::tests::merged_bar_choices_follow_the_rest_default_rule_and_the_fingerprint)
- [x] T030 [P] [US3] Add integration tests in `crates/rook-db/tests/workout_store.rs`: kg and lb inventories are replaced independently and persist across reopen; an invalid replacement leaves stored settings byte-equal; a bar choice persists; removing its bar falls back to the default; backup and restore into a fresh store return inventories and choices (FR-008, FR-010, FR-011, FR-012, SC-006) (verified: plate_inventories_and_bar_choices_persist_validate_and_restore_on_a_replacement_device)

### Implementation for User Story 3

- [x] T031 [US3] Implement `PlateSettings::replace_inventory(unit, inventory)` and `PlateSettings::choose_bar(exercise_id, unit, bar_id)` in `crates/rook-core/src/plates.rs` per data-model.md "State changes", `PlateSettings.bar_choices`, `BarChoice.kg`, and `BarChoice.lb` (verified: core state tests above)
- [x] T032 [US3] Carry bar choices through exercise merge in `crates/rook-core/src/manage.rs`, following the `rest_defaults` rules and adding them to the merge fingerprint (verified: merge test above)
- [x] T033 [US3] Add `replace_plate_inventory(unit, inventory)` and `choose_exercise_bar(exercise_id, unit, bar_id)` to `crates/rook-db/src/lib.rs`, each one immediate transaction that reads the archive, applies T031, validates, and writes settings (verified: cargo test -p rook-db --test workout_store passed (19))
- [x] T034 [US3] Expose both as engine methods in `crates/rook-ffi/src/lib.rs` per contracts/plate-bindings.md and regenerate bindings with `bash scripts/build-apple.sh simulator` (verified: bash scripts/build-apple.sh simulator)
- [x] T035 [P] [US3] Add a transport test to `apple/RookKit/Tests/RookKitTests/EngineTests.swift`: replace an inventory and choose a bar through the real bindings; an invalid inventory throws `Operation` and leaves the snapshot unchanged (verified: testPlateCalculatorAndInventoriesWorkThroughTheBindings)
- [x] T036 [US3] Add `EngineCommand.replacePlateInventory` and `.chooseExerciseBar` with their `perform` mappings in `apple/Rook/Storage.swift` (verified: UI test bar choice and inventory edits)
- [x] T037 [US3] Create `apple/Rook/PlateInventory.swift` (Plates and bars) per the approved mockup and research R10: kg/lb segmented control; plate rows with count steppers; add and remove plate weights; bars section with add, rename, change weight, set default, and remove (the default and the last bar can't be removed); each change sends the unit's whole inventory; Rust's message on rejection; explanatory footer "Count every plate. Plates load in pairs, so an odd one is left over." (verified: UI test steppers; accessibility audit "plates and bars")
- [x] T038 [US3] Link "Plates and bars" from the Training section in `apple/Rook/BackupsSettings.swift`, and make the sheet's "Edit plates and bars" push the same view in `apple/Rook/PlateCalculator.swift` (verified: UI test opens it from Settings; audit opens it from the sheet)
- [x] T039 [US3] Replace the sheet's bar label with a menu in `apple/Rook/PlateCalculator.swift`: the unit's bars with a checkmark on the one in use and a footnote "Remembered for" followed by the exercise name; choosing one sends `.chooseExerciseBar` and recalculates (D2) (verified: UI test chooses the Technique bar)
- [x] T040 [US3] Add a kg Technique bar (15 kg) to the `plates` fixture in `apple/Rook/TestFixtures.swift`, and extend `testPlateCalculatorLoadsTheBarFromTheSetRow` in `apple/RookUITests/RookUITests.swift`: choose it in the sheet; relaunch; the sheet still uses 15 kg; in Plates and bars set 25 kg plates to 0 and see set 2's line change; the lb inventory is unchanged; time this step for SC-004 (FR-008, FR-010, SC-004) (verified: UI test relaunch keeps the bar; 10 kg count to 0 changes set 2; lb unchanged; under 60 s)

**Checkpoint**: All user stories work independently.

---

## Phase 6: Polish & Cross-Cutting Concerns

- [x] T041 [P] Extend `apple/RookAccessibilityUITests/AccessibilityUITests.swift` to audit the `plates` workout with summary lines, the calculator sheet (reachable and unreachable), and Plates and bars at the default and largest text sizes, and run `bash scripts/check-accessibility.sh` (FR-015) (verified: testPlateCalculatorScreensPassTheAccessibilityAudit and testPlateCalculatorScreensAtAccessibilityTextSize passed)
- [x] T042 [P] Record `RookColor.warning` and the row summary line in `DESIGN.md`, and mark the plate calculator built in `.impeccable/surfaces/active-workout.md` (verified: DESIGN.md warning tokens and plate line; .impeccable/design.json; surface brief)
- [x] T043 Build the app with `-Xfrontend -warn-long-expression-type-checking=150` and split any view it flags in `apple/Rook/PlateCalculator.swift`, `apple/Rook/PlateInventory.swift`, or `apple/Rook/WorkoutView.swift` (verified: clean build with -warn-long-expression-type-checking=150, no warnings)
- [x] T044 Review the change for FR-016: no network, notification, Live Activity, or logging code, and the `rook-ffi` exports are pure (verified: diff review found no network, notification, Live Activity, or logging code)
- [x] T045 Run the covering checks: `bash scripts/check-rust.sh`, `cargo +1.91 check --workspace --all-targets --all-features --locked`, `SIMULATOR_UDID=<dedicated> bash scripts/check-apple.sh`, and `bash scripts/check-repository.sh`, then walk through [quickstart.md](quickstart.md) (verified: check-rust, cargo +1.91 check, check-apple (46 passed, no skips), check-repository, and check-accessibility (4 of 4) passed 2026-12-15; quickstart steps 1–5 and 7 are covered by the UI and accessibility tests, step 6 by the store restore test)

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: none.
- **Foundational (Phase 2)**: after T001; blocks every story. T006 → T007 → T008 in order (same files); T010 → T011.
- **US1 (Phase 3)**: after Phase 2.
- **US2 (Phase 4)**: after T014 (extends the calculation) and T019–T022 (extends the row, sheet, and UI test).
- **US3 (Phase 5)**: Rust tasks (T028–T034) need only Phase 2; Swift tasks T039–T040 need the sheet from T021.
- **Polish (Phase 6)** and **TV01–TV03**: after the desired stories.

### Within Each User Story

- Write each test first and confirm it fails, then implement.
- Core before store before FFI before Swift; regenerate bindings after each FFI change.
- T022, T027, and T040 edit the same UI test in order.

### Parallel Opportunities

- T002 alongside Phase 2.
- T008 and T009 together once T003–T007 are in.
- In US1: T012 and T013 together; T017 alongside T018–T021.
- In US3: T028, T029, and T030 together; T035 alongside T036–T038.
- US3's Rust tasks can proceed alongside US1 and US2's Swift work.

## Parallel Example: User Story 3

```text
After T027: run T028 (core state tests), T029 (merge tests), and T030 (store tests) together.
After T034: run T035 (transport test) alongside T036–T038 (Swift commands, inventory screen, links).
```

## Implementation Strategy

### MVP First (User Story 1)

1. Phases 1–2, then Phase 3.
2. Validate with quickstart step 1 and the US1 part of the UI test. Stop for review.

### Incremental Delivery

The plan suggests two PRs:

1. **Rust core, store, archive, bindings**: T001, T003–T017, T023–T024, T028–T035 (Swift transport tests included because bindings change).
2. **Swift UI and UI tests**: T002, T018–T022, T025–T027, T036–T045, TV01–TV03.

---

## Notes

- [P] tasks touch different files and have no incomplete dependencies.
- `AGENTS.md` overrides the core template's "commit after each task": agents leave all changes uncommitted for maintainer review.
- Use a dedicated simulator (`SIMULATOR_UDID`) and check `ps` for other projects' UI runs before UI tests.
- Stop at each checkpoint to validate the story independently.

## Completion rules

- Tick a task only after its check passes, and note the evidence on the task
  line, for example `- [x] T012 … (verified: cargo test -p rook-core plates passed)`.
- If the implementation contradicts the plan, stop and propose a revision for
  the plan's "Revisions" section instead of changing the design silently.
- Follow the repository's Git policy; don't commit unless `AGENTS.md` allows
  it.

## Phase N+1: Verification and documentation

- [x] TV01 Fill the plan's Verification table with each command, result, and evidence (verified: plan Verification table filled; hosted CI run 49892391559 passed on PR #136, merged 2026-12-16)
- [x] TV02 Update directly related documentation (`docs/architecture.md` for the plates module and stateless exports, `PRODUCT.md` capabilities) and the changelog's Unreleased section in `CHANGELOG.md` (verified: docs/architecture.md, PRODUCT.md, SECURITY.md (format versions), DESIGN.md, CHANGELOG.md Unreleased; Markdown lint passed)
- [x] TV03 Update the release contract or issue checklists (R-17, #27) only as far as the evidence supports, and only with authorization for issue changes (verified: release contract unchanged (R-17 wording already updated); #27 acceptance criteria ticked with an evidence comment, authorized by the maintainer 2026-12-16; progress noted on #60)
