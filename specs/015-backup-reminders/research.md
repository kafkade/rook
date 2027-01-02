# Research: Backup reminders

Spec: [spec.md](spec.md) (accepted 2027-01-01; D1 = A time gated on new data, D2 = A on this
device only, D3 = A a restore counts as a backup).

## R1: Where the device-only state lives (D2 = A, FR-013)

**Decision**: One small record in the app's `UserDefaults`, keyed like the collapsed-folder
state (spec 007, research R11; `apple/Rook/RoutinesView.swift`, `CollapsedFolders`), with the
`ROOK_TEST_ID` suffix in Debug so UI-test stores stay apart. It holds the selected library's
ID, the last backup time and whether it was a save or a restore, the reminder cadence or off,
and when reminders were turned on. A record whose library ID isn't the open library's is
treated as "no backup": a new library made without a restore never inherits another
library's date.

**Rationale**: The state must survive a restore, because every restore makes a new library
with a new key (spec 013), so a table in the library would be lost at exactly the moment D3
needs it. It holds only dates, a cadence and an opaque library ID, no training data, so it
doesn't need the encrypted store; iOS data protection covers the app container. Device
backups may copy it; that reveals backup dates only, and the library-ID check stops a stale
record applying to a different library. `SECURITY.md` says so.

**Alternatives considered**: A table in the library (lost on every restore; the archive would
have to exclude it). Settings in the archive (D2 rejected it). The Keychain (meant for secrets;
adds failure modes for non-secret data). A file in rook's storage folder (kafkade-store owns
that folder's layout).

## R2: Counting workouts waiting for a backup (FR-001, FR-005)

**Decision**: A Rust function counts finished workouts added after a given instant: an
imported workout counts when its import batch was confirmed after it (`imported_ms`); any
other finished workout counts when it finished after it (`finished_ms`). The workout in
progress doesn't count; edits don't change the count; deleting a workout or removing an
import takes it out. With no backup, every finished workout counts.

**Rationale**: Spec edge cases "Imports" and "Edited history". Imported workouts finished long
ago but arrived after the backup, so their batch time decides. The count is derived, so
nothing is stored per workout (Key Entities, "Workouts since backup").

**Alternatives considered**: Storing the set of workout IDs at each backup: exact, but grows
with history and duplicates what the library already knows. Counting by `finished_ms` only:
misses imports.

## R3: When a reminder is due (D1 = A, FR-005, FR-011)

**Decision**: Cadences are weekly (7 days), every two weeks (14) and monthly (30). A pure Rust
function takes the anchor (the last backup, or when reminders were turned on if there's no
backup on this library), the cadence, the waiting count and now, and returns nothing when no
workout is waiting, otherwise the later of anchor + cadence and now. Swift moves that instant
to the first 10:00 local at or after it, with a floating local date (no fixed time zone, so
the reminder follows the phone's clock across zones), and schedules it and two more, one
cadence apart, so reminders keep coming while rook stays closed. Identifiers are
`rook.backup.0`…`2`; scheduling replaces them all.

**Rationale**: Keeping the rule (what is due and when) in Rust follows AGENTS.md; the time of
day and the system's notification calendar are the platform's. At most one reminder a day
holds because occurrences are whole cadences apart at one time of day. Three pending
reminders cover about three months at the monthly cadence without using much of iOS's
64-notification limit.

**Alternatives considered**: A repeating calendar trigger (can't stop repeating by itself when
a backup is made while rook is closed, and can't express "every 14 days"). Scheduling only the
next reminder (none arrives after it if rook isn't opened).

## R4: When the schedule is rebuilt

**Decision**: rook rebuilds the pending reminders after: the app becomes active; a backup is
saved; a restore completes (including an interrupted restore finished on launch); a workout
finishes, is discarded or starts; an import or an import's removal; a finished workout is
deleted; the reminder setting changes. A workout starting removes every pending reminder
(FR-009); its end reschedules, and the next reminder is the first 10:00 after it, never the
moment it ends. When storage can't be read, nothing is rebuilt and what's scheduled stays.

**Rationale**: Each event can change the anchor, the count or the active-workout rule. rook
keeps the workout in progress across relaunches, so after a relaunch mid-workout nothing is
scheduled until it ends.

## R5: The notification and its tap (FR-006, FR-007)

**Decision**: Title "Time for a backup"; body "Save an encrypted backup so your training
history is safe if you lose this phone."; default sound; a `rook.backup` kind in its user
info. rook installs a notification-center delegate at launch: a tap on a backup reminder
selects the Settings tab and opens Create encrypted backup; in the foreground, a backup
reminder shows as a banner, and a rest alert stays as today (not shown in the foreground).

**Rationale**: No text comes from the library (SC-004; ADR 0008), and the wording is the same
locked or not. Today's rest alerts have no delegate; adding one must keep their foreground
behaviour.

## R6: Permission (FR-010)

**Decision**: Turning reminders on asks for the same alert and sound permission rest alerts use
when rook doesn't have it. If the lifter declines, the choice is still saved and Settings says
"Reminders can't be delivered. Allow notifications for rook in iPhone Settings." rook checks
the permission each time it becomes active. No provisional permission.

**Rationale**: FR-010 keeps the lifter's choice; a later grant in iPhone Settings then works
without turning reminders on again.

## R7: Recording a backup or a restore (FR-002, D3 = A)

**Decision**: The backup screen records a save only in the system file exporter's success
callback; cancel and failure record nothing. A completed restore records a "restored" backup
at the moment it completes, with the new library's ID. Unencrypted copies never record.

**Rationale**: The exporter confirms the file was written (spec Assumptions). Recording after
the restore's library is selected keeps the library-ID check (R1) true.

## R8: Testing without the system permission prompt

**Decision**: Rust unit tests for R2 and R3. App-hosted tests in `RookRecoveryTests` drive the
scheduler against a recording fake of the notification center and a fixed clock (what is
scheduled, when, with what text, and what is removed). A Debug-only hook
`ROOK_TEST_NOTIFICATIONS=granted|denied` replaces the system center with that fake in UI
tests, so no system alert appears; the Release binary scan already rejects `ROOK_TEST` names.
One UI test covers the Settings rows, turning reminders on, the cadence and the denied status;
recording a save or restore is app-hosted, and a real save is checked by hand; the Settings
screen joins the accessibility audits.

**Rationale**: The notification center can't be inspected from UI tests, and system
permission alerts make UI tests flaky.

## R10: The one-time nudge (spec US4, FR-015, FR-016)

**Decision**: After a finish that brings the library to three or more finished workouts (the
R2 count with no backup), with no backup record for this library and reminders off, rook
shows one system alert once the workout has closed and any offer to save it as a routine (and
the "Routine saved" alert after it) is gone, so it never stacks on those prompts: title "Keep your
training safe", message "Your workouts are stored only on this phone. An encrypted backup
lets you get them back if you lose it.", buttons "Back up now" (opens Create encrypted
backup through the same route as a reminder tap), "Remind me monthly" (turns reminders on at
Monthly and asks for permission, R6) and "Not now" (cancel). Any choice sets `nudge_shown` in
the device record, so it never returns on this device; it's also never shown after a backup
or restore (the record exists) or with reminders on.

**Rationale**: The maintainer chose a one-time nudge over repeated reminders by default. A
system alert is native and accessible; three workouts shows the lifter is using rook without
nagging on day one. Waiting until the workout and the save-as-routine
prompts have closed keeps the workout flow untouched (FR-009's spirit); the root view already
waits for the same moment before other prompts (`RookRoot`, `routineOffer == nil &&
issueLayers == 0`). It's an in-app prompt, so it needs no permission and turns nothing on by
itself.

**Alternatives considered**: A notification (needs permission first, and would be a reminder
the lifter didn't choose). A banner row in History (easy to miss; needs its own dismissal
state). The first workout (too early to ask).

## R9: Time of day

**Decision**: 10:00 local, fixed. Not a setting in this feature.

**Rationale**: Spec Assumptions: a reasonable daytime hour, away from typical early-morning or
evening training; a time setting can follow if asked for.
