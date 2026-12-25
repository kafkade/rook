"""Classify changes and fail closed when a required CI prerequisite is absent."""

import argparse
import json
import os
from pathlib import Path, PurePosixPath
import re
import subprocess
import sys

CODE_GROUPS = ("rust", "dependencies", "apple")
JOB_GROUPS = {"rust": "rust", "msrv": "rust", "dependencies": "dependencies", "apple": "apple"}
CODE_JOBS = tuple(JOB_GROUPS)
ALWAYS_JOBS = ("classify", "hygiene")
ALL_GROUPS = frozenset(CODE_GROUPS)
NO_GROUPS = frozenset()
# Checked by Repository hygiene, which runs on every PR; no code job reads them.
HYGIENE_ONLY = frozenset({
    ".gitignore", "LICENSE", "package.json", "package-lock.json", ".markdownlint-cli2.jsonc",
    ".github/CODEOWNERS", ".github/dependabot.yml", "scripts/check-repository.sh",
})
APPLE_SCRIPTS = frozenset({
    "scripts/check-apple.sh", "scripts/build-apple.sh", "scripts/simulator.py", "scripts/app-icon.sh",
    "scripts/wait-for-xcodebuild.sh",
})
PR_TITLE = re.compile(r"^(feat|fix|docs|test|refactor|chore)(\([^()\n]+\))?!?: \S[^\n]*$")
REQUIRED_NATIVE_TESTS = {
    "RookUITests/testExampleWorkoutPersistsAndFinishesIntoHistory()",
    "RookUITests/testWarmUpsAreAddedFromTheExerciseMenu()",
    "RookUITests/testRecordIsMarkedWhenSetAndListedInProgress()",
    "RookUITests/testExerciseHistoryCombinesRoutinesAndDescribesItsCharts()",
    "RookUITests/testEmptyFirstRunHasNoFabricatedHistory()",
    "RookUITests/testInvalidRoutineShowsAnActionableErrorAboveTheEditor()",
    "RookUITests/testLibraryPickerSearchesAliasesAndLinksAnExercise()",
    "RookUITests/testCustomExercisesAreCreatedMergedAndArchivedWithHistoryKept()",
    "RookUITests/testMergingFromAnOpenRoutineEditorKeepsItsEntryLinked()",
    "RookUITests/testExerciseCreatedFromTheEditorPickerStaysLinked()",
    "RookUITests/testRestAdjustsAndPausingStopsTheWorkoutClock()",
    "RookUITests/testSetKindEffortAndNotesAreRecordedWhileLogging()",
    "RookUITests/testTimedAndAssistedSetsUseTailoredRowsAndReadBackAsEntered()",
    "RookUITests/testRenamingATimedRowKeepsTheNewRepTargets()",
    "RookUITests/testEditedSetValuesAutosaveBeforeCompletion()",
    "RookUITests/testCaptureRouteMarkersLightDarkAndLargeText()",
    "RookUITests/testCompletedWorkoutIsCorrectedFromHistory()",
    "RookUITests/testDeletingAWorkoutAsksForConfirmation()",
    "RookUITests/testEditedTimingChangesDuration()",
    "RookUITests/testPlateCalculatorLoadsTheBarFromTheSetRow()",
    "RookUITests/testCapturePlateCalculatorLightDarkAndLargeText()",
    "RookUITests/testInterruptedRestoreAfterMetadataWriteRequiresRetry()",
    "RookUITests/testInterruptedRestoreAfterMetadataSyncRequiresRetry()",
    "RookUITests/testInterruptedRestoreAfterPrepareRequiresRetry()",
    "RookUITests/testInterruptedRestoreAfterKeySaveRequiresRetry()",
    "RookUITests/testInterruptedRestoreBeforeSelectorActivationRequiresRetry()",
    "RookUITests/testInterruptedRestoreAfterSelectorRenameOpensCommittedStore()",
    "RookUITests/testInterruptedRestoreAfterReopenOpensCommittedStore()",
    "RookUITests/testInterruptedRestoreAfterTransactionCommitOpensCommittedStore()",
    "RecoveryTests/testMetadataAtomicReplacementAndSynchronization()",
    "RecoveryTests/testMetadataRejectsUnknownOversizedAndSymlinkedState()",
    "RecoveryTests/testMissingAndInvalidKeyRecoveryRetainsOriginalUntilReopen()",
    "RecoveryTests/testReportedPreparationRestoreFailuresRemainRetryable()",
    "RecoveryTests/testReportedActivationRestoreFailuresRemainRetryable()",
    "RecoveryTests/testCleanupFailureIsWarningNotFailedRestore()",
    "RecoveryTests/testClosedReadableOriginalReopensAfterPreparationFailure()",
    "RecoveryTests/testPendingRestoreCannotMasqueradeAsANewRestore()",
    "RecoveryTests/testRepeatedRecoveryPreservesOldestOriginalUntilVerification()",
    "RecoveryTests/testNotificationFailureDoesNotInvalidateRestoreAndExpiredAlertsStayOff()",
    "RecoveryTests/testRestoreDrainsOldNotificationAddsBeforeWithdrawal()",
    "RecoveryTests/testRejectedBackupAndCancelledBarrierPreserveOriginal()",
    "RecoveryTests/testStaleEpochCannotMutateRestoredSameIDSet()",
    "RecoveryTests/testCorruptMetadataRecoveryPreservesUnknownArtifacts()",
    "RecoveryTests/testCoveredCompletionClearsEditsButDefersSuccess()",
    "RecoveryTests/testRevertTypedDuringInFlightWriteStillSaves()",
    "RecoveryTests/testLockScreenRestSurfacesFollowPrivacyAndEndWithTheWorkout()",
}


def path_groups(value):
    """Return the code job groups a changed path can affect; unrecognized paths affect all."""
    path = PurePosixPath(value)
    parts = path.parts
    if not parts or path.is_absolute() or ".." in parts:
        return ALL_GROUPS
    top = parts[0]
    if path.suffix == ".md" and (
        len(parts) == 1
        or top in ("docs", "brand")
        or value == ".github/pull_request_template.md"
        or parts[:2] == (".impeccable", "surfaces")
    ):
        return NO_GROUPS
    # Spec Kit artifacts and issue forms are never built.
    if top in ("specs", ".specify", ".claude") or parts[:2] == (".github", "ISSUE_TEMPLATE"):
        return NO_GROUPS
    if value in HYGIENE_ONLY:
        return NO_GROUPS
    if value in ("Cargo.toml", "Cargo.lock", "rust-toolchain.toml") or (
        top == "crates" and path.name == "Cargo.toml"
    ):
        return ALL_GROUPS
    if value == "deny.toml":
        return frozenset({"dependencies"})
    if value == "scripts/check-rust.sh":
        return frozenset({"rust"})
    if top == "crates" and len(parts) >= 3:
        # Integration tests and benches are not linked into the app's FFI library.
        if len(parts) > 3 and parts[2] in ("tests", "benches"):
            return frozenset({"rust"})
        return frozenset({"rust", "apple"})
    if top in ("apple", "brand") or value in APPLE_SCRIPTS:
        return frozenset({"apple"})
    return ALL_GROUPS


def required_groups(paths):
    if not paths:
        raise ValueError("An empty change list cannot be classified as documentation-only")
    groups = set()
    for value in paths:
        groups |= path_groups(value)
    return frozenset(groups)


def check_gate(needs):
    expected = set(ALWAYS_JOBS + CODE_JOBS)
    if set(needs) != expected:
        raise ValueError("CI prerequisite list changed without updating the gate policy")
    for job in ALWAYS_JOBS:
        if needs[job]["result"] != "success":
            raise ValueError(f"Required job {job}: {needs[job]['result']}")
    outputs = needs["classify"]["outputs"]
    for group in CODE_GROUPS:
        if outputs.get(group) not in ("true", "false"):
            raise ValueError(f"Missing or invalid change-classification output for {group}")
    for job, group in JOB_GROUPS.items():
        required = "success" if outputs[group] == "true" else "skipped"
        if needs[job]["result"] != required:
            raise ValueError(f"Job {job}: expected {required}, got {needs[job]['result']}")


def check_native_summary(summary):
    if (
        summary["result"] != "Passed"
        or summary["failedTests"] != 0
        or summary["skippedTests"] != 0
        or summary["expectedFailures"] != 0
        or summary["passedTests"] < len(REQUIRED_NATIVE_TESTS)
        or summary["totalTestCount"] != summary["passedTests"]
    ):
        raise ValueError("The complete native workout/recovery suite did not pass without skips")


def check_native_tests(tree):
    passed = set()

    def visit(node):
        if node.get("nodeType") == "Test Case" and node.get("result") == "Passed":
            passed.add(node["nodeIdentifier"])
        for child in node.get("children", []):
            visit(child)

    for node in tree["testNodes"]:
        visit(node)
    missing = REQUIRED_NATIVE_TESTS - passed
    if missing:
        raise ValueError("Required native tests absent or unsuccessful: " + ", ".join(sorted(missing)))


def check_host_deployment(headers):
    count = 0
    for command in headers.split("Load command"):
        if re.search(r"\bcmd LC_BUILD_VERSION\b", command):
            platform = re.search(r"^\s*platform (\S+)\s*$", command, re.MULTILINE)
            minimum = re.search(r"^\s*minos (\S+)\s*$", command, re.MULTILINE)
            if platform is None or platform[1].lower() != "macos":
                raise ValueError("Host archive contains a non-macOS or missing platform")
        elif re.search(r"\bcmd LC_VERSION_MIN_MACOSX\b", command):
            minimum = re.search(r"^\s*version (\S+)\s*$", command, re.MULTILINE)
        else:
            continue
        if minimum is None or not re.fullmatch(r"\d+(\.\d+){0,2}", minimum[1]):
            raise ValueError("Host object has invalid deployment metadata")
        version = tuple(int(part) for part in minimum[1].split("."))
        version += (0,) * (3 - len(version))
        if version > (14, 0, 0):
            raise ValueError(f"Host object requires macOS {minimum[1]}, above RookKit's macOS 14 floor")
        count += 1
    if count == 0:
        raise ValueError("Host deployment metadata is missing; compatibility was not checked")
    return count


def classify(event, base, head):
    if event != "pull_request":
        return ALL_GROUPS
    for commit in (base, head):
        if not re.fullmatch(r"[0-9a-f]{40}", commit):
            raise ValueError("PR base/head must be complete commit SHAs")
    result = subprocess.run(
        ["git", "diff", "--no-renames", "--name-only", "-z", f"{base}...{head}"],
        check=True, stdout=subprocess.PIPE,
    )
    return required_groups(result.stdout.decode().rstrip("\0").split("\0") if result.stdout else [])


def check_files():
    result = subprocess.run(["git", "ls-files", "-z"], check=True, stdout=subprocess.PIPE)
    forbidden = []
    for name in result.stdout.decode().split("\0"):
        if not name:
            continue
        path = PurePosixPath(name)
        if (
            path.parts[0] in ("target", "node_modules")
            or name.startswith(("apple/Rook.xcodeproj/", ".impeccable/review/", ".impeccable/build/"))
            or name.startswith(("apple/RookKit/Sources/RookKit/Generated/", "apple/RookKit/Sources/RookFFI/"))
            or path.name.startswith(".env")
            or name.endswith((".local.md", ".sqlite", ".sqlite-journal", ".sqlite-wal", ".sqlite-shm",
                              ".rook.age", ".p12", ".p8", ".pem", ".key", ".pfx",
                              ".mobileprovision", ".tfstate", ".tfplan"))
            or ".tfstate." in path.name
            or "xcuserdata" in path.parts
        ):
            forbidden.append(name)
    if forbidden:
        raise ValueError("Forbidden tracked artifacts: " + ", ".join(forbidden))


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "command", choices=("classify", "gate", "title", "files", "native-result", "native-tests", "host-deployment")
    )
    args = parser.parse_args()
    if args.command == "classify":
        groups = classify(os.environ["EVENT_NAME"], os.environ.get("BASE_SHA", ""), os.environ.get("HEAD_SHA", ""))
        value = "".join(f"{group}={str(group in groups).lower()}\n" for group in CODE_GROUPS)
        with Path(os.environ["GITHUB_OUTPUT"]).open("a") as output:
            output.write(value)
        print(value, end="")
    elif args.command == "gate":
        check_gate(json.loads(os.environ["NEEDS_JSON"]))
        print("All required checks passed; only explicitly allowed jobs were skipped.")
    elif args.command == "title":
        if not PR_TITLE.fullmatch(os.environ["PR_TITLE"]):
            raise ValueError("PR title must use feat:, fix:, docs:, test:, refactor:, or chore: (optional scope/!)")
    elif args.command == "native-result":
        summary = json.load(sys.stdin)
        check_native_summary(summary)
        print(f"Native suite passed: {summary['passedTests']} tests without skips")
    elif args.command == "native-tests":
        check_native_tests(json.load(sys.stdin))
        print("All required native workout and recovery test identities passed")
    elif args.command == "host-deployment":
        count = check_host_deployment(sys.stdin.read())
        print(f"Host deployment verified: {count} Mach-O records require macOS 14 or earlier")
    else:
        check_files()


if __name__ == "__main__":
    try:
        main()
    except (ValueError, KeyError, OSError, subprocess.CalledProcessError) as error:
        sys.exit(str(error))
