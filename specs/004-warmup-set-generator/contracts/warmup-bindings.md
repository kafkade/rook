# Contract: warm-up bindings (UniFFI)

New and changed items in `crates/rook-ffi/src/lib.rs`, called from Swift through RookKit. All return `RookError` on failure and never panic across the boundary (N-05). Store calls run off the main thread through the repository actor, like every engine method.

## Records

```text
record WarmupStep   { percent: u8?, reps: u32 }          // percent nil = empty bar
record WarmupScheme { steps: [WarmupStep] }
record WarmupSource { weight: f64, unit: WeightUnit, kind: SetKind }   // a row's displayed load
record WarmupTarget { value: f64, unit: WeightUnit }
```

Changed records:

- `WorkoutSet` gains `generated: bool`.
- `WorkoutSet.previous` is the Previous value at the set's non-generated position, and `nil` for generated sets (R6).
- `Snapshot` gains `warmups: WarmupScheme`, the default when never changed.

## Engine methods (`RookEngine`)

| Method | Effect | Errors (`Operation` message) |
| --- | --- | --- |
| `add_warmups(workout_exercise_id: String) -> Snapshot` | R7: replaces the row's incomplete generated sets with new ones before its first non-warm-up set; one transaction | Not eligible; no working weight; nothing lighter than the target; over 100 sets; no active workout or row |
| `replace_warmup_scheme(scheme: WarmupScheme) -> Snapshot` | Validates and stores the scheme; one transaction | Any rule in [data-model.md](../data-model.md); the stored scheme is unchanged |

`set_set_kind` and `HistoryEdit.set_kind` keep their signatures and now clear `generated`.

## Pure exports

| Function | Returns |
| --- | --- |
| `warmup_target(sets: [WarmupSource]) -> WarmupTarget?` | The target R3 picks from these loads; nil when there is none. Swift passes the row's displayed values (drafts included), so the menu label matches the command (R8). |
| `default_warmup_scheme() -> WarmupScheme` | The default scheme, for Restore default and comparisons |

## Swift

- `EngineCommand` gains `.addWarmups(String)` and `.replaceWarmupScheme(WarmupScheme)`.
- `RookModel` gains `warmupTarget(for: WorkoutExercise) -> WarmupTarget?`, built from `fields(for:)`, and `changeWarmups(_:)`, which mirrors `changePlates`.
