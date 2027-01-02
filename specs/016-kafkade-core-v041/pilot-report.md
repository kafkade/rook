# Pilot report draft: rook on kafkade-core v0.4.1

A draft for the maintainer to post on kafkade/kafkade-core#25 (spec FR-011). Nothing here is posted by an agent.

## What rook adopted

- `kafkade-crypt`, `kafkade-store` and `kafkade-testkit` from the `v0.4.1` tag, and KafkadeKit `0.4.1`, the same
  commit (`352eab8`). KafkadeKit changed nothing rook uses; it moved so both halves come from one release.
- `kafkade_store::remove` with `FolderChoice::RemoveIfEmpty`, for every library rook removes: the one a restore
  replaced, a candidate a confirmed retry discards, and older obsolete ones. rook's existing `LibraryLease` (the
  exclusive lease it already took) now hands itself to the removal through one UniFFI method, `removeLibrary()`,
  which returns two booleans (library removed, folder removed) or an error naming the kind of name and the system's
  category, never a path.

## What rook removed

- Its own removal of an obsolete library: listing the folder, deleting the library's files and leftovers, removing
  the lease's file last and then the folder with `rmdir`, and its own sync of `stores/`. This ends the special case
  from the `v0.4.0` report (item 1), which is what kafkade-core spec 013 was written for.
- A Debug-only test scaffold that deleted a synthetic source library's database and key check by name, leaving its
  lease's file behind; it now uses the shared removal too.

## Observations

1. **Other files beside a library (rook spec 016, D1 = A).** rook used to keep a whole obsolete library, data
   included, if anything but the store's names was in its folder. It now follows the shared removal: the library's
   names go, any other name stays with the folder (row L44), and rook shows one warning. A folder named like a
   library file still stops the removal (row L45), and rook retries at the next launch. Worth a line in the
   conventions: an app that counts library folders must tell a kept folder (none of the store's names, something
   else) from an interrupted creation. rook does so only while a library is selected; with none selected, every
   folder still counts, so it never creates a library beside files it doesn't recognise.
2. **`Removed.lease_file` and `Removed.folder` in one answer.** rook needs only "is the folder gone". It treats
   `LeaseFile::Kept` as a kept folder, which can't happen in one process on iOS. A convenience such as
   `Removed::folder_gone()` would save each app the same two comparisons.
3. **Finishing after a stop, from the app's side.** kafkade-store's tests stop a removal at each step in a child
   process (L41). rook can't stop the Rust removal from Swift, so its tests build the states a stop leaves (each
   prefix of the removal order) and check that nothing opens and that removing again, or rook's next launch,
   finishes. A testkit helper that leaves a library "stopped after step N" would save every app that work.
4. **No other case.** The removal needed no key, changed no format and no other call, and every existing rook
   test passed once the four D1 cases' expected results changed.
