# Synthetic Strong CSV fixtures

Test input for spec 012 (Strong CSV import). Every workout, name, value and note here is
invented; none comes from a real person's data. Layouts follow
`specs/012-strong-csv-import/research.md` R1:

| File | Layout |
| --- | --- |
| `no-unit.csv` | comma, no units, `1h 5m` durations, W/D/F, a Rest Timer row, RPE, quoted notes with a comma, quotes and a line break |
| `newer.csv` | `no-unit.csv` with one set changed in "Synthetic Run" and two new workouts |
| `metric.csv` | semicolon, every value quoted, CRLF, `Workout #`, `Duration (sec)`, `Weight (kg)`, `Distance (meters)`, decimal commas |
| `per-row.csv` | `Weight Unit` and `Distance Unit` per row, `Workout Duration` |
| `bad-rows.csv` | one of each row problem in research R2–R3; comments in the test name each line |
| `shared-with-hevy.csv` | two sessions also in `../hevy/shared-with-strong.csv`, with seconds, and one only here (spec 014, research R7) |
| `names.txt` | Strong exercise names seen in public sources, each with its source (research R7) |
