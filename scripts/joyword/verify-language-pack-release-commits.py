"""Reproduce byte comparisons against the four language packs' release inputs."""

import argparse
import json
from pathlib import Path
import runpy

SCRIPTS = Path(__file__).resolve().parent
PACKS = runpy.run_path(str(SCRIPTS / "stage-hosted-language-packs.py"))
JAMBO = runpy.run_path(str(SCRIPTS / "review-swahili-wordlist.py"))
RAW = "https://raw.githubusercontent.com/LibreOffice/dictionaries"
ORIGINS = {
    "af": ("892f0f402cf8347aa3273f774365c094c310cf1b", "af_ZA/af_ZA"),
    "nb": ("32b006a2c22a4ac7e8ed3f03346f7b3d85a970a4", "no/nb_NO"),
    "nn": ("32b006a2c22a4ac7e8ed3f03346f7b3d85a970a4", "no/nn_NO"),
}


def compare(release, snapshots, jambo):
    digest = PACKS["digest"]
    index_bytes = (release / "index.json").read_bytes()
    if digest(index_bytes) != PACKS["INDEX_SHA"]:
        raise ValueError("Unexpected frozen release index")
    catalog = {row["locale"]: row for row in json.loads(index_bytes)["packs"]}
    results = {"sw": JAMBO["verify"](release, jambo)}
    for locale, (commit, prefix) in ORIGINS.items():
        archive = release / f"{locale}.tar.zst"
        identity = catalog[locale]
        if archive.stat().st_size != identity["size"] or digest(archive.read_bytes()) != identity["sha256"]:
            raise ValueError(f"{locale}: unexpected frozen archive")
        data = PACKS["files"](archive)
        files = {}
        for ext in ("dic", "aff"):
            name = f"{prefix}.{ext}"
            payload = (snapshots / Path(name).name).read_bytes()
            if payload != data[f"spelling.{ext}"]:
                raise ValueError(f"{locale}: {Path(name).name} differs from the frozen member")
            files[ext] = {"url": f"{RAW}/{commit}/{name}", "sha256": digest(payload)}
        results[locale] = {"archivedDictionaryAndAffix": files, "packSha256": identity["sha256"]}
    return results


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("frozen_release", type=Path)
    parser.add_argument("snapshots", type=Path, help="directory with the upstream .dic and .aff exports")
    parser.add_argument("jambo_archive", type=Path)
    args = parser.parse_args()
    print(json.dumps(compare(args.frozen_release, args.snapshots, args.jambo_archive), indent=2))
