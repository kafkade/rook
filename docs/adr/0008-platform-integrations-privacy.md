# ADR 0008: Privacy rules for platform integrations

Status: Accepted. Date: 2026-12-03.

## Context

The roadmap adds Live Activities, widgets, App Intents, Apple Health, Apple
Watch, and later location. Each surfaces workout data outside the encrypted
store or outside the unlocked app. Live Activities in particular are visible
to anyone who can see the Lock Screen and persist for hours.

## Decision

- **Opt-in and local:** every integration is optional and works without a
  network or account. Core logging never depends on one.
- **Minimal exposure by default:** the rest-timer Live Activity and locked
  widgets show the countdown or generic state only. Exercise names, weights,
  and history on those surfaces are an explicit opt-in setting.
- **Apple Health:** request permission per data type, only when the feature
  using it is enabled. Writing completed workouts comes first; reads (body
  weight, heart rate, HRV, sleep) are added with the features that use them.
  Data read from Health is stored only in the encrypted store and leaves the
  device only through a user-initiated export.
- **App Intents and Shortcuts:** expose actions (start routine, complete set,
  start rest) without returning workout history to other apps unless the
  user builds that shortcut deliberately.
- **Apple Watch:** WatchConnectivity between the user's own devices; the Watch
  store uses data protection and its own key handling, designed in its issue
  before implementation.
- **Location (2.0):** when-in-use permission with background updates only
  during a recorded activity; privacy zones trim exported tracks (ADR 0010).
- **Network integrations** (for example Strava upload) each require their own
  ADR covering credentials, what leaves the device, and revocation.

Applied in #23/#24: the generic rest Live Activity is on by default and can
be turned off in Settings; it and rest notifications show the exercise name
only with the "Show exercise on Lock Screen" opt-in. The Live Activity
extension receives only the countdown and that optional name and has no
store, Keychain, or App Group access.

## Consequences

- Each integration issue states its exposure surface and defaults.
- Keychain/database lock behavior must be checked for every background or
  locked-device surface, so that no integration weakens the unlock
  requirement.
