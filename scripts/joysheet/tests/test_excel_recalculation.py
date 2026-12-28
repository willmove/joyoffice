"""Check the Excel comparison rules without launching an Office application."""

import importlib.util
from pathlib import Path
import sys
import unittest
from unittest.mock import patch


SCRIPTS = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(SCRIPTS))
SPEC = importlib.util.spec_from_file_location("excel_families", SCRIPTS / "check-macos-excel-families.py")
probe = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(probe)


class ExcelRecalculation(unittest.TestCase):
    def compare(self, original, rebuilt):
        with patch.object(probe, "cells", side_effect=[original, rebuilt]):
            return probe.compare(Path("before.xlsx"), Path("after.xlsx"),
                                 lambda _, a, b: abs(float(a) - float(b)) < 1e-10)

    def test_only_numbers_use_family_tolerance(self):
        original = [("A1", "n", "3"), ("A2", "n", "1"), ("A3", "e", "#N/A"), ("A4", "str", "$2")]
        rebuilt = [("A1", "n", "3.00000000001"), ("A2", "b", "1"), ("A3", "e", "#VALUE!"), ("A4", "str", "¥2")]
        result = self.compare(original, rebuilt)
        self.assertEqual(result["matched"], 1)
        self.assertEqual([item["cell"] for item in result["differences"]], ["G3", "G4", "G5"])
        self.assertEqual(result["differences"][0]["excel"], ["b", "1"])

    def test_missing_or_rewritten_formulas_cannot_count_as_matches(self):
        original = [("A1", "n", "1"), ("A2", "n", "1")]
        for changed in (original[:1], original[::-1], original + original[:1]):
            with self.subTest(changed=changed), self.assertRaises(ValueError):
                self.compare(original, changed)

    def test_known_excel_exponent_spelling_still_compares_result(self):
        before = [("BETA.DIST(1E-10,1,5,TRUE)", "n", "0")]
        after = [("BETA.DIST(0.0000000001,1,5,TRUE)", "n", "1")]
        self.assertEqual(self.compare(before, after)["matched"], 0)

    def test_reopen_and_supplemental_mismatches_fail_the_run(self):
        book = {"differences": [], "reopenDifferences": []}
        report = {"workbooks": {"base": book}}
        self.assertEqual(probe.failure_count(report), 0)
        book["reopenDifferences"].append("G2")
        self.assertEqual(probe.failure_count(report), 1)
        report["supplemental"] = {"differences": ["G4"], "reopenDifferences": []}
        self.assertEqual(probe.failure_count(report), 2)
