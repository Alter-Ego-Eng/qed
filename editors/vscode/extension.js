// The qed extension: a thin client of `qed lsp`, which does all the work
// (diagnostics, completion, hover, definition, outline), plus commands that
// show the model as a document (`qed render`: sentences and diagrams) and
// review a change (`qed diff`: sentences first, then merged diagrams) of a
// model since the last commit, or of a patch against its model.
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

// Run qed and show its Markdown output in the preview beside the editor.
function preview(s, args, name) {
  execFile(s.command, args, { cwd: s.cwd, env: s.env, maxBuffer: 64 << 20 }, async (err, stdout, stderr) => {
    if (err && !stdout) {
      vscode.window.showErrorMessage(`qed ${args[0]}: ${stderr || err.message}`);
      return;
    }
    const out = path.join(os.tmpdir(), `${name}.qed.md`);
    // A patch that does not apply: its problems, as qed reports them.
    fs.writeFileSync(out, err ? "```text\n" + stdout + "```\n" : stdout);
    await vscode.commands.executeCommand("markdown.showPreviewToSide", vscode.Uri.file(out));
  });
}

// The model a patch is for: the workspace model whose first line names it.
async function modelOf(patchText) {
  const m = /^Patch for (\S+),/m.exec(patchText);
  if (!m) return undefined;
  for (const uri of await vscode.workspace.findFiles("**/*.tuml", "**/{node_modules,generated,target}/**")) {
    const head = fs.readFileSync(uri.fsPath, "utf8").split("\n", 1)[0];
    if (head.startsWith(`Model ${m[1]},`)) return uri.fsPath;
  }
  return undefined;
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
    }),
    vscode.commands.registerCommand("qed.reviewChanges", async () => {
      const editor = vscode.window.activeTextEditor;
      if (!editor) return;
      await editor.document.save();
      const file = editor.document.uri.fsPath;
      const name = path.basename(file).replace(/\.(tuml|tpatch)$/, "");
      if (file.endsWith(".tpatch")) {
        const model = await modelOf(editor.document.getText());
        if (!model) {
          vscode.window.showErrorMessage("qed: no model in the workspace for this patch");
          return;
        }
        preview(s, ["diff", model, "--patch", file], `${name}.review`);
        return;
      }
      // A model: against its last committed version.
      const dir = path.dirname(file);
      execFile("git", ["show", `HEAD:./${path.basename(file)}`], { cwd: dir, maxBuffer: 64 << 20 }, (err, stdout) => {
        if (err) {
          vscode.window.showErrorMessage("qed: the model has no committed version to compare with");
          return;
        }
        const old = path.join(os.tmpdir(), `${name}.committed.tuml`);
        fs.writeFileSync(old, stdout);
        preview(s, ["diff", old, file], `${name}.review`);
      });
    })
  );
}

function deactivate() {
  return client ? client.stop() : undefined;
}

module.exports = { activate, deactivate };
