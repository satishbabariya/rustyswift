#!/usr/bin/env python3
"""Write each conformance program as plain Swift: without rustyswift's ownership spellings.

`copy x` → `x`, `borrowing T` → `T`, `for x in borrow xs` → `for x in xs`, `borrow x` → `x`, and
`Copyable` is dropped from inheritance lists. `consuming`, `consume` and `~Copyable` stay: they
are explicit in Swift too. Comments and string literals are left alone.

Usage: strip.py <source dir> <out dir>   (writes only the programs that change)
"""
import os, re, sys

RULES = [
    (re.compile(r"\bcopy\s+(?=[A-Za-z_$(\[])"), ""),
    (re.compile(r"\bborrowing\s+(?=[A-Za-z_(\[])"), ""),
    (re.compile(r"\bin\s+borrow\s+"), "in "),
    (re.compile(r"\bborrow\s+(?=[A-Za-z_(\[$])"), ""),
    (re.compile(r",\s*Copyable\b"), ""),
    (re.compile(r"(?<!~)\bCopyable\s*,\s*"), ""),
    (re.compile(r":\s*Copyable\s*\{"), " {"),
]


def code_segments(line):
    """Split a line into (is_code, text) parts: string literals and a trailing comment are not code."""
    parts, i, start, n = [], 0, 0, len(line)
    while i < n:
        if line.startswith("//", i):
            parts.append((True, line[start:i]))
            parts.append((False, line[i:]))
            return parts
        if line[i] == '"':
            parts.append((True, line[start:i]))
            j = i + 1
            while j < n and line[j] != '"':
                j += 2 if line[j] == "\\" else 1
            parts.append((False, line[i:j + 1]))
            i = start = j + 1
            continue
        i += 1
    parts.append((True, line[start:]))
    return parts


def strip(src):
    out, multiline = [], False
    for line in src.split("\n"):
        if line.count('"""') % 2 == 1:
            multiline = not multiline
            out.append(line)
            continue
        if multiline:
            out.append(line)
            continue
        text = ""
        for is_code, part in code_segments(line):
            if is_code:
                for rx, rep in RULES:
                    part = rx.sub(rep, part)
            text += part
        out.append(text)
    return "\n".join(out)


def main():
    src_dir, out_dir = sys.argv[1], sys.argv[2]
    os.makedirs(out_dir, exist_ok=True)
    for name in sorted(os.listdir(src_dir)):
        if not name.endswith(".swift") or not name[0].isdigit():
            continue
        src = open(os.path.join(src_dir, name), encoding="utf-8").read()
        plain = strip(src)
        if plain != src:
            open(os.path.join(out_dir, name), "w", encoding="utf-8").write(plain)


if __name__ == "__main__":
    main()
