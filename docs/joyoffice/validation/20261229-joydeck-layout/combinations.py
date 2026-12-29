"""Exercise each layout with a modern chart, with and without a prior save."""
import argparse
import csv
import json
from pathlib import Path
import runpy
import subprocess

EVIDENCE = Path(__file__).resolve().parents[3] / "joydeck/evidence/R5-QUICK-LAYOUT"
layouts = runpy.run_path(str(EVIDENCE / "verify.py"))
content = layouts["content"]
chart = layouts["chart"]
STYLE = {"51": 202, "4": 227, "5": 251}


def edit(cli, source, commands, target):
    script = target.with_suffix(".json")
    script.write_text(json.dumps(commands, ensure_ascii=False), encoding="utf8")
    subprocess.run([cli, "edit", source, "--script", script, "--output", target],
                   check=True, stdout=subprocess.DEVNULL)


def readback(cli, path, style):
    data = json.loads(subprocess.check_output([cli, "content", path]))
    model, = [s["kind"] for s in data["slides"][0]["shapes"] if s["kind"]["type"] == "chart"]
    design = model["design"]
    assert (design["kind"], design["style"], design["color"]) == ("modern", style, 13), path
    return model["kind"], model["categories"], [(s["name"], s["values"]) for s in model["series"]]


def run(args):
    out = args.out
    if args.cli:
        out.mkdir(parents=True)
        (out / "seed").mkdir()
    checked = 0
    with (EVIDENCE / "elements.csv").open(encoding="utf8") as f:
        rows = list(csv.DictReader(f))
    assert len(rows) == 23
    for row in rows:
        family, number = row.pop("type"), int(row.pop("MS"))
        row.pop("WPS")
        style = STYLE[family]
        insert = content("insert-chart", chart_type=layouts["KINDS"][family],
                         series_names=["收入"] if family == "5" else ["收入", "成本", "利润"])
        title = content("chart-title", title="季度收入")
        modern = content("modern-chart-style", style=style, color=13)
        def layout(n):
            return content("chart-quick-layout", layout=n, title="图表标题", axis_title="坐标轴标题")
        seed = out / "seed" / f"{family}.pptx"
        if args.cli and not seed.exists():
            edit(args.cli, layouts["SAMPLE"], [insert, title, layout(4), modern], seed)
        for case in ("new", "reopen"):
            dest = out / f"{case}-{family}-{number}.pptx"
            if args.cli:
                if case == "new":
                    edit(args.cli, layouts["SAMPLE"], [insert, title, modern, layout(number)], dest)
                else:
                    shape, _, books = chart(seed)
                    select = dict(command="select", page=1, shapes=[shape])
                    edit(args.cli, seed, [select, layout(number)], dest)
                    assert books and books == chart(dest)[2], dest
            layouts["compare"](dest, row)
            checked += 1
            if args.readback:
                original = readback(args.readback, dest, style)
            if args.native:
                for product in layouts["PRODUCTS"]:
                    saved = out / product / dest.name
                    record = json.loads(saved.with_suffix(".json").read_text(encoding="utf-8-sig"))
                    assert (record["type"], record["style"], record["color"]) == (int(family), style, 13), record
                    layouts["compare"](saved, row)
                    if args.readback:
                        assert original == readback(args.readback, saved, style), saved
                    checked += 1
    print(f"{checked} layout and style checks passed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path, help="new output directory, or existing results for --native")
    parser.add_argument("--cli", type=Path, help="generate fresh samples with this joydeck-cli")
    parser.add_argument("--native", action="store_true", help="also check the Office-saved copies and COM results")
    parser.add_argument("--readback", type=Path, help="re-import and check data and style using joydeck-cli")
    run(parser.parse_args())
