# Existing code

qed can read an existing codebase into the *structure* level of a model. It
does this deterministically, without an LLM, and without touching the code.
This is the first step of reverse engineering (roadmap step 18). The levels
above structure (contracts, behaviour, executable models) are added concept
by concept where they matter, and libraries stay at the structure level.

## The structure lift

```sh
qed lift DIR > graph.json
```

`qed lift` reads every `.py` file under `DIR` and writes its *concept graph*
as canonical JSON, one concept per line:

- **Concepts:** modules, classes, functions, methods, and module and class
  attributes. Each has a qualified name (`package.module.Class.method`), a file
  and span, a signature and the first paragraph of its docstring.
- **Dependencies:** the concepts each one uses. These are resolved through
  imports (relative imports, aliases, re-exports in `__init__.py`, `import *`),
  base classes, and `self.` and `cls.` members, including inherited ones.
- **Libraries:** a name imported from outside the codebase becomes an
  external concept, such as `<numpy>`. It stays abstract.

The lift is a syntax scan of declarations. It does no type inference and
evaluates nothing. It is fast: the Python standard library (about a thousand
files) takes under a second in a release build. Given the same files, it
gives the same bytes.

## Models, one per module

```sh
qed lift DIR --tuml OUT
```

This writes one structure-level model per module, `OUT/<path>.tuml`, with
test files left out. Each model:
- **is named** after the module's dotted path in capitals
  (`django.db.models.query` becomes `DjangoDbModelsQuery`);
- **uses** the models of the other modules it depends on, and the libraries
  it imports;
- **declares** its public top-level classes and functions as elements
  defined in code, each described by the first paragraph of its docstring.

```tuml
Model JsonDecoder, version 1, uses JsonScanner and the library Re.
> Implementation of JSONDecoder

A JSONDecoder is defined in code.
> Simple JSON <https://json.org> decoder

Operation py scanstring is defined in code.
```

The models are written by qed's own printer, so they are canonical, and they
pass the gate. The Python standard library gives 524 models in under a
second. Private names (a leading `_`) and methods stay in the concept graph
only. Each model is then made precise concept by concept, by patches
([the structure level](language.md#models-of-existing-code-the-structure-level)).

## What it is used for

```sh
qed lift DIR --outline FILE
qed lift DIR --impact FILE:LINE... [--depth N]
qed lift DIR --rank ISSUE.txt [--top N]
```

- `--outline` prints one file at the structure level: signatures and
  docstrings, no bodies. For an agent, this is a fraction of the tokens of
  the file.
- `--impact` gives the concepts a change at those lines reaches: the concepts
  that use the changed ones, directly or through others. It also lists the
  tests among them.
  - A static scan cannot tell which method a call on an object reaches, so a
    reached method also reaches its class, and the users of the class are
    reached in turn.
  - A test that takes a parameter named after a pytest fixture depends on
    that fixture. The fixture is looked up in the test's module, then in
    `conftest.py` files up the tree, then by its name anywhere.
  - `--depth` limits the number of steps.
- `--rank` ranks the source files against a text such as an issue:
  - Okapi BM25 over the words of each file's names, docstrings and path, with
    identifiers split into their parts;
  - bonuses for a file path the text names (a traceback line), for a
    qualified name that ends one of the file's concepts
    (`QuerySet.bulk_create`), and for the identifiers the file declares,
    weighted by how rare they are;
  - test files left out.

Together, these let qed sit between an agent and a large codebase. The agent
gets the files a task is about, their outline, and the impact of a change
with the tests to run, without reading whole files.

## Limits

- **Python only for now.** C, Rust and SystemVerilog follow.
- **Ports are next.** The models do not yet state the contracts at which
  generated and hand-written code meet. Patches cannot yet change a model's
  `uses` clause either: the lift rewrites it.
- **Dynamic Python is out of reach of a syntax scan.** This covers
  `getattr`, monkey-patching and names built at run time. A dependency the
  scan cannot resolve is left out, not guessed.
