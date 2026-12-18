#!/usr/bin/env bash
# Multi-file modules, libraries and packages (issue #10).
#
#   programs/<name>/   a directory of .swift files compiled as one module by `rustyswiftc <dir>`;
#                      it must print `expected.out`
#                      (and again with its files listed one by one)
#   fail/<name>/       a module that must not compile (with the rustyswiftc flags in `flags`, if any): every `// error: <text>` (in any of its
#                      files) must be in stderr, no `// not-error: <text>` may be, and every
#                      `// error-at: <file>:<line>` must be the location of a diagnostic
#   packages/<name>/   a package (rustyswift.toml). With `expected.out` it must `rustyswift run` and print
#                      it; with `// error:` lines it must fail to build (as above); a package with
#                      a `tests/` directory must pass `rustyswift test`. A package with a `[rust]`
#                      section needs the Cargo dependencies of tests/interop (crates.io).
#
# Usage: tests/modules/run.sh [filter]
set -u
cd "$(dirname "$0")/../.."
cargo build -q -p rustyswiftc -p rustyswift || exit 1
ROOT=$PWD
RUSTYSWIFTC=$ROOT/target/debug/rustyswiftc
RUSTYSWIFT=$ROOT/target/debug/rustyswift
OUT=$ROOT/tests/modules/out
rm -rf "$OUT"; mkdir -p "$OUT"
export RUSTYSWIFT_CACHE_DIR="$OUT/cache"
filter="${1:-}"
pass=0; fail=0; failed=()

ok()  { pass=$((pass+1)); echo "ok   $1"; }
bad() { fail=$((fail+1)); failed+=("$1"); }

# check_errors <name> <dir> <stderr>: the `// error:`, `// not-error:` and `// error-at:` lines
check_errors() {
  local name=$1 dir=$2 err=$3 good=1 want file line
  while IFS= read -r want; do
    if ! grep -qF -- "$want" "$err"; then echo "FAIL (missing diagnostic) $name: wanted '$want'"; good=0; fi
  done < <(cat "$dir"/*.swift | grep -oP '^// error: \K.*')
  while IFS= read -r want; do
    if grep -qF -- "$want" "$err"; then echo "FAIL (unwanted diagnostic text) $name: '$want'"; good=0; fi
  done < <(cat "$dir"/*.swift | grep -oP '^// not-error: \K.*')
  while IFS= read -r want; do
    file=${want%:*}; line=${want##*:}
    if ! grep -qE -- "--> .*/$file:$line:[0-9]+$" "$err"; then
      echo "FAIL (no diagnostic at $file:$line) $name"; good=0
    fi
  done < <(cat "$dir"/*.swift | grep -oP '^// error-at: \K.*')
  if [[ $good == 1 ]]; then ok "$name (expected error)"; else sed 's/^/    /' "$err" | head -40; bad "$name"; fi
}

for d in tests/modules/programs/*/; do
  name=programs/$(basename "$d")
  [[ -n "$filter" && "$name" != *"$filter"* ]] && continue
  bin="$OUT/$(basename "$d")"
  if ! "$RUSTYSWIFTC" "$d" -o "$bin" 2> "$bin.stderr"; then
    echo "FAIL (compile) $name"; sed 's/^/    /' "$bin.stderr" | head -40; bad "$name"; continue
  fi
  if ! diff -u "$d/expected.out" <("$bin" 2>&1) > "$bin.diff"; then
    echo "FAIL (output) $name"; sed 's/^/    /' "$bin.diff"; bad "$name"; continue
  fi
  if ! "$RUSTYSWIFTC" "$d"/*.swift -o "$bin.files" 2> "$bin.stderr" || ! diff -q "$d/expected.out" <("$bin.files" 2>&1) > /dev/null; then
    echo "FAIL (files listed one by one) $name"; sed 's/^/    /' "$bin.stderr" | head -40; bad "$name"; continue
  fi
  ok "$name"
done

for d in tests/modules/fail/*/; do
  name=fail/$(basename "$d")
  [[ -n "$filter" && "$name" != *"$filter"* ]] && continue
  err="$OUT/fail_$(basename "$d").stderr"
  flags=(); [[ -f "$d/flags" ]] && read -ra flags < "$d/flags"
  if "$RUSTYSWIFTC" "$d" "${flags[@]}" -o "$OUT/fail_$(basename "$d")" 2> "$err"; then
    echo "FAIL (compiled, expected error) $name"; bad "$name"; continue
  fi
  check_errors "$name" "${d%/}" "$err"
done

# Packages build into their own .build directories; start from scratch.
rm -rf tests/modules/packages/*/.build
for d in tests/modules/packages/*/; do
  name=packages/$(basename "$d")
  [[ -n "$filter" && "$name" != *"$filter"* ]] && continue
  log="$OUT/pkg_$(basename "$d")"
  if cat "$d"/src/*.swift | grep -q '^// error: '; then
    if (cd "$d" && "$RUSTYSWIFT" build) > "$log.stdout" 2> "$log.stderr"; then
      echo "FAIL (built, expected error) $name"; bad "$name"; continue
    fi
    check_errors "$name" "${d%/}/src" "$log.stderr"
    continue
  fi
  if [[ -f "$d/expected.out" ]]; then
    if ! (cd "$d" && "$RUSTYSWIFT" run) > "$log.stdout" 2> "$log.stderr"; then
      echo "FAIL (run) $name"; sed 's/^/    /' "$log.stderr" | tail -40; bad "$name"; continue
    fi
    if ! diff -u "$d/expected.out" "$log.stdout" > "$log.diff"; then
      echo "FAIL (output) $name"; sed 's/^/    /' "$log.diff"; bad "$name"; continue
    fi
    ok "$name (run)"
  fi
  if [[ -d "$d/tests" ]]; then
    if ! (cd "$d" && "$RUSTYSWIFT" test) > "$log.test" 2>&1; then
      echo "FAIL (rustyswift test) $name"; sed 's/^/    /' "$log.test" | tail -40; bad "$name"; continue
    fi
    ok "$name (test)"
  fi
done
rm -rf tests/modules/packages/*/.build

# [targets] manifests that must be refused
if [[ -z "$filter" || "targets" == *"$filter"* ]]; then
  T=$OUT/targets; rm -rf "$T"; mkdir -p "$T/A" "$T/B" "$T/src"
  echo 'print(1)' > "$T/src/main.swift"; echo 'public let a = 1' > "$T/A/a.swift"; echo 'public let b = 1' > "$T/B/b.swift"
  target_case() { # <name> <[targets] lines> <expected error text>
    printf '[package]\nname = "T"\n\n[targets]\n%s\n' "$2" > "$T/rustyswift.toml"
    if (cd "$T" && "$RUSTYSWIFT" build) > /dev/null 2> "$T/$1.stderr"; then echo "FAIL (targets) $1: built"; bad "targets/$1"; return; fi
    if ! grep -qF -- "$3" "$T/$1.stderr"; then echo "FAIL (targets) $1: wanted '$3'"; sed 's/^/    /' "$T/$1.stderr"; bad "targets/$1"; return; fi
    ok "targets/$1"
  }
  target_case cycle $'A = { deps = "B" }\nB = { deps = "A" }' "the targets depend on each other in a cycle"
  target_case unknown 'A = { deps = "C" }' "target \`A\` depends on \`C\`, which is not a target of this package"
  target_case overlap 'A = { path = "src/A" }' "overlap"
  target_case overlap-targets $'A = { path = "Shared" }\nB = { path = "Shared/Nested" }' "overlap"
  target_case same-name 'T = { path = "A" }' "is already the name of the package"
  target_case outside 'A = { path = "../Elsewhere" }' "outside the package directory"
  mkdir -p "$OUT/elsewhere"; ln -sfn "$OUT/elsewhere" "$T/Link"
  target_case outside-link 'A = { path = "Link" }' "outside the package directory"
  rm -f "$T/Link"
  target_case bad-key 'A = { deps = "B", kind = "lib" }' "unknown key \`kind\`"
  # a dependency with a target of the same name as one of ours
  mkdir -p "$T/Dep/src" "$T/Dep/A"; echo 'public let d = 1' > "$T/Dep/src/d.swift"; echo 'public let a = 2' > "$T/Dep/A/a.swift"
  printf '[package]\nname = "Dep"\ntype = "lib"\n\n[targets]\nA = {}\n' > "$T/Dep/rustyswift.toml"
  target_case two-named-A $'A = {}\n\n[dependencies]\nDep = { path = "Dep" }' "two modules are named \`A\`"
fi

# git dependencies and rustyswift.lock: a local repository made from packages/Metric
if [[ -z "$filter" || "git" == *"$filter"* ]]; then
  G=$OUT/git; rm -rf "$G"; mkdir -p "$G"
  gitq() { git -c user.name=t -c user.email=t@t -c init.defaultBranch=main -c commit.gpgsign=false -c tag.gpgsign=false "$@" > /dev/null; }
  cp -r tests/modules/packages/Metric "$G/repo"; rm -rf "$G/repo/.build"
  (cd "$G/repo" && gitq init && gitq add . && gitq commit -m v1 && gitq tag v1.0)
  v1=$(git -C "$G/repo" rev-parse HEAD)
  sed -i 's/x \* 100/x * 1000/' "$G/repo/src/units.swift"
  (cd "$G/repo" && gitq commit -am v2 && gitq tag v1.1.0)
  mkdir -p "$G/app/src"
  printf 'import Metric\nprint(Metric.convert(2))\n' > "$G/app/src/main.swift"
  manifest() { printf '[package]\nname = "GitApp"\n\n[dependencies]\nMetric = { git = "../repo", %s }\n' "$1" > "$G/app/rustyswift.toml"; }
  git_case() { # <name> <expected stdout> <command…>
    local name=$1 want=$2; shift 2
    if ! out=$(cd "$G/app" && "$@" 2> "$G/$name.stderr"); then
      echo "FAIL (git) $name"; sed 's/^/    /' "$G/$name.stderr" | tail -20; bad "git/$name"; return
    fi
    if [[ "$out" != "$want" ]]; then echo "FAIL (git) $name: got '$out', wanted '$want'"; bad "git/$name"; return; fi
    ok "git/$name"
  }
  manifest 'tag = "v1.0"'
  git_case tag 200 "$RUSTYSWIFT" run
  if grep -q "rev = \"$v1\"" "$G/app/rustyswift.lock"; then ok "git/lock records the commit"; else echo "FAIL (git) lock: $(cat "$G/app/rustyswift.lock")"; bad git/lock; fi
  manifest 'branch = "main"'
  if (cd "$G/app" && "$RUSTYSWIFT" build --locked) > /dev/null 2>&1; then echo "FAIL (git) --locked accepted a changed manifest"; bad git/locked; else ok "git/--locked refuses a changed manifest"; fi
  git_case branch 2000 "$RUSTYSWIFT" run
  # the branch moves on, the lock does not
  sed -i 's/x \* 1000/x * 7/' "$G/repo/src/units.swift"; (cd "$G/repo" && gitq commit -am v3 && gitq tag v2.0.0 && gitq tag v2.1.0-beta.1)
  git_case locked-branch 2000 "$RUSTYSWIFT" run --locked
  git_case update "" "$RUSTYSWIFT" update
  git_case updated-branch 14 "$RUSTYSWIFT" run
  manifest "rev = \"${v1:0:10}\""
  git_case short-rev 200 "$RUSTYSWIFT" run
  # versions: the newest tag the requirement allows (not a pre-release)
  manifest 'version = "^1.0"'
  git_case version-caret 2000 "$RUSTYSWIFT" run
  manifest 'version = ">=1.0, <3"'
  git_case version-range 14 "$RUSTYSWIFT" run
  # two requirements on one dependency share the newest version both allow: ^1.0 alone picks
  # v1.1.0, with Mid's ~1.0.0 it is v1.0
  mkdir -p "$G/mid/src"
  printf '[package]\nname = "Mid"\ntype = "lib"\n\n[dependencies]\nMetric = { git = "../repo", version = "~1.0.0" }\n' > "$G/mid/rustyswift.toml"
  printf 'import Metric\npublic func mid() -> Int { Metric.convert(1) }\n' > "$G/mid/src/mid.swift"
  printf '[package]\nname = "GitApp"\n\n[dependencies]\nMetric = { git = "../repo", version = "^1.0" }\nMid = { path = "../mid" }\n' > "$G/app/rustyswift.toml"
  printf 'import Metric\nimport Mid\nprint(Metric.convert(2), mid())\n' > "$G/app/src/main.swift"
  git_case version-unified "200 100" "$RUSTYSWIFT" run
  git_case version-unified-locked "200 100" "$RUSTYSWIFT" run --locked
  printf 'import Metric\nprint(Metric.convert(2))\n' > "$G/app/src/main.swift"
  manifest 'version = "^3"'
  if (cd "$G/app" && "$RUSTYSWIFT" build) > /dev/null 2> "$G/nover.stderr" || ! grep -q "no tag that matches" "$G/nover.stderr"; then
    echo "FAIL (git) no matching version: $(cat "$G/nover.stderr")"; bad git/no-version
  else ok "git/no matching version"; fi
fi

echo "---- modules: $pass passed, $fail failed ${failed[*]:-}"
[[ $fail == 0 ]]
