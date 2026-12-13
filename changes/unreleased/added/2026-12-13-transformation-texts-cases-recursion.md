Steps 34b to 34d: the transformation language joins texts and lists
(`"/api/" followed by …`), applies the platform's naming conventions
(`the snake case of`, `the kebab case of`, `the plural of`, shared with the
Rust lowering in `qed_model::naming`), chooses values by conditions
(`(A if C, otherwise B)`), and lets derived attributes use themselves (the
chain of a class's ancestors), stopping a cycle after 64 levels. The
transformation metamodel, the exported grammars and the EBNF have them.
