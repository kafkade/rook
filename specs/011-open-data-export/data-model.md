# Data model: Open data export

No stored data changes: no schema, store, or archive version change (spec, "Data,
security, and recovery"). The export reads the current archive. This lists what the
export reads, the new in-memory types, and the validation rules.

## Read, unchanged

| Entity | Fields used | Notes |
| --- | --- | --- |
| `Archive` (version 11) | all | The JSON export serializes it as is (R6). |
| `Workout` | `routine_name`, `started_ms`, `finished_ms`, `pauses`, `note`, `exercises` | CSV uses finished workouts only; Duration is `active_ms` (excludes pauses). |
| `WorkoutExercise` | `name`, `note`, `measure`, `sets` | `name` is the name as performed. |
| `WorkoutSet` | `completed`, `kind`, `weight_kg`, `reps`, `seconds`, `distance_m`, `effort`, `note` | CSV uses completed sets only. `weight_kg` is negative for assisted bodyweight. |
| `Settings.unit` | `Kg` or `Lb` | Preselects the CSV unit on the export screen (D2). |

## New types (in memory only)

### `CsvUnit`

The CSV's units, chosen on the export screen (D2 = C).

| Value | Weight | Distance | File name part |
| --- | --- | --- | --- |
| `Kilograms` | kg | km | `kg` |
| `Pounds` | lb | mi | `lb` |

### `ZoneSpan`

One span of the device's time zone (R5).

| Field | Type | Rule |
| --- | --- | --- |
| `from_ms` | i64, UTC milliseconds | Spans are sorted by `from_ms`, strictly increasing. |
| `offset_seconds` | i32 | Between −14 h and +14 h. |

Validation: at least one span and at most 1,000; otherwise the export is refused with
an `Operation` error. A workout before the first span uses the first span's offset.

### `CsvRow`

One completed set, already formatted as the 12 text fields in header order (R1). Built in
Rust; never crosses the FFI boundary.

## Rules

- **Inclusion**: CSV rows come from workouts with `finished_ms` set, sets with
  `completed = true`, in start order, then exercise order, then set order. No such set →
  the CSV export returns `NothingToExport` (FR-014). The JSON export always succeeds for a
  valid library.
- **Set Order**: per exercise, working sets count `1..N`; warm-up `W`, drop `D`, failure
  `F` (R2).
- **Measures**: WeightReps → Weight, Reps. BodyweightReps → signed load in Weight (`0.0`
  when none), Reps. Reps → Reps. Duration → Seconds. Distance → Distance.
  DistanceDuration → Distance, Seconds, and Weight when a load is recorded. Unused number
  columns are `0`, as in Strong's exports.
- **Notes**: R3. **RPE**: R1, R3.
- **Escaping**: R4, then RFC 4180 quoting (R1).
- **Size**: the JSON export keeps the backup's 64 MiB limit; the CSV is bounded by the
  archive's own limits (sets per exercise, exercises per workout).
