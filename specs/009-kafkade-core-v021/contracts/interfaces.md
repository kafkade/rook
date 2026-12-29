# Contract: what crosses into and out of rook for spec 009

**Spec**: [spec.md](../spec.md) | **Data model**: [data-model.md](../data-model.md)

## Rust–Swift (UniFFI), added

```text
fn new_library_id() -> Result<Vec<u8>, RookError>
```

16 random bytes from `kafkade-crypt`. Swift turns them into `KafkadeKeychain.LibraryID` and the
folder name. Fails only if the system random source fails (`RookError::Operation`).

Nothing else in the UniFFI surface changes: `new_device_key`, `RookEngine.create`,
`RookEngine.open`, `journal_repaired` and `create_restored_with_id` stay as spec 008 made them.

## Swift ↔ KafkadeKit

| rook code | Uses |
| --- | --- |
| `DeviceKey` (adapter) | `KeychainItem.databaseKey`, `SystemKeychain.save/read/delete` |
| `RecoveryFiles` / `RookRepository` | `FileProtector.protect(_:with: .complete)`, `excludeFromBackup`, `inspect` |
| Root view and `rookPrivacyCover()` | `View.coverWhenInactive { RookCoverView() }` |

Test targets link no `KafkadeTestSupport`; recovery tests use the simulator's real Keychain.

## Build configuration

| Item | Value |
| --- | --- |
| `apple/project.yml` packages | `KafkadeKit: { url: https://github.com/kafkade/kafkade-core, exactVersion: 0.2.1 }` |
| `Rook` dependencies | `KafkadeKeychain`, `KafkadeProtection` |
| `Rook` entitlements | `keychain-access-groups: ["$(AppIdentifierPrefix)$(ROOK_BUNDLE_ID)"]` |
| `Rook` Info.plist | `RookKeychainAccessGroup: "$(AppIdentifierPrefix)$(ROOK_BUNDLE_ID)"` |
| Committed | `apple/Rook.xcodeproj/project.xcworkspace/xcshareddata/swiftpm/Package.resolved` only |
| Rust | `kafkade-crypt`, `kafkade-store` at `v0.2.1`; `kafkade-testkit` (dev) at `v0.2.1`; rusqlite `hooks` (dev) |
