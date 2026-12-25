# Data model: Routine organization

Changes to persisted and in-memory records for [plan.md](plan.md). Rules are in `crates/rook-core/src/organize.rs` unless noted. See [research.md](research.md) for why.

## RoutineLayout (persisted)

One JSON document in the new table `routine_layout (id INTEGER PRIMARY KEY CHECK(id = 1), body TEXT NOT NULL)`, and the archive's top-level `layout`.

| Field | Type | Rules |
| --- | --- | --- |
| `folders` | list of RoutineFolder | In display order; identifiers unique; names unique by `normalized_name` |
| `unfiled` | list of routine IDs | In display order |

Every routine ID in the archive appears exactly once across all folders and `unfiled`, and no other ID appears. A new store holds two empty lists.

### RoutineFolder

| Field | Type | Rules |
| --- | --- | --- |
| `id` | UUID text | `validate_id` |
| `name` | text | Trimmed, 1–120 characters |
| `routines` | list of routine IDs | In display order; may be empty |

## Routine (unchanged)

The stored record has no new fields. Its folder and position come from the layout.

## Operations

| Operation | Effect on the layout | Other writes |
| --- | --- | --- |
| New routine, example, or saved from a workout | ID appended to `unfiled` | The routine, and any new exercises |
| Edit or rename a routine; edit or merge exercises | None | As today |
| Delete a routine | ID removed | The routine |
| Move a routine | ID removed, then inserted at the index, or at the end without one | None |
| Duplicate | New ID inserted after the original | The new routine |
| Create a folder | Folder appended; optionally one routine moved into it | None |
| Rename a folder | Name replaced | None |
| Move a folder | Folder reinserted at the index | None |
| Delete a folder, keep routines | Its IDs appended to `unfiled` in order; folder removed | None |
| Delete a folder and its routines | Folder removed with its IDs | Those routines deleted |
| Restore | Replaced as a whole | As today |

Each row is one transaction. Failed validation changes nothing. No operation writes a workout.

## Duplicate naming

Base = the original name without a trailing " copy" or " copy N" (N ≥ 2). Result = the first of "Base copy", "Base copy 2", "Base copy 3", … that no routine has. The base is shortened so the result has at most 120 characters.

| Original | Existing | Result |
| --- | --- | --- |
| Upper A | none | Upper A copy |
| Upper A | Upper A copy | Upper A copy 2 |
| Upper A copy | none | Upper A copy 2 |
| 120-character name | none | First 115 characters + " copy" |

## Starting order

For stores before schema 12 and archives before version 11: no folders, and `unfiled` sorted by lowercased name, then identifier.

## Collapsed folders (device only)

`UserDefaults` list of folder identifiers and a marker for "No folder". Not in the store or the archive.

## Versions

| Record | Before | After |
| --- | --- | --- |
| Store schema (`SCHEMA_VERSION`) | 11 | 12 (new table and starting layout; no other row rewritten) |
| Archive (`ARCHIVE_VERSION`) | 10 | 11 ([contract](contracts/archive-v11.md)) |
