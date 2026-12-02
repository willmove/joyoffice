"""Check a recovered Jambo release against the frozen Swahili language pack."""

import argparse
import hashlib
import json
from pathlib import Path
import runpy
import tarfile


JAMBO = "https://web.archive.org/web/20051217214421id_/http://www.o.ne.tz:80/download/jambo_sw_spellchecker_9dec.tar.gz"
JAMBO_SHA = "b3010408f156886ba78b8a6979cf334fb9cfde07503be17b1225bf1ac9aac60d"
PACK_TOOLS = runpy.run_path(str(Path(__file__).with_name("stage-hosted-language-packs.py")))


def sha(data):
    return hashlib.sha256(data).hexdigest()


def verify(release, historical):
    index = (release / "index.json").read_bytes()
    if sha(index) != PACK_TOOLS["INDEX_SHA"]:
        raise ValueError("Unexpected frozen release index")
    entry, = [row for row in json.loads(index)["packs"] if row["locale"] == "sw"]
    pack = release / "sw.tar.zst"
    if sha(pack.read_bytes()) != entry["sha256"] or sha(historical.read_bytes()) != JAMBO_SHA:
        raise ValueError("Frozen or historical archive digest differs")

    published = PACK_TOOLS["files"](pack)
    names = ("sw_KE.dic", "sw_KE.aff", "README", "LICENSE", "AUTHORS", "dictionary.lst")
    with tarfile.open(historical, mode="r:gz") as archive:
        source = {}
        for name in names:
            with archive.extractfile(f"jambo_sw_spellchecker_9dec/{name}") as file:
                source[name] = file.read()

    def affix_rules(data):
        return [line for raw in data.splitlines() if (line := raw.strip()) and not line.startswith(b"#")]

    if source["sw_KE.dic"] != published["spelling.dic"]:
        raise ValueError("Frozen and historical dictionaries differ")
    if affix_rules(source["sw_KE.aff"]) != affix_rules(published["spelling.aff"]):
        raise ValueError("Frozen and historical affix rules differ")
    return {
        "source": JAMBO,
        "sourceSha256": JAMBO_SHA,
        "frozenArchiveSha256": entry["sha256"],
        "dictionaryRows": len(source["sw_KE.dic"].splitlines()) - 1,
        "dictionaryByteIdentical": True,
        "affixRulesIdentical": True,
        "sourceMembers": {name: sha(payload) for name, payload in source.items()},
        "frozenAffixSha256": sha(published["spelling.aff"]),
        "licenceEvidence": {
            "affixHeader": "LGPL-2.1-or-later",
            "readme": "LGPL",
            "bundledLicenseFile": "GPL-2.0 text",
            "unresolved": ["TUKI and Kamusi source lists and redistribution terms",
                           "Terms applying to the dictionary in the recovered release"],
        },
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("frozen_release", type=Path)
    parser.add_argument("jambo_archive", type=Path)
    args = parser.parse_args()
    print(json.dumps(verify(args.frozen_release, args.jambo_archive), indent=2))
