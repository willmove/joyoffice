"""Verify recovered JoyWord editing-source bytes and measure overlap with published dictionaries."""

import argparse
import csv
import gzip
import hashlib
import json
from pathlib import Path
import unicodedata

EVIDENCE = (
    Path(__file__).resolve().parents[2]
    / "docs/joyoffice/validation/20261203-craft-edges-word/regression.json"
)


def verify_source(directory, record):
    path = directory / record["file"]
    payload = path.read_bytes()
    if len(payload) != record["size"] or hashlib.sha256(payload).hexdigest() != record["sha256"]:
        raise ValueError(f"{path.name}: differs from the recorded original")
    return payload


def normalize(text):
    return unicodedata.normalize("NFC", text.strip())


def table_headwords(data):
    encoding = "utf-16" if data.startswith((b"\xff\xfe", b"\xfe\xff")) else "utf-8-sig"
    rows = csv.reader(data.decode(encoding).splitlines(), delimiter="\t")
    next(rows)
    return {normalize(term) for row in rows if row for term in row[0].split(",") if term.strip()}


def compare(edits, dictionary):
    records = dictionary.read_text(encoding="utf-8-sig").splitlines()
    if not records or not records[0].isdigit():
        raise ValueError(f"{dictionary.name}: expected a Hunspell word list")
    published = {normalize(record.split("\t", 1)[0].split("/", 1)[0]) for record in records[1:]}
    return {"editingTerms": len(edits), "identicalHeadwords": len(edits & published)}


def check(sources, snapshots):
    evidence = json.loads(EVIDENCE.read_bytes())["sourceMatches"]
    afr = evidence["af"]
    verify_source(sources, afr["readme"])
    verify_source(sources, afr["source"])
    affix_input = verify_source(sources, afr["legacyEditingList"])
    afrikaans = {normalize(term) for term in gzip.decompress(affix_input).decode("latin-1").splitlines() if term.strip()}
    result = {"af": compare(afrikaans, snapshots / "af_ZA.dic")}
    for locale in ("nb", "nn"):
        source = verify_source(sources, evidence[locale]["source"])
        result[locale] = compare(table_headwords(source), snapshots / f"{locale}_NO.dic")
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("editing_sources", type=Path)
    parser.add_argument("publisher_snapshots", type=Path)
    args = parser.parse_args()
    print(json.dumps(check(args.editing_sources, args.publisher_snapshots), indent=2))
