# ADR 0002: Isolate restore lifecycle and completion outcomes

Status: Accepted. Date: 2026-10-11.

## Context

The accepted [restore contract](../../specs/001-interrupted-encrypted-restore/spec.md)
requires serialization with edits and lifecycle operations, privacy while
inactive, and truthful outcomes after commit, cleanup, and notification errors.

The serial repository actor protects individual synchronous storage calls,
but the main-actor model suspends between calls. A background edit flush can
be queued during restore. A monotonic snapshot sequence does not prevent an
old command from mutating a newly restored store.

The current model returns a Boolean for restore, drops snapshot delivery under
the privacy cover, and reconciles notifications afterward. A committed restore
can therefore outlive its presentation or be confused with ancillary failure.

## Decision

Introduce a restore barrier and a process-local **session epoch** in the
repository/model boundary. All store commands carry their expected epoch.
Beginning restore drains previously admitted synchronous work, advances the
epoch, and rejects stale or conflicting commands before they touch storage.
Keep snapshot sequence ordering within the current epoch.

The model marks restore pending before its first suspension, cancels its
debounce task, and quarantines pending edits. While the repository is restoring
or reconciling uncertain completion, lifecycle work may close storage but
must not flush old edits or invoke first-use opening.

After verified replacement, discard old edits even if the app is covered.
After proven non-replacement, retain them as unsaved edits for the original
session. On uncertain completion, keep them quarantined until receipt-based
reconciliation determines which store is usable. Never replay them into the
replacement automatically.

Use typed outcomes rather than a Boolean or message parsing:

| Outcome | Meaning |
| --- | --- |
| Verified replacement | Selected restored records and receipt are readable; include snapshot and separate maintenance warnings |
| Proven non-replacement | Original selected records are unchanged by restore; indicate whether the original is usable |
| Recovery required / outcome uncertain | Keep mutation blocked, preserve evidence, and offer unlock or deliberate retry as appropriate |

Wrong-passphrase/integrity errors need not disclose which failed. File or
Keychain protection errors must remain distinguishable from missing keys.
An error after SQL commit or selector activation cannot be reported as proven
non-replacement without checking authoritative state.

Repository completion and UI presentation are separate. Under the privacy
cover, keep a typed pending outcome without showing private content or success.
On foregrounding, reopen/reconcile the selected store, apply the current-epoch
snapshot, and then report completion. Do not persist that snapshot in plaintext.

Serialize notification additions/removals. Before destructive replacement,
drain old scheduling work and withdraw the app-owned rest request; reconcile
against the resulting store afterward, including failure/relaunch. Preserve
the recorded deadline. Notification trouble is an advisory outcome, not failure
of data replacement.

## Alternatives considered

| Alternative | Reason not preferred |
| --- | --- |
| Rely only on `busy` and debounce cancellation | Already running/queued edit and lifecycle tasks can outlive those flags |
| Snapshot sequence alone | Protects presentation ordering, not the target of a stale mutation |
| One Boolean success result | Cannot express committed-but-unpresented data or successful restore with cleanup warnings |
| Flush all drafts before restore | Invalid partial input could obstruct confirmed replacement; expands autosave policy beyond this slice |

## Consequences

Epoch checks and typed outcomes add a small explicit protocol across repository
and model. No workout rules move into Swift, and no general task scheduler is
introduced. The protocol must cover every store mutation, not just set edits.

Closing storage on background remains best-effort within iOS lifecycle limits;
it is not permission to weaken Keychain/file protection. Work interrupted by
locking must reconcile on unlock rather than silently continue replacement.

Notification cancellation is not transactional with SQLite or the filesystem.
Already delivered alerts cannot be made never to have appeared. Tests must
prove no stale queued scheduling survives the restore barrier and keep this
platform boundary explicit.

## Approval and evidence gates

The maintainer approved the epoch/barrier and typed outcome approach and
authorized implementation on 2026-10-11.
Exercise stale commands, suspension at every await, covered completion,
same-ID restored sets, and notification/cleanup failure. Implementation of
these safeguards does not by itself prove physical-device locking behavior.
