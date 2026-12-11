# Contract: history edit bindings (Rust ↔ Swift)

New UniFFI surface in `crates/rook-ffi`. Names are proposals; the shapes and behavior are the contract. All calls run through Swift's `RookRepository` actor, off the main thread.

## Engine methods

| Method | Returns | Behavior |
| --- | --- | --- |
| `begin_history_edit(workout_id)` | `HistoryEdit` | Reads the finished workout and the context (catalog, settings, earlier sessions). Fails with `Operation` if it doesn't exist or isn't finished. Writes nothing. |
| `save_history_edit(edit)` | `Snapshot` | One immediate transaction: stored row must exist, be finished, and equal the edit's base; the draft passes `Workout::validate`, catalog references resolve, and the finish is not in the future. Writes the draft with `edited_ms` = now. Fails with `Conflict` on a base mismatch or missing row, `Operation` on validation; nothing changes on failure. |
| `delete_workout(id)` | `Snapshot` | Unchanged: deletes a finished workout; fails if absent. |

## `HistoryEdit` object

In-memory only; holds no database handle. Each method validates and returns the updated draft as a `Workout` record (`previous` values are empty). A failed operation leaves the draft unchanged.

| Method | Change |
| --- | --- |
| `workout()` | Current draft |
| `update_set(set_id, patch)` | Values and entered unit for the row's measure (same `SetPatch` as logging) |
| `set_kind(set_id, kind)`, `set_effort(set_id, effort?)`, `set_note(set_id, note?)` | Set details |
| `set_exercise_note(row_id, note?)`, `set_workout_note(note?)` | Notes |
| `add_set(row_id)` | Completed set copying the row's last set |
| `remove_set(set_id)` | Removes it; removes the row when its last completed set goes |
| `add_exercise(exercise_id)` → row ID | Prefills from sessions started before this workout; archived exercises refused |
| `remove_exercise(row_id)`, `move_exercise(row_id, to)`, `move_set(set_id, to)` | Structure |
| `set_timing(started_ms, finished_ms, pauses)` | Replaces start, finish, and pauses; all closed |
| `is_changed()` | Whether the draft differs from the base (drives the discard confirmation) |

## Records

- `Workout` gains `edited_ms: Option<i64>`.

## Errors

- `RookError` gains `Conflict { message }` (from a new `DataError::Conflict`), so Swift can show "This workout changed or was removed since you started editing" and close the editor instead of keeping a draft that can't be saved.

## Swift repository additions

- `beginHistoryEdit(id:expectedEpoch:)`, `historyEdit(_:_:)` (applies one draft operation), and `saveHistoryEdit(_:expectedEpoch:) -> StoreUpdate`. Save checks the epoch like other mutations, so a restore makes an open editor's save fail as stale.
