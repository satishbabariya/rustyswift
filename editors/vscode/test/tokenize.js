// Tokenizes sample.swift with the grammar and checks the scope of selected tokens.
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
  [1, "nested", "comment.block.rustyswift"],
  [1, "still a comment", "comment.block.rustyswift"],
  [2, "import", "storage.type.rustyswift"],
  [4, "@rust", "storage.type.attribute.rustyswift"],
  [5, "public", "storage.modifier.rustyswift"],
  [5, "Point", "entity.name.type.rustyswift"],
  [6, "0x1F", "constant.numeric.hex.rustyswift"],
  [7, "mutating", "storage.modifier.rustyswift"],
  [7, "moved", "entity.name.function.rustyswift"],
  [7, "return", "keyword.control.rustyswift"],
  [10, "actor", "storage.type.rustyswift"],
  [11, "get", "keyword.other.accessor.rustyswift"],
  [11, "1_000", "constant.numeric.decimal.rustyswift"],
  [14, "async", "keyword.other.rustyswift"],
  [14, "throws", "storage.modifier.rustyswift"],
  [15, "x is ", "string.quoted.double.rustyswift"],
  [15, "\\(", "punctuation.section.embedded.begin.rustyswift"],
  [15, "p", "source.rustyswift"],
  [15, " and ", "string.quoted.double.rustyswift"],
  [15, "g", "entity.name.function.call.rustyswift"],
  [16, "no \\(interpolation)", "string.quoted.double.raw.rustyswift"],
  [17, "'a'", "string.quoted.single.rustyswift"],
  [19, "lines ", "string.quoted.triple.rustyswift"],
  [19, "name", "source.rustyswift"],
  [21, "3.25e2", "constant.numeric.decimal.rustyswift"],
  [22, "is", "keyword.operator.type.rustyswift"],
  [22, "as?", "keyword.operator.type.rustyswift"],
  [22, "copy", "keyword.operator.ownership.rustyswift"],
  [23, "// done", "comment.line.double-slash.rustyswift"],
];

async function main() {
  await oniguruma.loadWASM(wasm);
  const registry = new vsctm.Registry({
    onigLib: Promise.resolve({
      createOnigScanner: (p) => new oniguruma.OnigScanner(p),
      createOnigString: (s) => new oniguruma.OnigString(s),
    }),
    loadGrammar: async (scope) => {
      if (scope !== "source.rustyswift") return null;
      const file = path.join(root, "syntaxes/rustyswift.tmLanguage.json");
      return vsctm.parseRawGrammar(fs.readFileSync(file, "utf8"), file);
    },
  });
  const grammar = await registry.loadGrammar("source.rustyswift");
  const lines = fs.readFileSync(path.join(__dirname, "sample.swift"), "utf8").split("\n");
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
  console.log(`ok: tokenized test/sample.swift, ${expected.length - failures}/${expected.length} scopes as expected`);
  process.exit(failures ? 1 : 0);
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});
