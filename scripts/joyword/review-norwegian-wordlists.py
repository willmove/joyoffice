"""Compare the two frozen Norwegian spellcheckers with their editable source snapshots."""

import argparse
import csv
import hashlib
import io
import json
import re
import runpy
import tarfile
import unicodedata
from pathlib import Path
from zipfile import ZipFile

TOOLS = runpy.run_path(str(Path(__file__).with_name("stage-hosted-language-packs.py")))
PREDECESSOR = "f2ff99058268502bdcf4cad25c1ca2935ad8aa7d"


def normalized(text):
    return unicodedata.normalize("NFC", text.strip().replace("|", ""))


def hunspell_words(data, encoding):
    lines = data.decode(encoding).splitlines()
    if not lines or not lines[0].strip().isdecimal():
        raise ValueError("Missing Hunspell dictionary count")
    words = set()
    for line in lines[1:]:
        fields = re.split(r"(?<!\\)/|\t", line, maxsplit=1)
        if word := normalized(fields[0].replace(r"\/", "/")):
            words.add(word)
    return words


def ordbank(path):
    with tarfile.open(path) as archive:
        files = [name for name in archive.getnames() if name.rsplit("/", 1)[-1].startswith("fullform")]
        if len(files) != 1:
            raise ValueError(f"{path}: could not identify a unique full-form table")
        stream = archive.extractfile(files[0])
        if stream is None:
            raise ValueError(f"{path}: missing full-form table")
        rows = iter(stream)
        header = next(rows).decode("iso-8859-1").strip().split("\t")
        word = header.index("OPPSLAG")
        return {normalized(row.decode("iso-8859-1").split("\t")[word]) for row in rows}


def ordbank_fullforms(path):
    with ZipFile(path) as archive:
        dataset, = (entry for entry in archive.namelist() if entry.endswith(".tsv"))
        with io.TextIOWrapper(archive.open(dataset), encoding="utf-8-sig") as stream:
            rows = csv.DictReader(stream, delimiter="\t")
            if not rows.fieldnames or "wordform" not in rows.fieldnames:
                raise ValueError(f"{path}: missing wordform column")
            return {normalized(row["wordform"]) for row in rows}


def clarino(path):
    with path.open(encoding="utf-16") as file:
        next(file)
        return {normalized(v) for row in file for v in row.split("\t", 1)[0].split(",")}


def uib(path):
    rows = json.loads(path.read_bytes())
    words = {normalized(row[0]) for row in rows}
    words.update(normalized(form) for row in rows for pattern in row[5]
                 for form in pattern if isinstance(form, str) and form.strip())
    return words


def receipt(path, url):
    with path.open("rb") as file:
        sha = hashlib.file_digest(file, "sha256").hexdigest()
    return {"url": url, "sha256": sha}


def review(archives, older_sources, new_sources, fullforms_2026=None):
    def digest(data):
        return hashlib.sha256(data).hexdigest()

    raw_index = (archives / "index.json").read_bytes()
    if digest(raw_index) != TOOLS["INDEX_SHA"]:
        raise ValueError("Unexpected frozen release index")
    frozen = {entry["locale"]: entry for entry in json.loads(raw_index)["packs"]}
    output = {}
    catalog = "https://www.nb.no/sbfil/leksikalske_databaser/ordbank"
    libreoffice = f"https://raw.githubusercontent.com/LibreOffice/dictionaries/{PREDECESSOR}/no"
    for locale, lang, release, handle in (("nb", "bm", "nob_2005", 152), ("nn", "nn", "nno_2012", 151)):
        pack = archives / f"{locale}.tar.zst"
        if digest(pack.read_bytes()) != frozen[locale]["sha256"]:
            raise ValueError(f"{locale}: the frozen archive digest differs")
        expected = hunspell_words(TOOLS["files"](pack)["spelling.dic"], "utf-8-sig")
        bank = older_sources / f"ordbank-{locale}-20220201.tar.gz"
        revisions = older_sources / f"{locale}-2018-24.tsv"
        latest = new_sources / f"uib-{lang}.json"
        prior = new_sources / f"{locale}-pre2026.dic"
        sources = [
            ("ordbank", ordbank(bank), bank, f"{catalog}/20220201_norsk_ordbank_{release}.tar.gz"),
            ("clarino", clarino(revisions), revisions, f"https://hdl.handle.net/11509/{handle}"),
            ("uib", uib(latest), latest, f"https://ord.uib.no/{lang}/fil/lemma_expanded.json"),
            ("previousSpellNorwegian", hunspell_words(prior.read_bytes(), "iso-8859-1"),
             prior, f"{libreoffice}/{locale}_NO.dic"),
        ]
        if fullforms_2026 is not None:
            filename = f"20260915_norsk_ordbank_{release.split('_')[0]}.zip"
            fullforms = fullforms_2026 / filename
            sources.append(("ordbank2026", ordbank_fullforms(fullforms), fullforms,
                            f"https://www.nb.no/sbfil/norsk_ordbank/{filename}"))
        remaining = set(expected)
        coverage = {}
        for name, words, path, url in sources:
            size = len(remaining)
            remaining.difference_update(words)
            coverage[name] = dict(receipt(path, url), firstMatch=size - len(remaining))
        output[locale] = {
            "frozenWords": len(expected),
            "frozenArchiveSha256": frozen[locale]["sha256"],
            "sources": coverage,
            "unresolved": len(remaining),
            "unresolvedSetSha256": digest("\n".join(sorted(remaining)).encode()),
        }
    return output


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archives", type=Path)
    parser.add_argument("older_sources", type=Path)
    parser.add_argument("new_sources", type=Path)
    parser.add_argument("--ordbank-2026", type=Path, metavar="DIRECTORY",
                        help="Add the official September 2026 full-form ZIPs to the coverage comparison")
    args = parser.parse_args()
    print(json.dumps(review(args.archives, args.older_sources, args.new_sources, args.ordbank_2026), indent=2))
