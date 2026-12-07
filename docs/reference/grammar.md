# Grammar (EBNF)

The normative grammar is [`model/grammar/tuml.ebnf`](../../model/grammar/tuml.ebnf).
It is the contract for LLMs (constrained decoding) and for people.

- The parser (`crates/model/src/tuml/syntax.rs`) has one function per production.
- It is LL with a single bounded scan: a `(` followed, after its matching `)`, by
  `is`, `plus`, `minus` or `times` starts a value; otherwise it groups a condition.
- Context-sensitive checks (unknown names, plural `references`, one initial state)
  produce errors with a line and a column, never a different parse.

Planned: exports in GBNF (llama.cpp), Lark (OpenAI custom tools, LLGuidance) and
JSON-Schema patch forms, including per-request grammars that allow only the
model's existing names. A conformance test will check that the EBNF and the
parser accept the same sentences.
