# Data model: Import Strong CSV

Phase 1 for [plan.md](plan.md). Persisted changes are archive version 12 and database
migration step 2 (research R9). Everything else exists only during a preview or commit.

## Persisted

### Import batch (new; archive `imports`, table `imports`)

| Field | Type | Rules |
| --- | --- | --- |
| `id` | UUID | unique, not nil |
| `source` | `"strong"` | the only value in this feature; `"hevy"` follows in #34 |
| `imported_ms` | time | when the import was committed |
| `workouts` | array of `{key, digest}` | every workout the batch imported, as it was in the file (R6); keys unique within the batch |

- Keys are unique across all batches of the same source (`Archive::validate`).
- A batch with no workouts isn't created: an import that would add nothing writes nothing.
- Left out of the archive when there are no batches. Not shown in the CSV export.

`key` is `YYYY-MM-DD HH:MM:SS` + U+001F + the normalized workout name. `digest` is the
lowercase hex SHA-256 of the workout's parsed rows in a fixed text form (one line per
set: exercise name, set order, kind, weight, unit, reps, distance, unit, seconds, RPE,
note; plus the workout note and duration), so it doesn't depend on the layout or
delimiter.

### Workout (changed)

| Field | Type | Rules | Left out when |
| --- | --- | --- | --- |
| `import_batch` | UUID | refers to a batch in `imports`; only on finished workouts | not imported |

A history edit keeps the mark (the edit copies the workout); `edited_ms` then tells D2's
confirmation the workout was edited.

### Exercise (changed; user exercises only)

| Field | Type | Rules | Left out when |
| --- | --- | --- | --- |
| `import_batch` | UUID | refers to a batch; set only on exercises an import created | created in rook, or kept by a removal |

### Database

Migration step 2 (`import_batches`): `CREATE TABLE imports (id TEXT PRIMARY KEY, body TEXT NOT NULL);`.
Existing rows are unchanged. `read_archive` reads batches; `replace_archive` (restore)
replaces them with the archive's.

### Archive version 12

Reading: versions 1–11 convert as today, with `imports` empty and no marks. Version 12 is
written by backups and the JSON export. `docs/archive-format.md` gains the fields and a
version-history row; its coverage test enforces it.

## In memory

### Parsed file

| Item | Content |
| --- | --- |
| Layout | no units, units in the header, or units on each row (R1) |
| Units | `Unstated` (needs the lifter's choice), `Stated { weight, distance }` from the header, or `PerRow` |
| Rows | line number, workout key fields, exercise name, set order, values, notes, RPE |
| Issues | line, kind (`Refused`, `Rejected`, `Repeat`, `Warning`), reason |

### Import choices (from the lifter)

| Field | Content |
| --- | --- |
| `unit` | `Kilograms` (kg, km) or `Pounds` (lb, mi); required when the file's units are `Unstated`, ignored otherwise |
| `targets` | per Strong name, matched ignoring case, spacing and punctuation: `Automatic`, `Existing(exercise id)`, or `Create` |

### Exercise match (one per distinct name)

name as first written; rows; the target and its measure; whether it's created; whether
its rows fit (below); for a created exercise, the inferred measure (R7).

### Fit of a row to a measure

| Measure | A row fits when |
| --- | --- |
| Weight × reps | reps > 0; no distance or time; weight not negative |
| Bodyweight reps | reps > 0; no distance or time (a weight is added load, a negative one assisted); a Strong name containing `(Assisted)` with a non-zero weight doesn't fit (research R7) |
| Reps | reps > 0; no weight, distance or time |
| Time (`duration`) | seconds > 0; no reps or distance; weight not negative (it is load) |
| Distance | distance > 0; no reps or time; weight not negative (it is load) |
| Distance and time | distance > 0 and seconds > 0, as rook's own sets need both; no reps or weight |

A new exercise's measure is the one most of its rows fit; a negative load makes it
bodyweight reps, and reps with no load anywhere prefer reps over weight × reps. Rows that
don't fit a new exercise's measure are rejected and listed; a name whose rows don't fit an
existing exercise holds back the import until the lifter chooses another.

A row with nothing recorded (all values 0 or empty) is skipped and counted, whatever the
measure.

### Workout status in a preview

| Status | Meaning | Imported |
| --- | --- | --- |
| New | key in no batch of this source | yes |
| Already imported | key found, digest equal | no |
| Changed since import | key found, digest differs (D3 = A) | no; listed |
| Rejected | over a limit, or no set left | no; listed |

### Import preview (returned to Swift)

layout and units; counts of new workouts and sets, already imported, changed, rejected,
skipped rows (Rest Timer, empty); date range of new workouts; matches; changed
workouts (date and name); issues (first 500, plus the total); unknown columns; and the
fingerprint (R10).

### Batch removal preview

workouts to delete; of them, edited; exercises to delete; exercises kept because a
routine, a workout outside the import, or a setting (remembered rest, bar choice) uses
them (D2 = A). Kept exercises lose the import's mark.

### Snapshot

`Snapshot.imports` lists every import, newest first (source, date, workouts added,
exercises still marked), so Settings shows **Imported history** only when one exists.

## State transitions

```text
file chosen ─▶ preview (no write) ─▶ change unit or a match ─▶ preview again
                    │                                              │
                    └─────────── Import (fingerprint) ◀────────────┘
                                   │ same fingerprint: one transaction
                                   ▼
                     batch + exercises + workouts stored
                                   │ Remove (confirmed)
                                   ▼
             batch, its workouts, and unused created exercises deleted
```

Cancelling at any point before Import writes nothing. A fingerprint mismatch at Import
returns `Conflict` and the screen previews again.
