"""Reproduce the Windows native cross-check from the repository root with pwsh 7 and both Office apps."""
import argparse
import hashlib
import json
from io import BytesIO
from pathlib import Path
import shutil
import subprocess
import tempfile
from zipfile import ZipFile

from openpyxl import load_workbook
from pptx import Presentation
from pptx.opc.constants import RELATIONSHIP_TYPE as RT

HERE = Path(__file__).resolve().parent
MEDIA = HERE.parents[3] / "tests/fixtures/joydeck/media"
PRODUCTS = ("MS", "WPS")


def digest(data):
    return hashlib.sha256(data).hexdigest()


def select(page):
    return dict(command="select", page=page, shapes=[])


def content(kind, **kwargs):
    return dict(command="content", action=dict(kind=kind, **kwargs))


def edit(cli, source, dest, commands):
    script = dest.with_suffix(".json")
    script.write_text(json.dumps(commands, ensure_ascii=False, separators=(",", ":")), encoding="utf8")
    subprocess.run([cli, "edit", source, "--script", script, "--output", dest], check=True, stdout=subprocess.DEVNULL)


def author(cli, work, origin):
    src = work / f"{origin}-source.pptx"
    out = work / "edited"
    audio = work / f"{origin}-audio.pptx"
    clips = out / f"{origin}-clips.pptx"
    for kind, source, sample, page, dest in (
        ("audio", src, "original-tone.wav", "1", audio),
        ("video", audio, "original-h264-aac.mp4", "2", clips),
    ):
        subprocess.run([cli, f"import-{kind}", source, MEDIA / sample, "--page", page, "--output", dest],
                       check=True, stdout=subprocess.DEVNULL)
    tone = content("transition-sound", name="提示音.wav", wav=list((MEDIA / "original-tone.wav").read_bytes()))
    sound = out / f"{origin}-sound.pptx"
    edit(cli, clips, sound, [
        select(3), tone, content("transition-sound-loop", enabled=True),
        content("slide-transition", effect="fade", option="", duration_ms=750,
                advance_on_click=True, advance_after_ms=None),
        select(4), content("clear-transition-sound", stop_previous=True),
        select(5), content("insert-chart", chart_type="column", series_names=["收入", "成本", "利润"]),
        content("chart-style", style=42), dict(command="undo"), dict(command="redo"),
        content("chart-value", series=0, index=1, value=81.25),
    ])
    edit(cli, sound, out / f"{origin}-clear.pptx", [
        select(3), content("clear-transition-sound", stop_previous=False),
        select(4), content("clear-transition-sound", stop_previous=False),
    ])
    edit(cli, work / f"{origin}-reference.pptx", out / f"{origin}-once.pptx", [
        select(3), content("transition-sound-loop", enabled=False),
    ])
    edit(cli, src, out / f"{origin}-all.pptx", [
        select(2), tone, content("transition-sound-loop", enabled=True), content("apply-transition-all"),
    ])


def chart_data(path):
    charts = [s.chart for slide in Presentation(path).slides for s in slide.shapes if s.has_chart]
    assert len(charts) == 1
    chart = charts[0]
    workbook = chart.part.part_related_by(RT.PACKAGE)
    book = load_workbook(BytesIO(workbook.blob), data_only=True, read_only=True)
    try:
        data = list(book.active.values)
    finally:
        book.close()
    labels = [c.label for c in chart.plots[0].categories]
    series = [(s.name, list(s.values)) for s in chart.series]
    assert series[0][1][1] == 81.25 and data[2][1] == 81.25
    assert [r[0] for r in data[1:]] == labels
    for index, (name, values) in enumerate(series, start=1):
        assert data[0][index] == name and [r[index] for r in data[1:]] == values
    return labels, series


def check(cli, work, product, path):
    dst = work / f"{product}-{path.name}"
    state = json.loads(dst.with_suffix(".json").read_text(encoding="utf8"))
    pages = state["pages"]
    case = path.stem.split("-")[1]
    assert len(pages) == 5
    expected = {"clips": [0]*5, "clear": [0]*5, "once": [0,0,2,1,0],
                "sound": [0,0,2,1,0], "all": [2]*5}[case]
    assert [p["sound"] for p in pages] == expected, (dst, pages)
    loops = [i+1 for i, p in enumerate(pages) if p["loop"]]
    assert loops == {"all": [1,2,3,4,5], "sound": [3]}.get(case, []), (dst, loops)
    media = [v for p in pages for v in p["clips"]]
    styles = [v for p in pages for v in p["style"]]
    assert media == ([2,3] if case in ("sound", "clips", "clear") else [])
    assert styles == ([42] if case in ("sound", "clear") else [])
    if styles:
        assert chart_data(dst) == chart_data(path)
    with ZipFile(dst) as z:
        payloads = {digest(z.read(n)) for n in z.namelist() if n.startswith("ppt/media/")}
    if media or 2 in expected:
        assert digest((MEDIA / "original-tone.wav").read_bytes()) in payloads
    if media:
        assert digest((MEDIA / "original-h264-aac.mp4").read_bytes()) in payloads
    subprocess.run([cli, "content", dst], check=True, stdout=subprocess.DEVNULL)
    return dict(document=path.stem, reader=product, build=state["build"], media=media,
                styles=styles, sound=expected, loopPages=loops, sha256=digest(dst.read_bytes()))


def main():
    arg = argparse.ArgumentParser()
    arg.add_argument("--cli", required=True, type=Path)
    cli = arg.parse_args().cli.resolve(strict=True)
    work = Path(tempfile.mkdtemp(prefix="joydeck-office-"))
    print(work, flush=True)
    shutil.copyfile(MEDIA / "original-tone.wav", work / "original-tone.wav")
    out = work / "edited"
    out.mkdir()
    for phase in ("Create", "Read"):
        for product in PRODUCTS:
            subprocess.run(["pwsh.exe", "-NoProfile", "-File", HERE / "native.ps1",
                            "-Product", product, "-Phase", phase, "-Work", work], check=True)
            if phase == "Create":
                author(cli, work, product)
    paths = sorted(out.glob("*.pptx"))
    assert len(paths) == 10
    results = [check(cli, work, product, path) for product in PRODUCTS for path in paths]
    result = dict(cli=digest(cli.read_bytes()), checks=results)
    (work / "results.json").write_text(json.dumps(result, indent=2) + "\n", encoding="utf8", newline="\n")
    print(f"{len(results)} native round trips passed")


if __name__ == "__main__":
    main()
