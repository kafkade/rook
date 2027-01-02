# Quickstart: validate backup reminders

Commands are the repository's own (`docs/ci.md`); test names are placeholders until the tasks
name them. Every library used is synthetic.

## 1. Rust rules

```sh
cargo test --locked -p rook-core reminder
cargo test --locked -p rook-ffi reminder
bash scripts/check-rust.sh
```

Expect: workouts since an instant counted by finish time, or batch time for imports, with the
workout in progress excluded and edits not counted ([research R2](research.md#r2-counting-workouts-waiting-for-a-backup-fr-001-fr-005));
due instants for each cadence, none when nothing is waiting, never before now (R3).

## 2. The app

```sh
SIMULATOR_UDID=<rook UI test simulator> NATIVE_TESTS=<new and changed tests> bash scripts/check-apple.sh
SIMULATOR_UDID=<rook UI test simulator> bash scripts/check-accessibility.sh
```

Expect the app-hosted scheduler tests to show: nothing scheduled while off (SC-001); three
reminders at 10:00 one cadence apart when due with workouts waiting (SC-003); fixed text only
(SC-004); cleared after a saved backup (SC-005); unchanged after a cancelled save (SC-006);
removed when a workout starts and rebuilt after it ends (SC-007). The UI test and the audits
cover the Settings rows ([contract](contracts/settings-backups.md)).

## 3. By hand, on the simulator

1. Settings shows **Last backup · None yet**; turn on reminders and pick Monthly: under three
   taps after Your data (SC-002); allow notifications.
2. Save an encrypted backup to Files; Settings shows today and no workouts since. Cancel another
   save; the date doesn't change.
3. Finish a workout; Settings shows one workout since. Set the simulator clock a month ahead:
   one reminder at 10:00, with the fixed text on the Lock Screen; tap it, Create encrypted
   backup opens.
4. Deny notifications in iPhone Settings and reopen rook: the status row appears and the choice
   stays on.
5. Restore a backup: Settings shows **Restored** with today's date.
6. On a new empty library with reminders off, finish three workouts: the nudge appears once
   after the third; choose "Remind me monthly" and Settings shows reminders on at Monthly.
   Finish another: no nudge.
7. VoiceOver and the largest text size through Settings and the nudge.
8. Airplane mode for steps 1–3: everything works, and reminders arrive with no network (FR-012).
