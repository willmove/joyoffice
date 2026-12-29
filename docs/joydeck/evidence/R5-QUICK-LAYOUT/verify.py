"""Compare effective chart elements after native and JoyDeck PPTX saves.
Only Python's standard library is needed. Each deck must have one chart on slide 1.
"""
import argparse
import csv
import json
import posixpath
import subprocess
import tempfile
from pathlib import Path
from xml.etree import ElementTree as ET
from zipfile import ZipFile

HERE = Path(__file__).resolve().parent
SAMPLE = HERE.parents[3] / "tests/fixtures/joydeck/independent.pptx"
KINDS = {"51": "column", "4": "line", "5": "pie"}
PRODUCTS = ("MS", "WPS")


def parse(package, path):
    root = ET.fromstring(package.read(path))
    for node in root.iter():
        node.tag = node.tag.rsplit("}", 1)[-1]
    return root


def chart(path):
    with ZipFile(path) as package:
        slide = parse(package, "ppt/slides/slide1.xml")
        frames = [s for s in slide.iter("graphicFrame") if s.find(".//chart") is not None]
        assert len(frames) == 1, path
        shape = int(frames[0].find(".//cNvPr").get("id"))
        rid = frames[0].find(".//chart").get("{http://schemas.openxmlformats.org/officeDocument/2006/relationships}id")
        rels = parse(package, "ppt/slides/_rels/slide1.xml.rels")
        target = next(r.get("Target") for r in rels if r.get("Id") == rid)
        name = posixpath.normpath(posixpath.join("ppt/slides", target)).lstrip("/")
        model = parse(package, name).find("chart")
        books = {n: package.read(n) for n in package.namelist() if n.startswith("ppt/embeddings/") and not n.endswith("/")}
        return shape, model, books


def flag(element, path, default=False):
    child = element.find(path)
    return default if child is None else child.get("val", "1") in {"1", "true"}


def read(chart):
    plot = chart.find("plotArea")
    group = next(e for e in plot if e.tag.endswith("Chart"))
    legend = chart.find("legend")
    axis = plot.find("valAx")
    table = plot.find("dTable")
    labels = []
    for series in group.findall("ser"):
        labels.append(tuple(not flag(series, "dLbls/delete") and flag(
            series, "dLbls/" + name, flag(group, "dLbls/" + name))
            for name in ("showVal", "showPercent", "showCatName")))
    # A native chart converted from columns to pie can retain other,
    # invisible series. The same effective switches must hold on all of them.
    assert len(set(labels)) == 1, labels
    result = dict(family=group.tag, title=chart.find("title") is not None and not flag(chart, "autoTitleDeleted"),
                  legend=legend.find("legendPos").get("val") if legend is not None else None,
                  labels="|".join(key for key, yes in zip(("value", "percent", "category"), labels[0]) if yes), table=table is not None, keys=flag(plot, "dTable/showKeys"))
    if axis is not None:
        result.update(x_title=plot.find("catAx/title") is not None, y_title=axis.find("title") is not None,
                      y_hidden=flag(axis, "delete"), major=axis.find("majorGridlines") is not None,
                      minor=axis.find("minorGridlines") is not None)
    return result


def compare(path, reference):
    actual = {k: str(v) if v is not None else "" for k, v in read(chart(path)[1]).items()}
    delta = {k: (v, actual.get(k, "")) for k, v in reference.items() if v != actual.get(k, "")}
    assert not delta, (str(path), delta)


def content(kind, **options):
    return dict(command="content", action=dict(kind=kind, **options))


def edit(cli, source, destination, family, number):
    if source == SAMPLE:
        series = ["收入"] if family == "5" else ["收入", "成本", "利润"]
        actions = [content("insert-chart", chart_type=KINDS[family], series_names=series),
                   content("chart-title", title="季度收入")]
    else:
        shape, _, books = chart(source)
        actions = [dict(command="select", page=1, shapes=[shape])]
    actions.append(content("chart-quick-layout", layout=int(number), title="图表标题", axis_title="坐标轴标题"))
    if source == SAMPLE:
        actions.extend([dict(command="undo"), dict(command="redo")])
    script = destination.with_suffix(".json")
    script.write_text(json.dumps(actions, ensure_ascii=False), encoding="utf8")
    subprocess.run([cli, "edit", source, "--script", script, "--output", destination],
                   check=True, stdout=subprocess.DEVNULL)
    if source != SAMPLE:
        assert books and books == chart(destination)[2], destination


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("references", type=Path, nargs="?", help="MS-51-l1.pptx etc. produced by native ApplyLayout")
    parser.add_argument("--saved", type=Path, help="JoyDeck output 51-l1.pptx etc. and MS/ and WPS/ copies")
    parser.add_argument("--cli", type=Path, help="joydeck-cli for inserting and editing charts")
    parser.add_argument("--out", type=Path, help="optional new scratch directory when using --cli")
    args = parser.parse_args()
    if not any((args.saved, args.references, args.cli)):
        parser.error("specify --cli, --saved or a references directory")
    with (HERE / "elements.csv").open(encoding="utf8") as baseline:
        rows = list(csv.DictReader(baseline))
    assert len(rows) == 23
    checked = 0
    with tempfile.TemporaryDirectory() as scratch:
        if args.out:
            args.out.mkdir(parents=True)
        dest = args.out or Path(scratch)
        for record in rows:
            row = record.copy()
            family = row.pop("type")
            number = row.pop("MS")
            wps = row.pop("WPS")
            name = f"{family}-l{number}.pptx"
            if args.saved:
                for folder in ("", *PRODUCTS):
                    compare(args.saved / folder / name, row)
                    checked += 1
            if args.cli:
                edit(args.cli, SAMPLE, dest / name, family, number)
                compare(dest / name, row)
                checked += 1
            if args.references:
                for product, index in (("MS", number), ("WPS", wps)):
                    compare(args.references / f"{product}-{family}-l{index}.pptx", row)
                    checked += 1
                    if args.cli:
                        src = args.references / f"{product}-{family}-default.pptx"
                        output = dest / f"{product}-{name}"
                        edit(args.cli, src, output, family, number)
                        compare(output, row)
                        checked += 1
            if args.saved and args.cli:
                # Cycle through the native saves, including title and axis restoration.
                cases = [r["MS"] for r in rows if r["type"] == family]
                previous = cases[cases.index(number) - 1]
                for product in PRODUCTS:
                    src = args.saved / product / f"{family}-l{previous}.pptx"
                    output = dest / f"swap-{product}-{name}"
                    edit(args.cli, src, output, family, number)
                    compare(output, row)
                    checked += 1
    print(f"Verified {checked} chart layouts against the native element matrix.")


if __name__ == "__main__":
    main()
