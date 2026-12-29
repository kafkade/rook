# Research: Adopt kafkade-core v0.2.1

**Spec**: [spec.md](spec.md) | **Plan**: [plan.md](plan.md) | **Date**: 2026-12-28

Sources: this repository at `1f579b8` (spec 008 merged), kafkade-core at the `v0.2.1` tag (local
checkout), and its release notes. Decisions D1–D3 are the spec's, accepted 2026-12-28.

## R1: Versions and recorded resolutions

- **Found**: kafkade-core's conventions ("Using a release in an app") take Rust crates from the
  tag, `kafkade-testkit` in `[dev-dependencies]` only, and `KafkadeKit` through XcodeGen
  `packages:` with `exactVersion: 0.2.1`, the same version as Rust. `Package.resolved` lives inside
  the generated Xcode project and must be committed alone with `git add -f`; "an app whose checks
  refuse files in the Xcode project needs an exception". rook's `.gitignore` ignores
  `/apple/Rook.xcodeproj/`, and `scripts/ci-policy.py` `check_files` refuses any tracked path under
  it.
- **Decision**: Workspace `kafkade-crypt` and `kafkade-store` move to `tag = "v0.2.1"`, and
  `kafkade-testkit` is added from the same tag as a `rook-db` dev-dependency. `apple/project.yml`
  adds `KafkadeKit` (`url: https://github.com/kafkade/kafkade-core`, `exactVersion: 0.2.1`); the
  `Rook` target depends on `KafkadeKeychain` and `KafkadeProtection`, and no target depends on
  `KafkadeTestSupport` (recovery tests keep using the real simulator Keychain).
  `.gitignore` re-includes the single file
  `apple/Rook.xcodeproj/project.xcworkspace/xcshareddata/swiftpm/Package.resolved`, and
  `check_files` allows exactly that path. `cargo deny` keeps the one allowed Git source.
- **Alternatives**: A Swift path dependency to a checkout (conventions: don't merge local paths).

## R2: Library ids (D1)

- **Found**: The vault format: "`library_id` is 16 random bytes, made with the library and never
  reused", and device-only items are named `database.<library_id>` in lowercase hexadecimal.
  `kafkade_crypt::LibraryId::generate()` makes it; `KafkadeKeychain.LibraryID(bytes:)` takes exactly
  16 bytes and names items with `.hex`. rook today: the first library at `Rook/rook.sqlite` (no id),
  restored ones at `Rook/stores/<uuid>/rook.sqlite`, and `StoreReference { generation,
  keyGeneration }` must hold equal UUIDs (spec 008, B4).
- **Decision**: A new FFI function `new_library_id() -> Vec<u8>` wraps `LibraryId::generate`.
  Every library lives at `Rook/stores/<library_id hex>/rook.sqlite`, the first one included.
  `StoreReference` becomes `{ library: String }`, 32 lowercase hex characters; `legacy` and the
  root layout are removed. The selector (`active-store.json`) is written on first launch too, so
  every launch after the first finds its library through the selector.
  `RestoreOperation.id` stays a UUID: it is also the receipt rook-core validates. The rule "target
  is a new library" becomes "target's library id differs from `selectedBefore`'s and from every
  obsolete one".
- **First launch order** (crash-safe): make a library id and key → save the key item → create
  `stores/<id>/` and the library → apply protection → write the selector. Killed before the
  selector: the next launch finds unselected artifacts and reports them without creating anything,
  as it does today for artifacts without a selector. Libraries from builds before this change sit
  at the root or under UUID folders, so they are never found as a selected library and never
  touched. `RecoveryFiles.hasArtifacts` also counts root `rook.sqlite*` files, so rook asks for a
  restore instead of starting a new library beside them.

## R3: KafkadeKeychain in place of DeviceKey (FR-002, FR-003)

- **Found**: `KeychainItem.databaseKey(library:service:accessGroup:availability:faceID:)`,
  `SystemKeychain().save(_:as:replacing:)` → `saved | alreadyExists | passcodeNotSet | failed`,
  `read(_:prompt:)` → `found | missing | notAvailableNow | cancelled | authenticationFailed |
  noLongerUsable | failed`, `delete` → `deleted | failed`. Availability `.whileUnlocked` is Apple's
  "when unlocked, this device only", rook's current class.
- **Decision**: `DeviceKey` keeps its name as a thin adapter over `SystemKeychain` and the
  `databaseKey` item, with `replacing: false` always, `faceID: .none`, `.whileUnlocked`, service
  `com.kafkade.rook.database.v1`. Mapping: `found` → key (checked as 32 bytes), `missing` → nil,
  `notAvailableNow` → `StorageFailure.unavailable`, `alreadyExists` → a recovery error that changes
  nothing, every other result → a fixed message with no bytes. The Debug fixture helpers
  (`fixtureAccounts`, `removeFixtureAccounts`, `saveInvalidFixture`) keep their SecItem queries,
  limited to test ids, because `KafkadeKeychain` has no listing by design.

## R4: Access group (D2)

- **Found**: `KeychainItem` requires an `accessGroup`. kafkade-core's own test host declares
  `keychain-access-groups` with `$(AppIdentifierPrefix)…` in its entitlements and repeats the group
  in its Info.plist so tests read it at runtime; it signs ad hoc in the simulator and passes. rook's
  app target has no entitlements file, `DEVELOPMENT_TEAM: ""`, `CODE_SIGN_STYLE: Automatic`, and a
  generated Info.plist; personal-team builds set `ROOK_BUNDLE_ID=dev.rook.prototype`.
- **Decision**: `apple/project.yml` gives `Rook` an entitlements file with
  `keychain-access-groups: ["$(AppIdentifierPrefix)$(ROOK_BUNDLE_ID)"]`, the app's default group,
  and an Info.plist key `RookKeychainAccessGroup` with the same value, which `DeviceKey` reads once.
  A missing or empty value is a startup error, never a fallback to no group. CI's unsigned
  device build (`CODE_SIGNING_ALLOWED=NO`) still builds; simulator tests are signed as today.
- **Risk**: With Automatic signing and no team, the simulator's `AppIdentifierPrefix` may expand
  empty; the group is then the bare bundle id, which the simulator accepts (kafkade-core's host
  proves the ad hoc case). The first task verifies it before anything depends on it.

## R5: KafkadeProtection for folders (FR-005)

- **Found**: `FileProtector().protect(folder, with:)` sets the class on the folder and everything
  in it; on iOS new files take the folder's class. `excludeFromBackup(folder)` marks the folder.
  `inspect(folder)` reads both back. Results carry codes, never paths; `notSupported` where the
  platform has no classes. rook sets protection per file (`RecoveryFiles.protect`,
  `protectKeyCheck`) and on `Rook/` when creating it.
- **Decision**: After creating a library's folder (first launch, restore) rook calls
  `protect(folder, with: .complete)` and `excludeFromBackup(folder)`, then `inspect(folder)` and
  refuses to continue unless every entry reports exclusion and, where classes are reported, the
  chosen class. After every open, protect the selected folder again, so a rewritten key check or
  journal is covered. `RecoveryFiles.protect` and `protectKeyCheck` are removed. Metadata files at
  `Rook/` (selector, operation) are written into the protected `Rook/` folder, which is also
  protected and excluded through `FileProtector`.

## R6: The cover (FR-006)

- **Found**: `coverWhenInactive { … }` covers on any non-active scene phase, hides content from
  accessibility, and fills an opaque background. rook's `RookPrivacyCover` modifier
  (`apple/Rook/Theme.swift`) and the root overlay (`RookApp.swift`) show the rook lock design when
  `model.privacyCover` is set; `privacyCover` also gates storage writes and restore completion in
  `AppModel`.
- **Decision**: The visual cover becomes `coverWhenInactive { RookCoverView() }` on the root and in
  `rookPrivacyCover()` for sheets, with today's design moved into `RookCoverView`.
  `model.privacyCover` keeps driving the lifecycle (closing storage, deferring completion); it no
  longer draws anything.

## R7: The shared checks (D3, FR-008)

- **Found**: `kafkade-testkit` offers `scan::Scan` (markers and secrets over roots), `secrecy::check`
  for texts, and `interrupt::Interruption` (child-process reruns stopped at `interrupt::point`s and
  at `interrupt::tick()` from SQLite's progress handler, with a `check` on what was left, a
  marker/secret scan before reopening, `expect_points`/`expect_ticks`). Its example app runs all
  four checks. Ticks need rusqlite's `hooks` feature; only code holding a connection can install
  the handler.
- **Decision**: A `shared_checks` test module inside `crates/rook-db/src/` (so it reaches the
  connection), with rusqlite's `hooks` feature in rook-db's dev-dependencies:
  - C1/C2: create a library, log and finish a workout with a made-up marker in exercise names and
    notes, restore a backup into a second library, then scan the folder with the marker and the
    made-up keys as secrets.
  - C2 texts: every `DataError`/`LibraryRefusal` message rook-db can produce, through
    `secrecy::check`.
  - C3/C4: `Interruption`s over first launch (create, migrate), opening, one save
    (`update_set` completing a set), and restoring into a new library, with points around each
    commit and ticks on rook's connection; the check reopens with `Database::open` and accepts
    open, needs repair, or the expected refusal, never a missing or replaced library.
  rook-db gets a `#[cfg(test)]` hook to install the progress handler on its connection.

## R8: Restore verification with the shared Keychain (FR-007)

- **Found**: spec 008 verifies a candidate through `openSelected(target)` after `key.afterSave`.
- **Decision**: Unchanged in shape; `openSelected` now reads through `KafkadeKeychain`, so a
  candidate whose item can't be read is never selected. Cleanup deletes items with
  `SystemKeychain().delete`, treating `deleted` (including already missing) as success.

## R9: Special cases for the pilot report

- `KafkadeKeychain` has no way to list items, so app test fixtures still need their own SecItem
  queries to clean up (kept Debug-only).
- The access group must reach Swift at runtime through an Info.plist copy of the entitlement; the
  conventions say what to put in the entitlement but not how the app reads it.
