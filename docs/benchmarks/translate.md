# Translation of open-source state-machine code

First round 2026-12-11, second round 2026-12-12 (roadmap step 20e). The question: how much
hand-written code that keeps a state machine can `qed translate` lift into
a model that passes the gate? Raw results: `results/translate-dev.json`
and `results/translate-test.json`. To rerun:
`scripts/translate-bench.py --split dev|test OUT.json --lift-only`.
With conformance, which runs the downloaded code, it runs only on GitHub
Actions: the `translate-bench` workflow (see Sandbox below).

## Protocol

- **Corpus** (`bench/translate/corpus.json`, made by
  `scripts/translate-corpus.py`): GitHub code search with three Python and
  two C queries, first three pages each. A syntactic filter that knows
  nothing of the lifter then keeps a file only if it has the idiom:
  - Python: an `Enum` class and `self.X = ThatEnum.MEMBER`;
  - C: an `enum` and a `switch` on a field reached through a pointer.

  Files over 64 KiB and test files are left out, and each repository gives
  one file. Files are pinned to the commit the search names, with their
  SHA-256. The code itself is never committed: the runner fetches it into
  the git-ignored `downloads/`.
- **Copies:** 238 of the 595 files found were copies of other files, in
  forks and vendored libraries (one Python file 128 times), so the corpus
  keeps one copy per content: 357 files.
- **Splits:** a file goes to the development split when the SHA-256 of
  `repository/path` ends in 0, 1 or 2, and to the held-out split otherwise.
  The lifter was tuned on the development split only. The held-out split
  was measured once, with the rules frozen.
- **Mode:** `--lift-only`. The runner lifts each file and runs the gate. It
  does not run the derived tests, because that would execute the
  downloaded code (import the Python; compile and run the C). That needs a
  disposable sandbox: the `translate-bench` workflow (below).
- **Outcomes:** *refused* (the lifter gives a reason, sorted into
  categories by the runner), *gate* (lifted, then refused by the gate),
  *gated* (lifted and passes the gate, with `--lift-only`). With
  conformance, a gated file is *accepted* (the source, the generated C
  and the generated Rust agree with the model on every test), *differs*
  (one of them does not, or could not run), or *unrunnable* (the source
  imports a module the sandbox does not have, often a sibling module of its
  repository, which the benchmark does not fetch).

## Results

Second round (2026-12-12, rules frozen after tuning on the development
split; `translate-bench` workflow on `df2d061`):

| Split | Files | Accepted | Unrunnable | Lifted, refused by the gate | Refused by the lifter |
| --- | --- | --- | --- | --- | --- |
| Development, C | 32 | 0 | 0 | 0 | 31 (1 not fetched) |
| Development, Python | 60 | 1 | 0 | 0 | 59 |
| Held-out, C | 111 | 0 | 0 | 0 | 111 |
| Held-out, Python | 154 | 3 | 7 | 1 (`R.EffectRange`) | 143 |

On the held-out split, 10 Python files lift and pass the gate (6.5%),
against 1 in the first round. The 3 accepted files agree with their model
in the source, the generated C and the generated Rust on 301 to 312
derived tests each. The 7 unrunnable files import modules the sandbox does
not have, mostly sibling modules of their repository (the benchmark
fetches one file). The lifted models are small views: 1 to 4 states, 1 to
12 transitions, because the events the lifter cannot read yet are set
aside and the states only they reach stay outside the model.

| Held-out file | States | Transitions | Events | Outcome |
| --- | --- | --- | --- | --- |
| datawhalechina/hello-robot | 3 | 4 | 4 | accepted |
| sweetchild222/vanilla-algorithm | 4 | 12 | 3 | accepted |
| rullerzhou-afk/memoria-chat | 1 | 1 | 1 | accepted |
| sombra-studio/pudu-ui | 4 | 12 | 3 | unrunnable |
| Chrislai502/the_amazing_connections | 2 | 2 | 1 | unrunnable |
| fativilla/Mascota | 2 | 2 | 1 | unrunnable |
| ChanglinY/naiwa, MasWag/FalCAuN, cuneytozseker/TinyProgrammer, ksred/soupawhisper | 1 | 1 | 1 to 3 | unrunnable |
| ITSC-Group/autosca-tool | 1 | 1 | 1 | gate: `R.EffectRange` |

First round:

| Split | Files | Passes the gate | Lifted, refused by the gate | Refused by the lifter |
| --- | --- | --- | --- | --- |
| Development, C | 32 | 0 | 0 | 31 (1 not fetched) |
| Development, Python | 60 | 0 | 1 | 59 |
| Held-out, C | 111 | 0 | 0 | 111 |
| Held-out, Python | 154 | 1 (0.6%) | 5 | 148 |

Conformance (2026-12-12, `translate-bench` workflow): the one file that
passes the gate, `hil.py` of datawhalechina/hello-robot, is *accepted*. The
source, the generated C and the generated Rust agree with the model on all
312 derived tests (36,336 steps, every transition fired). The first two
runs did not get there, and neither failure was the file's: the sandbox
lacked numpy, which the file imports (now installed, and a missing module
is sorted as *unrunnable*), then qed's Python driver imported the source
without registering it as a module, which `@dataclass` needs (fixed, with
a test). One development C file could not be fetched on the runner; it was
refused when measured locally.

Before tuning, the lifter refused all 126 development files of the first
corpus (before duplicates were removed).

Reasons for refusal on the held-out split (first round):

| Reason | C | Python |
| --- | --- | --- |
| No object in the idiom (no enumeration-typed field; no event function; no class setting an `Enum` member in `__init__`) | 52 | 32 |
| A call in an event | 3 | 30 |
| Local variable | – | 15 |
| Collections, indexing, attributes of values | – | 12 |
| Parameter forms (defaults, `*args`) | – | 11 |
| Loop, `try` or another statement | – | 9 |
| Reserved word of the model language in a name | 1 | 8 |
| Field set outside `__init__` | – | 6 |
| Syntax not read (e.g. `1e`, `0f`, `0b0101`) | 15 | 5 |
| Other | 38 | 14 |
| Text, `None`, floating point, unnamed state | 2 | 6 |

The six Python files that lifted in the first round:

| Repository | States | Transitions | Events | Attributes | Gate |
| --- | --- | --- | --- | --- | --- |
| datawhalechina/hello-robot | 3 | 4 | 4 | 0 | passes; accepted |
| Chrislai502/the_amazing_connections | 5 | 5 | 1 | 3 | `SM.Reachable` |
| ITSC-Group/autosca-tool | 6 | 6 | 1 | 2 | `SM.Reachable`, `R.EffectRange` |
| MasWag/FalCAuN | 4 | 4 | 3 | 0 | `SM.Reachable` |
| fativilla/Mascota | 4 | 4 | 1 | 5 | `SM.Reachable` |
| rullerzhou-afk/memoria-chat | 6 | 6 | 1 | 0 | `SM.Reachable` |

## Findings

- **The code around the state machine, not the machine itself, was the
  first obstacle.** The first lifter refused every development file. The
  reasons were other classes and structures, decorated classes, `async`
  methods, string literals, pointer fields, `__init__` parameters and
  helper methods. Now they stay outside the model and the report lists
  them.
- **Setting events aside meets the gate.** When an event function cannot
  be read, the model describes the object under its other events. In five
  of the six lifted files, the event that moves the object along is the one
  set aside, so most states are unreachable and the gate refuses the model
  (`SM.Reachable`). The gate turns an incomplete lift into a refusal, not a
  wrong model.
- **The idiom is narrower than the search.** In 49 held-out C files the
  lifter sees no structure with a field of an enumeration type. In a
  sample of five, the state field was an `int`, or the structure was
  declared in a header outside the file's folder, which the runner does
  not fetch. Other files switch on the state of an object passed second,
  or inside a loop. Python state machines often
  dispatch through dictionaries, call helpers or log in every event.
- **Reserved words** of the model language (`to`, `is`, `for`, `on`) turn
  up in 9 held-out names. Renaming in the lift, with the choice recorded,
  would remove this category.

## Sandbox

Conformance imports the downloaded Python and compiles and runs the
downloaded C, code nobody has read. The `translate-bench` workflow
(`.github/workflows/translate-bench.yml`) runs it on a GitHub-hosted runner
that is thrown away after the job. It starts by hand, weekly, and on pushes
to `main` that change the lifter, the simulator, the corpus or the runner;
never on pull requests. The job has no secrets, and its token is read-only
and given only to the step that fetches the corpus. The downloaded code
runs as a separate user without sudo, in a network namespace with no
network, and cannot write the checkout or the caches. Time limits: 10 s for
each program under test and 60 s for each compiler (`qed-sim`, which also
bounds what it reads of their output and stops whatever they start), 10
min for each file, 30 min for the run, 45 min for the job. The results are
an artifact of the run (`translate-bench-results`).

## Next

- Second round (2026-12-12), tuned on the development split: calls whose
  value is not used and that do not reach `self` (logging, `print`) as
  checked assumptions; reserved words left out of names; states no
  transition read reaches left outside the model (the gate refused 6 of
  the 7 lifted files with `SM.Reachable`, because events that reach those
  states were set aside); every set-aside reason in a refusal. On the
  development split, the one gate refusal now passes the gate; most
  refused files have several blockers each (a refusal now lists them).
- Still to grow: calls to methods of `self` (inlined), local variables,
  state fields typed `int` with named constants.
