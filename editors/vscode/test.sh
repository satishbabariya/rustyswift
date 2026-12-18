#!/usr/bin/env bash
# Checks for the VS Code extension. Never runs npm.
#
#   1. Every JSON file parses.
#   2. package.json points at files that exist, and package-lock.json matches its dependencies.
#   3. The grammar's keywords match the compiler's:
#      - the reserved-* entries list exactly the lexer's keywords (define_keywords! in
#        crates/rustyswift-syntax/src/token.rs);
#      - the contextual-* entries list exactly the words the parser matches by text, except the
#        ones it accepts only after `@`, which the attribute rule covers.
#   4. When `node` and the dev dependencies are installed (`npm install` in editors/vscode), it
#      tokenizes test/sample.swift with vscode-textmate and checks the scopes in
#      test/tokenize.js. Otherwise that step is skipped, and the script says so.
set -u
cd "$(dirname "$0")"
python3 - <<'PY' || exit 1
import glob, json, os, re, sys
fail = []
docs = {}
for path in sorted(glob.glob('*.json') + glob.glob('syntaxes/*.json')):
    try:
        docs[path] = json.load(open(path, encoding='utf-8'))
    except ValueError as e:
        fail.append(f'{path}: not valid JSON: {e}')
if fail:
    sys.exit('\n'.join(fail))

pkg, lock = docs['package.json'], docs['package-lock.json']
for lang in pkg['contributes']['languages']:
    if not os.path.exists(lang['configuration']):
        fail.append(f"package.json: missing {lang['configuration']}")
for gr in pkg['contributes']['grammars']:
    if not os.path.exists(gr['path']):
        fail.append(f"package.json: missing {gr['path']}")
    elif docs[os.path.normpath(gr['path'])]['scopeName'] != gr['scopeName']:
        fail.append(f"{gr['path']}: scopeName is not {gr['scopeName']}")
if not os.path.exists(pkg['main']):
    fail.append(f"package.json: missing {pkg['main']}")
root = lock.get('packages', {}).get('', {})
for key in ('name', 'version', 'dependencies', 'devDependencies'):
    if root.get(key) != pkg.get(key):
        fail.append(f'package-lock.json: {key} differs from package.json (run `npm install --package-lock-only`)')

grammar = docs['syntaxes/rustyswift.tmLanguage.json']['repository']
def listed(prefix):
    out = set()
    for name, rule in grammar.items():
        if name.startswith(prefix):
            for alt in re.findall(r'\\b\(\?:([A-Za-z_|]+)\)', rule['match']):
                out |= set(alt.split('|'))
    return out

src = '../../crates/rustyswift-syntax/src'
token = open(f'{src}/token.rs', encoding='utf-8').read()
table = token[token.index('define_keywords! {'):]
table = table[:table.index('\n}')]
reserved = set(re.findall(r'=> "(\w+)"', table))
parser = ''
for path in glob.glob(f'{src}/**/*.rs', recursive=True):
    parser += open(path, encoding='utf-8').read()
contextual = set(re.findall(r'contextual\w*\(\s*"(\w+)"', parser))
for arr in re.findall(r'const (?:CONTEXTUAL|UNSUPPORTED)_MODIFIERS: &\[&str\] = &\[(.*?)\];', parser, re.S):
    contextual |= set(re.findall(r'"(\w+)"', arr))
ATTRIBUTE_ONLY = {'escaping', 'unknown', 'Sendable', 'autoclosure'}   # `@escaping`, `@unknown default`, `@Sendable`, `@autoclosure`
contextual -= ATTRIBUTE_ONLY

def compare(what, grammar_words, compiler_words, origin):
    for w in sorted(compiler_words - grammar_words):
        fail.append(f'grammar: {what} `{w}` ({origin}) is not highlighted')
    for w in sorted(grammar_words - compiler_words):
        fail.append(f'grammar: `{w}` is listed as a {what}, but {origin} does not have it')
if len(reserved) < 40:
    fail.append(f'could not read the keyword table in token.rs (found {len(reserved)})')
compare('keyword', listed('reserved-'), reserved, 'the lexer')
compare('contextual keyword', listed('contextual-'), contextual, 'the parser')
if fail:
    sys.exit('\n'.join(fail))
print(f'ok: JSON, package files, {len(reserved)} keywords, {len(contextual)} contextual keywords')
PY
if command -v node >/dev/null && [[ -d node_modules/vscode-textmate && -d node_modules/vscode-oniguruma ]]; then
  node test/tokenize.js || exit 1
else
  echo "skip: tokenizing test/sample.swift (needs node and \`npm install\` in editors/vscode)"
fi
