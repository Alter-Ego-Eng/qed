# qed models for VS Code

Editing support for [qed](https://github.com/Alter-Ego-Eng/qedra) models
(`.tuml`) and patches (`.tpatch`). The extension is a thin client of
`qed lsp`, the language server built into `qed`:

- **Diagnostics as you type**: every syntax error at once, then unknown
  names; on save, the Lean gate's diagnostics (rule, message, fix) at the line
  of their element.
- **Completion** of exactly what the grammar allows at the cursor, with the
  model's own names: after `Off`, only `becomes`; after `becomes`, the states
  of that machine. In a patch, the names of the model it is for.
- **Hover** shows an element's kind, type and description; **go to
  definition**; an **outline** of classes, attributes, rules and states.
- **qed: Show the model as a document** renders the model with its diagrams
  next to the editor. Mermaid diagrams need a Markdown preview with Mermaid
  support, such as the *Markdown Preview Mermaid Support* extension.
- **qed: Review the change** shows what changed, as sentences then coloured
  diagrams: a model since its last commit, or the open patch against its
  model, without applying it.

Syntax colouring is generated from qed's grammar
(`qed language --format textmate`), so it knows exactly the language's
words.

## Settings

- `qed.path`: the `qed` command (default: `qed` on `PATH`).
- `qed.gate`: the Lean gate, `qed-check` (default: the workspace's
  `lean/.lake/build/bin/qed-check`, else `qed-check` on `PATH`).

## Building

```sh
cd editors/vscode
npm install
npx @vscode/vsce package   # qedra-0.0.1.vsix, installable with "Install from VSIX"
```
