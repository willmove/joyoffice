"""Verify the Korean language pack from the released author source and update patches."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import runpy
import subprocess
import tempfile
from zipfile import ZipFile

TOOLS = runpy.run_path(str(Path(__file__).with_name("stage-hosted-language-packs.py")))
AUTHOR = "ko-aff-dic-0.7.92/"
SOURCE = "hunspell-dict-ko-0.7.92/"


def verify(archives, author_source, author_release, original_notice, patches):
    frozen = (archives / "index.json").read_bytes()
    if sha256(frozen).hexdigest() != TOOLS["INDEX_SHA"]:
        raise ValueError("Expected the frozen pack index")
    archive = archives / "ko.tar.zst"
    entry = next(pack for pack in json.loads(frozen)["packs"] if pack["locale"] == "ko")
    if sha256(archive.read_bytes()).hexdigest() != entry["sha256"]:
        raise ValueError("Korean archive differs from the frozen release")
    expected = TOOLS["files"](archive)
    with ZipFile(author_source) as source, ZipFile(author_release) as release:
        for name in ("LICENSE.md", "LICENSE.GPL-3"):
            if source.read(SOURCE + name) != release.read(AUTHOR + name):
                raise ValueError(f"Author source and release disagree on {name}")
        # Keep the editable inputs and all original grants alongside the
        # generated pair and the LibreOffice attribution update.
        for name in ("dict-ko-builtins.yaml", "dict-ko-data.yaml", "make-aff-dic.py",
                     "LICENSE.CC-BY-SA-2.0-KR", "LICENSE.CC-BY-SA-4.0", "CREDITS"):
            if not source.read(SOURCE + name):
                raise ValueError(f"Missing author source or notice {name}")
        with tempfile.TemporaryDirectory(prefix="joyword-ko-") as isolated:
            work = Path(isolated)
            folder = work / "ko_KR"
            folder.mkdir()
            for suffix in ("aff", "dic"):
                (folder / f"ko_KR.{suffix}").write_bytes(release.read(AUTHOR + f"ko.{suffix}"))
            (folder / "README_ko_KR.txt").write_bytes(original_notice.read_bytes())
            for patch in patches:
                subprocess.run(["git", "-c", "core.autocrlf=false", "apply", str(patch.resolve())],
                               cwd=work, check=True)
            actual = {
                "spelling.aff": (folder / "ko_KR.aff").read_bytes(),
                "spelling.dic": (folder / "ko_KR.dic").read_bytes(),
                "LICENCES/README_ko_KR.txt": (folder / "README_ko_KR.txt").read_bytes(),
            }
    for name, payload in actual.items():
        if payload != expected[name]:
            raise ValueError(f"Rebuilt file {name} differs from the frozen pack")
    return {name: sha256(payload).hexdigest() for name, payload in actual.items()}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("archives", "author_source", "author_release", "original_notice"):
        parser.add_argument(name, type=Path)
    parser.add_argument("patches", nargs=3, type=Path)
    print(json.dumps(verify(**vars(parser.parse_args())), indent=2, sort_keys=True))
