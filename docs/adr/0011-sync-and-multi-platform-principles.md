# ADR 0011: Principles for sync and additional platforms

Status: Accepted. Date: 2026-12-03.

Amended 2026-12-26 by [ADR 0017](0017-adopt-shared-kafkade-vault-format.md):
sync, its recovery code and device enrollment use kafkade-core's shared vault
format. rook's sync comes after kafkade-core's Phase 3, in its own plan. These
principles still apply.

## Context

The 3.0 stage includes optional sync between the user's devices, a web app,
and coach/partner sharing. `AGENTS.md` requires sync and provider-assisted
recovery to be designed separately and forbids conflating local encryption,
transport security, and end-to-end encryption.

## Decision

These principles bind any future design; the mechanism is left to a
dedicated specification and ADR before implementation:

- Sync is optional. rook remains fully functional offline without an
  account.
- Synced content is end-to-end encrypted with keys held only on the user's
  devices; the storage provider cannot decrypt workout contents. The design
  documents exactly which metadata (sizes, timestamps, device count) remains
  visible.
- Device enrollment and key recovery are explicit. Losing all devices and the
  recovery secret means losing synced data; encrypted portable backups remain
  the independent recovery path.
- Merges are deterministic and conflict-aware in `rook-core`; history is never
  silently discarded.
- **Web:** reuse `rook-core` through WebAssembly with platform-specific storage
  and key adapters. The first web milestone opens a user-provided encrypted
  archive locally in the browser without uploading it.
- **Sharing:** coach and partner sharing works by exporting files or
  encrypted bundles the user sends themselves. No public profiles or feeds.

## Consequences

- No sync or web code is written until the design ADR is accepted.
- The core must keep platform I/O out of domain logic so it compiles to
  WebAssembly.
