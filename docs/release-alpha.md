# Alpha release scope: source of truth

**Status:** Accepted 2026-12-10 (maintainer). This file restates the Alpha
scope approved in
[ADR 0003](adr/0003-release-stages-and-roadmap.md) and the acceptance
criteria of the Alpha milestone issues; it adds no scope. GitHub milestone:
[Alpha: Daily driver](https://github.com/kafkade/rook/milestone/1); tracking
issue [#97](https://github.com/kafkade/rook/issues/97).

## Which document governs

| Question | Governing document |
| --- | --- |
| What is in or out of the Alpha, and how readiness is judged | **This file** |
| Why consequential decisions were made | [ADRs](adr/); stages and ordering in [ADR 0003](adr/0003-release-stages-and-roadmap.md) |
| Order and status of work | The milestone and tracking issue #97; [roadmap](roadmap.md) is a summary |
| Current product truth | [`PRODUCT.md`](../PRODUCT.md) |
| Design of risky or multi-PR features | Spec Kit features in `specs/` (see `AGENTS.md`) |

Requirement IDs are stable: never renumber or reuse them. Issues, specs, PRs,
and tests reference them. Changing Alpha scope needs maintainer approval and
the updates ADR 0003 requires.

## Target user and problem

- **User:** the maintainer, logging strength training on an iPhone between
  sets, often one-handed and with the phone locked during rest.
- **Problem:** a daily workout log is only worth keeping if it is fast to
  record, honest about records, and recoverable, without an account, server,
  or tracking.
- **Core value:** fast offline logging with encrypted, portable data the user
  owns, including history imported from Strong or Hevy.

## Essential journeys

| ID | Journey | Boundary |
| --- | --- | --- |
| J1 | Plan routines from a starter exercise library and custom exercises | Offline; no account |
| J2 | Log a workout from a routine or ad hoc, with rest timing, set kinds, effort, and previous performance | Works with the phone locked or suspended between sets |
| J3 | Review history, records, and per-exercise progress, and correct past workouts | Records are honest; warm-ups never count |
| J4 | Back up and restore encrypted data, and export it in open formats | User-chosen passphrase; plaintext export only with a warning |
| J5 | Bring history from Strong or Hevy | Preview before writing; removable as a batch |

## Requirements

### Functional

The prototype rows (R-01 to R-04) restate behavior already shipped in the
encrypted slice (`PRODUCT.md`, `PROJECT-BRIEF.md`); the rest restate each
Alpha issue's acceptance criteria.

Amended 2026-12-26 by
[ADR 0017](adr/0017-adopt-shared-kafkade-vault-format.md): N-02 moves to
kafkade-core's shared storage and keys in its Phase 1, and R-04 to its shared
backup file in Phase 2. After that, backups in today's layout, and the older
archive versions inside them (R-06), no longer restore. Until kafkade-core's
Phase 4, daily use holds only data you can afford to lose.

Built 2026-12-27 by [spec 008](../specs/008-kafkade-core-store/spec.md): N-02 runs on
kafkade-core's shared storage and keys (`v0.2.0`). kafkade-store's migration runner
replaces rook's own store migrations, and libraries from earlier builds are refused,
not migrated, so R-06's store-migration criteria no longer apply; its archive
criteria still do. Every restore now goes into a new library with a new key.

Built 2026-12-28 by [spec 009](../specs/009-kafkade-core-v021/spec.md): N-02's Keychain
key, folder protection and app-switcher cover use kafkade-core's shared Swift code
(`v0.2.1`), every library has its own folder and Keychain item named by its library id,
and kafkade-core's four shared checks run on rook's storage code. File protection
classes still need hardware evidence (#36).

Built 2026-12-29 by [spec 010](../specs/010-kafkade-core-v030/spec.md): on
kafkade-core `v0.3.0`, a new library appears only once rook's schema is in it,
opening inspects the library before touching it, and a first launch that stopped
before selecting its library is finished on the next launch instead of refused.

| ID | Requirement | Acceptance criteria | Source |
| --- | --- | --- | --- |
| R-01 | Routines (J1) | Create and edit routines; the first run is empty with an optional example routine; routine edits never alter historical workouts. | `PRODUCT.md` |
| R-02 | Workout logging (J2) | Log sets, reps, and weight in kg or lb; an active workout resumes after termination; rest deadlines persist across suspension and relaunch. | `PRODUCT.md` |
| R-03 | History and basic Progress (J3) | Completed workouts are kept as historical snapshots; a separate basic Progress view shows trends. | `PRODUCT.md` |
| R-04 | Encrypted backup and restore (J4) | age passphrase backups; restore requires explicit confirmation; interrupted restore meets [spec 001](../specs/001-interrupted-encrypted-restore/spec.md). | `PRODUCT.md`, spec 001 |
| R-05 | rook brand in the app | App icon renders in light, dark, and tinted modes; display name and copy use lowercase `rook`; icon generation is reproducible from `brand/`. | [#15](https://github.com/kafkade/rook/issues/15), [#148](https://github.com/kafkade/rook/issues/148) |
| R-06 | Exercise catalog and migration (J1) | Existing routines and workouts migrate without data loss (fixture tests); an interrupted migration leaves a readable original; archive v2 round-trips and v1 archives still restore; bindings are regenerated and checked from Swift. | [#16](https://github.com/kafkade/rook/issues/16), ADR 0004, ADR 0006 |
| R-07 | Bundled starter library (J1) | Loads offline from the app bundle; search matches names and aliases and filters by muscle and equipment; catalog IDs are stable and a test fails on removal. | [#17](https://github.com/kafkade/rook/issues/17), ADR 0004 |
| R-08 | Custom exercises (J1) | Create, edit, and archive from the picker; merge moves history to the target and is previewed; archived exercises remain visible in history. | [#18](https://github.com/kafkade/rook/issues/18), ADR 0004 |
| R-09 | Set kinds, effort, and notes (J2) | One-tap set-kind change while logging; effort entry is optional and never inferred; migration marks existing sets as working; note length limits are enforced in Rust. | [#19](https://github.com/kafkade/rook/issues/19), ADR 0005 |
| R-10 | Measure types (J2) | Each measure type has a tailored set row; invalid field combinations are rejected in Rust; entered units display back exactly as entered. | [#20](https://github.com/kafkade/rook/issues/20), ADR 0005 |
| R-11 | Previous performance and autofill (J2) | Previous values are keyed by exercise ID, not routine; autofill is editable and never marks a set completed; works for every measure type. | [#21](https://github.com/kafkade/rook/issues/21), ADR 0004 |
| R-12 | Ad-hoc workouts and live editing (J2) | An empty workout can be started and finished; mid-workout edits persist across termination; save-as-routine does not alter the history snapshot. | [#22](https://github.com/kafkade/rook/issues/22) |
| R-13 | Rest timer defaults and auto-start (J2) | Auto-start respects the per-exercise default; adjustments persist across suspension and relaunch; notification content follows the privacy setting. | [#23](https://github.com/kafkade/rook/issues/23), ADR 0008 |
| R-14 | Rest Live Activity (J2) | Countdown is accurate after suspension; default content contains no workout details; the activity ends reliably and never outlives the workout. | [#24](https://github.com/kafkade/rook/issues/24), ADR 0008 |
| R-15 | Workout duration with pause (J2) | Pause intervals persist across relaunch; duration in history excludes paused time; the archive includes pause intervals. | [#25](https://github.com/kafkade/rook/issues/25) |
| R-16 | Edit and delete completed workouts (J3) | Edits update records and charts; delete asks for confirmation; routine edits still never alter history. | [#26](https://github.com/kafkade/rook/issues/26), ADR 0007 |
| R-17 | Plate calculator (J2) | Greedy-with-inventory algorithm in Rust with tests, backtracking when greedy fails ([spec 003](../specs/003-plate-calculator/spec.md)); kg and lb inventories; opens from a set row in one tap. | [#27](https://github.com/kafkade/rook/issues/27) |
| R-18 | Warm-up set generator (J2) | Scheme is configurable; rounding uses the plate inventory; generated sets are marked warm-up and excluded from records. | [#28](https://github.com/kafkade/rook/issues/28), ADR 0005, ADR 0007 |
| R-19 | Estimated 1RM and personal records (J3) | Formula and set inclusion rules match ADR 0007, with tests; warm-ups never produce records; records recompute after edits and imports. | [#29](https://github.com/kafkade/rook/issues/29), ADR 0007 |
| R-20 | Per-exercise history and charts (J3) | Charts combine history from every routine; accessible chart descriptions for VoiceOver; handles kg/lb display. | [#30](https://github.com/kafkade/rook/issues/30), ADR 0007 |
| R-21 | Routine organization (J1) | Folders and order persist and export; duplicate creates independent routine IDs. | [#31](https://github.com/kafkade/rook/issues/31) |
| R-22 | JSON archive and Strong-compatible CSV export (J4) | Schema documentation with version history; CSV matches the 12-column Strong layout exactly; a warning is shown before any plaintext export. | [#32](https://github.com/kafkade/rook/issues/32), ADR 0006 |
| R-23 | Import Strong CSV (J5) | Preview before any write; the unit prompt applies to all weights; re-importing the same file adds nothing; batch removal restores the prior state. | [#33](https://github.com/kafkade/rook/issues/33), ADR 0006 |
| R-24 | Import Hevy CSV (J5) | Fixture-based parser tests; the same preview, mapping, and batch removal as R-23. | [#34](https://github.com/kafkade/rook/issues/34), ADR 0006 |
| R-25 | Backup reminders (J4) | Configurable cadence; last-backup date visible; off by default until the user chooses. | [#35](https://github.com/kafkade/rook/issues/35) |

### Non-functional

| ID | Constraint | Acceptance criteria | Source |
| --- | --- | --- | --- |
| N-01 | Local-first | Every journey works offline without an account, server, or network. | `PRODUCT.md`, `AGENTS.md` |
| N-02 | Encrypted storage | SQLCipher with a random Keychain key accessible when unlocked; no silent plaintext or new-key fallback, and no automatic reset when storage fails. | `PRODUCT.md`, `AGENTS.md` |
| N-03 | Privacy | No telemetry or third-party data collection; notifications and Live Activities show no workout details by default. | `PRODUCT.md`, ADR 0008 |
| N-04 | Data-preserving change | Schema and archive changes are versioned and data-preserving; an interrupted migration leaves a readable original. | `AGENTS.md`, #16 |
| N-05 | Shared core boundary | Workout rules and validation live in Rust; bindings are checked from both Rust and Swift; no Rust panic crosses the FFI boundary. | `AGENTS.md` |
| N-06 | Physical-device verification | The T5 checklist in [device readiness](device-readiness.md) is executed with evidence; device lock and Keychain behavior are verified; findings are filed as issues. | [#36](https://github.com/kafkade/rook/issues/36) |
| N-07 | Permanent identity | Bundle identifier `com.kafkade.rook` and Keychain service `com.kafkade.rook.database.v1`; no data-stranding change without a migration plan. | [#37](https://github.com/kafkade/rook/issues/37), ADR 0012 |
| N-08 | Accessible native controls | Alpha screens use accessible native controls and layouts. The full accessibility audit is 1.0 scope (#60). | `AGENTS.md`, `PRODUCT.md` |

## Explicitly not in the Alpha

Later stages in [ADR 0003](adr/0003-release-stages-and-roadmap.md) and the
[roadmap](roadmap.md), including: supersets, programs, and progression rules;
Apple Health, Shortcuts, widgets, and calendar (Beta); Apple Watch, the macOS
app, localization, the accessibility audit, and App Store release (1.0);
endurance activities (2.0); sync and web (3.0). The roadmap's deliberately
excluded features are rejected, not deferred.

## Release is ready when

These restate the sign-off issue [#38](https://github.com/kafkade/rook/issues/38)
and ADR 0003:

1. All Alpha issues are closed or moved, and R-01 to R-25 and N-01 to N-08
   pass their acceptance criteria.
2. Physical-device verification (N-06) is complete and daily use runs with
   Kafkade signing.
3. A backup restore has been rehearsed.
4. Known limitations are documented.
5. rook runs on kafkade-core's shared code from a kafkade-core release: storage and keys
   (its Phase 1) and the backup file (its Phase 2). Decided by the maintainer on 2026-12-26:
   the sign-off waits until that shared code is ready to adopt
   ([ADR 0017](adr/0017-adopt-shared-kafkade-vault-format.md)).
