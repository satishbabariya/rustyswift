#!/usr/bin/env bash
# Runs the steps of .github/workflows/ci.yml on this machine, as GitHub would for a pull request
# from the current branch.
#
# The steps are read from ci.yml itself, so this script and CI cannot drift apart: a new step in
# ci.yml runs here too. Only what cannot run outside GitHub is skipped, and each skip is printed:
#   - `uses:` steps (checkout, cache, artifact upload): the working tree is the checkout;
#   - a step whose `if:` is `failure()` (the upload of findings);
#   - swift-verify's download of Swift, when `SWIFTC` names an installed `swiftc` (as a cache
#     hit would in CI). Without `SWIFTC`, the step downloads Swift into ~/swift like CI does.
# An `if:` or `${{ … }}` expression this script does not know fails the run, so a change to
# ci.yml that it cannot follow is noticed rather than skipped.
#
# Usage: scripts/ci-local.sh [--list] [--keep-going] [--job test|swift-verify] [step-filter]
#   --list         print the steps and what this script does with each, run nothing
#   --keep-going   run the remaining steps after a failure (CI stops at the first)
#   --job NAME     run one job (default: all jobs, in file order)
#   step-filter    run only the steps whose name contains this text
# Each step's output goes to target/ci-local/<job>/<n>.log (or $CI_LOCAL_LOG/…); the summary
# is printed at the end. The exit status is 0 only if every step that ran passed, except in a
# job marked `continue-on-error: true` (swift-verify), as in CI.
# .github/workflows/release.yml (bundles, on pushes to main) is not run; see scripts/package.sh.
set -euo pipefail
cd "$(dirname "$0")/.."
exec python3 -I - "$@" <<'PY'
import os, re, subprocess, sys, time

args = sys.argv[1:]
list_only = "--list" in args
keep_going = "--keep-going" in args
job_only = None
if "--job" in args:
    job_only = args[args.index("--job") + 1]
rest = [a for i, a in enumerate(args) if not a.startswith("--") and not (i > 0 and args[i - 1] == "--job")]
step_filter = rest[0] if rest else None

# A parser for the subset of YAML that ci.yml uses: mappings, lists of mappings, plain and quoted
# scalars, `|` blocks and comments. Anything else is an error rather than a guess.
def parse(path):
    lines = open(path).read().split("\n")
    pos = 0
    def indent(l): return len(l) - len(l.lstrip(" "))
    def blank(l): return not l.strip() or l.strip().startswith("#")
    def scalar(v):
        v = v.strip()
        if v.startswith("#"): return ""
        if v[:1] in "'\"":
            q = v[0]; end = v.index(q, 1); return v[1:end]
        v = re.sub(r"\s+#.*$", "", v)
        if v == "true": return True
        if v == "false": return False
        if v.startswith("[") and v.endswith("]"):
            return [s.strip().strip("'\"") for s in v[1:-1].split(",") if s.strip()]
        return v
    def block(ind):
        nonlocal pos
        out = []
        while pos < len(lines) and (not lines[pos].strip() or indent(lines[pos]) > ind):
            out.append(lines[pos]); pos += 1
        while out and not out[-1].strip(): out.pop()
        cut = min((indent(l) for l in out if l.strip()), default=0)
        return "\n".join(l[cut:] for l in out) + "\n"
    def node(ind):
        nonlocal pos
        while pos < len(lines) and blank(lines[pos]): pos += 1
        if pos >= len(lines): return None
        if lines[pos].lstrip().startswith("- "): return seq(indent(lines[pos]))
        return mapping(indent(lines[pos]))
    def value(rest, ind):
        nonlocal pos
        rest = rest.strip()
        if rest in ("|", "|-"): return block(ind)
        if rest == "" or rest.startswith("#"):
            while pos < len(lines) and blank(lines[pos]): pos += 1
            if pos < len(lines) and indent(lines[pos]) > ind or (pos < len(lines) and lines[pos].lstrip().startswith("- ") and indent(lines[pos]) == ind):
                return node(ind)
            return None
        return scalar(rest)
    def mapping(ind):
        nonlocal pos
        out = {}
        while pos < len(lines):
            l = lines[pos]
            if blank(l): pos += 1; continue
            if indent(l) != ind or l.lstrip().startswith("- "): break
            m = re.match(r"\s*([A-Za-z0-9_-]+):(\s.*|)$", l)
            if not m: sys.exit(f"ci-local: cannot read {path}:{pos+1}: {l}")
            pos += 1
            out[m.group(1)] = value(m.group(2), ind)
        return out
    def seq(ind):
        nonlocal pos
        out = []
        while pos < len(lines):
            l = lines[pos]
            if blank(l): pos += 1; continue
            if indent(l) != ind or not l.lstrip().startswith("- "): break
            # the item is a mapping whose first key sits after "- "
            lines[pos] = " " * (ind + 2) + l.lstrip()[2:]
            out.append(mapping(ind + 2))
        return out
    return node(0)

wf = parse(".github/workflows/ci.yml")
branch = subprocess.run(["git", "rev-parse", "--abbrev-ref", "HEAD"], capture_output=True, text=True).stdout.strip()
logroot = os.environ.get("CI_LOCAL_LOG", "target/ci-local")

class Unknown(Exception): pass

def cond(expr, steps_state):
    """Evaluates the `if:` expressions ci.yml uses, for a pull request from this branch."""
    e = expr.strip()
    if e.startswith("${{") and e.endswith("}}"): e = e[3:-2].strip()
    def atom(a):
        a = a.strip()
        m = re.fullmatch(r"github\.event_name == '([^']*)'", a)
        if m: return m.group(1) == "pull_request"
        m = re.fullmatch(r"contains\(github\.head_ref, '([^']*)'\)", a)
        if m: return m.group(1) in branch
        m = re.fullmatch(r"hashFiles\('([^']*)'\) != ''", a)
        if m: return os.path.exists(m.group(1))
        m = re.fullmatch(r"steps\.swift-cache\.outputs\.cache-hit != 'true'", a)
        if m: return not os.environ.get("SWIFTC")
        if a == "failure()": return None  # not run here: see the header
        raise Unknown(a)
    vals = [atom(a) for a in e.split("&&")]
    if None in vals: return None
    return all(vals)

def expand(text, env):
    def sub(m):
        k = m.group(1).strip()
        if k.startswith("env."): return env.get(k[4:], "")
        if k == "runner.os": return "Linux"
        raise Unknown("${{ " + k + " }}")
    return re.sub(r"\$\{\{(.*?)\}\}", sub, text)

results = []
failed_hard = False
stop = False
for job, spec in wf["jobs"].items():
    if job_only and job != job_only: continue
    soft = spec.get("continue-on-error") is True
    env = dict(os.environ)
    for k, v in (spec.get("env") or {}).items(): env[k] = str(v)
    env.setdefault("RUNNER_TEMP", os.path.abspath(os.path.join(logroot, job, "tmp")))
    os.makedirs(env["RUNNER_TEMP"], exist_ok=True)
    print(f"== job {job}" + (" (continue-on-error)" if soft else ""), flush=True)
    for n, st in enumerate(spec["steps"], 1):
        name = st.get("name") or st.get("uses") or st.get("run", "").split("\n")[0]
        try: name = expand(name, env)
        except Unknown: pass
        if step_filter and step_filter not in name: continue
        if "uses" in st:
            how, why = "skip", "action " + st["uses"]
        else:
            try:
                c = True if "if" not in st else cond(str(st["if"]), None)
                script = expand(st["run"], env)
            except Unknown as u:
                print(f"ci-local: unknown expression in ci.yml, step '{name}': {u}", file=sys.stderr)
                sys.exit(2)
            if c is None: how, why = "skip", "if: " + st["if"]
            elif c is False: how, why = "skip", "condition false: " + st["if"]
            else: how, why = "run", ""
        if list_only or how == "skip" or stop:
            if stop and how == "run": how, why = "skip", "an earlier step failed"
            print(f"  {n:2} {how:4} {name}" + (f"  [{why}]" if why else ""), flush=True)
            if not list_only: results.append((job, name, "skip"))
            continue
        os.makedirs(os.path.join(logroot, job), exist_ok=True)
        log = os.path.join(logroot, job, f"{n:02}.log")
        t = time.time()
        print(f"  {n:2} run  {name} ... ", end="", flush=True)
        with open(log, "w") as f:
            f.write(script + "\n----\n"); f.flush()
            rc = subprocess.run(["bash", "--noprofile", "--norc", "-eo", "pipefail", "-c", script],
                                stdout=f, stderr=subprocess.STDOUT, env=env).returncode
        ok = rc == 0
        print(("ok" if ok else f"FAILED (exit {rc}, {log})") + f"  {time.time()-t:.0f}s", flush=True)
        results.append((job, name, "ok" if ok else "FAIL"))
        if not ok:
            if not soft: failed_hard = True
            if not keep_going:
                if soft: break  # the job fails; the other jobs still run, as in CI
                stop = True

if list_only: sys.exit(0)
print("---- ci-local:", ", ".join(f"{sum(1 for r in results if r[2]==s)} {s}" for s in ("ok", "FAIL", "skip")))
for j, n, s in results:
    if s == "FAIL": print(f"FAIL {j}: {n}")
sys.exit(1 if failed_hard else 0)
PY
