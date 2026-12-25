# Quickstart: validate routine organization

Validation guide for [spec 007](spec.md). The design is in [plan.md](plan.md), and the record shapes are in [data-model.md](data-model.md) and [contracts/](contracts/).

## Prerequisites

- The toolchain in [docs/ci.md](../../docs/ci.md).
- The dedicated simulator, so other projects' UI tests don't interrupt the run: `SIMULATOR_UDID=<udid>`.
- The Xcode project regenerated as `scripts/build-apple.sh` does it: `ROOK_BUNDLE_ID=com.kafkade.rook xcodegen generate`.

## Automated checks

```sh
bash scripts/check-rust.sh                           # rules, migration, archive, FFI
SIMULATOR_UDID=<udid> bash scripts/check-apple.sh    # bindings, drag mapping, every UI test
bash scripts/check-accessibility.sh                  # Routines with folders, and Organize
bash scripts/check-repository.sh                     # policy, required test identities, Markdown
```

Expected: everything passes without skips, and the new native tests are in `REQUIRED_NATIVE_TESTS`.

## Manual walk-through (simulator, `ROOK_FIXTURE=routine-folders`)

The fixture has "Strength block" (Upper A, Lower A, Upper B, Lower B), "Travel" (Hotel gym, Bands only), an empty "Deload", and Full body and Mobility in no folder.

1. Routines shows the three folders in order, then No folder. Collapse Travel, relaunch, and confirm it's still collapsed.
2. Open Organize. Drag Mobility into the empty Deload. Drag Lower B above Upper A. Drag the Travel heading above Strength block; its routines come along. Drag the No folder heading; nothing moves.
3. Without dragging, use the ••• menus to move Upper B up, move Hotel gym to No folder, and move Deload up.
4. Create a folder named "travel". It's refused because the name exists, and the typed text stays.
5. Tap Done. The list matches Organize. Relaunch and confirm.
6. Duplicate Upper A. "Upper A copy" appears directly below it. Edit the copy's first exercise and confirm Upper A is unchanged. Duplicate Upper A again for "Upper A copy 2".
7. Rename Upper A. It keeps its place.
8. Start a workout from a routine in Strength block. In Organize, delete Strength block and choose Cancel, then delete it again and choose Delete routines. The folder and its routines are gone, and the active workout and History are unchanged.
9. Delete Travel and choose Keep routines. They move to the end of No folder.
10. Export a backup, change the arrangement, and restore. The exported arrangement returns, including empty folders.
11. Repeat steps 1–3 in dark mode at accessibility XXXL, and with VoiceOver: headings read as expanded or collapsed, and each move is announced.

## Update from the current version

Install a build of `main` before this change, create routines named "b", "A", and "C", then install the new build over it. They appear as A, b, C under "Your routines", with no folder headings.

Record the results in the plan's Verification table, and mark anything not run as blocked.
