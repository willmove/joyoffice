"""Verify the two-page media scenario using only Python's standard library."""

from hashlib import sha256
import json
from pathlib import Path
import posixpath
import struct
import sys
from xml.etree import ElementTree as ET
from zipfile import ZipFile

MEDIA = Path(__file__).resolve().parents[4] / "tests/fixtures/joydeck/media"
R = "{http://schemas.openxmlformats.org/officeDocument/2006/relationships}"


def verify(path):
    rows = []
    with ZipFile(path) as archive:
        for page, role, filename in [
            (1, "audio", "original-tone.wav"),
            (2, "video", "original-h264-aac.mp4"),
        ]:
            slide = ET.fromstring(archive.read(f"ppt/slides/slide{page}.xml"))
            edges = ET.fromstring(archive.read(f"ppt/slides/_rels/slide{page}.xml.rels"))
            rels = {edge.attrib["Id"]: edge.attrib for edge in edges}

            def asset(node, ref, kind):
                edge = rels[node.attrib[R + ref]]
                assert edge["Type"].endswith("/" + kind)
                assert edge.get("TargetMode", "Internal") == "Internal"
                return posixpath.normpath(posixpath.join("ppt/slides", edge["Target"])).lstrip("/")

            pictures = [p for p in slide.iterfind(".//{*}pic") if p.find(".//{*}media") is not None]
            assert len(pictures) == 1
            pic = pictures[0]
            legacy = asset(pic.find(".//{*}" + role + "File"), "link", role)
            embedded = asset(pic.find(".//{*}media"), "embed", "media")
            assert legacy == embedded
            payload = archive.read(embedded)
            assert payload == (MEDIA / filename).read_bytes()
            poster = archive.read(asset(pic.find(".//{*}blip"), "embed", "image"))
            assert poster.startswith(b"\x89PNG\r\n\x1a\n")
            size = struct.unpack(">II", poster[16:24])
            assert min(size) > 1
            shape = pic.find(".//{*}cNvPr").attrib["id"]
            assert pic.find(".//{*}hlinkClick").attrib["action"] == "ppaction://media"
            action = slide.find(".//{*}cmd")
            assert action.find(".//{*}spTgt").attrib["spid"] == shape
            target = slide.find(".//{*}" + role + "/{*}cMediaNode/{*}tgtEl/{*}spTgt")
            assert target.attrib["spid"] == shape
            rows.append(dict(page=page, role=role, shape=shape, part=embedded,
                             command=action.attrib["cmd"], poster=size,
                             bytes=len(payload), sha256=sha256(payload).hexdigest()))
    return dict(file=path.name, sha256=sha256(path.read_bytes()).hexdigest(), clips=rows)


if __name__ == "__main__":
    if len(sys.argv) == 1:
        raise SystemExit("Supply at least one JoyDeck output PPTX")
    print(json.dumps([verify(Path(name)) for name in sys.argv[1:]], indent=2))
