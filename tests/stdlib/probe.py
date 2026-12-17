#!/usr/bin/env python3
"""Standard-library coverage probes (see tests/stdlib/README.md).

Each file in tests/stdlib/probes/ holds probes:

    === Array | append(_:)
    var a = [1]
    a.append(2)
    print(a)
    ---
    [1, 2]

A probe passes when it compiles and prints exactly the expected text. The Swift standard
library's output is the expected text. tests/stdlib/missing.txt lists the probes known to fail
(`Area | member`). The check fails on a failure that is not listed, and reports a listed probe
that passes so the entry can be removed.

    probe.py check [filter]   run the probes, compare with missing.txt
    probe.py write            run the probes, rewrite missing.txt and the book's coverage table
"""
import concurrent.futures
import os
import re
import subprocess
import sys

ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
DIR = os.path.join(ROOT, "tests", "stdlib")
OUT = os.path.join(ROOT, "target", "stdlib")
RUSTYSWIFTC = os.environ.get("RUSTYSWIFTC") or os.path.join(ROOT, "target", "debug", "rustyswiftc")
MISSING = os.path.join(DIR, "missing.txt")
BOOK = os.path.join(ROOT, "docs", "book", "reference", "stdlib-coverage.md")

# the order of the areas in the table
AREAS = [
    "Array", "ArraySlice", "ContiguousArray", "Dictionary", "Set", "String", "Substring",
    "Character", "Int", "Fixed-width integers", "Double", "Float", "Bool", "Optional", "Result",
    "Range", "stride", "Sequence", "IteratorProtocol", "AnySequence", "AnyIterator", "Collection", "BidirectionalCollection", "RandomAccessCollection",
    "RangeReplaceableCollection", "MutableCollection", "Synthesized conformances", "Global functions",
]


def parse():
    probes = []
    for name in sorted(os.listdir(os.path.join(DIR, "probes"))):
        if not name.endswith(".txt"):
            continue
        path = os.path.join(DIR, "probes", name)
        lines = open(path, encoding="utf-8").read().split("\n")
        i = 0
        while i < len(lines):
            m = re.match(r"^=== (.+?) \| (.+)$", lines[i])
            if not m:
                if lines[i].strip() and not lines[i].startswith("#"):
                    sys.exit(f"{path}:{i + 1}: expected `=== Area | member`")
                i += 1
                continue
            start = i + 1
            area, member = m.group(1).strip(), m.group(2).strip()
            code, i = [], i + 1
            while i < len(lines) and lines[i] != "---":
                code.append(lines[i])
                i += 1
            if i >= len(lines):
                sys.exit(f"{path}:{start}: missing `---`")
            out, i = [], i + 1
            while i < len(lines) and not lines[i].startswith("=== "):
                out.append(lines[i])
                i += 1
            while out and out[-1] == "":
                out.pop()
            if area not in AREAS:
                sys.exit(f"{path}:{start}: unknown area `{area}`")
            probes.append({"area": area, "member": member, "code": "\n".join(code) + "\n", "expected": "\n".join(out) + "\n", "where": f"{name}:{start}"})
    keys = [(p["area"], p["member"]) for p in probes]
    dups = {k for k in keys if keys.count(k) > 1}
    if dups:
        sys.exit("duplicate probes: " + ", ".join(f"{a} | {m}" for a, m in sorted(dups)))
    for n, p in enumerate(probes):
        p["n"] = n
    return probes


def slug(p):
    # the position keeps two members with the same letters apart (`rounded()`, `rounded(_:)`)
    return f"{p['n']:03d}_" + re.sub(r"[^A-Za-z0-9]+", "_", f"{p['area']}_{p['member']}").strip("_")


def run(p):
    d = os.path.join(OUT, slug(p))
    os.makedirs(d, exist_ok=True)
    src, exe = os.path.join(d, "probe.swift"), os.path.join(d, "probe")
    open(src, "w", encoding="utf-8").write(p["code"])
    if os.path.exists(exe):
        os.remove(exe)
    c = subprocess.run([RUSTYSWIFTC, src, "-o", exe], capture_output=True, text=True, timeout=300)
    if c.returncode != 0:
        first = next((l for l in c.stderr.splitlines() if l.startswith("error")), c.stderr.strip()[:200])
        return "error", first
    try:
        r = subprocess.run([exe], capture_output=True, text=True, timeout=20)
    except subprocess.TimeoutExpired:
        return "wrong", "timed out"
    if r.returncode != 0:
        return "wrong", f"exit {r.returncode}: {r.stderr.strip()[:200]}"
    if r.stdout != p["expected"]:
        return "wrong", f"printed {r.stdout.strip()[:200]!r}"
    return "ok", ""


def run_all(probes):
    with concurrent.futures.ThreadPoolExecutor(max_workers=os.cpu_count() or 2) as ex:
        return list(ex.map(run, probes))


def read_missing():
    out = set()
    if os.path.exists(MISSING):
        for line in open(MISSING, encoding="utf-8"):
            line = line.split("#", 1)[0].strip()
            if line:
                a, m = line.split(" | ", 1)
                out.add((a.strip(), m.strip()))
    return out


def md_cell(s):
    return s.replace("|", "\\|")


def render(probes, results):
    """The text of missing.txt and of the book's table."""
    missing = [(p["area"], p["member"]) for p, (st, _) in zip(probes, results) if st != "ok"]
    miss = "# Standard-library probes that fail (generated by `tests/stdlib/probe.py write`).\n"
    miss += "".join(f"{a} | {m}\n" for a, m in missing)
    total, ok = len(probes), sum(1 for st, _ in results if st == "ok")
    lines = [
        "# Standard library coverage",
        "",
        "<!-- generated by tests/stdlib/probe.py write; do not edit -->",
        "",
        "Each row is a small program (a probe) that uses one member of the Swift standard library",
        "and prints its result. The probe passes when rustyswift compiles it and prints what Swift",
        "prints. The probes are in `tests/stdlib/probes/`, and `tests/stdlib/run.sh` runs them.",
        "Foundation is not covered here; see [Strings and characters](strings.md).",
        "",
        f"**{ok} of {total} probes pass.**",
        "",
        "| area | passing | total |",
        "|---|---:|---:|",
    ]
    for area in AREAS:
        rs = [st for p, (st, _) in zip(probes, results) if p["area"] == area]
        if rs:
            lines.append(f"| {area} | {rs.count('ok')} | {len(rs)} |")
    for area in AREAS:
        rows = [(p, r) for p, r in zip(probes, results) if p["area"] == area]
        if not rows:
            continue
        lines += ["", f"## {area}", "", "| member | status |", "|---|---|"]
        for p, (st, _) in rows:
            mark = {"ok": "yes", "error": "no: does not compile", "wrong": "no: wrong result"}[st]
            lines.append(f"| `{md_cell(p['member'])}` | {mark} |")
    return miss, "\n".join(lines) + "\n", ok, total


def write(probes, results):
    miss, book, ok, total = render(probes, results)
    open(MISSING, "w", encoding="utf-8").write(miss)
    open(BOOK, "w", encoding="utf-8").write(book)
    print(f"wrote {os.path.relpath(MISSING, ROOT)} and {os.path.relpath(BOOK, ROOT)}: {ok}/{total} pass")


def main():
    mode = sys.argv[1] if len(sys.argv) > 1 else "check"
    flt = sys.argv[2] if len(sys.argv) > 2 else ""
    probes = parse()
    if flt:
        probes = [p for p in probes if flt.lower() in f"{p['area']} | {p['member']}".lower()]
    results = run_all(probes)
    if mode == "write":
        if flt:
            sys.exit("write runs every probe; no filter")
        write(probes, results)
        return
    known = read_missing()
    bad = 0
    for p, (st, why) in zip(probes, results):
        key = (p["area"], p["member"])
        name = f"{p['area']} | {p['member']}"
        if st == "ok" and key in known:
            print(f"XPASS {name} (remove it from missing.txt: `probe.py write`)")
        elif st == "ok":
            print(f"ok    {name}")
        elif key in known:
            print(f"gap   {name}: {why}")
        else:
            bad += 1
            print(f"FAIL  {name} ({p['where']}): {why}")
    ok = sum(1 for st, _ in results if st == "ok")
    if not flt and bad == 0:
        _, book, _, _ = render(probes, results)
        if not os.path.exists(BOOK) or open(BOOK, encoding="utf-8").read() != book:
            bad += 1
            print(f"FAIL  {os.path.relpath(BOOK, ROOT)} is out of date: run `tests/stdlib/probe.py write`")
    print(f"---- stdlib probes: {ok}/{len(probes)} pass, {bad} unexpected failures")
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
