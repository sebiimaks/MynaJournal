#!/usr/bin/env python3
import copy
from datetime import date
import importlib.util
from pathlib import Path
import unittest

SPEC = importlib.util.spec_from_file_location("audit_dependencies", Path(__file__).with_name("audit-dependencies.py"))
AUDIT = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(AUDIT)


class AdvisoryPolicyTests(unittest.TestCase):
    def setUp(self):
        self.today = date(2026, 10, 28)
        self.finding = {"advisory": {"id": "RUSTSEC-EXAMPLE"}, "package": {"name": "example", "version": "1.0.0"}}
        self.report = {"database": {"advisory-count": 1}, "vulnerabilities": {"count": 1, "list": [self.finding]}, "warnings": {}}
        self.policy = {"schema": 1, "exceptions": [{"id": "RUSTSEC-EXAMPLE", "package": "example", "version": "1.0.0", "category": "vulnerability", "expires": "2026-12-31", "reason": "Reviewed fixture", "must_be_unused": True}]}

    def check(self):
        return AUDIT.check_report(self.report, self.policy, set(), self.today)

    def test_exact_current_exception_is_accepted(self):
        self.assertEqual(len(self.check()), 1)

    def test_new_advisory_or_changed_version_is_rejected(self):
        for field, value in (("id", "RUSTSEC-NEW"), ("version", "1.0.1")):
            with self.subTest(field=field):
                report = copy.deepcopy(self.report)
                report["vulnerabilities"]["list"][0]["advisory" if field == "id" else "package"][field] = value
                with self.assertRaises(ValueError):
                    AUDIT.check_report(report, self.policy, set(), self.today)

    def test_expired_exception_is_rejected_on_expiry_date(self):
        self.policy["exceptions"][0]["expires"] = self.today.isoformat()
        with self.assertRaisesRegex(ValueError, "expired"):
            self.check()

    def test_enabling_previously_unused_package_is_rejected(self):
        with self.assertRaisesRegex(ValueError, "now enabled"):
            AUDIT.check_report(self.report, self.policy, {("example", "1.0.0")}, self.today)

    def test_new_unsoundness_warning_is_not_silently_ignored(self):
        self.report["warnings"]["unsound"] = [self.finding]
        with self.assertRaisesRegex(ValueError, "unsound"):
            self.check()

    def test_missing_database_and_partial_reports_fail_closed(self):
        self.report["database"]["advisory-count"] = 0
        with self.assertRaises(ValueError):
            self.check()
        self.report["database"]["advisory-count"] = 1
        self.report["vulnerabilities"]["count"] = 2
        with self.assertRaises(ValueError):
            self.check()

    def test_duplicate_and_obsolete_exceptions_are_rejected(self):
        self.policy["exceptions"].append(copy.deepcopy(self.policy["exceptions"][0]))
        with self.assertRaisesRegex(ValueError, "Duplicate"):
            self.check()
        self.policy["exceptions"].pop()
        self.report["vulnerabilities"] = {"count": 0, "list": []}
        with self.assertRaisesRegex(ValueError, "obsolete"):
            self.check()


class DirectDependentPolicyTests(unittest.TestCase):
    def setUp(self):
        self.package = ("curve25519-dalek", "4.1.3")
        self.caller = ("x25519-dalek", "2.0.1")
        self.today = date(2026, 12, 3)
        self.report = {
            "database": {"advisory-count": 1},
            "vulnerabilities": {
                "count": 1,
                "list": [{
                    "advisory": {"id": "RUSTSEC-EXAMPLE"},
                    "package": {"name": self.package[0], "version": self.package[1]},
                }],
            },
            "warnings": {},
        }
        self.policy = {"schema": 1, "exceptions": [{
            "id": "RUSTSEC-EXAMPLE",
            "package": self.package[0],
            "version": self.package[1],
            "category": "vulnerability",
            "expires": "2026-12-31",
            "reason": "Reviewed caller fixture",
            "allowed_dependents": [{"package": self.caller[0], "version": self.caller[1]}],
        }]}

    def check(self, direct_dependents):
        return AUDIT.check_report(
            self.report, self.policy, {self.package, self.caller}, self.today,
            direct_dependents=direct_dependents,
        )

    def test_only_the_reviewed_direct_caller_is_accepted(self):
        self.assertEqual(len(self.check({self.package: {self.caller}})), 1)

    def test_additional_direct_callers_are_rejected(self):
        for caller in [("myna-journal", "0.24.4"), ("ed25519-dalek", "2.2.0")]:
            with self.subTest(caller=caller):
                with self.assertRaisesRegex(ValueError, "dependents"):
                    self.check({self.package: {self.caller, caller}})

    def test_changed_caller_name_or_version_is_rejected(self):
        for caller in [("ed25519-dalek", "2.0.1"), ("x25519-dalek", "2.0.2")]:
            with self.subTest(caller=caller):
                with self.assertRaisesRegex(ValueError, "dependents"):
                    self.check({self.package: {caller}})

    def test_missing_or_empty_dependency_evidence_is_rejected(self):
        for evidence in [None, {}, {self.package: set()}, {("other", "1.0.0"): {self.caller}}]:
            with self.subTest(evidence=evidence):
                with self.assertRaisesRegex(ValueError, "dependents"):
                    self.check(evidence)

    def test_empty_or_duplicate_allowed_dependents_are_rejected(self):
        caller = {"package": self.caller[0], "version": self.caller[1]}
        for allowed in [[], [caller, caller.copy()]]:
            with self.subTest(allowed=allowed):
                self.policy["exceptions"][0]["allowed_dependents"] = allowed
                with self.assertRaises(ValueError):
                    self.check({self.package: {self.caller}})


class DirectDependentParserTests(unittest.TestCase):
    def setUp(self):
        self.package = ("curve25519-dalek", "4.1.3")

    def test_direct_callers_are_parsed_with_normal_cargo_suffixes(self):
        for suffix in ["", " (*)", " (/tmp/x25519-dalek)", " (https://example.com/repo#12345678)"]:
            with self.subTest(suffix=suffix):
                tree = f"curve25519-dalek v4.1.3\nx25519-dalek v2.0.1{suffix}\n"
                self.assertEqual(
                    AUDIT.parse_direct_dependents(tree, self.package),
                    {("x25519-dalek", "2.0.1")},
                )

    def test_all_direct_callers_are_returned(self):
        tree = (
            "curve25519-dalek v4.1.3 (/tmp/curve25519-dalek)\n"
            "x25519-dalek v2.0.1 (*)\n"
            "ed25519-dalek v2.2.0\n"
            "myna-journal v0.24.4 (/tmp/myna-journal)\n"
        )
        self.assertEqual(
            AUDIT.parse_direct_dependents(tree, self.package),
            {("x25519-dalek", "2.0.1"), ("ed25519-dalek", "2.2.0"), ("myna-journal", "0.24.4")},
        )

    def test_empty_or_malformed_tree_is_rejected(self):
        for tree in [
            "", " \n\t", "not a package\n",
            "curve25519-dalek v4.1.3\nnot a package\n",
            "curve25519-dalek v4.1.3\nx25519-dalek\n",
            "curve25519-dalek v4.1.3\n└── x25519-dalek v2.0.1\n",
        ]:
            with self.subTest(tree=tree):
                with self.assertRaises(ValueError):
                    AUDIT.parse_direct_dependents(tree, self.package)

    def test_wrong_target_name_or_version_is_rejected(self):
        for target in ["ed25519-dalek v4.1.3", "curve25519-dalek v4.1.4"]:
            with self.subTest(target=target):
                with self.assertRaises(ValueError):
                    AUDIT.parse_direct_dependents(
                        f"{target}\nx25519-dalek v2.0.1\n", self.package,
                    )


if __name__ == "__main__":
    unittest.main()
