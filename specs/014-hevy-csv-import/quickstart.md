# Quickstart: validate Hevy CSV import

How to show the feature works end to end. Commands are the repository's own (see
`docs/ci.md`); test names are placeholders until the tasks name them. Every file used is
synthetic, under `crates/rook-core/tests/fixtures/hevy/`.

## 1. Rust rules and formats

```sh
cargo test --locked -p rook-core import
cargo test --locked -p rook-db import
cargo test --locked -p rook-ffi import
cargo test --locked -p rook-core import_fuzz -- --ignored
cargo test --locked --release -p rook-db import_scale -- --ignored --nocapture
bash scripts/check-rust.sh
```

Expect:

- Hevy's header recognized in any column order and case; a Strong file still recognized
  as Strong; neither gives the new refusal ([research R1, R8](research.md#r1-hevys-layout));
- each unit combination read as its header says, no unit asked, entered units kept (R2);
- `15 Jul 2026, 09:52` and the other accepted forms read; unreadable and localized dates
  rejected by line; a workout's length from its end time, one minute when the end is
  missing or early, over 24 hours rejected (R3, R4);
- set types, set-index restarts, supersets gathered by exercise with one warning, exercise
  notes, description, RPE and empty values (R5);
- the same Hevy file twice adds nothing; a newer file adds only new workouts; a changed
  workout is listed and skipped; Strong workouts already imported keep their digests (R6);
- a Strong file and a Hevy file sharing workouts, in both orders: the second skips them and
  lists them as imported from the other app; after removing the first batch, the second
  file adds them (R7, D2);
- archive 12 reads as 13; 13 round-trips with a Hevy batch; an archive of version 14 is
  refused (R9); with P1 = A, a library at step 3 is refused by a set that knows two steps;
- sourced Hevy names for library movements match at least 90% (SC-006, R10);
- the fuzz test finishes without a panic and every plan validates (SC-008); the scale test
  reports preview under 5 s and import under 10 s (SC-002).

## 2. Bindings and the app

```sh
SIMULATOR_UDID=<rook UI test simulator> NATIVE_TESTS=<new and changed tests> bash scripts/check-apple.sh
```

Expect the RookKit host test to preview and import a Hevy file through the renamed methods,
the Strong UI and accessibility tests to pass with `import-workouts`, and
`testHevyImportPreviewsThenAddsWorkouts` to pass ([import screens](contracts/import-screen.md)).

## 3. By hand, on the simulator

1. Settings › Your data shows **Import workouts**; its screen shows both apps' export steps.
2. Import the synthetic Hevy file: **From Hevy**, the file's units, no unit picker; the
   workouts appear in History with their exercise notes and set kinds.
3. Import the synthetic Strong file that shares two workouts: the preview lists them as
   already imported from Hevy, and they aren't added.
4. Imported history shows "Hevy ·" and "Strong ·"; remove the Hevy import; History returns
   to the Strong workouts only.
5. Time Settings → confirmed import of a Hevy file whose names all match: under two
   minutes (SC-001).
6. VoiceOver and the largest text size through the whole flow (FR-014); airplane mode
   throughout (FR-001).

## 4. Documentation

`docs/csv-import.md` describes Hevy's layout and the cross-app rule; `docs/archive-format.md`
has version 13; ADR 0006 carries the amendment note; `CHANGELOG.md` says a backup with a
Hevy import needs this build (FR-016).

## 5. Interruption on a device

As spec 012 quickstart 5, with a Hevy file.

## 6. Against a real Hevy export (if available)

Export workouts from Hevy, import into a test library, and check each **(one source)** or
**unverified** item in research: the header, the date form and whether times are local,
set-index numbering, how superset rows are ordered, the set types, and, with a Strong file
Hevy imported earlier, whether the copies are recognized as the same workouts (R7). Record
the results in the plan's Verification table; never commit the real file.
