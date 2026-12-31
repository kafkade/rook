# Contract: export screen and warning

The interface a lifter uses (spec stories 1 and 2). Native controls only; strings are
localization-ready; every control has an accessibility label.

## Entry

Settings › **Your data**, in this order:

1. Create encrypted backup (unchanged, stays first)
2. Restore encrypted backup (unchanged)
3. **Export unencrypted copy** (new) → the export screen

## Export screen

| Element | Content |
| --- | --- |
| Format | Inline picker under a **Format** header: **Strong CSV** ("Completed workouts, for other apps and spreadsheets") or **JSON archive** ("Everything rook holds, for keeping or for other tools") |
| Units (CSV only) | Inline picker under a **Units** header: **Kilograms and km** or **Pounds and miles**, preselected from the lifter's unit. Footer: "Hevy reads only kilograms." |
| Note | "This copy isn't encrypted. Your encrypted backup is the safer way to keep your data." |
| Button | **Export**, with the share icon; a "Preparing file…" progress row appears below it while the file is made |

## Warning (every time, before any file exists)

An alert:

- Title: **This file isn't encrypted**
- Message: "Anyone who has it can read the workouts in it. rook deletes its own copy after
  you save or share it."
- Buttons: **Export** and **Cancel**. Cancel writes nothing.

## After confirming

- The file is made off the main thread; the screen stays responsive and shows progress.
- The system share sheet opens with the file. When it closes, whether or not the file was
  saved or sent, rook deletes its temporary copy.
- File names: `rook-YYYY-MM-DD.json`; `rook-strong-kg-YYYY-MM-DD.csv` or
  `rook-strong-lb-YYYY-MM-DD.csv` (local date).
- Nothing to export (CSV): the alert "No completed workouts to export." instead of the
  share sheet.
- Failure (including a full disk): the existing issue alert with the error's message; any
  partly written file is removed; nothing else changes.

## Accessibility identifiers (for UI tests)

`export-data`, `export-format`, `export-unit`, `export-start`, `export-confirm`,
`export-cancel`.
