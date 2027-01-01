# Strong-compatible CSV export

**Settings › Your data › Export unencrypted copy › Strong CSV** writes every completed set
of every finished workout as one CSV row, in the layout the Strong app exports and other
apps import ([spec 011](../specs/011-open-data-export/spec.md)). The file isn't
encrypted; rook warns before writing it. For everything rook holds, use the
[JSON archive](archive-format.md) instead: this file leaves some things out.

## File

- UTF-8 without a byte-order mark, comma-separated, one row per line (`\n`).
- Values with a comma, a double quote or a line break are double-quoted, with quotes
  inside doubled (RFC 4180).
- The first line is exactly:

  ```text
  Date,Workout Name,Duration,Exercise Name,Set Order,Weight,Reps,Distance,Seconds,Notes,Workout Notes,RPE
  ```

- Rows run in workout start order, then exercise order, then set order.
- Numbers always use `.` for decimals and no thousands separators, whatever the phone's
  language or region, so the same data always gives the same file.
- Names are `rook-strong-kg-YYYY-MM-DD.csv` or `rook-strong-lb-YYYY-MM-DD.csv`.

## Units

The CSV has no unit column. You choose the units on the export screen, starting from
your weight unit:

| Choice | Weight | Distance |
| --- | --- | --- |
| Kilograms and km | kg | km |
| Pounds and miles | lb | mi |

Every value is converted from what rook stored and rounded to two decimals, exactly as
the history screens show it. Hevy imports Strong files only in kilograms.

## Columns

| Column | Content |
| --- | --- |
| `Date` | When the workout started, `YYYY-MM-DD HH:MM:SS`, 24-hour, in the phone's time zone |
| `Workout Name` | The workout's title |
| `Duration` | Active time, without pauses, to the nearest minute: `45m`, `1h 5m`, `2h` (at least `1m`) |
| `Exercise Name` | The exercise's name as performed |
| `Set Order` | Working sets `1`, `2`, `3`… within each exercise; warm-ups `W`, drop sets `D`, failure sets `F` |
| `Weight` | The load, at least one decimal (`40.0`, `102.06`); negative for assisted bodyweight; `0` when the measure has no load |
| `Reps` | Repetitions; `0` when the measure has none |
| `Distance` | Distance in km or miles, at least one decimal; `0` when the measure has none |
| `Seconds` | Time in seconds; `0` when the measure has none |
| `Notes` | The set's note; on the exercise's first row, the exercise note first, joined as `exercise note \| set note` |
| `Workout Notes` | The workout note, repeated on each of its rows |
| `RPE` | RPE as recorded (`8`, `8.5`); empty when there is none or effort was recorded as RIR |

## How each measure fills the columns

| Measure | Weight | Reps | Distance | Seconds |
| --- | --- | --- | --- | --- |
| Weight × reps | load | reps | `0` | `0` |
| Bodyweight reps | added (+) or assisted (−) load, `0.0` when none | reps | `0` | `0` |
| Reps | `0` | reps | `0` | `0` |
| Time | load, `0.0` when none | `0` | `0` | time |
| Distance | load, `0.0` when none | `0` | distance | `0` |
| Distance and time | `0` | `0` | distance | time |

## Left out

Strong's layout has no place for these; the [JSON archive](archive-format.md) keeps
them:

- workouts in progress, and sets not marked complete;
- effort recorded as RIR (it isn't converted to RPE: the two scales aren't equivalent);
- the unit each value was entered in;
- whether a warm-up was generated, rest times, pauses (they only shorten `Duration`), and
  when a workout was edited;
- routines, folders, exercise details and settings.

## Spreadsheet safety

A text value that starts with `=`, `+`, `-`, `@`, a tab or a carriage return gets a
leading `'`, so a spreadsheet shows it instead of running it as a formula. This applies to
`Workout Name`, `Exercise Name`, `Notes` and `Workout Notes` only; numbers, such as an
assisted `-20.0`, are never changed.

## For importers

- rook imports this file, and Strong's own exports: see [Importing workouts from Strong or Hevy](csv-import.md).
- Strong itself doesn't import CSV files; Hevy and other trackers read this layout.
- Strong 6 marks warm-up, drop and failure sets with `W`, `D` and `F`, as here. Some
  Strong versions write the unit into the header (`Weight (kg)`); rook keeps the bare
  `Weight` header and puts the unit in the file name.
- Strong 6 also writes `Rest Timer` rows; rook doesn't, since they aren't sets.
