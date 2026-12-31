# Contract: import screens

Native SwiftUI `Form`s in the app's existing style, under **Settings › Your data**.
Layout and wording below are the plan's proposal; before the screens are built, a
rendered mockup of the preview screen goes to the maintainer (tasks), and any change is
recorded here.

## Your data

Two rows join the section, after **Export unencrypted copy**:

| Row | Identifier | Shown |
| --- | --- | --- |
| **Import from Strong** | `import-strong` | always |
| **Imported history** | `import-batches` | when at least one batch exists |

## Import from Strong

1. An explanation: "Import the CSV file Strong exports (Profile › Settings › Export
   Workouts). rook shows what it found before saving anything, and you can remove an
   import later." and a **Choose file** button (`import-choose`).
2. The system file picker. A file over 32 MiB is refused before it's read.
3. A progress row ("Reading file…") within 0.5 s (FR-019), then the preview, or an alert
   with the refusal reason.

## Preview (`import-preview`)

| Section | Content |
| --- | --- |
| Summary | "*N* workouts, *M* sets" to add; date range; "*K* already imported" and "*C* changed since import, not updated" when non-zero, each opening a list |
| Units | When the file has none: a picker (`import-unit`) with **Kilograms and km** / **Pounds and miles**, preselecting the display unit, footer "Strong's file doesn't say which units it uses." Otherwise a row: "From the file: kilograms and metres" or "From the file: stated on each set" |
| Exercises | One row per distinct name: the Strong name, the rows count, and what it becomes ("Barbell bench press", or "New exercise"). Rows that don't fit show a warning label "Values don't fit this exercise". Tapping opens the existing exercise picker plus a **Create new exercise** choice; choosing re-runs the preview |
| Problems | When any: the first issues as "Line 214: reason", "and *n* more"; unknown columns named once |
| Import | Button "Import *N* workouts" (`import-confirm`), disabled when *N* is 0 or a name doesn't fit; footer "Imported workouts appear in History. You can remove this import from Imported history." |

Cancel (toolbar) leaves the preview without writing; while a preview is open it replaces
Back. The Problems section shows the first five, with **All problems** for the rest. After a successful import: an alert "Imported
*N* workouts and *M* sets." and the screen closes to Your data. A `Conflict` re-runs the
preview and says the library changed.

## Imported history (`import-batches`)

Rows newest first: "Strong · 31 Dec 2026", "*N* workouts, *E* new exercises". The row's
"…" menu (`import-remove-<n>`, labelled Actions) offers **Remove Import**, which shows a
confirmation dialog (`import-remove-confirm`):
"Remove this import? *N* workouts will be deleted (*e* edited since import).
*x* exercises it created will be deleted; *k* you've used since are kept." with a
destructive **Remove Import** and **Cancel**.

## Accessibility

Every row is a native control or a combined element with a full label (for example
"Bench Press (Barbell), 42 sets, matched to Barbell bench press"); problems are a list,
read in order; nothing relies on colour alone. Dynamic Type at every size; the existing
accessibility audit target gets the preview and Imported history screens.
