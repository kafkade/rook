# Data model: Adopt kafkade-core v0.3.0

**Spec**: [spec.md](spec.md) | **Research**: [research.md](research.md)

No persisted format changes: the schema, the layout (`stores/<library_id>/rook.sqlite`), the
selector, the restore operation file, Keychain items and backups stay as specs 001, 008 and 009
made them. What changes is how rook classifies what it finds.

## Library folder contents (new, in memory)

What `library_folder_contents` reports for one library's folder. Names only, never paths or
content.

| Field | Meaning |
| --- | --- |
| `library_files` | Names among the database, `-journal`, `-wal`, `-shm` and `.kchk` (kafkade-store's `LibraryPaths`) |
| `leftovers` | Names `LibraryPaths::leftover` recognises: exact creation, creation-journal and key-check-write names |
| `unexpected` | Every other name, including look-alikes of leftovers |

A missing folder reports all three empty.

## First-launch candidate (new, in memory)

Exists only when nothing is selected, no restore operation exists, the storage folder holds only
`stores/`, and `stores/` holds exactly one folder named by a valid library id.

| Contents | Saved key | Action |
| --- | --- | --- |
| Any `unexpected` name | any | Refuse, change nothing |
| No library files | missing | New key, saved under the same id, then resume (create) |
| No library files | found | Resume with that key (create) |
| Library files | found | Resume with that key (open, R4) |
| Library files | missing | Refuse as a missing key, change nothing |
| any | not available now | "Protected storage is unavailable"; change nothing |

After a successful resume: protect the folder, write the selector.

## Launch states for an open (R4)

| Inspection `database` | Standing against rook's set | Result |
| --- | --- | --- |
| `Readable` | `Complete`, `PartWay` | Open, migrate, prepare |
| `Readable` | `NotStarted` | Refuse `Unfinished` (D2), unchanged |
| `Readable` | `Newer` | Refuse `NewerBuild`, unchanged |
| `Readable` | `AnotherSet` | Refuse `NotRook`, unchanged |
| `Readable` | `UnmarkedNotEmpty`, `UnmarkedNumbered` | Refuse `EarlierBuild`, unchanged |
| `NeedsRepair`, `Absent`, `NotAFile`, `NotEncrypted`, `DoesntOpen` | — | `kafkade_store::open` decides: repair if the key check matches, else its refusal |

After a repair, `MIGRATIONS.progress` refuses `Empty` as `Unfinished` and the other states as
today.

## Refusals (changed)

`LibraryRefusal` gains two variants, in Rust and through UniFFI to Swift:

| Variant | When | Files |
| --- | --- | --- |
| `Unfinished` | A library with no rook migrations (D2) | Unchanged |
| `CreatedNotOpened` | `create` linked the library into place but didn't return it (`Published`, `PublishedWithoutKeyCheck`) | The library stays; a later launch opens it |

## Creation outcome mapping (R3)

| `CreateError` | rook |
| --- | --- |
| `NotCreated(e)` | `LibraryRefusal::from(e)` |
| `Migration(e)` | `LibraryRefusal::from(e)` |
| `PublishedWithoutKeyCheck(_)`, `Published(_)` | `CreatedNotOpened` |
