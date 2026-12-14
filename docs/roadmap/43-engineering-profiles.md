# Engineering concepts as profiles, with defaults and configuration (step 43)

Asked by the maintainer on 2026-12-14, during step 35. A model should be
able to state any engineering concept that shapes the generated system:
caching, contracts, concurrency, scalability, resilience, asynchrony, tests,
input and output sanitisation, typing, memory, pooling, programming
paradigms, architecture, data structures, integrity, error handling,
security, cryptography and personal data. This should not be a burden.

- Every concept has a safe default that applies without a word in the
  model. Security by design comes first: inputs are validated and
  sanitised, secrets and personal data are masked in logs, and privileges
  are least by default.
- A specification says something only where it departs from the default,
  either globally (the model, a package, the target profile) or locally (a
  class, an attribute, an operation, an association end).
- Everything is said in the controlled language, never in a side file
  that people do not read.

Step 41 introduces UML profiles: stereotypes written as qed models,
applied per model, and checked by the gate. This step generalises them
into a catalogue of engineering profiles, and adds one configuration
mechanism shared by all of them.

## Principles

- **One profile per concern, written in qed.** Each profile is a model in
  `model/profiles/` with:
  - its stereotypes and the elements they extend;
  - typed tags with ranges;
  - its rules, checked by the gate;
  - its sentences: the controlled-language phrasing of each stereotype,
    generated into the grammar, the editor and the agent instructions as
    the words of `language.tuml` are today.

  So `Cache the price of a Product for 5 minutes, evicting the least
  recently used.` is a sentence of the Caching profile, not a new core
  keyword. A profile is reviewed, versioned and patched like any model.
- **Defaults, then configuration, nearest wins.** Every tag has a default.
  The value used for an element is the first one found in this order:
  1. the element itself (`The search query is cached for 1 minute.`);
  2. its class or package;
  3. the model (`In this model, every query is cached for 5 minutes.`);
  4. the target profile (`profiles/cloud.toml`: what the platform can do,
     and its defaults);
  5. the profile's own default.

  `qed explain ELEMENT` shows where each setting comes from, and the review
  shows every setting a patch changes. Some defaults may only be
  strengthened locally, never weakened: sanitisation, masking, least
  privilege. Weakening one needs a sentence that states the reason
  (`… because …`), and the review flags it as a hazard.
- **The language and native UML first.** A concept already expressed by
  the language is not repeated as a stereotype:
  - invariants are rules;
  - postconditions are effects' postconditions;
  - preconditions are parameter ranges and guards;
  - optional values and initial values exist already;
  - multiplicities and bounded lists exist already.

  Profiles add only what is missing, as step 41 does for concurrency.
- **The platform decides how, the model says what.** The model says
  "cached for 5 minutes, write through". The lowering and the target
  profile choose the mechanism (an in-process LRU, Redis, a CDN header),
  and the cartridge prints it. A request the target cannot meet is
  refused with the setting to change, as the platform gate already does.
- **Checked and tested.** Every profile brings:
  - its gate rules (a cache on a value whose source changes needs an
    invalidation; a retry needs an idempotent element, step 41b; a heap
    allocation is refused on an embedded target that forbids it);
  - its generated tests;
  - its review hazards.

## The catalogue

| Family | Profile | What the model states (defaults in brackets) | Generated |
| --- | --- | --- | --- |
| Data access | Caching | cached values and queries; duration; eviction (least recently used, least frequently used, first in first out, by size); write strategy (through, behind, around); invalidation on the events that change the source [no cache] | caches with their invalidation; the gate checks that every write invalidates |
| Contracts | Design by contract | preconditions, postconditions and invariants (the language already has them); runtime assertions and fail fast where the target allows [checked by the gate, asserted at boundaries] | ACSL, Rust `debug_assert!` and checks, Python asserts, contract tests |
| Concurrency | Concurrency (step 41) | immutables, idempotence, optimistic and pessimistic locks, semaphores, split and join, atomic groups [optimistic versions on stored objects] | locks, versions, idempotency keys |
| Parallelism | Parallelism | data-parallel loops, worker pools, maximum degree [sequential] | Rayon, Tokio tasks, threads, hardware processes |
| Scaling | Scalability | horizontal (stateless instances, partition keys) or vertical scaling, limits per instance [from the target profile] | deployment replicas, autoscaling, sharding keys |
| Resilience | Resilience | retries with exponential backoff and jitter, circuit breakers, timeouts, rate limits, bulkheads, graceful degradation (a fallback value or a reduced service) [timeouts everywhere; retries only on idempotent elements] | middleware, client policies, tests that inject failures |
| Asynchrony | Asynchrony | asynchronous operations (async and await), event loops, message queues and topics, delivery (at most once, at least once, exactly once with idempotence), ordering [synchronous] | async functions, queue producers and consumers, AsyncAPI |
| Tests | Functional tests | scenarios as use cases of a test kind (`Scenario: a customer orders an item out of stock`), alternative and exception flows of use cases (step 36) turned into scenarios, examples tables [one scenario per use case flow, derived] | end-to-end and unit tests per target, from scenarios and state machines |
| Inputs | Validation and sanitisation | every external input validated against a schema derived from the model (types, ranges, lengths, shapes, step 38), sanitised (encoding, normalisation, injection-safe) [always on, cannot be turned off] | pydantic models, serde with validation, JSON Schema, parameterised queries |
| Outputs | Output sanitisation | secrets and personal data masked or replaced in logs, traces, errors and prints; classification of attributes (`The email of a Customer is personal data.`) [secrets and personal data never logged] | log filters, redacted `Debug` and `__repr__`, error bodies without internals |
| Typing | Types and checks | static types everywhere, strict checks (mypy strict, TypeScript strict, Rust), no untyped boundaries [strict] | type annotations, checker configuration in CI |
| Memory | Memory management | stack or heap, fixed pools, reference counting and smart pointers, garbage collection, ownership and borrowing, no allocation after start-up [from the target: no heap on embedded] | `no_std` and static buffers, `Rc` and `Arc`, arenas; the gate checks bounds |
| Resources | Pooling | database connection pools, worker pods, object buffers and pools, sizes and timeouts [sized from the target profile] | pool configuration, deployment workers |
| Paradigms | Programming style | functional (pure operations, immutable data), object-oriented (classes with behaviour), data-oriented (structures of arrays, hot and cold data), declarative (generated DSLs) [the target's idiom] | the cartridge's choice of layout and style, checked by the same tests |
| Structure | Modularity and dependencies | packages, layers, allowed dependencies, coupling limits, external libraries and versions [no cycles, step 32] | build manifests, dependency checks, lock files |
| Design | Design patterns | factories, builders, strategies, observers, repositories, adapters as stereotypes on classes and operations [patterns the lowering applies implicitly are listed] | the pattern's code; the gate checks its roles are filled |
| Architecture | System architecture | multi-tier, microservices, event-driven, plug-ins, hexagonal; one model split into deployable units [one service per model] | services, gateways, brokers, plug-in interfaces |
| Data structures | Collections | on attributes and association ends, over their multiplicity: set, ordered list, hash map keyed by an attribute, linked list, array, tree, graph, heap or priority queue [set for unique, list otherwise] | the target's structure (`HashMap`, `BTreeSet`, `Vec`, fixed arrays); the gate checks the operations used fit it |
| Integrity | Transactions | ACID groups, isolation levels, consistency of rules across objects, sagas with compensations for distributed steps [each event one transaction] | transactions, outbox tables, compensations |
| Errors | Error handling | errors as results or as exceptions (by target idiom), error kinds per operation, graceful degradation, fail fast [results in Rust and C, exceptions where idiomatic; every refusal named] | error types, HTTP problem details, tests per refusal |
| Parameters | Parameters and construction | optional and mandatory parameters, default values, factories and named constructors, builders [mandatory unless optional; defaults from initial values] | signatures, constructors, OpenAPI defaults |
| Security | Security | least privilege, zero trust between services, authentication and authorisation (steps 36 and 39), secrets handling, audit trails [least privilege, authenticated, deny by default] | policies, service accounts, network policies, audit logs |
| Cryptography | Cryptography | data encrypted at rest and in transit, hashing of secrets, signatures, key rotation, algorithms only from an allowed list [TLS everywhere; passwords hashed with a memory-hard function] | library calls from maintained crates and packages only, key management configuration |
| Privacy | Personal data | classification, purpose, retention, consent, residency, right to erasure and export [personal data marked, never logged, erasable] | retention jobs, export and erasure operations, residency checks against the deployment |

## Plan

- **43a. The mechanism.** Profiles as models with sentences, the
  configuration chain (element, class, package, model, target profile,
  default), `qed explain`, strengthen-only defaults, and the review of
  settings. Step 41's Concurrency profile is the first one built on it,
  and steps 38 and 39 move their stereotypes into Serialisation, Exposure
  and Security profiles.
- **43b. Secure by default.** Inputs, outputs, typing, security,
  cryptography and personal data first, because they are on without a
  word in the model, and the safety-critical and services audiences need
  them before anything else.
- **43c. Reliability.** Contracts (mostly the language already), errors,
  resilience, integrity, asynchrony.
- **43d. Performance.** Caching, parallelism, pooling, memory, data
  structures, scalability.
- **43e. Structure.** Paradigms, patterns, modularity, architecture,
  parameters and construction.
- **43f. Functional tests.** Scenarios as use cases of a test kind, and
  scenarios derived from the main, alternative and exception flows of the
  use cases of step 36 and from the state machines. They are written in
  the language, run on every target, and their coverage is reported per
  requirement.

Each profile ships with its model, sentences, gate rules, lowering,
cartridge support (or a named refusal), tests, review hazards, a guide
page and a ```` ```tuml ```` example. The guide gets one page that lists
every profile, its sentences, its defaults and where each can be set.

## Relations

Step 33 (quality attributes) inspects what these profiles state. Step 36
(use cases and roles) feeds the functional tests and authorisation. Step
38 (instances and schemas) gives input validation its schemas. Step 39
(exposure and authentication), step 40 (refactoring, which keeps
settings attached when elements move) and step 41 (concurrency, the first
profile) build on the same mechanism. Step 42 adds UML's and OMG's
standard profiles (MARTE, UTP 2, RAAML).

Kept out: settings in files that the model does not reference, defaults
that a cartridge chooses without the profile or the target saying so, and
security defaults that a model can weaken without a stated reason.
