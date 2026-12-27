"""Clock and stream regressions without a display server."""
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]), *sys.path]):
    import desktop_frames as frames


class PresentationClockTests(unittest.TestCase):
    def test_boundaries_and_ignored_records(self):
        stats = frames.present_stats()
        now = 1_000_000_000
        for delta, expected in [
            (-16_000_001, None), (-16_000_000, now - 16_000_000),
            (-1, now - 1), (0, now), (211_129, now), (1_000_000, now),
            (1_000_001, None), (-now, None),
        ]:
            with self.subTest(delta=delta):
                self.assertEqual(frames.present_time(now + delta, now, stats), expected)
        self.assertEqual(stats, dict(events=8, invalid=2, stale=1, clamped=2, maxLeadNs=1_000_000))

    @unittest.skipIf(sys.platform == "win32", "POSIX observer process")
    def test_matching_uses_corrected_timestamp_and_requested_hash(self):
        self.run_stream("Linux", "ready\n100000005 100000000 11\n100000010 100000009 12\n"
                        "100000020 100000020 11", 100000020, 2)

    @unittest.skipIf(sys.platform == "win32", "POSIX observer process")
    def test_window_server_timestamps_are_unchanged(self):
        self.run_stream("Darwin", "100000000 11\n100000009 12\n100000020 11", 100000020, 0)

    def run_stream(self, system, output, expected, clamped):
        with tempfile.TemporaryDirectory() as root, patch.object(frames.platform, "system", return_value=system), \
                patch.object(frames, "run", return_value="123"):
            script = Path(root) / "observer"
            script.write_text(f"#!/bin/sh\nprintf '%s\\n' '{output}'\nexec sleep 10\n")
            script.chmod(0o700)
            with frames.display_stream(script, 42, (0, 0, 5, 5), Path(root)) as (_, match, stats):
                self.assertEqual(match(100000002, 11, timeout=2), (expected, 11))
                self.assertEqual(stats.get("clamped", 0), clamped)
                with self.assertRaisesRegex(TimeoutError, "expected 99"):
                    match(0, 99, timeout=.01)
