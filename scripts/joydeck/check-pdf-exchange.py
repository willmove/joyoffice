"""Verify JoyDeck PDF output using Poppler, qpdf and pypdf, with a generated PPTX."""
import argparse
from collections import Counter
import json
from pathlib import Path
import re
import subprocess

from PIL import Image, ImageChops
from pypdf import PdfReader
from pptx import Presentation
from pptx.util import Pt
from pptx.dml.color import RGBColor
from pptx.enum.shapes import MSO_SHAPE


def fixture(path):
    pres = Presentation()
    pres.slide_width, pres.slide_height = Pt(960), Pt(540)
    slides = [pres.slides.add_slide(pres.slide_layouts[6]) for _ in range(7)]
    for i, slide in enumerate(slides, 1):
        def label(x, y, text):
            box = slide.shapes.add_textbox(Pt(x), Pt(y), Pt(740), Pt(80))
            run = box.text_frame.paragraphs[0].add_run()
            run.text = text
            run.font.size = Pt(36)
            run.font.color.rgb = RGBColor(21, 46, 75)
            return run
        label(72, 72, f"Page{i:02} 中文测试")
        label(72, 196, f"Source{i:02}").hyperlink.address = f"https://example.org/docs/{i}"
        button = slide.shapes.add_shape(MSO_SHAPE.ROUNDED_RECTANGLE, Pt(72), Pt(325), Pt(220), Pt(90))
        button.fill.solid()
        button.fill.fore_color.rgb = RGBColor(0, 108, 97)
        button.text = f"Jump{i:02}"
        button.click_action.target_slide = slides[i % len(slides)]
        slide.notes_slide.notes_text_frame.text = f"Note{i:02} 演讲者备注"
    pres.save(path)


def run(*args):
    return subprocess.run(args, check=True, stdout=subprocess.PIPE).stdout.decode()


def require(ok, *details):
    if not ok:
        raise ValueError(details)


def inspect(folder, layout, per_page):
    path = folder / f"{layout}.pdf"
    run("qpdf", "--check", path)
    fonts = run("pdffonts", path).splitlines()[2:]
    require(fonts and all(row.split()[-5:-2] == ["yes"] * 3 for row in fonts), layout, fonts)
    pages = PdfReader(path, strict=True).pages
    require(len(pages) == (7 + per_page - 1) // per_page, layout, len(pages))
    width, height = (960, 540) if layout == "slides" else (612, 792)
    run("pdftoppm", "-r", "72", "-png", path, folder / layout)
    text = run("pdftotext", "-layout", path, "-").split("\f")
    deltas = []
    for index, page in enumerate(pages):
        tag = (layout, index + 1)
        require(list(page.mediabox) == [0, 0, width, height], tag, page.mediabox)
        first = 1 + index * per_page
        selected = range(first, min(first + per_page, 8))
        labels = [f"{i:02}" for i in selected]
        for content in (page.extract_text(), text[index]):
            for marker in ("Page", "Source", "Jump", "Note"):
                expected = [] if marker == "Note" and layout != "notes" else labels
                found = re.findall(marker + r"(\d\d)", content)
                require(sorted(found) == expected, tag, marker, found)
            compact = "".join(content.split())
            require(compact.count("中文测试") == len(labels), tag, content)
            require(compact.count("演讲者备注") == int(layout == "notes"), tag, content)
        urls, dests = [], []
        for ref in page["/Annots"]:
            link = ref.get_object()
            x0, y0, x1, y1 = link["/Rect"]
            require(link["/Subtype"] == "/Link" and 0 <= x0 < x1 <= width
                    and 0 <= y0 < y1 <= height, tag, link)
            if "/Dest" in link:
                dests.append(link["/Dest"][0].idnum)
            else:
                require(link["/A"]["/S"] == "/URI", tag, link)
                urls.append(link["/A"]["/URI"])
        require(sorted(urls) == [f"https://example.org/docs/{i}" for i in selected], tag, urls)
        expected_ids = [pages[(i % 7) // per_page].indirect_reference.idnum for i in selected]
        require(Counter(dests) == Counter(expected_ids), tag, dests)
        with Image.open(folder / f"{layout}-{index + 1}.png") as rendered:
            require(rendered.size == (width, height), tag, rendered.size)
            if layout == "slides":
                # Compare the embedded, losslessly decoded artwork to the same-size PNG.
                with Image.open(folder / "scene" / f"slide-{first:04}.png") as png:
                    backdrop, content = (layer.image.convert("RGBA") for layer in page.images)
                    combined = Image.alpha_composite(backdrop, content)
                    diff = ImageChops.difference(png.convert("RGB"), combined.convert("RGB"))
                    # Rounding from premultiplied to straight alpha and back.
                    peak = max(hi for _, hi in diff.getextrema())
                    require(peak <= 2, tag, peak)
                    deltas.append(peak)
    return dict(**({"maxRgbDeltas": deltas} if deltas else {}), pages=len(pages), points=[width, height], urls=7, destinations=7,
                embeddedUnicodeSubsets=[row.split()[0].split("+")[-1] for row in fonts])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("directory", type=Path)
    args = parser.parse_args()
    folder = args.directory
    folder.mkdir(parents=True, exist_ok=False)
    source = folder / "generated.pptx"
    fixture(source)
    run(args.cli, "export", source, "--format", "png", "--output", folder / "scene")
    report = {}
    for layout, n in [("slides", 1), ("notes", 1), ("handouts-3", 3), ("handouts-6", 6)]:
        run(args.cli, "export", source, "--format", "pdf", "--layout", layout,
            "--dpi", "72", "--output", folder / f"{layout}.pdf")
        report[layout] = inspect(folder, layout, n)
    (folder / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    print(report)


if __name__ == "__main__":
    main()
