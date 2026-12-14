# Concurrency safety in the model, and model metadata in profiles (step 41)

Asked by the maintainer on 2026-12-14, during step 35. A model should say
how its elements behave when used at the same time. Is an operation safe to
retry? Must two events on one object wait for each other? How many callers
may use a resource at once? Where does work split into parallel branches,
and where do they join? Which values never change once set? The generated
code then gets the mechanism, and the gate proves the absence of the
hazards: lost updates, deadlocks, double effects on retry, and a join that
waits forever. Step 33 lists concurrency as a quality attribute to inspect.
This step makes it something the model states and qed checks and
generates.

The maintainer also asked that metadata stay organised. Stereotypes and
annotations already arrive from several steps: serialisation (38),
exposure and authentication (39), and here concurrency. Each group is a
**UML profile** with its own metamodel, not a growing list of keywords in
the core language.

## Profiles for model metadata

- **UML profiles, as models.** A profile is a qed model of stereotypes
  (`model/profiles/concurrency.tuml`, `serialisation.tuml`,
  `exposure.tuml`, `security.tuml`, later `persistence.tuml`,
  `privacy.tuml`). Each stereotype states:
  - the UML element kinds it extends (class, attribute, operation, event,
    transition, association, state);
  - its tags, typed and with ranges;
  - its rules, which the gate checks.

  A model says which profiles it applies (`Model Shop, version 4, applying
  Concurrency and Exposure.`). A stereotype from a profile the model does
  not apply, a misspelt tag, or a stereotype on the wrong kind of element
  is an error with a fix. The editor completes stereotypes from the applied
  profiles only.
- **Two words, two meanings.** *Target profiles* (`profiles/*.toml`:
  local, cloud, embedded) choose platforms. *UML profiles* extend the
  language of models. The documentation always uses the full term. The
  guide gets one page that lists every UML profile, its stereotypes and
  the steps that use them.
- **The language first, then stereotypes.** Where UML or the language
  already has the concept, it is used directly rather than a stereotype:
  - UML's `isReadOnly` on properties;
  - the `concurrency` of a behavioural feature (`sequential`, `guarded`,
    `concurrent`);
  - fork and join pseudostates and orthogonal regions of state machines;
  - fork and join nodes of activities.

  The controlled language gets sentences for them (`The code of an Order
  never changes once set.`). Stereotypes carry only what UML leaves out.
  Where a standard profile exists, its names are followed: OMG MARTE's
  generic resource modelling for embedded targets (mutual exclusion and
  synchronisation resources, ceilings and protocols).

## The Concurrency profile

- **41a. Values that never change.** An attribute is read-only after
  creation (`never changes once set`, UML `isReadOnly`), or a class is
  immutable (`«immutable»`: every attribute read-only, no life cycle that
  writes). The gate refuses any effect, update or operation that writes
  one. The cartridges generate immutable types: Rust fields without
  setters, `const` in C, columns that services never update, and SQL
  triggers that refuse updates.
- **41b. Idempotence.** `«idempotent»` on an operation or event, possibly
  keyed (`idempotent by the request id`). The gate proves it where
  decidable: applying the effect twice from any reachable state gives the
  same state as once, so the second firing of a transition is a self-loop
  or not enabled. Otherwise it is refused with the counterexample. Services
  get idempotency keys (a stored key with the first response, replayed on
  retry) and the `Idempotency-Key` header. Messages are deduplicated by
  key. Retries in the lowering (step 33, resilience) are allowed only on
  idempotent elements.
- **41c. Exclusion and locks.** `«guarded»` (UML `concurrency = guarded`)
  on an operation or a class's events: one at a time per object. The
  mechanism comes from the target profile:
  - services: optimistic versions (a version column, 409 on conflict) or
    pessimistic row locks (`SELECT … FOR UPDATE`);
  - embedded C: critical sections or a priority-ceiling mutex;
  - no_std Rust: `critical-section`, or `Mutex` with `std`;
  - hardware: an arbiter.

  `«lock» on Account and Ledger in that order` declares a lock that spans
  several objects. The gate checks a global lock order, so no circle
  (deadlock) can form, and that no guarded element calls back into itself.
- **41d. Semaphores and limits.** `«limited» to 4 at a time`: a counting
  semaphore on an operation or a resource, with its bound checked like an
  integer range. Rate limits and bulkheads, which step 33 names for
  resilience, come under the same stereotype with a period. The lowering
  maps them to pool sizes, RTOS semaphores, and service-level limits
  (429 with `Retry-After`).
- **41e. Split and join.** Parallel branches as UML has them: orthogonal
  regions, fork and join in state machines, and activities with fork and
  join nodes (step 35's behaviour). `for each item of the items, in
  parallel, …` for data parallelism, with a stated maximum. The gate
  checks that forks and joins are balanced, that branches writing the same
  value are ordered or refused (step 31c's effect ordering extended to
  branches), and that every join is reachable once its branches end, so it
  cannot wait forever. Cartridges generate tasks with a join (Tokio
  `JoinSet`, threads with scoped joins, RTOS tasks with an event group),
  parallel hardware processes, and a bounded fan-out in services.
- **41f. Transactions and atomicity.** `«atomic»` groups of effects, and
  the isolation a query or operation needs (`reads a consistent
  snapshot`). The services cartridge maps them to transactions and
  isolation levels. Embedded targets get them as interrupt-safe sections.
  The gate checks that an atomic group is the unit of the rules it
  restores (a rule may be broken inside, never between).
- **41g. Checking beyond the gate.** The state machines and their
  stereotypes are explored for races, deadlocks and lost updates with a
  bounded model checker. That is qed's own exploration first. Then an
  export to TLA+ (or Promela), so that a refusal comes with the shortest
  interleaving that breaks it, as `qed conform` already does for embedded
  C.
- **41h. Tests.** The generated tests exercise each declared property:
  - Rust services under `loom` or concurrent requests: the same
    idempotency key twice gives one effect, two guarded updates give a
    conflict rather than a lost update, and a limit refuses the extra
    caller;
  - embedded C with the conformance harness, interrupts simulated;
  - hardware through formal checks of the arbiters (`scripts/check-formal.sh`).
- **41i. Review.** The review shows concurrency changes as hazards:
  removing `«idempotent»` from an exposed element, widening a limit, or an
  attribute that becomes writable again. Diagrams mark guarded and
  immutable elements and draw forks and joins.

## Sources

To read in `docs/research/`, own notes with open-access links:

- the OMG UML 2.5.1 specification (behavioural feature concurrency,
  read-only properties, fork and join);
- OMG MARTE (generic resource modelling, the software resource modelling
  of mutual exclusion and synchronisation);
- L. Lamport, *Specifying Systems* (TLA+);
- the HTTP `Idempotency-Key` draft of the IETF;
- the priority ceiling protocol (Sha, Rajkumar and Lehoczky, 1990);
- `loom` (Tokio) for permutation testing of Rust;
- G. Holzmann, *The SPIN Model Checker*.

## Relations

Step 38 (serialisation) and step 39 (exposure, authentication) move their
stereotypes into UML profiles as defined here. Step 33 names the qualities
this step makes checkable. Step 36 (roles) uses the same profile
mechanism. Step 35's behaviour language carries the parallel `for each`
and the activities. Step 40's refactorings follow stereotypes when
elements are renamed or moved. Step 30 (operations) uses the limits and
retries in deployments.

Kept out: locks and threads written by hand in generated code, and
concurrency mechanisms chosen by a cartridge without the model or the
target profile saying so.
