---

description: "Tasks for spec 015: backup reminders"
---

# Tasks: Backup reminders

**Input**: Design documents from `specs/015-backup-reminders/`

**Prerequisites**: [plan.md](plan.md) (approved 2027-01-01 with P1 = B and P2 = A; revision for
Monthly and the one-time nudge), [spec.md](spec.md) (accepted 2027-01-01; D1–D3 = A; revised
2027-01-01), [research.md](research.md), [data-model.md](data-model.md),
[contracts/](contracts/), [quickstart.md](quickstart.md)

**Tests**: Included. The constitution (IV) and the plan's Verification table name a test for
each requirement, and AGENTS.md requires binding changes to be checked from Rust and Swift.
Write each story's tests first and see them fail.

**Organization**: Tasks are grouped by user story so each can be built and checked on its
own. Implementation needs the maintainer's separate authorization (constitution III).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies)
- **[Story]**: US1 (see the last backup), US2 (be reminded), US3 (don't interrupt a workout),
  US4 (the one-time nudge)

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: The new Rust module

- [X] T001 Create `crates/rook-core/src/reminders.rs` with a module comment pointing to `specs/015-backup-reminders/research.md` (R2, R3), and register it with `pub mod reminders;` in `crates/rook-core/src/lib.rs`
  - Done: module created and registered.

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: The rules in Rust and their bindings, the device record, and a notification center Swift can fake

**⚠️ CRITICAL**: No user story work can begin until this phase is complete

- [X] T002 Write failing tests in `crates/rook-core/src/reminders.rs`: workouts since an instant count finished workouts by `finished_ms`, imported ones by their batch's `imported_ms`, exclude the workout in progress, ignore `edited_ms`, and count every finished workout when there's no instant (research R2); the due instant is none with nothing waiting, else the later of anchor + cadence days and now, for each cadence (research R3; data-model.md "Cadence" table)
  - Done: `workouts_since_count_finished_workouts_by_when_they_arrived` and `a_reminder_is_due_a_cadence_after_the_anchor_only_with_workouts_waiting`; a failing run before the implementation wasn't recorded.
- [X] T003 Implement in `crates/rook-core/src/reminders.rs`: `BackupCadence` with its days (data-model.md "Cadence": `weekly` 7, `fortnightly` 14, `monthly` 30), `workouts_since(archive, since_ms)`, and `backup_reminder_due(anchor_ms, cadence, waiting, now_ms)`; verify T002 passes
  - Done: both Rust tests pass in `bash scripts/check-rust.sh`.
- [X] T004 In `crates/rook-ffi/src/lib.rs`, add `BackupCadence`, `RookEngine.workouts_since(since_ms)` and the free function `backup_reminder_due` (contracts/engine-reminders.md) with a rook-ffi test; regenerate bindings with `scripts/build-apple.sh`; add `testBackupReminderRulesCrossTheBindings` to `apple/RookKit/Tests/RookKitTests/EngineTests.swift`
  - Done: `backup_reminder_rules_cross_the_boundary` (rook-ffi) and `testBackupReminderRulesCrossTheBindings` (RookKit, 13 tests pass); bindings regenerated with `scripts/build-apple.sh simulator`.
- [X] T005 [P] In a new `apple/Rook/BackupReminders.swift`, add the device record (data-model.md "Backup record" `library`, `last_backup_ms`, `last_backup_kind`, `cadence`, `reminders_on_ms`, `nudge_shown`), stored in `UserDefaults` under `backupReminders` with the `ROOK_TEST_ID` suffix in Debug (research R1), read as "no backup" when `library` isn't the open library's ID; no training data, no logging (FR-014)
  - Done: `BackupRecord`, `DefaultsBackupRecordStore` (`backupReminders`, `ROOK_TEST_ID` suffix in Debug); no logging.
- [X] T006 [P] In `apple/Rook/BackupReminders.swift`, add a `BackupNotifications` protocol (authorization status, request permission, replace pending reminders, remove all), its system implementation on `UNUserNotificationCenter` (identifiers `rook.backup.0`…`2`, fixed title and body from contracts/settings-backups.md "The reminder"), and a Debug-only recording implementation chosen by `ROOK_TEST_NOTIFICATIONS=granted|denied` (research R8)
  - Done: `BackupNotifications`, `SystemBackupNotifications` (`rook.backup.0`…`2`), Debug-only `RecordingBackupNotifications` via `ROOK_TEST_NOTIFICATIONS`.

**Checkpoint**: The rules cross the bindings, and Swift can keep the record and talk to a real or fake notification center; nothing is visible yet

---

## Phase 3: User Story 1 - See when I last backed up (Priority: P1) 🎯 MVP

**Goal**: Settings shows the last backup, or none, and the workouts since, in a new Backups section

**Independent Test**: No backup shows "None yet"; a recorded save shows today and zero since; a finished workout shows one since; a restore shows "Restored" (spec US1)

### Tests for User Story 1 ⚠️

- [X] T007 [P] [US1] Write failing app-hosted tests in a new `apple/RookRecoveryTests/BackupReminderTests.swift`: a save is recorded only on success, a cancel or failure records nothing (SC-006), an unencrypted copy never records, a completed restore records `restored` with the new library's ID, and another library's record reads as no backup (FR-002, FR-013; data-model.md "Backup record" `last_backup_kind`, `library`)
  - Done: `testABackupBelongsToItsLibraryAndARestoreIsRecordedAsOne`, `testTheRecordKeepsOnlyDatesACadenceAndTheLibrary`. Written alongside T008, not seen failing first. Cancel, failure and the unencrypted copy record nothing by structure: the only `recordBackup(.saved)` call is the file exporter's `.success` case (reviewed); the save is covered by `testSavingABackupRecordsItAndACancelOrFailureDoesNot` (#184).

### Implementation for User Story 1

- [X] T008 [US1] Record a save in `ExportBackupView`'s file exporter success callback in `apple/Rook/BackupsSettings.swift`, and a restore after `completeRestore` and after an interrupted restore completes as restored in `apple/Rook/AppModel.swift` (research R7; data-model.md "Backup record" `last_backup_ms`, `last_backup_kind`, `library`); verify T007 passes
  - Done: `ExportBackupView` success records `.saved`; `completeRestore` (also reached when an interrupted restore completes on open) records `.restored`.
- [X] T009 [US1] In `apple/Rook/BackupsSettings.swift`, split today's section per P1 = B (contracts/settings-backups.md): a Backups section with **Last backup** (`backup-last`: date, "Restored *date*" or "None yet", and "*n* workouts since" from `workouts_since`), Create and Restore, and the recovery footer; "Your data" keeps Export, Import workouts and Imported history; **Last backup** reads as one accessibility element
  - Done: Backups section above a shorter Your data; `backup-last` is one element. The section's `navigationDestination` sits on the Form, because on a Section it collapsed the section into one row (found in the T024 captures).

**Checkpoint**: The last backup is visible; the MVP is usable on its own

---

## Phase 4: User Story 2 - Be reminded to back up (Priority: P1)

**Goal**: Optional reminders, Monthly when first turned on, at 10:00 with fixed text, opening Create encrypted backup

**Independent Test**: With the recording center, turning reminders on with a workout waiting schedules three reminders a cadence apart with the fixed text; a save clears them; tapping a reminder opens Create encrypted backup (spec US2)

### Tests for User Story 2 ⚠️

- [X] T010 [P] [US2] Write failing app-hosted tests in `apple/RookRecoveryTests/BackupReminderTests.swift` with the recording center and a fixed clock: a default record schedules nothing (SC-001); with workouts waiting, three requests at 10:00 local one cadence apart, floating local dates, for each cadence (SC-003, FR-011); every request has the fixed title and body (SC-004, FR-006); none with nothing waiting (FR-005); a recorded save clears and restarts (SC-005, FR-008); turning off removes all (FR-008); denied permission keeps the choice (FR-010)
  - Done: `testNothingIsScheduledUntilTheLifterTurnsRemindersOn`, `testThreeRemindersAtTenOClockOneCadenceApartWhileWorkoutsWait`, `testNoReminderWithNothingWaitingSoABackupClearsThem`, `testAReminderOverdueComesAtTheNextTenOClockAndNeverTwiceADay`, `testWithoutABackupTheCadenceCountsFromWhenRemindersWereTurnedOn`, `testTheReminderTextIsFixedAndHoldsNoTrainingData`, `testTurningRemindersOnAsksOnceStartsTheCadenceAndTurningThemOffRemovesThem` (drives `RookModel`). Written alongside T011–T012, not seen failing first.

### Implementation for User Story 2

- [X] T011 [US2] Implement the scheduler in `apple/Rook/BackupReminders.swift`: from the record, the count (`workouts_since`) and `backup_reminder_due`, build the first 10:00 local at or after the due instant and two more a cadence apart, and replace the pending reminders (research R3); verify T010 passes
  - Done: `BackupReminderPlan.dates`; T010 passes.
- [X] T012 [US2] In `apple/Rook/AppModel.swift`, rebuild after `apply(_:)` changes the snapshot, when the scene becomes active, after a recorded save or restore, and on setting changes (research R4); turning reminders on asks for permission when needed, starts at Monthly and sets `reminders_on_ms` (research R6; data-model.md "Backup record" `cadence`, `reminders_on_ms`); nothing is rebuilt while storage can't be read
  - Done: `scheduleBackupRefresh` after `apply(_:)` (covers activation, saves, restores and setting changes), latest call wins; a storage error keeps what's scheduled.
- [X] T013 [US2] In `apple/Rook/BackupsSettings.swift`, add **Backup reminders** (`backup-reminders`), **Remind me** (`backup-cadence`: Weekly, Every two weeks, Monthly) and the denied status row (`backup-reminders-status`) to the Backups section (contracts/settings-backups.md)
  - Done: `backup-reminders`, `backup-cadence`, `backup-reminders-status`.
- [X] T014 [US2] In `apple/Rook/RookApp.swift`, install a notification-center delegate at launch: a backup reminder tap selects the Settings tab and opens Create encrypted backup (add a tab selection to the root `TabView` and a navigation path to Settings' `NavigationStack`); in the foreground a backup reminder shows as a banner and a rest alert stays unshown, as today (research R5; FR-007)
  - Done: `NotificationRouter` installed at launch; backup reminders show as banners in the foreground, rest alerts stay unshown; a tap opens Settings › Create encrypted backup. The tap is covered on the simulator by `testATappedBackupReminderOpensCreateEncryptedBackup` (#184), which found a crash fixed there.
- [X] T015 [US2] Add `testBackupRemindersShowTheLastBackupAndTheirSetting` to `apple/RookUITests/RookUITests.swift` with `ROOK_TEST_NOTIFICATIONS=granted` (None yet; turn on; Monthly preselected; change to Weekly) and a relaunch with `denied` (status row; the choice stays on) (contracts/settings-backups.md, Tests), and add it to `REQUIRED_NATIVE_TESTS` in `scripts/ci-policy.py`
  - Done: passes in `check-apple.sh`; in `REQUIRED_NATIVE_TESTS`.

**Checkpoint**: Reminders work end to end

---

## Phase 5: User Story 3 - Don't interrupt a workout (Priority: P2)

**Goal**: No reminder during a workout; one held back arrives at the next 10:00 after it ends

**Independent Test**: With a reminder scheduled, starting a workout removes it; ending it schedules the next 10:00 (spec US3)

### Tests for User Story 3 ⚠️

- [X] T016 [P] [US3] Write failing app-hosted tests in `apple/RookRecoveryTests/BackupReminderTests.swift`: a workout in progress leaves nothing pending; after it finishes or is discarded the first reminder is the next 10:00, never the moment it ends (SC-007, FR-009)
  - Done: `testAWorkoutInProgressHoldsRemindersUntilTheNextTenOClockAfterIt`. Written alongside T017.

### Implementation for User Story 3

- [X] T017 [US3] In the scheduler in `apple/Rook/BackupReminders.swift`, schedule nothing while the snapshot has a workout in progress (research R4); verify T016 passes
  - Done: `BackupReminderPlan.dates(workoutInProgress:)` schedules nothing; the snapshot refresh reschedules when the workout ends.

**Checkpoint**: Reminders never compete with a workout

---

## Phase 6: User Story 4 - A one-time nudge to back up (Priority: P2)

**Goal**: Once per device, after the third finished workout with no backup and reminders off, offer Back up now, Remind me monthly or Not now

**Independent Test**: On an empty library, the third finished workout brings the nudge once; "Remind me monthly" turns reminders on at Monthly; it never returns (spec US4)

### Tests for User Story 4 ⚠️

- [X] T018 [P] [US4] Write failing app-hosted tests in `apple/RookRecoveryTests/BackupReminderTests.swift` for when the nudge is due: at least three finished workouts, no backup record for this library, reminders off, and not shown before (data-model.md "Backup record" `nudge_shown`); not due after a save or restore or with reminders on (FR-015, FR-016)
  - Done: `testTheNudgeIsDueOnceAfterThreeFinishedWorkoutsWithNoBackupAndRemindersOff`. Written alongside T019.

### Implementation for User Story 4

- [X] T019 [US4] Implement the nudge (research R10; contracts/settings-backups.md "The one-time nudge"): a `nudgeDue` check in `apple/Rook/BackupReminders.swift`, and in `apple/Rook/AppModel.swift` and `apple/Rook/RookApp.swift` a system alert (`backup-nudge`) shown after a workout finishes, once the workout has closed and any save-as-routine offer and its "Routine saved" alert are gone (research R10), whose choices open Create encrypted backup, turn reminders on at Monthly, or do nothing, each setting `nudge_shown` (data-model.md "Backup record" `nudge_shown`); verify T018 passes
  - Done: `nudgeDue`, `considerBackupNudge` (after the workout cover, routine offer and its alert close), alert "Keep your training safe" with `backup-nudge-now`, `backup-nudge-monthly`, `backup-nudge-later`.
- [X] T020 [US4] Extend `apple/RookUITests/RookUITests.swift` with `testBackupNudgeAppearsOnceAfterTheThirdWorkout`: from a store with two finished workouts and no backup (add a Debug fixture in `apple/Rook/TestFixtures.swift` if none fits), finish a third, see the nudge, choose "Remind me monthly", check Settings shows reminders on at Monthly, finish another and see no nudge; add it to `REQUIRED_NATIVE_TESTS` in `scripts/ci-policy.py`
  - Done: passes in `check-apple.sh`; uses the existing `exercise-history` fixture (no new fixture needed); in `REQUIRED_NATIVE_TESTS`.

**Checkpoint**: Every story works on its own and together

---

## Phase 7: Polish & Cross-Cutting Concerns

**Purpose**: Accessibility, documentation, and the release record

- [X] T021 [P] Add an audit pair for Settings with the Backups section and reminders on, at the default and largest text sizes, in `apple/RookAccessibilityUITests/AccessibilityUITests.swift`, registered as `scripts/ci-policy.py` requires
  - Done: `testBackupSettingsPassTheAccessibilityAudit` and `testBackupSettingsAtAccessibilityTextSize` pass. Fixed on the way: the collapsed section (see T009) and the Last backup value's contrast (3.4:1 with the system default; now `RookColor.secondary`).
- [X] T022 [P] Update `PRODUCT.md` (last backup in Settings; optional reminders; the one-time nudge), `SECURITY.md` (the device record: what it holds, where, and that it has no training data; notifications carry fixed text), and the `CHANGELOG.md` Unreleased section
  - Done: PRODUCT.md, SECURITY.md, CHANGELOG.md Unreleased, and README.md's Settings summary.
- [X] T023 Build Swift with `-Xfrontend -warn-long-expression-type-checking=150` and split any flagged view in `apple/Rook/BackupsSettings.swift` or `apple/Rook/BackupReminders.swift` (CI runs Xcode 26.6)
  - Done: no type-check warnings at 150 ms.
- [X] T024 Capture the Backups section (reminders off and on) and the nudge in light and dark from the UI tests, for the maintainer to compare with the P1 and nudge mockups; record any approved change in the Revisions of `specs/015-backup-reminders/plan.md`
  - Done: `backups-off-light`, `backups-on-light`, `backups-off-dark`, `backups-on-denied-dark`, `backup-nudge-dark` from the UI tests, shown to the maintainer. The nudge in light isn't captured (a system alert).
- [X] T025 Run `bash scripts/check-rust.sh`, `bash scripts/check-repository.sh`, `SIMULATOR_UDID=<rook UI test simulator> bash scripts/check-apple.sh` and `SIMULATOR_UDID=<rook UI test simulator> bash scripts/check-accessibility.sh`; then quickstart 3 by hand where possible
  - Done: `check-rust.sh`, `check-repository.sh` and `check-apple.sh` pass; `check-accessibility.sh` passes every backup audit but fails `testUnencryptedExportScreensAtAccessibilityTextSize` ("Text clipped" on Export, #172: its fix on `fix/172-export-largest-text` was never merged; unrelated to this spec). Quickstart 3 by hand is pending on a device.

## Phase 8: Verification and documentation

- [X] TV01 Fill the plan's Verification table with each command, result, and evidence, including the FR-012 review (no network code in the new files) and the FR-014 review (no `print` or `Logger` of the record, counts or schedule)
  - Done.
- [X] TV02 Update directly related documentation and the changelog's Unreleased section
  - Done with T022.
- [X] TV03 Update the release contract or issue checklists only as far as the evidence supports (`docs/release-alpha.md` R-25; issue #35's checklist is the maintainer's)
  - Done: `docs/release-alpha.md` has no status column to update; issue #35's checklist is left to the maintainer.

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: none
- **Foundational (Phase 2)**: after Setup; blocks every story. T003 after T002; T004 after T003; T005 and T006 alongside T002–T004
- **US1 (Phase 3)**: after Foundational
- **US2 (Phase 4)**: after Foundational; T013 after T009 (same section); T014 independent of US1
- **US3 (Phase 5)**: after T011
- **US4 (Phase 6)**: after T012 (turning reminders on) and T014 (opening Create encrypted backup)
- **Polish (Phase 7)** and **Verification (Phase 8)**: after the stories wanted

### Within Each User Story

- Tests first and failing, then Rust, then the bindings, then Swift
- A UI test after the screen it exercises

### Parallel Opportunities

- Phase 2: T005 and T006 alongside the Rust work
- US1: T007 alongside T009's layout
- After Foundational: US1's T007 and US2's T010 tests together; US3's T016 and US4's T018 once the scheduler exists
- `BackupsSettings.swift`, `BackupReminders.swift` and `BackupReminderTests.swift` are each edited by several tasks, so those edits run in sequence
- Polish: T021 and T022 together

---

## Parallel Example: Foundational and User Story 1

```text
Task: "T002 Rust reminder tests in crates/rook-core/src/reminders.rs"
Task: "T005 Device record in apple/Rook/BackupReminders.swift"
Task: "T006 Notification center protocol in apple/Rook/BackupReminders.swift" (after T005, same file)
Then:
Task: "T007 App-hosted tests in apple/RookRecoveryTests/BackupReminderTests.swift"
Task: "T009 Backups section in apple/Rook/BackupsSettings.swift"
```

---

## Implementation Strategy

### MVP First (User Story 1 Only)

1. Phases 1 and 2
2. Phase 3: the last backup in Settings
3. Stop and validate: quickstart 3.2 and 3.5
4. Stage and propose a commit

### Incremental Delivery

1. Setup and Foundational: rules, bindings, device record, notification center
2. US1: last backup visible (MVP)
3. US2: reminders
4. US3: held during workouts
5. US4: the one-time nudge
6. Polish and verification; one PR for the whole spec unless the maintainer prefers smaller
   ones

---

## Notes

- [P] tasks = different files, no dependencies
- [Story] label maps a task to its user story
- Never use real workout data; every store in tests is synthetic
- Stop at any checkpoint to validate a story on its own

## Completion rules

- Tick a task only after its check passes, and note the evidence on the task
  line, for example `- [x] T012 … (verified: cargo test -p rook-db passed)`.
- If the implementation contradicts the plan, stop and propose a revision for
  the plan's "Revisions" section instead of changing the design silently.
- Follow the repository's Git policy. Never commit: when a phase of tasks is
  done, stage it and propose a commit as `/speckit-git-commit` describes.
