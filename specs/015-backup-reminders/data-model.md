# Data model: Backup reminders

Phase 1 for [plan.md](plan.md). Nothing in the library or the archive changes (spec D2 = A):
no migration step, no archive version. The one new stored record is on the device (research
R1).

## On the device

### Backup record (app preferences, one per device)

| Field | Type | Rules |
| --- | --- | --- |
| `library` | string | the open library's ID when the record was written; a record for another library reads as no backup |
| `last_backup_ms` | time or none | when the last encrypted backup was saved, or a restore completed; none before the first |
| `last_backup_kind` | `saved` or `restored` | set with `last_backup_ms` (spec D3 = A) |
| `cadence` | `off`, `weekly`, `fortnightly`, `monthly` | `off` until the lifter chooses (FR-003) |
| `reminders_on_ms` | time or none | when reminders were last turned on; the anchor when there's no backup (research R3) |
| `nudge_shown` | boolean | set once the one-time nudge has been shown, whatever was chosen (research R10); never cleared |

- Key: `backupReminders`, plus `.<ROOK_TEST_ID>` in Debug builds run by UI tests.
- Written only by: a saved backup (`saved`), a completed restore (`restored`, with the new
  library's ID), and the reminder setting. Never holds training data (FR-014).

## Derived, never stored

| Value | From | Rule |
| --- | --- | --- |
| Workouts since backup | the library and `last_backup_ms` | research R2: imported workouts by their batch's `imported_ms`, others by `finished_ms`; the workout in progress excluded |
| Reminder due | anchor, cadence, waiting count, now | research R3: none when nothing is waiting, else the later of anchor + cadence and now |
| Scheduled reminders | the due instant | the first 10:00 local at or after it, and two more one cadence apart; none while a workout is in progress |

### Cadence

| Value | Days | Settings label |
| --- | --- | --- |
| `weekly` | 7 | Weekly |
| `fortnightly` | 14 | Every two weeks |
| `monthly` | 30 | Monthly (preselected when reminders are turned on) |

## States

```text
off ──turn on in Settings or "Remind me monthly" (ask permission)──▶ on[monthly, changeable] ──turn off──▶ off
on, nothing waiting ──a workout finishes or is imported──▶ on, waiting ──(schedule)
on, waiting ──backup saved or restore completes──▶ on, nothing waiting ──(clear)
on, waiting ──workout starts──▶ held (no pending reminder) ──workout ends──▶ on, waiting ──(schedule)
```
