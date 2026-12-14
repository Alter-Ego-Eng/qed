# One action language for behaviour and for qed's own logic (step 35)

Asked by the maintainer on 2026-12-13, after step 34. The action language
of models is deliberately bounded: lists with a stated maximum, no
recursion, no unbounded loops, so that the gate proves ranges and
termination and fixed-size targets can be generated. That suits domain
behaviour; qed's own logic (parsing, resolving, transformations, printing)
walks trees of any depth.

Plan, each part keeping what the gate proves today for bounded models:

- **35a. One language.** The transformation language and the model
  language share their values and conditions (one parser and printer of
  expressions, one metamodel of terms), with the additions of step 34.
- **35b. Recursion.** Functions over the model's own classes that call
  themselves on a strictly smaller part (structural recursion over
  containment), which terminates by construction and is checked by the
  gate; other recursion only with a stated bound (fuel), refused by
  fixed-size targets.
- **35c. Loops.** `for each … of …` over any list, with accumulators
  (`the sum of`, `the largest of` already exist as folds), and `repeat …
  until …` with a stated maximum number of rounds.
- **35d. Behaviour of the model.** Operations of classes with bodies in the
  language (library operations of step 11c generalised), and queries that
  recurse over associations; services and `no_std` Rust generate them,
  fixed-size targets accept the bounded ones.
- **35e. qed's own logic.** First candidates written in it, each back to
  back with its Rust oracle: the walks of `qed_model::expr`, the naming
  conventions, then the rules of the self metamodels that need recursion
  (reachability, acyclic inheritance), generating both the Lean and the
  Rust checks.

## Progress

- 2026-12-13, first part of 35d: library operations are values (`the
  result of OPERATION with (…)`) in rules, guards, derived values and other
  operations' bodies. An operation calls only those written before it, so
  calls end without a measure; the model lowering expands each call into
  the operation's cases, so the gate proves the caller's ranges on the
  expansion.
- 2026-12-13: the gate reads calls before expansion, checks them (`L.Call`,
  `L.CallPre`, proved sound) and expands them itself, back to back with the
  Rust expansion.
- 2026-12-13, 35b: operations that call themselves with a decreasing
  measure (`L.Measure`, `L.CallType`), proved by induction on the measure
  with calls known by their contract; services generate functions, the
  simulator runs them, fixed-size targets refuse them.
- 2026-12-13, first part of 35c: values computed in rounds with a stated
  maximum (`(starting at …, the x becomes … until …, at most N times)`).
  The gate follows the rounds with intervals, which proves both the range
  and that the maximum suffices; services generate a bounded loop.
- 2026-12-13, second part of 35c: C (static function, ACSL invariant from
  the rounds' intervals) and no_std Rust compute them too.
- 2026-12-13, third part of 35c: sums over a list (`(the sum, for each V
  of the LIST, of VALUE)`), bounded by the number of elements times the
  value's interval (proved sound); services, C (contract proved by WP) and
  no_std Rust generate them.
- 2026-12-13, second part of 35d: operations of a class (`Operation spare
  for a Pool …`), whose bodies read the object's attributes, called only
  by that class's elements (parser and `L.Call`); expanded like library
  calls, so C (proved by WP), no_std Rust and services take them.
- 2026-12-14, third part of 35d: queries that follow an association of a
  class with itself again and again (`each Part reachable through the
  components`), every object reached once, so circles end; checked by the
  gate (`Q.Through`), answered by services with a recursive SQL query
  (checked end to end against PostgreSQL, circles included), exported as
  OCL's `closure`, refused by fixed-size targets.
- 2026-12-14, end of 35d: operations of a class that call themselves
  (`Operation weeks for a Calendar with n … decreasing the n`), proved
  like library ones (the object's attributes stay the same through the
  calls); services make them methods of the class, fixed-size targets
  refuse them as other recursion. Next: 35e.
- 2026-12-14, first part of 35e: the self cartridge generates each rule of
  the metamodels as a Rust check too, back to back with the Lean gate on
  every fixture. The first rule with a hand-written Rust oracle,
  "inheritance has no circles", gave the gate a check it lacked
  (`S.Inheritance`), compared with the parser's check on every fixture.
  Next: the naming conventions, then the walks of `qed_model::expr`.
- 2026-12-14, second part of 35e: operations over objects. A case tests
  the kind of the object an operation decreases (`if the e is a ParamRef`)
  and reads its attributes; `the parts of the e` are the objects of its
  class it holds. The gate checks the kind (`L.Body`) and that each call is
  on a part (`L.Measure`). The first walk, `uses` (whether an expression
  reads a parameter), is written in `model/self/expressions.tuml`; the self
  cartridge generates it in Rust, which `qed_model::expr::uses_param` now
  calls, and in Lean, where the kernel checks the structural recursion. The
  generated function agrees with the hand-written one on every expression
  of every fixture. Next: the other walks (`lists`, renaming), then the
  naming conventions (character-level text operations).
- 2026-12-14, third part of 35e: the walks `calls`, `reads` and `binds`
  are written in the metamodel and generated; renaming asks `binds`.
- 2026-12-14, end of 35e: texts made from texts (`followed by`, `the
  characters I to J of X`, `the lowercase of X`, `(the concatenation, for
  each character c at position i of X, of …)`), typed by the gate, which
  proves their length bounds. The naming conventions are the model
  `model/self/naming.tuml`, generated in Rust (`qed_model::conventions`,
  which `qed_model::naming` calls) and in Lean (examples checked by the
  kernel), and compared with the hand-written functions on every word of
  the repository. With the walks of the first parts and the rules of the
  metamodels (inheritance without circles, reachability), step 35e is
  done.
