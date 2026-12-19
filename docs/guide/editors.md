# Editors

qed has a language server, `qed lsp`, for models (`.tuml`) and patches
(`.tpatch`). It reads only: models still change through patches and the gate.

| Feature | What it does |
| --- | --- |
| Diagnostics | As you type: every syntax error (the parser resumes at the next declaration), then names that do not resolve. On save: the Lean gate's diagnostics, at the line of their element, with the rule and the fix |
| Completion | Exactly what the grammar allows at the cursor, from the parser's own expected sets, with the model's names of the right kind: after `Off`, only `becomes`; after `becomes`, the states. In a patch, the names come from the model it is for (an open one, or the workspace model of that name) |
| Hover | An element's kind, type or range, identifier and description |
| Go to definition | Where an element is declared (for a patch, in its model) |
| Outline | Classes, attributes, rules, state machines, states, enumerations |
| Quick fixes | Insert the only word the grammar allows; replace an unknown name with the nearest one of the right kind (`Lti` → `Lit`); or add the new term to the model: a state to its machine, an attribute to its class |

The gate runs if `qed-check` is found (`$QED_CHECK`, the workspace's
`lean/.lake/build/bin/qed-check`, or `PATH`); without it, the server still
gives everything the parser knows.

## VS Code

`editors/vscode` is a thin extension around `qed lsp`, with syntax colouring
generated from the grammar (`qed language --format textmate`; CI checks
it is current) and two commands: **qed: Show the model as a document**
renders the model with its diagrams next to the editor, and **qed: Review the
change** shows the [review](review.md#the-review-page) of the model since its
last commit, or of the open patch against its model (found in the workspace
by name) without applying it: sentences first, then merged diagrams. CI builds the
installable `.vsix` (artifact `qedra-vscode`); to build it locally:

```sh
cd editors/vscode && npm install && npx @vscode/vsce package
code --install-extension qedra-0.0.1.vsix
```

It is not on the Marketplace yet.

## Other editors

Any editor with a language-server client can run `qed lsp`. Neovim:

```lua
vim.filetype.add({ extension = { tuml = "tuml", tpatch = "tuml" } })
vim.api.nvim_create_autocmd("FileType", {
  pattern = "tuml",
  callback = function()
    vim.lsp.start({ name = "qed", cmd = { "qed", "lsp" }, root_dir = vim.fs.root(0, ".git") })
  end,
})
```

Helix (`languages.toml`):

```toml
[language-server.qed]
command = "qed"
args = ["lsp"]

[[language]]
name = "tuml"
scope = "source.tuml"
file-types = ["tuml", "tpatch"]
language-servers = ["qed"]
```

The TextMate grammar in `editors/vscode/syntaxes/` also serves editors that
read TextMate grammars (Sublime Text, JetBrains IDEs through TextMate
bundles).
