# The deterministic ceiling on SWE-bench Verified and Multi-SWE-bench

First results 2026-12-08, second round 2026-12-09 (roadmap step 19). The question: what does qed's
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

## Multi-SWE-bench: Rust and C, 2026-12-09

The same protocol on the Rust and C tasks of Multi-SWE-bench (ByteDance
Seed, 2025): 239 Rust tasks in 10 repositories, 128 C tasks in 3, none
skipped, the same FNV-1a split. A row's `fix_patch` is the gold patch, its
resolved issues the problem statement, the keys of `f2p_tests` and
`p2p_tests` the tests (`qed-bench swe … --lang rust|c`,
`scripts/multi-swe-ceiling.sh`). Results:
`results/multi-swe-ceiling-rust.json`, `results/multi-swe-ceiling-c.json`.

| Held-out split | Rust (186 tasks) | C (99 tasks, 89 with C gold files) | Python, Verified (404) |
| --- | --- | --- | --- |
| A gold file first / top 5 / top 10 | 50% / 82% / 89% | 40% / 69% / 81% | 49% / 78% / 86% |
| All gold files in the top 10 | 51% | 47% | 78% |
| FAIL_TO_PASS tests reached (mapped) | 27% | not mapped | 78% |
| Share of tests selected (median) | 12% | – | 8% |
| Gold files / outline / changed concepts (median tokens) | 18,301 / 1,759 / 1,541 | 15,036 / 1,128 / 1,285 | 8,518 / 1,132 / 589 |
| Lift time (median) | 68 ms | 108 ms | 875 ms |

The development fifth: Rust 38% / 64% / 79%, 31% of FAIL_TO_PASS reached;
C 33% / 50% / 63%.

| Repository | Tasks | First gold file in the top 5 | FAIL_TO_PASS reached | Tests selected (median) | Lift (ms) |
| --- | --- | --- | --- | --- | --- |
| BurntSushi/ripgrep | 14 | 7 / 14 | 7 / 13 | 17% | 53 |
| clap-rs/clap | 132 | 65 / 132 | 98 / 396 | 29% | 68 |
| nushell/nushell | 14 | 1 / 14 | 0 / 20 | 0% | 473 |
| rayon-rs/rayon | 2 | 2 / 2 | – | – | 68 |
| serde-rs/serde | 2 | 0 / 2 | – | – | 62 |
| sharkdp/bat | 10 | 4 / 10 | 5 / 17 | 7% | 21 |
| sharkdp/fd | 14 | 3 / 14 | 16 / 16 | 73% | 6 |
| tokio-rs/bytes | 5 | 5 / 5 | 1 / 2 | 81% | 12 |
| tokio-rs/tokio | 25 | 15 / 25 | – | – | 192 |
| tokio-rs/tracing | 21 | 14 / 21 | 2 / 3 | 6% | 71 |
| facebook/zstd | 29 | 22 / 29 | – | – | 145 |
| jqlang/jq | 17 | 10 / 14 | – | – | 49 |
| ponylang/ponyc | 82 | 21 / 70 | – | – | 106 |

**Reading.**
- **Localisation carries over.** A token scan of Rust or C ranks files as
  well as the Python scan, without a compiler, a build or an index. Rust
  ranks a little better than Python at the top 5; doc comments and module
  paths (`parse::errors`) naming what an issue talks about may explain it,
  untested.
- **Impact in Rust is limited by what a scan cannot follow.** Method calls
  through `.` on a value (`app.subcommand(…)`) need types; macros that run
  the binary (nushell's `nu!`) need expansion. Three rules taken from what
  Cargo and Rust mean, not from the tasks, raised the share reached on the
  held-out split from 7% to 27%: tests of a crate without a library run its binary, and so depend
  on `main` (fd: 16 of 16); `Type::new(…)` also depends on `Type`; tests
  written as macro calls (`rgtest!(name, …)`) are tests. Moving the build
  outputs (`build/`, `dist/`, `target/`) to a root-only skip also restored
  clap's `src/build/` module.
- **C tests are not code the lift reads.** jq's tests are jq scripts run by a
  shell, zstd's are shell and Python, ponyc's are C++ (googletest). Mapping
  them needs a C++ lifter and test runners by name; the ranking does not.
- **SWE-bench Verified did not move** with the new skip rule: the same
  binary gives the second round's numbers to the decimal.

## Next

- **Impact:** dependencies named in strings (Django settings, Sphinx
  extensions, entry points), and the selected tests ranked by distance, so
  that an agent runs the nearest ones first.
- **Other languages:** C++ (and googletest names), then Go, Java and
  TypeScript for the rest of Multi-SWE-bench (step 19b).
- **Rust impact:** method calls resolved by the receiver's declared type
  where a `let x: T` or a parameter names it.
