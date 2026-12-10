"""Rebuild the three frozen Frami pairs from the author OXTs and downstream insertions."""
import argparse
import hashlib
import json
from pathlib import Path
import runpy
from zipfile import ZipFile, ZipInfo, ZIP_DEFLATED

TOOLS = runpy.run_path(str(Path(__file__).with_name("stage-hosted-language-packs.py")))


def checked(data, want, label):
    if hashlib.sha256(data).hexdigest() != want:
        raise ValueError(f"{label} differs from the pinned source")
    return data


def rebuild(archives, upstream, review, base_source, out):
    records = json.loads(review.read_bytes())
    checked(base_source.read_bytes(), records["igerman98"]["sourceSha256"], base_source.name)
    out.mkdir(parents=True)
    for locale, record in sorted(records["locales"].items()):
        oxt = upstream / f"{locale}-full.oxt"
        archive = archives / f"{locale}.tar.zst"
        checked(oxt.read_bytes(), record["upstreamArchiveSha256"], oxt.name)
        checked(archive.read_bytes(), record["pinnedArchiveSha256"], archive.name)
        frozen = TOOLS["files"](archive)
        licence_files = record["sourceNotices"]
        with ZipFile(oxt) as extension, ZipFile(out / f"{locale}-frami-source.zip", "x") as bundle:
            def include(name, content):
                bundle.writestr(ZipInfo(name), content, compress_type=ZIP_DEFLATED)

            for name, fingerprint in sorted(licence_files.items()):
                include(name, checked(extension.read(name), fingerprint, name))
            for suffix in ("aff", "dic"):
                name, = [name for name in extension.namelist() if name.endswith(f"_frami.{suffix}")]
                edit = record[suffix]
                source = checked(extension.read(name), edit["upstreamSha256"], name)
                include(name, source)
                lines = source.splitlines(keepends=True)
                previous = 0
                for record_line in edit["lineInsertions"]:
                    position = record_line["targetLine"]
                    if not previous < position <= len(lines) + 1:
                        raise ValueError(f"{name}: invalid downstream insertion at line {position}")
                    lines.insert(position - 1, record_line["value"].encode("iso-8859-1") + b"\n")
                    previous = position
                target = checked(b"".join(lines), edit["pinnedSha256"], name)
                if target != frozen["spelling." + suffix]:
                    raise ValueError(f"{name}: output differs from the frozen archive")
            include("downstream-source.json", (json.dumps(record, ensure_ascii=False, indent=2) + "\n").encode())
            include("rebuild-frami-pack-sources.py", Path(__file__).read_bytes())
        print(f"{locale}: spelling pair and notices verified")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("archives", "upstream", "review", "base_source", "out"):
        parser.add_argument(name, type=Path)
    rebuild(**vars(parser.parse_args()))
