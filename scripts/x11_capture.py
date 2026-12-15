"""Capture one visible X11 window owned by the test process."""
import shutil
import subprocess
import time


def backend():
    if not shutil.which("xdotool"):
        raise RuntimeError("X11 window selection requires xdotool")
    if shutil.which("import"):
        return ["import", "-window"]
    if shutil.which("scrot"):
        return ["scrot", "-w"]
    raise RuntimeError("X11 window capture requires ImageMagick import or scrot with -w")


def capture_window(process, path):
    command = backend()

    def xdo(*args):
        return subprocess.check_output(["xdotool", *args], timeout=10, text=True).strip()

    pid = str(process.pid)
    windows = xdo("search", "--sync", "--onlyvisible", "--pid", pid).split()
    window = windows[0] if len(windows) == 1 else xdo("getactivewindow")
    if window not in windows or not window.isdecimal() or int(window) == 0:
        raise RuntimeError("No unambiguous visible test window")

    def check_owner():
        if process.poll() is not None or xdo("getwindowpid", window) != pid:
            raise RuntimeError("Test window lost its owner")

    check_owner()
    xdo("windowactivate", "--sync", window)
    time.sleep(.3)
    check_owner()
    if xdo("getactivewindow") != window:
        raise RuntimeError("The test window lost keyboard focus")
    subprocess.run([*command, window, str(path)], check=True, timeout=15)
    check_owner()
    with path.open("rb") as png:
        if png.read(8) != b"\x89PNG\r\n\x1a\n":
            raise ValueError(f"Invalid X11 capture: {path}")
    return {"source": f"X11 window pixels via {command[0]}", "window": window, "pid": process.pid}
