# Data model: Import Hevy CSV

Phase 1 for [plan.md](plan.md). Spec 012's data model holds unchanged
([data-model.md](../012-strong-csv-import/data-model.md)) except where this file says so. The
persisted change is one new source value and archive version 13, plus migration step 3 if plan
decision P1 = A (research R9).

## Persisted

### Import batch (changed)

| Field | Type | Rules |
| --- | --- | --- |
| `source` | `"strong"` or `"hevy"` | new value `"hevy"` |

- Keys stay unique across the batches of one source (`Archive::validate`); the same key may
  appear in a Strong batch and a Hevy batch, since D2's cross-source match (research R7)
  compares by minute and name, not by key.
- A Hevy `key` is the start time normalized to `YYYY-MM-DD HH:MM` (with `:SS` only when the
  file has seconds) + U+001F + the normalized title (research R3, R6). A Hevy `digest` adds the
  exercise notes to spec 012's text form; a Strong digest is unchanged.

### Workout, exercise (unchanged)

`import_batch` marks exactly as spec 012. A Hevy exercise note is stored in the workout
exercise's existing `note` (up to 1,000 characters); no field is added.

### Database

No table change: batches are JSON bodies in `imports` (step 2). If plan decision P1 = A,
migration step 3 (`import_sources`) runs `SELECT 1;`, which changes nothing but marks the
library so builds that know only steps 1–2 refuse it as `NewerBuild` instead of failing to
read a `hevy` batch. Step 3 runs on every open like the others, on libraries with or without
imports.

### Archive version 13

Reading: versions 1–12 convert as today (version 12 reads unchanged, its batches all
`"strong"`). Version 13 is written by backups and the JSON export. `docs/archive-format.md`
gains the value and a version-history row; its coverage test enforces it. An older rook
refuses a version 13 backup with "This backup was created by a newer rook version."

## In memory

### Parsed file (changed)

| Item | Content |
| --- | --- |
| Source | `Strong` or `Hevy`, from the header (research R8) |
| Layout | Strong's three layouts (spec 012), or "Hevy" |
| Units | Hevy: always `Stated { weight, distance }` from the headers (research R2) |
| Rows | spec 012's row, plus the exercise note and the superset ID (Hevy only); Hevy's duration is `end_time − start_time` (research R4) |

### Import choices (unchanged)

`unit` is ignored for a Hevy file (its units are stated). `targets` as spec 012.

### Workout status in a preview (changed)

| Status | Meaning | Preview |
| --- | --- | --- |
| New | no key of this source matches, and no workout of the other source matches by minute and name | counted and built |
| Already imported | a batch of this source has the key with the same digest | counted, skipped |
| Changed since import | a batch of this source has the key with another digest | listed, skipped (spec 012, D3) |
| Imported from the other app (new) | a batch of the other source has a workout with the same start minute and name (research R7) | counted and listed with the other source's name, skipped |
| Rejected | over a limit or outside 1970…now, or no sets left | listed with the reason |

### Import preview (changed)

Spec 012's preview plus:

| Field | Content |
| --- | --- |
| `source` | `Strong` or `Hevy`; the screen names the app from it |
| `other_source` | the workouts skipped because they were imported from the other app: count and `ImportedWorkoutRef` list (time as written, name) |

`layout_name` is "Hevy" for a Hevy file. A Hevy file's preview carries one warning, at the
first superset row, when the file has supersets (research R5).

## State transitions

Unchanged from spec 012: a file is previewed (writes nothing), then imported in one
transaction whose fingerprint must match, or cancelled; a batch is removed in one
transaction. Removing a batch of either source drops its keys, so a workout it held is no
longer "imported from the other app" for later imports.
