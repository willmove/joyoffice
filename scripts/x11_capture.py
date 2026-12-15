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


def xdo(*args):
    return subprocess.check_output(["xdotool", *args], timeout=10, text=True).strip()


def check_owner(process, window):
    if process.poll() is not None or xdo("getwindowpid", window) != str(process.pid):
        raise RuntimeError("Test window lost its owner")


def find_window(process):
    # A minimized window can be managed by the WM but absent from --onlyvisible.
    # Activate only a window belonging to this exact test process.
    pid = str(process.pid)
    deadline = time.monotonic() + 10
    while process.poll() is None:
        try:
            windows = xdo("search", "--onlyvisible", "--pid", pid).split()
        except subprocess.CalledProcessError as error:
            if error.returncode != 1:
                raise
            windows = []
        if not windows and shutil.which("wmctrl"):
            listing = subprocess.check_output(["wmctrl", "-lp"], text=True, timeout=5)
            windows = [str(int(row[0], 16)) for line in listing.splitlines()
                       if len(row := line.split(maxsplit=3)) >= 3 and row[2] == pid]
        if windows:
            window = windows[0] if len(windows) == 1 else xdo("getactivewindow")
            if window not in windows or not window.isdecimal() or int(window) == 0:
                raise RuntimeError("No unambiguous test window")
            return window
        if time.monotonic() >= deadline:
            raise TimeoutError(f"No visible or managed X11 window for PID {pid}")
        time.sleep(.1)
    raise RuntimeError(f"Test process {pid} exited during X11 window discovery")


def activate_window(process):
    window = find_window(process)
    check_owner(process, window)
    xdo("windowactivate", "--sync", window)
    time.sleep(.3)
    check_owner(process, window)
    if xdo("getactivewindow") != window:
        raise RuntimeError("The test window lost keyboard focus")
    return window


def capture_window(process, path):
    command = backend()
    window = activate_window(process)
    subprocess.run([*command, window, str(path)], check=True, timeout=15)
    check_owner(process, window)
    with path.open("rb") as png:
        if png.read(8) != b"\x89PNG\r\n\x1a\n":
            raise ValueError(f"Invalid X11 capture: {path}")
    return {"source": f"X11 window pixels via {command[0]}", "window": window, "pid": process.pid}
