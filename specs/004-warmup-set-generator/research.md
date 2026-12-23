# Research: Warm-up set generator

Decisions for [plan.md](plan.md), from the accepted [spec](spec.md) (D1 = A, D2 = B, D3 = A, D4 = A) and the code on `main` at `f23e29d`. Each entry gives the decision, the rationale, and the alternatives considered.

## R1: Where the rules live

- **Decision**: A new platform-free module `crates/rook-core/src/warmups.rs` owns the scheme, its default and validation, the target rule (R3), the rounding (R4), and `Workout::add_warmups` (R7). `rook-db` wraps it in one transaction; `rook-ffi` exposes one engine method per change and two pure exports.
- **Rationale**: `AGENTS.md` keeps workout rules in Rust and out of views (N-05). Spec 003 put the plate calculation in its own module (`plates.rs`); warm-ups depend on it but are a separate rule, so a sibling module keeps `lib.rs` and `live.rs` from growing.
- **Alternatives**: Adding the logic to `plates.rs` (mixes two features' rules); computing warm-ups in Swift from `plate_loading` (duplicates rules across languages, forbidden).

## R2: Scheme representation and limits

- **Decision**: `Settings.warmups: WarmupScheme { steps: Vec<WarmupStep> }`, `WarmupStep { percent: Option<u8>, reps: u32 }`, where no percent means the empty bar. Limits: 1–8 steps; percentages 5–95 in steps of 5; reps 1–20; empty-bar steps only before percentage steps; each percentage greater than the one before. Default: bar × 10, 40% × 5, 60% × 3, 80% × 2 (FR-012). Stored like `plates`: `#[serde(default, skip_serializing_if = "WarmupScheme::is_default")]`.
- **Rationale**: An optional percent is the smallest shape that holds both step types and reads clearly in the archive (`{"reps": 10}`, `{"percent": 40, "reps": 5}`). 5% steps keep the editor's pickers short (19 choices) and cover common schemes; nobody warms up at 43%. Eight steps exceed any common ramp. Requiring bar steps first and rising percentages keeps generated loads ascending (FR-005) without reordering the lifter's scheme behind their back.
- **Alternatives**: An enum `Bar | Percent(u8)` (more verbose JSON for the same meaning); whole percentages 1–99 (longer pickers, no real use); allowing any order and sorting (would silently differ from what the editor shows).

## R3: The target

- **Decision**: The target is the set with the heaviest canonical load among the row's sets whose kind isn't warm-up and whose load is positive; ties take the first. Its value is that set's load in its entered unit (`display_load`), and that unit decides the bar, inventory, and generated sets' unit (spec Edge Cases; ADR 0005). A set with no entered unit uses the settings unit, as rows do today. No such set → `NoTarget`.
- **Rationale**: Matches the spec's assumption that warm-ups lead to the top set; comparing in kg makes mixed-unit rows deterministic; `display_load` is how rows already read entered values back exactly (R-10).
- **Alternatives**: The first incomplete working set (wrong after a heavy top single); the last set (wrong with back-off sets).

## R4: Rounding each step

- **Decision**: For a percentage step, the raw load is `target × percent / 100` rounded to hundredths of the unit (the plate calculation's precision). It goes through `PlateInventory::loading(raw, bar.weight)` for the target unit's inventory and the exercise's bar (`PlateSettings::bar_for`, spec 003 D2):
  - `Reachable` → the raw load;
  - `Unreachable { below, above }` → the nearer of the two; equal distances take `below`; with only one, that one (`BelowBar` gives the bar as `above`).
  An empty-bar step's load is the bar. A load not lighter than the target is dropped; a percentage step whose load equals the previous kept load is dropped; empty-bar steps are kept even when they repeat (spec FR-004). If nothing remains, generation fails with "Nothing in your warm-up scheme is lighter than {target}." and changes nothing.
- **Rationale**: Reuses spec 003's exact, deterministic calculation (FR-004 of both specs), so a generated row's plate line is always reachable. Rounding the raw load to hundredths first avoids the calculation's precision error (for example 102.5 × 35% = 35.875). Ties to the lighter load are the conservative choice for a warm-up. The verified examples (56 → 55, 84 → 85, 112 → 112.5, 24 → 25 kg) follow this rule.
- **Interpretation recorded**: The spec keeps empty-bar steps "always", and also says a target equal to the bar adds nothing (User Story 1, scenario 5). The plan applies the "not lighter than the target" rule to every step, bar steps included; the "always kept" rule exempts bar steps only from duplicate removal.
- **Alternatives**: Always rounding down (makes 84 kg into 82.5 kg, further from the scheme than 85); rounding to a fixed increment (ignores the inventory, against R-18).

## R5: Marking generated sets

- **Decision**: `WorkoutSet.generated: bool`, serialized only when true (`#[serde(default, skip_serializing_if = "is_false")]`). Validation: a generated set must be a warm-up. Changing a set's kind clears the mark, in the active workout and in the history editor (FR-009). Editing weight, reps, effort, or note keeps it. Add set never copies it (it builds a new set and copies values only). Completing or uncompleting a set keeps it.
- **Rationale**: FR-006 (replace only generated, incomplete sets) and FR-010 (skip them when matching) need provenance that survives relaunch and backup. A boolean on the set is the smallest change; making it imply warm-up keeps the meaning clear and lets "a changed kind is an ordinary set" (FR-009) be one rule.
- **Alternatives**: A list of generated set IDs per workout exercise (two places to keep consistent); inferring generation from kind and position (hand-marked warm-ups would be indistinguishable, breaking D2's "hand-marked warm-ups behave exactly as today").

## R6: Set matching skips generated sets (D2 = B)

- **Decision**: Every place that matches a set by position uses its position among the row's sets that aren't generated:
  - `PreviousSessions::set` returns the `index`-th non-generated set of the previous row; a session counts as performed for an exercise only if it completed a non-generated set.
  - `Workout::from_routine` repeats the kind of the `index`-th non-generated set of the routine slot's last session.
  - `Workout::add_exercise` creates as many sets as the previous row had non-generated sets, with the matching kinds.
  - `rook-ffi`'s `resolve` gives generated sets no Previous value and other sets the Previous value at their non-generated position.
  - `Routine::from_workout` counts only non-generated completed sets.
- **Rationale**: These are all the index-based paths found (spec Current behavior; `live.rs` lines 95–135 was found during planning). Skipping generated sets keeps the next workout's working sets aligned (SC-004) while hand-marked warm-ups count exactly as today.
- **Alternatives**: Skipping all warm-ups (changes today's behavior for hand-marked warm-ups, which D2 = B ruled out).

## R7: Adding and redoing warm-ups

- **Decision**: `Workout::add_warmups(row_id, exercise, settings) -> Result<u32, ValidationError>`:
  1. The row must be eligible (`offers_plate_calculator(row.measure, exercise.equipment)`, D1) and the workout must be active.
  2. Compute the target (R3) and the loads (R4) before changing anything.
  3. Remove the row's incomplete generated sets; keep completed generated sets and every other set.
  4. Insert the new sets, ascending, immediately before the row's first set that isn't a warm-up.
  5. Fail without changes if the row would exceed 100 sets.
  6. Return the number added, for the VoiceOver announcement.

  The rest timer, pause state, and other rows are untouched. `rook-db` runs it in one immediate transaction.
- **Rationale**: Covers FR-005–FR-007 in one all-or-nothing operation. Removing incomplete generated sets first lets "Redo warm-ups" follow a changed target (User Story 1, scenario 6). Completed generated sets stay, as the spec says, even though a redo may then repeat a lighter load the lifter already did; they can delete it.
- **Alternatives**: Also replacing completed generated sets (would erase performed work); skipping steps whose load was already completed (hidden behavior the spec doesn't ask for).

## R8: The menu item and its target label (D4 = A)

- **Decision**: In `ExerciseHeader`'s actions menu, eligible rows get a button between Rest timer and Move up: "Add warm-ups", or "Redo warm-ups" when the row has any generated set, with the subtitle "to {target}" (for example "to 140 kg"). With no target the button is disabled with the subtitle "Enter a working weight first" (FR-002). The subtitle's target comes from a pure export, `warmup_target(sets)`, given the rows' displayed values, including unsaved drafts, so it matches what the command computes after `perform` flushes drafts. The command is `EngineCommand.addWarmups(rowID)`. On success the app posts the announcement "Added N warm-up sets"; failures show the existing issue banner with Rust's message.
- **Rationale**: Set rows show typed values before the 350 ms autosave, and `RookModel.perform` saves drafts before any command, so the label uses the same values as the command. The rule stays in Rust. A disabled item with a reason follows the native pattern and avoids a dead tap.
- **Alternatives**: Labels from stored values only (can lag one edit behind); passing the target into the command (two sources of truth).

## R9: Versions and compatibility

- **Decision**: Store schema 10 → 11 through `bump_schema`; archive version 9 → 10. Version 10 archives may carry `settings.warmups` and `generated` on sets. Version 5–9 archives read unchanged, with the default scheme and no generated sets. Newer versions are refused. See [contracts/archive-v10.md](contracts/archive-v10.md).
- **Rationale**: `Settings` and `WorkoutSet` use `deny_unknown_fields`, so an older build would reject the new fields with a generic "invalid records" error. Bumping both versions gives the existing "newer rook version" message instead, as spec 003 did (N-04, ADR 0006).
- **Alternatives**: No version bump (older builds fail with a misleading error).

## R10: The scheme editor

- **Decision**: Settings › Training gains "Warm-ups", next to "Plates and bars", opening `WarmupSchemeView` (new file `apple/Rook/WarmupScheme.swift`) as in the rendered mockup `warmups-scheme.png`. It's a list in permanent edit mode:
  - each step has a step picker (Empty bar, 5%–95%) and a reps picker (1–20), both native menu pickers;
  - steps are deleted and reordered with the native controls;
  - "Add step" adds the next sensible step (10 points above the last percentage, capped at 95, with the last step's reps);
  - "Restore default" is shown only when the scheme differs from the default.

  Every change is saved at once through `replace_warmup_scheme`, as the plates screen does. A change Rust rejects, such as moving a bar step after a percentage, shows Rust's message and the stored scheme stays on screen.
- **Rationale**: Follows the plates screen's immediate-save pattern (`changePlates`), with native controls and no draft state.
- **Open item**: The maintainer reviewed the scheme mockup with the D4 options but hasn't approved it. This plan's acceptance should say whether it's approved.
- **Alternatives**: A draft with Save and Cancel (more state, and unlike the plates screen); typed percentages (the keyboard is slower than a picker, and typed values need more validation).

## R11: Tests and fixtures

- **Decision**:
  - **Rust:** `rook-core` table tests for targets, rounding, defaults, scheme validation, matching, and redo. `rook-db` tests for persistence, the version bump, archives 5–10, and restoring onto a replacement device.
  - **Swift:** a transport test in `EngineTests.swift` through the real bindings.
  - **UI:** one test, `testWarmUpsAreAddedFromTheExerciseMenu`, on a new Debug-only fixture `warmup-workout`: an active workout started from a routine "Squat day", with a barbell back squat of three 140 kg × 5 sets and none completed, so finishing and starting again exercises D2 by hand. It covers the menu label, the rows added, Redo, and a scheme change followed by Restore default.
  - **Accessibility:** the local audit covers the workout with generated rows and the scheme editor at both text sizes.
- **Rationale**: Rust tests carry the rules and edge cases cheaply. One UI test of about 20 s respects the Apple CI budget (#126, #130; the last run took 32 min) and avoids relaunching.
- **Alternatives**: UI tests for alignment across workouts (slow; the rule is in Rust and covered there).
