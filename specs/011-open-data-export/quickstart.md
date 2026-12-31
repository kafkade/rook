# Quickstart: validate open data export

How to show the feature works end to end. Commands are the repository's own (see
`docs/ci.md`); test names are placeholders until the tasks name them.

## 1. Rust rules and formats

```sh
cargo test --locked -p rook-core export
cargo test --locked -p rook-db export
cargo test --locked -p rook-ffi export
bash scripts/check-rust.sh
```

Expect: CSV header byte for byte; one row per completed set in order; W/D/F markers;
every measure type; notes joined (R3); RPE kept and RIR left out; formula prefixes on text
only; quoting of commas, quotes and line breaks; daylight-saving spans; nothing to export;
the JSON export equals the backup's archive; every archive key appears in
`docs/archive-format.md` (R9).

Size (SC-003), release build:

```sh
cargo test --locked --release -p rook-db export_scale -- --ignored --nocapture
```

Expect: 1,000 workouts and 30,000 sets export in under 5 s each.

## 2. Bindings and the app

```sh
export PATH="$PWD/target/ci-tools/bin:$PATH"
bash scripts/build-apple.sh simulator
SIMULATOR_UDID=<rook UI test simulator> NATIVE_TESTS=<the new export UI test> bash scripts/check-apple.sh
```

Expect: the warning appears before any file; Cancel leaves nothing in `tmp/Exports/`;
Export opens the share sheet; closing it removes the temporary copy.

## 3. By hand, on the simulator (synthetic data only)

1. Launch with a fixture that covers every measure type, set kind and both units.
2. Settings › Your data › Export unencrypted copy. Export the CSV in pounds and in
   kilograms, and the JSON archive; save each to Files.
3. Open each CSV in Numbers: every value in its column, nothing evaluated as a formula,
   weights match the history screens.
4. Change the simulator's language and region (for example German, Germany); export
   again. The files are identical apart from the date in the name (SC-006).
5. Time Settings → saved file for each format: under 30 s, at most four taps after the
   warning (SC-001).
6. Export the long-history fixture: progress appears within half a second and the
   screen keeps responding (FR-015); note the time.

## 4. Documentation

Read `docs/archive-format.md` and `docs/csv-export.md` against an exported JSON and CSV:
every field and column explained, version history 1–11 present.

## 5. Against a real Strong export (if available)

Facts marked "(one source)" in [research.md](research.md) (Set Order numbering past
W/D/F, LF line endings) are checked against a small export from the Strong app made with
synthetic workouts, if the maintainer has Strong. Otherwise they stay recorded as
unverified in the plan's Verification table.
