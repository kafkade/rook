# Importing a Strong CSV

**Settings › Your data › Import from Strong** reads the CSV file the Strong app exports
and adds its workouts to rook ([spec 012](../specs/012-strong-csv-import/spec.md)). rook
shows what it found before saving anything, never changes or replaces what's already in
rook, and keeps each import so you can remove it. The file is read on the phone, in
memory; rook keeps no copy of it and uses no network.

## Layouts

Strong has written three layouts. rook recognizes each by its first line (column names,
in any order, ignoring case), and accepts `,` or `;` between values:

| Layout | Recognized by | Units |
| --- | --- | --- |
| No units | `Weight`, `Distance`, `Duration` (`45m`, `1h 5m`) | You choose: kilograms and km, or pounds and miles |
| Units in the header | `Weight (kg)` or `Weight (lbs)`, `Distance (meters)`, `Duration (sec)`, often `Workout #`, semicolons and every value quoted | As the header says |
| Units on each row | `Weight Unit` (`kg`, `lbs`) and `Distance Unit` (`km`, `mi`, `m`, `yd`) columns, `Workout Duration` | As each row says |

The file must have `Date`, `Workout Name`, `Exercise Name` and `Set Order`; every other
column is optional. Columns rook doesn't read are listed on the preview and ignored. A
file rook exported ([CSV export](csv-export.md)) uses the first layout and imports with
every value it holds.

## What each row becomes

- Rows with the same `Date` and `Workout Name` are one finished workout, in file order,
  starting at that date in the phone's time zone (when a local time happens twice, the
  first; when clocks skip it, just after the change), and lasting its `Duration`, or one
  minute when there's none. Workouts longer than 24 hours, in the future, or before 1970
  aren't imported.
- Consecutive rows with the same exercise are one exercise in the workout, keeping the
  name as written in the file.
- `Set Order` gives the set's kind: `W` warm-up, `D` drop, `F` failure, a number or
  anything else a working set. `Rest Timer` rows aren't sets and are skipped, as are rows
  with no weight, reps, distance or time.
- `Weight`, `Reps`, `Distance` and `Seconds` fill the exercise's measure; `RPE` (1–10,
  rounded to half steps) becomes RPE effort; `Notes` the set's note; `Workout Notes` the
  workout's note. Notes and names longer than rook allows are shortened, and the preview
  says so.
- Every imported set is complete. Weights and distances keep the unit they were read in.

## Exercises

Each distinct name in the file is matched, ignoring case, spacing and punctuation, to an
exercise you created with that name first, then to a library exercise by its name or one
of its aliases. The library includes aliases in Strong's naming style, such as
`Bench Press (Barbell)` or `Lat Pulldown (Cable)`. A name that matches nothing becomes a
new exercise when you import, with a measure that fits its values (for example time only
becomes a timed exercise, a negative load assisted bodyweight).

On the preview you can tap any name to match it to another exercise or to create a new
one. A name whose values don't fit the chosen exercise (for example a distance matched to
a weight-and-reps exercise) holds back the import until you choose one that fits. Strong's
`(Assisted)` exercises aren't matched to bodyweight exercises: until a real export shows
how Strong records their loads, rook won't risk storing assistance as added weight.

## Problems

The preview lists every row rook can't read with its line number (as a text editor counts
lines) and a reason, such as an unreadable date or number, a row with more or fewer values
than the header, or a stray quote. Those rows are skipped; the rest of the file imports.
A whole file is refused when it's larger than 32 MB or 250,000 rows, isn't UTF-8 text,
has no Strong header, or has no sets.

## Importing again

Strong exports your whole history every time. rook remembers every workout each import
added, by its date and time as written in the file and its name, with a fingerprint of
its rows. Importing a newer export adds only workouts it hasn't imported before, even if
you deleted one in rook since or restored a backup. A workout you changed in Strong after
importing it isn't updated: the preview lists it as changed. To take the newer version,
remove the earlier import and import again.

## Removing an import

**Settings › Your data › Imported history** lists each import. Removing one deletes every
workout it added, including ones you edited since, and the exercises it created, except
those you've used since in a routine, another workout, or a setting, which stay as your
own. rook asks first and says how many workouts and exercises are affected. Importing and
removing each happen all at once: if rook is interrupted, your data is as it was.

## What isn't imported

Routines, folders, settings, body measurements, rest timers, and anything Strong's CSV
doesn't hold. Hevy's CSV is a separate import (#34).
