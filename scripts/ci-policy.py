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
    "RookUITests/testUnencryptedExportWarnsBeforeAnyFileAndShares()",
    "RookUITests/testStrongImportPreviewsThenAddsWorkouts()",
    "RookUITests/testStrongImportCanBeRemoved()",
    "RookUITests/testHevyImportPreviewsThenAddsWorkouts()",
    "RookUITests/testBackupRemindersShowTheLastBackupAndTheirSetting()",
    "RookUITests/testBackupNudgeAppearsOnceAfterTheThirdWorkout()",
    "RookUITests/testSavingABackupRecordsItAndACancelOrFailureDoesNot()",
    "RookUITests/testUnencryptedExportsAreSavedAndDontFollowTheRegion()",
    "RookUITests/testATappedBackupReminderOpensCreateEncryptedBackup()",
    "RookUITests/testPlateCalculatorLoadsTheBarFromTheSetRow()",
    "RookUITests/testCapturePlateCalculatorLightDarkAndLargeText()",
    "RookUITests/testInterruptedRestoreAfterMetadataWriteRequiresRetry()",
    "RookUITests/testInterruptedRestoreAfterMetadataSyncRequiresRetry()",
    "RookUITests/testInterruptedRestoreAfterPrepareRequiresRetry()",
    "RookUITests/testInterruptedRestoreAfterKeySaveRequiresRetry()",
    "RookUITests/testInterruptedRestoreBeforeSelectorActivationRequiresRetry()",
    "RookUITests/testInterruptedRestoreAfterSelectorRenameOpensCommittedStore()",
    "RookUITests/testInterruptedRestoreAfterReopenOpensCommittedStore()",
    "RecoveryTests/testMetadataAtomicReplacementAndSynchronization()",
    "RecoveryTests/testMetadataRejectsUnknownOversizedAndSymlinkedState()",
    "RecoveryTests/testMissingAndInvalidKeyRecoveryRetainsOriginalUntilReopen()",
    "RecoveryTests/testEveryLibraryRefusalHasAMessageWithoutAPath()",
    "RecoveryTests/testAWrongDeviceKeyIsExplainedAndChangesNothing()",
    "RecoveryTests/testAnUnreadableProtectionReportIsRefused()",
    "RecoveryTests/testAnInterruptedFirstLaunchFinishesOnTheNextLaunch()",
    "RecoveryTests/testAFirstLaunchFolderRookCantUseIsRefusedUnchanged()",
    "RecoveryTests/testAMissingSelectedLibraryIsNeverRecreated()",
    "RecoveryTests/testAMissingKeyCheckIsRewrittenAndProtectedOnOpen()",
    "RecoveryTests/testEveryRestoreMakesANewLibraryWithANewKey()",
    "RecoveryTests/testRootLibraryFilesFromEarlierBuildsChangeNeitherFilesNorKeychain()",
    "RecoveryTests/testCleanupRemovesFilesSharedCreateLeftInACandidate()",
    "RecoveryTests/testStoreReferencesNameALibraryByItsSixteenByteID()",
    "RecoveryTests/testARetryAfterCorruptMetadataRemovesTheFailedCandidatesKey()",
    "RecoveryTests/testACandidateThatDoesntReopenIsNeverSelected()",
    "RecoveryTests/testACandidateWhoseKeyIsGoneIsNeverSelected()",
    "RecoveryTests/testARetryAfterAnUnreadableCandidateRemovesThatCandidatesKey()",
    "RecoveryTests/testReportedPreparationRestoreFailuresRemainRetryable()",
    "RecoveryTests/testReportedActivationRestoreFailuresRemainRetryable()",
    "RecoveryTests/testCleanupFailureIsWarningNotFailedRestore()",
    "RecoveryTests/testAReplacedLibraryBesideAnotherFileIsRemovedWithOneWarning()",
    "RecoveryTests/testAnOldLibraryHalfRemovedIsFinishedAtTheNextLaunch()",
    "RecoveryTests/testAnOldLibraryWhoseRemovalStopsIsFinishedOnceTheCauseIsGone()",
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
    "RecoveryTests/testTheInfoPlistAccessGroupKeepsASharedKeychainItem()",
    "RecoveryTests/testTheKeyIsKeptByTheSharedKeychainUnderTheLibraryID()",
    "RecoveryTests/testAnExistingKeyItemIsNeverReplaced()",
    "RecoveryTests/testALockedKeychainIsNeverAMissingKey()",
    "RecoveryTests/testEveryLibraryFolderIsProtectedAndKeptOutOfBackups()",
    "RookUITests/testTheAppSwitcherShowsRooksCover()",
    "RookUITests/testRoutinesAreOrganizedIntoFoldersAndDuplicated()",
    "OrganizeTests/testEveryDragMapsToTheArrangementTheDroppedListShows()",
    "OrganizeTests/testNamedDrops()",
    "OrganizeTests/testWithoutFoldersRoutinesMoveInOneList()",
    "ExportFilesTests/testWritesAProtectedFileThenRemovesAndSweeps()",
    "ExportFilesTests/testAFailedWriteLeavesNoFolder()",
    "ExportFilesTests/testASessionKeepsItsFileOnlyWhileSharing()",
    "ExportFilesTests/testZoneSpansFollowDaylightSavingChanges()",
    "RecoveryTests/testARestoredBackupBringsBackTheRoutineFoldersAndOrder()",
}

UI_TEST_CLASS = "RookUITests/"
UI_TEST_SOURCES = "apple/RookUITests/"
# UI tests every pull request with Apple changes runs (docs/ci.md, "Which UI tests run"): log
# a routine across a relaunch, build a workout live, correct a finished one, and one restore
# interrupted before and one after its commit. Keep this list short.
KEY_JOURNEYS = (
    "testExampleWorkoutPersistsAndFinishesIntoHistory",
    "testEmptyWorkoutIsBuiltLiveSurvivesRelaunchAndSavesAsARoutine",
    "testCompletedWorkoutIsCorrectedFromHistory",
    "testInterruptedRestoreAfterPrepareRequiresRetry",
    "testInterruptedRestoreAfterSelectorRenameOpensCommittedStore",
)
# A mistake here can lose data, so a change runs every interrupted-restore test.
# The lockfile is here because it pins SQLCipher.
STORAGE_PATHS = (
    "crates/rook-db/src/", "Cargo.lock", "apple/Rook/Storage.swift", "apple/Rook/RecoveryStorage.swift",
)
FULL_LABEL = "full-ui"
FUNCTION = re.compile(r"^( *)(?:@\w+ +)*(?:(?:private|fileprivate|override|class|static) +)*func (\w+)")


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


def swift_functions(source):
    """Split a Swift test file into {function name: its code} and the code outside functions.

    Comments, blank lines, and attributes outside functions are left out of the latter.
    Overloads share an entry. Relies on the closing brace having its function's indentation."""
    functions, outside = {}, []
    name = indent = None
    for line in source.splitlines():
        if name is None:
            match = FUNCTION.match(line)
            if match:
                indent, name = match[1], match[2]
                functions[name] = functions.get(name, "") + line + "\n"
                if line.rstrip().endswith("}"):
                    name = None
            elif line.strip() and not line.strip().startswith(("//", "@")):
                outside.append(line)
        else:
            functions[name] += line + "\n"
            if line.rstrip() == indent + "}":
                name = None
    return functions, outside


def edited_ui_tests(old, new):
    """The UI tests that differ between two versions of a file, or None when code that any test
    may use changed: an existing helper, setUp or tearDown, or anything outside a function. A
    new helper only matters to the tests that call it, and those were edited to do so."""
    before, outside_before = swift_functions(old)
    after, outside_after = swift_functions(new)
    if old and outside_before != outside_after:
        return None
    changed = {name for name in before.keys() | after.keys() if before.get(name) != after.get(name)}
    if old and any(name.startswith(("setUp", "tearDown")) for name in changed):
        return None
    if any(name in before and name in after and not name.startswith("test") for name in changed):
        return None
    return sorted(name for name in changed if name in after and name.startswith("test"))


def plan_native_tests(event, labels, paths, versions):
    """The UI tests to run beside the recovery suite: "full", or test names. `versions` maps
    each changed UI test source to its (old, new) contents."""
    if event != "pull_request" or FULL_LABEL in labels:
        return "full"
    selected = list(KEY_JOURNEYS)
    if any(path.startswith(STORAGE_PATHS) for path in paths):
        selected += sorted(
            name.removeprefix(UI_TEST_CLASS).removesuffix("()") for name in REQUIRED_NATIVE_TESTS
            if name.startswith(UI_TEST_CLASS + "testInterruptedRestore")
        )
    for old, new in versions.values():
        edited = edited_ui_tests(old, new)
        if edited is None:
            return "full"
        selected += edited
    return " ".join(dict.fromkeys(selected))


def runs_audits(event, labels):
    """Whether to run the accessibility audits. Their verdicts vary from run to run, so nothing a
    pull request changes, not even the audits themselves, runs them."""
    return event in ("schedule", "workflow_dispatch") or (event == "pull_request" and FULL_LABEL in labels)


def selected_ui_tests(plan):
    """The identities a plan selects, or None for the full suite."""
    if plan == "full":
        return None
    names = plan.split()
    if not names or not all(re.fullmatch(r"test\w+", name) for name in names):
        raise ValueError(f"Invalid native test plan: {plan!r}")
    return {f"{UI_TEST_CLASS}{name}()" for name in names}


def required_native_tests(plan):
    selected = selected_ui_tests(plan)
    if selected is None:
        return REQUIRED_NATIVE_TESTS
    return selected | {name for name in REQUIRED_NATIVE_TESTS if not name.startswith(UI_TEST_CLASS)}


def native_arguments(plan):
    """xcodebuild's test selection for a plan; none for the full suite."""
    selected = selected_ui_tests(plan)
    if selected is None:
        return []
    return ["-only-testing:RookRecoveryTests"] + sorted(
        f"-only-testing:RookUITests/{name.removesuffix('()')}" for name in selected
    )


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


def check_native_summary(summary, plan="full"):
    required = len(required_native_tests(plan))
    if (
        summary["result"] != "Passed"
        or summary["failedTests"] != 0
        or summary["skippedTests"] != 0
        or summary["expectedFailures"] != 0
        or summary["passedTests"] < required
        or summary["totalTestCount"] != summary["passedTests"]
    ):
        raise ValueError("The planned native workout/recovery tests did not all pass without skips")


def check_native_tests(tree, plan="full"):
    passed = set()

    def visit(node):
        if node.get("nodeType") == "Test Case" and node.get("result") == "Passed":
            passed.add(node["nodeIdentifier"])
        for child in node.get("children", []):
            visit(child)

    for node in tree["testNodes"]:
        visit(node)
    missing = required_native_tests(plan) - passed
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


def changed_paths(base, head):
    for commit in (base, head):
        if not re.fullmatch(r"[0-9a-f]{40}", commit):
            raise ValueError("PR base/head must be complete commit SHAs")
    result = subprocess.run(
        ["git", "diff", "--no-renames", "--name-only", "-z", f"{base}...{head}"],
        check=True, stdout=subprocess.PIPE,
    )
    return result.stdout.decode().rstrip("\0").split("\0") if result.stdout else []


def classify(event, base, head, tested=False):
    """The job groups to run. `tested`: a full run of this commit has already passed."""
    if event == "pull_request":
        return required_groups(changed_paths(base, head))
    if event == "push":
        # A merge leaves main with exactly the files its pull request tested (strict
        # up-to-date checks), and Apple validation takes half an hour. The nightly run repeats it.
        return ALL_GROUPS - {"apple"}
    if event == "schedule" and tested:
        return NO_GROUPS
    return ALL_GROUPS


def native_plan(event, labels, base, head):
    if event != "pull_request":
        return plan_native_tests(event, labels, [], {})
    paths = changed_paths(base, head)
    fork = subprocess.run(
        ["git", "merge-base", base, head], check=True, stdout=subprocess.PIPE,
    ).stdout.decode().strip()

    def contents(commit, path):
        listed = subprocess.run(
            ["git", "ls-tree", "-z", "--name-only", commit, "--", path], check=True, stdout=subprocess.PIPE,
        )
        if not listed.stdout:
            return ""
        return subprocess.run(
            ["git", "show", f"{commit}:{path}"], check=True, stdout=subprocess.PIPE,
        ).stdout.decode()

    versions = {
        path: (contents(fork, path), contents(head, path))
        for path in paths if path.startswith(UI_TEST_SOURCES)
    }
    return plan_native_tests(event, labels, paths, versions)


# kafkade-core's conventions: commit the one Package.resolved that pins KafkadeKit, nothing else of
# the generated Xcode project (specs/009-kafkade-core-v021).
PACKAGE_RESOLVED = "apple/Rook.xcodeproj/project.xcworkspace/xcshareddata/swiftpm/Package.resolved"


def check_files():
    result = subprocess.run(["git", "ls-files", "-z"], check=True, stdout=subprocess.PIPE)
    forbidden = []
    for name in result.stdout.decode().split("\0"):
        if not name or name == PACKAGE_RESOLVED:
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
        "command", choices=(
            "classify", "gate", "title", "files", "native-arguments", "native-result", "native-tests",
            "host-deployment",
        )
    )
    args = parser.parse_args()
    # check-apple.sh runs the full suite unless CI passes it a plan.
    plan = os.environ.get("NATIVE_TESTS") or "full"
    if args.command == "classify":
        event, base, head = (os.environ.get(name, "") for name in ("EVENT_NAME", "BASE_SHA", "HEAD_SHA"))
        groups = classify(event, base, head, tested=os.environ.get("ALREADY_TESTED") == "true")
        value = "".join(f"{group}={str(group in groups).lower()}\n" for group in CODE_GROUPS)
        labels = os.environ.get("LABELS", "").splitlines()
        value += f"native-tests={native_plan(event, labels, base, head)}\n"
        value += f"audits={str(runs_audits(event, labels)).lower()}\n"
        with Path(os.environ["GITHUB_OUTPUT"]).open("a") as output:
            output.write(value)
        print(value, end="")
    elif args.command == "gate":
        check_gate(json.loads(os.environ["NEEDS_JSON"]))
        print("All required checks passed; only explicitly allowed jobs were skipped.")
    elif args.command == "title":
        if not PR_TITLE.fullmatch(os.environ["PR_TITLE"]):
            raise ValueError("PR title must use feat:, fix:, docs:, test:, refactor:, or chore: (optional scope/!)")
    elif args.command == "native-arguments":
        print("\n".join(native_arguments(plan)))
    elif args.command == "native-result":
        summary = json.load(sys.stdin)
        check_native_summary(summary, plan)
        print(f"Native suite passed: {summary['passedTests']} tests without skips")
    elif args.command == "native-tests":
        check_native_tests(json.load(sys.stdin), plan)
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
