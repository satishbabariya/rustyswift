// Starts `tswift lsp` over stdio for .tswift files. The server does the work: diagnostics on open
// and save, the outline, go to definition and hover (see docs/design/lsp.md).
"use strict";
const vscode = require("vscode");
const { LanguageClient } = require("vscode-languageclient/node");

let client;

function activate(context) {
  const command = vscode.workspace.getConfiguration("tswift").get("path") || "tswift";
  const server = { command, args: ["lsp"] };
  client = new LanguageClient(
    "tswift",
    "tswift",
    { run: server, debug: server },
    { documentSelector: [{ scheme: "file", language: "tswift" }] }
  );
  context.subscriptions.push(
    vscode.workspace.onDidChangeConfiguration((e) => {
      if (e.affectsConfiguration("tswift.path")) {
        vscode.window.showInformationMessage("tswift.path changed: reload the window to restart the language server.");
      }
    })
  );
  return client.start();
}

function deactivate() {
  return client ? client.stop() : undefined;
}

module.exports = { activate, deactivate };
