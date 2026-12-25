# Contract: routine organization bindings (UniFFI)

New and changed items in `crates/rook-ffi/src/lib.rs`, called from Swift through RookKit. All return `RookError` on failure and never panic across the boundary (N-05). Store calls run off the main thread through the repository actor.

## Records

```text
record RoutineFolder { id: String, name: String }
```

- `Routine` gains `folder_id: String?`.
- `Snapshot` gains `folders: [RoutineFolder]`, in order, empty folders included.
- `Snapshot.routines` is now in arranged order: each folder's routines in folder order, then those in no folder.

## Engine methods (`RookEngine`)

Each is one transaction, returns the new `Snapshot`, and changes nothing on error.

| Method | Effect | Errors |
| --- | --- | --- |
| `create_routine_folder(name, routine_id: String?)` | Adds a folder at the end; moves the routine into it when given | Invalid or repeated name; unknown routine |
| `rename_routine_folder(id, name)` | Renames; changing only case or spacing of its own name is allowed | Invalid or repeated name; unknown folder |
| `move_routine_folder(id, to_index: u32)` | Moves the folder with its routines | Unknown folder; index out of range |
| `delete_routine_folder(id, delete_routines: bool)` | Removes the folder; keeps its routines at the end of No folder, or deletes them | Unknown folder |
| `move_routine(id, folder_id: String?, to_index: u32?)` | Moves to a folder or none; no index means the end | Unknown routine or folder; index out of range |
| `duplicate_routine(id)` | Adds a copy directly after the original | Unknown routine |

Indexes count positions after the moved item is removed. `save_routine`, `save_workout_as_routine`, and `delete_routine` keep their signatures and now also update the arrangement.

Messages name rules, not data, for example "Another folder already has this name."

## Swift

- `EngineCommand` gains one case per method.
- `OrganizeRow` and `OrganizeRow.command(rows:from:to:)` turn a drag into one command or none ([research R8](../research.md)). The function is pure and tested without the interface.
