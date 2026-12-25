# Contract: exercise history bindings (UniFFI)

Changes in `crates/rook-ffi/src/lib.rs`, called from Swift through RookKit. No command or export is added: histories come with every snapshot ([research](../research.md) R1). Field meanings are in the [data model](../data-model.md).

```text
enum ChartMetric { estimatedOneRepMax, heaviestWeight, bestSetVolume, sessionVolume, mostReps,
                   totalReps, heaviestAddedLoad, longestTime, longestDistance, timeOfLongestDistance }

record ChartValue { metric: ChartMetric, value: f64 }
record HistorySession { workoutId: String, startedMs: i64, values: [ChartValue] }
record ExerciseHistory {
  exerciseId: String, measure: MeasureType,
  metrics: [ChartMetric], sessions: [HistorySession]
}
```

Changed records:

- `Snapshot` gains `histories: [ExerciseHistory]`. The order isn't part of the contract; Swift sorts by the current name.
- `WorkoutSet` gains `counts: bool`, for history, active, and history-draft sets.

`Snapshot.records` and `estimated_one_rep_max` don't change.

## Guarantees

- Values are canonical and finite. A workout with no value for a metric omits it.
- Every `workoutId` is in `Snapshot.history` of the same snapshot.
- Building histories can't fail or panic on a validated archive, so no error case is added.

## Swift

- `ExerciseProgress.swift`: the exercise page, the chart, its spoken description, and the workouts list. `ChartText` holds metric names, formatting, and the summary.
- `HistoryProgress.swift`: Progress becomes the exercise list; `ProgressMetric` and its calculations are removed.
