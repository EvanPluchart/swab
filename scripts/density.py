#!/usr/bin/env python3
"""How hard Swab's code is to proofread: comments, one-letter names, breathing room.

    python3 scripts/density.py [file or folder ...]   (default: crates, scripts, packaging/macos)

Counted per file: lines, the share of blank lines, comments (but a `// SAFETY:` line over an unsafe
block, a shebang, and the reason inside `#[expect(..., reason = "...")]`, which is code), one-letter
names (but a loop counter `i`, `j`, `n` and the `a, b` of a sort), and the blocks of more than 15
lines with no blank line between them.
"""
import re
import sys
from pathlib import Path

SOURCES = (".rs", ".sh", ".swift", ".py")
DEFAULT = ("crates", "scripts", "packaging/macos")
ALLOWED = {"i", "j", "n", "a", "b", "_"}
LONG_BLOCK = 15

COMMENT = {
    ".rs": re.compile(r"^\s*//"),
    ".swift": re.compile(r"^\s*//"),
    ".sh": re.compile(r"^\s*#"),
    ".py": re.compile(r"^\s*#"),
}
TRAILING = {
    ".rs": re.compile(r"\S\s+//\s"),
    ".swift": re.compile(r"\S\s+//\s"),
    ".sh": re.compile(r"\S\s+#\s"),
    ".py": re.compile(r"\S\s+#\s"),
}
KEPT = re.compile(r"^\s*(// SAFETY:|#!)")
DOCSTRING = re.compile(r'^\s*(r?"""|\'\'\')')
NAMES = {
    ".rs": [
        re.compile(r"\|\s*&?(?:mut\s+)?([a-z])\s*(?:[:,|])"),
        re.compile(r",\s*&?([a-z])\s*\|"),
        re.compile(r"\blet\s+(?:mut\s+)?([a-z])\b\s*[:=]"),
        re.compile(r"\bfor\s+([a-z])\s+in\b"),
        re.compile(r"\bfn\s+\w+[^)]*?[(,]\s*([a-z])\s*:"),
    ],
    ".py": [re.compile(r"\bfor\s+([a-z])\s+in\b"), re.compile(r"\blambda\s+([a-z])\b"), re.compile(r"^\s*([a-z])\s*=[^=]")],
    ".swift": [re.compile(r"\b(?:let|var)\s+([a-z])\b"), re.compile(r"\bfor\s+([a-z])\s+in\b")],
    ".sh": [re.compile(r"\bfor\s+([a-z])\s+in\b")],
}


def files(args):
    for arg in args or DEFAULT:
        path = Path(arg)
        found = sorted(path.rglob("*")) if path.is_dir() else [path]
        for file in found:
            if file.suffix in SOURCES and "target" not in file.parts:
                yield file


def measure(file):
    lines = file.read_text().splitlines()
    comment, trailing = COMMENT[file.suffix], TRAILING[file.suffix]
    blank = sum(1 for line in lines if not line.strip())
    comments = []
    in_docstring = False
    for number, line in enumerate(lines, 1):
        if file.suffix == ".py" and DOCSTRING.match(line):
            if not (line.count('"""') == 2 or line.count("'''") == 2):
                in_docstring = not in_docstring
            comments.append(number)
            continue
        if in_docstring:
            comments.append(number)
            continue
        if KEPT.match(line):
            continue
        if comment.match(line) or trailing.search(line.split('"')[0]):
            comments.append(number)
    short = []
    for number, line in enumerate(lines, 1):
        for pattern in NAMES[file.suffix]:
            for found in pattern.findall(line):
                if found not in ALLOWED:
                    short.append((number, found))
    blocks, run, start = [], 0, 0
    for number, line in enumerate(lines + [""], 1):
        if line.strip():
            run, start = run + 1, start or number
        else:
            if run > LONG_BLOCK:
                blocks.append((start, run))
            run, start = 0, 0
    return {"lines": len(lines), "blank": blank, "comments": comments, "short": short, "blocks": blocks}


def main():
    detail = "--detail" in sys.argv
    args = [arg for arg in sys.argv[1:] if arg != "--detail"]
    rows = [(file, measure(file)) for file in files(args)]
    print(f"{'file':52} {'lines':>6} {'blank %':>8} {'comments':>9} {'1-letter':>9} {'blocks>15':>10}")
    for file, row in rows:
        share = 100 * row["blank"] / max(row["lines"], 1)
        print(f"{str(file):52} {row['lines']:>6} {share:>8.1f} {len(row['comments']):>9} "
              f"{len(row['short']):>9} {len(row['blocks']):>10}")
        if detail:
            for number, name in row["short"]:
                print(f"    one-letter `{name}` at line {number}")
            for start, length in row["blocks"]:
                print(f"    block of {length} lines from line {start}")
    lines = sum(row["lines"] for _, row in rows)
    blank = sum(row["blank"] for _, row in rows)
    print(f"\nTOTAL {len(rows)} files, {lines} lines, {100 * blank / max(lines, 1):.1f} % blank, "
          f"{sum(len(row['comments']) for _, row in rows)} comments, "
          f"{sum(len(row['short']) for _, row in rows)} one-letter names, "
          f"{sum(len(row['blocks']) for _, row in rows)} blocks over {LONG_BLOCK} lines")


if __name__ == "__main__":
    main()
