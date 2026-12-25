# Data model: Per-exercise history and progress charts

Nothing is persisted: there is no schema or archive change. `crates/rook-core/src/progress.rs` computes everything below from the archive's workouts each time a snapshot is built ([research](research.md) R1). Canonical units are kilograms, metres, and seconds.

## ChartMetric (enum)

| Variant | Value for one workout, over its counted sets | Matching record |
| --- | --- | --- |
| `EstimatedOneRepMax` | highest Epley estimate, 1–12 reps, weight > 0 | `EstimatedOneRepMax` |
| `HeaviestWeight` | highest weight > 0 | `HeaviestWeight` |
| `BestSetVolume` | highest weight × reps > 0 | `BestSetVolume` |
| `SessionVolume` | sum of weight × reps where weight and reps > 0 | `BestSessionVolume` |
| `MostReps` | highest reps | `MostReps` |
| `TotalReps` | sum of reps | none |
| `HeaviestAddedLoad` | highest load > 0 (assisted never counts) | `HeaviestAddedLoad` |
| `LongestTime` | highest seconds | `LongestTime` |
| `LongestDistance` | highest metres | `LongestDistance` |
| `TimeOfLongestDistance` | seconds of the earliest set at the longest distance | none |

Metrics per measure and their order are in [research](research.md) R3.

## ExerciseHistory

| Field | Type | Meaning |
| --- | --- | --- |
| `exercise_id` | `String` | The exercise as stored; merges rewrite references |
| `measure` | `MeasureType` | The performed measure; never mixed |
| `metrics` | `Vec<ChartMetric>` | What this measure charts, in menu order |
| `sessions` | `Vec<HistorySession>` | One per finished workout with a counted set, oldest first |

## HistorySession

| Field | Type | Meaning |
| --- | --- | --- |
| `workout_id` | `String` | The finished workout |
| `started_ms` | `i64` | Its start, for the axis and order |
| `values` | `Vec<ChartValue>` | One per metric that has a value; a missing metric means none, never zero |

`ChartValue` is a `metric` and its canonical `value: f64`.

## WorkoutSet (changed)

Gains `counts: bool`: completed and not a warm-up ([research](research.md) R4).

## Invariants (tested)

- Only finished workouts and sets that count contribute (FR-002, FR-003).
- A series exists only when it has at least one session; a workout appears once per series, even with two rows of the exercise.
- Sessions are ordered by start, then workout ID.
- Without an active workout, the highest value of a metric with a matching record equals that record exactly (SC-002).
- Recomputing after any archive change equals computing from scratch (SC-003).
