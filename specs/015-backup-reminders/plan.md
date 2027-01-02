# Implementation Plan: Backup reminders

**Branch**: `015-backup-reminders` | **Date**: 2027-01-01 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/015-backup-reminders/spec.md` (accepted
2027-01-01; D1 = A, D2 = A, D3 = A)

## Summary

Show the last encrypted backup and the workouts finished since it in Settings, and offer an
optional local reminder to back up, off by default. A small record in the app's preferences,
tied to the open library, keeps the last backup (a confirmed save, or a completed restore) and
the reminder setting on this device (research R1). Rust counts the workouts waiting for a
backup and decides when a reminder is due (R2, R3); Swift schedules up to three reminders at
10:00 local with fixed text, holds them during a workout, and opens Create encrypted backup on
tap (R3–R5). Turning reminders on starts at Monthly, and a one-time nudge after the third
finished workout offers to back up or be reminded monthly (R10). Nothing in the library or the
archive changes.

## Technical Context

**Language/Version**: Rust 1.91 minimum, 1.100.1 pinned; Swift with Xcode 26.6 (CI)

**Primary Dependencies**: UniFFI 0.33 (existing); Apple's UserNotifications (already used for
rest alerts). No new dependency.

**Storage**: No library or archive change. One device record in `UserDefaults` (data model).

**Testing**: `cargo test` (rook-core, rook-ffi); RookKit host test for the new bindings;
app-hosted `BackupReminderTests` in `RookRecoveryTests` with a recording notification center
and a fixed clock; one new XCUITest with a Debug notification hook; accessibility audit
entries for Settings

**Target Platform**: iOS 17+ iPhone (simulator for CI)

**Project Type**: Mobile app with a Rust core

**Performance Goals**: Scheduling is a handful of calls after events the lifter causes; the
count is one pass over the library's workouts

**Constraints**: Offline; off by default; notifications carry no training data (ADR 0008); no
reminder during a workout; nothing logged; rules in Rust

**Scale/Scope**: 1 new Rust module (`reminders`), 2 binding additions, 1 new Swift file for the
record and scheduler, Settings rows, a notification delegate, 3 documents updated

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Check | Result |
| --- | --- | --- |
| I. AGENTS.md governs | Read in full; no template conflict | Pass |
| II. Product truth and scope | Cites R-25, R-04, N-01, N-03, N-08 and ADR 0008/0017; within #35; Mac and Watch out of scope | Pass |
| III. Approval gates | Spec accepted with D1–D3 on 2027-01-01; this plan, P1 and P2 await approval; implementation needs its own | Pass |
| IV. Evidence over claims | Verification row per FR and SC; by-hand steps named | Pass |
| V. Git and tracker boundaries | Branch from the hook (after a renumbering rerun); work staged, uncommitted | Pass |
| VI. Specs are not releases | Unreleased entry only; no persisted format change to call out | Pass |
| Product constraints | Offline, opt-in, no data leaves the device; the recovery message gets clearer | Pass |
| Architecture boundaries | Counting and due rules in Rust; notifications, preferences and navigation in Swift; binding change checked from Rust and Swift | Pass |
| Security and data | No training data in notifications or the device record; the encrypted store unchanged; device record documented in SECURITY.md | Pass |
| Implementation and quality | Typed errors reused; no force unwraps; no schema change | Pass |
| CI and release | New UI test in `REQUIRED_NATIVE_TESTS`; `ROOK_TEST_NOTIFICATIONS` covered by the Release scan | Pass |

Re-check after Phase 1 design: unchanged, all pass.

## Project Structure

### Documentation (this feature)

```text
specs/015-backup-reminders/
├── spec.md
├── plan.md              # this file
├── research.md          # Phase 0
├── data-model.md        # Phase 1
├── quickstart.md        # Phase 1
├── contracts/
│   ├── engine-reminders.md   # UniFFI additions
│   └── settings-backups.md   # Settings rows, the reminder, identifiers
├── checklists/requirements.md
└── tasks.md             # /speckit-tasks, not created here
```

### Source Code (repository root)

```text
crates/rook-core/src/reminders.rs          # new: workouts since an instant, due instant, cadences
crates/rook-core/src/lib.rs                # pub mod reminders
crates/rook-ffi/src/lib.rs                 # BackupCadence, workouts_since, backup_reminder_due
apple/Rook/BackupReminders.swift           # new: device record, scheduler, notification center
                                           #      protocol and system/test implementations
apple/Rook/BackupsSettings.swift           # Backups section (P1), record a confirmed save
apple/Rook/AppModel.swift                  # rebuild after events (research R4); record restores
apple/Rook/RookApp.swift                   # notification delegate; tab selection and backup path
apple/RookRecoveryTests/BackupReminderTests.swift  # new: scheduler with a fake center and clock
apple/RookKit/Tests/RookKitTests/EngineTests.swift # the new bindings
apple/RookUITests/RookUITests.swift        # new Settings and nudge UI tests
apple/Rook/TestFixtures.swift              # a Debug fixture with two finished workouts, if none fits
apple/RookAccessibilityUITests/            # Settings audit pair
scripts/ci-policy.py                       # REQUIRED_NATIVE_TESTS entry
PRODUCT.md, SECURITY.md, CHANGELOG.md
```

**Structure Decision**: The existing layout: rules in `rook-core`, the boundary in `rook-ffi`,
the platform (preferences, notifications, navigation) in `apple/Rook`. No `rook-db` change: the
count reads the archive the engine already loads.

## Complexity Tracking

None: no constitution violations.

## Architecture decisions

- **Plan decision P1: where the backup rows go**. Rendered mockups were shown with this plan.
  - **Options**: A: add Last backup, Backup reminders and Remind me to today's "Your data"
    section, above the exports. Least change; the section grows to eight rows. B: a new
    "Backups" section (Last backup, Create, Restore, reminders) above a shorter "Your data"
    (exports and imports), with the recovery footer under Backups. Each section reads as one
    job.
  - **Recommendation**: B.
  - **Status**: Decided 2027-01-01: B (the recommendation)
- **Plan decision P2: where the device record lives** (research R1).
  - **Options**: A: the app's preferences (`UserDefaults`), tied to the open library's ID, as
    collapsed folders already are (spec 007). Survives restores, which make a new library;
    holds dates and a setting only. B: a table in the library: encrypted, but lost at every
    restore, so D3 can't hold. C: the Keychain: meant for secrets, adds failure modes.
  - **Recommendation**: A.
  - **Status**: Decided 2027-01-01: A (the recommendation)
- No new ADR: notification privacy follows ADR 0008; no format changes.

## Data, security, and recovery design *(mandatory)*

- **Migrations and compatibility**: None. No migration step, no archive version; older builds
  ignore the device record. Backups and the JSON export are unchanged.
- **Failure and interruption handling**: A save is recorded only in the exporter's success
  callback; a restore only after it completes. If rook stops before recording, the date stays
  older, which errs towards reminding. Scheduling replaces all pending reminders at once; when
  storage can't be read nothing is rebuilt and existing reminders stand. A failure to schedule
  is shown like rest-alert failures and never blocks the workout.
- **Security boundaries**: The device record holds dates, a cadence and an opaque library ID;
  no key, passphrase or training data. Notifications carry fixed text only. Only a count and an
  instant cross the Rust boundary.
- **Unchanged guarantees**: encryption at rest (N-02), the backup format and restore flow,
  rest alerts and their foreground behaviour, the active workout, every other screen except
  Settings' sections.

## Verification *(mandatory)*

| Criterion | Command or procedure | Result | Evidence |
| --- | --- | --- | --- |
| FR-001 | UI test: "None yet"; app-hosted test: date and count after a recorded save; Rust counting tests | Passed | `testBackupRemindersShowTheLastBackupAndTheirSetting` (None yet); `testABackupBelongsToItsLibraryAndARestoreIsRecordedAsOne`; Rust `workouts_since_count_finished_workouts_by_when_they_arrived`. The date and count after a real save: quickstart 3.2, pending |
| FR-002 | App-hosted tests: save recorded only on success; cancel and failure record nothing; unencrypted copy never records; quickstart 3.2 | Passed | `testSavingABackupRecordsItAndACancelOrFailureDoesNot` (#184): with `ROOK_TEST_SAVE=cancel,fail,save` the app's own completion code runs; a cancel and a failure leave "None yet", a save shows today, and the saved file is an age backup. Only the system file exporter itself is skipped; `recordBackup(.saved)` is called only in its `.success` case. The unencrypted copy has no call |
| FR-003 | App-hosted test: a new record and a restored library start off; nothing scheduled (SC-001) | Passed | `testNothingIsScheduledUntilTheLifterTurnsRemindersOn`; UI test: toggle off by default. A restore never turns reminders on: `record(_:library:at:)` changes only the backup fields, so a restore onto a new phone starts off, and a choice already made on this phone stays (the device record, D2 = A) |
| FR-004 | UI test turns reminders on and picks a cadence; accessibility audits of Settings | Passed | UI test turns reminders on (Monthly preselected) and picks Weekly; both backup-settings audits pass |
| FR-005 | Rust due tests; app-hosted test: scheduled only with workouts waiting | Passed | Rust `a_reminder_is_due_a_cadence_after_the_anchor_only_with_workouts_waiting`; `testNoReminderWithNothingWaitingSoABackupClearsThem`; `testThreeRemindersAtTenOClockOneCadenceApartWhileWorkoutsWait` |
| FR-006 | App-hosted test: every scheduled request has the fixed title and body (SC-004) | Passed | `testTheReminderTextIsFixedAndHoldsNoTrainingData` |
| FR-007 | Quickstart 3.3 (tap opens Create encrypted backup); review of the delegate | Passed | `testATappedBackupReminderOpensCreateEncryptedBackup` (#184): the simulator delivers a real reminder (`ROOK_TEST_REMINDER_AFTER`), the test taps its banner in SpringBoard, and Create encrypted backup opens. It found a crash on tap, fixed in #184 (Revisions). Lock Screen delivery on hardware stays by hand |
| FR-008 | App-hosted tests: a save clears and restarts; turning off removes all | Passed | `testNoReminderWithNothingWaitingSoABackupClearsThem` (a save leaves nothing waiting, so nothing is scheduled); `testTurningRemindersOnAsksOnceStartsTheCadenceAndTurningThemOffRemovesThem` |
| FR-009 | App-hosted test: a workout start removes, its end reschedules at the next 10:00 (SC-007) | Passed | `testAWorkoutInProgressHoldsRemindersUntilTheNextTenOClockAfterIt` |
| FR-010 | UI test with `ROOK_TEST_NOTIFICATIONS=denied` shows the status row and keeps the choice; quickstart 3.4 | Passed | UI test with `ROOK_TEST_NOTIFICATIONS=denied` (status row, choice stays on); `testTurningRemindersOnAsksOnceStartsTheCadenceAndTurningThemOffRemovesThem` (asks once when undecided, not when denied). Quickstart 3.4 pending |
| FR-011 | App-hosted test: three occurrences one cadence apart, at most one a day | Passed | `testThreeRemindersAtTenOClockOneCadenceApartWhileWorkoutsWait`; `testAReminderOverdueComesAtTheNextTenOClockAndNeverTwiceADay` |
| FR-012 | Review: no network code; quickstart 3.8 (airplane mode) | Review passed; by hand pending | No `URLSession`, `Network`, `http` or socket use in `reminders.rs`, `BackupReminders.swift`, `BackupsSettings.swift` or the added lines of `AppModel.swift`, `RookApp.swift`, `Storage.swift` and `rook-ffi`; triggers are local `UNCalendarNotificationTrigger`s. Quickstart 3.8 pending |
| FR-013 | App-hosted tests: record survives a restore with the new library's ID; another library's record reads as none; Settings says Restored (D3) | Passed | `testABackupBelongsToItsLibraryAndARestoreIsRecordedAsOne` (restored with the new library's ID; another library reads as none); `LastBackupRow` shows "Restored *date*" |
| FR-014 | Review: no `print`/`Logger` of the record or counts | Review passed | No `print`, `Logger`, `os_log`, `NSLog`, `println` or `tracing` in the new files or the added lines |
| FR-015 | UI test: nudge after the third finished workout on an empty library; each choice's effect; app-hosted test of the conditions (no backup, reminders off, three finished) | Passed | `testBackupNudgeAppearsOnceAfterTheThirdWorkout` (Remind me monthly turns reminders on at Monthly); `testTheNudgeIsDueOnceAfterThreeFinishedWorkoutsWithNoBackupAndRemindersOff`. Back up now: quickstart, pending |
| FR-016 | App-hosted and UI tests: shown once, whatever is chosen; not after a backup, a restore, or with reminders on | Passed | `testTheNudgeIsDueOnceAfterThreeFinishedWorkoutsWithNoBackupAndRemindersOff` (not after a save, a restore, with reminders on, or once shown); UI test: no nudge after another workout |
| SC-001 | App-hosted test: default record schedules nothing | Passed | `testNothingIsScheduledUntilTheLifterTurnsRemindersOn` |
| SC-002 | Quickstart 3.1 | Pending | Quickstart 3.1 by hand. The UI test reaches the toggle and cadence in three taps after opening Settings |
| SC-003 | App-hosted tests with a fixed clock, each cadence, with and without waiting workouts | Passed | Fixed-clock tests: `testThreeRemindersAtTenOClockOneCadenceApartWhileWorkoutsWait` (each cadence), `testNoReminderWithNothingWaitingSoABackupClearsThem` |
| SC-004 | App-hosted test (FR-006) | Passed | `testTheReminderTextIsFixedAndHoldsNoTrainingData` |
| SC-005 | App-hosted test: after a recorded save, count 0 and nothing pending | Passed | `testNoReminderWithNothingWaitingSoABackupClearsThem`; `testSavingABackupRecordsItAndACancelOrFailureDoesNot` (today, no workouts since; one finished workout then shows "1 workout since") |
| SC-006 | App-hosted test: a cancelled or failed save leaves the record unchanged | Passed | `testSavingABackupRecordsItAndACancelOrFailureDoesNot` (#184) |
| SC-007 | App-hosted test (FR-009) | Passed | `testAWorkoutInProgressHoldsRemindersUntilTheNextTenOClockAfterIt` |
| SC-008 | UI test and app-hosted tests (FR-015, FR-016) | Passed | As FR-015 and FR-016 |
| Checks | `bash scripts/check-rust.sh`; `bash scripts/check-repository.sh`; `SIMULATOR_UDID=5CC1ECE4-93D4-4E75-8DAE-BD7DB9A81EC9 bash scripts/check-apple.sh` | Passed | Native suite: 95 tests without skips, all required identities; app-hosted `BackupReminderTests` 11 tests; RookKit 13 tests |
| Accessibility | `SIMULATOR_UDID=5CC1ECE4-93D4-4E75-8DAE-BD7DB9A81EC9 bash scripts/check-accessibility.sh` | Backup audits passed; suite failed on #172 | Both backup-settings audits pass (and again after the final fixes, run alone). `testUnencryptedExportScreensAtAccessibilityTextSize` fails with "Text clipped" on Export: #172's fix was never merged (PR #183 carried a different branch). Not caused by this spec |
| Type-check | `xcodebuild build … OTHER_SWIFT_FLAGS='$(inherited) -Xfrontend -warn-long-expression-type-checking=150'` | Passed | No warnings |
| Test order | — | Noted | The Rust tests were written with the rules; the app-hosted, UI and audit tests were written alongside or after the Swift code, not seen failing first |

## Revisions

- 2027-01-01, #184 (after implementation): a UI test that taps a real reminder found that rook
  stopped when a reminder was tapped: `NotificationRouter` used the async delegate methods, so
  the system's completion handler ran off the main thread and UIKit aborted. It now uses the
  completion-handler methods. The by-hand quickstart steps 3.2 and 3.3 are now covered by UI
  tests on the simulator; Lock Screen delivery and airplane mode stay by hand.
- 2027-01-01, implementation notes: the Backups section's `navigationDestination` is on the
  Settings Form, because on the Section it collapsed the section into one row (seen in the
  captures; it had also caused a Dynamic Type audit finding on Restore). The Last backup value
  and its "*n* workouts since" use `RookColor.secondary`: the system default measured 3.4:1.
  The nudge's UI test uses the existing `exercise-history` fixture, so no fixture was added.
  Moving Create and Restore out of Your data removed that section's old recovery footer; the
  Backups footer carries the key's recovery note. No scope change.
- 2027-01-01, after `/speckit-analyze` (approved by the maintainer): the nudge appears once the
  workout has closed and any save-as-routine offer and its confirmation are gone (spec FR-015,
  US4; research R10; T019); the backup record's description includes restores; quickstart
  gains an airplane-mode step; TV01 names the FR-012 and FR-014 reviews; the file list names
  `TestFixtures.swift`. Scope unchanged.
- 2027-01-01, while approving the plan: the maintainer found weekly reminders excessive and
  chose Monthly as the starting cadence and a one-time nudge after the first workouts (spec
  revision, User Story 4; research R10; data model `nudge_shown`; contract "The one-time
  nudge"; mockup shown). The nudge's details were approved when the maintainer proceeded to
  `/speckit-tasks`.

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2027-01-01 | Plan | Maintainer accepted the plan with P1 = B and P2 = A, and asked for fewer reminders than weekly repeats (clarification pending). Implementation not yet authorized. |
| 2027-01-01 | Plan revision | The maintainer proceeded to `/speckit-tasks` with the Monthly and nudge revision, taken as approval. Implementation not yet authorized. |
| 2027-01-01 | Implementation | Maintainer authorized implementation by running `/speckit-implement`. |
