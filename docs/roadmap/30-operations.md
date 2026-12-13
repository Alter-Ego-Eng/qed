# Operations as models (step 30)

Asked by the maintainer on 2026-12-13. Today the platform model
(`model/self/psm.tuml`) already has components, Compose and Kubernetes
deployments, OTLP observability, security, secrets and scaling, and the
cartridges `deploy-compose` and `deploy-k8s` generate from it; but profiles
are TOML, not models, and nothing covers infrastructure, packages, costs or
the lifting of existing operations files. Step 30 makes operations a model
like any other, at every level of qed, and lets qed run them: monitor,
update and maintain existing infrastructure (extended on 2026-12-13 with
the maintainer). The model is the only place information is stored; people
and LLMs talk to qed, and qed changes the model, then the world. Trust
extends to actions: an action is a model change that passed the gates, its
plan is shown and reviewed like a diff, and what may run unattended is
itself written in the model.

- 30a. Language: deployment and component models in the controlled
  language, read by people as sentences and drawn as UML deployment and
  component diagrams (nodes, environments, artifacts, ports, links,
  regions). Stereotypes (`a «database» component`) and annotations
  (key-value metadata: owner, cost centre, data class, service level) on any
  element, typed by a profile metamodel so that a misspelt key is an error,
  not a silent label. Profiles become models (`Profile Cloud, version 1.`)
  instead of TOML, checked like target models.
- 30b. Validation: an operations gate in Lean. Every component is deployed
  and every port it uses is exposed or linked; secrets never reach plain
  configuration; data of a class stays in the regions allowed for it;
  every service has health checks, telemetry and a service level; replica
  ranges, resource requests and limits are consistent; a budget rule
  (`the monthly cost of the environment Production is at most 400 EUR`) is
  checked against the cost of the model, from price tables written as
  models (like target models), with the tables' date shown.
- 30c. Transformation: PIM to platform model to deployment model, as qed
  transformations (`model/transformations/`), so that cloud, on-premises and
  edge deployments of one PIM differ only by their profile; environments
  (development, staging, production) as variants of one deployment model.
- 30d. Generation: cartridges for Terraform or OpenTofu (one provider
  first), Helm charts, OpenTelemetry Collector configuration with
  dashboards and alerts derived from service levels, CI pipelines, and
  packages (`Cargo.toml`, `pyproject.toml`, `package.json`, OCI images,
  SBOMs with licences), each deterministic, linted by its own tool in CI
  (`terraform validate`, `helm lint`, `otelcol validate`) and traced to its
  model elements. Since 2026-12-13, these formats are planned as metamodels
  with one generic serialiser ([step 38](38-instances-and-descriptors.md)).
- 30e. Reverse engineering: lift Compose files, Kubernetes manifests, Helm
  charts, Terraform, `Cargo.toml` and `pyproject.toml` into deployment and
  package models (step 20 style: assumptions marked, the result gated);
  drift: compare the lifted model of what is deployed with the model, and
  report the difference as a patch, never as an edit.
- 30f. Review: deployment and component diagrams before and after, hazards
  for operations (a port opened, a secret moved, a region added, a replica
  minimum lowered), and the cost difference of a change ("adds about 35
  EUR a month", from the price tables) next to the meaning-based diff.
- 30g. SysOps behaviour: runbooks, backups, upgrades and incident responses
  as state machines over components, so that the gate checks them like any
  behaviour (every state reachable, no deadlock) and generators write the
  automation and its documentation.

- 30h. Delivery: CI/CD pipelines generated from the model (build, test,
  gate, package, deploy), and releases as state machines of the model:
  canary and blue-green rollouts whose transitions are guarded by
  service-level measurements (`the error rate of the canary is at most
  1 per cent for 10 minutes`), with rollback as a transition, so the gate
  checks every release plan before it runs.
- 30i. Running: qed applies plans (Terraform, Helm, packages) through
  executors bound to the deployment model, with credentials from its
  secret sources and the least privilege each step needs. An action policy
  in the model says what runs unattended, what needs an approval and by
  whom, and what is never automated (destroying data, widening access);
  every action is recorded in Git with the model change that caused it.
- 30j. Monitoring: the observed state (lifted from the platform's APIs and
  from telemetry) is compared with the model continuously; drift, failed
  service levels and incidents become reports and proposed patches, and a
  runbook state machine (30g) may act on them within the action policy.
- 30k. Maintenance: security advisories and new versions of dependencies,
  images and platforms are matched against the package and deployment
  models; qed proposes the patch, regenerates, runs the gates and the
  tests, and rolls it out through the release state machine (30h).
- 30l. One interface: `qed change` and the MCP server answer any request,
  software or hardware, by a model change; questions about the running
  system are answered from the model and the observed state, never from
  files outside it.

Order: 30a and 30b first (the language and the gate), with Kubernetes and
OpenTelemetry, which qed already generates; then Terraform and packages;
FinOps after the price-table models; then delivery (30h), running with an
action policy (30i), monitoring (30j) and maintenance (30k), first against
a local cluster (kind) and a sandbox cloud account, never shared or
production infrastructure until the action policy and its gate exist.
Benchmarks: lifting and
regenerating public Helm charts and Terraform modules (round trip), and
seeded misconfigurations the operations gate must catch.
