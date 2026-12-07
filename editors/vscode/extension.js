// The qed extension: a thin client of `qed lsp`, which does all the work
// (diagnostics, completion, hover, definition, outline), plus a command that
// shows the model as a document (`qed render`: sentences and diagrams).
"use strict";

const vscode = require("vscode");
const { LanguageClient } = require("vscode-languageclient/node");
const { execFile } = require("child_process");
const fs = require("fs");
const os = require("os");
const path = require("path");

let client;

function settings() {
  const c = vscode.workspace.getConfiguration("qed");
  const folder = vscode.workspace.workspaceFolders?.[0]?.uri.fsPath;
  const env = { ...process.env };
  const gate = c.get("gate");
  if (gate) env.QED_CHECK = gate;
  return { command: c.get("path") || "qed", cwd: folder, env };
}

function activate(context) {
  const s = settings();
  client = new LanguageClient(
    "qed",
    "qed",
    { command: s.command, args: ["lsp"], options: { cwd: s.cwd, env: s.env } },
    { documentSelector: [{ scheme: "file", language: "tuml" }] }
  );
  client.start();

  context.subscriptions.push(
    vscode.commands.registerCommand("qed.showDocument", async () => {
      const editor = vscode.window.activeTextEditor;
      if (!editor) return;
      await editor.document.save();
      const file = editor.document.uri.fsPath;
      execFile(s.command, ["render", file], { cwd: s.cwd, env: s.env }, async (err, stdout, stderr) => {
        if (err) {
          vscode.window.showErrorMessage(`qed render: ${stderr || err.message}`);
          return;
        }
        const out = path.join(os.tmpdir(), `${path.basename(file, ".tuml")}.qed.md`);
        fs.writeFileSync(out, stdout);
        await vscode.commands.executeCommand("markdown.showPreviewToSide", vscode.Uri.file(out));
      });
    })
  );
}

function deactivate() {
  return client ? client.stop() : undefined;
}

module.exports = { activate, deactivate };
