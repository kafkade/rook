import importlib.util
from pathlib import Path
import unittest

SPEC = importlib.util.spec_from_file_location(
    "run_audits", Path(__file__).resolve().parents[1] / "run-audits.py")
audits = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(audits)

A, B = "UI/AuditTests/testA", "UI/AuditTests/testB"


def outcome(first, second=None, selectors=("UI/AuditTests",)):
    """Runs with canned attempts. Returns the result and the tests each attempt was asked for."""
    asked = []

    def attempt(number, command, tests, out):
        asked.append(list(tests))
        return first if number == 1 else second

    return audits.run(["xcodebuild"], list(selectors), None, attempt), asked


class ParseTests(unittest.TestCase):
    def test_results_and_findings_belong_to_their_test(self):
        log = "\n".join([
            "2026-12-25T07:09:28Z Test Case '-[UI.AuditTests testA]' started.",
            "AUDIT FINDING: more: Dynamic Type — 48 '0.4.0 (1)' at (308.0, 663.1666666666666, 62.0, 20.3)",
            "AUDIT FINDING: more: contrast 3.21:1 — 'Page'",
            "Test Case '-[UI.AuditTests testA]' failed (2.0 seconds).",
            "Test Case '-[UI.AuditTests testB]' started (Iteration 1 of 2).",
            "Test Case '-[UI.AuditTests testB]' passed (2.0 seconds).",
            "Test Case '-[UI.AuditTests testC]' started.",
        ])
        self.assertEqual(audits.parse(log), {
            A: (False, ["more: Dynamic Type — 48 '0.4.0 (1)'", "more: contrast N:1 — 'Page'"]),
            B: (True, []),
            "UI/AuditTests/testC": (False, []),
        })


class RunTests(unittest.TestCase):
    def test_a_pass_is_not_repeated(self):
        (result, _, _), asked = outcome({A: (True, [])})
        self.assertEqual((result, len(asked)), ("passed", 1))

    def test_only_failed_tests_run_again_and_an_unrepeated_finding_is_dropped(self):
        (result, stands, dropped), asked = outcome({A: (False, ["x"]), B: (True, [])}, {A: (True, [])})
        self.assertEqual((result, stands, dropped, asked[1]), ("passed", {}, {A: ["x"]}, [A]))

    def test_a_repeated_finding_stands_without_the_others(self):
        (result, stands, dropped), _ = outcome({A: (False, ["x", "y"])}, {A: (False, ["z", "x"])})
        self.assertEqual((result, stands, dropped), ("failed", {A: ["x"]}, {A: ["y", "z"]}))

    def test_different_findings_do_not_confirm_each_other(self):
        self.assertEqual(outcome({A: (False, ["x"])}, {A: (False, ["y"])})[0][0], "passed")

    def test_breaking_off_twice_fails_and_once_does_not(self):
        self.assertEqual(outcome({A: (False, [])}, {A: (False, [])})[0][:2], ("failed", {A: []}))
        self.assertEqual(outcome({A: (False, [])}, {A: (True, [])})[0][0], "passed")

    def test_audits_that_never_start_did_not_pass(self):
        self.assertEqual(outcome({}, {})[0][0], "not-run")
        self.assertEqual(outcome({}, {A: (True, [])})[0][0], "passed")
        self.assertEqual(outcome({A: (True, [])}, {}, selectors=(A, B))[0][0], "not-run")


if __name__ == "__main__":
    unittest.main()
