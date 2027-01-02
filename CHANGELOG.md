# Changelog

## Unreleased

### Added

- Native iPhone workout loop: manual routines, kg/lb set logging, persisted
  rest deadlines, resumable sessions, historical snapshots, and basic Progress.
- SQLCipher storage with Keychain-protected keys and age passphrase-encrypted
  portable backup/restore.
- Route markers design with adaptive appearance and Dynamic Type layouts.
- Contribution guidance and reproducible local validation.
- PR workflows for Rust, binding/native tests, dependency policy,
  repository hygiene, and a fail-closed aggregate check.
- Public source repository with verified private vulnerability reporting,
  PR/default-branch protection, and a SHA-pinned Actions allowlist.
- Required `CI Pass` merge check with strict up-to-date policy, enabled after
  successful main and documentation/code PR validation.
- Verified failed-prerequisite/recovery behavior and merged infrastructure
  definition, with a final scoped plan confirming no resource drift.
- rook brand identity: the start-repeat mark on blue, with light, dark, and
  tinted app icons, wordmark, lockups, and a GitHub social preview.
- An unsigned native macOS app scaffold, built in CI, for the planned review
  and planning app.
- A starter library of 166 common strength exercises, built into the app and
  available offline. Choose from library in the routine editor searches
  names and aliases and filters by muscle and equipment. The example routine
  now uses library exercises. Backups are now archive version 3; older
  backups still restore.
- Manage your own exercises: create them from the exercise picker, rename
  them and set equipment and muscles, archive ones you no longer use, and
  merge duplicates (including into a library exercise) after a preview of
  what moves and a prompt to back up first. Settings › Exercises lists your
  exercises with how often you've logged them and lets you select several
  to archive or merge at once. History keeps the names you logged.
- Mark sets as warm-up, working, drop, or failure from the set number while
  logging; warm-ups are left out of volume and Progress records. Optionally
  record effort as RPE or reps in reserve (Settings › Effort), and add notes
  to sets, exercises, and workouts. History shows them. Backups are now
  archive version 4; older backups still restore, with existing sets as
  working sets.
- Exercises now have a measure type: weight × reps, bodyweight reps with
  added or assisted load, reps only, time, distance, or distance and time.
  Set rows show just the fields that measure needs, with optional added load
  on timed and distance sets, and distances in m, km, mi, or yd per set.
  Values read back in the units you entered. Library bodyweight and core
  movements use the matching measure, and 12 timed and distance exercises
  (planks, carries, runs, rowing, and more) are added. Progress charts the
  natural metric for each measure. Changing a custom exercise's measure
  resets its routine targets. Backups are now archive version 5; older
  backups still restore.
- Start an empty workout from Routines and build it as you train: add
  exercises from the library (prefilled from your last session of each),
  reorder exercises and sets, and remove ones you skip. Each saved change
  survives quitting or a crash, so an interrupted workout resumes where you
  left it. Save a finished workout as a new routine from History, or when
  rook offers it right after you finish a workout you started empty; the
  workout's record stays as it was. Workouts with archived or retired
  exercises can't be saved as routines until those are restored or replaced. Backups are now archive version 6;
  older backups still restore.
- Rest timer v2: change an exercise's rest from its ··· menu during a workout
  (Off to 5:00); rook remembers it for that exercise when you next add it to a
  workout or a new routine entry. Adjust running rest by −15 or +15 seconds or
  skip it. "Start rest automatically" (on by default) can be turned off, with a
  Start rest button instead.
- The rest countdown appears on the Lock Screen and in the Dynamic Island as
  a Live Activity (Settings › Rest on Lock Screen, on by default). It and the
  rest alert say only "Rest" unless you turn on "Show exercise on Lock
  Screen". It ends when rest is skipped or the workout finishes or is
  discarded; if rook isn't running at the deadline it shows "Rest finished"
  until you next open rook.
- Pause and resume a workout from the toolbar. Paused time is excluded from
  the elapsed clock and from Duration in History, which also shows time
  paused. Pausing ends rest; completing a set resumes. Backups are now archive
  version 7 and include pauses and rest settings; older backups still restore.
- Correct a completed workout from History: open it and choose Edit to change
  set values and units, set types, effort, notes, start and finish times, and
  pauses, or to add and remove sets and exercises. Changes are saved together
  or discarded, Progress and later workouts use the corrected values, and the
  workout shows when it was last edited. Deleting a workout still asks first
  and now notes that earlier backups keep it. Backups are now archive version
  8; older backups still restore. Section headings and notes in a workout's
  details are higher contrast.
- See what to load on the bar: barbell and Smith machine sets show the plates
  per side under the set, and one tap opens a plate calculator. Loads your
  plates can't make are flagged with the nearest ones, and "Use this weight"
  sets one without completing the set. Set up your plates and bars in kg and
  lb in Settings › Plates and bars; the bar you choose for an exercise is
  remembered. Backups are now archive version 9; older backups still restore
  with the standard plates.
- Add warm-ups toward a barbell or Smith machine lift's working weight from
  the exercise's ••• menu ("Add warm-ups · to 140 kg"). Each warm-up is rounded
  to a load your bar and plates can make and is marked W, so it stays out of
  volume, Progress, and records. "Redo warm-ups" follows a changed working
  weight. Edit the steps (empty bar or a percentage, with reps) in
  Settings › Warm-ups. Generated warm-ups don't shift the next workout's sets
  or Previous values. Backups are now archive version 10; older backups still
  restore with the default scheme.
- Personal records: a completed set that beats your previous best shows a
  quiet "Record" line naming what it beat (heaviest weight, estimated 1RM,
  best set volume, most reps at a weight, and the matching records for
  bodyweight, timed, and distance exercises). History shows the same line,
  and Progress lists each exercise's records with the set and date that set
  them. Estimated 1RM uses the Epley formula for 1–12 reps. Your first
  session of an exercise sets the baseline without a marker; warm-ups and
  incomplete sets never count. Records are recalculated from history, so
  edits, deletions, merges, and restores update them; backups are unchanged.
- Exercise pages: Progress now lists your exercises, and each opens a page
  that combines every routine. Choose a chart of estimated 1RM, heaviest
  weight, best set volume, or session volume (or the matching charts for
  bodyweight, timed, and distance exercises), see your records, and open any
  workout behind the chart. The exercise's name in a finished workout opens
  the same page. Charts follow your kg/lb setting while sets read as you
  entered them, and VoiceOver reads a summary and each point.
- Organize routines into folders: group them, put them in the order you
  train, collapse a folder you don't need today, and Start workout stays one
  tap. Organize (in Routines) arranges routines and folders by dragging or from
  each row's menu, each routine's menu offers Move to folder, and deleting a
  folder asks whether to keep its routines or delete them too; completed
  workouts are kept either way. Duplicate adds an independent copy of a
  routine directly below it. Moves are announced to VoiceOver. Backups keep
  your folders and order.
- Planned design (not built): rook will use the shared kafkade vault format
  (ADR 0017). SQLCipher will use Apple's CommonCrypto instead of OpenSSL, and
  backups will use the shared age backup file with a fixed work factor, still
  restored beside the current library. Backups made before that change won't
  restore. An optional Face ID, Touch ID, or passcode lock is planned.
- Take your data out without rook: Settings › Your data › Export unencrypted
  copy shares a Strong-compatible CSV of your completed sets, in kilograms or
  pounds, for other apps and spreadsheets, or the JSON archive with everything
  rook holds. rook warns every time that the file isn't encrypted, and deletes
  its own copy once you've saved or shared it. The encrypted backup stays the
  default.
- The archive and the CSV are documented in
  [docs/archive-format.md](docs/archive-format.md), with every archive
  version, and [docs/csv-export.md](docs/csv-export.md).
- Bring your history from Strong: Settings › Your data › Import from Strong
  reads Strong's CSV export in any of its three layouts, shows what it found
  before saving anything, asks for the units only when the file doesn't say,
  and matches Strong's exercise names to rook's library, which you can change
  on the preview. Importing again adds only new workouts, and Imported history
  removes an import and everything it added. See
  [docs/csv-import.md](docs/csv-import.md).
- Backups and unencrypted JSON copies are now archive version 12, which keeps
  the list of imports; the library moves to its second storage step. Older
  builds of rook can't open the library or restore these backups. Older
  backups still restore.
- Bring your history from Hevy too: Settings › Your data › Import workouts
  (formerly Import from Strong) reads a Strong or Hevy CSV export and names the
  app on the preview. Hevy's units come from its file, its exercise notes are
  kept, and its supersets are imported as separate exercises. A workout already
  imported from the other app is skipped and listed. See
  [docs/csv-import.md](docs/csv-import.md).
- Backups and unencrypted JSON copies are now archive version 13, which can
  record a Hevy import; the library moves to its third storage step. Older
  builds of rook can't open the library or restore these backups. Older
  backups still restore.
- Settings › Backups shows when you last backed up or restored on this phone
  and how many workouts have been added since, and offers optional backup
  reminders (monthly by default, or weekly or every two weeks) that come only
  when there's something new to back up. After your third finished workout
  without a backup, rook suggests backing up once. Create and Restore moved
  from Your data to Backups
  ([spec 015](specs/015-backup-reminders/spec.md), #35).

### Changed

- rook now creates and opens its encrypted library through kafkade-core's
  shared storage and keys, with SQLCipher on Apple's CommonCrypto instead of a
  bundled OpenSSL. A library that won't open now says why (probably the wrong
  key, damage, an interrupted save it can't safely undo, or another version of
  rook) and changes nothing; a save interrupted by a crash is undone, with a
  note. Every restore now goes into a new library with a new device key, instead
  of replacing the open one. Libraries made by earlier test builds can't be
  opened: restore a backup to bring their data back.
- rook now keeps device keys, protects its folder and covers the app switcher
  through kafkade-core's shared Swift code (KafkadeKit 0.2.2): one Keychain
  item per library in rook's own access group, every library in its own
  folder named by its library id, and the folder's protection and backup
  exclusion checked after every open. kafkade-core's shared privacy and
  interruption checks now run on rook's storage code. Libraries from earlier
  test builds, including the first one at the top of rook's folder, can't be
  opened: restore a backup to bring their data back.
- rook now uses kafkade-core 0.3.0: a new library appears on disk only once
  rook's schema is in it, and opening checks a library before touching it. A
  library with no rook schema at all is refused and left as it is.
- rook now uses kafkade-core 0.4.0. Opening, creating and restoring take the
  library's shared lease, so two processes never change one library at once;
  a library held elsewhere is reported busy after three seconds. A library
  behind an interrupted save is checked again after the save is undone, in the
  same open. A full device now has its own message. One privacy cover now
  covers the whole app, every sheet and alert included.
- rook now uses kafkade-core 0.4.1. After a restore, the library it replaced is
  removed by kafkade-core, the database first and the lease's file last; an
  interrupted removal never leaves anything that opens and finishes at the next
  launch. A file rook doesn't recognise beside an old library is kept, with its
  folder, and rook says so once
  ([spec 016](specs/016-kafkade-core-v041/spec.md)).
- rook is now licensed under AGPL-3.0-only (2026-12-26), following
  [kafkade's licensing decision](https://github.com/kafkade/kafkade-core/blob/main/docs/licensing.md)
  of 2026-12-25: anyone who distributes a changed version must offer its source.
  The rook name, mark and icon are covered by the new
  [names policy](TRADEMARKS.md), and [THIRD_PARTY.md](THIRD_PARTY.md) lists
  content that came from elsewhere. Source published before this change stays
  available under MIT. Outside code isn't accepted for now
  ([CONTRIBUTING](CONTRIBUTING.md)).
- Routines keep a stored order instead of sorting by name. Existing routines
  start in the alphabetical order you saw before, and new ones go last.
  Your data updates the first time you open this version, and backups are now
  archive version 11; older backups still restore. Earlier versions of rook
  can't open the updated data or its backups, so make a backup before updating
  if you might go back.
- Progress no longer charts total reps for weight × reps exercises; session
  volume replaces it. Exercises with only warm-ups or incomplete sets aren't
  listed, and sets with no weight no longer chart as zero.
- The rest controls are −15 and +15 seconds beside the countdown with Skip
  rest below, replacing +30 sec and Skip.

- rook has a new mark: a stone tipping up off the ember dot, something big on
  its way up and something small doing it. It replaces the start-repeat sign
  on the app icon (light, dark, tinted, and clear), the README, and the social
  preview.
- The app icon shows the new rook mark: the earlier attempt's open ring is a
  50 % tint, so the latest attempt, with the ember dot, leads. It is an Icon
  Composer icon with Liquid Glass on iOS 26, in light, dark, and tinted.
- Buttons, links, progress, and completed sets use rook's brand blue instead
  of amber, matching the app icon in light and dark mode.
- The iPhone app uses the rook brand: light, dark, and tinted app icons from
  the brand kit, and the lowercase name `rook` on the Home Screen and in app
  copy. The default backup filename now starts with `rook-`.
- The app's permanent bundle identifier is `com.kafkade.rook`, and the
  database key uses a matching Keychain service. Existing prototype installs
  report a missing key after updating and need a restore from an encrypted
  backup or a reinstall.
- Exercises now have one identity across routines: typing the same exercise
  name in two routines links both to the same exercise, and Progress charts
  follow an exercise across routines. Existing routines and history migrate
  automatically without data loss. Backups are now archive version 2; older
  backups still restore.
- The app states rook's privacy promise: "Your data is yours." Settings
  explains that data stays on the device, encrypted with SQLCipher AES-256, with
  no account, servers, or tracking.
- The Previous column and the values a new workout starts with now follow the
  exercise across routines: they come from the most recent finished workout
  with at least one completed set of that exercise, whichever routine it was
  in. Set positions that session didn't
  complete show "—" and start from the routine's targets. Starting values are
  editable and never mark a set done.
- The first workout from a routine you haven't done yet also takes each set's
  type (such as warm-up) from the session its starting values come from.
  After that, set types follow the routine's own last workout.
- The app icon's upper, open ring is now a lighter tint of the mark's colour
  in light, dark, and tinted appearances, so the bar, the lower ring, and the
  dot lead.

### Fixed

- Storage whose protection couldn't be read back is now refused with a
  message, instead of being treated as protected.
- A first launch that was cut short (the phone died or iOS ended rook before
  the library was ready) no longer leaves rook asking for a backup on the next
  launch: rook finishes setting up the library instead.
- Recognize interrupted encrypted restores with transactional receipts,
  deliberate retry, and retained encrypted originals during closed-store recovery.
- Prevent superseded edits and delayed rest-alert scheduling from targeting
  a restored journal; distinguish cleanup/notification warnings from data success.
- Error alerts show the explanation, such as "The finish time must be after
  the start time.", instead of an internal error name.
- The active workout passes the accessibility audit at the default text size:
  the reps placeholder, Set header, row actions, and exercise footer no longer
  truncate, the progress summary and previous values are larger VoiceOver
  targets, and the completion checkmark scales with text size.
- Exercise titles in the active workout use the app's secondary text color,
  which passes the contrast audit; the system's header gray measured 3.3:1.
- Progress chart values and footnotes use the same secondary color for
  contrast; the system gray measured 3.3–3.4:1.

- Align Rust and bundled native host dependencies with RookKit's macOS 14
  deployment floor, with archive/dylib metadata checks before Swift linking.

### Security

- Update `rustix` to 1.1.6, which fixes a published security advisory
  (RUSTSEC-2026-0486). Existing data and backups are unaffected.
- Update bundled SQLCipher to 4.20.0 (SQLite 3.54.1), fixing a local
  database/WAL page-cache disclosure (CVE-2026-119375). Existing SQLCipher 4
  databases remain compatible.

### Known limitations

- Prototype only; no independently audited security, physical-device or
  VoiceOver verification, signed distribution, Watch, HealthKit, or sync.
- A SwiftUI invalid-frame runtime warning remains during keyboard editing.
