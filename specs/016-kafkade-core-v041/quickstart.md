# Quickstart: Adopt kafkade-core v0.4.1

Synthetic data only. Run on the dedicated rook UI-test simulator.

## 1. Versions

```sh
cargo tree -i kafkade-store | head -1            # kafkade-store v0.4.1
cargo tree -e dev -i kafkade-testkit | head -1   # kafkade-testkit v0.4.1
grep -A3 '"kafkadekit"' apple/Rook.xcodeproj/project.xcworkspace/xcshareddata/swiftpm/Package.resolved   # 0.4.1
grep -rn 'v0\.4\.0\|0\.4\.0' Cargo.toml apple/project.yml docs/dependencies.md SECURITY.md                # nothing
cargo deny check
```

## 2. Checks

```sh
bash scripts/check-rust.sh
bash scripts/check-repository.sh
SIMULATOR_UDID=<rook UI test simulator> bash scripts/check-apple.sh
```

Expected: all pass; the removal tests in `RecoveryTests` match [research R5](research.md#r5-what-rooks-removal-tests-become).

## 3. Review

- No `unlink`, `rmdir` or `removeItem` of a library file, leftover, lease's file or library folder in `apple/Rook`
  (SC-004); `removeStore` calls `removeLibrary()` only.
- No `print` or `Logger` in the changed code; messages carry no path or id.

## 4. By hand, on the simulator

1. Launch the `history-correction` fixture, create an encrypted backup, then restore it.
2. In the simulator's data container, `Library/Application Support/Rook/stores/` holds one folder: the restored
   library's. The replaced one is gone.
3. Restore again after putting a file named `note.txt` in the current library's folder: after the restore, that
   folder stays with only `note.txt`, and rook shows one warning that an old library's folder was kept. Relaunch: no
   warning again.
