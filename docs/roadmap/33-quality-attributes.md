# Quality attributes (step 33)

Asked by the maintainer on 2026-12-13: the usual qualities of software
should be inspected by qed itself, during validation and in its hints and
fixes. Principle: a quality is a goal stated in the model (a requirement
with a measure: `the p99 latency of place order is at most 200 ms`), and
qed either proves it, measures it, or says it cannot, never a score without
a source. Each attribute gets a rule family in the diagnostics catalogue
(`Q.*`), a section of the review page, and hints with fixes as patches.

| Family | Attribute | What qed can inspect | How |
| --- | --- | --- | --- |
| Runtime | Performance | worst-case steps of an event (bounded loops over bounded lists), allocations (none on fixed-size targets), queries without an index, N+1 navigation | static bounds from the bounded view; generated benchmarks against stated budgets; WCET on embedded (later) |
| | Scalability | state kept per instance vs shared, operations that serialise on one object, unbounded lists | model analysis; profile checks (stateless services, partitioning keys) |
| | Concurrency | two events writing one value without an order, effects that read what another writes (31c), re-entrancy of operations | the gate already orders effects; a pass for shared objects; TLA+-style exploration of the state machines |
| | Availability, reliability | single points of failure in the deployment model, missing health checks, retries without limits | platform gate (step 30), deployment diagrams |
| | Resilience | operations that may refuse with no handling, timeouts, circuit breakers, degraded states declared and reachable | operation contracts (`may refuse`), state reachability |
| | Observability | events without a trace or metric, errors without a log, requirements without a monitor | MDA passes already add them; a check that each requirement and refusal is observable |
| Structural | Modularity | dependency cycles, size of models and files, coupling (uses, references) and cohesion (classes used together) | assembly gate (`A.Cycle`), step 32 metrics, thresholds in the profile |
| | Maintainability | rules without descriptions, duplicated conditions, long conditions, unused elements, naming | model lints with fixes (`qed hint`), duplication by canonical form |
| | Extensibility | closed enumerations used in many places, missing variation points | uses of each enumeration value; hints |
| | Testability | rules and transitions without a test or example (31d examples), untestable guards | coverage of model elements by examples and conformance tests |
| | Portability, interoperability | target-specific constructs, APIs without a published schema | target models (refused constructs per target), schema export |
| Protection | Security | data without an owner or a classification, operations without an authorisation rule, inputs without validation, secrets in models | security-by-design passes, rules on classifications, platform gate |
| | Safety | hazards without a requirement, requirements without proof (Frama-C, Lean, formal hardware checks), unreachable safe states | requirements tracing, proofs already run, safety cases from them |
| | Privacy, compliance | personal data without a purpose, retention or consent; data residency vs deployment region | classifications on attributes, a compliance profile (GDPR, HIPAA, SOC 2 controls as rules) |
| Delivery | Deployability, operability | rollbacks possible (reversible migrations), zero-downtime changes of the schema, canary configuration | migration analysis between model versions, step 30 |
| | Usability, accessibility | forms and messages generated with labels, error texts for every refusal | generated UI cartridges, checks on descriptions |
| | Cost efficiency | resources per profile, scaling bounds, cost of the deployment model | cost model per target (FinOps, step 30) |

Trade-offs: the profile states which qualities come first (for example
modularity over latency, consistency over availability); a hint that
improves one quality and degrades another says so, and is ranked by those
priorities. Planned order: modularity and maintainability (the model is
already there), testability and security, then runtime qualities with the
deployment model of step 30, then cost.
