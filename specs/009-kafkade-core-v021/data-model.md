# Data model: Adopt kafkade-core v0.2.1

**Spec**: [spec.md](spec.md) | **Plan**: [plan.md](plan.md) | **Research**: [research.md](research.md)

The library format and schema are unchanged from spec 008. What changes is how libraries are named,
where their keys live, and the metadata that points at them.

## Library id

- 16 bytes from `kafkade_crypt::LibraryId::generate`, made once per library (first launch and every
  restore), never reused.
- Written as 32 lowercase hexadecimal characters wherever it names something.
- Validation: exactly 32 characters from `0-9a-f`; anything else is refused as invalid metadata.

## Files

```text
Application Support/Rook/                    protected, excluded from backup (KafkadeProtection)
├── active-store.json                        selector: { "version": 1, "store": { "library": "<hex>" } }
├── restore-operation.json                   only during a restore
└── stores/
    └── <library_id hex>/                    one per library; protected, excluded from backup
        ├── rook.sqlite
        ├── rook.sqlite-journal              only while writing
        └── rook.sqlite.kchk
```

- The first library is created under `stores/<library_id>/`; there is no root library any more.
- The selector exists from the first launch on.
- Root `rook.sqlite*` files and `stores/<uuid>/` folders from earlier builds count as unknown
  artifacts: rook reports them and asks for a restore, never opens, moves or deletes them.

## StoreReference

| Field | Before | After |
| --- | --- | --- |
| `generation` | UUID or nil (root) | removed |
| `keyGeneration` | equal to `generation` | removed |
| `library` | — | library id hex, required |

`StoreReference.legacy` is removed.

## RestoreOperation

| Field | Rule |
| --- | --- |
| `id` | UUID, the receipt written into the restored library (unchanged) |
| `original`, `selectedBefore`, `target`, `obsolete` | `StoreReference`s by library id |
| `target` | a library id different from `selectedBefore`, `original` and every `obsolete` entry |
| `phase`, `unknownOriginal` | unchanged |

## Device key item

| Attribute | Value |
| --- | --- |
| Service | `com.kafkade.rook.database.v1` (ADR 0012) |
| Name | `database.<library_id hex>` |
| Access group | `$(AppIdentifierPrefix)$(ROOK_BUNDLE_ID)`, from the `RookKeychainAccessGroup` Info.plist key |
| Availability | `.whileUnlocked` (device-only, readable while unlocked) |
| Face ID | `.none` |
| Contents | 32 bytes from `new_device_key()` |

One item per library on disk; saving never replaces (`replacing: false`); removed with its library.

## Keychain outcomes

| `KafkadeKeychain` result | rook outcome |
| --- | --- |
| `read` → `found(32 bytes)` | the key |
| `read` → `found(other length)` | `StorageFailure.invalidKey` |
| `read` → `missing` | no key: refuse to create or open, offer restore |
| `read` → `notAvailableNow` | `StorageFailure.unavailable` ("unlock and retry") |
| `read` → `cancelled`, `authenticationFailed`, `noLongerUsable`, `failed(n)` | fixed message with the status number |
| `save` → `saved` | continue |
| `save` → `alreadyExists` | recovery error; nothing changed |
| `save` → `passcodeNotSet`, `failed(n)` | fixed message; nothing created |
| `delete` → `deleted` | continue (also when already missing) |
| `delete` → `failed(n)` | cleanup warning; files already removed stay removed, the key stays for a retry |

## Protection outcomes

| `FileProtector` result | rook outcome |
| --- | --- |
| `protect` / `excludeFromBackup` → `applied` | continue, then `inspect` |
| `inspect` → every entry excluded, class `complete` or nil | continue |
| `notSupported` | accepted only where the platform has no classes (macOS host); never on iOS |
| `failed(code)`, or `inspect` shows an entry not excluded or another class | fixed message with the code, nothing opened |
