#!/usr/bin/env bash
# Doc tests: every ```swift block in docs/book/**/*.md is a complete program that is compiled and run.
#
#   ```swift           must compile and exit with status 0
#   ```swift,fail      must NOT compile
#   ```swift,trap      must compile, then stop with a runtime trap (non-zero exit)
#   ```swift,ignore    skipped (only for planned, not-yet-implemented features; say so in the text)
#
# After the kind, options change how the sample is compiled:
#
#   explicit           with `--no-implicit-copies` (the explicit ownership model)
#   lint               with `-D implicit-copy` (every implicit copy is an error)
#   unneeded           with `-D unneeded-copy` (every unneeded explicit copy is an error)
#   threads            with `--threads 4` (the threaded executor; the output must not depend on
#                      the interleaving)
#   swift6             with `-swift-version 6` (Swift 6's errors, such as region isolation's)
#
# A sample whose first line is `// file: <name>.swift` is a multi-file module: each such line
# starts a new file, and the files are compiled together (`rustyswiftc <dir>`).
#
# The fenced blocks that directly follow a sample (prose in between is fine, another code block
# is not) say what to expect:
#
#   ```output          stdout must equal this block exactly
#   ```error           every non-empty line must appear in the compiler's stderr (swift,fail)
#   ```trap            every non-empty line must appear in the program's stderr (swift,trap)
#
# Usage: tests/docs/run.sh [filter]   (filter: a substring of "chapter.md:line")
set -u
cd "$(dirname "$0")/../.."
if [[ -z "${RUSTYSWIFTC:-}" ]]; then
  cargo build -q -p rustyswiftc || exit 1
  RUSTYSWIFTC=target/debug/rustyswiftc
fi
OUT=tests/docs/out
rm -rf "$OUT"; mkdir -p "$OUT"
filter="${1:-}"

# Split the book into one directory per sample: prog.swift, kind, origin, and expected files.
python3 - "$OUT" docs/book <<'PY' || exit 1
import os, re, sys
out, root = sys.argv[1], sys.argv[2]
fence = re.compile(r'^(\s*)(`{3,})\s*([^`\s]*)\s*$')
n = 0
for dirpath, _, files in sorted(os.walk(root)):
    for name in sorted(files):
        if not name.endswith('.md'):
            continue
        path = os.path.join(dirpath, name)
        lines = open(path, encoding='utf-8').read().split('\n')
        blocks, i = [], 0          # (info, first line number, body)
        while i < len(lines):
            m = fence.match(lines[i])
            if not m:
                i += 1; continue
            ticks, info, start = m.group(2), m.group(3), i + 1
            body, i = [], i + 1
            while i < len(lines) and lines[i].strip() != ticks:
                body.append(lines[i]); i += 1
            if i >= len(lines):
                sys.exit(f'{path}:{start}: unterminated code block')
            blocks.append((info, start, '\n'.join(body) + '\n')); i += 1
        rel = os.path.relpath(path, root)
        for k, (info, line, body) in enumerate(blocks):
            parts = info.split(',')
            if parts[0] != 'swift':
                if parts[0] in ('output', 'error', 'trap') and (k == 0 or blocks[k-1][0].split(',')[0] not in ('swift', 'output', 'error', 'trap')):
                    sys.exit(f'{rel}:{line}: ```{parts[0]} block does not follow a ```swift block')
                continue
            kind = parts[1] if len(parts) > 1 else 'run'
            if kind not in ('run', 'fail', 'trap', 'ignore'):
                sys.exit(f'{rel}:{line}: unknown sample kind `{kind}`')
            options = {'explicit': '--no-implicit-copies', 'lint': '-D implicit-copy', 'unneeded': '-D unneeded-copy', 'threads': '--threads 4', 'swift6': '-swift-version 6'}
            for o in parts[2:]:
                if o not in options:
                    sys.exit(f'{rel}:{line}: unknown sample option `{o}`')
            flags = ' '.join(options[o] for o in parts[2:])
            n += 1
            d = os.path.join(out, f'{n:04d}')
            os.makedirs(d)
            open(os.path.join(d, 'prog.swift'), 'w').write(body)
            if body.startswith('// file: '):
                os.makedirs(os.path.join(d, 'module'))
                cur = None
                for ln in body.split('\n'):
                    m2 = re.match(r'^// file: (\S+\.swift)\s*$', ln)
                    if m2:
                        cur = open(os.path.join(d, 'module', m2.group(1)), 'w')
                    cur.write(ln + '\n')
            open(os.path.join(d, 'kind'), 'w').write(kind)
            open(os.path.join(d, 'flags'), 'w').write(flags)
            open(os.path.join(d, 'origin'), 'w').write(f'{rel}:{line}')
            for info2, _, body2 in blocks[k+1:]:
                tag = info2.split(',')[0]
                if tag not in ('output', 'error', 'trap'):
                    break
                open(os.path.join(d, tag), 'w').write(body2)
PY

pass=0; fail=0; ignored=0; failed=()
for d in "$OUT"/*/; do
  d=${d%/}
  origin=$(cat "$d/origin"); kind=$(cat "$d/kind")
  [[ -n "$filter" && "$origin" != *"$filter"* ]] && continue
  if [[ $kind == ignore ]]; then ignored=$((ignored+1)); continue; fi
  # Name the source after its origin, so diagnostics read `tutorial.md-12.swift:3:5`.
  src="$d/$(echo "$origin" | tr '/:' '_-').swift"
  cp "$d/prog.swift" "$src"
  [[ -d "$d/module" ]] && src="$d/module"
  read -ra flags < "$d/flags"
  bad() { echo "FAIL $origin ($1)"; [[ -n "${2:-}" ]] && sed 's/^/    /' "$2" | head -40; fail=$((fail+1)); failed+=("$origin"); }
  if [[ $kind == fail ]]; then
    if "$RUSTYSWIFTC" "${flags[@]}" "$src" -o "$d/bin" 2> "$d/stderr"; then bad "compiled, expected an error"; continue; fi
    ok=1
    if [[ -f "$d/error" ]]; then
      while IFS= read -r want; do
        [[ -z "${want// }" ]] && continue
        if ! grep -qF -- "$want" "$d/stderr"; then echo "FAIL $origin (missing diagnostic: '$want')"; ok=0; fi
      done < "$d/error"
    fi
    if [[ $ok == 1 ]]; then pass=$((pass+1)); echo "ok   $origin (expected error)"; else sed 's/^/    /' "$d/stderr" | head -40; fail=$((fail+1)); failed+=("$origin"); fi
    continue
  fi
  if ! "$RUSTYSWIFTC" "${flags[@]}" "$src" -o "$d/bin" 2> "$d/stderr"; then bad "compile" "$d/stderr"; continue; fi
  (cd "$d" && timeout 20 ./bin > stdout 2> run_stderr); code=$?
  if [[ $kind == trap ]]; then
    if [[ $code == 0 ]]; then bad "expected a trap, exited 0"; continue; fi
    ok=1
    if [[ -f "$d/trap" ]]; then
      while IFS= read -r want; do
        [[ -z "${want// }" ]] && continue
        if ! grep -qF -- "$want" "$d/run_stderr"; then echo "FAIL $origin (missing trap text: '$want')"; ok=0; fi
      done < "$d/trap"
    fi
    if [[ $ok == 0 ]]; then sed 's/^/    /' "$d/run_stderr" | head -10; fail=$((fail+1)); failed+=("$origin"); continue; fi
  elif [[ $code != 0 ]]; then
    bad "exit $code" "$d/run_stderr"; continue
  fi
  if [[ -f "$d/output" ]] && ! diff -u "$d/output" "$d/stdout" > "$d/diff"; then bad "output" "$d/diff"; continue; fi
  pass=$((pass+1)); echo "ok   $origin"
done
echo "---- doc tests: $pass passed, $fail failed, $ignored ignored ${failed[*]:-}"
[[ $fail == 0 ]]
