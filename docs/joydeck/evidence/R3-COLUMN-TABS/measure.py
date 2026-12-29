"""Compare visible lines in 1920 × 1080 exports of probe.py (requires Pillow)."""

import argparse
import csv
from pathlib import Path

from PIL import Image


def measure(path):
    with Image.open(path) as source:
        if source.size != (1920, 1080):
            raise ValueError(f"Expected 1920 × 1080 in {path}")
        pixels = source.convert("RGB").load()
    for row in range(8):
        # Exclude the pale frame. The two lines of 22 pt Calibri have a 52.8 px pitch.
        top = 16 + 132 * row
        for columns, left, right in ((2, 20, 1172), (1, 1280, 1920)):
            bounds = []
            for y0 in (top + 6, top + 59):
                ink = [(x, y) for x in range(left, right) for y in range(y0, y0 + 53)
                       if max(pixels[x, y]) < 110]
                if ink:
                    xs, ys = zip(*ink)
                    bounds.extend((min(xs), min(ys), max(xs), max(ys)))
                elif y0 == top + 6:
                    raise ValueError(f"Missing first line in {path}, row {row+1}, columns {columns}")
            yield (row + 1, columns), bounds


def read_slides(pattern):
    return {(page, *key): bounds for page in range(1, 4)
            for key, bounds in measure(pattern.format(page))}


def record(folder, output):
    native = [read_slides(str(folder / f"{app}-tab-{{}}.png")) for app in ("MS", "WPS")]
    with output.open("x", encoding="utf-8", newline="") as stream:
        writer = csv.writer(stream, lineterminator="\n")
        writer.writerow(["page", "row", "columns", "PowerPoint", "WPS"])
        for key in native[0]:
            writer.writerow([*key, *(" ".join(map(str, result[key])) for result in native)])


def compare(folder, reference):
    rendered = read_slides(str(folder / "slide-{:04d}.png"))
    with reference.open(encoding="utf-8", newline="") as stream:
        rows = {(int(r["page"]), int(r["row"]), int(r["columns"])): r
                for r in csv.DictReader(stream)}
    if rendered.keys() != rows.keys():
        raise ValueError("Reference does not cover all 48 text boxes")
    for app in ("PowerPoint", "WPS"):
        deltas = []
        for key, actual in rendered.items():
            expected = list(map(int, rows[key][app].split()))
            if len(actual) == len(expected):
                deltas.append(max(abs(a - b) for a, b in zip(actual, expected)))
        matched = sum(d <= 2 for d in deltas)
        print(f"{app}: {len(deltas)}/48 line counts, {matched}/48 within 2 px, "
              f"max edge offset for equal counts {max(deltas, default=None)} px")
        if app == "PowerPoint" and matched != 48:
            raise SystemExit("PowerPoint comparison failed. Check fonts and line placement.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--record", type=Path, help="Write new references from native exports")
    parser.add_argument("--reference", type=Path, default=Path(__file__).with_name("bounds.csv"))
    args = parser.parse_args()
    if args.record:
        record(args.folder, args.record)
    else:
        compare(args.folder, args.reference)
