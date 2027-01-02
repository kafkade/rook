# Quickstart: validate Strong CSV import

How to show the feature works end to end. Commands are the repository's own (see
`docs/ci.md`); test names are placeholders until the tasks name them. Every file used is
synthetic.

## 1. Rust rules and formats

```sh
cargo test --locked -p rook-core import
cargo test --locked -p rook-db import
cargo test --locked -p rook-ffi import
bash scripts/check-rust.sh
```

Expect, with fixtures under `crates/rook-core/tests/fixtures/strong/` (synthetic):

- each layout recognized by its header ([research R1](research.md#r1-strongs-layouts));
  rook's own CSV export imports with every value (SC-007);
- every limit, quoting case, line ending, byte-order mark and bad row reported with its
  line (R2), and the preview writes nothing;
- dates across daylight-saving changes, including repeated and missing local times (R4);
- set markers, Rest Timer rows, RPE, notes over the limit, units per layout (R3);
- matching: user exercise first, then library aliases; created exercises' inferred
  measures; rows that don't fit (data model);
- re-importing the same file adds nothing; a newer file adds only new workouts; a
  changed workout is listed and skipped; a deleted imported workout doesn't come back
  (R6, SC-004);
- removal restores the prior archive apart from kept exercises (SC-005), including
  after a history edit and with an exercise used in a routine (D2);
- an interrupted import or removal leaves the archive as before (SC-003), using the
  store's existing commit-boundary hooks;
- archive version 12 round-trips; versions 1–11 restore with no imports; every new
  field is in `docs/archive-format.md`;
- fuzzed input never panics and stays within limits (SC-008).

Fuzzing, bounded (SC-008):

```sh
cargo test --locked -p rook-core import_fuzz -- --ignored
```

Size (SC-002), release build:

```sh
cargo test --locked --release -p rook-db import_scale -- --ignored --nocapture
```

Expect: for 1,000 workouts and 30,000 sets, preview under 5 s and import under 10 s.

## 2. Bindings and the app

```sh
export PATH="$PWD/target/ci-tools/bin:$PATH"
bash scripts/build-apple.sh simulator
SIMULATOR_UDID=<rook UI test simulator> NATIVE_TESTS=<the new import UI test> bash scripts/check-apple.sh
```

The UI test sets `ROOK_TEST_IMPORT_FILE` to a synthetic file. Expect: the preview shows
the counts and problems; History is unchanged until Import; after Import, History and
the exercise page show the workouts; Imported history lists the batch; Remove asks for
confirmation and History returns to its earlier state. The Release-binary scan in
`check-apple.sh` passes (no `ROOK_TEST` hook in Release).

## 3. By hand, on the simulator

1. Export a CSV from a fixture library (spec 011), then start from an empty library
   and import it with the system file picker: values match the original history.
2. Import a synthetic file of each layout; check the Units section asks only for the
   no-unit file.
3. Import the same file again: "already imported", Import disabled.
4. Remove the batch; History, progress and records return to before.
5. Time Settings → confirmed import of a file whose names all match: under two minutes
   (SC-001).
6. Import the long-history file: progress within half a second, the screen keeps
   responding (FR-019).
7. VoiceOver and the largest text size through the whole flow (FR-023).
8. Airplane mode for the whole flow (FR-001).

## 4. Documentation

Read `docs/archive-format.md` (version 12 and its history row) and the new import
section in `docs/csv-export.md` (or `docs/csv-import.md`) against a real import.

## 5. Interruption on a device

Force-quit during a long import, and during a removal: on relaunch, History is either
unchanged or fully updated (SC-003). Device check when one is available.

## 6. Against a real Strong export (if available)

Facts marked "(one source)" in [research.md](research.md) (metric column order, distance
unit values, decimal commas, `(Assisted)` loads) are checked against a small export
from the Strong app made with synthetic workouts, if the maintainer has Strong.
Otherwise they stay recorded as unverified in the plan's Verification table.
