# CI on a self-hosted Mac (temporary)

When GitHub's hosted macOS runners are short of capacity, the macOS jobs of
`.github/workflows/ci.yml` can run on the maintainer's own Mac instead. It's a switch, not a second CI: the
jobs, their names, and the `CI Pass` gate stay the same, so branch protection
(`kafkade/github-infra`) needs no change. Turn it off again once hosted runners recover.

| Job              | Hosted runner           | On the self-hosted Mac                                                       |
| ---------------- | ----------------------- | ---------------------------------------------------------------------------- |
| Apple validation | `macos-26` (Xcode 26.6) | `scripts/check-apple.sh` with the Mac's Xcode and a simulator only rook uses |

## How the switch works

- The repository variable `MACOS_RUNNER` holds the runner's labels as a JSON list. When it's
  unset, the macOS jobs run on GitHub's images as before.
- The `Classify changes` job decides once per run and logs its choice as a notice. Only manual
  runs and pull requests from this repository's own branches go to the self-hosted Mac. The
  nightly run always uses GitHub's runners, and a merge to `main` doesn't run Apple validation
  ([which UI tests run](ci.md#which-ui-tests-run)).
- **A fork's pull request always runs on GitHub's runners**, because the repository is public
  and a self-hosted runner runs a pull request's code on the maintainer's Mac, as the
  maintainer's user.
- On the self-hosted Mac, `DEVELOPER_DIR` is `MACOS_RUNNER_DEVELOPER_DIR` (or the default
  `/Applications/Xcode.app`), and the simulator is `MACOS_RUNNER_SIMULATOR_UDID` (through
  `SIMULATOR_UDID`, which `scripts/simulator.py` already honours) instead of the pinned
  iPhone 17 Pro and iOS 26.5 runtime.
- Before the Apple job builds, and again right before it tests, `scripts/wait-for-xcodebuild.sh`
  waits up to 30 minutes for other `xcodebuild test` runs on the Mac to finish. Concurrent UI test runs share testmanagerd and the desktop, and
  fail each other.
- The Rust build cache is neither restored nor saved on the self-hosted Mac, so nothing built
  there reaches a later hosted run (the cache key pins Xcode 26.6; see
  [Trust and dependency maintenance](ci.md#trust-and-dependency-maintenance)). Builds there
  start from scratch each run.

## Set up the runner

1. **Require approval for every outside contributor's workflow runs** while the runner is
   registered (a second guard behind the fork check above) (already the policy for rook):

   ```bash
   gh api -X PUT repos/kafkade/rook/actions/permissions/fork-pr-contributor-approval \
     -f approval_policy=all_external_contributors
   ```

2. **Download and register the runner** in a folder of its own (one per repository: a
   personal account can't share a runner between repositories). On GitHub, open *Settings →
   Actions → Runners → New self-hosted runner*, choose *macOS* and *ARM64*, and follow the
   *Download* commands into `~/actions-runner-rook`. Then configure it with a `rook-mac`
   label (the `self-hosted`, `macOS`, and `ARM64` labels are added automatically). The page
   shows a registration token, or get one with
   `gh api -X POST repos/kafkade/rook/actions/runners/registration-token -q .token`:

   ```bash
   cd ~/actions-runner-rook
   ./config.sh --url https://github.com/kafkade/rook --token <token> \
     --name rook-mac --labels rook-mac --work _work --unattended
   ```

   `config.sh` records the current `PATH` in `.path`; the jobs need Homebrew (`/opt/homebrew/bin`), rustup, and `python3` on it. Check with
   `cat ~/actions-runner-rook/.path`.

3. **Keep CI out of your own Rust setup.** Give the runner its own cargo and rustup homes in
   its `.env` file, so jobs install toolchains and download crates there instead of in
   `~/.cargo` and `~/.rustup`:

   ```bash
   cat >> ~/actions-runner-rook/.env <<'ENV'
   CARGO_HOME=/Users/<you>/actions-runner-rook/_rust/cargo
   RUSTUP_HOME=/Users/<you>/actions-runner-rook/_rust/rustup
   ENV
   ```

   Use absolute paths (`.env` doesn't expand `~` or `$HOME`). The first job downloads a
   toolchain into them.

4. **Let UI tests run without prompts** (once per Mac):

   ```bash
   sudo automationmodetool enable-automationmode-without-authentication
   ```

5. **Start the runner in your logged-in session.** UI tests need a desktop session, so run it
   interactively in a Terminal window with `./run.sh`, or as a launch agent that runs while
   you're logged in:

   ```bash
   ./svc.sh install && ./svc.sh start
   ```

6. **Switch the jobs to the runner:**

   ```bash
   gh variable set MACOS_RUNNER_SIMULATOR_UDID -R kafkade/rook \
     --body "$(xcrun simctl list devices available | sed -n 's/.*rook UI tests (iPhone 17 Pro) (\([0-9A-F-]*\)).*/\1/p')"
   gh variable set MACOS_RUNNER -R kafkade/rook --body '["self-hosted", "macOS", "ARM64", "rook-mac"]'
   ```

7. **Re-run waiting checks.** Jobs already queued for a hosted runner stay queued: cancel the
   run and start a new one (push a commit, or close and reopen the pull request), so the
   runner is chosen again.

## While it runs

- Keep the Mac awake and logged in (`caffeinate -dims` in another Terminal window). The UI tests
  run in the simulator, so they don't take over the pointer or keyboard.
- One runner runs one job at a time, so the macOS jobs run one after another. Runners of other
  repositories on the same Mac run in parallel with it; the wait step above keeps their UI test
  runs apart.
- GitHub's runner is pinned to Xcode 26.6; the self-hosted Mac runs the Xcode it has, and
  `scripts/check-apple.sh` reports the difference as a warning instead of failing. Treat a
  self-hosted pass as evidence for that Xcode only (see
  [Differences between local and hosted runs](ci.md#differences-between-local-and-hosted-runs)).
- Builds stay in `~/actions-runner-rook/_work` and toolchains in
  `~/actions-runner-rook/_rust`; delete them to reclaim the space.

## Turn it off

```bash
gh variable delete MACOS_RUNNER -R kafkade/rook
gh variable delete MACOS_RUNNER_SIMULATOR_UDID -R kafkade/rook
gh variable delete MACOS_RUNNER_DEVELOPER_DIR -R kafkade/rook   # if set
cd ~/actions-runner-rook && ./svc.sh stop && ./svc.sh uninstall   # if installed as a service
./config.sh remove --token "$(gh api -X POST repos/kafkade/rook/actions/runners/remove-token -q .token)"
```

New runs use GitHub's runners as soon as `MACOS_RUNNER` is gone.
