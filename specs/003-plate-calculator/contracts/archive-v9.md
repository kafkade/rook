# Contract: backup archive version 9

Portable backups (`.rook.age`) contain the JSON archive. Version 9 differs from version 8 in one optional settings field.

| Item | Version 8 | Version 9 |
| --- | --- | --- |
| `version` | `8` | `9` |
| `settings.plates` | Not allowed | Optional object: `kg` and `lb` inventories and `bar_choices` ([data-model.md](../data-model.md)); omitted while it equals the defaults |

Compatibility:

- Version 9 builds read versions 1–8 as today; their settings have the default inventories and no bar choices.
- A version 8 build refuses a version 9 backup with "This backup was created by a newer rook version." rather than a generic invalid-record error.
- Export always writes version 9. A store migrated to schema 10 whose inventories were never changed produces a version 9 archive without `settings.plates`.
- Restore replaces settings, including inventories and bar choices, as a whole (FR-012).

The age encryption, size limits, and passphrase rules are unchanged.
