# ADR 0012: Permanent bundle identifier

Status: Accepted. Date: 2026-12-04.

## Context

The prototype used the temporary bundle identifier `dev.rook.prototype` and
the Keychain service `dev.rook.prototype.database.v1`. On iOS, the app
container and Keychain items are tied to the signing team and bundle
identifier. The device key stored in the Keychain is the only way to open
the encrypted database. Changing either identity therefore strands the local
store: rook refuses to open it and requires a restore from an encrypted
backup. It never resets storage on its own.

Daily use (device-readiness step 4) must not begin until the identity is
permanent. Until then, every record on a device is synthetic.

Bundle identifiers are unique across Apple Developer teams. Free Personal Team
signing, used for physical verification (T5), registers the identifier it
builds with. That can block the Kafkade organization team from registering
the same identifier later. Kafkade's organization enrollment is under review.

## Decision

- The permanent bundle identifier is **`com.kafkade.rook`**, matching the
  `com.kafkade.<app>` convention of the other kafkade apps. Test bundles are
  `com.kafkade.rook.uitests` and `com.kafkade.rook.recoverytests`. Future
  extensions use child identifiers, such as `com.kafkade.rook.<extension>`.
- The Keychain service for the database key is
  **`com.kafkade.rook.database.v1`**. It is a constant that is independent of
  the build's bundle identifier.
- `apple/project.yml` derives every bundle identifier from the build setting
  `ROOK_BUNDLE_ID`. `scripts/build-apple.sh` sets it from the environment
  variable of the same name, with `com.kafkade.rook` as the default, and
  rejects any value other than the two identifiers below.
- Personal Team builds set `ROOK_BUNDLE_ID=dev.rook.prototype` when
  generating the project. They must never be signed with `com.kafkade.rook`.
  Only the Kafkade team signs the permanent identifier.

## Migration

- No in-place migration is provided or needed: before this decision, only
  synthetic data existed on devices.
- Builds that include this change look for the key under the new Keychain
  service. An existing prototype install, even a Personal Team build that
  keeps `dev.rook.prototype`, reports a missing key and requires a restore.
  Delete its synthetic data or restore an encrypted backup. Do not work
  around this by changing the service back.
- From now on, changing the bundle identifier, the signing team's App ID
  prefix, or the Keychain service is a data-stranding change. It requires a
  new ADR with a migration plan, and it must not ship unless the plan is
  implemented and verified. Exporting an encrypted backup before the change
  and restoring it afterwards is the minimum plan.

## Consequences

- Simulator and CI builds use `com.kafkade.rook` and need no signing.
- Device-readiness step 3 is complete. Step 4 still requires Kafkade
  enrollment and a Kafkade-signed build.
- The App Store name, legal clearance, and production distribution remain
  separate open decisions; this ADR fixes only the technical identity.
