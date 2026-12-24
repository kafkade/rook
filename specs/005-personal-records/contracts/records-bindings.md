# Contract: record bindings (UniFFI)

Changes in `crates/rook-ffi/src/lib.rs`, called from Swift through RookKit. Nothing new is stored, and no command is added: records come with every snapshot ([research](../research.md) R1).

## Records

```text
enum RecordKind { heaviestWeight, estimatedOneRepMax, bestSetVolume, mostRepsAtWeight,
                  bestSessionVolume, mostReps, heaviestAddedLoad, longestTime, longestDistance }

record RecordEntry {
  kind: RecordKind, value: f64, workoutId: String, startedMs: i64,
  setId: String?, weightKg: f64?, reps: u32?, weightUnit: WeightUnit?, distanceUnit: DistanceUnit?
}

record SeriesRecords {
  exerciseId: String, measure: MeasureType,
  records: [RecordEntry], repsAtWeight: [RecordEntry]
}
```

Changed records:

- `WorkoutSet` gains `records: [RecordKind]`: the record types the set set when performed, for history and active workouts. It's empty for the baseline session, warm-ups, and incomplete sets. History editor drafts (`HistoryEdit`) always return it empty, because an edit isn't history until it's saved.
- `Snapshot` gains `records: [SeriesRecords]`, for every series with a counted set.

## Pure export

| Function | Returns |
| --- | --- |
| `estimated_one_rep_max(weight_kg: f64, reps: u32) -> f64?` | Epley for 1–12 reps and weight > 0, else nil (R4). For display and tests; record selection uses the same function in Rust. |

## Swift

- `Records.swift`:
  - `RecordLine`, under `SetRow`'s plate line and on History detail rows;
  - `RecordsSection` for Progress;
  - `RecordText` for type names, values in the entered unit, and the VoiceOver label.
- `ProgressViewPage` finds the selected series in `snapshot.records` by its `exerciseID|measure` ID.
