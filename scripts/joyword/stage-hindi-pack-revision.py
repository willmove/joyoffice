"""Stage the notice-corrected Hindi archive against the frozen language-pack contract."""

import argparse
import io
import json
from pathlib import Path
import runpy
import subprocess
import tarfile
import tomllib
from zipfile import ZipFile, ZIP_DEFLATED, ZipInfo

try:
    from compression import zstd
except ImportError:
    zstd = None

TOOLS = runpy.run_path(str(Path(__file__).with_name("stage-hosted-language-packs.py")))
SOURCES = runpy.run_path(str(Path(__file__).with_name("verify-language-pack-sources.py")))
LOCALE = "hi"
ASSET = f"{LOCALE}.tar.zst"


def stage(archives, review, sources, index, out):
    decision = json.loads(review.read_bytes())
    revision = decision["hindiRevision"]
    lock = decision["supplement"]
    inputs = {}
    for filename in revision["supplement"]:
        if Path(filename).name != filename:
            raise ValueError("Supplement must be named by basename")
        inputs[filename] = (sources / filename).read_bytes()
        if TOOLS["digest"](inputs[filename]) != lock[filename]["sha256"]:
            raise ValueError(f"Unreviewed Hindi input: {filename}")

    frozen = (archives / "index.json").read_bytes()
    if TOOLS["digest"](frozen) != TOOLS["INDEX_SHA"]:
        raise ValueError("Expected the pinned frozen pack index")
    entry = next(row for row in json.loads(frozen)["packs"] if row["locale"] == LOCALE)
    archive = archives / ASSET
    data = archive.read_bytes()
    if len(data) != entry["size"] or TOOLS["digest"](data) != entry["sha256"]:
        raise ValueError("Hindi archive differs from frozen release")
    members = TOOLS["files"](archive)
    with ZipFile(io.BytesIO(inputs["hi-affix-source.zip"])) as source:
        affix = SOURCES["hindi_affix"](source.read("Hindi/hi_IN.aff"))
        notice = source.read("Hindi/LICENSES-en.txt")
    with ZipFile(io.BytesIO(inputs["hi-wordlist-source.zip"])) as source:
        wordlist = b"207694\n" + source.read("Hindi/hi_IN.dic").replace(b"\r\n", b"\n")
        old_notice = source.read("Hindi/COPYING").replace(b"\r\n", b"\n")
    if (affix, wordlist, old_notice) != (members["spelling.aff"], members["spelling.dic"], members["LICENCES/COPYING"]):
        raise ValueError("Hindi dictionary or original notice differs from the author inputs")
    if b"GPLv3 license" not in notice or b"Version 3, 29 June 2007" not in inputs["gpl-3.0.txt"]:
        raise ValueError("GPL version in the author notice or bundled text differs from the review")

    before = members["pack.toml"].decode("utf-8")
    old_version = tomllib.loads(before)["version"]
    new_version = old_version + ".license1"
    new_licence = "GPL-3.0-only AND MIT"
    manifest, sections = before.split("\n[[source]]", 1)
    manifest = manifest.replace(entry["licence"], new_licence).replace(old_version, new_version)
    manifest = manifest.replace('"GPL-2.0-or-later.txt", "MIT.txt"', '"GPL-3.0-only.txt", "GPL-2.0-or-later.txt", "MIT.txt"')
    sections = sections.split("\n[[source]]")
    for i, block in enumerate(sections):
        if tomllib.loads(block.lstrip())["file"] in ("spelling.aff", "spelling.dic"):
            sections[i] = block.replace('licence = "GPL-2.0-or-later"', 'licence = "GPL-3.0-only"')
    members["pack.toml"] = (manifest + "\n[[source]]" + "\n[[source]]".join(sections)).encode("utf-8")
    members["LICENCES/GPL-3.0-only.txt"] = inputs["gpl-3.0.txt"]
    members["LICENCES/LICENSES-en.txt"] = notice

    snapshot = json.loads(index.read_bytes())
    matches = [row for row in snapshot["packs"] if row["locale"] == LOCALE]
    if matches != [entry]:
        raise ValueError("The input index must still identify the original Hindi archive")
    out.mkdir(parents=True)
    stream = io.BytesIO()
    with tarfile.open(fileobj=stream, mode="w") as bundle:
        for path, content in sorted(members.items()):
            member = tarfile.TarInfo(path)
            member.size = len(content)
            member.mode = 0o644
            bundle.addfile(member, io.BytesIO(content))
    raw = stream.getvalue()
    data = zstd.compress(raw) if zstd is not None else subprocess.run(
        ["zstd", "-q", "-c"], input=raw, capture_output=True, check=True
    ).stdout
    (out / ASSET).write_bytes(data)
    verified = TOOLS["files"](out / ASSET)
    if verified != members:
        raise ValueError("The new Hindi archive could not be read back")
    matches[0].update(version=new_version, licence=new_licence, size=len(data), sha256=TOOLS["digest"](data),
                      url=f"https://github.com/willmove/joyoffice/releases/download/{revision['tag']}/{ASSET}")
    # The old archive has a different digest. Its index can be reinstalled as
    # a separate release; a URL fallback must resolve to the current digest.
    TOOLS["write"](out / "index.json", snapshot)
    with ZipFile(out / "sources-and-notices.zip", "x") as bundle:
        for name, content in sorted(inputs.items()):
            entry_info = ZipInfo("upstream/" + name)
            bundle.writestr(entry_info, content, compress_type=ZIP_DEFLATED)
        for name, content in sorted(verified.items()):
            if name.startswith("LICENCES/") or name in ("spelling.aff", "spelling.dic", "hyphenation.pat", "pack.toml"):
                bundle.writestr(ZipInfo(name), content, compress_type=ZIP_DEFLATED)
        bundle.writestr(ZipInfo("publication-review.json"), review.read_bytes(), compress_type=ZIP_DEFLATED)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for argument in ("archives", "review", "sources", "index", "out"):
        parser.add_argument(argument, type=Path)
    stage(**vars(parser.parse_args()))
