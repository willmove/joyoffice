"""Exercise published and candidate CLIs with independent numerical references and XLSX round trips."""
import argparse
from collections import Counter
from decimal import Decimal, localcontext
from fractions import Fraction
import json
from math import atanh, comb, isclose
from pathlib import Path
from statistics import NormalDist
import sys

from openpyxl import Workbook, load_workbook
from openpyxl.formula import Tokenizer
from openpyxl.utils.datetime import CALENDAR_MAC_1904, CALENDAR_WINDOWS_1900

from formula_workbook import CALENDAR, cells


def cases():
    # All the CDF ties below are exactly representable dyadic rationals.
    for n in range(1, 33):
        total = 0
        for k in range(n):
            total += comb(n, k)
            yield f"_xlfn.BINOM.INV({n},0.5,{total}/{1 << n})", k, 0
    for a in ("0.1", "1E-12", "1E-16", "1E-20", "1E-50", "1E-100"):
        for name in ("_xlfn.CONFIDENCE.NORM", "CONFIDENCE"):
            yield f"{name}({a},2,4)", -NormalDist().inv_cdf(float(a) / 2), 2e-12
    for x in ("1E-20", "1E-12", "0.125", "-1E-12", "-1E-20", "-0.75"):
        yield f"FISHER({x})", atanh(float(x)), 2e-13
    for population, marked, draws in ((20, 8, 4), (61, 30, 40), (120, 78, 61)):
        total = 0
        for k in range(max(0, draws + marked - population), min(marked, draws) + 1):
            count = comb(marked, k) * comb(population - marked, draws - k)
            total += count
            for flag, numerator in (("FALSE", count), ("TRUE", total)):
                expr = f"_xlfn.HYPGEOM.DIST({k},{draws},{marked},{population},{flag})"
                yield expr, float(Fraction(numerator, comb(population, draws))), 2e-12
    for hits in [1_999_999, 2_000_000]:
        yield f"_xlfn.HYPGEOM.DIST({hits},2000000,2000000,4000000,TRUE)", 1, 0
    for days in (30, 182, 183, 270, 360, 365):
        for text in ("0.035", "1E-10", "1E-14"):
            with localcontext() as ctx:
                ctx.prec = 60
                t = Decimal(days) / 365
                discount = Decimal(text)
                price = 100 * (1 - discount * days / 360)
                if days <= 182:
                    eq = 365 * discount / (360 - days * discount)
                else:
                    # Solve the original quadratic with high precision.
                    eq = ((t * t - (2 * t - 1) * (1 - 100 / price)).sqrt() - t) / (t - Decimal("0.5"))
                yield f"TBILLEQ(45000,{45000 + days},{text})", float(eq), 2e-12
                yield f"TBILLPRICE(45000,{45000 + days},{text})", float(price), 2e-14
    for basis, length in [(2, 360), (3, 365)]:
        for red in (1_000_000, 1_000_000_000, 1_000_000_000_000):
            for diff in [-1, 1]:
                pr = red - diff
                for name, denominator in (("DISC", red), ("YIELDDISC", pr), ("INTRATE", pr)):
                    yield f"{name}(45000,45123,{pr},{red},{basis})", float(Fraction(diff * length, denominator * 123)), 2e-14
    for name in ["_xlfn.CONFIDENCE.NORM(0,2,4)", "FISHER(1)", "TBILLEQ(45000,45001,0)",
                 "YIELDDISC(45000,45000,99,100,2)", "_xlfn.HYPGEOM.DIST(9,4,8,20,TRUE)",
                 "_xlfn.BINOM.INV(10,0.5,1)"]:
        yield name, "#NUM!", 0
    for col, step in (("A", 1), ("B", .25 / 86400), ("C", .5 / 86400)):
        yield f"_xlfn.FORECAST.ETS.STAT(D2:D25,{col}2:{col}25,8,0)", step, 2e-6
        yield f"_xlfn.FORECAST.ETS({col}26,D2:D25,{col}2:{col}25,0)", 53, 3e-6
    yield "_xlfn.FORECAST.ETS.STAT(D2:D25,A2:A24,8)", "#N/A", 0
    yield "_xlfn.FORECAST.ETS.STAT(D2:D25,A2:A25,9)", "#NUM!", 0


def prepare(path, matrix, mac):
    wb = Workbook()
    if mac:
        wb.epoch = CALENDAR_MAC_1904
    sheet = wb.active
    sheet.title = "Probe"
    for i in range(25):
        for col, step in enumerate([1, .25 / 86400, .5 / 86400], 1):
            sheet.cell(i + 2, col, f"=45000+{i}*{step:.17g}")
        sheet.cell(i + 2, 4, 5 + 2 * i)
    for i, (expr, _, _) in enumerate(matrix, 2):
        sheet.cell(i, 7, "=" + expr)
    wb.save(path)


def formula_tokens(expr):
    # WPS expands some scientific literals to decimals. Compare the operands
    # exactly, without relaxing function names, operators or cell references.
    return [(item.type, item.subtype, Decimal(item.value) if item.subtype == "NUMBER" else item.value)
            for item in Tokenizer("=" + expr.removeprefix("_xlfn.")).items]


def compare(path, matrix, system):
    book = load_workbook(path, read_only=True)
    try:
        epoch = CALENDAR_MAC_1904 if system == "1904" else CALENDAR_WINDOWS_1900
        if book.epoch != epoch:
            raise ValueError(f"{path.name} lost its {system} calendar")
    finally:
        book.close()
    rows = cells(path)
    if len(rows) != len(matrix):
        raise ValueError(f"expected {len(matrix)} formula cells, got {len(rows)}")
    mismatches = {}
    for i, ((saved, kind, actual), (formula, expected, tol)) in enumerate(zip(rows, matrix), 2):
        if saved != formula.removeprefix("_xlfn.") and formula_tokens(saved) != formula_tokens(formula):
            raise ValueError(f"G{i} formula changed from {formula} to {saved}")
        if isinstance(expected, str):
            ok = kind == "e" and expected == actual
        else:
            ok = kind == "n" and isclose(float(actual), expected, rel_tol=tol, abs_tol=0)
        if not ok:
            mismatches[f"G{i}"] = [formula, expected, actual]
    return mismatches


def summarize(errors):
    return dict(Counter(row[0].removeprefix("_xlfn.").split("(")[0] for row in errors.values()))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("baseline", "candidate", "directory"):
        parser.add_argument(arg, type=Path)
    parser.add_argument("--external", type=Path, help="Directory containing independently recalculated "
                        "recalc-1900.xlsx and recalc-1904.xlsx copies of the generated fixtures")
    args = parser.parse_args()
    args.directory.mkdir(parents=True, exist_ok=False)
    matrix = list(cases())
    report = {}
    failures = 0
    for system in ("1900", "1904"):
        path = args.directory / f"numeric-{system}.xlsx"
        prepare(path, matrix, system == "1904")
        for label, binary in (("baseline", args.baseline), ("candidate", args.candidate)):
            dest = args.directory / f"{system}-{label}.xlsx"
            CALENDAR["save"](binary, path, dest, "en")
            errors = compare(dest, matrix, system)
            reopened = args.directory / f"{system}-{label}-reopened.xlsx"
            CALENDAR["save"](binary, dest, reopened, "en", edit_cell="L2")
            again = compare(reopened, matrix, system)
            row = dict(tests=len(matrix), binarySha256=CALENDAR["digest"](binary),
                       mismatches=summarize(errors), reopenedMismatches=summarize(again))
            print(system, label, row)
            report[f"{system}-{label}"] = row
            if label == "candidate":
                failures += len(errors) + len(again)
                if errors or again:
                    print(list((errors or again).items())[:5], file=sys.stderr)
        if args.external:
            external = args.external / f"recalc-{system}.xlsx"
            digest = CALENDAR["digest"](external)
            reference = compare(external, matrix, system)
            saved = args.directory / f"{system}-from-external.xlsx"
            CALENDAR["save"](args.candidate, external, saved, "en")
            round_trip = compare(saved, matrix, system)
            if CALENDAR["digest"](external) != digest:
                raise ValueError("external reference was modified")
            report[f"{system}-external"] = dict(
                tests=len(matrix), sourceSha256=digest, mismatches=summarize(reference),
                mismatchTypes=dict(Counter(v if v.startswith("#") else "number"
                                           for _, _, v in reference.values())),
                candidateMismatches=summarize(round_trip),
            )
            failures += len(round_trip)
    (args.directory / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    return bool(failures)


if __name__ == "__main__":
    sys.exit(main())
