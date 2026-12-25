# Contract: backup archive version 11

Portable backups (`.rook.age`) contain the JSON archive. Version 11 adds one top-level field.

```json
"layout": {
  "folders": [
    { "id": "<uuid>", "name": "Strength block", "routines": ["<routine uuid>"] },
    { "id": "<uuid>", "name": "Deload", "routines": [] }
  ],
  "unfiled": ["<routine uuid>"]
}
```

List order is display order. The rules are in [data-model.md](../data-model.md).

Compatibility:

- Export always writes version 11 with `layout`.
- Versions 1–10 are read as today and get the starting order: no folders, routines by lowercased name, then identifier. A `layout` in an older version is ignored.
- A version 11 archive is rejected with "The backup contains invalid records." if a routine is missing from the layout, listed twice, or unknown, or if folder identifiers or names repeat or are invalid. Rejection happens before any data is replaced.
- Older builds refuse version 11 with "This backup was created by a newer rook version."

Encryption, size limits, and passphrase rules are unchanged. The open JSON export (#32) will carry the same field.
