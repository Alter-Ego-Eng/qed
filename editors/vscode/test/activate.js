// The extension, activated against a stub of the `vscode` API: it must start
// `qed lsp` for qed files and register the document and review commands. (The server
// itself is tested in crates/harness/tests/lsp.rs.)
"use strict";
const assert = require("assert");
const Module = require("module");

const registered = [];
const started = [];
const stubs = {
  vscode: {
    workspace: {
      getConfiguration: () => ({ get: (k) => ({ path: "qed", gate: "/opt/qed-check" })[k] }),
      workspaceFolders: [{ uri: { fsPath: "/work" } }],
    },
    commands: { registerCommand: (name) => (registered.push(name), { dispose() {} }) },
    window: {},
    Uri: { file: (f) => f },
  },
  "vscode-languageclient/node": {
    LanguageClient: class {
      constructor(id, name, server, client) {
        started.push({ id, server, client });
      }
      start() {}
      stop() {}
    },
  },
};
const load = Module._load;
Module._load = function (request, ...rest) {
  return request in stubs ? stubs[request] : load.call(this, request, ...rest);
};

const ext = require("../extension.js");
const context = { subscriptions: [] };
ext.activate(context);

assert.deepStrictEqual(registered, ["qed.showDocument", "qed.reviewChanges"]);
assert.strictEqual(started.length, 1);
const { server, client } = started[0];
assert.strictEqual(server.command, "qed");
assert.deepStrictEqual(server.args, ["lsp"]);
assert.strictEqual(server.options.cwd, "/work");
assert.strictEqual(server.options.env.QED_CHECK, "/opt/qed-check");
assert.deepStrictEqual(client.documentSelector, [{ scheme: "file", language: "tuml" }]);

const pkg = require("../package.json");
assert.deepStrictEqual(pkg.contributes.languages[0].extensions, [".tuml", ".tpatch"]);
console.log("extension: activates, starts qed lsp, registers qed.showDocument and qed.reviewChanges");
