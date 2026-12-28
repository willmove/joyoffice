"""Compare typed Excel result caches, cross-version saves and edits in the native JoySheet window."""

import argparse
from collections import Counter
import json
from pathlib import Path
import runpy
from xml.etree import ElementTree as ET
from zipfile import ZipFile

CALENDAR = runpy.run_path(str(Path(__file__).with_name("check-workday-calendar.py")))


def cells(source):
    rows = []
    with ZipFile(source) as archive:
        sheet = ET.fromstring(archive.read("xl/worksheets/sheet1.xml"))
        for cell in sheet.iterfind(".//{*}c"):
            address = cell.get("r", "")
            if not address.startswith("G") or not address[1:].isdigit():
                continue
            formula = cell.findtext("{*}f")
            if not formula:
                continue
            assert address == f"G{len(rows) + 2}"
            kind = cell.get("t", "n")
            assert kind in {"n", "e", "str", "b"}, (source, address, kind)
            value = cell.findtext("{*}v")
            assert value is not None or kind == "str"
            rows.append((formula.removeprefix("_xlfn."), kind, value or ""))
    assert rows
    return rows


def differences(rows, reference, number_equal):
    assert len(rows) == len(reference) and rows
    failures = []
    for i, ((f, t, v), (expr, kind, expected)) in enumerate(zip(rows, reference), 2):
        assert f == expr, (i, f, expr)
        if t != kind or (v != expected and (kind != "n" or not number_equal(expr, v, expected))):
            failures.append((f"G{i}", expr, expected, v))
    return failures


def exchange(old, new, source, folder, number_equal, previous_writer_reference=None, inspect_writers=None):
    digest, save = CALENDAR["digest"], CALENDAR["save"]
    original = digest(source)
    expected = cells(source)
    by_writer = {}
    for label, writer in (("baseline", old), ("candidate", new)):
        output = folder / f"{source.stem}-{label}.xlsx"
        save(writer, source, output, "en", profile="portable")
        by_writer[label] = cells(output)
    errors = {key: differences(rows, expected, number_equal) for key, rows in by_writer.items()}
    assert not errors["candidate"], errors["candidate"]
    previous = cells(previous_writer_reference) if previous_writer_reference else None
    # A previous writer may change formula entry modes. Compare its reopened
    # results against Excel's own recalculation of that precise set of modes.

    for label, reader in (("baseline", old), ("candidate", new)):
        for writer in by_writer:
            output = folder / f"{source.stem}-{writer}-to-{label}.xlsx"
            save(reader, folder / f"{source.stem}-{writer}.xlsx", output, "en", profile="portable")
            reference = previous if label == "candidate" and writer == "baseline" and previous is not None else by_writer[label]
            found = differences(cells(output), reference, number_equal)
            assert not found, (writer, label, found)
    assert digest(source) == original
    return {
        "sourceSha256": original,
        **({"fileContract": inspect_writers(source, {label: folder / f"{source.stem}-{label}.xlsx" for label in by_writer})}
           if inspect_writers else {}),
        "independentByFunction": dict(Counter(f.split("(")[0] for f, _, _ in expected)),
        "baselineDifferences": errors["baseline"],
        "candidateDifferences": len(errors["candidate"]),
        "bothGenerationsRecalculatedBothWriters": True,
        **({"previousWriterReferenceSha256": digest(previous_writer_reference),
            "sourceResultsChangedByPreviousWriter": len(differences(previous, expected, number_equal))}
           if previous is not None else {}),
    }


def native(program, folder, data, new_input, output_name, number_equal, *, mac_references=None):
    original, edited = [data / (tag + ".xlsx") for tag in ("base", "edit")]
    source_hash = CALENDAR["digest"](original)
    # Specification baselines use the portable kernel. The Excel for Mac
    # probe supplies exports already verified against the native rebuild.
    states = [cells(book) for book in (mac_references or (original, edited))]
    settings = {} if mac_references else {"JOYSHEET_CALC_PROFILE": "portable"}
    changed = {i for i, (a, b) in enumerate(zip(*states)) if a != b}
    assert changed
    indices = range(len(states[0])) if mac_references else sorted(changed | set(range(0, len(states[0]), 29)))

    def launch(tag, path):
        number = CALENDAR["port"]()
        profile = folder / (tag + "-profile")
        return CALENDAR["SheetControl"](number, profile), CALENDAR["app"](
            program, [str(path), "--control", str(number), "--diagnostics"], folder,
            {"JOYSHEET_CONFIG_DIR": str(profile), "LC_ALL": CALENDAR["REGIONS"]["en"], **settings},
            tag + ".log", unset=("GRIDCRAFT_CONTROL_TOKEN", "JOYSHEET_CONTROL_TOKEN"),
        )

    def inspect(call, state):
        call("ui.awaitIdle")
        for i in indices:
            actual = call("engine.execute", command="cell.get", params={"cell": f"G{i + 2}"})
            expr, kind, expected = states[state][i]
            assert actual["type"] == {"n": "number", "e": "error", "str": "text", "b": "boolean"}[kind], (i, actual)
            if kind == "b":
                assert expected in {"0", "1"} and actual["value"] is (expected == "1"), (i, actual, expected)
            elif kind != "n":
                assert actual["text"] == expected, (i, actual, expected)
            else:
                assert number_equal(expr, actual["value"], expected), (i, actual, expected)

    output = folder / output_name
    client, session = launch("edit", original)
    with session as proc:
        client.wait(lambda s: s["perf"]["frame"] > 1, "window opened", proc)
        call = client.call
        inspect(call, 0)
        # The saved workbook may open scrolled to a distant result column.
        call("engine.execute", command="edit.goTo", params={"reference": "A1"})
        call("ui.awaitIdle")
        call("ui.cell.click", cell="A1")
        call("ui.edit.text", text=new_input)
        call("ui.edit.commit")
        inspect(call, 1)
        for command, state in (("edit.undo", 0), ("edit.redo", 1)):
            call("engine.execute", command=command, params={})
            inspect(call, state)
        call("app.save", path=str(output))
    assert not differences(cells(output), states[1], number_equal)
    client, session = launch("reopen", output)
    with session as proc:
        client.wait(lambda s: s["perf"]["frame"] > 1, "new window opened", proc)
        inspect(client.call, 1)
    assert CALENDAR["digest"](original) == source_hash
    return {"changedCells": len(changed), "checkedPerState": len(indices), "states": 5,
            "savedTypedCaches": len(states[1]), "undoRedoAndFreshReopen": True, "originalUnchanged": True}


def run_family(description, data, new_input, output_name, number_equal, *, previous_writer_data=None, inspect_writers=None):
    p = argparse.ArgumentParser(description=description)
    for name in ("baseline", "candidate", "output"):
        p.add_argument(name, type=Path)
    p.add_argument("--desktop", type=Path)
    if previous_writer_data is not None:
        p.add_argument("--both-current", action="store_true",
                       help="Require both writers to preserve the original Excel formula entry modes")
    args = p.parse_args()
    both_current = getattr(args, "both_current", False)
    if both_current:
        from functools import partial
        # The historical Excel oracle describes a writer that changed entry
        # modes. A pair of fixed writers must instead preserve the source.
        previous_writer_data = None
        inspect_writers = partial(inspect_writers, both_current=True)
    old, new, folder = [path.resolve() for path in (args.baseline, args.candidate, args.output)]
    folder.mkdir(parents=True)
    result = {"binaries": [CALENDAR["digest"](p) for p in (old, new)],
              "excel": {book.stem: exchange(old, new, book.resolve(), folder, number_equal,
                                             previous_writer_data / book.name if previous_writer_data else None, inspect_writers)
                        for book in sorted(data.glob("*.xlsx"))}}
    assert set(result["excel"]) == {"base", "edit"}
    if both_current:
        for book in result["excel"].values():
            assert not book["baselineDifferences"], book["baselineDifferences"]
    if args.desktop:
        result["native"] = native(args.desktop.resolve(), folder, data, new_input, output_name, number_equal)
    (folder / "report.json").write_text(json.dumps(result, indent=2) + "\n")
