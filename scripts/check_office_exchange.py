"""Check core OOXML properties, and make tracked DOCX cases for native Office comparison."""

import argparse
import base64
from collections import Counter
from io import BytesIO
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import xml.etree.ElementTree as ET
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[1]
W = "{http://schemas.openxmlformats.org/wordprocessingml/2006/main}"
M = "{http://schemas.openxmlformats.org/officeDocument/2006/math}"
CORE = "{http://schemas.openxmlformats.org/package/2006/metadata/core-properties}"
TERMS = "{http://purl.org/dc/terms/}"
DC = "{http://purl.org/dc/elements/1.1/}"
EXT = "{http://schemas.openxmlformats.org/officeDocument/2006/extended-properties}"
PROPERTIES = (DC + "creator", TERMS + "created", TERMS + "modified", CORE + "lastModifiedBy")
CASES = {
    "footnote": ("references.footnote", dict(text="脚注")),
    "endnote": ("references.endnote", dict(text="尾注")),
    "link": ("insert.link", dict(url="https://example.org/", text="链接")),
    "equation": ("insert.equation", dict(linear="x+2", edit=False)),
    "field": ("insert.field", dict(instr="PAGE", result="1")),
    "caption": ("references.caption", dict(label="Figure", text="测试题注")),
    "table": ("insert.table", dict(rows=2, cols=2)),
}


def run(*args):
    result = subprocess.run(args, capture_output=True, timeout=90)
    if result.returncode:
        raise RuntimeError(result.stderr.decode("utf-8", errors="replace")[:1000])
    return result.stdout


def properties(archive):
    if "docProps/core.xml" not in archive.namelist():
        return {}
    core = ET.fromstring(archive.read("docProps/core.xml"))
    return {tag: core.findtext(tag) for tag in PROPERTIES if core.findtext(tag)}


def check_sheet(cli, corpus):
    counts = Counter()
    for source in sorted(corpus.rglob("*.xlsx")):
        data = run(cli, "run", "--in", source, "--cmd", 'file.saveBytes={"format":"xlsx"}')
        binary = base64.b64decode(json.loads(data.splitlines()[-1])["result"]["base64"], validate=True)
        with ZipFile(source) as original, ZipFile(BytesIO(binary)) as result:
            before = properties(original)
            if before != properties(result):
                raise ValueError(f"Core property mismatch in {source.name}")
            core = ET.fromstring(result.read("docProps/core.xml"))
            for tag in ("created", "modified"):
                date = core.find(TERMS + tag)
                if date is not None and date.get("{http://www.w3.org/2001/XMLSchema-instance}type") != "dcterms:W3CDTF":
                    raise ValueError(f"Unexpected timestamp type in {source.name}")
            app = ET.fromstring(result.read("docProps/app.xml"))
            if app.findtext(EXT + "Application") != "JoySheet":
                raise ValueError(f"Unexpected producer in {source.name}")
            counts["books"] += 1
            counts.update(tag.split("}")[-1] for tag in before)
    if not all(counts[tag.split("}")[-1]] for tag in PROPERTIES):
        raise ValueError("Missing test coverage for at least one property")
    print(json.dumps(counts, sort_keys=True))


def reject_and_compare(cli, sample, rejected):
    run(cli, "run", sample, "--cmd", "review.rejectAll", "--save", rejected)
    with ZipFile(rejected) as archive:
        body = ET.fromstring(archive.read("word/document.xml")).find(W + "body")
        text = "".join(node.text or "" for node in body.iter(W + "t"))
        forbidden = ("tbl", "ins", "del", "fldChar", "footnoteReference", "endnoteReference", "hyperlink")
        if (text != "甲方同意原条款。" or len(body.findall(W + "p")) != 1
                or any(body.find(".//" + W + tag) is not None for tag in forbidden)
                or body.find(".//" + M + "oMath") is not None):
            raise ValueError(f"{sample.name}: rejected document differs from original")


def check_native(cli, folder):
    """Check the seven unchanged tracked files resaved by each native editor."""
    with TemporaryDirectory() as tmp:
        for editor in ("ms", "wps"):
            for name in CASES:
                sample = folder / f"{name}.{editor}.docx"
                reject_and_compare(cli, sample, Path(tmp) / sample.name)
                if name == "equation":
                    accepted = Path(tmp) / f"accepted.{editor}.docx"
                    run(cli, "run", sample, "--cmd", "review.acceptAll", "--save", accepted)
                    with ZipFile(accepted) as archive:
                        xml = ET.fromstring(archive.read("word/document.xml"))
                        result = "".join(node.text or "" for node in xml.iter(M + "t"))
                        if result != "x+2" or xml.find(".//" + W + "ins") is not None:
                            raise ValueError(f"{sample.name}: accepted equation mismatch")
            print(f"{editor}: {len(CASES)} rejections, accepted equation checked")


def check_word(cli, folder):
    # A fresh folder also permits inspecting each candidate externally before accepting/rejecting.
    folder.mkdir(parents=True, exist_ok=False)
    text_file = folder / "original.txt"
    text_file.write_text("甲方同意原条款。", encoding="utf-8")
    source = folder / "original.docx"
    run(cli, "convert", text_file, source)
    for name, (command, params) in CASES.items():
        sample = folder / f"{name}.docx"
        rejected = folder / f"{name}-rejected.docx"
        actions = ["caret.docEnd", 'review.trackChanges={"value":true}']
        if name in ("equation", "field", "table"):
            actions.append('select.text={"text":"原条款"}')
        actions.append(command + "=" + json.dumps(params))
        run(cli, "run", source, *[v for op in actions for v in ("--cmd", op)], "--save", sample)
        with ZipFile(sample) as archive:
            xml = ET.fromstring(archive.read("word/document.xml"))
            if not list(xml.iter(W + "ins")):
                raise ValueError(f"{name}: no insertion revision")
            if name == "table":
                cells = list(xml.iter(W + "tc"))
                if len(cells) != 4 or any(c.find(f"{W}p/{W}pPr/{W}rPr/{W}ins") is None for c in cells):
                    raise ValueError("Word requires revision marks inside each new cell")
            if name == "link":
                instructions = [i.text for ins in xml.iter(W + "ins") for i in ins.iter(W + "instrText")]
                if not any('HYPERLINK "https://example.org/"' in text for text in instructions if text):
                    raise ValueError("The hyperlink itself is outside the revision")
            if name == "caption" and xml.find(f"{W}body/{W}p[1]/{W}pPr/{W}rPr/{W}ins") is None:
                raise ValueError("Missing tracked break before the final caption")
        reject_and_compare(cli, sample, rejected)
    print(f"Tracked insertions and rejection after reopening: {len(CASES)}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin", type=Path, default=ROOT / "target/debug")
    parser.add_argument("--corpus", type=Path, default=ROOT / "scripts/joysheet/tests/data")
    parser.add_argument("--word-cases", type=Path, help="new directory for tracked Word documents")
    parser.add_argument("--native-cases", type=Path, help="existing directory with CASE.ms.docx and CASE.wps.docx")
    options = parser.parse_args()
    check_sheet(options.bin.resolve() / "joysheet-cli", options.corpus)
    if options.word_cases:
        check_word(options.bin.resolve() / "joyword-cli", options.word_cases.resolve())
    if options.native_cases:
        check_native(options.bin.resolve() / "joyword-cli", options.native_cases.resolve())
