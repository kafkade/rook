# Contract: Settings and the reminder

Following plan decision P1 (mockups shown with the plan, 2027-01-01). Native controls in the
app's existing style.

## Settings

P1 = B (recommended) splits today's "Your data" section in two. P1 = A keeps one section with
the same rows, in the same order, above Export unencrypted copy.

### Backups (new section)

| Row | Identifier | Shown | Content |
| --- | --- | --- | --- |
| **Last backup** | `backup-last` | always | value: the date (medium style), "Restored *date*" after a restore, or "None yet"; subtitle "*n* workouts since" when *n* > 0 |
| **Create encrypted backup** | as today | always | unchanged |
| **Restore encrypted backup** | as today | always | unchanged |
| **Backup reminders** | `backup-reminders` | always | toggle, off by default |
| **Remind me** | `backup-cadence` | reminders on | Weekly, Every two weeks, Monthly; Monthly when first turned on |
| Status | `backup-reminders-status` | reminders on and notifications denied | "Reminders can't be delivered. Allow notifications for rook in iPhone Settings." |

Footer: "Only when you've trained since your last backup. The reminder never shows your
workouts. The key stays on this device: a backup and its passphrase are how you recover."

### Your data (today's section, shortened)

Export unencrypted copy, Import workouts, Imported history: unchanged, with their footer
removed (it moves to Backups).

## The one-time nudge

A system alert (research R10), identifier `backup-nudge`, shown once per device:

| Part | Text | Identifier | Does |
| --- | --- | --- | --- |
| Title | "Keep your training safe" | | |
| Message | "Your workouts are stored only on this phone. An encrypted backup lets you get them back if you lose it." | | |
| Button | "Back up now" | `backup-nudge-now` | opens Settings › Create encrypted backup |
| Button | "Remind me monthly" | `backup-nudge-monthly` | turns reminders on at Monthly; asks for permission |
| Cancel | "Not now" | `backup-nudge-later` | nothing |

## The reminder

| Field | Value |
| --- | --- |
| Title | "Time for a backup" |
| Body | "Save an encrypted backup so your training history is safe if you lose this phone." |
| Identifiers | `rook.backup.0`, `rook.backup.1`, `rook.backup.2` |
| Time | 10:00 local (research R9) |
| Tap | opens Settings › Create encrypted backup |
| Foreground | shown as a banner; rest alerts unchanged |

## Accessibility

**Last backup** reads as one element: "Last backup, 29 December 2026, 3 workouts since". The
toggle and picker are native controls. The Settings screen with reminders on is audited at the
default and largest text sizes.

## Tests

- New UI test `testBackupRemindersShowTheLastBackupAndTheirSetting` with
  `ROOK_TEST_NOTIFICATIONS=granted`, then `denied`: None yet, turn reminders on, choose Monthly,
  and the status row when denied; joins `REQUIRED_NATIVE_TESTS`. No UI test saves a backup
  (the system file exporter can't be driven reliably), so saving is quickstart 3.2 by hand.
- App-hosted `BackupReminderTests` with a recording notification center and a fixed clock
  (research R8), including recording a save and a restore (research R7).
- The UI test also finishes three synthetic workouts on an empty library and checks the nudge
  appears once and "Remind me monthly" turns reminders on at Monthly.
