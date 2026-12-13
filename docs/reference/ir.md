# IR and JSON Schema

The IR is the single data structure shared by the parser, the Lean gate, the
diagram exporter, MDA and the cartridges.

- **Schema:** [`ir.v1.schema.json`](ir.v1.schema.json), JSON Schema draft 2020-12,
  in one file per package of the metamodel (step 32c): the root names the
  type `Model` of [`ir/qed.v1.schema.json`](ir/qed.v1.schema.json), which
  refers by `$ref` to [`ir/expressions.v1.schema.json`](ir/expressions.v1.schema.json),
  [`ir/types.v1.schema.json`](ir/types.v1.schema.json) and
  [`ir/machines.v1.schema.json`](ir/machines.v1.schema.json). Each file
  defines the types its package declares (`DECLARED` in the generated Rust
  module); the ids mirror the paths, so references resolve on disk and by
  id. `qed schema --dir docs/reference` writes them, and CI checks the
  committed copies with `--check`; `qed schema` prints the same schema in
  one file, for tools that do not follow references across files.
- **Source:** generated from [`model/self/qed.tuml`](../../model/self/qed.tuml).

## Canonical JSON

- keys sorted at every level
- absent optional values written as `null`
- two-space indentation and a trailing newline
- abstract classes as externally tagged objects: `{"Binary": {"op": "Ge", "lhs": …, "rhs": …}}`

Rust and Lean decode and re-encode every fixture to identical bytes
(`scripts/check-ir-agreement.sh`).

## Element ids

Qualified names, readable in diffs:

| Element | Id |
| --- | --- |
| Class, enumeration, association | `Order`, `Currency`, `Places` |
| Attribute, rule, enumeration value | `Order.itemCount`, `Order.nonNegativeTotal`, `Currency.EUR` |
| State machine, state | `Order.Lifecycle`, `Order.Lifecycle.Paid` |
| Transition | `Order.Lifecycle[Placed->Paid on pay]` |
| Association end | `Places.customer` |
