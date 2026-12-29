import copy
import importlib.util
from pathlib import Path
import subprocess
import unittest
from unittest.mock import patch

SCRIPTS = Path(__file__).resolve().parent.parent


def load(name):
    spec = importlib.util.spec_from_file_location(name, SCRIPTS / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


policy = load("ci-policy")
simulator = load("simulator")


RUST, DEPS, APPLE = "rust", "dependencies", "apple"


def needs(groups=policy.ALL_GROUPS):
    result = {
        job: {"result": "success" if group in groups else "skipped"}
        for job, group in policy.JOB_GROUPS.items()
    }
    result.update({
        "classify": {
            "result": "success",
            "outputs": {group: str(group in groups).lower() for group in policy.CODE_GROUPS},
        },
        "hygiene": {"result": "success"},
    })
    return result


class ClassificationTests(unittest.TestCase):
    def assertGroups(self, paths, expected):
        self.assertEqual(policy.required_groups(paths), frozenset(expected))

    def test_documentation_spec_kit_and_hygiene_paths_skip_code_jobs(self):
        for path in (
            "README.md", "CLAUDE.md", "docs/ci.md", "docs/specs/0001-x.md",
            ".github/pull_request_template.md", ".github/ISSUE_TEMPLATE/feature.yml",
            ".impeccable/surfaces/active-workout.md", "brand/brand-guidelines.md",
            "specs/001-backup-reminders/spec.md", "specs/001-backup-reminders/contracts/api.yaml",
            ".specify/scripts/bash/common.sh", ".claude/skills/speckit-plan/SKILL.md",
            "package-lock.json", ".markdownlint-cli2.jsonc", ".github/dependabot.yml",
            "scripts/check-repository.sh", ".gitignore",
        ):
            with self.subTest(path=path):
                self.assertGroups([path], ())

    def test_rust_tests_skip_apple_and_dependency_policy(self):
        self.assertGroups(["crates/rook-db/tests/workout_store.rs"], (RUST,))
        self.assertGroups(["scripts/check-rust.sh"], (RUST,))

    def test_crate_sources_and_embedded_data_also_rebuild_the_app(self):
        for path in (
            "crates/rook-core/src/library.rs", "crates/rook-core/data/exercises.json",
            "crates/rook-ffi/uniffi.toml",
        ):
            with self.subTest(path=path):
                self.assertGroups([path], (RUST, APPLE))

    def test_manifests_toolchain_ci_and_unknown_paths_run_everything(self):
        for path in (
            "Cargo.lock", "Cargo.toml", "crates/rook-db/Cargo.toml", "rust-toolchain.toml",
            ".github/workflows/ci.yml", "scripts/ci-policy.py", "scripts/tests/test_ci_policy.py",
            "scripts/tool-versions.json", "scripts/install-tools.py", "crates/README.md",
            "new-directory/notes.md", "docs/image.png", "scripts/README.md",
            "/etc/passwd", "../outside.md",
        ):
            with self.subTest(path=path):
                self.assertGroups(["README.md", path], policy.CODE_GROUPS)

    def test_dependency_policy_only(self):
        self.assertGroups(["deny.toml"], (DEPS,))

    def test_apple_sources_brand_assets_and_scripts_run_only_apple(self):
        for path in (
            "apple/project.yml", "apple/Rook/Storage.swift", "brand/assets/glyph.svg",
            "scripts/build-apple.sh", "scripts/check-apple.sh", "scripts/simulator.py",
            "scripts/app-icon.sh", "scripts/wait-for-xcodebuild.sh",
        ):
            with self.subTest(path=path):
                self.assertGroups([path], (APPLE,))

    def test_groups_are_the_union_across_the_diff(self):
        self.assertGroups(
            ["docs/ci.md", "crates/rook-db/tests/a.rs", "apple/Rook/A.swift", "deny.toml"],
            policy.CODE_GROUPS,
        )
        self.assertGroups(["crates/rook-db/tests/a.rs", "apple/Rook/A.swift"], (RUST, APPLE))

    def test_empty_classification_fails(self):
        with self.assertRaises(ValueError):
            policy.required_groups([])

    def test_merges_leave_out_apple_and_other_events_run_everything(self):
        self.assertEqual(policy.classify("push", "", ""), {RUST, DEPS})
        self.assertEqual(policy.classify("push", "", "", tested=True), {RUST, DEPS})
        self.assertEqual(policy.classify("workflow_dispatch", "", "", tested=True), policy.ALL_GROUPS)
        self.assertEqual(policy.classify("schedule", "", ""), policy.ALL_GROUPS)
        self.assertEqual(policy.classify("schedule", "", "", tested=True), frozenset())

    def test_invalid_commit_cannot_become_a_git_option(self):
        with self.assertRaises(ValueError):
            policy.classify("pull_request", "--output=/tmp/x", "b" * 40)

    def test_diff_disables_rename_detection_and_preserves_filenames(self):
        response = subprocess.CompletedProcess([], 0, stdout=b"old.rs\0new.md\0")
        with patch.object(policy.subprocess, "run", return_value=response) as run:
            self.assertEqual(policy.classify("pull_request", "a" * 40, "b" * 40), policy.ALL_GROUPS)
            self.assertIn("--no-renames", run.call_args.args[0])
            self.assertIn("-z", run.call_args.args[0])

    def test_unrecognized_empty_diff_fails(self):
        response = subprocess.CompletedProcess([], 0, stdout=b"")
        with patch.object(policy.subprocess, "run", return_value=response):
            with self.assertRaises(ValueError):
                policy.classify("pull_request", "a" * 40, "b" * 40)


class NativePlanTests(unittest.TestCase):
    SOURCE = """import XCTest

final class RookUITests: XCTestCase {
    /// About A.
    @MainActor
    func testA() throws {
        if true {
            tap()
        }
    }

    @MainActor
    func testB() throws {
        helper()
    }

    private func helper() {
        tap()
    }
}
"""

    def edited(self, *replacements):
        new = self.SOURCE
        for old_text, new_text in replacements:
            self.assertIn(old_text, new)
            new = new.replace(old_text, new_text, 1)
        return policy.edited_ui_tests(self.SOURCE, new)

    def plan(self, event="pull_request", labels=(), paths=("apple/Rook/A.swift",), versions=None):
        return policy.plan_native_tests(event, labels, paths, versions or {})

    def test_only_edited_and_new_tests_are_selected(self):
        self.assertEqual(self.edited(), [])
        self.assertEqual(self.edited(("            tap()\n", "            swipe()\n")), ["testA"])
        self.assertEqual(self.edited(("/// About A.", "/// More about A.")), [])
        added = "    func testC() throws {\n        fresh()\n    }\n\n    private func fresh() {\n    }\n\n"
        self.assertEqual(self.edited(("    private func helper", added + "    private func helper")), ["testC"])
        self.assertEqual(self.edited(("    func testB() throws {\n        helper()\n    }\n", "")), [])
        self.assertEqual(policy.edited_ui_tests("", self.SOURCE), ["testA", "testB"])

    def test_shared_code_selects_everything(self):
        self.assertIsNone(self.edited(("func helper() {\n        tap()", "func helper() {\n        swipe()")))
        self.assertIsNone(self.edited(("import XCTest\n", "import XCTest\nlet timeout = 5\n")))
        setup = "    override func setUp() {\n        launch()\n    }\n\n"
        self.assertIsNone(self.edited(("    private func helper", setup + "    private func helper")))
        self.assertIsNone(policy.edited_ui_tests(
            self.SOURCE.replace("    private func helper", setup + "    private func helper"), self.SOURCE))
        self.assertEqual(self.plan(versions={"x": (self.SOURCE, self.SOURCE.replace("import XCTest", "import UIKit"))}), "full")

    def test_the_real_ui_tests_are_all_recognized(self):
        source = (SCRIPTS.parent / "apple/RookUITests/RookUITests.swift").read_text()
        functions, _ = policy.swift_functions(source)
        required = {
            name.removeprefix("RookUITests/").removesuffix("()")
            for name in policy.REQUIRED_NATIVE_TESTS if name.startswith("RookUITests/")
        }
        self.assertLessEqual(required | set(policy.KEY_JOURNEYS), set(functions))
        self.assertEqual(source.count("func test"), sum(name.startswith("test") for name in functions))

    def test_pull_requests_run_key_journeys_and_other_events_everything(self):
        self.assertEqual(self.plan().split(), list(policy.KEY_JOURNEYS))
        self.assertEqual(self.plan(labels=("ci", "not-full-ui")).split(), list(policy.KEY_JOURNEYS))
        self.assertEqual(self.plan(labels=("ci", "full-ui")), "full")
        for event in ("push", "schedule", "workflow_dispatch"):
            with self.subTest(event=event):
                self.assertEqual(self.plan(event=event), "full")

    def test_audits_run_nightly_by_hand_and_with_the_label_only(self):
        self.assertTrue(policy.runs_audits("schedule", ()))
        self.assertTrue(policy.runs_audits("workflow_dispatch", ()))
        self.assertTrue(policy.runs_audits("pull_request", ("ci", "full-ui")))
        self.assertFalse(policy.runs_audits("pull_request", ("ci",)))
        self.assertFalse(policy.runs_audits("push", ()))

    def test_edited_tests_are_added_once(self):
        versions = {"x": ("", self.SOURCE.replace("testB", policy.KEY_JOURNEYS[0]))}
        self.assertEqual(self.plan(versions=versions).split(), [*policy.KEY_JOURNEYS, "testA"])

    def test_storage_changes_run_every_interrupted_restore(self):
        for path in (
            "crates/rook-db/src/lib.rs", "Cargo.lock", "apple/Rook/Storage.swift",
            "apple/Rook/RecoveryStorage.swift",
        ):
            with self.subTest(path=path):
                selected = self.plan(paths=(path,)).split()
                self.assertEqual(sum(name.startswith("testInterruptedRestore") for name in selected), 7)
                self.assertEqual(len(selected), len(set(selected)))

    def test_selection_always_includes_the_recovery_suite(self):
        self.assertEqual(policy.native_arguments("full"), [])
        self.assertEqual(policy.native_arguments("testA"), [
            "-only-testing:RookRecoveryTests", "-only-testing:RookUITests/RookUITests/testA",
        ])
        required = policy.required_native_tests("testA")
        self.assertIn("RookUITests/testA()", required)
        self.assertNotIn("RookUITests/testEmptyFirstRunHasNoFabricatedHistory()", required)
        self.assertTrue(any(name.startswith("RecoveryTests/") for name in required))

    def test_an_invalid_plan_fails(self):
        for plan in ("", " ", "none", "testA;rm", "RookUITests/testA", "testA full"):
            with self.subTest(plan=plan), self.assertRaises(ValueError):
                policy.native_arguments(plan)


class GateTests(unittest.TestCase):
    COMBINATIONS = ((), (RUST,), (DEPS,), (APPLE,), (RUST, APPLE), (RUST, DEPS), policy.CODE_GROUPS)

    def test_every_classified_combination_passes_when_jobs_match(self):
        for groups in self.COMBINATIONS:
            with self.subTest(groups=groups):
                policy.check_gate(needs(frozenset(groups)))

    def test_every_failure_cancellation_or_unexpected_skip_blocks(self):
        for job in policy.ALWAYS_JOBS + policy.CODE_JOBS:
            for result in ("failure", "cancelled", "skipped"):
                data = needs()
                data[job]["result"] = result
                with self.subTest(job=job, result=result), self.assertRaises(ValueError):
                    policy.check_gate(data)

    def test_skipped_groups_cannot_hide_a_failed_or_unexpected_job(self):
        for groups in self.COMBINATIONS:
            for job, group in policy.JOB_GROUPS.items():
                if group in groups:
                    continue
                for result in ("failure", "cancelled", "success"):
                    data = needs(frozenset(groups))
                    data[job]["result"] = result
                    with self.subTest(groups=groups, job=job, result=result), self.assertRaises(ValueError):
                        policy.check_gate(data)

    def test_missing_extra_or_unknown_classification_blocks(self):
        for group in policy.CODE_GROUPS:
            for value in (None, "", "TRUE", "maybe"):
                data = needs()
                data["classify"]["outputs"][group] = value
                with self.subTest(group=group, value=value), self.assertRaises(ValueError):
                    policy.check_gate(data)
        for job in policy.ALWAYS_JOBS + policy.CODE_JOBS:
            data = needs()
            del data[job]
            with self.subTest(missing=job), self.assertRaises(ValueError):
                policy.check_gate(data)
        data = needs()
        data["forgotten-job"] = {"result": "success"}
        with self.assertRaises(ValueError):
            policy.check_gate(data)

    def test_gate_does_not_modify_results(self):
        data = needs()
        original = copy.deepcopy(data)
        policy.check_gate(data)
        self.assertEqual(data, original)


class RepositoryTests(unittest.TestCase):
    def test_prototype_build_or_data_artifacts_cannot_be_tracked(self):
        for path in (
            "target/ci-results/output.xcresult/Info.plist",
            "private.sqlite", "export.rook.age", "secret.p8", ".env",
            "terraform.tfstate.backup", "private.pem",
            "PROJECT-HISTORY.local.md", "apple/Rook.xcodeproj/project.pbxproj",
            "apple/RookKit/Sources/RookKit/Generated/RookKit.swift",
        ):
            response = subprocess.CompletedProcess([], 0, stdout=path.encode() + b"\0")
            with self.subTest(path=path), patch.object(policy.subprocess, "run", return_value=response):
                with self.assertRaises(ValueError):
                    policy.check_files()

    def test_only_the_package_resolution_of_the_xcode_project_can_be_tracked(self):
        response = subprocess.CompletedProcess([], 0, stdout=policy.PACKAGE_RESOLVED.encode() + b"\0")
        with patch.object(policy.subprocess, "run", return_value=response):
            policy.check_files()
        for path in (
            "apple/Rook.xcodeproj/project.xcworkspace/xcshareddata/swiftpm/configuration/x",
            "apple/Rook.xcodeproj/project.xcworkspace/contents.xcworkspacedata",
        ):
            response = subprocess.CompletedProcess([], 0, stdout=path.encode() + b"\0")
            with self.subTest(path=path), patch.object(policy.subprocess, "run", return_value=response):
                with self.assertRaises(ValueError):
                    policy.check_files()

    def test_title_convention_supports_scopes_and_breaking_changes(self):
        for title in ("feat: Add routines", "chore(deps): Update Cargo", "fix(storage)!: Change archive"):
            self.assertIsNotNone(policy.PR_TITLE.fullmatch(title))
        for title in ("Update", "feat: ", "feat: A\nsecond line"):
            self.assertIsNone(policy.PR_TITLE.fullmatch(title))


class SimulatorTests(unittest.TestCase):
    runtime = "com.apple.CoreSimulator.SimRuntime.iOS-26-5"
    identifier = "C7EE1546-E09A-4461-8DD5-5CD9C23037F3"

    def devices(self):
        return {self.runtime: [{
            "name": "iPhone 17 Pro", "udid": self.identifier, "isAvailable": True,
        }]}

    def test_exact_runtime_and_name(self):
        self.assertEqual(simulator.select(self.devices(), "iPhone 17 Pro", self.runtime), self.identifier)

    def test_explicit_identifier_supports_local_runtime(self):
        self.assertEqual(
            simulator.select(self.devices(), "other", "other", self.identifier.lower()),
            self.identifier,
        )

    def test_missing_unavailable_ambiguous_and_non_ios_devices_fail(self):
        unavailable = self.devices()
        unavailable[self.runtime][0]["isAvailable"] = False
        ambiguous = self.devices()
        ambiguous[self.runtime].append(dict(ambiguous[self.runtime][0]))
        wrong_os = {"com.apple.CoreSimulator.SimRuntime.watchOS-26-5": self.devices()[self.runtime]}
        for data in ({}, unavailable, ambiguous, wrong_os):
            with self.subTest(data=data), self.assertRaises(ValueError):
                simulator.select(data, "iPhone 17 Pro", self.runtime)


class NativeResultTests(unittest.TestCase):
    def summary(self):
        return {
            "result": "Passed", "failedTests": 0, "skippedTests": 0,
            "expectedFailures": 0, "passedTests": len(policy.REQUIRED_NATIVE_TESTS),
            "totalTestCount": len(policy.REQUIRED_NATIVE_TESTS),
        }

    def test_complete_suite_passes(self):
        policy.check_native_summary(self.summary())

    def test_empty_partial_failed_and_skipped_suites_cannot_pass(self):
        for key, value in (
            ("passedTests", 0), ("passedTests", 5), ("totalTestCount", 6),
            ("failedTests", 1), ("skippedTests", 1), ("expectedFailures", 1),
            ("result", "Failed"),
        ):
            summary = self.summary()
            summary[key] = value
            with self.subTest(key=key, value=value), self.assertRaises(ValueError):
                policy.check_native_summary(summary)

    def test_a_plan_is_checked_against_its_own_tests(self):
        plan = "testA testB"
        required = policy.required_native_tests(plan)
        summary = self.summary() | {"passedTests": len(required), "totalTestCount": len(required)}
        policy.check_native_summary(summary, plan)
        with self.assertRaises(ValueError):
            policy.check_native_summary(summary)
        short = summary | {"passedTests": len(required) - 1, "totalTestCount": len(required) - 1}
        with self.assertRaises(ValueError):
            policy.check_native_summary(short, plan)
        nodes = [{"nodeType": "Test Case", "result": "Passed", "nodeIdentifier": name} for name in required]
        policy.check_native_tests({"testNodes": nodes}, plan)
        for missing in ("RookUITests/testA()", "RecoveryTests/testCleanupFailureIsWarningNotFailedRestore()"):
            with self.subTest(missing=missing), self.assertRaises(ValueError):
                policy.check_native_tests(
                    {"testNodes": [node for node in nodes if node["nodeIdentifier"] != missing]}, plan)

    def test_required_recovery_identities_cannot_be_replaced_by_extra_ui_tests(self):
        nodes = [
            {"nodeType": "Test Case", "result": "Passed", "nodeIdentifier": name}
            for name in policy.REQUIRED_NATIVE_TESTS
        ]
        policy.check_native_tests({"testNodes": [{"children": nodes}]})
        for result in ("Failed", "Skipped"):
            with self.subTest(result=result), self.assertRaises(ValueError):
                policy.check_native_tests({"testNodes": [dict(node, result=result) for node in nodes]})
        with self.assertRaises(ValueError):
            policy.check_native_tests({"testNodes": [node for node in nodes if not node["nodeIdentifier"].startswith("RecoveryTests/")]})


class HostDeploymentTests(unittest.TestCase):
    def record(self, minimum="14.0", platform="macos"):
        return (
            "Load command 1\n"
            "       cmd LC_BUILD_VERSION\n"
            "   cmdsize 24\n"
            f"  platform {platform}\n"
            "       sdk 27.0\n"
            f"     minos {minimum}\n"
            "    ntools 0\n"
        )

    def test_all_host_objects_and_dylib_match_the_package_floor(self):
        headers = self.record("11.0") + self.record("14.0")
        self.assertEqual(policy.check_host_deployment(headers), 2)
        self.assertEqual(policy.check_host_deployment(self.record(platform="MACOS")), 1)

    def test_any_sdk_default_above_floor_fails(self):
        for version in ("14.0.1", "14.1", "26.5", "27.0"):
            with self.subTest(version=version), self.assertRaises(ValueError):
                policy.check_host_deployment(self.record("11.0") + self.record(version))

    def test_missing_malformed_or_wrong_platform_cannot_pass(self):
        for headers in (
            "", "Archive: unreadable.a", self.record("n/a"),
            self.record("14.0", "iossimulator"), self.record().replace("minos 14.0", ""),
        ):
            with self.subTest(headers=headers), self.assertRaises(ValueError):
                policy.check_host_deployment(headers)

    def test_legacy_macos_minimum_record(self):
        self.assertEqual(policy.check_host_deployment(
            "Load command 1\ncmd LC_VERSION_MIN_MACOSX\nversion 11.0\nsdk 14.0\n"
        ), 1)


if __name__ == "__main__":
    unittest.main()
