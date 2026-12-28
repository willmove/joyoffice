"""Measure typed cache differences after native Excel for Mac recalculates JoySheet exports."""

import argparse
import json
import os
from pathlib import Path
import platform
import runpy
import shutil
import subprocess
import uuid

from formula_workbook import CALENDAR, cells, differences, native

FAMILIES = {"conditional-aggregates": "12", "matrix-classic-text": "5",
            "modern-text-date": "2024", "engineering-depreciation": "12"}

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


def verify(cli, out, name, source, equal, report, *, specification):
    digest = CALENDAR["digest"]
    before = digest(source)
    formulas = [f for f, _, _ in cells(source)]
    if specification:
        portable = out / f"{name}-portable.xlsx"
        CALENDAR["save"](cli, source, portable, "en", profile="portable")
        if differences(cells(portable), cells(source), equal):
            raise ValueError(f"{name}: JoySheet differs from the specification workbook")
    exported = out / f"{name}.xlsx"
    CALENDAR["save"](cli, source, exported, "en")
    if [f for f, _, _ in cells(exported)] != formulas:
        raise ValueError(f"{name}: Mac export changed the source formulas")
    if subprocess.check_output(["osascript", "-e", 'tell application "Microsoft Excel" to count workbooks'],
                               text=True, timeout=30).strip() != "0":
        raise RuntimeError("Excel must have no open workbooks")
    copy = out / f"probe-{uuid.uuid4().hex}.xlsx"
    shutil.copyfile(exported, copy)
    subprocess.run(["open", "-a", "Microsoft Excel", copy], check=True)
    version = subprocess.check_output(["osascript", "-", copy.name], input=REBUILD, text=True, timeout=60).strip()
    if version != report.setdefault("excelVersion", version) or digest(copy) == digest(exported) or before != digest(source):
        raise ValueError(f"{name}: version, output, or original file check failed")
    rebuilt = out / f"{name}-excel.xlsx"
    copy.rename(rebuilt)
    result = compare(exported, rebuilt, equal)
    reopened = out / f"{name}-reopened.xlsx"
    CALENDAR["save"](cli, rebuilt, reopened, "en")
    check = compare(reopened, rebuilt, equal)
    result.update(reopenMatched=check["matched"], reopenDifferences=check["differences"],
                  sourceSha256=before, reopenedSha256=digest(reopened),
                  exportedSha256=digest(exported), excelSha256=digest(rebuilt))
    if specification:
        result["portableSha256"] = digest(portable)
    return result


def failure_count(report):
    books = list(report["workbooks"].values())
    if "supplemental" in report:
        books.append(report["supplemental"])
    return sum(len(book["differences"]) + len(book["reopenDifferences"]) for book in books)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--desktop", type=Path, help="Also exercise the JoySheet window against the rebuilt results")
    parser.add_argument("--zh-cn-edges", action="store_true", help="Also check the additional Simplified Chinese workbook")
    args = parser.parse_args()
    if platform.system() != "Darwin" or not __debug__:
        parser.error("Use Python without -O on macOS with Excel installed")
    if "JOYSHEET_CALC_PROFILE" in os.environ:
        parser.error("Unset JOYSHEET_CALC_PROFILE to verify the default Mac calculation mode")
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
            result = verify(cli, out, name, source, probe["equal"], report, specification=True)
            report["workbooks"][name] = result
            print(f"{name}: {result['matched']}/{result['formulas']} matched")
    if args.zh_cn_edges:
        source = Path(__file__).parent / "tests/data/excel-mac/zh-cn-edges.xlsx"
        numeric = runpy.run_path(str(Path(__file__).with_name("check-engineering-depreciation.py")))["equal"]
        result = verify(cli, out, "zh-cn-edges", source, numeric, report, specification=False)
        report["supplemental"] = result
        print(f"zh-cn-edges: {result['matched']}/{result['formulas']} matched")

    (out / "report.json").write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    failures = failure_count(report)
    if failures:
        raise SystemExit(f"{failures} Excel differences recorded in {out / 'report.json'}")
    if args.desktop:
        program = args.desktop.resolve(strict=True)
        report["desktopSha256"] = digest(program)
        report["desktop"] = {}
        for family, edit in FAMILIES.items():
            probe = runpy.run_path(str(Path(__file__).with_name(f"check-{family}.py")))
            folder = out / family
            folder.mkdir()
            refs = [out / f"{family}-{tag}.xlsx" for tag in ("base", "edit")]
            result = native(program, folder, probe["DATA"].resolve(), edit, "saved.xlsx", probe["equal"], mac_references=refs)
            report["desktop"][family] = result
            print(f"{family}: {result['checkedPerState']} cells × {result['states']} desktop states passed")
        (out / "report.json").write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
