#!/usr/bin/env python3
import importlib.util
import json
from pathlib import Path
import unittest
from unittest.mock import patch

SPEC = importlib.util.spec_from_file_location("check_yanked", Path(__file__).with_name("check-yanked.py"))
CHECK = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(CHECK)


class YankedChecks(unittest.TestCase):
    def setUp(self):
        self.locked = [
            {"name": "local", "version": "1"},
            {"name": "abc", "version": "1", "source": CHECK.CRATES_IO, "checksum": "a"},
            {"name": "abc", "version": "2", "source": CHECK.CRATES_IO, "checksum": "b"},
        ]
        self.first = {"name": "abc", "vers": "1", "cksum": "a", "yanked": False}
        self.second = {"name": "abc", "vers": "2", "cksum": "b", "yanked": False}

    def check(self, *entries):
        def fetch(name):
            self.assertEqual(name, "abc")
            return [json.dumps(entry) for entry in entries]

        return CHECK.check_locked(self.locked, fetch)

    def test_index_paths(self):
        for name, path in [("A", "1/a"), ("ab", "2/ab"), ("abc", "3/a/abc"), ("AB-cd", "ab/-c/ab-cd")]:
            self.assertEqual(CHECK.index_path(name), path)
        with self.assertRaises(ValueError):
            CHECK.index_path("../abc")

    def test_checks_every_locked_version_and_ignores_other_versions_and_local_packages(self):
        unlocked = dict(self.first, vers="0", yanked=True)
        self.assertEqual(self.check(self.first, self.second, unlocked), 2)
        with self.assertRaisesRegex(ValueError, "abc 2"):
            self.check(self.first, dict(self.second, yanked=True), unlocked)

    def test_missing_or_inconsistent_evidence_fails(self):
        for entries in [
            [], [self.first], [self.first, self.first, self.second],
            [self.first, dict(self.second, name="other")],
            [self.first, dict(self.second, cksum="wrong")],
            [self.first, {"name": "abc", "vers": "2", "cksum": "b"}],
            [self.first, dict(self.second, yanked=0)],
        ]:
            with self.subTest(entries=entries), self.assertRaises(ValueError):
                self.check(*entries)
        with self.assertRaises(ValueError):
            CHECK.check_locked([])

    def test_unavailable_index_fails_after_retries(self):
        with patch.object(CHECK, "urlopen", side_effect=TimeoutError) as fetch, patch.object(CHECK.time, "sleep"):
            with self.assertRaisesRegex(ValueError, "Failed to fetch index for abc"):
                CHECK.fetch_index("abc")
        self.assertEqual(fetch.call_count, 3)


if __name__ == "__main__":
    unittest.main()
