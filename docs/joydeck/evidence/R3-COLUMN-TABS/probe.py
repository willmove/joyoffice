"""Build the native comparison slides from the repository's three-slide template."""

import argparse
from pathlib import Path
from xml.sax.saxutils import escape
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo

TEMPLATE = Path(__file__).resolve().parents[4] / "tests/fixtures/joydeck/r1-preview.pptx"
NUMBER = "Alpha\tBeta\t315.25"
WORDS = "Alpha Beta Gamma Delta Epsilon Zeta"
BASE = [
    (NUMBER, "none", 330, "dec"),
    (NUMBER, "square", 330, "dec"),
    (NUMBER, "none", 330, "l"),
    (NUMBER, "none", 330, "r"),
    (NUMBER, "none", 261, "l"),
    (NUMBER, "none", 265, "dec"),
    (WORDS, "none", 330, "dec"),
    (WORDS, "square", 330, "dec"),
]
EDGES = [
    (NUMBER, "none", 286, "r"),
    (NUMBER, "none", 286, "dec"),
    ("Alpha\tBeta\t3.5", "none", 330, "dec"),
    (NUMBER, "none", 330, "ctr"),
    (NUMBER, "square", 330, "r"),
    (NUMBER, "square", 286, "r"),
    (NUMBER, "square", 330, "l"),
    (NUMBER, "square", 261, "l"),
]


def shape(row, columns, case, autofit):
    text, wrap, stop, align = case
    x, width = (10, 576) if columns == 2 else (640, 295.2)
    y = 8 + row * 66
    stops = [(144, "l"), (stop, align), (420, "ctr"), (510, "r")]
    tabs = "".join(f'<a:tab pos="{p * 12700}" algn="{a}"/>' for p, a in stops)
    fit = "<a:spAutoFit/>" if autofit else "<a:noAutofit/>"
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{100 + 2 * row + columns}" '
        f'name="{wrap}-{stop}{align}-{columns}"/><p:cNvSpPr txBox="1"/>'
        '<p:nvPr/></p:nvSpPr><p:spPr><a:xfrm>'
        f'<a:off x="{12700 * x}" y="{12700 * y}"/>'
        f'<a:ext cx="{round(12700 * width)}" cy="{12700 * 62}"/></a:xfrm>'
        '<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:ln w="6350">'
        '<a:solidFill><a:srgbClr val="ADBFD0"/></a:solidFill></a:ln></p:spPr>'
        f'<p:txBody><a:bodyPr wrap="{wrap}" numCol="{columns}" spcCol="152400" '
        f'anchor="t">{fit}</a:bodyPr><a:lstStyle/><a:p>'
        f'<a:pPr defTabSz="609600"><a:buNone/><a:tabLst>{tabs}</a:tabLst></a:pPr>'
        '<a:r><a:rPr sz="2200" spc="125" kern="1400"><a:latin typeface="Calibri"/>'
        f'</a:rPr><a:t>{escape(text)}</a:t></a:r></a:p></p:txBody></p:sp>'
    )


def build(output):
    pages = {f"ppt/slides/slide{i}.xml": (rows, i == 3)
             for i, rows in enumerate((BASE, EDGES, BASE), 1)}
    with ZipFile(TEMPLATE) as source, ZipFile(output, "x") as target:
        for name in source.namelist():
            data = source.read(name)
            if name in pages:
                cases, fit = pages[name]
                header, separator, _ = data.partition(b"</p:grpSpPr>")
                if not separator:
                    raise ValueError(f"Unexpected slide structure in {name}")
                objects = "".join(
                    shape(i, columns, case, fit)
                    for i, case in enumerate(cases)
                    for columns in (2, 1)
                )
                data = (
                    header + separator + objects.encode()
                    + b"</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"
                )
            target.writestr(ZipInfo(name), data, compress_type=ZIP_DEFLATED)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path, help="A new .pptx file")
    build(parser.parse_args().output)
