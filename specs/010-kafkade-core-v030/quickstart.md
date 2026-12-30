# Quickstart: validate spec 010

**Plan**: [plan.md](plan.md) | **Contract**: [contracts/interfaces.md](contracts/interfaces.md)

Commands come from [docs/ci.md](../../docs/ci.md). Use a dedicated simulator for Apple checks
(`SIMULATOR_UDID`), and check `ps` for other projects' `xcodebuild` UI runs first.

## 1. Versions

```bash
cargo tree -i kafkade-store -e normal
cargo tree -i kafkade-testkit -e dev
grep -A3 '"kafkade-core"' apple/Rook.xcodeproj/project.xcworkspace/xcshareddata/swiftpm/Package.resolved
cargo deny check
```

Expected: every `kafkade-*` at `0.3.0` from `?tag=v0.3.0`, `kafkade-testkit` dev-only, KafkadeKit
`0.3.0`, deny clean.

## 2. Rust

```bash
bash scripts/check-rust.sh
cargo test -p rook-db shared_checks
cargo test -p rook-db --test workout_store a_library_with_no_rook_migrations_is_refused_unchanged
```

Expected: all pass, including `c3_c4_an_interrupted_first_launch_resumes` and the mapping and folder
classification tests ([data model](data-model.md)).

## 3. Apple

```bash
python3 scripts/install-tools.py xcodegen
SIMULATOR_UDID=<dedicated simulator> bash scripts/check-apple.sh
```

Expected: every native test passes, including the new first-launch recovery tests and the missing
selected library test; the Release scan finds no test-only kafkade code.

## 4. By hand (optional)

On a simulator, install a Debug build, launch, and end the app (`xcrun simctl terminate`) as soon
as the start screen begins to appear; repeat a few times. Every relaunch reaches the empty start
screen, never "files it doesn't recognise".

## 5. Repository

```bash
bash scripts/check-repository.sh
```
