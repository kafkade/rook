# Contract: plate calculator bindings (Rust ↔ Swift)

New UniFFI surface in `crates/rook-ffi`. Names are proposals; the shapes and behavior are the contract. Types follow [data-model.md](../data-model.md).

## Stateless exports

Called directly from Swift, like `search_exercises` and `display_load` (R1). No storage access; no panics cross the boundary.

| Function | Returns | Behavior |
| --- | --- | --- |
| `plate_loading(target, unit, bar_weight, plates)` | `PlateLoading` | Exact calculation (R2, R3). Throws `Operation` for a non-finite, negative, or over-precision target, or an invalid inventory; never panics. |
| `offers_plate_calculator(measure, equipment?)` | `bool` | True only for weight × reps with barbell or Smith machine (D1, R7). |
| `default_plate_settings()` | `PlateSettings` | The R12 defaults, for display and tests. |

## Engine methods

Through `RookRepository`, epoch-checked like other mutations; each returns the new `Snapshot`.

| Method | Behavior |
| --- | --- |
| `replace_plate_inventory(unit, inventory)` | Validates the whole inventory (FR-011), prunes that unit's bar choices whose bar is gone, writes settings in one transaction. Fails with `Operation` and changes nothing on invalid input. |
| `choose_exercise_bar(exercise_id, unit, bar_id)` | Records the bar for the exercise and unit (D2); choosing the default clears the entry. Fails with `Operation` for an unknown exercise or bar. |

"Use this weight" uses the existing `update_set` with `SetPatch.load = .set(value, unit)` through the row's pending edit (R9); no new method.

## Records

- `Snapshot` gains `plates: PlateSettings` (always populated; defaults when the store has none).
- New records: `PlateSettings`, `PlateInventory`, `PlateCount`, `Bar`, `BarChoice` (exercise ID plus optional kg and lb bar IDs, as a list like `RestDefault`), `PlateLoading`, `LoadOption`, and the `PlateOutcome` and `UnreachableReason` enums.

## Swift additions

- `EngineCommand.replacePlateInventory(WeightUnit, PlateInventory)` and `.chooseExerciseBar(String, WeightUnit, String)`.
- A small `RookModel` cache of `PlateLoading` keyed by target, unit, bar, and inventory, so set rows don't recompute on every render.
