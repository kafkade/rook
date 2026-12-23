# Contract: backup archive version 10

Portable backups (`.rook.age`) contain the JSON archive. Version 10 differs from version 9 in two optional fields.

| Item | Version 9 | Version 10 |
| --- | --- | --- |
| `version` | `9` | `10` |
| `settings.warmups` | Not allowed | Optional object `{ "steps": [{ "percent"?: 5–95, "reps": 1–20 }, …] }` ([data-model.md](../data-model.md)); omitted while it equals the default scheme |
| `workouts[].exercises[].sets[].generated` | Not allowed | Optional `true`, only on sets whose `kind` is warm-up; omitted when false |

Compatibility:

- Version 10 builds read versions 1–9 as today. Their settings get the default scheme, and none of their sets is generated.
- A version 9 build refuses a version 10 backup with "This backup was created by a newer rook version.", not a generic invalid-record error.
- Export always writes version 10. A store migrated to schema 11 with the default scheme and no generated sets produces a version 10 archive with neither field.
- Restore replaces settings, including the scheme, as a whole (FR-013). Validation rejects a `generated` set that isn't a warm-up, or an invalid scheme, with "The backup contains invalid records.".

The age encryption, size limits, and passphrase rules are unchanged.
