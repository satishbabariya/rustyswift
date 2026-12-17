# Standard-library coverage probes

`probes/*.txt` holds small programs (probes), each of which uses one member of the Swift
standard library and prints the result:

    === Array | append(_:)
    var a = [1]
    a.append(2)
    print(a)
    ---
    [1, 2]

The heading names the area (a row group of the table) and the member. The code runs up to `---`,
and the expected output, which is what Swift prints, runs up to the next `===`. Lines starting
with `#` between probes are comments.

- `tests/stdlib/run.sh [filter]` builds `rustyswiftc` and runs every probe in parallel. A probe that
  fails and is not listed in `missing.txt` fails the run. A listed probe that passes is reported
  as `XPASS`. The run also fails when `docs/book/reference/stdlib-coverage.md` does not match
  the results.
- `tests/stdlib/probe.py write` runs the probes, then rewrites `missing.txt` and the book's
  coverage table. Run it after you implement a member or add probes.

Foundation (`String(format:)`, `components(separatedBy:)`, …) is not Swift's standard library and
is deprecated (#427); `tests/run/foundation_strings.swift` covers it, not the probes here.
