#!/usr/bin/env python3
"""Build and exercise the three GPUI applications in a local x86_64 X11 session.

Run in an unlocked desktop terminal. The test activates its own windows and
sends Word shortcuts. Leave the keyboard and mouse idle during the GUI checks.
"""
import argparse
import json
import os
from pathlib import Path
import platform
import subprocess
import sys
import tempfile
import time
import tomllib
import traceback
import xml.etree.ElementTree as ET
from zipfile import ZipFile

from native_pilot_support import ROOT, SheetControl, app, digest, port
from verify_shared_geometry import compare_xml, desktop_deck, desktop_word, fixture
from x11_capture import activate_window, backend, capture_window

PRODUCTS = ("joyword", "joysheet", "joydeck")


def preflight():
    if not __debug__:
        raise RuntimeError("Run Python without -O, these tests require assertions")
    if sys.platform != "linux" or platform.machine() != "x86_64":
        raise RuntimeError("Requires x86_64 Linux")
    if not os.environ.get("DISPLAY") or os.environ.get("WAYLAND_DISPLAY"):
        raise RuntimeError("Run in an X11 desktop session")
    probe = subprocess.run(["xdpyinfo"], stdout=subprocess.DEVNULL, stderr=subprocess.PIPE,
                           timeout=5, text=True)
    if probe.returncode:
        raise RuntimeError(probe.stderr.strip() or "X11 display unavailable")
    port()  # Word and Sheet use local, authenticated control connections.
    from PIL import Image  # Check the decoder before building.
    return {"capture": backend()[0], "pillow": Image.__version__}


def desktop_artifact(lines, product):
    paths = set()
    for line in lines:
        if not line.startswith("{"):
            continue
        message = json.loads(line)
        target = message.get("target", {})
        if (message.get("reason") == "compiler-artifact" and target.get("name") == product
                and "bin" in target["kind"] and message.get("executable")):
            paths.add(Path(message["executable"]))
    if len(paths) != 1:
        raise ValueError(f"No unique Cargo executable for {product}")
    return paths.pop()


def build(product, out):
    command = [sys.executable, "tools/xtask/product.py", "build", product]
    if product != "joyword":
        command.append("--validation")
    command.append("--message-format=json-render-diagnostics")
    with (out / "cargo-output.log").open("w+") as log, (out / "build.log").open("w") as errors:
        with subprocess.Popen(command, cwd=ROOT, stdout=log, stderr=subprocess.PIPE, text=True) as proc:
            for line in proc.stderr:
                errors.write(line)
                sys.stderr.write(line)
            if proc.wait():
                raise RuntimeError(f"Build failed, see {out / 'build.log'}")
        log.seek(0)
        return desktop_artifact(log, product)


def check_no_display(binary, out):
    env = os.environ.copy()
    for name in ("DISPLAY", "WAYLAND_DISPLAY", "WAYLAND_SOCKET"):
        env.pop(name, None)
    result = subprocess.run([binary], env=env, capture_output=True, timeout=10, text=True)
    (out / "no-display.log").write_text(result.stdout + result.stderr)
    if result.returncode != 1 or "No graphical session" not in result.stderr or "panicked" in result.stderr:
        raise RuntimeError(f"Unexpected no-display exit {result.returncode}, see no-display.log")


def sheet_ready(view):
    # A stationary worksheet may only submit one paint before its first input.
    return (view["window"] is not None and view["grid"]["height"] > 100
            and view["perf"]["frame"] >= 1 and view["perf"]["paintedCells"] > 0)


def sheet(binary, out, capture):
    target = out / "中文 报表.xlsx"
    profile = out / "profile"
    number = port()
    ctrl = SheetControl(number, profile)
    args = ["--control", str(number), "--diagnostics"]
    env = {"JOYSHEET_CONFIG_DIR": str(profile)}
    unset = ("JOYSHEET_CONTROL_TOKEN", "GRIDCRAFT_CONTROL_TOKEN")

    def ready(process):
        activate_window(process)
        ctrl.wait(sheet_ready, "painted Sheet grid", process)

    def cells(expected):
        assert ctrl.call("cell.get", cell="A1").get("value") == "中文报表"
        assert ctrl.call("cell.get", cell="C1").get("value") == expected

    with app(binary, args, out, env, unset=unset) as proc:
        ready(proc)
        for cell, value in (("A1", "中文报表"), ("B1", "21"), ("C1", "=B1*2"), ("B1", "7")):
            ctrl.call("ui.cell.click", cell=cell)
            ctrl.call("ui.text", text=value)
            ctrl.call("ui.key", key="enter")
            ctrl.wait(lambda v: v["editor"] is None, "cell commit", proc)
            if cell == "C1":
                cells(42)
        cells(14)
        for key, value in (("z", 42), ("y", 14)):
            ctrl.call("ui.key", key=key, ctrl=True)
            ctrl.call("ui.awaitIdle")
            cells(value)
        ctrl.wait(lambda v: v["perf"]["frame"] > 1, "Sheet repaint after editing", proc)
        capture(proc, out / "edited.png")
        ctrl.call("app.save", path=str(target))
    with ZipFile(target) as package:
        xml = ET.fromstring(package.read("xl/worksheets/sheet1.xml"))
        cell = xml.find(".//{*}c[@r='C1']")
        assert cell is not None and cell.findtext("{*}f") == "B1*2" and float(cell.findtext("{*}v")) == 14
    with app(binary, [str(target), *args], out, env, "reopen.log", unset) as proc:
        ready(proc)
        cells(14)
        capture(proc, out / "reopened.png")
    # A control open replaces the only untouched workbook. The outgoing
    # desktop must reply with the new document before the host removes it.
    with app(binary, args, out, env, "replace-blank.log", unset) as proc:
        ready(proc)
        blank, = ctrl.call("ui.inspect")["windows"]
        opened = ctrl.call("app.open", path=str(target))
        assert opened["doc"] != blank["doc"] and opened["path"] == str(target)
        current, = ctrl.call("ui.inspect")["windows"]
        assert (current["doc"], current["window"]) == (opened["doc"], opened["window"])
        cells(14)
    return target


def exercise(product, binary, out, result):
    from PIL import Image

    def capture(proc, path):
        details = capture_window(proc, path)
        with Image.open(path) as image:
            if min(image.size) < 100 or all(lo == hi for lo, hi in image.convert("RGB").getextrema()):
                raise ValueError(f"Empty or too small window: {path}")
            details.update(size=image.size, sha256=digest(path))
        result.setdefault("windows", {})[path.name] = details

    if product == "joysheet":
        saved = sheet(binary, out, capture)
    else:
        suffix, desktop = (".docx", desktop_word) if product == "joyword" else (".pptx", desktop_deck)
        source = out / ("source" + suffix)
        fixture(source, True)
        original = digest(source)
        saved = desktop(binary, source, out, capture)
        compare_xml(source, saved)
        assert digest(source) == original
    assert set(result["windows"]) == {"edited.png", "reopened.png"}
    result.update(saved=saved.name, savedSha256=digest(saved))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.parse_args()
    base = ROOT / "target/linux-desktop"
    base.mkdir(parents=True, exist_ok=True)
    root = Path(tempfile.mkdtemp(prefix=time.strftime("%Y%m%d-%H%M%S-"), dir=base))
    path = root / "report.json"
    print(f"Report: {path}", flush=True)
    manifest = tomllib.loads((ROOT / "Cargo.toml").read_text())
    report = {"status": "blocked", "platform": platform.platform(), "display": os.getenv("DISPLAY"),
              "version": manifest["workspace"]["package"]["version"],
              "lockSha256": digest(ROOT / "Cargo.lock"), "products": {}}

    def write():
        path.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n")

    try:
        report["preflight"] = preflight()
    except Exception as error:
        report["error"] = str(error)
        write()
        print(error, file=sys.stderr)
        return 1

    report["status"] = "running"
    binaries = {}
    for product in PRODUCTS:
        out = root / product
        out.mkdir()
        result = report["products"][product] = {"status": "running", "stage": "build"}
        write()
        try:
            print(f"Building {product} ...", flush=True)
            binary = build(product, out)
            result.update(binary=str(binary), binarySha256=digest(binary), stage="built")
            binaries[product] = binary
        except Exception as error:
            result.update(status="failed", error=repr(error))
            print(f"{product} build failed: {error!r}", file=sys.stderr)
        write()

    if binaries:
        print("Window checks start in 5 seconds. Keep mouse and keyboard idle.", flush=True)
        time.sleep(5)
    for product, binary in binaries.items():
        result, out = report["products"][product], root / product
        try:
            result["stage"] = "no-display"
            if digest(binary) != result["binarySha256"]:
                raise RuntimeError("Executable changed since build")
            for variable in ("XDG_CONFIG_HOME", "XDG_STATE_HOME", "LOCALAPPDATA"):
                os.environ[variable] = str(out / variable)
            try:
                check_no_display(binary, out)
                result["noDisplay"] = "passed"
            except Exception as error:
                result.update(noDisplay="failed", noDisplayError=repr(error))
                print(f"{product} failed without display: {error!r}", file=sys.stderr)
            result["stage"] = "window"
            write()
            print(f"Testing {product} windows ...", flush=True)
            exercise(product, binary, out, result)
            result["window"] = "passed"
            if result["noDisplay"] == "passed":
                result.update(status="passed", stage="complete")
            else:
                result.update(status="failed", stage="no-display")
        except Exception as error:
            result.update(status="failed", error=repr(error))
            if result["stage"] == "window":
                result["window"] = "failed"
            (out / "failure.log").write_text(traceback.format_exc())
            print(f"{product} failed at {result['stage']}: {error!r}", file=sys.stderr)
        write()
    ok = all(item["status"] == "passed" for item in report["products"].values())
    report["status"] = "passed" if ok else "failed"
    write()
    print(f"{report['status']}: {path}")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
