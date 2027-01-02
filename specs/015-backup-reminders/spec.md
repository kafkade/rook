# Feature Specification: Backup reminders

**Feature Branch**: `015-backup-reminders`

**Created**: 2027-01-01

**Status**: Accepted 2027-01-01

**Input**: User description: issue #35 "Backup reminders" (Alpha step 21, release requirement R-25). rook's database key lives only on this device, so losing the phone loses the data unless an encrypted backup exists. Offer an optional local reminder to create an encrypted backup, and show the last backup date in Settings. Local notification only, with no workout content in it. Acceptance: configurable cadence; last-backup date visible; off by default until the lifter chooses.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - See when I last backed up (Priority: P1)

The lifter opens Settings › Your data and sees when they last made an encrypted backup, or that they never have, and how many workouts they've finished since. They don't have to remember whether their history is protected.

**Why this priority**: It's the acceptance criterion every lifter benefits from, whether or not they turn reminders on, and it makes the risk of a device-only key visible (SECURITY.md, recovery boundaries).

**Independent Test**: Starting from a library with no backup, check that Settings says no backup has been made; create an encrypted backup and save it; check that Settings shows today's date and no workouts since; finish a workout and check that it shows one workout since.

**Acceptance Scenarios**:

1. **Given** no encrypted backup has ever been saved from this library, **When** the lifter opens Settings › Your data, **Then** it says no backup has been made yet.
2. **Given** the lifter creates an encrypted backup, **When** the file is saved, **Then** Settings shows that date as the last backup and zero workouts since.
3. **Given** the lifter starts a backup but cancels before the file is saved, or saving fails, **When** they return to Settings, **Then** the last backup date is unchanged.
4. **Given** a last backup date, **When** the lifter finishes workouts afterwards, **Then** Settings shows how many finished workouts aren't in a backup yet.
5. **Given** the lifter restored their data from an encrypted backup, **When** they open Settings, **Then** it reflects that the restored data came from a backup, as D3 decides, rather than saying no backup was ever made.

---

### User Story 2 - Be reminded to back up (Priority: P1)

The lifter turns on backup reminders and chooses how often. When a backup is due and they have finished workouts that aren't in a backup, rook reminds them with a local notification that says nothing about their training. Tapping it opens the encrypted backup screen.

**Why this priority**: It's the feature's purpose: most data loss happens because nobody remembered to back up.

**Independent Test**: Turn reminders on with a cadence, grant notification permission, finish a workout, move the clock past the cadence, and check that exactly one reminder is scheduled, its text has no workout content, and tapping it opens Create encrypted backup. Then save a backup and check that the pending reminder is cleared.

**Acceptance Scenarios**:

1. **Given** a new or existing library, **When** the lifter has never changed the setting, **Then** backup reminders are off and no reminder is ever scheduled.
2. **Given** reminders are off, **When** the lifter turns them on and chooses a cadence as D1 decides, **Then** rook asks for notification permission if it doesn't have it, and the chosen cadence is saved.
3. **Given** reminders are on, **When** the cadence has passed since the last backup and at least one workout has been finished since, **Then** one local notification reminds the lifter to back up; with no workouts since, no reminder is sent.
4. **Given** a reminder is due, **When** it is delivered, **Then** its title and text mention only backing up rook, with no exercise, weight, date of a workout, count of workouts, or any other training detail, whether or not the phone is locked.
5. **Given** a reminder was delivered, **When** the lifter taps it, **Then** rook opens Create encrypted backup.
6. **Given** reminders are on, **When** the lifter saves an encrypted backup, **Then** any pending reminder is cleared and the next one counts from that backup.
7. **Given** notification permission is denied, **When** the lifter turns reminders on or opens Settings with them on, **Then** rook says reminders can't be delivered and how to allow notifications, and the last backup date stays visible.
8. **Given** reminders are on, **When** the lifter turns them off, **Then** every pending reminder is removed.

---

### User Story 3 - Don't interrupt a workout (Priority: P2)

A reminder that falls due while the lifter is in the middle of a workout waits until the workout is finished or discarded, so backup prompts never compete with rest timers and set logging.

**Why this priority**: It protects the core workout flow, but reminders are usable without it.

**Independent Test**: With reminders on and one due, start a workout before the reminder's time, and check that no reminder is delivered during it and that one is delivered after it ends.

**Acceptance Scenarios**:

1. **Given** a workout is in progress, **When** a reminder falls due, **Then** it isn't delivered until the workout is finished or discarded.
2. **Given** the workout ends, **When** a reminder was held back, **Then** it is delivered later at the normal reminder time, not the instant the workout ends.

---

### User Story 4 - A one-time nudge to back up (Priority: P2)

A new lifter may not know their workouts live only on this phone. After their third finished workout, if no backup exists and reminders are off, rook asks once whether they'd like to back up now or be reminded monthly, then never asks again; from then on the interval is theirs to set in Settings.

**Why this priority**: It reaches lifters who never open Settings, without turning anything on for them. Reminders work without it.

**Independent Test**: With a library with no backup and reminders off, finish three workouts and check that the nudge appears once after the third, with its three choices; choose one and check it never appears again, even after more workouts.

**Acceptance Scenarios**:

1. **Given** no backup on this library and reminders off, **When** the lifter finishes their third workout (counting imported ones) and the workout has closed, along with any offer to save it as a routine and that offer's confirmation, **Then** rook shows the nudge once, never during a workout.
2. **Given** the nudge, **When** the lifter chooses "Back up now", **Then** Create encrypted backup opens.
3. **Given** the nudge, **When** the lifter chooses "Remind me monthly", **Then** reminders turn on at Monthly and rook asks for notification permission if it doesn't have it.
4. **Given** the nudge, **When** the lifter chooses "Not now", **Then** nothing is turned on.
5. **Given** the nudge was shown once on this device, whatever was chosen, **When** more workouts are finished, **Then** it never appears again.
6. **Given** a backup exists on this library, or reminders are already on, **When** the third workout is finished, **Then** no nudge appears.

### Edge Cases

- **Clock changes and time zones**: cadence counts calendar days on the phone's clock; moving the clock back never sends a reminder early, and crossing time zones shifts the reminder time with the local clock.
- **Several backups in a day**: the latest saved backup is the last backup.
- **A backup file saved and later deleted by the lifter**: rook can't see files outside itself; the last backup date still shows when a backup was saved. Settings and the reminder text don't promise the file still exists.
- **Unencrypted copies**: saving the unencrypted JSON or CSV copy (spec 011) isn't a backup: it can't be restored and isn't protected. It never changes the last backup date.
- **Imports**: workouts added by an import (specs 012, 014) count as workouts since the last backup, like workouts logged in rook; removing an import lowers the count.
- **Edited history**: editing or deleting a finished workout doesn't change the count of workouts since the last backup, apart from removing a workout that was counted.
- **An active workout at backup time**: a backup includes it (today's behaviour); it isn't counted as finished until it is.
- **Notifications allowed, then turned off in iPhone Settings**: rook notices the next time it opens, says reminders can't be delivered, and keeps the lifter's choice.
- **App not opened for a long time**: reminders were scheduled ahead, so one still arrives while rook is closed, as long as workouts exist that aren't in a backup.
- **Storage can't be read (locked device or an unreadable library)**: no reminder is rescheduled from unreadable data; whatever was scheduled before still stands.
- **Rest notifications**: backup reminders never replace, delay or merge with rest alerts.
- **The nudge and restores or imports**: a restored library counts as backed up (D3), so it never sees the nudge. Imported workouts count towards the three finished workouts, but the nudge only appears after the lifter finishes a workout in rook.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Settings › Your data MUST show the date of the last encrypted backup saved from this library, or that none has been made, and the number of finished workouts since then, whether or not reminders are on.
- **FR-002**: rook MUST record a backup only when the encrypted backup file has been saved successfully; a cancelled or failed save MUST NOT change the last backup date. Unencrypted copies MUST NOT count as backups.
- **FR-003**: Backup reminders MUST be off by default for every library, including libraries that exist before this feature and libraries restored from a backup, until the lifter turns them on in Settings or by choosing "Remind me monthly" in the nudge (FR-015).
- **FR-004**: The lifter MUST be able to turn reminders on or off and choose the cadence, as D1 decides, in Settings, with accessible native controls. Turning reminders on MUST start at Monthly; the lifter can change it.
- **FR-005**: When reminders are on, rook MUST remind the lifter with one local notification when the cadence has passed since the last backup (or since reminders were turned on, if no backup exists) and at least one workout has been finished since the last backup. It MUST NOT remind when no workout is waiting for a backup.
- **FR-006**: A reminder's title and text MUST contain no training data: no exercise names, weights, workout names or dates, counts, or notes. They MUST be the same on the Lock Screen and unlocked.
- **FR-007**: Tapping a reminder MUST open Create encrypted backup.
- **FR-008**: Saving a backup MUST clear pending reminders and restart the cadence; turning reminders off MUST remove pending reminders.
- **FR-009**: A reminder MUST NOT be delivered while a workout is in progress; one held back MUST be delivered at the next usual reminder time after the workout ends.
- **FR-010**: If notification permission is missing or denied, rook MUST ask for it when the lifter turns reminders on, and MUST say in Settings that reminders can't be delivered and how to allow them, without turning the lifter's choice off.
- **FR-011**: Reminders MUST repeat at most once per cadence period while workouts are waiting for a backup, and never more than once a day.
- **FR-012**: Reminders MUST be scheduled and delivered entirely on the device, with no network, account or server.
- **FR-013**: The reminder choice and the last backup date MUST be kept as D2 decides, and restoring a backup MUST handle them as D3 decides.
- **FR-014**: rook MUST NOT log the last backup date, reminder schedule or counts anywhere except its own storage and the Settings screen.
- **FR-015**: After the lifter finishes a workout in rook that brings the library to three or more finished workouts, with no backup on this library and reminders off, rook MUST show a one-time nudge, once the workout has closed and any offer to save it as a routine, and that offer's confirmation, are gone, and never during a workout, offering "Back up now" (opens Create encrypted backup), "Remind me monthly" (turns reminders on at Monthly, asking for permission), and "Not now".
- **FR-016**: The nudge MUST appear at most once per device, whatever the lifter chooses, and never after a backup or a restore on this library or once reminders are on. It MUST contain no training data beyond saying workouts are stored on this phone.

### Key Entities

- **Backup record**: when an encrypted backup was last saved from this library, or the library was restored from one. Only a saved encrypted backup or a completed restore (D3) updates it.
- **Reminder choice**: whether reminders are on, and the cadence (D1). Off until the lifter chooses.
- **Workouts since backup**: the finished workouts completed after the last backup, counted from the library; derived, not stored.
- **Scheduled reminder**: a pending local notification, with fixed text and no training data, that opens Create encrypted backup.
- **Nudge**: a one-time in-app prompt after the third finished workout with no backup, remembered on the device once shown.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: In 100% of tests, a library that never had its setting changed schedules no reminder.
- **SC-002**: A lifter can turn reminders on and choose a cadence from Settings in under 30 seconds, in three taps or fewer after opening Your data (not counting the system's permission prompt).
- **SC-003**: In tests with a controlled clock, a reminder is scheduled for the first usual reminder time after the cadence passes when workouts are waiting, and none is scheduled when none are, in 100% of cases.
- **SC-004**: In 100% of tests, every reminder's title and text equal the fixed wording and contain no text taken from the library.
- **SC-005**: After a backup is saved, Settings shows that day's date and zero workouts since, and no reminder remains pending, in 100% of tests.
- **SC-006**: A cancelled or failed backup save leaves the last backup date unchanged in 100% of tests.
- **SC-007**: No reminder is delivered during a workout in progress in 100% of tests.
- **SC-008**: In tests, the nudge appears exactly once, after the third finished workout, when no backup exists and reminders are off, and never during a workout or again afterwards.

## Assumptions

- The reminder arrives at a fixed, reasonable local time of day (for example, mid-morning), not at the moment a workout ends; the plan settles the exact time and wording, with mockups of the Settings rows.
- "Finished workouts" are completed workouts in History, logged in rook or imported; an active workout doesn't count until finished.
- A backup counts when the system confirms the file was saved, whatever the destination (Files, iCloud Drive, another app); rook can't check it later.
- Notifications use the permission rook already requests for rest alerts; reminders don't need a new kind of permission.
- The privacy rules for notifications (ADR 0008) apply: reminders show no training detail, and there is no opt-in to show more.
- kafkade-core doesn't specify backup reminders (its docs and issues were searched 2027-01-01); this is rook's own feature. Its backup file format change (ADR 0017, Phase 2) doesn't change what counts as a backup here.
- The Mac app (ADR 0013) is out of scope.

## Traceability *(mandatory)*

- **Release requirements**: R-25 (this feature); R-04 (encrypted backup, which reminders point to); N-01 (works offline); N-03 (privacy: notifications show no workout details by default); N-08 (accessible native controls); N-04 (data-preserving change, if D2 changes stored data).
- **Issue**: #35 (no dependencies)
- **Related ADRs**: [ADR 0008](../../docs/adr/0008-platform-integrations-privacy.md) (notifications show no training detail by default); [ADR 0017](../../docs/adr/0017-adopt-shared-kafkade-vault-format.md) (the backup file, today and after Phase 2).

## Current behavior and evidence *(mandatory)*

| Surface | Current behavior | Source |
| --- | --- | --- |
| Settings › Your data | Create encrypted backup, Restore encrypted backup, Export unencrypted copy, Import workouts, Imported history; a footer on keeping a portable backup. No last backup date, no reminders. | `apple/Rook/BackupsSettings.swift` |
| Saving a backup | The encrypted file is written through the system's file exporter, which reports success or failure; nothing is recorded about it. | `apple/Rook/BackupsSettings.swift` (`ExportBackupView`, `.fileExporter`) |
| Notifications | Rest alerts only: permission requested when the lifter turns them on; the alert text shows the exercise only with "Show exercise on Lock Screen". | `apple/Rook/AppModel.swift` (`changeAlerts`), `apple/Rook/RestNotifications.swift`, ADR 0008 |
| Preferences | Rest alerts and other preferences are settings in the archive, so they travel with backups. | [docs/archive-format.md](../../docs/archive-format.md) (Settings) |
| Recovery message | The footer says the key stays on this device and a portable backup with its passphrase is the recovery method. | `apple/Rook/BackupsSettings.swift`, `SECURITY.md` |
| kafkade-core | No backup reminders in its docs or issues. | kafkade-core v0.4.0 `docs/` and issues (searched 2027-01-01) |

## Data, security, and recovery *(mandatory)*

- **Persisted data and migrations**: New: the last backup date and the reminder choice, stored as D2 decides. Under D2's recommendation they stay on this device, outside the archive, so backups and the JSON export don't change and no archive version bump is needed; if they go in the archive instead, it moves to version 14 with a migration and round-trip tests. Existing data is unchanged.
- **Encryption, keys, and secrets**: No change to the backup's encryption, passphrase or keys. Whatever is stored for reminders holds dates and a preference, no training data, and is kept with rook's other device data; the plan names where.
- **Interruption and recovery**: Recording a backup happens only after the save succeeds; an interruption before then leaves the last backup date as it was, which errs on the side of reminding. A missed or stale schedule is rebuilt the next time rook opens.
- **Privacy**: Notifications carry fixed text with no training data (FR-006, ADR 0008). Nothing leaves the device; nothing is logged (FR-014).

## Out of scope

- Automatic or scheduled backups, iCloud or any network backup, and sync (3.0).
- Checking that a saved backup file still exists or is readable.
- Reminders for unencrypted exports, or for anything other than the encrypted backup.
- Reminders on the Mac app or Apple Watch.
- Changing the backup format, passphrase rules or restore flow.

## Decisions

### D1: What the cadence counts

The issue suggests reminding "after N workouts or days".

- **Options**: A: time, gated on new data: every week, two weeks or month (the lifter picks), and only when workouts have been finished since the last backup. Predictable timing, and never a reminder when nothing is at risk. B: workouts: after 5, 10 or 20 finished workouts since the last backup. Tracks data at risk directly, but a lifter who trains rarely may go months unprotected, and timing is harder to predict. C: both, whichever comes first. Covers both cases, but adds a second control and more to explain.
- **Recommendation**: A. One control, a reminder that arrives on a familiar rhythm, and no reminders when there's nothing new to protect.
- **Status**: Decided 2027-01-01: A (the recommendation)

### D2: Where the reminder choice and last backup date are kept

Rest-alert preferences already live in the archive's settings and travel with backups and the JSON export.

- **Options**: A: keep both on this device only, outside the archive. No format change; each device starts with reminders off, which matches "off by default until the user chooses", and notification permission is per device anyway. B: keep the reminder choice in the archive's settings, like rest alerts, and the last backup date on the device. A restored phone keeps the lifter's choice, but it may need a permission prompt the lifter didn't ask for; archive version 14. C: keep both in the archive. The backup then records its own predecessor's date, which is confusing after a restore; archive version 14.
- **Recommendation**: A. It needs no format change and keeps reminders a deliberate choice on each device.
- **Status**: Decided 2027-01-01: A (the recommendation)

### D3: What a restore does to the last backup date

After restoring, everything in the library came from a backup file, so nothing restored is at risk, but rook doesn't know when that file was made.

- **Options**: A: treat the restore as a backup made at the moment of restoring: Settings says "Restored from a backup on 1 Jan 2027" and counts workouts from then. B: clear it: Settings says no backup has been made on this device, and every restored workout counts as waiting for a backup. Simple, but it nags right after a successful restore. C: keep whatever this device had before the restore.
- **Recommendation**: A. It's accurate about what's protected, and the wording says it was a restore, not a new backup.
- **Status**: Decided 2027-01-01: A (the recommendation)

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2027-01-01 | Spec | Maintainer accepted the spec with the recommendations: D1 = A, D2 = A, D3 = A. |
| 2027-01-01 | Spec revision | While approving the plan, the maintainer found weekly reminders excessive and chose to start reminders at Monthly and to add a one-time nudge after the first workouts (User Story 4, FR-003, FR-004, FR-015, FR-016, SC-008). Details (after the third workout, the wording and three choices) proposed with a mockup; awaiting the maintainer's approval. |
| 2027-01-01 | Spec revision | The maintainer proceeded to `/speckit-tasks` with the revision as proposed (after the third workout, the wording and the three choices), taken as approval. |
| 2027-01-01 | Spec revision | After `/speckit-analyze`, the maintainer approved defining when the nudge appears (after the workout and any save-as-routine prompts close) and including restores in the backup record's description. Scope unchanged. |
