"""Compare frozen language-pack contents with pinned publisher snapshots."""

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

PUBLISHER_NOTICES = {
    "af": {"af_ZA/README_af_ZA.txt": "LICENCES/README_af_ZA.txt"},
    "nb": {"no/COPYING": "LICENCES/COPYING", "no/README_NO.txt": "LICENCES/README"},
    "nn": {"no/COPYING": "LICENCES/COPYING", "no/README_NO.txt": "LICENCES/README"},
}


def compare(release, snapshots, jambo, *, verify_notices=False, bundled_index=None):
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
        result = {"archivedDictionaryAndAffix": files, "packSha256": identity["sha256"]}
        if verify_notices:
            notices = {}
            for source, member in PUBLISHER_NOTICES[locale].items():
                notice = (snapshots / Path(source).name).read_bytes()
                if notice != data[member]:
                    raise ValueError(f"{locale}: {source} differs from {member}")
                notices[member] = {"url": f"{RAW}/{commit}/{source}", "sha256": digest(notice)}
            result["publisherNotices"] = notices
        results[locale] = result
    if bundled_index is not None:
        bundles = json.loads(bundled_index.read_bytes())["packs"]
        for locale, result in results.items():
            matches = [entry for entry in bundles if entry["locale"] == locale]
            if len(matches) != 1:
                raise ValueError(f"{locale}: expected one entry in the bundled index")
            entry, = matches
            original = catalog[locale]
            result["bundledPublication"] = {
                "primaryUrl": entry["url"],
                "usesOriginalPrimary": entry["url"] == original["url"],
                "usesOriginalBytes": entry["sha256"] == original["sha256"] and entry["size"] == original["size"],
                "declaredLicenseMatchesOriginal": entry["licence"] == original["licence"],
            }
    return results


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("frozen_release", type=Path)
    parser.add_argument("snapshots", type=Path, help="directory with the upstream .dic and .aff exports")
    parser.add_argument("jambo_archive", type=Path)
    parser.add_argument("--verify-notices", action="store_true", help="include publisher README and COPYING snapshots")
    parser.add_argument("--bundled-index", type=Path, help="report current publication identities for the audited locales")
    args = parser.parse_args()
    result = compare(
        args.frozen_release,
        args.snapshots,
        args.jambo_archive,
        verify_notices=args.verify_notices,
        bundled_index=args.bundled_index,
    )
    print(json.dumps(result, indent=2))
