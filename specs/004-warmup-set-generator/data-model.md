# Data model: Warm-up set generator

Changes to persisted and in-memory records for [plan.md](plan.md). Rules are in `crates/rook-core/src/warmups.rs` unless noted. See [research.md](research.md) for why.

## WarmupScheme (persisted in `Settings.warmups`)

| Field | Type | Rules |
| --- | --- | --- |
| `steps` | `Vec<WarmupStep>` | 1–8 steps; empty-bar steps only before percentage steps; percentages rise strictly from step to step |

Default (`WarmupScheme::default()`, FR-012): `[{reps: 10}, {percent: 40, reps: 5}, {percent: 60, reps: 3}, {percent: 80, reps: 2}]`. Omitted from JSON while it equals the default; absent reads as the default (older stores and archives).

### WarmupStep

| Field | Type | Rules |
| --- | --- | --- |
| `percent` | `Option<u8>` | `None` = empty bar; otherwise 5–95, a multiple of 5 |
| `reps` | `u32` | 1–20 |

Validation messages name the rule (for example "Warm-up percentages must rise from step to step."); they never include workout data.

## WorkoutSet (changed)

| Field | Type | Rules |
| --- | --- | --- |
| `generated` | `bool`, default `false` | Serialized only when true. `true` only when `kind` is warm-up. |

State transitions for `generated`:

| Event | Result |
| --- | --- |
| `add_warmups` creates the set | `true` |
| Kind changed (live `set_set_kind`, history `HistoryEdit::set_kind`) | `false`; the set is ordinary from then on (FR-009) |
| Weight, reps, effort, note, timing edited; completed or uncompleted; moved | Unchanged |
| Add set (live or history) | New sets are always `false` |
| `add_warmups` again on the same row | Incomplete generated sets are removed; completed ones stay `true` |

## Set matching (behavior, no new field)

The matching position of a set is its index among its row's non-generated sets. Used by `PreviousSessions::set` and its "performed" check, `Workout::from_routine` (kinds and prefill), `Workout::add_exercise` (set count and kinds), `rook-ffi` Previous values (generated sets have none), and `Routine::from_workout` (set count). Hand-marked warm-ups are matched as today (R6).

## WarmupTarget (computed, not stored)

| Field | Type | Meaning |
| --- | --- | --- |
| `value` | `f64` | The heaviest non-warm-up set's load in its entered unit (R3) |
| `unit` | `WeightUnit` | That set's entered unit, else the settings unit |

## Generated warm-up (computed, then stored as WorkoutSet)

Each step yields at most one set: `kind = Warmup`, `generated = true`, `completed = false`, `reps` from the step, `weight_kg = unit.to_kg(load)`, `weight_unit = Some(unit)`, no effort or note. Loads follow R4 and are ascending.

## Versions

| Record | Before | After |
| --- | --- | --- |
| Store schema (`SCHEMA_VERSION`) | 10 | 11 (bump only; no table or row rewrite) |
| Archive (`ARCHIVE_VERSION`) | 9 | 10 ([contract](contracts/archive-v10.md)) |
