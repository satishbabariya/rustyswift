// Starts `rustyswift lsp` over stdio for .swift files. The server does the work: diagnostics on open
// and save, the outline, go to definition and hover (see docs/design/lsp.md).
"use strict";
const vscode = require("vscode");
const { LanguageClient } = require("vscode-languageclient/node");

let client;

function activate(context) {
  const command = vscode.workspace.getConfiguration("rustyswift").get("path") || "rustyswift";
  const server = { command, args: ["lsp"] };
  client = new LanguageClient(
    "rustyswift",
    "rustyswift",
    { run: server, debug: server },
    { documentSelector: [{ scheme: "file", language: "rustyswift" }] }
  );
  context.subscriptions.push(
    vscode.workspace.onDidChangeConfiguration((e) => {
      if (e.affectsConfiguration("rustyswift.path")) {
        vscode.window.showInformationMessage("rustyswift.path changed: reload the window to restart the language server.");
      }
    })
  );
  return client.start();
}

function deactivate() {
  return client ? client.stop() : undefined;
}

module.exports = { activate, deactivate };
