# The deterministic ceiling on SWE-bench Verified and Multi-SWE-bench

First results 2026-12-08, second round 2026-12-09, third round 2026-12-10 (roadmap step 19). The question: what does qed's
structure lift (`qed lift`, no LLM) contribute to an agent fixing issues in
large Python codebases? Raw results: `results/swe-ceiling-r1.json` (first
round, all tasks), `results/swe-ceiling-dev.json` and `results/swe-ceiling-test.json`
(second round). To rerun on `aec` or in CI:
`scripts/swe-ceiling.sh [WORKDIR --split dev|test]`.

## Protocol

- **Tasks:** all 500 tasks of SWE-bench Verified (12 repositories).
- **Code state:** each repository at the task's base commit, with the task's
  test patch applied, as the SWE-bench harness does before running tests.
- **Gold patch:** used only to know which files and lines a correct fix
  changes. qed never sees it when ranking.
- **Rules:** the first version of the lifter (`qed-lift` 0.0.1), not tuned on
  these tasks. Tasks are split by a hash of their id into a development fifth
  (96 tasks) and a held-out rest (404). Any later tuning will use the
  development split only. Both splits are reported here because nothing has
  been tuned yet.
- **Token count:** approximate (bytes / 4).

## First round: results (held-out split, 404 tasks)

| Measure | Result |
| --- | --- |
| A gold file ranked first (BM25 over the concept graph against the issue text) | 43% |
| … within the top 5 | 71% |
| … within the top 10 | 83% |
| All gold files within the top 10 | 75% |
| Tests that must flip (FAIL_TO_PASS) reached by the impact of the gold patch, unlimited depth | 77% |
| Tests that must keep passing (PASS_TO_PASS) reached, unlimited depth | 72% |
| Share of the repository's tests that the impact selects (median), unlimited depth | 6.8% |
| FAIL_TO_PASS reached within 1, 2 and 3 steps | 15%, 24%, 41% |
| Share of tests selected within 1, 2 and 3 steps (median) | 0.04%, 0.3%, 0.9% |
| FAIL_TO_PASS test names mapped to a concept | 91% |
| Context: whole gold files, median tokens | 8,518 |
| Context: outline of the gold files (signatures and docstrings), median tokens | 1,132 |
| Context: the concepts the gold patch changes, in full, median tokens | 589 |
| Lift time per repository (release build, median) | 0.85 s |

The development split gives the same picture: top 1, 5 and 10 at 39%, 68% and
83%; FAIL_TO_PASS recall at 83% for unlimited depth.

## Per repository (all 500 tasks)

| Repository | Tasks | Top 1 | Top 5 | Top 10 | FAIL_TO_PASS reached | Share of tests selected (median) | Lift (ms) |
| --- | --- | --- | --- | --- | --- | --- | --- |
| astropy | 22 | 0.55 | 0.77 | 0.86 | 0.90 | 0.152 | 586 |
| django | 231 | 0.44 | 0.75 | 0.86 | 0.77 | 0.044 | 914 |
| matplotlib | 34 | 0.18 | 0.53 | 0.79 | 0.95 | 0.929 | 356 |
| seaborn | 2 | 1.00 | 1.00 | 1.00 | 1.00 | 0.350 | 83 |
| flask | 1 | 0.00 | 1.00 | 1.00 | 1.00 | 0.349 | 27 |
| requests | 8 | 0.38 | 1.00 | 1.00 | 0.84 | 0.515 | 18 |
| xarray | 22 | 0.32 | 0.64 | 0.86 | 1.00 | 0.765 | 148 |
| pylint | 10 | 0.30 | 0.60 | 0.70 | 0.38 | 0.074 | 162 |
| pytest | 19 | 0.53 | 0.74 | 0.84 | 0.29 | 0.008 | 97 |
| scikit-learn | 32 | 0.59 | 0.78 | 0.94 | 0.97 | 0.011 | 335 |
| sphinx | 44 | 0.27 | 0.59 | 0.80 | 0.51 | 0.006 | 178 |
| sympy | 75 | 0.49 | 0.64 | 0.69 | 0.95 | 0.939 | 1,737 |

## Reading the results

- **Localisation is useful but not finished.** With no LLM, the right file is
  in the first five 71% of the time. An agent given qed's top 10 files would
  start in the right place for five tasks in six.
- **The structure level is much cheaper to read.** The outline of the files a
  fix touches is a seventh of their full text, and the code that actually
  changes is a fourteenth. This is the saving an agent gets when it reads the
  outline first and opens only the concepts it needs.
- **Impact by static dependencies finds most of the tests that matter, at a
  cost.** For scikit-learn and Django, the unlimited impact reaches most
  FAIL_TO_PASS tests while selecting a small part of the suite (1% and 4%).
  For SymPy, matplotlib and xarray, nearly everything depends on the changed
  core, so the selection is most of the suite.
- **Some tests are out of reach of a syntax scan.** This applies to pytest,
  Sphinx and pylint, where FAIL_TO_PASS recall is 29%, 51% and 38%. Their
  tests drive the code through fixtures, test projects on disk, plugins and
  subprocesses, not through calls the scan can see. qed reports what it can
  find and does not guess the rest.
- **Depth is the dial between precision and recall.** Three steps select under
  1% of the tests and reach 41% of FAIL_TO_PASS (held-out). Unlimited depth
  reaches 77% with a median of 6.8%.

## Second round, 2026-12-09

Three ranking rules and one impact rule were added. They were chosen and
checked on the development split only:
- **Ranking:**
  - a file path the issue names, as in a traceback, adds 10;
  - a qualified name the issue names (`QuerySet.bulk_create`,
    `django.db.models.Q`) adds 6 to each file that has a concept whose name
    ends with it;
  - an identifier the file declares counts by its rarity across files,
    ln(1 + files / files declaring it), instead of a flat 2.
- **Impact:** a test that takes a parameter named after a pytest fixture
  depends on that fixture. The fixture is looked up in the test's module,
  then in `conftest.py` files up the tree, then as the only fixture of that
  name anywhere.

The held-out split was then run once:

| Held-out split, 404 tasks | First round | Second round |
| --- | --- | --- |
| A gold file ranked first | 43.3% | 49.0% |
| … within the top 5 | 71.3% | 77.5% |
| … within the top 10 | 82.9% | 85.6% |
| All gold files within the top 10 | 75.5% | 78.2% |
| FAIL_TO_PASS reached, unlimited depth | 77.2% | 77.8% |
| PASS_TO_PASS reached, unlimited depth | 71.8% | 73.8% |
| Share of tests selected (median), unlimited depth | 6.8% | 8.2% |
| FAIL_TO_PASS reached within 3 steps | 40.9% | 41.0% |

On the development split, the same changes moved the top 1, 5 and 10 from 39%,
68% and 83% to 51%, 77% and 84%. The held-out gains are of the same size, so
the rules do not just fit the tuning tasks. The fixture rule helps little:
the suites that are out of reach (pytest, Sphinx, pylint) drive the code
through test projects and subprocesses, not through fixtures.

## Multi-SWE-bench: Rust, C and C++, 2026-12-09

The same protocol on the Rust, C and C++ tasks of Multi-SWE-bench
(ByteDance Seed, 2025): 239 Rust tasks in 10 repositories, 128 C tasks in 3,
129 C++ tasks in 5, none skipped, the same FNV-1a split. A row's
`fix_patch` is the gold patch, its resolved issues the problem statement,
the keys of `f2p_tests` and `p2p_tests` the tests (`qed-bench swe …
--lang rust|c,cpp|cpp`, `scripts/multi-swe-ceiling.sh`; C tasks are lifted
as C and C++, because ponyc's tests are C++). Results:
`results/multi-swe-ceiling-{rust,c,cpp}.json`.

| Held-out split | Rust (186 tasks) | C (99; 90 with code in the gold patch) | C++ (102) | Python, Verified (404) |
| --- | --- | --- | --- | --- |
| A gold file first / top 5 / top 10 | 50% / 82% / 89% | 38% / 68% / 80% | 59% / 96% / 98% | 49% / 78% / 86% |
| All gold files in the top 10 | 51% | 47% | 67% | 78% |
| FAIL_TO_PASS tests mapped to code | 95% | 77% | 14% | 91% |
| … of which the impact reaches | 27% | 100% | 100% (1 test) | 78% |
| Share of tests selected (median) | 12% | 79% | 95% | 8% |
| Program tests: impact reaches `main` (depth 1 / 3 / any) | – | 32% / 62% / 91% of 34 | 0% / 100% / 100% of 6 | – |
| Gold files / outline / changed concepts (median tokens) | 18,301 / 1,759 / 1,541 | 15,036 / 1,128 / 1,285 | 44,654 / 7,976 / 1,522 | 8,518 / 1,132 / 589 |
| Lift time (median) | 68 ms | 166 ms | 168 ms | 875 ms |

The development fifth: Rust 38% / 64% / 79% (31% of FAIL_TO_PASS
reached), C 33% / 50% / 63%, C++ 67% / 89% / 89%.

*Program tests* are failing tests named by a program run rather than by a
test in the code: jq's `tests/jqtest` (a script), Catch2's `approvaltests`,
zstd's `cli-tests`. Such a test exercises the program through its `main`,
so it is reached when the change reaches a `main`. This is coarse (most
changes in a program reach its `main` at some depth) and is reported per
depth, apart from the tests the lift maps to code.

| Repository | Tasks | A gold file in the top 5 | FAIL_TO_PASS reached | Tests selected (median) | Program tests reached (depth 1 / 3 / any) | Lift (ms) |
| --- | --- | --- | --- | --- | --- | --- |
| BurntSushi/ripgrep | 14 | 10 / 14 | 7 / 13 | 18% | – | 53 |
| clap-rs/clap | 132 | 102 / 132 | 98 / 396 | 25% | – | 68 |
| nushell/nushell | 14 | 6 / 14 | 0 / 20 | 0% | – | 473 |
| rayon-rs/rayon | 2 | 2 / 2 | – | – | – | 68 |
| serde-rs/serde | 2 | 1 / 2 | – | – | – | 62 |
| sharkdp/bat | 10 | 6 / 10 | 5 / 17 | 1% | – | 21 |
| sharkdp/fd | 14 | 12 / 14 | 16 / 16 | 73% | – | 6 |
| tokio-rs/bytes | 5 | 5 / 5 | 1 / 2 | 82% | – | 12 |
| tokio-rs/tokio | 25 | 22 / 25 | – | – | – | 192 |
| tokio-rs/tracing | 21 | 20 / 21 | 2 / 3 | 6% | – | 71 |
| facebook/zstd | 29 | 28 / 29 | – | – | 8 / 13 / 15 of 15 | 160 |
| jqlang/jq | 17 | 10 / 14 | – | – | 4 / 8 / 14 of 17 | 52 |
| ponylang/ponyc | 82 | 35 / 71 | 133 / 136 | 82% | 0 / 4 / 11 of 20 | 168 |
| catchorg/Catch2 | 12 | 8 / 12 | – | – | 0 / 8 / 8 of 8 | 166 |
| fmtlib/fmt | 41 | 40 / 41 | – | – | – | 100 |
| nlohmann/json | 55 | 55 / 55 | – | – | – | 178 |
| simdjson/simdjson | 20 | 18 / 20 | – | – | – | 221 |
| yhirose/cpp-httplib | 1 | 1 / 1 | 1 / 1 | 97% | – | 60 |

**Reading.**
- **Localisation carries over.** A token scan of Rust, C or C++ ranks files
  as well as the Python scan, without a compiler, a build or an index. C++
  ranks highest, but its libraries are a few large headers (nlohmann/json's
  gold file is in the top 5 for every task): the outline of the gold files
  is then 8,000 tokens, and finding the concept inside the file matters more
  than finding the file.
- **Impact in Rust is limited by what a scan cannot follow.** Method calls
  through `.` on a value (`app.subcommand(…)`) need types; macros that run
  the binary (nushell's `nu!`) need expansion. Three rules taken from what
  Cargo and Rust mean, not from the tasks, raised the share reached on the
  held-out split from 7% to 27%: tests of a crate without a library run its
  binary, and so depend on `main` (fd: 16 of 16); `Type::new(…)` also
  depends on `Type`; tests written as macro calls (`rgtest!(name, …)`) are
  tests. Moving the build outputs (`build/`, `dist/`, `target/`) to a
  root-only skip also restored clap's `src/build/` module.
- **C and C++ tests reach everything.** ponyc's googletest tests are reached
  (133 of 136) but select 82% of the suite: each test drives the whole
  compiler through shared fixtures. The impact then says little more than
  "run the tests", which is the honest answer for such suites.
- **Most C++ tasks name no test in the code** (fmt, nlohmann/json and
  simdjson list none as failing), so their impact is not measured.
- **Reading C++ headers as C++ cost C two points** (second run, same
  day). A `.h` with `::`, `namespace` or `template <` is now C++ even in a
  C codebase, and namespace macros no longer hide what follows. ponyc
  vendors googletest (`lib/gtest`) and zstd has a C++ contrib (`pzstd`).
  Read correctly, these headers bring more concepts, and they compete with
  the C files in the ranking: ponyc's top 5 went from 37 to 35 of 71, the
  C top 1 from 40% to 38%. The reading is right, so the change stays. Vendored
  code ranking above the codebase's own is a ranking question, to be
  answered for every language, not by special-casing ponyc. C++ rankings
  did not move; FAIL_TO_PASS reached went from 97% to 99%, and fewer tests
  are selected at depth 3 (44% to 31%).
- **SWE-bench Verified did not move** with the new skip rule: the same
  binary gives the second round's numbers to the decimal.

## Multi-SWE-bench: Go, Java, TypeScript and JavaScript, 2026-12-09

The same protocol with the Go, Java and TypeScript lifters (`--lang
go|java|ts|js`, `scripts/multi-swe-ceiling.sh`): 428 Go tasks in 3
repositories, 128 Java tasks in 9, 224 TypeScript tasks in 3, 356
JavaScript tasks in 6. Test names are mapped as each runner writes them:
Go's `TestX/subtest`, a Java test class or Gradle's `Class > method`,
`file:title`, Vitest's `file > describe > test`, a test file, or a bare
title. Results: `results/multi-swe-ceiling-{go,java,ts,js}.json`.

| Held-out split | Go (346) | Java (105) | TypeScript (185) | JavaScript (294) |
| --- | --- | --- | --- | --- |
| A gold file first / top 5 / top 10 | 29% / 55% / 69% | 46% / 71% / 77% | 23% / 46% / 54% | 13% / 43% / 61% |
| All gold files in the top 10 | 38% | 60% | 27% | 35% |
| FAIL_TO_PASS tests mapped to code | 99% | 64% | 90% | 12% |
| … of which the impact reaches (depth 1 / 3 / any) | 44% / 83% / 89% | 28% / 83% / 96% | 39% / 68% / 73% | 85% / 88% / 88% |
| Share of tests selected (median, any depth) | 1.9% | 80% | 11% | 85% |
| Gold files / outline / changed concepts (median tokens) | 3,698 / 177 / 1,038 | 6,476 / 665 / 1,827 | 4,201 / 107 / 837 | 5,604 / 548 / 1,398 |
| Lift time (median) | 150 ms | 289 ms | 1.8 s | 177 ms |

The development fifth: Go 26% / 57% / 68% (99% reached), Java 48% / 83% /
83% (100%), TypeScript 23% / 49% / 56% (65%), JavaScript 13% / 43% / 56%
(63%).

| Repository | Tasks | A gold file in the top 5 | FAIL_TO_PASS reached / mapped / named | Tests selected (median) | Lift (ms) |
| --- | --- | --- | --- | --- | --- |
| cli/cli | 321 | 172 / 321 | 858 / 955 / 963 | 2% | 141 |
| grpc/grpc-go | 13 | 8 / 13 | 4 / 9 / 9 | 3% | 201 |
| zeromicro/go-zero | 12 | 10 / 12 | 3 / 3 / 3 | 1% | 195 |
| alibaba/fastjson2 | 6 | 6 / 6 | 5 / 5 / 5 | 95% | 1,993 |
| apache/dubbo | 1 | 1 / 1 | 1 / 1 / 1 | 10% | 1,087 |
| elastic/logstash | 32 | 25 / 29 | 24 / 26 / 59 | 7% | 210 |
| fasterxml/jackson-core | 14 | 14 / 14 | 9 / 9 / 9 | 81% | 301 |
| fasterxml/jackson-databind | 36 | 14 / 36 | 30 / 30 / 30 | 95% | 1,512 |
| fasterxml/jackson-dataformat-xml | 2 | 2 / 2 | 2 / 2 / 2 | 89% | 88 |
| google/gson | 5 | 3 / 5 | 2 / 3 / 3 | 78% | 110 |
| googlecontainertools/jib | 4 | 4 / 4 | 0 / 0 / 6 | 6% | 185 |
| mockito/mockito | 5 | 4 / 5 | 0 / 0 / 5 | 1% | 251 |
| darkreader/darkreader | 1 | 1 / 1 | 5 / 5 / 5 | 3% | 46 |
| mui/material-ui | 144 | 60 / 144 | 214 / 278 / 322 | 18% | 2,048 |
| vuejs/core | 40 | 25 / 40 | 80 / 124 / 125 | 10% | 239 |
| Kong/insomnia | 1 | 0 / 1 | 0 / 0 / 1 | 0% | 365 |
| anuraghazra/github-readme-stats | 17 | 16 / 17 | 49 / 57 / 58 | 17% | 7 |
| axios/axios | 3 | 2 / 3 | 4 / 4 / 4 | 31% | 31 |
| expressjs/express | 4 | 2 / 4 | 0 / 3 / 6 | 1% | 39 |
| iamkun/dayjs | 48 | 31 / 46 | 52 / 62 / 62 | 0% | 27 |
| sveltejs/svelte | 221 | 74 / 221 | 15 / 15 / 994 | 85% | 190 |

**Reading.**
- **Go gives the sharpest impact yet:** 89% of the failing tests reached
  while selecting 1.9% of the suite. A Go package is a directory, tests sit
  beside the code, and calls name their package (`cmdutil.Factory`): the
  scan sees nearly what the compiler sees.
- **Java reaches almost everything, but selects most of it** where a test
  base class or a shared mapper is used everywhere (jackson-databind: 95%).
  Gradle task names (`jib-cli:test`, `compileTestJava`) name no test, and
  are counted as not mapped.
- **TypeScript tests are named by their titles**, which the lift keeps
  (`describe('Suspense')` › `test('nested suspense …')`). Where a test is
  reached, the selection is small (11%).
- **svelte's tests are samples**: a runner file walks directories of
  inputs (`tests/validator/samples/<name>/`), and the failing test is a
  directory's name. Nothing in the code names it, so 15 of 994 are mapped;
  this is why JavaScript maps 12%. Mapping data-driven tests to their
  samples is a separate rule, not done.
- **Ranking is weaker where issues speak the user's language**: `gh pr
  create …` in cli/cli, component names and visual descriptions in
  material-ui. The scan ranks what the text names; a user-level command
  needs a link from words to code (command names in `cobra.Command{Use:
  "create"}`, component names in docs).
- **A lift must stay linear.** The first TypeScript run took 160 s per
  material-ui task: committed Babel output (`lib/index.js`, 74,000 lines,
  10,000 `require`s) multiplied by a copy of the file's imports in each of
  its 10,000 variables. Imports now belong to the module (2 s, 140 MB
  instead of 13 GB for the icons package). Java and Go keep imports per
  concept, since a package's files share one module.

## Third round: names as written, and code about the code, 2026-12-10

The TypeScript misses of the development split had two causes. Issues name
a component as written (`[Link]`, `<Rating />`, `[Joy][Radio]`), and that
name is the stem of the gold file (`Link/Link.js`). But a single
capitalised word was not code-like, so it counted only as a lower-case
word. Second, the files that best matched an issue's pasted code were
examples, documentation demos and benchmark apps (`examples/*/src/App.tsx`).
Two rules, for every language:

- **A stem named as written:** a word of the text that starts with a
  capital and is a file's stem (the name without extensions) adds
  3 × ln(1 + files / files with that stem).
- **Code about the code counts half:** a file in a directory named
  `examples`, `docs`, `demo(s)`, `bench`, `benchmark(s)`, `scripts` or
  `sample(s)` has its score halved.

They were tuned on the development fifth of every language at once. A
variant that also matched lower-case stems (`zstd_compress`) gained two
more TypeScript tasks but lost one each in C, Go and Rust, so it was
dropped. A rule must not cost any language anything.

| Development split: top 5 / top 10 | Before | Stems (all) | Stems (capitals) and half weight |
| --- | --- | --- | --- |
| TypeScript (39) | 49% / 56% | 59% / 74% | 54% / 72% |
| Java (23) | 83% / 83% | 91% / 91% | 91% / 91% |
| Python, Verified (96) | 77% / 84% | 78% / 84% | 77% / 84% |
| Rust (53) / C (29) / Go (82) | 66% / 81%, 50% / 67%, 57% / 68% | top 10 −1 task each | unchanged |

The rules were then frozen and the held-out split run once:

| Held-out split: first / top 5 / top 10 / all gold files in the top 10 | Before | After |
| --- | --- | --- |
| TypeScript (185) | 23% / 46% / 54% / 27% | 30% / 63% / 71% / 35% |
| Java (105) | 46% / 71% / 77% / 60% | 51% / 77% / 82% / 65% |
| JavaScript (294) | 13% / 43% / 61% / 35% | 13% / 43% / 62% / 36% |
| Go (346) | 29% / 55% / 69% / 38% | 30% / 55% / 70% / 38% |
| Rust (186) | 50% / 82% / 89% / 51% | 52% / 83% / 90% / 52% |
| C++ (102) | 59% / 96% / 98% / 67% | 68% / 96% / 98% / 69% |
| C (99) | 38% / 68% / 80% / 47% | 40% / 71% / 82% / 49% |
| Python, Verified (404) | 49% / 78% / 86% / 78% | 49% / 78% / 86% / 79% |

No language lost anything at any depth. TypeScript gained 17 points in the
top 5, which closes most of its gap to Java. JavaScript barely moved: its
largest repository (svelte) is a compiler whose issues paste templates,
not component names. C's "before" is the result recorded on 2026-12-09, so
its gain also includes the C++ header changes made since. For every other
language, the recorded results equal the baseline of the development
sweep. Impact and test selection are unchanged, since the rules touch only
the ranking.

## Next

- **Impact:** dependencies named in strings (Django settings, Sphinx
  extensions, entry points), and the selected tests ranked by distance, so
  that an agent runs the nearest ones first.
- **Data-driven tests:** a test named by a sample (svelte's
  `samples/<name>/`) mapped to the runner that reads it.
- **User words to code:** command names (`Use: "create"`) and
  documentation titles as retrieval terms, for issues written by users
  (component names as written: done, third round).
- **C++ precision:** macros that open namespaces, partial
  specialisations and `A::A::f` are read (2026-12-09); templates defined
  through macros remain.
- **Vendored code:** third-party copies inside a repository (`lib/gtest`,
  `extern/`, `third_party/`) rank with the codebase's own files. Examples,
  documentation and benchmarks count half since the third round; vendored
  code is still to do.
- **Rust impact:** method calls resolved by the receiver's declared type
  where a `let x: T` or a parameter names it.
