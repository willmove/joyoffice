"""The NVDA probe must distinguish spoken grid values from mere pointer feedback."""
import importlib.util
import json
from pathlib import Path
import unittest

EVIDENCE = Path(__file__).resolve().parents[3] / "docs/joydeck/evidence/R8-NVDA-MEDIA"
SPEC = importlib.util.spec_from_file_location("nvda_chart", EVIDENCE / "verify.py")
probe = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(probe)


class ReaderTrace(unittest.TestCase):
    def setUp(self):
        self.steps = json.loads((EVIDENCE / "speech.json").read_text(encoding="utf-8"))["steps"]
        self.lines = [
            f"Speaking [LangChangeCommand ('cmn'), {', '.join(map(repr, step['speech']))}]"
            for step in self.steps
        ]

    def test_trace_emits_only_test_fields(self):
        result = probe.verify(["Speaking ['other content']", *self.lines])
        self.assertEqual(json.loads(json.dumps(result)), self.steps)

    def test_duplicate_pointer_label_is_rejected(self):
        with self.assertRaisesRegex(ValueError, "Duplicate"):
            probe.verify(self.lines[:1] + ["Speaking ['编辑数据 编辑数据']"] + self.lines[1:])

    def test_stale_notes_and_wrong_values_are_rejected(self):
        for mutation in [self.lines[0], self.lines[5].replace("4.1", "4.2"), "Speaking ['4.1']"]:
            with self.subTest(mutation=mutation), self.assertRaises(ValueError):
                probe.verify(self.lines[:5] + [mutation] + self.lines[6:])

    def test_both_return_paths_are_required(self):
        with self.assertRaises(ValueError):
            probe.verify(self.lines[:-1])
