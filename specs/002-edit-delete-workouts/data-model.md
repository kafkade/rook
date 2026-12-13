# Data model: Edit and delete completed workouts

Records are stored as JSON bodies in the encrypted store and in backups. Only the changes for this feature are listed; see `crates/rook-core/src/lib.rs` for the full records.

## Completed workout (`Workout`, finished)

| Field | Change | Rules |
| --- | --- | --- |
| `edited_ms` | **New**, optional, milliseconds | Set by Rust to the current time on each successful history save; never supplied by the caller. Allowed only when `finished_ms` is present. Omitted from JSON when absent, so never-edited workouts serialize as before. |
| `started_ms`, `finished_ms`, `pauses` | Editable through the draft | `started_ms > 0`; `finished_ms ≥ started_ms`; pauses ordered, closed, non-overlapping, inside start–finish (existing `validate_session`). On save, `finished_ms` must not be later than the current time. |
| `exercises` | Editable through the draft (D4 = B) | 1–50 exercises; each with 1–`MAX_SETS` sets; at least one completed set in the workout; referenced exercises exist in the catalog; added exercises are not archived. |
| `note` | Editable | Existing workout note limit. |
| `id`, `routine_id`, `routine_name` | Unchanged by editing | The routine link and title are kept, so editing never touches routines (FR-010). |
| `rest_end_ms`, `rest_start_ms`, `rest_set_id` | Stay empty | Finished workouts cannot be resting (existing rule). |

## Performed exercise (`WorkoutExercise`) in a draft

- Values, notes, and order are editable. `measure` is not (spec assumption).
- Added rows get new `id` and `template_id` values, the exercise's current name, and sets prefilled from the newest session started **before** the edited workout.
- Removing the last completed set of a row removes the row and any hidden incomplete sets in it.

## Set (`WorkoutSet`) in a draft

- Editable: values for the measure, entered unit, `kind`, `effort`, `note`.
- Added sets are `completed = true` and copy the values and kind of the row's last set, like live `add_set`.
- Hidden incomplete sets keep their stored values and position.

## History edit draft (in memory only)

| Part | Meaning |
| --- | --- |
| `base` | The completed workout exactly as stored when editing began. Used for the stale check on save (R2). |
| `draft` | The working copy that every edit operation changes and validates. |
| `context` | The catalog, settings, and sessions that started before the edited workout, captured at the start; used to add exercises. Save re-checks catalog references. |

Never persisted. Lost on termination or Cancel, leaving the stored workout unchanged.

## Store and format versions

| Version | From | To | Migration |
| --- | --- | --- | --- |
| Store schema (`PRAGMA user_version`) | 8 | 9 | `bump_schema`: records unchanged; marks stores that may hold `edited_ms`. Interruption before commit leaves schema 8. |
| Backup archive (`version`) | 7 | 8 | `parse_archive` reads 5–7 unchanged; 8 adds optional `edited_ms`; newer versions are refused. |

## State transitions

```text
finished workout ──begin edit──▶ draft ──edit ops──▶ draft
       ▲                           │
       │                           ├── cancel ───────────▶ (no change)
       │                           └── save ──▶ stored == base?
       │                                          ├─ yes ─▶ write draft + edited_ms (one transaction)
       └──────────────────────────────────────────┘
                                                  └─ no ──▶ Conflict, no change
finished workout ──delete (confirmed)──▶ removed
```
