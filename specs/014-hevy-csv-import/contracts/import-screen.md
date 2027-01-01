# Contract: import screens

Changes to spec 012's [import screens](../../012-strong-csv-import/contracts/import-screen.md),
following D1 = A (the maintainer chose option A from rendered mockups, 2027-01-01). Everything
not listed here is unchanged.

## Your data

| Row | Identifier | Shown |
| --- | --- | --- |
| **Import workouts** (was **Import from Strong**) | `import-workouts` (was `import-strong`) | always |
| **Imported history** | `import-batches` | when at least one batch exists |

## Import workouts

Navigation title **Import workouts**. Before a file is chosen, one section:

1. "Import the CSV file Strong or Hevy exports. rook shows what it found before saving
   anything, and you can remove an import later."
2. Where to find the export, one line each: "**Strong:** Profile › Settings › Export
   Workouts" and "**Hevy:** Profile › Settings › Export & Import Data › Export Data ›
   Export Workouts".
3. **Choose file** (`import-choose`); footer "Your workouts are added to what's already in
   rook. Nothing is replaced."

## Preview (`import-preview`)

| Section | Change |
| --- | --- |
| Summary | First row **From** with the app's name (`import-source`: "Strong" or "Hevy"). "*O* already imported from Strong" (or Hevy) when `other_source` > 0, opening its list, beside "already imported" and "changed since import" |
| Units | A Hevy file always shows "From the file: …" with its weight and distance units (for example "pounds and kilometres"); the picker appears only for Strong's no-unit layout, as today |
| Exercises | Each row shows the file's name as today; the heading says "Exercises in this file" rather than naming Strong |
| Changed | "These workouts changed in *App* after you imported them. To take the newer versions, remove the earlier import and import again." with the preview's app |
| Problems | Hevy's supersets warning appears here as a problem with its line: "Supersets aren't kept: their exercises are imported one after another." |

## Imported history

Each row starts with its source: "Strong · 31 Dec 2026" or "Hevy · 1 Jan 2027". Removal is
unchanged.

## Accessibility

As spec 012. The **From** row reads "From Hevy". The export-location lines are one text
element each, read in order.

## Tests

- The existing UI and accessibility tests use `import-workouts`; their names and their
  `REQUIRED_NATIVE_TESTS` entries are unchanged.
- One new UI test, `testHevyImportPreviewsThenAddsWorkouts`, imports a synthetic Hevy file
  through `ROOK_TEST_IMPORT_FILE`, checks **From Hevy**, the stated units and no unit picker,
  imports, and finds the workouts in History and "Hevy ·" in Imported history. It joins
  `REQUIRED_NATIVE_TESTS` (`scripts/ci-policy.py`).
