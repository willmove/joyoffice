"""Cross-read chart projects and reject native models with missing sidecars."""
import argparse
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import subprocess
from zipfile import ZipFile

SOURCE = Path(__file__).resolve().parents[2] / "tests/fixtures/joydeck/m9-powerpoint-edited-chart.pptx"


def unpack(data):
    with ZipFile(BytesIO(data)) as package:
        return {name: package.read(name) for name in package.namelist()}


def pack(parts):
    stream = BytesIO()
    with ZipFile(stream, "w") as package:
        for name, data in parts.items():
            package.writestr(name, data)
    return stream.getvalue()


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def run(cli, *args, refusal=None):
    result = subprocess.run([cli, *args], capture_output=True, encoding="utf-8", timeout=60)
    if refusal:
        if result.returncode != 1 or refusal not in result.stderr:
            raise ValueError((cli.name, args, result.returncode, result.stderr))
        return None
    result.check_returncode()
    return json.loads(result.stdout)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--previous", type=Path, nargs="+", required=True)
    args = parser.parse_args()
    folder = args.directory
    folder.mkdir(parents=True, exist_ok=False)
    original = digest(SOURCE)
    report = dict(sourceSha256=original, candidateSha256=digest(args.candidate), exchanges=[])
    script = folder / "edit.json"
    script.write_text(json.dumps([dict(command="insert-text", x=32, y=56, text="Exchange")]))
    project = folder / "chart.joydeck"
    run(args.candidate, "edit", SOURCE, "--script", script, "--output", project)
    raw = unpack(project.read_bytes())
    parts = unpack(raw["model.deckcraft"])
    charts = {k: v for k, v in parts.items() if k.startswith("chart-parts/")}
    if len(charts) != 5 or raw["source.package"] != SOURCE.read_bytes():
        raise ValueError("chart fixture or embedded source changed")
    report["sidecars"] = {name: sha256(data).hexdigest() for name, data in charts.items()}
    for index, reader in enumerate(args.previous):
        dest = folder / f"roundtrip-{index}.joydeck"
        run(reader, "edit", project, "--script", script, "--output", dest)
        saved = unpack(dest.read_bytes())
        model = unpack(saved["model.deckcraft"])
        if any(model.get(k) != v for k, v in charts.items()) or saved["source.package"] != raw["source.package"]:
            raise ValueError("previous writer lost a chart part or the original document")
        inspected = run(args.candidate, "inspect", dest)
        objects = inspected["slides"][0]["objects"]
        if sum(o.get("text") == "Exchange" for o in objects) != 2 or not any(o["kind"] == "chart" for o in objects):
            raise ValueError("chart or edits missing")
        future = folder / f"future-{index}.joydeck"
        manifest = json.loads(raw["manifest.json"])
        manifest["required_features"].append("future-editing-v99")
        future.write_bytes(pack({**raw, "manifest.json": json.dumps(manifest).encode()}))
        before = digest(future)
        run(reader, "inspect", future, refusal="required capability")
        if digest(future) != before:
            raise ValueError("future file changed on refusal")
        report["exchanges"].append(dict(readerSha256=digest(reader), preservedParts=len(charts),
                                        edits=2, futureCapabilityRefused=True))
    for index, missing in enumerate(charts):
        bad = folder / f"missing-{index}.joydeck"
        dest = folder / f"refused-{index}.joydeck"
        damaged = pack({k: v for k, v in parts.items() if k != missing})
        bad.write_bytes(pack({**raw, "model.deckcraft": damaged}))
        before = digest(bad)
        run(args.candidate, "edit", bad, "--script", script, "--output", dest,
            refusal=f"incomplete native model: {missing}: missing chart part")
        if dest.exists() or digest(bad) != before:
            raise ValueError("unexpected publication or source mutation")
    if digest(SOURCE) != original:
        raise ValueError("source fixture changed")
    report["missingPartRefusals"] = len(charts)
    (folder / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    print(f"{len(args.previous)} readers, {len(charts)} missing chart parts verified")


if __name__ == "__main__":
    main()
