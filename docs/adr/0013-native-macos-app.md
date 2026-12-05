# ADR 0013: Native macOS review and planning app

Status: Accepted. Date: 2026-12-04.

## Context

Reviewing history, records, and progress, and planning routines, are easier
on a large screen with a keyboard. rook has been iPhone-only, and optional
end-to-end encrypted sync is not planned before 3.0 (ADR 0011). A Mac app
therefore needs a way to get data without sync, and a storage design that
does not weaken rook's encryption rules. macOS has no iOS data-protection
classes, so a persistent Mac store needs its own threat model.

## Decision

- **Native SwiftUI macOS target** (`apple/RookMac`) that shares `RookKit`
  and the Rust core with iOS. Not Mac Catalyst or "Designed for iPad".
  Apple Silicon only, macOS 14 or later, matching the host Rust build floor.
- **Purpose:** review and planning. Live workout logging stays on iPhone and,
  later, Apple Watch.
- **Same identity:** the bundle identifier is `com.kafkade.rook` (ADR 0012),
  for universal purchase.
- **Sandboxed and offline:** App Sandbox with user-selected read-only file
  access, hardened runtime, and no network entitlement.
- **Staged data access:**
  - **1.0:** the Mac opens a user-selected encrypted backup and decrypts it in
    memory only (#108). It reviews history and progress (#109) and plans
    routines, sending them to iPhone by file (#110, pending a decision on the
    bundle format in #95). Nothing is written to disk and no Keychain item is
    created, so no Mac storage key exists before sync.
  - **3.0:** a persistent encrypted Mac store that takes part in end-to-end
    sync (#111). It requires a documented Mac storage threat model first:
    SQLCipher, the data-protection Keychain, FileVault assumptions, and the
    sandbox container.
- The scaffold target builds in the required Apple CI job from the start, so
  shared code keeps compiling for macOS.

## Consequences

- The iPhone target still adds no Mac destinations (Catalyst or "Designed for
  iPhone"); the Mac is a separate target.
- `scripts/check-apple.sh` builds the unsigned macOS target. Signing,
  notarization, and Mac distribution join the release pipeline (#70).
- Mac copy follows the privacy promise in `PRODUCT.md`, and claims only what
  the in-memory design guarantees.
