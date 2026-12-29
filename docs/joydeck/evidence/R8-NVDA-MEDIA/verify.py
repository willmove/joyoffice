"""Verify the controlled Chinese NVDA chart-grid scenario without copying the reader log."""
import argparse
import json
from pathlib import Path
import re

# Only these known test fields can reach the output. Never print arbitrary spoken text.
EXPECTED = (
    ("notes", ("演讲备注", "编辑框")),
    ("pointer", ("编辑数据 修改系列名、类别和数值。",)),
    ("open", ("图表数据 · 3 系列 / 4 分类", "对话框")),
    ("first", ("系列 1", "编辑框", "系列 1")),
    ("click", ("类别 2，系列 1", "编辑框", "9")),
    ("tab", ("类别 2，系列 2", "编辑框", "4.1")),
    ("shift-tab", ("类别 2，系列 1", "编辑框", "9")),
    ("escape", ("编辑数据", "按钮", "修改系列名、类别和数值。")),
    ("reopen", ("图表数据 · 3 系列 / 4 分类", "对话框")),
    ("first-again", ("系列 1", "编辑框", "系列 1")),
    ("apply", ("应用",)),
    ("return", ("编辑数据", "按钮", "修改系列名、类别和数值。")),
)


def verify(lines):
    steps = []
    for line in lines:
        if not line.startswith("Speaking ["):
            continue
        tokens = re.findall(r"'([^']*)'", line)
        if tokens and tokens[0] in ("cmn", "zh", "zh_CN"):
            tokens.pop(0)
        if "编辑数据 编辑数据" in tokens:
            raise ValueError("Duplicate chart button name")
        name, expected = EXPECTED[len(steps)]
        if tuple(tokens[:len(expected)]) == expected:
            steps.append(dict(action=name, speech=expected))
            if len(steps) == len(EXPECTED):
                return steps
        elif steps and any(t in tokens for t in ("对话框", "编辑框", "按钮")):
            raise ValueError(f"Unexpected focus announcement before {name}")
    raise ValueError(f"Missing announcement for {EXPECTED[len(steps)][0]}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    args = parser.parse_args()
    with args.log.open(encoding="utf-8-sig") as source:
        steps = verify(source)
    print(json.dumps(steps, ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
