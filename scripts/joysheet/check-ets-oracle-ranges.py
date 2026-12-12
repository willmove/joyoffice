"""Check that generated Excel ETS probes use separate values and timeline cells."""
import argparse
from pathlib import Path
import re
from xml.etree import ElementTree as ET
from zipfile import ZipFile


FORECAST = re.compile(r"\bFORECAST\.ETS\(", re.IGNORECASE)
RANGE = re.compile(r"\$([A-Z]+)\$(\d+):\$([A-Z]+)\$(\d+)")


def column(name):
    result = 0
    for char in name:
        result = 26 * result + ord(char) - ord("A") + 1
    return result


def bounds(match):
    start_col, start_row, end_col, end_row = match
    return sorted((column(start_col), column(end_col))), sorted((int(start_row), int(end_row)))


def overlaps(first, second):
    return all(a <= d and c <= b for (a, b), (c, d) in zip(bounds(first), bounds(second)))


def verify(path):
    count = 0
    errors = []
    with ZipFile(path) as book:
        for name in book.namelist():
            if not re.fullmatch(r"xl/worksheets/sheet\d+\.xml", name):
                continue
            sheet = ET.fromstring(book.read(name))
            for cell in sheet.iterfind(".//{*}c"):
                formula = cell.findtext("{*}f") or ""
                if not FORECAST.search(formula):
                    continue
                count += 1
                ranges = RANGE.findall(formula)
                if len(ranges) != 2 or overlaps(*ranges):
                    errors.append(f"{name} {cell.get('r')}: {formula}")
    if not count:
        errors.append("no FORECAST.ETS probes found")
    return count, errors


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("workbooks", nargs="+", type=Path)
    args = parser.parse_args()
    failed = False
    for path in args.workbooks:
        count, errors = verify(path)
        print(f"{path} — {count} forecasts checked, {len(errors)} errors")
        for error in errors:
            print(f"  {error}")
        failed |= bool(errors)
    return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
