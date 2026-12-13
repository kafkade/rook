# Contract: backup archive version 8

Portable backups (`.rook.age`) contain the JSON archive. Version 8 differs from version 7 in one optional field.

| Item | Version 7 | Version 8 |
| --- | --- | --- |
| `version` | `7` | `8` |
| `workouts[].edited_ms` | Not allowed | Optional integer (milliseconds since the Unix epoch); only on finished workouts; omitted when the workout was never edited |

Compatibility:

- Version 8 builds read versions 1–7 as today; their workouts have no `edited_ms`.
- A version 7 build refuses a version 8 backup with "This backup was created by a newer rook version." rather than a generic invalid-record error.
- Export always writes version 8. A store migrated to schema 9 without any edits produces a version 8 archive with no `edited_ms` fields.
- Deleting a workout doesn't change backups made earlier; they still contain it (FR-011, FR-015).

The age encryption, size limits, and passphrase rules are unchanged.
