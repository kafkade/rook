# Physical iPhone testing and daily-use readiness

This is the maintainer's working checklist for moving rook from simulator
testing to everyday use on an iPhone. The maintainer approved this sequence on
2026-10-31. Signing, program enrollment, and identifier choices are maintainer
actions: agents provide instructions and check results, but do not perform them.

## Ground rules

- Until step 4, put only synthetic test records in rook on a physical iPhone.
  Keep your real training log elsewhere.
- Never commit or publish team IDs, device identifiers, certificates,
  provisioning profiles, passphrases, backups, or app containers.
- Deleting rook, changing its signing team, or changing its bundle identifier
  can make its Keychain-protected database key unavailable. rook then refuses
  to open the encrypted database and requires a restore; it does not reset.
  Before any of these changes on a device with data you care about, create an
  encrypted backup and confirm that you have its passphrase.
- The iPhone app target stays iPhone-only. Do not add Mac Catalyst or
  "Designed for iPhone" destinations to clear Xcode destination messages; the
  Mac app is the separate native `RookMac` target (ADR 0013).

## Sequence

| Step | Goal | Status |
| --- | --- | --- |
| 1 | Complete T5 physical verification using synthetic data | In progress |
| 2 | Enroll Kafkade in the Apple Developer Program as an organization | Application in review |
| 3 | Decide rook's permanent bundle identifier and record it in an ADR | Done: `com.kafkade.rook` ([ADR 0012](adr/0012-permanent-bundle-identifier.md)) |
| 4 | Begin daily use with a Kafkade-signed build and regular encrypted backups | Blocked on steps 1-2 |

## Step 1: T5 physical verification

This step temporarily uses your free Personal Team. Its development
provisioning expires after seven days, after which you rebuild and reinstall.
That limit is acceptable here because every record is disposable.

- [ ] 1.1 Prepare the iPhone and build the device libraries.
- [ ] 1.2 Select your Personal Team for development signing.
- [ ] 1.3 Run the automated native suite on the iPhone.
- [ ] 1.4 Run the locked-device protection probe (not implemented yet).
- [ ] 1.5 Perform the manual lifecycle drill.
- [ ] 1.6 Restore onto a second iPhone (blocked: one iPhone available).
- [ ] 1.7 Record evidence.

### 1.1 Prepare the iPhone and build

1. Connect the iPhone to the Mac with a cable, unlock it, and accept
   **Trust This Computer** if asked.
2. On the iPhone, open **Settings → Privacy & Security → Developer Mode**,
   turn it on, and restart when asked. After restarting, unlock the iPhone and
   confirm turning Developer Mode on. If the setting is not visible, it
   appears after Xcode has recognized the device.
3. For the test run only, set **Settings → Display & Brightness → Auto-Lock**
   to **Never** and keep the iPhone unlocked and connected. Restore your normal
   setting afterward.
4. From the repository root on the Mac:

   ```sh
   export PATH="$PWD/target/ci-tools/bin:$PATH"
   ROOK_BUNDLE_ID=dev.rook.prototype bash scripts/build-apple.sh device
   ```

   This builds the iPhone Rust library and regenerates the Xcode project with
   the temporary `dev.rook.prototype` identifier. It does not sign or install
   anything. Always set `ROOK_BUNDLE_ID=dev.rook.prototype` when regenerating
   for your Personal Team: without it, the project uses the permanent
   `com.kafkade.rook`, which only the Kafkade team may sign (ADR 0012).

### 1.2 Select your Personal Team

1. Open the project with `open apple/Rook.xcodeproj`.
2. Select the toolbar scheme **Rook** and your iPhone as the run destination.
3. In the left sidebar, select the blue **Rook** project icon. Under
   **TARGETS**, select **Rook**, then open **Signing & Capabilities**.
4. Keep **Automatically manage signing** checked. Set **Team** to
   **Your Name (Personal Team)**. Confirm that the bundle identifier is
   `dev.rook.prototype`; if it shows `com.kafkade.rook`, stop and regenerate
   as in 1.1 before selecting the team.
5. If Xcode shows **Register Device**, click it. If Xcode reports that the
   bundle identifier is unavailable, stop and report the exact message; do not
   choose a replacement identifier ad hoc.
   Repeat for the **RookRestActivity** target (the rest Live Activity
   extension, `dev.rook.prototype.RestActivity`) with the same team.
6. Read your team ID into a shell variable, without recording it elsewhere:

   ```sh
   xcodebuild -project apple/Rook.xcodeproj -target Rook -showBuildSettings \
     2>/dev/null | grep ' DEVELOPMENT_TEAM = '
   ```

   Regenerating the project clears this Xcode selection. The command in 1.3
   passes the team and `ROOK_BUNDLE_ID=dev.rook.prototype` explicitly, so later
   regeneration cannot sign the permanent identifier with your Personal Team.

### 1.3 Run the automated native suite

Set the two values in your terminal: the team ID from 1.2, and your iPhone's
`id:` value from `xcodebuild -project apple/Rook.xcodeproj -scheme Rook
-showdestinations`.

```sh
TEAM_ID=YOUR_TEAM_ID
DEVICE_ID=YOUR_IPHONE_ID
RESULT="$PWD/target/ci-results/physical-$(uuidgen).xcresult"
mkdir -p target/ci-results

xcodebuild -project apple/Rook.xcodeproj -scheme Rook \
  -destination "platform=iOS,id=$DEVICE_ID" \
  DEVELOPMENT_TEAM="$TEAM_ID" ROOK_BUNDLE_ID=dev.rook.prototype \
  -allowProvisioningUpdates \
  -derivedDataPath target/device-recovery -resultBundlePath "$RESULT" \
  -parallel-testing-enabled NO -collect-test-diagnostics never \
  test -quiet

xcrun xcresulttool get test-results summary --path "$RESULT" --compact \
  | python3 scripts/ci-policy.py native-result
xcrun xcresulttool get test-results tests --path "$RESULT" --compact \
  | python3 scripts/ci-policy.py native-tests
```

The first run can fail because iOS does not yet trust your developer
certificate. On the iPhone, open **Settings → General → VPN & Device
Management**, select your Apple Account under **Developer App**, and choose
**Trust**. Then run the test command again.

Pass criterion: all 20 required tests pass without skips, and both policy
commands succeed. Tests use isolated UUID-scoped stores and synthetic records.

### 1.4 Locked-device protection probe

Not implemented yet. The existing tests do not prove that Keychain and file
access are denied while the iPhone is locked. A DEBUG-only isolated probe will
verify access while unlocked, attempt access with a fresh handle after the
device reports protected data unavailable, require denial, and confirm the same
key and records reopen after unlocking. If iOS suspends the probe before it
attempts access, the result is inconclusive, not passing.

### 1.5 Manual lifecycle drill

Use only disposable synthetic records.

| Exercise | Required result |
| --- | --- |
| Edit a valid set, background, lock, unlock, and reopen | The edit persists; no false save acknowledgement |
| Leave invalid partial input, then background and lock | No success claim; no invalid value written |
| Start rest, lock through its deadline, then reopen | The original deadline is preserved, not restarted |
| Start rest and lock (Live Activity on, detail off) | Lock Screen and Dynamic Island show only "Rest", an accurate countdown, and its end time; "Rest finished" after the deadline |
| Turn on "Show exercise on Lock Screen", start rest, lock | The exercise name appears; turning it off removes it on the next change |
| Finish or discard while resting; force-quit while resting, then reopen | The activity ends at Finish/Discard; after force-quit it is reconciled on reopen |
| Open the app switcher during a workout and during restore | Private content is covered, including the snapshot |
| Interrupt a restore before activation | The original remains usable or explicit recovery is required; no empty fallback |
| Interrupt a restore after activation | The selected restored store verifies on reopen; no candidate is promoted automatically |
| Complete a restore while the app is inactive | No premature success message; stale edits do not overwrite restored records |

### 1.6 Replacement-device restore

Blocked until a second iPhone is available. Two stores with different keys on
one iPhone are useful evidence, but not proof of transfer to another device.
Keep this item blocked rather than waived.

### 1.7 Record evidence

For each run, record the date, Xcode version, iPhone model and iOS version,
source revision (noting any uncommitted changes), scenario, and result. Add
verified results to the
[technical plan](../specs/001-interrupted-encrypted-restore/plan.md) and
[`docs/ci.md`](ci.md). Do not record device names, identifiers, team IDs,
passphrases, filenames, or workout contents.

T5 closes only when 1.3 through 1.6 pass. VoiceOver, arbitrary power-loss
testing, and an independent security assessment remain separate boundaries.

## Step 2: Enroll Kafkade

Enroll Kafkade in the standard Apple Developer Program as an organization so
the legal entity appears as the App Store seller. Apple verifies the entity,
its D-U-N-S Number, and your authority to bind it to agreements. See Apple's
[program enrollment requirements](https://developer.apple.com/help/account/membership/program-enrollment/).
Do not buy an individual membership as an intermediate step.

## Step 3: Decide the permanent bundle identifier

Done. The permanent identifier is `com.kafkade.rook`, and the database key
uses the Keychain service `com.kafkade.rook.database.v1`
([ADR 0012](adr/0012-permanent-bundle-identifier.md)). Only the Kafkade team
signs `com.kafkade.rook`; Personal Team builds keep `dev.rook.prototype`.

The Keychain service changed at the same time, so a prototype install from
before ADR 0012 reports a missing key after updating, even with the
Personal Team identifier. Its records are synthetic: delete the app, or
restore an encrypted backup. From now on, changing the identifier, signing
team, or Keychain service strands local data and needs a new ADR with a
migration plan.

## Step 4: Begin daily use

Install a Kafkade-signed build with the permanent identifier. Then:

- Create an encrypted backup after your first real workout, at least weekly,
  and before every app update or identity change.
- Store the passphrase separately from the backup file.
- Rehearse one restore using a synthetic backup before you need a real one.
- Keep your previous training log until a restore from rook has succeeded.
