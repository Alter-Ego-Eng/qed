# Diagrams and review

People review models, not generated code. qed projects every model into a
documentation page with diagrams, and every change into a review page that
shows exactly what changed, in the words of the language. Both are Markdown
with [Mermaid](https://mermaid.js.org) diagrams, which GitHub, GitLab and
most Markdown viewers render directly.

Projections are read-only and deterministic: the same model always gives the
same page, byte for byte, so committed pages can be checked in CI.

## The documentation page

```sh
qed render shop.tuml > shop.md
```

The page holds:
- the model's description;
- a class diagram: enumerations with their values, classes with their value
  attributes, inheritance, containment and references, and associations with
  their multiplicities;
- a section per enumeration, class and association, with every description
  in full, the attributes and rules;
- a state diagram for each state machine, with the description of each state
  inside it, and the list of transitions.

In the class diagram, an element's description is its tooltip. In the
section text, a description's headings nest under the page's own headings: a
`## Scope` in a class description becomes a `####` heading inside that class's
section.

Examples: [the shop](https://github.com/Alter-Ego-Eng/qed/blob/main/model/review/shop.md),
[a model with descriptions](https://github.com/Alter-Ego-Eng/qed/blob/main/model/review/described.md),
and [qed's own metamodel](https://github.com/Alter-Ego-Eng/qed/blob/main/model/review/qed.md).

## The review page

```sh
qed diff shop.tuml shop-after.tuml > review.md
qed apply shop.tuml refunds.tpatch --review review.md
```

`qed diff` compares two models, `.tuml` or IR JSON, element by element. An
element is a class, an attribute, a rule, a state, a transition, and so on.
Elements are matched by identifier, so moving text around is not a change,
and a renamed element shows as removed and added. `qed apply --review` writes
the review page of the patch it applies, but only when the patch passes the
gate.

The page has:
- a summary, such as "5 elements changed: 4 added, 1 removed";
- for each class, enumeration or association that changed, a `diff` block in
  the language itself, with the unchanged head line as context:

  ```diff
    An Order has:
  +   - refunded amount: decimal
    State machine Lifecycle for an Order:
  +   - state Refunded (final)
  -   - on cancel, Placed becomes Cancelled
  ```

- the class diagram before and after the change: added elements in green,
  changed ones in amber, removed ones in red with a dashed border;
- the state diagram before and after for every state machine the change
  touches. Each state that gains, loses or changes a transition is
  highlighted.

A change of description counts as a change of its element, so a review shows
documentation changes too.

[Example: the refunds patch](https://github.com/Alter-Ego-Eng/qed/blob/main/model/review/shop-refunds.md).

`qed diff OLD NEW --json` prints the same changes for tools: for each change,
whether it is an addition, removal or change, the element kind, its
identifier and owner, and its text and description before and after.

## On pull requests

The `model review` workflow (`.github/workflows/model-review.yml`) runs on
every pull request that changes a file under `model/`. It posts the review of
each changed model as one comment, updated on every push: the change in the
model's own sentences, then the diagrams before and after, which GitHub
renders. Reviewers see what a change means without installing anything. The
same page is in the run's job summary, which is all there is for a pull
request from a fork (its token cannot comment).

Locally, `scripts/review-changes.sh BASE [HEAD]` prints the same page for the
models changed since `BASE` (by default, in the working tree):

```sh
scripts/review-changes.sh origin/main
```

Target models and recorded sessions are left out: they have their own checks.

## Safety

Model text can quote any string, such as a rule comparing a name with
`"<none>; #1"`. Before such text reaches a diagram or a page it is escaped:
- in Mermaid labels and tooltips, as entity codes;
- in Markdown text, with backslashes.

A model therefore cannot change a diagram's structure or inject HTML.
Descriptions are Markdown on purpose and are kept as they are; Markdown
viewers sanitize them.

## Turning pages into SVG or PDF

[mermaid-cli](https://github.com/mermaid-js/mermaid-cli) renders every diagram
of a page:

```sh
npx -y @mermaid-js/mermaid-cli -i shop.md -o shop-rendered.md   # SVG files
```

Pandoc, or any Markdown-to-PDF tool, can then print the result. CI renders
every committed page with mermaid-cli (`scripts/check-diagrams.sh`), so a
diagram that qed generates is never broken.
