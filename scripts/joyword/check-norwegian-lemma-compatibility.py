"""Check current and proposed Norwegian dictionaries through JoyWord's affix reader."""

import argparse
import hashlib
import json
from pathlib import Path
import random
import runpy
import subprocess

WORDS = runpy.run_path(str(Path(__file__).with_name("review-norwegian-wordlists.py")))["hunspell_words"]


def check_words(reader, affix, dictionary, terms):
    process = subprocess.run(
        [reader, "check", affix, dictionary],
        input="\n".join(terms) + "\n",
        encoding="utf-8",
        capture_output=True,
        check=True,
        timeout=90,
    )
    rows = [line.split("\t") for line in process.stdout.splitlines()]
    if [row[0] for row in rows] != terms or any(len(row) != 2 or row[1] not in ("0", "1") for row in rows):
        raise ValueError(f"Invalid affix reader results for {dictionary}")
    return [row[1] == "1" for row in rows]


def compare(reader, frozen, proposed):
    report = {}
    for locale in ("nb", "nn"):
        stem = f"{locale}_NO"
        frozen_aff, frozen_dic = frozen / f"{stem}.aff", frozen / f"{stem}.dic"
        proposed_aff, proposed_dic = proposed / f"{stem}.aff", proposed / f"{stem}.dic"
        frozen_forms = WORDS(frozen_dic.read_bytes(), "utf-8-sig")
        proposed_heads = WORDS(proposed_dic.read_bytes(), "iso-8859-1")
        probes = (
            ("formsOutsideNewLiteralLemmas", frozen_forms - proposed_heads),
            ("sharedLiteralLemmas", frozen_forms & proposed_heads),
        )
        rng = random.Random(4187338)
        report[locale] = {}
        for label, pool in probes:
            terms = rng.sample(sorted(term for term in pool if term.isalpha()), 2048)
            before = check_words(reader, frozen_aff, frozen_dic, terms)
            after = check_words(reader, proposed_aff, proposed_dic, terms)
            report[locale][label] = {
                "sample": len(terms),
                "sampleSha256": hashlib.sha256("\n".join(terms).encode()).hexdigest(),
                "frozenAccepted": sum(before),
                "proposedAccepted": sum(after),
                "lost": sum(old and not new for old, new in zip(before, after, strict=True)),
                "gained": sum(new and not old for old, new in zip(before, after, strict=True)),
            }
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("affix_reader", "frozen_dictionaries", "proposed_dictionaries"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    print(json.dumps(compare(args.affix_reader.resolve(), args.frozen_dictionaries, args.proposed_dictionaries),
                     indent=2))
