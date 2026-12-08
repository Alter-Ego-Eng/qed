# The deterministic ceiling on SWE-bench Verified

First results, 2026-12-08 (roadmap step 19). The question: what does qed's
structure lift (`qed lift`, no LLM) contribute to an agent fixing issues in
large Python codebases? Raw results: `results/swe-ceiling.json`. To rerun on
`aec` or in CI: `scripts/swe-ceiling.sh`.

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

## Results (held-out split, 404 tasks)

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

## Next

On the development split only:
1. **Ranking:** weights per field (names, docstrings, path), and a bonus for
   files that the issue's traceback names.
2. **Impact:** dependencies through fixtures (pytest `conftest.py`) and
   through string references (Django settings, Sphinx extensions), as rules,
   and a ranking of the selected tests by distance.

Then the held-out split is reported once more, with the changes listed.
