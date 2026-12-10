"""Verify the preferred dictionary files used for the 2026-12-02 language-pack review."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import runpy
import subprocess
import tarfile

TOOLS = runpy.run_path(str(Path(__file__).with_name("stage-hosted-language-packs.py")))
VI_AFFIX = "ff38d3fed525263a4b3796ab7ad0135cdcfcd0dc"
VI_WORDS = "918d41300153eb8853d8cab0c9a33fea758d5133"
HI_AFFIX = "a44828e5dc4d49f344c87187ec401f9a4bb56965"
HI_WORDS = "0920cbab365c724bb4e04052fdb2d93a49f1988b"


def git_file(repo, revision, path):
    return subprocess.check_output(["git", "-C", repo, "show", f"{revision}:{path}"])


def hindi_affix(data):
    """Move the encoding directive to the first line and match LibreOffice whitespace."""
    lines = data.replace(b"\t", b" ").splitlines()
    normalized = [b"\xef\xbb\xbfSET UTF-8"]
    for line in lines:
        if line.strip() == b"SET UTF-8":
            continue
        if line.startswith(b"#") and b"kriyaa" in line and b"hi-verb3.dic" not in line:
            start = 3 if line.startswith(b"#  ") else 2
            line = line[:start] + b" ".join(line[start:].split())
        normalized.append(line)
    return b"\n".join(normalized) + b"\n"


def verify(archives, vi, hi, et):
    vi_source = {
        "spelling.aff": git_file(vi, VI_AFFIX, "dictionaries/vi-x-New.aff"),
        "spelling.dic": git_file(vi, VI_WORDS, "dictionaries/vi-x-New.dic"),
        "LICENCES/LICENSES-en.txt": git_file(vi, VI_AFFIX, "openoffice/3.x/LICENSES-en.txt")
        .replace(b"SPELLCHECKERVERSION", b"1.0.45"),
    }
    hi_source = {
        "spelling.aff": hindi_affix(git_file(hi, HI_AFFIX, "Hindi/hi_IN.aff")),
        "spelling.dic": b"207694\n" + git_file(hi, HI_WORDS, "Hindi/hi_IN.dic"),
        "LICENCES/COPYING": git_file(hi, HI_WORDS, "Hindi/COPYING"),
    }
    with tarfile.open(et) as source:
        et_source = {
            f"spelling.{suffix}": source.extractfile(f"ispell-et-20030606/latin-9/et_EE.{suffix}").read()
            for suffix in ("aff", "dic")
        }
    index = json.loads((archives / "index.json").read_bytes())
    entries = {item["locale"]: item for item in index["packs"]}
    report = {}
    for locale, actual in (("vi", vi_source), ("hi", hi_source), ("et", et_source)):
        archive = archives / f"{locale}.tar.zst"
        if sha256(archive.read_bytes()).hexdigest() != entries[locale]["sha256"]:
            raise ValueError(f"{locale}: unexpected archive")
        expected = TOOLS["files"](archive)
        for name, rebuilt in actual.items():
            if rebuilt != expected[name]:
                raise ValueError(f"{locale}: {name} differs from the frozen archive")
        report[locale] = {name: sha256(data).hexdigest() for name, data in actual.items()}
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("archives", "vi", "hi", "et"):
        parser.add_argument(name, type=Path)
    print(json.dumps(verify(**vars(parser.parse_args())), indent=2, sort_keys=True))
