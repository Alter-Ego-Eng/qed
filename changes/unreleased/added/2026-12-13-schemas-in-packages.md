- Step 32c: the IR's JSON Schema in one file per package of the metamodel
  (`docs/reference/ir/{qed,expressions,types,machines}.v1.schema.json`),
  joined by `$ref` across files under a root `ir.v1.schema.json` of seven
  lines; `qed schema --dir DIR [--check]` writes or checks every published
  schema. The self cartridge lists the types each package declares
  (`DECLARED`). `qed schema` still prints the IR in one file. The platform
  model, target models and bounded views are one package each.
