"""Evidence and failure handling for the Linux desktop runner, without using a display."""
from contextlib import redirect_stderr, redirect_stdout
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import Mock, call, patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]), *sys.path]):
    import verify_linux_desktop as desktop
    import verify_save_changes as save
    import x11_capture as x11


class LinuxDesktopTests(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)

    @patch.object(save, "word_keys")
    def test_save_confirms_close_and_replacement_before_clean_exit(self, keys):
        process = Mock()
        process.wait.return_value = 0
        save.save_and_close_word(process)
        keys.assert_called_once_with(process)
        self.assertEqual(keys.return_value.call_args_list,
                         [call("close"), call("enter"), call("enter")])
        process.wait.assert_called_once_with(timeout=20)

    @patch.object(save, "word_keys")
    def test_crash_after_save_is_not_a_clean_close(self, keys):
        process = Mock()
        process.wait.return_value = -11
        with self.assertRaisesRegex(RuntimeError, "exited with -11"):
            save.save_and_close_word(process)

    def test_cargo_output_must_identify_a_single_current_desktop(self):
        def artifact(name, path):
            return json.dumps({"reason": "compiler-artifact", "executable": path,
                               "target": {"name": name, "kind": ["bin"]}})
        lines = ["+ cargo build ...", artifact("joyword-cli", "cli"), artifact("joysheet", "sheet")]
        with self.assertRaises(ValueError):
            desktop.desktop_artifact(lines, "joyword")
        lines.append(artifact("joyword", "word"))
        self.assertEqual(desktop.desktop_artifact(lines, "joyword"), Path("word"))
        lines.append(artifact("joyword", "other"))
        with self.assertRaises(ValueError):
            desktop.desktop_artifact(lines, "joyword")

    def run_report(self):
        (self.root / "Cargo.toml").write_text('[workspace.package]\nversion = "0.5.0"\n')
        (self.root / "Cargo.lock").write_bytes(b"")
        with patch.object(desktop, "ROOT", self.root), patch.object(sys, "argv", ["runner"]), \
                patch.dict(os.environ), redirect_stderr(io.StringIO()), redirect_stdout(io.StringIO()):
            code = desktop.main()
        report, = self.root.glob("target/linux-desktop/*/report.json")
        return code, json.loads(report.read_text())

    def test_denied_display_is_blocked_before_any_build(self):
        with patch.object(desktop, "preflight", side_effect=PermissionError("X11 unavailable")), \
                patch.object(desktop, "build") as build:
            code, report = self.run_report()
        build.assert_not_called()
        self.assertEqual(code, 1)
        self.assertEqual(report["status"], "blocked")
        self.assertEqual(report["products"], {})
        self.assertIn("X11 unavailable", report["error"])

    def test_failed_build_never_runs_a_cached_binary_or_hides_other_failures(self):
        binary = self.root / "fake"
        binary.write_bytes(b"fixture")
        with patch.object(desktop, "preflight", return_value={}), patch.object(desktop.time, "sleep"), \
                patch.object(desktop, "build", side_effect=[ValueError("build"), binary, binary]), \
                patch.object(desktop, "check_no_display", side_effect=[TimeoutError(), None]), \
                patch.object(desktop, "exercise", side_effect=[None, ValueError("no window")]) as exercise:
            code, report = self.run_report()
        self.assertEqual((code, report["status"]), (1, "failed"))
        self.assertEqual([report["products"][p]["stage"] for p in desktop.PRODUCTS],
                         ["build", "no-display", "window"])
        self.assertEqual([call.args[0] for call in exercise.call_args_list], ["joysheet", "joydeck"])
        self.assertEqual(report["products"]["joysheet"]["window"], "passed")
        self.assertEqual(report["products"]["joysheet"]["noDisplay"], "failed")
        self.assertEqual(report["products"]["joydeck"]["window"], "failed")

    def test_missing_display_requires_diagnostic_exit_one_and_no_panic(self):
        for code, message, valid in [(1, "No graphical session", True), (0, "No graphical session", False),
                                      (1, "other error", False), (1, "No graphical session, panicked", False)]:
            result = subprocess.CompletedProcess(["app"], code, "", message)
            with self.subTest(code=code, message=message), patch.object(subprocess, "run", return_value=result) as run:
                if valid:
                    desktop.check_no_display("app", self.root)
                else:
                    with self.assertRaises(RuntimeError):
                        desktop.check_no_display("app", self.root)
                self.assertFalse({"DISPLAY", "WAYLAND_DISPLAY", "WAYLAND_SOCKET"} & run.call_args.kwargs["env"].keys())

    def test_first_painted_sheet_is_ready_before_a_second_frame(self):
        view = {"window": 1, "grid": {"height": 632}, "perf": {"frame": 1, "paintedCells": 682}}
        self.assertTrue(desktop.sheet_ready(view))
        for perf in ({"frame": 0, "paintedCells": 682}, {"frame": 1, "paintedCells": 0}):
            self.assertFalse(desktop.sheet_ready(dict(view, perf=perf)))

    def test_activate_managed_window_when_visible_search_is_empty(self):
        process = Mock(pid=81)
        process.poll.return_value = None
        listing = "0x00000029 0 810 host Other\n0x0000002a 0 81 host Book1"
        replies = [subprocess.CalledProcessError(1, "search"), listing, "81", "", "81", "42"]
        with patch.object(x11.shutil, "which", return_value="wmctrl"), patch.object(x11.time, "sleep"), \
                patch.object(subprocess, "check_output", side_effect=replies) as run:
            self.assertEqual(x11.activate_window(process), "42")
        self.assertEqual(run.call_args_list[3].args[0], ["xdotool", "windowactivate", "--sync", "42"])

    def test_scrot_is_window_only_and_png_is_required(self):
        path = self.root / "image.png"
        process = Mock(pid=81)
        process.poll.return_value = None
        def tool(name):
            return name if name in ("xdotool", "scrot") else None
        with patch.object(x11.shutil, "which", side_effect=tool), patch.object(x11.time, "sleep"), \
                patch.object(subprocess, "check_output", side_effect=["42", "81", "", "81", "42", "81"]), \
                patch.object(subprocess, "run") as run:
            path.write_bytes(b"invalid")
            with self.assertRaises(ValueError):
                x11.capture_window(process, path)
        self.assertEqual(run.call_args.args[0], ["scrot", "-w", "42", str(path)])

    def test_foreign_window_never_captured(self):
        process = Mock(pid=81)
        process.poll.return_value = None
        for replies in (["42 43", "44"], ["42", "99"], ["42", "81", "", "81", "44"]):
            with self.subTest(replies=replies), patch.object(x11, "backend", return_value=["import", "-window"]), \
                    patch.object(x11.time, "sleep"), patch.object(subprocess, "check_output", side_effect=replies), \
                    patch.object(subprocess, "run") as run:
                with self.assertRaises(RuntimeError):
                    x11.capture_window(process, self.root / "test.png")
                run.assert_not_called()


if __name__ == "__main__":
    unittest.main()
