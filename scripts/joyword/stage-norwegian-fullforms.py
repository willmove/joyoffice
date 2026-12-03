"""Stage exact Ordbank full forms that the proposed JoyWord lexicons miss."""

import argparse
import hashlib
import json
from pathlib import Path
import runpy
from tempfile import TemporaryDirectory

TOOLS = Path(__file__).parent
PROOF = runpy.run_path(str(TOOLS / "check-norwegian-lemma-compatibility.py"))
NORWEGIAN = runpy.run_path(str(TOOLS / "review-norwegian-wordlists.py"))


def digest(data):
    return hashlib.sha256(data).hexdigest()


def fill_from_sources(reader, frozen, proposed, sources, output, clarino):
    report = {}
    for locale in ("nb", "nn"):
        name = f"{locale}_NO"
        affix, dictionary = proposed / f"{name}.aff", proposed / f"{name}.dic"
        source = sources / f"ordbank-{locale}-20220201.tar.gz"
        released = PROOF["WORDS"]((frozen / f"{name}.dic").read_bytes(), "utf-8-sig")
        current = dictionary.read_bytes()
        lemmas = PROOF["WORDS"](current, "iso-8859-1")
        forms = NORWEGIAN["ordbank"](source)
        new_headwords = None
        if clarino is not None:
            new_headwords = clarino / f"{locale}.tsv"
            forms.update(NORWEGIAN["clarino"](new_headwords))
        candidates = sorted(word for word in (forms & released) - lemmas
                            if any(ch.isalpha() for ch in word)
                            and all(ch in "-." or (ch.isalpha() and ord(ch) <= 255) for ch in word))
        accepted = PROOF["check_words"](reader, affix, dictionary, candidates, timeout=450)
        missing = [word for word, ok in zip(candidates, accepted, strict=True) if not ok]
        header, _, entries = current.partition(b"\n")
        if int(header.strip()) != len(entries.splitlines()):
            raise ValueError(f"Hunspell header does not match the entry count for {dictionary}")
        eol = b"\r\n" if header.endswith(b"\r") else b"\n"
        suffix = eol.join(word.encode("iso-8859-1") for word in missing)
        count = str(int(header.strip()) + len(missing)).encode()
        if not entries.endswith(b"\n"):
            entries += eol
        repaired = count + eol + entries + (suffix + eol if missing else b"")
        candidate = output / dictionary.name
        candidate.write_bytes(repaired)
        (output / affix.name).write_bytes(affix.read_bytes())
        checked = PROOF["check_words"](reader, affix, candidate, candidates, timeout=450)
        if not all(checked):
            raise ValueError(f"An Ordbank full form is still rejected by {candidate}")
        report[locale] = {"publicSourceSha256": digest(source.read_bytes()), "candidateSha256": digest(current),
                          "repairedSha256": digest(repaired), "queried": len(candidates),
                          "added": len(missing), "stillRejected": checked.count(False)}
        if new_headwords is not None:
            report[locale]["clarinoSourceSha256"] = digest(new_headwords.read_bytes())
    return report



def stage(reader, frozen, proposed, sources, output, clarino=None):
    if output.exists():
        raise FileExistsError(output)
    output.parent.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(dir=output.parent) as scratch:
        staged = Path(scratch) / "dictionaries"
        staged.mkdir()
        report = fill_from_sources(reader, frozen, proposed, sources, staged, clarino)
        staged.rename(output)
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("affix_reader", "frozen_dictionaries", "proposed_dictionaries", "ordbank_archives", "output"):
        parser.add_argument(name, type=Path)
    parser.add_argument("--clarino", type=Path, help="Directory with publisher releases nb.tsv and nn.tsv")
    args = parser.parse_args()
    print(json.dumps(stage(args.affix_reader.resolve(), args.frozen_dictionaries, args.proposed_dictionaries,
                           args.ordbank_archives, args.output, args.clarino), indent=2))
