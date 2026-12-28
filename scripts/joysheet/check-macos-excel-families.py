"""Measure typed cache differences after native Excel for Mac recalculates JoySheet exports."""

import argparse
import json
from pathlib import Path
import platform
import runpy
import shutil
import subprocess
import uuid

from formula_workbook import CALENDAR, cells, differences

FAMILIES = ("conditional-aggregates", "matrix-classic-text", "modern-text-date", "engineering-depreciation")

# Excel's full rebuild operates on every workbook. Refuse a shared session and
# address the disposable copy by its unique name, never by window position.
REBUILD = """
on run argv
    set fileName to item 1 of argv
    tell application "Microsoft Excel"
        repeat 150 times
            if (exists workbook fileName) then exit repeat
            delay 0.1
        end repeat
        set wb to workbook fileName
        try
            if (count of workbooks) is not 1 then error "Excel is in use"
            calculate full rebuild
            set value of range "L1" of worksheet 1 of wb to "exchange"
            save wb
        on error failure
            close wb saving no
            error failure
        end try
        close wb saving no
        return version
    end tell
end run
"""


def compare(exported, rebuilt, equal):
    original = cells(exported)
    updated = cells(rebuilt)
    changes = []
    for i, ((expr, kind, value), (new_expr, new_kind, new_value)) in enumerate(zip(original, updated, strict=True), 2):
        # Excel may expand the exponent in this fixed probe. Do not silently
        # compare shifted rows, missing functions, or other formula rewrites.
        if expr != new_expr and not (expr == "BETA.DIST(1E-10,1,5,TRUE)" and
                                     new_expr == "BETA.DIST(0.0000000001,1,5,TRUE)"):
            raise ValueError(f"{rebuilt.name} G{i}: {expr!r} changed to {new_expr!r}")
        if kind != new_kind or (value != new_value and (kind != "n" or not equal(expr, value, new_value))):
            changes.append(dict(cell=f"G{i}", formula=expr, joysheet=[kind, value], excel=[new_kind, new_value]))
    return {"formulas": len(original), "matched": len(original) - len(changes), "differences": changes}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    if platform.system() != "Darwin" or not __debug__:
        parser.error("Use Python without -O on macOS with Excel installed")
    if subprocess.check_output(["osascript", "-e", 'tell application "Microsoft Excel" to count workbooks'],
                               text=True, timeout=30).strip() != "0":
        parser.error("Excel must have no open workbooks")
    out = args.output.resolve()
    out.mkdir(parents=True, exist_ok=False)
    cli = args.cli.resolve(strict=True)
    digest = CALENDAR["digest"]
    report = {"platform": platform.platform(), "cliSha256": digest(cli), "workbooks": {}}
    for family in FAMILIES:
        probe = runpy.run_path(str(Path(__file__).with_name(f"check-{family}.py")))
        for variant in ("base", "edit"):
            name = f"{family}-{variant}"
            source = probe["DATA"] / f"{variant}.xlsx"
            before = digest(source)
            exported = out / f"{name}.xlsx"
            CALENDAR["save"](cli, source, exported, "en")
            if differences(cells(exported), cells(source), probe["equal"]):
                raise ValueError(f"{name}: JoySheet differs from the specification workbook")
            copy = out / f"probe-{uuid.uuid4().hex}.xlsx"
            shutil.copyfile(exported, copy)
            subprocess.run(["open", "-a", "Microsoft Excel", copy], check=True)
            version = subprocess.check_output(["osascript", "-", copy.name], input=REBUILD, text=True, timeout=60).strip()
            if version != report.setdefault("excelVersion", version) or digest(copy) == digest(exported) or before != digest(source):
                raise ValueError(f"{name}: version, output, or original file check failed")
            rebuilt = out / f"{name}-excel.xlsx"
            copy.rename(rebuilt)
            result = compare(exported, rebuilt, probe["equal"])
            result.update(sourceSha256=before, exportedSha256=digest(exported), excelSha256=digest(rebuilt))
            report["workbooks"][name] = result
            print(f"{name}: {result['matched']}/{result['formulas']} matched")
    (out / "report.json").write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
