# Synthetic Hevy CSV fixtures

Test input for spec 014 (Hevy CSV import). Every workout, name, value and note here is
invented; none comes from a real person's data. The layout follows
`specs/014-hevy-csv-import/research.md` R1–R5:

| File | Content |
| --- | --- |
| `kg-km.csv` | Hevy's 14 columns in order; every set type and one unknown (`cooldown`); RPE in half steps; a description and exercise notes with commas, quotes and a line break; quoted `3 Mar 2025, 07:30` times; an empty `end_time`; a superset written round by round and one written exercise by exercise; the same exercise twice in a row with `set_index` restarting at 0; a timed and a distance exercise; empty value cells; an untitled workout |
| `lbs-km.csv` | `weight_lbs` with `distance_km`, the columns in another order and in upper case |
| `newer.csv` | `kg-km.csv` with the distance changed in "Synthetic Run" and two new workouts |
| `bad-rows.csv` | one of each row problem in research R3–R5, one per line after a good row: an impossible date, a localized month, a workout over 24 hours, one in the future, one before 1970, a row with too few values, negative reps |
| `shared-with-strong.csv` | two sessions also in `../strong/shared-with-hevy.csv`, at the same minute and name, and one only here (research R7) |
| `names.txt` | Hevy's names for movements in rook's library, from Hevy's public exercise library, each with its source (research R10) |
