# Archive format

rook's archive is one JSON document holding everything in a library. It is what an
encrypted backup contains, and what **Export unencrypted copy › JSON archive** writes
in plain text ([spec 011](../specs/011-open-data-export/spec.md)). This page describes
version 13, the current one, and how earlier versions differ. The Rust models in
`crates/rook-core/src/lib.rs` are the authority; a test fails if a field they write is
missing here.

The plain-text export is pretty-printed with two-space indents; the copy inside a backup
is compact. Both hold the same records.

## Conventions

- **Identifiers**: records you create have a lowercase, hyphenated UUID (`id`), never the
  nil UUID. Built-in exercises have IDs starting `rook:`, such as
  `rook:barbell-bench-press`; their names, equipment and muscles are in
  [`crates/rook-core/data/exercises.json`](../crates/rook-core/data/exercises.json), and
  those IDs never change.
- **Times** are UTC milliseconds since 1970-01-01 (`*_ms`).
- **Weights** are kilograms (`weight_kg`), whatever unit they were entered in; the
  entered unit is kept beside them. **Distances** are metres (`*_m`).
- **Optional fields** are left out when empty or at their default, listed below.
- **Unknown fields are refused**, and so is a newer version: rook never guesses at a
  field it doesn't know.

## Top level

| Field | Type | Meaning |
| --- | --- | --- |
| `version` | integer | Archive version, `13` |
| `settings` | object | [Settings](#settings) |
| `exercises` | array | Exercises you created ([Exercise](#exercise)); built-in ones aren't copied |
| `routines` | array | [Routine](#routine)s |
| `workouts` | array | Completed workouts and at most one in progress ([Workout](#workout)) |
| `layout` | object | Routine order and folders ([Layout](#layout)) |
| `imports` | array | [Import batch](#import-batch)es; left out when there are none |

## Settings

| Field | Type | Meaning | Left out when |
| --- | --- | --- | --- |
| `unit` | `"Kg"` or `"Lb"` | Display unit for weights | never |
| `rest_alerts` | boolean | Rest-finished notifications | never |
| `effort_scale` | `"rpe"` or `"rir"` | Which effort scale the set editor offers | off |
| `auto_start_rest` | boolean | Completing a set starts rest | `true` |
| `rest_live_activity` | boolean | Rest countdown on the Lock Screen | `true` |
| `lock_screen_detail` | boolean | Lock Screen names the exercise | `false` |
| `rest_defaults` | object | Rest in seconds remembered per exercise ID | empty |
| `plates` | object | [Plates and bars](#plates-and-bars) | default inventories |
| `warmups` | object | [Warm-up scheme](#warm-up-scheme) | default scheme |

`WeightUnit` keeps the spelling `"Kg"` and `"Lb"`; every other enumeration is
`snake_case`.

### Plates and bars

`plates` has `kg` and `lb` inventories, and `bar_choices`.

| Field | Type | Meaning |
| --- | --- | --- |
| `kg`, `lb` | object | An inventory in that unit |
| `plates` | array | Plates owned, heaviest first: `weight` (in the inventory's unit) and `count` (plates, not pairs) |
| `bars` | array | Bars: `id`, `name`, `weight` (in the inventory's unit) |
| `default_bar` | string | The `id` of the bar used when none is remembered |
| `bar_choices` | object | Per exercise ID, the bar remembered for `kg` and for `lb`; left out when empty |

### Warm-up scheme

`warmups` has `steps`, each with `reps` and `percent` of the working weight. A step
without `percent` is the empty bar.

## Exercise

| Field | Type | Meaning |
| --- | --- | --- |
| `id` | UUID | |
| `name` | string | 1–120 characters |
| `measure` | [measure](#enumerations) | What a set records |
| `equipment` | [equipment](#enumerations) or `null` | |
| `primary_muscles`, `secondary_muscles` | array of [muscles](#enumerations) | |
| `archived` | boolean | Hidden from pickers; history keeps it |
| `import_batch` | UUID | The [import](#import-batch) that created it; left out otherwise, or once a removal keeps it |

## Routine

| Field | Type | Meaning |
| --- | --- | --- |
| `id` | UUID | |
| `name` | string | 1–120 characters |
| `exercises` | array | Plans, in order |

Each plan:

| Field | Type | Meaning | Left out when |
| --- | --- | --- | --- |
| `id` | UUID | | never |
| `exercise_id` | exercise ID | A built-in or user exercise | never |
| `sets`, `reps` | integers | Targets | never |
| `weight_kg` | number | Target load | never |
| `rest_seconds` | integer | 0–3,600 | never |
| `measure` | [measure](#enumerations) | The measure the targets were written for | `weight_reps` |
| `target_seconds` | integer | Target time | absent |
| `target_distance_m` | number | Target distance in metres | absent |
| `distance_unit` | [distance unit](#enumerations) | Unit the distance was entered in | absent |

## Workout

| Field | Type | Meaning | Left out when |
| --- | --- | --- | --- |
| `id` | UUID | | never |
| `routine_id` | UUID | The routine it started from | started empty |
| `routine_name` | string | The workout's title | never |
| `started_ms` | time | | never |
| `finished_ms` | time or `null` | `null` while in progress | never |
| `rest_end_ms` | time or `null` | Current rest deadline (in progress only) | never |
| `rest_start_ms` | time | When the current rest started | absent |
| `rest_set_id` | UUID | The set that started rest | absent |
| `pauses` | array | Paused intervals: `start_ms`, and `end_ms` unless still paused | none |
| `exercises` | array | [Workout exercises](#workout-exercise), in order | never |
| `note` | string | Workout note, up to 2,000 characters | absent |
| `edited_ms` | time | When a history edit last changed it | never edited |
| `import_batch` | UUID | The [import](#import-batch) that added it; finished workouts only | not imported |

Active time is `finished_ms − started_ms` minus the paused intervals.

### Workout exercise

| Field | Type | Meaning | Left out when |
| --- | --- | --- | --- |
| `id` | UUID | | never |
| `template_id` | UUID | The routine plan it came from; a new ID for an exercise added during the workout | never |
| `exercise_id` | exercise ID | | never |
| `name` | string | The name as performed, kept when the exercise is renamed | never |
| `rest_seconds` | integer | | never |
| `sets` | array | [Sets](#set), in order | never |
| `note` | string | Up to 1,000 characters | absent |
| `measure` | [measure](#enumerations) | The measure as performed | `weight_reps` |

### Set

| Field | Type | Meaning | Left out when |
| --- | --- | --- | --- |
| `id` | UUID | | never |
| `weight_kg` | number | Load in kg; negative for assisted bodyweight | never |
| `reps` | integer | | never |
| `completed` | boolean | | never |
| `kind` | [set kind](#enumerations) | | `working` |
| `weight_unit` | `"Kg"` or `"Lb"` | Unit the load was entered in | absent |
| `seconds` | integer | Time | absent |
| `distance_m` | number | Distance in metres | absent |
| `distance_unit` | [distance unit](#enumerations) | Unit the distance was entered in | absent |
| `effort` | object | `scale` (`rpe` or `rir`) and `value`: RPE 1–10 in half steps, or RIR 0–10, for example `{"scale": "rpe", "value": 8.5}` | absent |
| `note` | string | Up to 500 characters | absent |
| `generated` | boolean | Added by the warm-up generator; only warm-ups | `false` |

## Layout

| Field | Type | Meaning |
| --- | --- | --- |
| `folders` | array | Folders in order: `id`, `name`, and `routines` (routine IDs in order) |
| `unfiled` | array | IDs of routines in no folder, shown after the folders |

Every routine appears exactly once across `folders` and `unfiled`.

## Import batch

One confirmed import ([spec 012](../specs/012-strong-csv-import/spec.md),
[spec 014](../specs/014-hevy-csv-import/spec.md),
[CSV import](csv-import.md)). Removing it removes the workouts it added and the exercises it
created that nothing else uses.

| Field | Type | Meaning |
| --- | --- | --- |
| `id` | UUID | |
| `source` | `"strong"` or `"hevy"` | The app the file came from |
| `imported_ms` | time | When the import was confirmed |
| `workouts` | array | Every workout the import added, as it was in the file, including ones deleted since: `key` and `digest` |

`key` is the workout's start as written in the file (`YYYY-MM-DD HH:MM:SS` for Strong;
`YYYY-MM-DD HH:MM` for Hevy, with `:SS` only when the file has seconds), the character
U+001F, and its name in lowercase with single spaces. `digest` is the lowercase hexadecimal
SHA-256 of the workout's rows, so a later import can tell whether it changed. A later import
of the same source skips every workout whose `key` is here; a later import from the other
app skips a workout whose start, to the minute, and name match one here.

## Enumerations

| Name | Values |
| --- | --- |
| measure | `weight_reps`, `bodyweight_reps`, `reps`, `duration`, `distance`, `distance_duration` |
| set kind | `warmup`, `working`, `drop`, `failure` |
| distance unit | `m`, `km`, `mi`, `yd` |
| effort scale | `rpe`, `rir` |
| equipment | `barbell`, `dumbbell`, `kettlebell`, `machine`, `cable`, `smith_machine`, `bodyweight`, `band`, `other` |
| muscle | `chest`, `upper_back`, `lats`, `lower_back`, `traps`, `front_delts`, `side_delts`, `rear_delts`, `biceps`, `triceps`, `forearms`, `abs`, `obliques`, `glutes`, `quads`, `hamstrings`, `adductors`, `abductors`, `calves`, `neck` |
| weight unit | `Kg`, `Lb` |

## Validation

rook refuses an archive, changing nothing, when any of these fail; the full list is in
`Archive::validate`:

- the version is 13 (older versions are converted first, below);
- identifiers are valid and unique, and every `exercise_id` resolves to a built-in or
  user exercise;
- names have 1–120 characters, and notes stay within their limits;
- weights are finite and not negative, except assisted bodyweight loads; rest is
  0–3,600 seconds; a workout has at most 50 exercises and an exercise at most 100 sets;
- a workout starts after 1970 and finishes no earlier than it started; a finished
  workout has a completed set and no rest; only a finished workout carries `edited_ms`;
- only warm-ups are `generated`; effort values are within their scale;
- at most one workout is in progress;
- the layout lists every routine exactly once;
- import batch IDs are unique, a `key` appears once across the batches of a source, each
  `digest` is 64 lowercase hexadecimal characters, and every `import_batch` names a batch;
  only finished workouts are imported.

## Version history

Restoring a backup reads every version below and converts it to version 13 in memory.

| Version | Change | Reading it today |
| --- | --- | --- |
| 1 | Routines embed each exercise's name in its plan; workouts hold weight × reps sets entered in the settings unit | `migrate_v1`: each plan and historical template becomes a user exercise whose ID is the template ID, so converting twice gives the same records; equal names aren't merged |
| 2 | Top-level `exercises`; plans reference `exercise_id`; workout exercises carry `exercise_id` and the performed `name` (#105) | Read as is |
| 3 | Plans and workouts may reference built-in `rook:` exercises (#114) | Read as is |
| 4 | Set `kind`, `effort` and notes on sets, exercises and workouts; `effort_scale` (#116) | Read as is |
| 5 | Measure types (`measure`, `seconds`, `distance_m`, `distance_unit`, targets) and entered units (`weight_unit`) (#117) | Versions 2–4: loads get the settings unit as their entered unit |
| 6 | Workouts without a routine (`routine_id` optional) (#124) | Read as is |
| 7 | `pauses`, `rest_start_ms`, `rest_set_id`, and the rest settings (#125) | Read as is |
| 8 | `edited_ms` (#129) | Read as is |
| 9 | `plates` settings (#136) | Read as is |
| 10 | `warmups` settings and `generated` sets (#139) | Read as is |
| 11 | `layout`: routine order and folders (#144) | Versions 2–10 get the starting layout: no folders, routines by lowercased name, then ID |
| 12 | `imports`, and `import_batch` on workouts and exercises (#33) | Versions 1–11 have no imports |
| 13 | `"hevy"` import source (#34) | Version 12 reads unchanged |

A backup from a newer version is refused with a message to update rook. When rook adopts
kafkade-core's shared backup file (ADR 0017), this JSON becomes one file inside it; its
format doesn't change.
