"""Verify the two Norwegian Hunspell affix conversions and their publisher notice."""

import argparse
from hashlib import sha256
import json
from pathlib import Path

ORIGINAL_REVISION = "f2ff99058268502bdcf4cad25c1ca2935ad8aa7d"
PUBLISHER = "https://raw.githubusercontent.com/LibreOffice/dictionaries"
ORIGINAL_DIRECTIVE = b"SET ISO8859-1"
RELEASE_DIRECTIVE = b"SET UTF-8"


def check(original, release):
    copying = (original / "COPYING").read_bytes()
    if copying != (release / "COPYING").read_bytes():
        raise ValueError("COPYING differs from the upstream release notice")

    reports = {}
    for locale in ("nb", "nn"):
        name = f"{locale}_NO.aff"
        before = (original / name).read_bytes()
        lines = before.splitlines(keepends=True)
        directives = [line for line in lines if line.startswith(b"SET ")]
        if len(directives) != 1 or directives[0].rstrip(b"\r\n") != ORIGINAL_DIRECTIVE:
            raise ValueError(f"{name}: expected one ISO8859-1 declaration")
        declaration = directives[0]
        new_declaration = declaration.replace(ORIGINAL_DIRECTIVE, RELEASE_DIRECTIVE)
        rebuilt = b"".join(new_declaration if line == declaration else line for line in lines)
        rebuilt = rebuilt.decode("latin-1").encode("utf-8")
        if rebuilt != (release / name).read_bytes():
            raise ValueError(f"{name}: reconstructed bytes differ from the released file")
        reports[locale] = {
            "source": f"{PUBLISHER}/{ORIGINAL_REVISION}/no/{name}",
            "originalSha256": sha256(before).hexdigest(),
            "rebuiltSha256": sha256(rebuilt).hexdigest(),
            "copyingSha256": sha256(copying).hexdigest(),
        }
    return reports


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("original", type=Path)
    parser.add_argument("release", type=Path)
    args = parser.parse_args()
    print(json.dumps(check(args.original, args.release), indent=2))
