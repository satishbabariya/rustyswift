#!/usr/bin/env python3
"""Check the expected outputs against real Swift (see tests/conformance/README.md).

Every conformance program (tests/conformance/NNN_topic.swift, as plain Swift: the ownership
spellings removed by tests/implicit_copies/strip.py) and every standard-library probe
(tests/stdlib/probes) is compiled with swiftc and run. Its stdout is compared with the expected
output that rustyswift is tested against (the program's .out, the probe's text after `---`).

Each program lands in one of three groups:
  match           Swift prints the expected output.
  differs         Swift prints something else (the diff is shown).
  not Swift       swiftc rejects the program. The reason category is a RustySwift-only feature
                  found in the source (`@rust`, a Rust import, `[bytes:]`, `format:`, ...) or,
                  when there is none, swiftc's first error.

tests/conformance/swift-allow.txt lists the known differences, one per line:
  <program> -- <reason>      a conformance program, e.g. `042_json_printer -- ...`
  <Area | member> -- <reason>   a stdlib probe
A listed program that differs or is not Swift is reported as `allowed`. The run fails on a
difference or a rejected program that is neither listed nor explained by a RustySwift-only
feature, and on a listed program that matches (remove its entry).

Usage: swift_verify.py <swiftc> [-v] [filter]
"""
import concurrent.futures
import difflib
import os
import re
import shutil
import subprocess
import sys

sys.dont_write_bytecode = True  # no __pycache__ in tests/

ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
CONF = os.path.join(ROOT, "tests", "conformance")
OUT = os.path.join(ROOT, "target", "swift-verify")
ALLOW = os.path.join(CONF, "swift-allow.txt")

sys.path.insert(0, os.path.join(ROOT, "tests", "stdlib"))
sys.path.insert(0, os.path.join(ROOT, "tests", "implicit_copies"))

# RustySwift-only features, most specific first: (category, pattern over the source)
FEATURES = [
    ("`@rust` attribute", re.compile(r"@rust\b")),
    ("Rust attribute (`@derive`, `@serde`, ...)", re.compile(r"@(derive|serde|tokio|cfg|repr)\b")),
    ("Rust import", re.compile(r"^\s*(@\w+\s+)*import\s+(?!Swift\b|Foundation\b)\w+", re.M)),
    ("Rust path (`std.`, `core.`)", re.compile(r"\b(std|core|alloc)\.[a-z_]")),
    ("`[bytes:]` subscript", re.compile(r"\[bytes:")),
    ("`format:` (Rust formatting)", re.compile(r"\(\s*format:|,\s*format:\s*\"")),
    ("`borrow` expression", re.compile(r"\bborrow\s+[A-Za-z_(]")),
    ("character literal `'x'`", re.compile(r"'(\\.|[^'\\\n])'")),
    ("Rust method (`.len()`, `.clone()`, ...)", re.compile(r"\.(len|clone|unwrap|iter|to_string|as_str)\(\)")),
]


def code_only(src):
    """The source without comments and string literals (roughly), for the feature search."""
    src = re.sub(r'"""[\s\S]*?"""', '""', src)
    src = re.sub(r'"(\\.|[^"\\\n])*"', '""', src)
    return re.sub(r"//[^\n]*", "", src)


def feature(src):
    code = code_only(src)
    for name, rx in FEATURES:
        if rx.search(code) or (name.startswith("`format:") and rx.search(src)):
            return name
    return None


def conformance_programs():
    import strip  # tests/implicit_copies/strip.py, imported without running main()
    progs = []
    for name in sorted(os.listdir(CONF)):
        if not (name.endswith(".swift") and name[0].isdigit()):
            continue
        base = name[:-6]
        src = open(os.path.join(CONF, name), encoding="utf-8").read()
        progs.append({
            "id": base,
            "kind": "conformance",
            "code": strip.strip(src),
            "expected": open(os.path.join(CONF, base + ".out"), encoding="utf-8").read(),
            "trap": re.search(r"^// expect-trap", src, re.M) is not None,
            "slug": "conformance/" + base,
        })
    return progs


def probes():
    import probe  # tests/stdlib/probe.py
    out = []
    for p in probe.parse():
        out.append({
            "id": f"{p['area']} | {p['member']}",
            "kind": "probe",
            "code": p["code"],
            "expected": p["expected"],
            "trap": False,
            "slug": "stdlib/" + probe.slug(p),
        })
    return out


def run(swiftc, p):
    d = os.path.join(OUT, p["slug"])
    os.makedirs(d, exist_ok=True)
    src, exe = os.path.join(d, "main.swift"), os.path.join(d, "main")
    open(src, "w", encoding="utf-8").write(p["code"])
    if os.path.exists(exe):
        os.remove(exe)
    cmd = [swiftc, src, "-o", exe, "-module-name", "main", "-lm"]
    if re.search(r"^\s*@main\b", p["code"], re.M):
        cmd.insert(1, "-parse-as-library")
    c = subprocess.run(cmd, capture_output=True, text=True, timeout=600)
    if c.returncode != 0:
        first = next((l.strip() for l in c.stderr.splitlines() if "error:" in l), c.stderr.strip()[:200])
        first = re.sub(r"^.*?error: ", "", first)[:160]
        return "not-swift", feature(p["code"]) or f"swiftc: {first}", c.stderr
    env = dict(os.environ, SWIFT_BACKTRACE="enable=no")
    # line-buffered stdout, so a trapping program's output is not lost in the pipe
    runner = ["stdbuf", "-oL", exe] if shutil.which("stdbuf") else [exe]
    try:
        r = subprocess.run(runner, capture_output=True, timeout=30, env=env)
    except subprocess.TimeoutExpired:
        return "differs", "timed out", ""
    got = r.stdout.decode("utf-8", "replace")
    want = p["expected"]
    if p["trap"]:
        if r.returncode == 0:
            return "differs", "did not trap", ""
        if not want.startswith(got):
            return "differs", "output before the trap", diff(want, got)
        return "match", "", ""
    if r.returncode != 0:
        return "differs", f"exit {r.returncode}: {r.stderr.decode('utf-8', 'replace').strip()[:160]}", diff(want, got)
    if got != want:
        return "differs", "output", diff(want, got)
    return "match", "", ""


def diff(want, got):
    lines = difflib.unified_diff(want.splitlines(), got.splitlines(), "expected", "swift", lineterm="", n=1)
    return "\n".join(list(lines)[:60])


def read_allow():
    allow = {}
    if os.path.exists(ALLOW):
        for line in open(ALLOW, encoding="utf-8"):
            if not line.strip() or line.startswith("#"):
                continue
            key, _, reason = line.rstrip("\n").partition(" -- ")
            allow[key.strip()] = reason.strip()
    return allow


def main():
    args = sys.argv[1:]
    swiftc = args.pop(0)
    verbose = bool(args) and args[0] == "-v"
    if verbose:
        args.pop(0)
    flt = args[0] if args else ""
    progs = [p for p in conformance_programs() + probes() if flt in p["id"]]
    with concurrent.futures.ThreadPoolExecutor(max_workers=os.cpu_count() or 2) as ex:
        results = list(ex.map(lambda p: run(swiftc, p), progs))
    allow = read_allow()
    groups = {"match": [], "differs": [], "not-swift": []}
    bad, stale = [], []
    for p, (st, why, detail) in zip(progs, results):
        groups[st].append((p, why, detail))
        listed = p["id"] in allow
        if st == "match" and listed:
            stale.append(p["id"])
        elif st == "differs" and not listed:
            bad.append(p["id"])
        elif st == "not-swift" and not listed and why.startswith("swiftc:"):
            bad.append(p["id"])

    def label(p):
        return p["id"] if p["kind"] == "conformance" else f"probe {p['id']}"

    print(f"== differs from Swift ({len(groups['differs'])})")
    for p, why, detail in groups["differs"]:
        note = f"allowed: {allow[p['id']]}" if p["id"] in allow else "UNEXPECTED"
        print(f"  {label(p)}: {why} [{note}]")
        if p["id"] not in allow or verbose:
            for line in detail.splitlines():
                print("      " + line)
    print(f"== does not compile as Swift ({len(groups['not-swift'])})")
    for p, why, detail in groups["not-swift"]:
        if p["id"] in allow:
            note = f"allowed: {allow[p['id']]}"
        elif why.startswith("swiftc:"):
            note = "UNEXPECTED"
        else:
            note = "RustySwift-only"
        print(f"  {label(p)}: {why} [{note}]")
        if verbose or note == "UNEXPECTED":
            for line in detail.splitlines()[:12]:
                print("      " + line)
    print(f"== matches Swift ({len(groups['match'])})")
    if verbose:
        for p, _, _ in groups["match"]:
            print(f"  {label(p)}")
    for s in stale:
        print(f"STALE {s}: matches Swift now; remove it from swift-allow.txt")
    for kind, title in (("conformance", "conformance programs"), ("probe", "stdlib probes")):
        n = {g: sum(1 for p, _, _ in groups[g] if p["kind"] == kind) for g in groups}
        total = sum(n.values())
        if total:
            print(f"---- {title}: {n['match']}/{total} match Swift, {n['differs']} differ, {n['not-swift']} not Swift")
    if bad:
        print("unexpected: " + ", ".join(bad))
    sys.exit(1 if bad or (stale and not flt) else 0)


if __name__ == "__main__":
    main()
