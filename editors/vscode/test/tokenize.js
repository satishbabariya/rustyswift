// Tokenizes sample.tswift with the grammar and checks the scope of selected tokens.
// Run by ../test.sh when the dev dependencies are installed.
"use strict";
const fs = require("fs");
const path = require("path");
const vsctm = require("vscode-textmate");
const oniguruma = require("vscode-oniguruma");

const root = path.join(__dirname, "..");
const wasm = fs.readFileSync(path.join(root, "node_modules/vscode-oniguruma/release/onig.wasm")).buffer;

// [line (1-based), token text, expected innermost scope prefix]
const expected = [
  [1, "nested", "comment.block.tswift"],
  [1, "still a comment", "comment.block.tswift"],
  [2, "import", "storage.type.tswift"],
  [4, "@rust", "storage.type.attribute.tswift"],
  [5, "public", "storage.modifier.tswift"],
  [5, "Point", "entity.name.type.tswift"],
  [6, "0x1F", "constant.numeric.hex.tswift"],
  [7, "mutating", "storage.modifier.tswift"],
  [7, "moved", "entity.name.function.tswift"],
  [7, "return", "keyword.control.tswift"],
  [10, "actor", "storage.type.tswift"],
  [11, "get", "keyword.other.accessor.tswift"],
  [11, "1_000", "constant.numeric.decimal.tswift"],
  [14, "async", "keyword.other.tswift"],
  [14, "throws", "storage.modifier.tswift"],
  [15, "x is ", "string.quoted.double.tswift"],
  [15, "\\(", "punctuation.section.embedded.begin.tswift"],
  [15, "p", "source.tswift"],
  [15, " and ", "string.quoted.double.tswift"],
  [15, "g", "entity.name.function.call.tswift"],
  [16, "no \\(interpolation)", "string.quoted.double.raw.tswift"],
  [17, "'a'", "string.quoted.single.tswift"],
  [19, "lines ", "string.quoted.triple.tswift"],
  [19, "name", "source.tswift"],
  [21, "3.25e2", "constant.numeric.decimal.tswift"],
  [22, "is", "keyword.operator.type.tswift"],
  [22, "as?", "keyword.operator.type.tswift"],
  [22, "copy", "keyword.operator.ownership.tswift"],
  [23, "// done", "comment.line.double-slash.tswift"],
];

async function main() {
  await oniguruma.loadWASM(wasm);
  const registry = new vsctm.Registry({
    onigLib: Promise.resolve({
      createOnigScanner: (p) => new oniguruma.OnigScanner(p),
      createOnigString: (s) => new oniguruma.OnigString(s),
    }),
    loadGrammar: async (scope) => {
      if (scope !== "source.tswift") return null;
      const file = path.join(root, "syntaxes/tswift.tmLanguage.json");
      return vsctm.parseRawGrammar(fs.readFileSync(file, "utf8"), file);
    },
  });
  const grammar = await registry.loadGrammar("source.tswift");
  const lines = fs.readFileSync(path.join(__dirname, "sample.tswift"), "utf8").split("\n");
  const tokens = [];
  let state = vsctm.INITIAL;
  lines.forEach((line, i) => {
    const r = grammar.tokenizeLine(line, state);
    for (const t of r.tokens) {
      tokens.push({ line: i + 1, start: t.startIndex, end: t.endIndex, scopes: t.scopes });
    }
    state = r.ruleStack;
  });
  let failures = 0;
  for (const [line, text, scope] of expected) {
    // The token that covers the first occurrence of the text on that line.
    const at = lines[line - 1].indexOf(text);
    const t = at < 0 ? undefined : tokens.find((t) => t.line === line && t.start <= at && at < t.end);
    const got = t ? t.scopes[t.scopes.length - 1] : "(no such token)";
    if (!got.startsWith(scope)) {
      failures++;
      console.log(`FAIL line ${line} \`${text}\`: expected ${scope}, got ${got}${t ? " [" + t.scopes.join(" ") + "]" : ""}`);
    }
  }
  console.log(`ok: tokenized test/sample.tswift, ${expected.length - failures}/${expected.length} scopes as expected`);
  process.exit(failures ? 1 : 0);
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});
