"""Reproduce word coverage from the original OpenOffice dictionary archives."""

import argparse
import hashlib
import json
from pathlib import Path
import runpy
from zipfile import ZipFile

UPSTREAM = "https://ftp.gwdg.de/pub/openoffice.archived/contrib/dictionaries"
ARCHIVES = {
    "af": ("af_ZA", "14d37df1472f2639214a26414f1e0d64feded50c5171232bb358f2185eef44dc"),
    "nb": ("nb_NO", "a9476b05df8dd5843274669c9786df3e59aa5b5a5b5dddb1cfeb1e24270da61a"),
    "nn": ("nn_NO", "35923d8b37a5b90bd5a69db70229c6380c4c37c6aa1d6d83df04aa98cb6543d8"),
    "sw": ("sw_KE", "74ffe9d50066acab0a46a06cdd243d3ec09f8f35ab046ff7a0192780d8177095"),
}
NORWEGIAN = runpy.run_path(str(Path(__file__).with_name("review-norwegian-wordlists.py")))
TOOLS = NORWEGIAN["TOOLS"]


def digest(data):
    return hashlib.sha256(data).hexdigest()


def words(data, affix):
    encoding = "utf-8-sig" if b"SET UTF-8" in affix else "iso-8859-1"
    return NORWEGIAN["hunspell_words"](data, encoding)


def norwegian_sources(locale, old_sources, new_sources):
    key = "bm" if locale == "nb" else "nn"
    return (
        NORWEGIAN["ordbank"](old_sources / f"ordbank-{locale}-20220201.tar.gz")
        | NORWEGIAN["clarino"](old_sources / f"{locale}-2018-24.tsv")
        | NORWEGIAN["uib"](new_sources / f"uib-{key}.json")
        | NORWEGIAN["hunspell_words"]((new_sources / f"{locale}-pre2026.dic").read_bytes(),
                                     "iso-8859-1")
    )


def verify(frozen_release, historical, old_sources, new_sources):
    index = (frozen_release / "index.json").read_bytes()
    if digest(index) != TOOLS["INDEX_SHA"]:
        raise ValueError("Unexpected frozen release index")
    catalog = {entry["locale"]: entry for entry in json.loads(index)["packs"]}
    out = {}
    for locale, (tag, pin) in ARCHIVES.items():
        filename = f"{tag}.zip"
        original = historical / filename
        archive = frozen_release / f"{locale}.tar.zst"
        frozen = catalog[locale]["sha256"]
        if digest(original.read_bytes()) != pin or digest(archive.read_bytes()) != frozen:
            raise ValueError(f"Unexpected digest for {locale}")
        current = TOOLS["files"](archive)
        with ZipFile(original) as packages:
            filename_dic, filename_aff, filename_readme = (
                f"{tag}.dic", f"{tag}.aff", f"README_{tag}.txt"
            )
            source = packages.read(filename_dic)
            affix = packages.read(filename_aff)
            notice = packages.read(filename_readme)
        current_words = words(current["spelling.dic"], current["spelling.aff"])
        older_words = words(source, affix)
        info = {
            "archive": f"{UPSTREAM}/{filename}", "archiveSha256": pin,
            "frozenArchiveSha256": frozen,
            "originalFileHashes": {filename_dic: digest(source), filename_aff: digest(affix),
                                   filename_readme: digest(notice)},
            "frozenWords": len(current_words), "originalWords": len(older_words),
            "sharedWords": len(current_words & older_words),
            "remainingAfterThisArchiveAlone": len(current_words - older_words),
        }
        if locale in ("nb", "nn"):
            known = norwegian_sources(locale, old_sources, new_sources)
            info["remainingAfterAllReviewedSources"] = len(current_words - known - older_words)
        out[locale] = info
    return out


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for argument in ("frozen_release", "historical", "old_sources", "new_sources"):
        parser.add_argument(argument, type=Path)
    args = parser.parse_args()
    print(json.dumps(verify(args.frozen_release, args.historical,
                            args.old_sources, args.new_sources), indent=2))
