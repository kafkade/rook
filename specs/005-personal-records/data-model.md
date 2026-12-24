# Data model: Estimated 1RM and personal records

Nothing new is persisted (FR-001): there is no schema or archive change. Everything below is computed in memory by `crates/rook-core/src/records.rs` from the archive's workouts each time a snapshot is built ([research](research.md) R1). Canonical units are kilograms, metres, and seconds.

## Series

| Field | Type | Meaning |
| --- | --- | --- |
| `exercise_id` | `String` | The exercise, as stored (merges rewrite references) |
| `measure` | `MeasureType` | The row's performed measure; never mixed (FR-006) |

## RecordKind (enum)

| Variant | Measures | Set value compared |
| --- | --- | --- |
| `HeaviestWeight` | weight × reps | `weight_kg`, when > 0 |
| `EstimatedOneRepMax` | weight × reps | Epley, 1–12 reps, weight > 0 (R4) |
| `BestSetVolume` | weight × reps | `weight_kg × reps`, when > 0 |
| `MostRepsAtWeight` | weight × reps | (`weight_kg` > 0, `reps`) dominance (R3) |
| `BestSessionVolume` | weight × reps | sum per workout; list only, never a marker |
| `MostReps` | bodyweight reps, reps only | `reps` |
| `HeaviestAddedLoad` | bodyweight reps | `weight_kg`, when > 0 |
| `LongestTime` | duration | `seconds` |
| `LongestDistance` | distance, distance × duration | `distance_m` |

## RecordBook (per snapshot)

| Field | Type | Meaning |
| --- | --- | --- |
| `markers` | map set ID → `Vec<RecordKind>` | Record types each set set when performed (D3 baseline excluded; R5). `MostRepsAtWeight` is omitted when `HeaviestWeight` is present (R3). |
| `series` | `Vec<SeriesRecords>` | Current bests per series that has at least one counted set |

## SeriesRecords

| Field | Type | Meaning |
| --- | --- | --- |
| `exercise_id`, `measure` | as Series | |
| `records` | `Vec<RecordEntry>` | One entry per record type with a value, in the RecordKind order above, without `MostRepsAtWeight` |
| `reps_at_weight` | `Vec<RecordEntry>` | The rep-record frontier, heaviest weight first (R3) |

## RecordEntry

| Field | Type | Meaning |
| --- | --- | --- |
| `kind` | `RecordKind` | |
| `value` | `f64` | Canonical value (kg, reps, seconds, or metres; e1RM in kg) |
| `workout_id` | `String` | Workout holding it (earliest to reach it; R6) |
| `started_ms` | `i64` | That workout's start, for the date |
| `set_id` | `Option<String>` | Holding set; `None` for best session volume |
| `weight_kg`, `reps`, `weight_unit` | as the set | For "145 × 5" and the entered unit (R7); `None` for session volume |
| `distance_unit` | `Option<DistanceUnit>` | For distance display |

Invariants (tested):

- Only sets with `counts_as_work()` and the series' measure contribute (FR-002).
- Each `value` is strictly greater than every earlier contributing value of its kind (FR-007).
- Recomputing after any archive change equals recomputing from scratch (FR-012, SC-003).
